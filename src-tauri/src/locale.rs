//! The macOS side of the Locale setting: which locale the region setting means, and how a locale writes numbers and dates.

use crate::core::format::NumberStyle;
use crate::core::settings::Settings;
use jiff::tz::TimeZone;
use jiff::Timestamp;

const FALLBACK_LOCALE: &str = "en-US";
const PERCENT_SAMPLE: f64 = 0.42;
const PERCENT_SAMPLE_DIGITS: &str = "42";
const MONTH_DAY_TEMPLATE: &str = "MMMd";
const WEEKDAY_TEMPLATE: &str = "EEE";
const MIDDAY_HOUR: i8 = 12;

/// The locale the macOS region setting means: the region's main language and the region, such as
/// tr-TR for Turkey even when macOS itself runs in English.
pub fn system_locale() -> String {
    platform::region().and_then(|r| region_locale(&r)).unwrap_or_else(|| FALLBACK_LOCALE.into())
}

/// Whether this Mac has a locale for `code`, such as tr-TR or zh-Hant-TW. A code with the right
/// shape that names no locale, such as xx-XX, is not recognised.
pub fn is_recognised(code: &str) -> bool {
    !code.is_empty() && !code.contains('_') && platform::has_locale(&code.replace('-', "_"))
}

/// The Locale setting as every surface uses it: a code this Mac doesn't recognise means "system".
pub fn recognised(settings: Settings) -> Settings {
    settings.with_recognised_locale(is_recognised)
}

/// The main locale of a region, such as tr-TR for TR.
pub fn region_locale(region: &str) -> Option<String> {
    if region.is_empty() {
        return None;
    }
    let likely = platform::likely_locale(&format!("und_{region}"))?;
    let language = likely.split(['_', '-']).next().filter(|l| !l.is_empty() && *l != "und")?;
    Some(format!("{language}-{region}"))
}

/// How one locale writes numbers and dates.
pub struct Locale {
    tag: String,
    numbers: NumberStyle,
}

impl Locale {
    pub fn new(tag: &str) -> Locale {
        Locale { tag: tag.into(), numbers: platform::number_style(tag).unwrap_or_default() }
    }

    pub fn numbers(&self) -> &NumberStyle {
        &self.numbers
    }

    /// A short month and day, such as "Dec 1" or "1 Ara", for the local day of `epoch_ms` in `tz`.
    pub fn month_day(&self, epoch_ms: i64, tz: TimeZone) -> Option<String> {
        self.local_date(epoch_ms, tz, MONTH_DAY_TEMPLATE, "%b %-d")
    }

    /// The short weekday name of the local day, such as "Mon".
    pub fn weekday(&self, epoch_ms: i64, tz: TimeZone) -> Option<String> {
        self.local_date(epoch_ms, tz, WEEKDAY_TEMPLATE, "%a")
    }

