//! The schedules of the Cron tools (F12 R73): a 5-field cron expression read in local time, its
//! next match, the words a person reads for it, and when a job runs, with the fixed offset of
//! each job (chunk-exx1vgs0.js `Y0e`, `VHn`, `f7`; chunk-y73b3xje.js `Omo`, `_Jo`, `XFa`, `KHn`;
//! chunk-mp8kdwgt.js `uqe`).

use std::collections::BTreeSet;

use time::{Date, Month, PrimitiveDateTime, Time};

use super::turn::is_whitespace;

/// The local time zone a schedule is read in: the offset of local time from UTC, in
/// milliseconds, at a UTC instant in milliseconds since the Unix epoch.
pub type Zone<'a> = &'a dyn Fn(i64) -> i64;

/// How long a recurring job lives (chunk-y73b3xje.js `ybe.recurringMaxAgeMs`): 30 days.
pub const MAX_AGE_MS: i64 = 2_592_000_000;
/// How many jobs a Session may hold (chunk-rz4hgjf2.js `F`).
pub const MAX_JOBS: usize = 50;

const MINUTE: i64 = 60_000;
const RANGES: [(u64, u64); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 6)];
const MONTH_DAYS: [u64; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The values each field of a valid expression matches, in ascending order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    minute: BTreeSet<u64>,
    hour: BTreeSet<u64>,
    day_of_month: BTreeSet<u64>,
    month: BTreeSet<u64>,
    day_of_week: BTreeSet<u64>,
}

/// The fields of `cron` split at runs of whitespace, as the comparator splits them.
fn fields(cron: &str) -> Vec<&str> {
    cron.trim_matches(is_whitespace)
        .split(is_whitespace)
        .filter(|field| !field.is_empty())
        .collect()
}

/// A run of ASCII digits as a number; a number too large for 64 bits stays above every bound.
fn number(text: &str) -> Option<u64> {
    (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().unwrap_or(u64::MAX))
}

/// One field's values between `min` and `max`: `*`, `*/step`, `a-b`, `a-b/step` or a number, in
/// a comma-separated list. A day of the week may be written 7 for Sunday.
fn field(text: &str, (min, max): (u64, u64)) -> Option<BTreeSet<u64>> {
    let week = (min, max) == (0, 6);
    let mut values = BTreeSet::new();
    let mut add = |from: u64, to: u64, step: u64| {
        let mut value = from;
        while value <= to {
            values.insert(if week && value == 7 { 0 } else { value });
            match value.checked_add(step) {
                Some(next) => value = next,
                None => break,
            }
        }
    };
    for part in text.split(',') {
        if let Some(rest) = part.strip_prefix('*') {
            let step = match rest {
                "" => 1,
                rest => number(rest.strip_prefix('/')?)?,
            };
            if step < 1 {
                return None;
            }
            add(min, max, step);
            continue;
        }
        if let Some((from, rest)) = part.split_once('-') {
            let (to, step) = match rest.split_once('/') {
                Some((to, step)) => (to, number(step)?),
                None => (rest, 1),
            };
            let (from, to) = (number(from)?, number(to)?);
            let top = if week { 7 } else { max };
            if from > to || step < 1 || from < min || to > top {
                return None;
            }
            add(from, to, step);
            continue;
        }
        let mut value = number(part)?;
        if week && value == 7 {
            value = 0;
        }
        if value < min || value > max {
            return None;
        }
        add(value, value, 1);
    }
    (!values.is_empty()).then_some(values)
}

/// `cron` as five fields of local time (minute, hour, day of month, month, day of week), or
/// `None` when it has another number of fields or a field it cannot read.
pub fn parse(cron: &str) -> Option<Schedule> {
    let parts = fields(cron);
    if parts.len() != 5 {
        return None;
    }
    let mut sets = parts
        .iter()
        .zip(RANGES)
        .map(|(text, range)| field(text, range));
    Some(Schedule {
        minute: sets.next()??,
        hour: sets.next()??,
        day_of_month: sets.next()??,
        month: sets.next()??,
        day_of_week: sets.next()??,
    })
}

/// A local date and time, to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Local(PrimitiveDateTime);

impl Local {
    fn at(ms: i64, zone: Zone<'_>) -> Local {
        let local = ms.div_euclid(MINUTE) * MINUTE + zone(ms);
        let seconds = local.div_euclid(1_000);
        let date = time::OffsetDateTime::from_unix_timestamp(seconds)
            .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
        Local(PrimitiveDateTime::new(date.date(), date.time()))
    }

    /// The UTC instant this local time names; a time a change of offset skips is read with the
    /// offset before it.
    fn instant(self, zone: Zone<'_>) -> i64 {
        let local = self.0.assume_utc().unix_timestamp() * 1_000;
        let guess = local - zone(local);
        local - zone(guess)
    }

