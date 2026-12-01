use super::model::UsageRecord;
use jiff::{civil::{Date, Weekday}, tz::TimeZone, Timestamp, ToSpan, ZonedDateTime};
use serde::Serialize;
use std::collections::HashSet;

const MS_PER_DAY: i64 = 86_400_000;
const DAY_MS: f64 = MS_PER_DAY as f64;
const DAYS_PER_WEEK: f64 = 7.0;
const MS_PER_HOUR: i64 = 3_600_000;
const LAST_HOUR: i64 = MS_PER_HOUR;
const NOON: i8 = 12;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cycle {
    pub start: i64,
    pub end: i64,
}

impl Cycle {
    pub fn current(reset_at: Option<i64>, now: i64) -> Cycle {
        if let Some(r) = reset_at {
            let anchor = utc(r);
            let mut k = 0;
            while ms(&month_offset(&anchor, k)) <= now {
                k += 1;
            }
            while ms(&month_offset(&anchor, k - 1)) > now {
                k -= 1;
            }
            return Cycle { start: ms(&month_offset(&anchor, k - 1)), end: ms(&month_offset(&anchor, k)) };
        }
        let start = utc(now).date().first_of_month().to_zoned_datetime(TimeZone::UTC).expect("UTC month start");
        Cycle { start: ms(&start), end: ms(&month_offset(&start, 1)) }
    }

    pub fn previous(&self) -> Cycle {
        Cycle { start: ms(&month_offset(&utc(self.start), -1)), end: self.start }
    }
}

/// Which local days of the Cycle share out the Allowance. It is sent to the frontend as
/// "workdays" or "every-day"; the chosen Workdays stay in the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaceDays {
    Workdays(WorkdaySet),
    EveryDay,
}

impl Serialize for PaceDays {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            PaceDays::Workdays(_) => "workdays",
            PaceDays::EveryDay => "every-day",
        })
    }
}

/// The days of the week the user works on, never empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkdaySet(u8);

impl WorkdaySet {
    pub const MONDAY_TO_FRIDAY: WorkdaySet = WorkdaySet(0b0011_1110);

    /// From days of the week counted from Sunday (0) to Saturday (6). Other numbers are left out;
    /// with no day left, Monday to Friday.
    pub fn from_days(days: &[u8]) -> WorkdaySet {
        let bits = days.iter().filter(|d| **d < 7).fold(0u8, |bits, d| bits | 1 << d);
        if bits == 0 { WorkdaySet::MONDAY_TO_FRIDAY } else { WorkdaySet(bits) }
    }