    fn local_date(&self, epoch_ms: i64, tz: TimeZone, template: &str, fallback: &str) -> Option<String> {
        let day = Timestamp::from_millisecond(epoch_ms).ok()?.to_zoned_datetime(tz).date();
        let midday_utc = day.at(MIDDAY_HOUR, 0, 0, 0).to_zoned_datetime(TimeZone::UTC).ok()?.timestamp();
        platform::format_utc_date(&self.tag, template, midday_utc.as_second()).or_else(|| Some(day.strftime(fallback).to_string()))
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{NumberStyle, PERCENT_SAMPLE, PERCENT_SAMPLE_DIGITS};
    use objc2_foundation::{NSDate, NSDateFormatter, NSLocale, NSNumber, NSNumberFormatter, NSNumberFormatterStyle, NSString, NSTimeZone};
    use std::ffi::{c_char, CStr, CString};

    const LOCALE_ID_CAPACITY: usize = 157;

    #[link(name = "icucore")]
    extern "C" {
        fn uloc_addLikelySubtags(locale_id: *const c_char, maximized: *mut c_char, capacity: i32, status: *mut i32) -> i32;
        fn uloc_countAvailable() -> i32;
        fn uloc_getAvailable(n: i32) -> *const c_char;
    }

    /// ICU's available locales, such as tr_TR and zh_Hant_TW, in lower case.
    static AVAILABLE: std::sync::LazyLock<std::collections::HashSet<String>> = std::sync::LazyLock::new(|| {
        // SAFETY: ICU returns a static NUL-terminated id for every index below its count, or null.
        let count = unsafe { uloc_countAvailable() };
        (0..count)
            .filter_map(|n| {
                let id = unsafe { uloc_getAvailable(n) };
                (!id.is_null()).then(|| unsafe { CStr::from_ptr(id) }.to_string_lossy().to_lowercase())
            })
            .collect()
    });

    pub fn has_locale(id: &str) -> bool {
        AVAILABLE.contains(&id.to_lowercase())
    }

    // regionCode needs macOS 14; CopilotBar supports macOS 11.
    #[allow(deprecated)]
    pub fn region() -> Option<String> {
        NSLocale::autoupdatingCurrentLocale().countryCode().map(|c| c.to_string())
    }

    /// ICU's likely subtags, such as tr_Latn_TR for und_TR. Foundation has no public call for this.
    pub fn likely_locale(id: &str) -> Option<String> {
        let id = CString::new(id).ok()?;
        let mut out = [0 as c_char; LOCALE_ID_CAPACITY];
        let mut status = 0;
        // SAFETY: `id` is NUL-terminated and `out` holds `capacity` bytes; ICU writes at most that many.
        let len = unsafe { uloc_addLikelySubtags(id.as_ptr(), out.as_mut_ptr(), out.len() as i32 - 1, &mut status) };
        if status > 0 || len <= 0 {
            return None;
        }
        // SAFETY: the buffer was zeroed and ICU left room for the terminating NUL.
        Some(unsafe { CStr::from_ptr(out.as_ptr()) }.to_string_lossy().into_owned())
    }

    fn ns_locale(tag: &str) -> objc2::rc::Retained<NSLocale> {
        NSLocale::localeWithLocaleIdentifier(&NSString::from_str(tag))
    }

    pub fn number_style(tag: &str) -> Option<NumberStyle> {
        let locale = ns_locale(tag);
        let percent = NSNumberFormatter::new();
        percent.setLocale(Some(&locale));
        percent.setNumberStyle(NSNumberFormatterStyle::PercentStyle);
        let sample = percent.stringFromNumber(&NSNumber::numberWithDouble(PERCENT_SAMPLE))?.to_string();
        let (prefix, suffix) = sample.split_once(PERCENT_SAMPLE_DIGITS)?;
        Some(NumberStyle {
            decimal: locale.decimalSeparator().to_string(),
            group: locale.groupingSeparator().to_string(),
            percent_prefix: prefix.into(),
            percent_suffix: suffix.into(),
        })
    }

    pub fn format_utc_date(tag: &str, template: &str, epoch_s: i64) -> Option<String> {
        let formatter = NSDateFormatter::new();
        formatter.setLocale(Some(&ns_locale(tag)));
        formatter.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
        formatter.setLocalizedDateFormatFromTemplate(&NSString::from_str(template));
        Some(formatter.stringFromDate(&NSDate::dateWithTimeIntervalSince1970(epoch_s as f64)).to_string())
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::NumberStyle;

    pub fn region() -> Option<String> {
        None
    }

    pub fn likely_locale(_id: &str) -> Option<String> {
        None
    }

    pub fn has_locale(_id: &str) -> bool {
        false
    }

    pub fn number_style(_tag: &str) -> Option<NumberStyle> {
        None
    }

    pub fn format_utc_date(_tag: &str, _template: &str, _epoch_s: i64) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::format::NumberStyle;
    use jiff::tz::TimeZone;

    const DEC_1_2026_UTC: i64 = 1_796_083_200_000;

    #[test]
    fn a_region_means_its_main_language_not_the_interface_language() {
        assert_eq!(region_locale("TR").as_deref(), Some("tr-TR"));
        assert_eq!(region_locale("US").as_deref(), Some("en-US"));
        assert_eq!(region_locale("DE").as_deref(), Some("de-DE"));
        assert_eq!(region_locale("").as_deref(), None);
    }

    #[test]
    fn the_system_locale_is_a_locale_code() {
        let tag = system_locale();
        let s = crate::core::settings::Settings { locale: tag.clone(), ..Default::default() }.sanitized();
        assert_eq!(s.locale, tag, "{tag:?} survives sanitising");
    }

    #[test]
    fn only_locales_this_mac_recognises_are_recognised() {
        for code in ["tr-TR", "de-DE", "en-US", "en-GB", "pt-BR", "ja", "ja-JP", "zh-Hant-TW", "es-419", "fr-fr"] {
            assert!(is_recognised(code), "{code}");
        }
        for code in ["xx-XX", "tr-XX", "qq", "", "system", "en_US"] {
            assert!(!is_recognised(code), "{code}");
        }
    }

    #[test]
    fn numbers_follow_the_locale() {
        let style = |tag: &str| Locale::new(tag).numbers().clone();
        assert_eq!(style("en-US"), NumberStyle::default());
        assert_eq!(style("tr-TR"), NumberStyle { decimal: ",".into(), group: ".".into(), percent_prefix: "%".into(), percent_suffix: String::new() });
        assert_eq!(style("de-DE"), NumberStyle { decimal: ",".into(), group: ".".into(), percent_prefix: String::new(), percent_suffix: "\u{a0}%".into() });
    }

    #[test]
    fn dates_follow_the_locale_and_the_given_time_zone() {
        assert_eq!(Locale::new("tr-TR").month_day(DEC_1_2026_UTC, TimeZone::UTC).as_deref(), Some("1 Ara"));
        assert_eq!(Locale::new("en-US").month_day(DEC_1_2026_UTC, TimeZone::UTC).as_deref(), Some("Dec 1"));
        assert_eq!(Locale::new("de-DE").month_day(DEC_1_2026_UTC, TimeZone::UTC).as_deref(), Some("1. Dez."));
        let new_york = TimeZone::get("America/New_York").unwrap();
        assert_eq!(Locale::new("en-US").month_day(DEC_1_2026_UTC, new_york).as_deref(), Some("Nov 30"));
    }

    #[test]
    fn weekdays_follow_the_locale_and_the_given_time_zone() {
        // 1 December 2026 is a Tuesday.
        assert_eq!(Locale::new("en-US").weekday(DEC_1_2026_UTC, TimeZone::UTC).as_deref(), Some("Tue"));
        assert_eq!(Locale::new("tr-TR").weekday(DEC_1_2026_UTC, TimeZone::UTC).as_deref(), Some("Sal"));
        let new_york = TimeZone::get("America/New_York").unwrap();
        assert_eq!(Locale::new("en-US").weekday(DEC_1_2026_UTC, new_york).as_deref(), Some("Mon"));
    }
}