    fn day_of_week(self) -> u64 {
        self.0.weekday().number_days_from_sunday().into()
    }

    fn midnight(date: Date) -> Local {
        Local(PrimitiveDateTime::new(date, Time::MIDNIGHT))
    }
}

impl Schedule {
    fn day_matches(&self, at: Local) -> bool {
        let every_date = self.day_of_month.len() == 31;
        let every_day = self.day_of_week.len() == 7;
        let date = u64::from(at.0.day());
        let day = at.day_of_week();
        match (every_date, every_day) {
            (true, true) => true,
            (true, false) => self.day_of_week.contains(&day),
            (false, true) => self.day_of_month.contains(&date),
            (false, false) => self.day_of_month.contains(&date) || self.day_of_week.contains(&day),
        }
    }

    /// The first whole minute after `after` (milliseconds since the Unix epoch) that matches,
    /// within a year of minutes. A one-shot search walks every minute of a matching day.
    pub fn next(&self, after: i64, one_shot: bool, zone: Zone<'_>) -> Option<i64> {
        let mut at = after.div_euclid(MINUTE) * MINUTE + MINUTE;
        if self.day_of_week.len() == 7 && self.day_of_month.len() != 31 {
            let first = *self.day_of_month.first()?;
            let possible = MONTH_DAYS
                .iter()
                .enumerate()
                .any(|(index, &days)| days >= first && self.month.contains(&(index as u64 + 1)));
            if !possible {
                return None;
            }
        }
        for _ in 0..527_040 {
            let local = Local::at(at, zone);
            let (month, hour, minute) = (
                u64::from(u8::from(local.0.month())),
                u64::from(local.0.hour()),
                u64::from(local.0.minute()),
            );
            // A local time that two instants name, or none.
            if local.instant(zone) != at {
                if one_shot
                    && self.month.contains(&month)
                    && self.day_matches(local)
                    && self.hour.contains(&hour)
                    && self.minute.contains(&minute)
                {
                    return Some(at);
                }
                at += MINUTE;
                continue;
            }
            if !self.month.contains(&month) {
                let date = local.0.date();
                let (year, next) = match date.month() {
                    Month::December => (date.year() + 1, Month::January),
                    other => (date.year(), other.next()),
                };
                let first = Date::from_calendar_date(year, next, 1).ok()?;
                at = Local::midnight(first).instant(zone);
                continue;
            }
            if !self.day_matches(local) {
                at = Local::midnight(local.0.date().next_day()?).instant(zone);
                continue;
            }
            if !self.hour.contains(&hour) || !self.minute.contains(&minute) {
                if one_shot || self.hour.contains(&hour) {
                    at += MINUTE;
                } else {
                    let hour = local.0.replace_minute(0).ok()? + time::Duration::HOUR;
                    at = Local(hour).instant(zone);
                }
                continue;
            }
            return Some(at);
        }
        None
    }
}

/// The next match of `cron` after `after`, or `None` when it is not an expression or matches no
/// date within a year (chunk-y73b3xje.js `Omo`).
pub fn next(cron: &str, after: i64, one_shot: bool, zone: Zone<'_>) -> Option<i64> {
    parse(cron)?.next(after, one_shot, zone)
}

/// The expression that pins the local minute of `at` (milliseconds since the Unix epoch): its
/// minute, hour, day and month, any day of the week.
pub fn pinning(at: i64, zone: Zone<'_>) -> String {
    let local = Local::at(at, zone).0;
    format!(
        "{} {} {} {} *",
        local.minute(),
        local.hour(),
        local.day(),
        u8::from(local.month())
    )
}

/// A time of day as the comparator's locale writes it: `9:13 AM`.
fn clock(hour: u64, minute: u64) -> String {
    let twelve = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    let half = if hour < 12 { "AM" } else { "PM" };
    format!("{twelve}:{minute:02} {half}")
}