    pub fn contains(self, day: Weekday) -> bool {
        self.0 & 1 << day.to_sunday_zero_offset() != 0
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    NoAllowance,
    Under,
    OnPace,
    Ahead,
    Exhausted,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pace {
    pub cycle: Cycle,
    pub used: f64,
    pub logged_aic: f64,
    pub unlogged: f64,
    pub allowance: Option<f64>,
    pub total_days: f64,
    pub elapsed_days: f64,
    pub remaining_days: f64,
    pub avg_daily: f64,
    pub weekly_avg: f64,
    pub avg_per_active_day: f64,
    pub active_days: u32,
    pub projected: f64,
    pub even_pace: Option<f64>,
    pub delta: Option<f64>,
    pub used_today: f64,
    pub last_hour: f64,
    pub daily_budget: Option<f64>,
    /// The local start of the Pace Day the Daily Budget is for, when today is not a Pace Day.
    pub budget_day: Option<i64>,
    pub pace_days: PaceDays,
    pub run_out_at: Option<i64>,
    pub status: Status,
    pub frac_used: Option<f64>,
    pub frac_elapsed: f64,
}

struct Progress {
    cycle: Cycle,
    used: f64,
    used_today: f64,
    days: DayCount,
    avg: f64,
    projected: f64,
}

struct AllowancePace {
    even_pace: Option<f64>,
    delta: Option<f64>,
    daily_budget: Option<f64>,
    budget_day: Option<i64>,
    run_out_at: Option<i64>,
    status: Status,
}

impl AllowancePace {
    fn without_allowance() -> AllowancePace {
        AllowancePace { even_pace: None, delta: None, daily_budget: None, budget_day: None, run_out_at: None, status: Status::NoAllowance }
    }
}

fn in_zone(epoch_ms: i64, zone: &TimeZone) -> ZonedDateTime {
    Timestamp::from_millisecond(epoch_ms).expect("epoch ms in range").to_zoned_datetime(zone.clone())
}

fn utc(epoch_ms: i64) -> ZonedDateTime {
    in_zone(epoch_ms, &TimeZone::UTC)
}

fn ms(t: &ZonedDateTime) -> i64 {
    t.timestamp().as_millisecond()
}

fn month_offset(anchor: &ZonedDateTime, months: i32) -> ZonedDateTime {
    anchor.checked_add(months.months()).expect("date in range")
}

fn local_start_of_day(epoch_ms: i64, zone: &TimeZone) -> i64 {
    Timestamp::from_millisecond(epoch_ms)
        .and_then(|t| t.to_zoned_datetime(zone.clone()).start_of_day())
        .map(|d| ms(&d))
        .unwrap_or(epoch_ms)
}

fn local_midday(day: Date, zone: &TimeZone) -> i64 {
    ms(&day.at(NOON, 0, 0, 0).to_zoned_datetime(zone.clone()).expect("midday in range"))
}

fn local_day_start(day: Date, zone: &TimeZone) -> i64 {
    ms(&day.to_zoned_datetime(zone.clone()).expect("day in range"))
}

fn local_date(epoch_ms: i64, zone: &TimeZone) -> Date {
    in_zone(epoch_ms, zone).date()
}

/// The local days of a Cycle: each local day whose midday falls inside the Cycle (ADR 0004).
fn cycle_days(cycle: Cycle, zone: &TimeZone) -> Vec<Date> {
    let mut day = local_date(cycle.start, zone);
    while local_midday(day, zone) < cycle.start {
        day = day.tomorrow().expect("date in range");
    }
    let mut days = Vec::new();
    while local_midday(day, zone) < cycle.end {
        days.push(day);
        day = day.tomorrow().expect("date in range");
    }
    days
}

/// Whether a local day shares out the Allowance: the single place that decides which days count.
fn is_pace_day(day: Date, pace_days: PaceDays) -> bool {
    match pace_days {
        PaceDays::EveryDay => true,
        PaceDays::Workdays(workdays) => workdays.contains(day.weekday()),
    }
}

/// How the Cycle's Pace Days fall around today: `elapsed` counts from the first day up to and
/// including today, `left` from today to the last day. Today is clamped into the Cycle, so a
/// partial first or last local day counts as the first or last day.
struct DayCount {
    total: usize,
    elapsed: usize,
    left: usize,
    /// The Pace Days of the Cycle, in order.
    pace_days: Vec<Date>,
    today: Date,
    /// Local days of the Cycle from today to the last day, whether Pace Days or not.
    local_days_left: usize,
}

impl DayCount {
    fn today_is_pace_day(&self) -> bool {
        self.pace_days.contains(&self.today)
    }

    fn next_pace_day(&self) -> Option<Date> {
        self.pace_days.iter().find(|d| **d > self.today).copied()
    }
}

fn count_days(now: i64, cycle: Cycle, zone: &TimeZone, pace_days: PaceDays) -> DayCount {
    let days = cycle_days(cycle, zone);
    let today = match (days.first(), days.last()) {
        (Some(first), Some(last)) => local_date(now, zone).clamp(*first, *last),
        _ => local_date(now, zone),
    };
    let local_days_left = days.iter().filter(|d| **d >= today).count();
    let pace_days: Vec<Date> = days.into_iter().filter(|d| is_pace_day(*d, pace_days)).collect();
    DayCount {
        total: pace_days.len(),
        elapsed: pace_days.iter().filter(|d| **d <= today).count(),
        left: pace_days.iter().filter(|d| **d >= today).count(),
        pace_days,
        today,
        local_days_left,
    }
}

#[cfg(test)]
fn days_left(now: i64, cycle: Cycle, zone: &TimeZone) -> f64 {
    count_days(now, cycle, zone, PaceDays::EveryDay).left.max(1) as f64
}

fn sum_inclusive(credits: &[&UsageRecord], from: i64, until: i64) -> f64 {
    credits.iter().filter(|r| r.ts >= from && (r.ts < until || r.ts == from)).map(|r| r.aic.unwrap_or(0.0)).sum()
}

fn first_local_day(cycle: Cycle, zone: &TimeZone) -> Date {
    let mut day = local_date(cycle.start, zone);
    while local_midday(day, zone) < cycle.start {
        day = day.tomorrow().expect("date in range");
    }
    day
}

/// Local days of the Cycle up to and including today.
fn days_elapsed(now: i64, cycle: Cycle, zone: &TimeZone) -> f64 {
    let first = first_local_day(cycle, zone);
    let today = local_date(now.min(cycle.end - 1), zone);
    let days = first.until(today).map(|span| span.get_days()).unwrap_or(0) + 1;
    days.max(0) as f64
}

fn weekly_avg(used: f64, now: i64, cycle: Cycle, zone: &TimeZone) -> f64 {
    used / (days_elapsed(now, cycle, zone) / DAYS_PER_WEEK).max(1.0)
}

/// What is left spread evenly over today, if a Pace Day, and the remaining Pace Days. On another
/// day the budget is for the next Pace Day, and counts today's spending too. With no Pace Days
/// left, the remaining local days of the Cycle share it instead.
fn daily_budget(allowance: f64, progress: &Progress, zone: &TimeZone) -> (f64, Option<i64>) {
    let days = &progress.days;
    let left_this_morning = (allowance - (progress.used - progress.used_today)).max(0.0);
    match days.next_pace_day() {
        _ if days.left == 0 => (left_this_morning / days.local_days_left.max(1) as f64, None),
        Some(next) if !days.today_is_pace_day() => {
            let left_now = (allowance - progress.used).max(0.0);
            (left_now / days.left as f64, Some(local_day_start(next, zone).max(progress.cycle.start)))
        }
        _ => (left_this_morning / days.left as f64, None),
    }
}

fn allowance_pace(allowance: f64, progress: &Progress, zone: &TimeZone, tolerance: f64) -> AllowancePace {
    let used = progress.used;
    let days = &progress.days;
    let exp = allowance * days.elapsed as f64 / days.total.max(1) as f64;
    let status = if used >= allowance {
        Status::Exhausted
    } else if (used - exp).abs() <= allowance * tolerance {
        Status::OnPace
    } else if used > exp {
        Status::Ahead
    } else {
        Status::Under
    };
    // Spending the daily average on each Pace Day, the Allowance runs out during the n-th one.
    let run_out_at = (progress.avg > 0.0 && progress.projected > allowance && used < allowance)
        .then(|| (allowance / progress.avg).ceil() as usize)
        .and_then(|n| days.pace_days.get(n.saturating_sub(1)))
        .map(|day| local_day_start(*day, zone).max(progress.cycle.start));
    let (daily_budget, budget_day) = daily_budget(allowance, progress, zone);
    AllowancePace {
        even_pace: Some(exp),
        delta: Some(used - exp),
        daily_budget: Some(daily_budget),
        budget_day,
        run_out_at,
        status,
    }
}

pub fn compute(
    pace_days: PaceDays,
    records: &[UsageRecord],
    cycle: Cycle,
    allowance: Option<f64>,
    reported_used: Option<f64>,
    now: i64,
    tolerance: f64,
) -> Pace {
    compute_in(&TimeZone::system(), pace_days, records, cycle, allowance, reported_used, now, tolerance)
}

#[allow(clippy::too_many_arguments)]
fn compute_in(
    zone: &TimeZone,
    pace_days: PaceDays,
    records: &[UsageRecord],
    cycle: Cycle,
    allowance: Option<f64>,
    reported_used: Option<f64>,
    now: i64,
    tolerance: f64,
) -> Pace {
    let credits: Vec<&UsageRecord> = records.iter().filter(|r| r.aic.is_some()).collect();
    let now_c = now.clamp(cycle.start, cycle.end);
    let logged_aic = sum_inclusive(&credits, cycle.start, now_c);
    let used = logged_aic.max(reported_used.unwrap_or(0.0));
    let days = count_days(now_c, cycle, zone, pace_days);
    let total = days.total as f64;
    let elapsed = days.elapsed as f64;
    // Time until the Cycle resets, for "resets in N days"; pace itself counts whole days.
    let remaining = ((cycle.end - now) as f64 / DAY_MS).clamp(0.0, (cycle.end - cycle.start) as f64 / DAY_MS);
    let avg = used / elapsed.max(1.0);
    let projected = used + avg * (days.total - days.elapsed) as f64;

    let active: HashSet<i64> = credits
        .iter()
        .filter(|r| r.ts >= cycle.start && r.ts < now_c && r.aic.unwrap_or(0.0) > 0.0)
        .map(|r| local_start_of_day(r.ts, zone))
        .collect();

    let today_start = local_start_of_day(now, zone).max(cycle.start);
    let used_today = sum_inclusive(&credits, today_start, now);
    let last_hour: f64 = credits
        .iter()
        .filter(|r| !r.legacy && r.ts > now - LAST_HOUR && r.ts <= now)
        .map(|r| r.aic.unwrap_or(0.0))
        .sum();

    let allowance = allowance.filter(|a| *a > 0.0);
    let progress = Progress { cycle, used, used_today, days, avg, projected };
    let pace = match allowance {
        Some(a) => allowance_pace(a, &progress, zone, tolerance),
        None => AllowancePace::without_allowance(),
    };
    Pace {
        cycle,
        used,
        logged_aic,
        unlogged: (used - logged_aic).max(0.0),
        allowance,
        total_days: total,
        elapsed_days: elapsed,
        remaining_days: remaining,
        avg_daily: avg,
        weekly_avg: weekly_avg(used, now, cycle, zone),
        avg_per_active_day: if active.is_empty() { 0.0 } else { used / active.len() as f64 },
        active_days: active.len() as u32,
        projected,
        even_pace: pace.even_pace,
        delta: pace.delta,
        used_today,
        last_hour,
        daily_budget: pace.daily_budget,
        budget_day: pace.budget_day,
        pace_days,
        run_out_at: pace.run_out_at,
        status: pace.status,
        frac_used: allowance.map(|b| used / b),
        frac_elapsed: if total > 0.0 { elapsed / total } else { 0.0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{epoch_ms, Client};

    fn ms(s: &str) -> i64 {
        epoch_ms(s).unwrap()
    }
    fn nov() -> Cycle {
        Cycle { start: ms("2026-11-01T00:00:00Z"), end: ms("2026-12-01T00:00:00Z") }
    }
    fn rec(id: &str, ts: &str, aic: Option<f64>) -> UsageRecord {
        let mut r = UsageRecord::new(id.into(), ms(ts), Client::CopilotCli, "m");
        r.aic = aic;
        r
    }
    const TOLERANCE: f64 = 0.05;
    const EVERY: PaceDays = PaceDays::EveryDay;
    const WORKDAYS: PaceDays = PaceDays::Workdays(WorkdaySet::MONDAY_TO_FRIDAY);
    fn zone_named(name: &str) -> TimeZone {
        TimeZone::get(name).unwrap()
    }
    fn local(civil: &str, zone: &TimeZone) -> i64 {
        civil.parse::<jiff::civil::DateTime>().unwrap().to_zoned_datetime(zone.clone()).unwrap().timestamp().as_millisecond()
    }

    #[test]
    fn cycle_from_reset_date() {
        let now = ms("2026-11-20T12:00:00Z");
        assert_eq!(Cycle::current(Some(ms("2026-12-01T00:00:00Z")), now), nov());
        assert_eq!(Cycle::current(Some(ms("2026-11-01T00:00:00Z")), now), nov());
        assert_eq!(Cycle::current(None, now), nov());
        assert_eq!(nov().previous().start, ms("2026-10-01T00:00:00Z"));
    }

    #[test]
    fn cycle_keeps_the_reset_time_and_clamps_to_month_end() {
        let c = Cycle::current(Some(ms("2026-12-01T05:30:00Z")), ms("2026-12-10T00:00:00Z"));
        assert_eq!(c, Cycle { start: ms("2026-12-01T05:30:00Z"), end: ms("2027-01-01T05:30:00Z") });

        // A reset on the 31st clamps to the last day of a shorter month, and returns to the 31st afterwards.
        let jan31 = ms("2027-01-31T00:00:00Z");
        let c = Cycle::current(Some(jan31), ms("2027-02-15T00:00:00Z"));
        assert_eq!(c, Cycle { start: ms("2027-01-31T00:00:00Z"), end: ms("2027-02-28T00:00:00Z") });
        let c = Cycle::current(Some(jan31), ms("2027-03-15T00:00:00Z"));
        assert_eq!(c, Cycle { start: ms("2027-02-28T00:00:00Z"), end: ms("2027-03-31T00:00:00Z") });

        // A stale reset of 31 March, viewed on 15 June.
        let c = Cycle::current(Some(ms("2027-03-31T00:00:00Z")), ms("2027-06-15T00:00:00Z"));
        assert_eq!(c, Cycle { start: ms("2027-05-31T00:00:00Z"), end: ms("2027-06-30T00:00:00Z") });

        assert_eq!(Cycle { start: ms("2027-03-31T00:00:00Z"), end: 0 }.previous().start, ms("2027-02-28T00:00:00Z"));
        // Without a reset date: the UTC calendar month, whatever the local time zone.
        assert_eq!(Cycle::current(None, ms("2026-11-30T23:59:59Z")), nov());
    }

    #[test]
    fn local_start_of_day_is_a_local_midnight() {
        let zone = TimeZone::system();
        for t in ["2026-11-21T12:00:00Z", "2026-03-29T00:30:00Z", "2026-11-01T09:45:00Z", "2026-06-30T23:59:59Z"] {
            let now = ms(t);
            let start = local_start_of_day(now, &zone);
            assert!(start <= now && now - start < 25 * MS_PER_HOUR, "{t}");
            assert_eq!(local_start_of_day(start, &zone), start, "{t}: idempotent");
            assert!(local_start_of_day(start - 1, &zone) < start, "{t}: the instant before is yesterday");
        }
    }

    #[test]
    fn ahead_of_pace_projects_run_out() {
        let records: Vec<_> = (0..15).map(|i| rec(&i.to_string(), &format!("2026-11-{:02}T10:00:00Z", i + 1), Some(40.0))).collect();
        // Late on 15 November: 15 days elapsed, including today, and 15 to go.
        let p = compute_in(&TimeZone::UTC, EVERY, &records, nov(), Some(1000.0), None, ms("2026-11-15T23:00:00Z"), TOLERANCE);
        assert_eq!(p.status, Status::Ahead);
        assert_eq!(p.used, 600.0);
        assert_eq!(p.elapsed_days, 15.0);
        assert_eq!(p.total_days, 30.0);
        assert_eq!(p.avg_daily, 40.0);
        assert_eq!(p.projected, 1200.0);
        assert_eq!(p.even_pace, Some(500.0));
        assert_eq!(p.delta, Some(100.0));
        assert_eq!(p.active_days, 15);
        // At 40 a day the 25th day, 25 November, spends the last of the 1000.
        assert_eq!(p.run_out_at, Some(ms("2026-11-25T00:00:00Z")));
    }

    #[test]
    fn weekly_avg_is_used_over_the_weeks_elapsed_with_a_one_week_minimum() {
        let zone = zone_named("UTC");
        let r = [rec("a", "2026-11-01T10:00:00Z", Some(70.0))];
        let weekly = |civil: &str, reported: Option<f64>| {
            compute_in(&zone, EVERY, &r, nov(), Some(1000.0), reported, local(civil, &zone), TOLERANCE).weekly_avg
        };
        // Day 2 of the Cycle: divided by one week, not two days.
        assert_eq!(weekly("2026-11-02T09:00:00", None), 70.0);
        // Day 14: two weeks.
        assert_eq!(weekly("2026-11-14T09:00:00", None), 35.0);
        // Day 21: three weeks.
        assert_eq!(weekly("2026-11-21T23:00:00", None), 70.0 / 3.0);
        // GitHub's reported usage above Logged AIC is used instead.
        assert_eq!(weekly("2026-11-14T09:00:00", Some(140.0)), 70.0);
    }

    #[test]
    fn weekly_avg_counts_local_days_of_the_cycle() {
        // In Auckland the first local day of the November Cycle is 2 November (its midday is in the Cycle).
        let zone = zone_named("Pacific/Auckland");
        let r = [rec("a", "2026-11-02T10:00:00Z", Some(140.0))];
        let p = compute_in(&zone, EVERY, &r, nov(), None, None, local("2026-11-15T09:00:00", &zone), TOLERANCE);
        assert_eq!(p.weekly_avg, 70.0);
    }

    #[test]
    fn statuses_and_tolerance() {
        let now = ms("2026-11-16T00:00:00Z");
        let st = |used: f64, allowance: Option<f64>| {
            compute(EVERY, &[rec("a", "2026-11-02T00:00:00Z", Some(used))], nov(), allowance, None, now, TOLERANCE).status
        };
        assert_eq!(st(510.0, Some(1000.0)), Status::OnPace);
        assert_eq!(st(200.0, Some(1000.0)), Status::Under);
        assert_eq!(st(1000.0, Some(1000.0)), Status::Exhausted);
        assert_eq!(st(10.0, None), Status::NoAllowance);
    }

    #[test]
    fn reported_counter_wins_when_higher() {
        let r = [rec("a", "2026-11-10T00:00:00Z", Some(10.0))];
        let now = ms("2026-11-16T00:00:00Z");
        assert_eq!(compute(EVERY, &r, nov(), Some(100.0), Some(25.0), now, TOLERANCE).used, 25.0);
        assert_eq!(compute(EVERY, &r, nov(), Some(100.0), Some(3.0), now, TOLERANCE).used, 10.0);
    }

    #[test]
    fn days_left_counts_local_days_whose_midday_is_in_the_cycle() {
        let cases = [
            ("UTC", "2026-11-30T11:00:00", 1.0),
            ("Europe/Istanbul", "2026-11-30T14:00:00", 1.0),
            ("Europe/Istanbul", "2026-11-21T15:00:00", 10.0),
            ("America/Los_Angeles", "2026-11-30T03:00:00", 1.0),
            ("America/Los_Angeles", "2026-10-31T17:30:00", 30.0),
            ("Pacific/Auckland", "2026-11-01T13:30:00", 30.0),
            ("Pacific/Auckland", "2026-11-15T12:00:00", 17.0),
            ("Pacific/Auckland", "2026-11-30T10:00:00", 2.0),
            ("Pacific/Auckland", "2026-12-01T10:00:00", 1.0),
            ("Pacific/Kiritimati", "2026-11-01T14:30:00", 30.0),
            ("Pacific/Kiritimati", "2026-11-15T12:00:00", 17.0),
            ("Pacific/Kiritimati", "2026-11-30T10:00:00", 2.0),
            ("Pacific/Kiritimati", "2026-12-01T10:00:00", 1.0),
        ];
        for (name, civil, days) in cases {
            let zone = zone_named(name);
            assert_eq!(days_left(local(civil, &zone), nov(), &zone), days, "{name} {civil}");
        }
    }

    #[test]
    fn daily_budget_is_what_is_left_over_the_days_left_in_each_zone() {
        let record = [rec("a", "2026-11-05T10:00:00Z", Some(100.0))];
        let budget = |name: &str, civil: &str| {
            let zone = zone_named(name);
            let now = local(civil, &zone);
            compute_in(&zone, EVERY, &record, nov(), Some(300.0), None, now, TOLERANCE).daily_budget
        };
        assert_eq!(budget("UTC", "2026-11-30T11:00:00"), Some(200.0));
        assert_eq!(budget("Europe/Istanbul", "2026-11-30T14:00:00"), Some(200.0));
        assert_eq!(budget("Europe/Istanbul", "2026-11-21T15:00:00"), Some(20.0));
    }

    #[test]
    fn daily_budget_counts_today_on_the_local_clock() {
        let zone = zone_named("Europe/Istanbul");
        let mut today = rec("today", "2026-01-01T00:00:00Z", Some(7.0));
        today.ts = local("2026-11-22T00:30:00", &zone);
        let mut yesterday = rec("yesterday", "2026-01-01T00:00:00Z", Some(20.0));
        yesterday.ts = local("2026-11-21T23:30:00", &zone);
        let p = compute_in(&zone, EVERY, &[today, yesterday], nov(), Some(300.0), None, local("2026-11-22T01:00:00", &zone), TOLERANCE);
        assert_eq!((p.used, p.used_today), (27.0, 7.0));
        assert_eq!(p.daily_budget, Some(280.0 / 9.0));
    }

    #[test]
    fn daily_budget_on_the_first_local_day_of_a_utc_cycle() {
        let zone = zone_named("America/Los_Angeles");
        let r = [rec("oct", "2026-10-31T23:50:00Z", Some(50.0)), rec("nov", "2026-11-01T00:10:00Z", Some(6.0))];
        let p = compute_in(&zone, EVERY, &r, nov(), Some(300.0), None, ms("2026-11-01T00:30:00Z"), TOLERANCE);
        assert_eq!((p.used, p.used_today), (6.0, 6.0));
        assert_eq!(p.daily_budget, Some(10.0));
    }

    fn even_pace_at(zone: &TimeZone, now: i64) -> Option<f64> {
        compute_in(zone, EVERY, &[], nov(), Some(300.0), None, now, TOLERANCE).even_pace
    }

    #[test]
    fn even_pace_grows_by_a_days_share_at_local_midnight_in_utc() {
        let zone = TimeZone::UTC;
        // 16 November is the 16th of 30 days: 300 × 16 ÷ 30.
        assert_eq!(even_pace_at(&zone, local("2026-11-16T00:05:00", &zone)), Some(160.0));
        assert_eq!(even_pace_at(&zone, local("2026-11-16T23:55:00", &zone)), Some(160.0));
        assert_eq!(even_pace_at(&zone, local("2026-11-17T00:00:00", &zone)), Some(170.0));
        assert_eq!(even_pace_at(&zone, local("2026-11-01T00:00:00", &zone)), Some(10.0));
        assert_eq!(even_pace_at(&zone, local("2026-11-30T23:59:00", &zone)), Some(300.0));
    }

    #[test]
    fn even_pace_steps_at_local_midnight_where_the_first_and_last_local_days_are_partial() {
        // UTC+14: the Cycle starts at 14:00 on 1 November and ends at 14:00 on 1 December, local time.
        // By the local-midday rule its days are 2 November to 1 December.
        let zone = zone_named("Pacific/Kiritimati");
        let at = |civil: &str| even_pace_at(&zone, local(civil, &zone));
        assert_eq!(at("2026-11-01T14:30:00"), Some(10.0), "the partial first day counts as the first day");
        assert_eq!(at("2026-11-02T00:05:00"), Some(10.0));
        assert_eq!(at("2026-11-02T23:55:00"), Some(10.0));
        assert_eq!(at("2026-11-03T00:00:00"), Some(20.0));
        assert_eq!(at("2026-11-30T23:55:00"), Some(290.0));
        assert_eq!(at("2026-12-01T00:00:00"), Some(300.0));

        // UTC−8: the Cycle runs from 17:00 on 31 October to 16:00 on 30 November; its days are 1 to 30 November.
        let zone = zone_named("America/Los_Angeles");
        let at = |civil: &str| even_pace_at(&zone, local(civil, &zone));
        assert_eq!(at("2026-10-31T18:00:00"), Some(10.0), "the partial first day counts as the first day");
        assert_eq!(at("2026-11-16T00:05:00"), Some(160.0));
        assert_eq!(at("2026-11-16T23:55:00"), Some(160.0));
        assert_eq!(at("2026-11-17T00:00:00"), Some(170.0));
        assert_eq!(at("2026-11-30T15:00:00"), Some(300.0));
    }

    #[test]
    fn pace_status_compares_against_the_days_even_pace_all_day() {
        let zone = TimeZone::UTC;
        let status = |used: f64, civil: &str| {
            compute_in(&zone, EVERY, &[rec("a", "2026-11-02T00:00:00Z", Some(used))], nov(), Some(300.0), None, local(civil, &zone), TOLERANCE).status
        };
        // Even Pace is 160 all of 16 November; the tolerance is 15.
        assert_eq!(status(175.0, "2026-11-16T00:05:00"), Status::OnPace);
        assert_eq!(status(175.0, "2026-11-16T23:55:00"), Status::OnPace);
        assert_eq!(status(176.0, "2026-11-16T12:00:00"), Status::Ahead);
        assert_eq!(status(144.0, "2026-11-16T12:00:00"), Status::Under);
        assert_eq!(status(175.0, "2026-11-15T23:55:00"), Status::Ahead, "Even Pace was 150 the day before");
    }

    #[test]
    fn last_hour_leaves_out_legacy_totals() {
        let now = ms("2026-11-20T12:00:00Z");
        let ten_minutes_ago = "2026-11-20T11:50:00Z";
        let per_call = rec("call", ten_minutes_ago, Some(3.0));
        let mut legacy = rec("legacy", ten_minutes_ago, Some(50.0));
        legacy.legacy = true;
        let p = compute(EVERY, &[per_call.clone(), legacy.clone()], nov(), None, None, now, TOLERANCE);
        assert_eq!(p.last_hour, 3.0);
        assert_eq!(p.used, 53.0);
        assert_eq!(compute(EVERY, &[legacy], nov(), None, None, now, TOLERANCE).last_hour, 0.0);
    }

    #[test]
    fn local_start_of_day_is_zone_aware() {
        let zone = zone_named("Pacific/Kiritimati");
        assert_eq!(local_start_of_day(ms("2026-11-30T12:00:00Z"), &zone), ms("2026-11-30T10:00:00Z"));
    }

    // November 2026: the 1st is a Sunday, so its 21 Workdays are 2–6, 9–13, 16–20, 23–27 and 30 November.
    const WORKDAY_ALLOWANCE: f64 = 210.0;

    fn workday_pace(zone: &TimeZone, records: &[UsageRecord], cycle: Cycle, civil: &str) -> Pace {
        compute_in(zone, WORKDAYS, records, cycle, Some(WORKDAY_ALLOWANCE), None, local(civil, zone), TOLERANCE)
    }

    #[test]
    fn even_pace_on_workdays_is_flat_at_the_weekend_and_steps_up_at_monday_midnight() {
        let zone = TimeZone::UTC;
        let at = |civil: &str| workday_pace(&zone, &[], nov(), civil).even_pace;
        assert_eq!(at("2026-11-01T12:00:00"), Some(0.0), "the Cycle starts on a Sunday");
        assert_eq!(at("2026-11-02T00:00:00"), Some(10.0));
        assert_eq!(at("2026-11-06T23:59:00"), Some(50.0));
        assert_eq!(at("2026-11-07T12:00:00"), Some(50.0), "Saturday equals Friday");
        assert_eq!(at("2026-11-08T23:59:00"), Some(50.0), "Sunday equals Friday");
        assert_eq!(at("2026-11-09T00:00:00"), Some(60.0));
        assert_eq!(at("2026-11-30T23:59:00"), Some(WORKDAY_ALLOWANCE));
        assert_eq!(workday_pace(&zone, &[], nov(), "2026-11-09T00:00:00").total_days, 21.0);
    }

    #[test]
    fn weekend_spending_counts_toward_used_and_lowers_mondays_daily_budget() {
        let zone = TimeZone::UTC;
        let saturday = [rec("sat", "2026-11-07T10:00:00Z", Some(30.0))];
        // Monday 9 November: 16 Workdays are left, today included.
        let quiet = workday_pace(&zone, &[], nov(), "2026-11-09T10:00:00");
        let busy = workday_pace(&zone, &saturday, nov(), "2026-11-09T10:00:00");
        assert_eq!(quiet.daily_budget, Some(210.0 / 16.0));
        assert_eq!(busy.used, 30.0);
        assert_eq!(busy.daily_budget, Some(180.0 / 16.0));
        assert_eq!(busy.budget_day, None, "a Workday's budget is for today");
    }

    #[test]
    fn on_a_day_that_is_not_a_workday_the_budget_is_for_the_next_workday() {
        let zone = TimeZone::UTC;
        let r = [rec("fri", "2026-11-06T10:00:00Z", Some(40.0)), rec("sat", "2026-11-07T09:00:00Z", Some(20.0))];
        let p = workday_pace(&zone, &r, nov(), "2026-11-07T12:00:00");
        assert_eq!(p.budget_day, Some(ms("2026-11-09T00:00:00Z")), "Monday");
        // Spending so far, Saturday's too, spread over the 16 Workdays from Monday.
        assert_eq!(p.daily_budget, Some(150.0 / 16.0));
        // The Cycle starts on a Sunday: the budget is for Monday 2 November.
        let p = workday_pace(&zone, &[], nov(), "2026-11-01T12:00:00");
        assert_eq!((p.budget_day, p.daily_budget), (Some(ms("2026-11-02T00:00:00Z")), Some(10.0)));
    }

    #[test]
    fn with_no_workdays_left_the_daily_budget_falls_back_to_the_days_left() {
        // A Cycle that ends on Sunday 1 November; today is Saturday 31 October.
        let zone = TimeZone::UTC;
        let cycle = Cycle { start: ms("2026-10-02T00:00:00Z"), end: ms("2026-11-02T00:00:00Z") };
        let r = [rec("thu", "2026-10-29T10:00:00Z", Some(110.0)), rec("sat", "2026-10-31T09:00:00Z", Some(5.0))];
        let p = workday_pace(&zone, &r, cycle, "2026-10-31T12:00:00");
        assert_eq!(p.budget_day, None);
        assert_eq!(p.daily_budget, Some(100.0 / 2.0), "what was left this morning over Saturday and Sunday");
    }

    #[test]
    fn avg_per_workday_projects_and_runs_out_over_the_remaining_workdays() {
        let zone = TimeZone::UTC;
        // 10 AIC on each of 1–7 November: Sunday, five Workdays, Saturday.
        let r: Vec<_> = (1..=7).map(|d| rec(&d.to_string(), &format!("2026-11-{d:02}T10:00:00Z"), Some(10.0))).collect();
        let p = workday_pace(&zone, &r, nov(), "2026-11-07T23:00:00");
        assert_eq!((p.used, p.elapsed_days), (70.0, 5.0));
        assert_eq!(p.avg_daily, 14.0, "Used over the 5 Workdays elapsed");
        assert_eq!(p.projected, 70.0 + 14.0 * 16.0, "the average on each of the 16 Workdays left");
        // At 14 a Workday the 15th Workday, Friday 20 November, spends the last of the 210.
        assert_eq!(p.run_out_at, Some(ms("2026-11-20T00:00:00Z")));
        // On the Sunday the Cycle starts, no Workday has elapsed: the average divides by at least 1.
        let p = workday_pace(&zone, &r[..1], nov(), "2026-11-01T23:00:00");
        assert_eq!((p.elapsed_days, p.avg_daily), (0.0, 10.0));
    }

    #[test]
    fn workday_sets_hold_the_chosen_days_of_the_week() {
        let sun_to_thu = WorkdaySet::from_days(&[0, 1, 2, 3, 4]);
        assert!(sun_to_thu.contains(Weekday::Sunday));
        assert!(sun_to_thu.contains(Weekday::Thursday));
        assert!(!sun_to_thu.contains(Weekday::Friday));
        assert!(!sun_to_thu.contains(Weekday::Saturday));
        assert_eq!(WorkdaySet::from_days(&[1, 2, 3, 4, 5]), WorkdaySet::MONDAY_TO_FRIDAY);
        assert_eq!(WorkdaySet::from_days(&[]), WorkdaySet::MONDAY_TO_FRIDAY, "no days falls back to Monday to Friday");
        assert_eq!(WorkdaySet::from_days(&[7, 9]), WorkdaySet::MONDAY_TO_FRIDAY);
    }

    #[test]
    fn sunday_to_thursday_is_flat_on_friday_and_saturday_and_budgets_for_sunday() {
        // November 2026 has 22 days from Sunday to Thursday: 5 Sundays, 5 Mondays and 4 each of Tuesday to Thursday.
        let zone = TimeZone::UTC;
        let days = PaceDays::Workdays(WorkdaySet::from_days(&[0, 1, 2, 3, 4]));
        let at = |civil: &str| compute_in(&zone, days, &[], nov(), Some(220.0), None, local(civil, &zone), TOLERANCE);
        assert_eq!(at("2026-11-01T12:00:00").even_pace, Some(10.0), "the Cycle starts on a Workday, Sunday");
        assert_eq!(at("2026-11-05T23:59:00").even_pace, Some(50.0), "Thursday");
        assert_eq!(at("2026-11-06T12:00:00").even_pace, Some(50.0), "Friday equals Thursday");
        assert_eq!(at("2026-11-07T23:59:00").even_pace, Some(50.0), "Saturday equals Thursday");
        assert_eq!(at("2026-11-08T00:00:00").even_pace, Some(60.0), "steps up on Sunday");
        let friday = at("2026-11-06T12:00:00");
        assert_eq!(friday.total_days, 22.0);
        assert_eq!(friday.budget_day, Some(ms("2026-11-08T00:00:00Z")), "the next Workday is Sunday");
        assert_eq!(friday.daily_budget, Some(220.0 / 17.0), "over the 17 Workdays from Sunday 8 November");
        assert_eq!(at("2026-11-08T12:00:00").budget_day, None, "Sunday's budget is for today");
    }

    #[test]
    fn a_four_day_week_spreads_the_allowance_over_four_days_a_week() {
        // Monday to Thursday: 5 Mondays and 4 each of Tuesday to Thursday in November 2026.
        let zone = TimeZone::UTC;
        let days = PaceDays::Workdays(WorkdaySet::from_days(&[1, 2, 3, 4]));
        let at = |civil: &str| compute_in(&zone, days, &[], nov(), Some(170.0), None, local(civil, &zone), TOLERANCE);
        assert_eq!(at("2026-11-05T12:00:00").total_days, 17.0);
        assert_eq!(at("2026-11-06T12:00:00").even_pace, Some(40.0), "Friday is not a Workday");
        assert_eq!(at("2026-11-06T12:00:00").budget_day, Some(ms("2026-11-09T00:00:00Z")), "Monday");
    }

    #[test]
    fn weekly_avg_is_the_same_whatever_the_pace_days() {
        let zone = TimeZone::UTC;
        let r = [rec("a", "2026-11-07T10:00:00Z", Some(70.0))];
        let now = local("2026-11-14T09:00:00", &zone);
        let weekly = |days| compute_in(&zone, days, &r, nov(), Some(300.0), Some(140.0), now, TOLERANCE).weekly_avg;
        assert_eq!(weekly(WORKDAYS), 70.0);
        assert_eq!(weekly(EVERY), 70.0);
    }

    #[test]
    fn workdays_are_counted_on_local_days_where_the_first_and_last_local_days_are_partial() {
        // UTC+14: the Cycle's local days are Monday 2 November to Tuesday 1 December, 22 Workdays.
        let zone = zone_named("Pacific/Kiritimati");
        let allowance = 220.0;
        let at = |civil: &str| compute_in(&zone, WORKDAYS, &[], nov(), Some(allowance), None, local(civil, &zone), TOLERANCE);
        let first = at("2026-11-01T14:30:00");
        assert_eq!(first.total_days, 22.0);
        assert_eq!(first.even_pace, Some(10.0), "the partial Sunday counts as Monday 2 November, the first day");
        assert_eq!((first.daily_budget, first.budget_day), (Some(10.0), None));
        assert_eq!(at("2026-11-07T12:00:00").even_pace, Some(50.0), "the local Saturday");
        assert_eq!(at("2026-12-01T10:00:00").even_pace, Some(allowance), "the partial last day is a Workday");
        assert_eq!(at("2026-12-01T10:00:00").daily_budget, Some(allowance));

        // UTC−8: the Cycle starts at 17:00 on Saturday 31 October; its local days are 1 to 30 November.
        let zone = zone_named("America/Los_Angeles");
        let p = compute_in(&zone, WORKDAYS, &[], nov(), Some(WORKDAY_ALLOWANCE), None, local("2026-10-31T18:00:00", &zone), TOLERANCE);
        assert_eq!((p.total_days, p.even_pace), (21.0, Some(0.0)), "the partial first day counts as Sunday 1 November");
        assert_eq!(p.budget_day, Some(local("2026-11-02T00:00:00", &zone)));
        assert_eq!(p.daily_budget, Some(10.0));
        let p = compute_in(&zone, WORKDAYS, &[], nov(), Some(WORKDAY_ALLOWANCE), None, local("2026-11-30T15:00:00", &zone), TOLERANCE);
        assert_eq!(p.even_pace, Some(WORKDAY_ALLOWANCE), "the last local day is Monday 30 November");
    }
}
