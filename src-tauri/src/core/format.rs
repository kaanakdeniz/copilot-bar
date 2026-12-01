const TWO_DECIMALS_BELOW: f64 = 10.0;
const ONE_DECIMAL_BELOW: f64 = 99.95;
const THOUSANDS_GROUP: usize = 3;
const PERCENT: f64 = 100.0;

/// How one locale writes numbers: its separators and where the percent sign goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberStyle {
    pub decimal: String,
    pub group: String,
    pub percent_prefix: String,
    pub percent_suffix: String,
}

impl Default for NumberStyle {
    /// en-US, used when the locale cannot be read.
    fn default() -> Self {
        NumberStyle { decimal: ".".into(), group: ",".into(), percent_prefix: String::new(), percent_suffix: "%".into() }
    }
}

pub fn fmt_aic(v: f64, style: &NumberStyle) -> String {
    let a = v.abs();
    let body = if a == 0.0 {
        "0".to_string()
    } else if a < TWO_DECIMALS_BELOW {
        localise(&format!("{a:.2}"), style)
    } else if a < ONE_DECIMAL_BELOW {
        localise(&format!("{a:.1}"), style)
    } else {
        group_thousands(&format!("{a:.0}"), &style.group)
    };
    if v < 0.0 { format!("-{body}") } else { body }
}

pub fn fmt_pct(fraction: f64, style: &NumberStyle) -> String {
    let whole = group_thousands(&format!("{:.0}", fraction * PERCENT), &style.group);
    format!("{}{whole}{}", style.percent_prefix, style.percent_suffix)
}

pub fn fmt_days(days: i64) -> String {
    if days == 1 { "1 day".into() } else { format!("{days} days") }
}

fn localise(plain: &str, style: &NumberStyle) -> String {
    match plain.split_once('.') {
        Some((whole, fraction)) => format!("{}{}{fraction}", group_thousands(whole, &style.group), style.decimal),
        None => group_thousands(plain, &style.group),
    }
}

fn group_thousands(digits: &str, separator: &str) -> String {
    let (sign, digits) = digits.strip_prefix('-').map_or(("", digits), |d| ("-", d));
    let mut out = String::with_capacity(digits.len() + digits.len() / THOUSANDS_GROUP * separator.len());
    out.push_str(sign);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % THOUSANDS_GROUP == 0 {
            out.push_str(separator);
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en_us() -> NumberStyle {
        NumberStyle::default()
    }

    fn tr_tr() -> NumberStyle {
        NumberStyle { decimal: ",".into(), group: ".".into(), percent_prefix: "%".into(), percent_suffix: String::new() }
    }

    fn de_de() -> NumberStyle {
        NumberStyle { decimal: ",".into(), group: ".".into(), percent_prefix: String::new(), percent_suffix: "\u{a0}%".into() }
    }

    fn fmt_aic_en(v: f64) -> String {
        fmt_aic(v, &en_us())
    }

    #[test]
    fn aic_follows_the_locale_separators() {
        assert_eq!(fmt_aic(1234.56, &tr_tr()), "1.235");
        assert_eq!(fmt_aic(1234567.0, &de_de()), "1.234.567");
        assert_eq!(fmt_aic(1.5, &tr_tr()), "1,50");
        assert_eq!(fmt_aic(42.31, &de_de()), "42,3");
        assert_eq!(fmt_aic(-2500.0, &tr_tr()), "-2.500");
        assert_eq!(fmt_aic(12250.0, &en_us()), "12,250");
    }

    #[test]
    fn percent_follows_the_locale_pattern() {
        assert_eq!(fmt_pct(0.42, &en_us()), "42%");
        assert_eq!(fmt_pct(0.42, &tr_tr()), "%42");
        assert_eq!(fmt_pct(0.42, &de_de()), "42\u{a0}%");
        assert_eq!(fmt_pct(12.346, &tr_tr()), "%1.235");
    }

    #[test]
    fn aic_precision_follows_the_size_of_the_value() {
        assert_eq!(fmt_aic_en(0.0), "0");
        assert_eq!(fmt_aic_en(1.5), "1.50");
        assert_eq!(fmt_aic_en(9.5), "9.50");
        assert_eq!(fmt_aic_en(12.26), "12.3");
        assert_eq!(fmt_aic_en(99.94), "99.9");
    }

    #[test]
    fn aic_that_rounds_to_one_hundred_reads_as_one_hundred() {
        assert_eq!(fmt_aic_en(99.96), "100");
        assert_eq!(fmt_aic_en(100.0), "100");
    }

    #[test]
    fn aic_groups_thousands_and_keeps_the_sign() {
        assert_eq!(fmt_aic_en(999.4), "999");
        assert_eq!(fmt_aic_en(12250.0), "12,250");
        assert_eq!(fmt_aic_en(1234567.0), "1,234,567");
        assert_eq!(fmt_aic_en(-2500.0), "-2,500");
    }

    #[test]
    fn day_counts_pluralise() {
        assert_eq!(fmt_days(0), "0 days");
        assert_eq!(fmt_days(1), "1 day");
        assert_eq!(fmt_days(2), "2 days");
    }
}