/// What a person reads for `cron`: `Every 5 minutes`, `Every hour at :07`, `Weekdays at 9:13 AM`;
/// any other expression as it was given (chunk-exx1vgs0.js `f7`).
pub fn human(cron: &str) -> String {
    let parts = fields(cron);
    let [minute, hour, date, month, day] = parts[..] else {
        return cron.to_owned();
    };
    let every = |text: &str| text.strip_prefix("*/").and_then(number);
    let rest_any = date == "*" && month == "*" && day == "*";
    if hour == "*" && rest_any {
        if minute == "*" {
            return "Every minute".into();
        }
        if let Some(step) = every(minute).filter(|&step| step <= 60) {
            return match step {
                1 => "Every minute".into(),
                step => format!("Every {step} minutes"),
            };
        }
    }
    if let (Some(at), "*", true) = (number(minute), hour, rest_any) {
        return match at {
            0 => "Every hour".into(),
            at => format!("Every hour at :{at:02}"),
        };
    }
    if let (Some(at), Some(step), true) = (number(minute), every(hour), rest_any) {
        let at = match at {
            0 => String::new(),
            at => format!(" at :{at:02}"),
        };
        if step <= 24 {
            return match step {
                1 => format!("Every hour{at}"),
                step => format!("Every {step} hours{at}"),
            };
        }
    }
    let (Some(at), Some(hour)) = (number(minute), number(hour)) else {
        return cron.to_owned();
    };
    if date == "*" && month == "*" {
        if day == "*" {
            return format!("Every day at {}", clock(hour, at));
        }
        if day.len() == 1 {
            if let Some(index) = number(day) {
                return format!(
                    "Every {} at {}",
                    DAYS[(index % 7) as usize],
                    clock(hour, at)
                );
            }
        }
        if day == "1-5" {
            return format!("Weekdays at {}", clock(hour, at));
        }
    }
    cron.to_owned()
}

/// The share of a period by which job `id` runs late or early, from its first eight hex digits.
fn share(id: &str) -> f64 {
    id.get(..8)
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .map_or(0.0, |value| f64::from(value) / 4_294_967_296.0)
}

/// Whether `cron` is written `*/N * * * *` with single spaces.
fn every_minutes(cron: &str) -> bool {
    cron.strip_prefix("*/")
        .and_then(|rest| rest.strip_suffix(" * * * *"))
        .and_then(number)
        .is_some()
}

/// When job `id`, made at or last run at `from`, runs next: a recurring job up to half its period
/// late, at most 30 minutes, and an `*/N` job of a five-minute period 15 seconds early; a one-shot
/// job at its minute, or up to 90 seconds early on a minute of :00 or :30
/// (chunk-y73b3xje.js `_Jo`, `XFa` and `ybe`).
pub fn runs_at(cron: &str, recurring: bool, from: i64, id: &str, zone: Zone<'_>) -> Option<f64> {
    if !recurring {
        let at = next(cron, from, true, zone)?;
        let minute = (at + zone(at)).div_euclid(MINUTE).rem_euclid(60);
        if minute % 30 != 0 {
            return Some(at as f64);
        }
        return Some((at as f64 - share(id) * 90_000.0).max(from as f64));
    }
    let at = next(cron, from, false, zone)?;
    let Some(after) = next(cron, at, false, zone) else {
        return Some(at as f64);
    };
    let period = after - at;
    const LEAD: i64 = 15_000;
    const FIVE_MINUTES: i64 = 300_000;
    if every_minutes(cron)
        && LEAD < period
        && period >= FIVE_MINUTES
        && period - LEAD < FIVE_MINUTES
    {
        return Some((from + period - LEAD) as f64);
    }
    Some(at as f64 + (share(id) * 0.5 * period as f64).min(1_800_000.0))
}

/// A run time as the shell's rows write it, to the nearest minute in local time: `5:25 AM`
/// (fixtures/background/cron-fire-120x40.json, schedule and list).
pub fn clock_at(at: f64, zone: Zone<'_>) -> String {
    let minute = (at / MINUTE as f64).round() as i64 * MINUTE;
    let local = Local::at(minute, zone).0;
    clock(local.hour().into(), local.minute().into())
}

/// A run time as the tools' results write it, to the nearest minute in local time:
/// `Dec 22 5:24am` (chunk-y73b3xje.js `KHn`, chunk-mp8kdwgt.js `uqe`).
pub fn shown(at: f64, zone: Zone<'_>) -> String {
    let minute = (at / MINUTE as f64).round() as i64 * MINUTE;
    let local = Local::at(minute, zone).0;
    let hour = u64::from(local.hour());
    let twelve = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    let half = if hour < 12 { "am" } else { "pm" };
    format!(
        "{} {} {twelve}:{:02}{half}",
        MONTHS[usize::from(u8::from(local.month())) - 1],
        local.day(),
        local.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The time zone of the recordings: UTC+7 all year.
    fn bangkok(_: i64) -> i64 {
        7 * 3_600_000
    }

    /// 2026-12-22 05:19:32.714 local (UTC+7), when fixtures/background/cron-print.json, main,
    /// made its first job: its next run (rawSchedule) less 285 s.
    const MADE: i64 = 1_797_891_572_714;

    #[test]
    fn fields_take_every_recorded_form() {
        for cron in [
            "*/5 * * * *",
            "7 * * * *",
            "23 14 2 3 *",
            "  13   9  * *   1-5 ",
            "0,30 8-18/2 1-31 */3 7",
            "0 0 * * 0-7",
        ] {
            assert!(parse(cron).is_some(), "{cron}");
        }
        for cron in [
            "* * *",
            "* * * * * *",
            "",
            "60 * * * *",
            "* 24 * * *",
            "* * 0 * *",
            "* * * 13 *",
            "* * * * 8",
            "*/0 * * * *",
            "5-1 * * * *",
            "a * * * *",
            "1,,2 * * * *",
            "+1 * * * *",
            "１ * * * *",
        ] {
            assert!(parse(cron).is_none(), "{cron}");
        }
        assert_eq!(parse("* * * * 7"), parse("* * * * 0"));
    }

    #[test]
    fn an_instant_is_pinned_in_local_time() {
        let zone: Zone<'_> = &bangkok;
        assert_eq!(pinning(MADE, zone), "19 5 22 12 *");
        let at = next(&pinning(MADE, zone), MADE - 60_000, true, zone).unwrap();
        assert_eq!(at, MADE.div_euclid(MINUTE) * MINUTE);
    }

    #[test]
    fn a_person_reads_the_recorded_schedules() {
        for (cron, words) in [
            ("*/5 * * * *", "Every 5 minutes"),
            ("* * * * *", "Every minute"),
            ("*/1 * * * *", "Every minute"),
            ("7 * * * *", "Every hour at :07"),
            ("0 * * * *", "Every hour"),
            ("15 */2 * * *", "Every 2 hours at :15"),
            ("0 */1 * * *", "Every hour"),
            ("17 8 * * *", "Every day at 8:17 AM"),
            ("0 12 * * *", "Every day at 12:00 PM"),
            ("5 0 * * 6", "Every Saturday at 12:05 AM"),
            ("5 0 * * 7", "Every Sunday at 12:05 AM"),
            ("  13   9  * *   1-5 ", "Weekdays at 9:13 AM"),
            ("23 14 2 3 *", "23 14 2 3 *"),
            ("41 10 3 3 *", "41 10 3 3 *"),
            ("* * *", "* * *"),
        ] {
            assert_eq!(human(cron), words, "{cron}");
        }
    }

    /// fixtures/background/cron-print.json, main: the next runs its results gave.
    #[test]
    fn runs_fall_where_the_recording_put_them() {
        let zone: Zone<'_> = &bangkok;
        let five = runs_at("*/5 * * * *", true, MADE, "55ee650f", zone).unwrap();
        assert_eq!(five, (MADE + 285_000) as f64);
        assert_eq!(shown(five, zone), "Dec 22 5:24am");
        let made = MADE + 120;
        let hourly = runs_at("7 * * * *", true, made, "530bf504", zone).unwrap();
        assert_eq!(shown(hourly, zone), "Dec 22 6:17am");
        assert!((hourly - 1_797_895_003_922.161_4).abs() < 1.0, "{hourly}");
        let once = runs_at("23 14 2 3 *", false, made, "b342988d", zone).unwrap();
        assert_eq!(once, 1_803_972_180_000.0);
        assert_eq!(shown(once, zone), "Mar 2 2:23pm");
        let weekdays = runs_at("  13   9  * *   1-5 ", true, made, "c3bf389f", zone).unwrap();
        assert_eq!(weekdays, 1_797_907_380_000.0);
        assert_eq!(shown(weekdays, zone), "Dec 22 9:43am");
        assert_eq!(next("0 0 31 2 *", made, false, zone), None);
        assert_eq!(next("0 0 30 2 *", made, true, zone), None);
    }

    /// A one-shot job on :00 or :30 runs up to 90 seconds early, never before it was made.
    #[test]
    fn a_one_shot_job_on_the_half_hour_runs_early() {
        let zone: Zone<'_> = &bangkok;
        let at = next("30 6 22 12 *", MADE, true, zone).unwrap();
        assert_eq!(
            runs_at("30 6 22 12 *", false, MADE, "80000000", zone),
            Some(at as f64 - 45_000.0)
        );
        assert_eq!(
            runs_at("31 6 22 12 *", false, MADE, "80000000", zone),
            Some(at as f64 + 60_000.0)
        );
        let close = at - 10_000;
        assert_eq!(
            runs_at("30 6 22 12 *", false, close, "ffffffff", zone),
            Some(close as f64)
        );
    }

    #[test]
    fn a_change_of_offset_moves_the_match() {
        // An offset that grows by an hour at 2026-03-29 01:00 UTC.
        let shift = |ms: i64| {
            if ms >= 1_774_746_000_000 {
                2 * 3_600_000
            } else {
                3_600_000
            }
        };
        let zone: Zone<'_> = &shift;
        let before = 1_774_742_400_000; // 01:00 local, the day of the change
        let at = next("30 2 * * *", before, true, zone).unwrap();
        assert!(at > before);
        assert_eq!(
            next("30 4 * * *", before, false, zone),
            Some(1_774_751_400_000)
        );
    }
}
