//! Subscription windows have percentages and durations, unlike the API quota observer.
use super::super::identity;
use super::{Access, Answer, Response, Value};
use crate::domain::account_limit::Reached;
use crate::domain::turn::Limit;
use time::OffsetDateTime;

#[derive(Debug, PartialEq)]
struct Window {
    used_percent: f64,
    minutes: Option<u64>,
    reset: Option<u64>,
    invalid_reset: bool,
}

pub(super) struct Limits {
    id: String,
    /// The name the limit's own header gives it. The identifier is no name.
    name: Option<String>,
    /// The fixed text of a workspace's reached credits or spend cap.
    reached: Option<&'static str>,
    promotion: Option<String>,
    primary: Option<Window>,
    secondary: Option<Window>,
}

const MAX_MINUTES: u64 = 31 * 24 * 60;
/// The default limit's header family.
const DEFAULT: &str = "codex";

fn now() -> u64 {
    crate::adapters::output::process::unix_now()
}

fn timestamp(seconds: u64, now: u64) -> Option<u64> {
    (now..=now + MAX_MINUTES * 60)
        .contains(&seconds)
        .then_some(seconds)
}

impl Limits {
    pub(super) fn parse(response: &Response) -> Self {
        let id = response
            .header(identity::ACTIVE_LIMIT)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT)
            .to_ascii_lowercase()
            .replace('_', "-");
        let reached = match response.header(identity::REACHED_TYPE).map(str::trim) {
            Some("workspace_owner_credits_depleted") => {
                Some("Your workspace is out of credits. Add credits to continue.")
            }
            Some("workspace_member_credits_depleted") => Some(
                "Your workspace is out of credits. Ask your workspace owner to refill in order \
                 to continue.",
            ),
            Some("workspace_owner_usage_limit_reached") => Some(
                "You hit your spend cap set in your workspace. Increase your spend cap to \
                 continue.",
            ),
            Some("workspace_member_usage_limit_reached") => Some(
                "You hit your spend cap set by the owner of your workspace. Ask an owner to \
                 increase your spend cap to continue.",
            ),
            _ => None,
        };
        Self {
            reached,
            promotion: response
                .header(identity::PROMO_MESSAGE)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned),
            ..Self::family(response, &id)
        }
    }

    /// The windows of one metered limit's header family.
    fn family(response: &Response, id: &str) -> Self {
        let now = now();
        let window = |kind: &str| {
            let header = |field: &str| response.header(&format!("x-{id}-{kind}-{field}"));
            let used_percent = header("used-percent")?.parse::<f64>().ok()?;
            if !(0.0..=100.0).contains(&used_percent) {
                return None;
            }
            let minutes = header("window-minutes")
                .map(str::parse::<u64>)
                .transpose()
                .ok()?;
            if minutes.is_some_and(|m| !(1..=MAX_MINUTES).contains(&m)) {
                return None;
            }
            let supplied = header("reset-at").map(str::parse::<u64>).transpose().ok()?;
            let reset = supplied.and_then(|seconds| timestamp(seconds, now));
            (used_percent != 0.0 || minutes.is_some() || reset.is_some()).then_some(Window {
                used_percent,
                minutes,
                reset,
                invalid_reset: supplied.is_some() && reset.is_none(),
            })
        };
        Self {
            primary: window("primary"),
            secondary: window("secondary"),
            name: response
                .header(&format!("x-{id}-limit-name"))
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            id: id.to_owned(),
            reached: None,
            promotion: None,
        }
    }

    pub(super) fn observe(response: &Response, access: Access<'_>) -> Option<Self> {
        let Access::Codex(key, _) = access else {
            return None;
        };
        let limits = Self::parse(response);
        // The stored row is the account's default limit, the one the usage endpoint reports.
        // Another metered limit named as active keeps its own windows out of that row.
        let default = Self::family(response, DEFAULT);
        // A bad reset can still describe a refusal, but cannot supply a current reading.
        let reading = |window: &Option<Window>| {
            let w = window.as_ref().filter(|w| !w.invalid_reset)?;
            Some(serde_json::json!({
                "used": w.used_percent, "minutes": w.minutes, "reset": w.reset
            }))
        };
        crate::adapters::output::plan::observe(
            "openai",
            key,
            response.status == 200,
            reading(&default.primary),
            reading(&default.secondary),
        );
        Some(limits)
    }

    /// Fills the answer when the body's error names a usage or entitlement refusal. Such a
    /// refusal is final whatever the reply's retry headers say.
    pub(super) fn refusal(&self, error: &Value, access: Access<'_>, answer: &mut Answer) -> bool {
        match (error["type"].as_str(), error["code"].as_str()) {
            (Some("usage_limit_reached"), _) => self.usage_limit(error, access, answer),
            (Some("usage_not_included"), _) => {
                answer.kind = Some("usage_not_included".into());
                answer.message = "To use the Codex subscription with your ChatGPT plan, upgrade \
                                  to Plus: https://chatgpt.com/explore/plus."
                    .into();
            }
            (Some("insufficient_quota"), _)
            | (
                _,
                Some(
                    "insufficient_quota"
                    | "credit_balance_exhausted"
                    | "organization_usage_limit_exceeded",
                ),
            ) => {
                answer.kind = Some("insufficient_quota".into());
                answer.message = "Quota exceeded. Check your plan and billing details.".into();
                answer.reached = Some(Reached::default());
            }
            _ => return false,
        }
        answer.should_retry = Some("false".into());
        true
    }

    fn usage_limit(&self, error: &Value, access: Access<'_>, answer: &mut Answer) {
        let now = now();
        let minutes = error["limit_window_minutes"]
            .as_u64()
            .filter(|m| (1..=MAX_MINUTES).contains(m));
        let exhausted = [self.primary.as_ref(), self.secondary.as_ref()]
            .into_iter()
            .flatten()
            .filter(|w| w.used_percent == 100.0 && minutes.is_none_or(|m| w.minutes == Some(m)))
            .max_by_key(|w| w.reset);
        let told = error["resets_at"]
            .as_u64()
            .and_then(|seconds| timestamp(seconds, now));
        let reset = told.or_else(|| exhausted.and_then(|w| w.reset).filter(|t| *t >= now));
        let mut claim = self.name.as_deref().unwrap_or(&self.id).to_owned();
        if let Some(plan) = error["plan_type"].as_str() {
            claim.push_str(&format!(" {plan}"));
        }
        if let Some(minutes) = minutes.or_else(|| exhausted.and_then(|w| w.minutes)) {
            claim.push_str(&format!(" {minutes}-minute"));
        }
        let claim = bounded(&claim, access);
        answer.kind = Some("usage_limit_reached".into());
        answer.message = if error["code"] == "spend_limit_reached" {
            error["message"]
                .as_str()
                .filter(|message| !message.trim().is_empty())
                .map_or_else(
                    || {
                        "You've reached your spend limit. Contact your administrator for more \
                         access."
                            .to_owned()
                    },
                    |message| access.redact(message),
                )
        } else {
            self.usage_text(error["plan_type"].as_str(), told.map(reset_time), access)
        };
        answer.retry_after = reset.map(|seconds| (seconds - now).to_string());
        answer.reached = Some(crate::adapters::output::quota::reached(&claim, reset));
        answer.limit = Some(Limit { claim, reset });
    }

    /// The first-party client's text for a reached usage limit: the limit's own name, a
    /// workspace's state and a promotion each come before the plan's next step.
    fn usage_text(&self, plan: Option<&str>, time: Option<String>, access: Access<'_>) -> String {
        const HIT: &str = "You’ve hit your usage limit";
        let (or, retry) = match time {
            Some(time) => (
                format!(" or try again at {time}."),
                format!(" Try again at {time}."),
            ),
            None => (
                " or try again later.".to_owned(),
                " Try again later.".to_owned(),
            ),
        };
        // The reserve stands in for exhausted ordinary usage, so it is no other limit to leave.
        let other = self.name.as_deref().filter(|name| {
            !name.eq_ignore_ascii_case(DEFAULT) && !name.eq_ignore_ascii_case("gpt-reserve")
        });
        if let Some(name) = other {
            let name = bounded(name, access);
            return format!("{HIT} for {name}. Switch to another model now,{or}");
        }
        if let Some(reached) = self.reached {
            return reached.to_owned();
        }
        if let Some(promotion) = &self.promotion {
            return format!("{HIT}. {},{or}", bounded(promotion, access));
        }
        let step = match plan {
            Some("plus") => {
                " Upgrade to Pro (https://chatgpt.com/explore/pro), visit \
                 https://chatgpt.com/settings/usage to purchase more credits"
            }
            Some(
                "team"
                | "self_serve_business_prolite"
                | "self_serve_business_usage_based"
                | "business"
                | "ent26"
                | "hc_consumption"
                | "law"
                | "finserv"
                | "enterprise_cbp_automation"
                | "enterprise_cbp_usage_based"
                | "sci"
                | "sci_plus",
            ) => " To get more access now, send a request to your admin",
            Some("free" | "go") => {
                " Upgrade to Plus to continue using the Codex subscription \
                 (https://chatgpt.com/explore/plus),"
            }
            Some("pro" | "prolite" | "promax") => {
                " Visit https://chatgpt.com/settings/usage to purchase more credits"
            }
            _ => return format!("{HIT}.{retry}"),
        };
        format!("{HIT}.{step}{or}")
    }
}

/// Text that is not Ryuzi's own, cut to what a notice may carry.
pub(super) fn bounded(text: &str, access: Access<'_>) -> String {
    access.redact(
        &text
            .chars()
            .filter(|c| !c.is_control())
            .take(160)
            .collect::<String>(),
    )
}

#[cfg(test)]
#[test]
fn codex_limit_windows() {
    use crate::adapters::output::http;

    let reset = now() + 3600;
    let (endpoint, worker) = super::tests::mock(vec![
        (
            &format!(
                "200 OK\r\nX-Codex-Primary-Used-Percent: 8.5\r\n\
                X-Codex-Primary-Window-Minutes: 300\r\nX-Codex-Primary-Reset-At: {reset}\r\n\
                X-Codex-Secondary-Used-Percent: NaN"
            ),
            String::new(),
        ),
        (
            &format!(
                "429 Too Many Requests\r\nX-Codex-Active-Limit: CODEX_OTHER\r\n\
                X-Codex-Other-Limit-Name: Other\r\nX-Codex-Other-Secondary-Used-Percent: 100\r\n\
                X-Codex-Other-Secondary-Window-Minutes: 10080\r\n\
                X-Codex-Other-Secondary-Reset-At: {reset}"
            ),
            String::new(),
        ),
    ]);
    let read = || {
        let reply = http::post(&endpoint, "/responses", &[], b"{}", &Default::default()).unwrap();
        Limits::parse(&reply)
    };
    let normal = read();
    assert_eq!(
        (normal.id.as_str(), normal.name.as_deref()),
        ("codex", None)
    );
    assert_eq!(
        normal.primary,
        Some(Window {
            used_percent: 8.5,
            minutes: Some(300),
            reset: Some(reset),
            invalid_reset: false
        })
    );
    assert!(normal.secondary.is_none());
    let active = read();
    assert_eq!(
        (active.id.as_str(), active.name.as_deref()),
        ("codex-other", Some("Other"))
    );
    assert!(active.primary.is_none());
    assert_eq!(
        active.secondary,
        Some(Window {
            used_percent: 100.0,
            minutes: Some(10080),
            reset: Some(reset),
            invalid_reset: false
        })
    );
    let key = super::Credential::api_key("fixture");
    let mut answer = Answer::default();
    let error = serde_json::json!({"type":"usage_limit_reached","code":"spend_limit_reached"});
    active.usage_limit(&error, Access::Codex(&key, None), &mut answer);
    let limit = answer.limit.unwrap();
    assert_eq!(limit.claim, "Other 10080-minute");
    assert_eq!(limit.reset, Some(reset));
    assert_eq!(
        answer.message,
        "You've reached your spend limit. Contact your administrator for more access."
    );
    assert!(answer.retry_after.is_some());
    worker.join().unwrap();
}

#[cfg(test)]
#[test]
fn codex_window_bounds() {
    use crate::adapters::output::http;
    let key = super::Credential::api_key("fixture");
    let access = Access::Codex(&key, None);
    for (percent, minutes, valid) in [
        ("0", "1", true),
        ("100", "44640", true),
        ("-5", "300", false),
        ("100.1", "300", false),
        ("bad", "300", false),
        ("100", "0", false),
        ("100", "-1", false),
        ("100", "44641", false),
        ("100", "bad", false),
    ] {
        let head = format!(
            "429 Too Many Requests\r\nX-Codex-Primary-Used-Percent: {percent}\r\n\
            X-Codex-Primary-Window-Minutes: {minutes}"
        );
        let (endpoint, worker) = super::tests::mock(vec![(&head, String::new())]);
        let reply = http::post(&endpoint, "/responses", &[], b"{}", &Default::default()).unwrap();
        let limits = Limits::parse(&reply);
        assert_eq!(limits.primary.is_some(), valid, "{head}");
        if !valid {
            let mut answer = Answer::default();
            let error = serde_json::json!({"type":"usage_limit_reached"});
            limits.usage_limit(&error, access, &mut answer);
            assert_eq!(
                answer.message,
                "You’ve hit your usage limit. Try again later."
            );
            assert!(answer.retry_after.is_none());
        }
        worker.join().unwrap();
    }
    let limits = Limits {
        id: "codex".into(),
        name: None,
        reached: None,
        promotion: None,
        primary: None,
        secondary: None,
    };
    for minutes in [0, 1, 44640, 44641] {
        let error =
            serde_json::json!({"type":"usage_limit_reached","limit_window_minutes":minutes});
        let mut answer = Answer::default();
        limits.usage_limit(&error, access, &mut answer);
        assert_eq!(
            answer.limit.unwrap().claim.contains("-minute"),
            matches!(minutes, 1 | 44640)
        );
    }
}

#[cfg(test)]
#[test]
fn codex_reset_bounds() {
    use crate::adapters::output::http;
    let now = now();
    let latest = now + 31 * 86400;
    assert_eq!(timestamp(now, now), Some(now));
    assert_eq!(timestamp(latest, now), Some(latest));
    assert_eq!(timestamp(latest + 1, now), None);
    for reset in [now - 1, now + 32 * 86400, 253_402_300_799] {
        let head = format!("429 Too Many Requests\r\nX-Codex-Primary-Used-Percent: 100\r\n\
            X-Codex-Primary-Window-Minutes: 300\r\nX-Codex-Primary-Reset-At: {reset}\r\nRetry-After: 90");
        let error = serde_json::json!({"error":{"type":"usage_limit_reached","resets_at":reset}});
        let (endpoint, worker) = super::tests::mock(vec![(&head, error.to_string())]);
        let reply = http::post(&endpoint, "/responses", &[], b"{}", &Default::default()).unwrap();
        let key = super::Credential::api_key("fixture");
        let super::TurnError::Answered(answer) =
            super::answered(reply, None, Access::Codex(&key, None), "fixture-model")
        else {
            panic!()
        };
        assert_eq!(
            answer.message,
            "You’ve hit your usage limit. Try again later."
        );
        let limit = answer.limit.unwrap();
        assert_eq!(limit.claim, "codex 300-minute");
        assert_eq!(limit.reset, None);
        assert_eq!(answer.retry_after, None);
        worker.join().unwrap();
    }
}

#[cfg(test)]
#[test]
fn codex_reset_time_text() {
    let today = [2026, 12, 17];
    for (hour, minute, text) in [
        (15, 7, "3:07 PM"),
        (0, 5, "12:05 AM"),
        (12, 0, "12:00 PM"),
        (23, 59, "11:59 PM"),
    ] {
        assert_eq!(retry_time([2026, 12, 17, hour, minute], today), text);
    }
    assert_eq!(
        retry_time([2026, 12, 18, 9, 0], today),
        "Dec 18th, 2026 9:00 AM"
    );
    assert_eq!(
        retry_time([2027, 1, 1, 0, 30], [2026, 12, 31]),
        "Jan 1st, 2027 12:30 AM"
    );
    for (day, ordinal) in [
        (2, "2nd"),
        (3, "3rd"),
        (4, "4th"),
        (11, "11th"),
        (12, "12th"),
        (13, "13th"),
        (21, "21st"),
        (22, "22nd"),
        (23, "23rd"),
        (31, "31st"),
    ] {
        assert_eq!(
            retry_time([2027, 1, day, 9, 0], today),
            format!("Jan {ordinal}, 2027 9:00 AM")
        );
    }
}

/// The seconds by which calendar fields, read as UTC, lie ahead of a Unix second's minute. For
/// local fields this is the zone's offset: whole quarters of an hour, from -12 to +14 hours.
#[cfg(test)]
fn ahead([year, month, day, hour, minute]: [u16; 5], seconds: u64) -> i64 {
    let month = time::Month::try_from(month as u8).unwrap();
    let date = time::Date::from_calendar_date(year.into(), month, day as u8).unwrap();
    let fields = date.with_hms(hour as u8, minute as u8, 0).unwrap();
    let ahead = fields.assume_utc().unix_timestamp() - (seconds - seconds % 60) as i64;
    assert_eq!(ahead % 900, 0, "{seconds}");
    assert!((-12 * 3600..=14 * 3600).contains(&ahead), "{seconds}");
    ahead
}

#[cfg(test)]
#[test]
fn codex_reset_fields_are_the_unix_seconds_local_ones() {
    // Dates, weekdays, hours and minutes that no exchange of two fields leaves a zone apart.
    for seconds in [
        1797500407, // 2026-12-17 09:40:07 UTC, a Thursday
        1799010300, // 2027-01-03 21:05:00 UTC, a Sunday
        1782864659, // 2026-07-01 00:10:59 UTC, a Wednesday
        1804251300, // 2027-03-05 12:55:00 UTC, a Friday
    ] {
        let (fields, local) = local_time(seconds);
        assert!(local, "{seconds}");
        ahead(fields, seconds);
    }
}

#[cfg(test)]
#[test]
fn codex_reset_time_tells_the_unix_second() {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    // Three days ahead is another date in every zone, so the text holds all five fields.
    let seconds = now() + 3 * 86400;
    let text = reset_time(seconds);
    let (date, rest) = text.split_once(", ").unwrap();
    let (month, day) = date.split_once(' ').unwrap();
    let month = MONTHS.iter().position(|name| *name == month).unwrap() as u16 + 1;
    let day = day.trim_end_matches(char::is_alphabetic).parse().unwrap();
    let [year, clock, half] = rest.split(' ').collect::<Vec<_>>()[..] else {
        panic!("{text}")
    };
    let (hour, minute) = clock.split_once(':').unwrap();
    let hour = hour.parse::<u16>().unwrap() % 12 + if half == "PM" { 12 } else { 0 };
    let fields = [
        year.parse().unwrap(),
        month,
        day,
        hour,
        minute.parse().unwrap(),
    ];
    assert_eq!(
        ahead(fields, seconds),
        ahead(local_time(seconds).0, seconds)
    );
}

/// A reset as the first-party client tells it, in the machine's time zone.
pub(super) fn reset_time(seconds: u64) -> String {
    let (reset, local) = local_time(seconds);
    let ([year, month, day, ..], _) = local_time(now());
    let mut text = retry_time(reset, [year, month, day]);
    if !local {
        text.push_str(" UTC");
    }
    text
}

/// The clock time alone on today's date, else the date before it.
fn retry_time([year, month, day, hour, minute]: [u16; 5], today: [u16; 3]) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let clock = format!(
        "{}:{minute:02} {}",
        match hour % 12 {
            0 => 12,
            hour => hour,
        },
        if hour < 12 { "AM" } else { "PM" }
    );
    if [year, month, day] == today {
        return clock;
    }
    let suffix = match (day, day % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    let month = MONTHS[usize::from(month + 11) % 12];
    format!("{month} {day}{suffix}, {year:04} {clock}")
}

/// A Unix second's year, month, day, hour and minute in the machine's time zone, or in UTC and
/// marked so when that zone cannot be read.
fn local_time(seconds: u64) -> ([u16; 5], bool) {
    let date = OffsetDateTime::from_unix_timestamp(seconds as i64).expect("validated reset");
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SystemTimeToTzSpecificLocalTime(
                zone: *const std::ffi::c_void,
                utc: *const [u16; 8],
                local: *mut [u16; 8],
            ) -> i32;
        }
        let utc = [
            date.year() as u16,
            date.month() as u16,
            0,
            date.day().into(),
            date.hour().into(),
            date.minute().into(),
            date.second().into(),
            0,
        ];
        let mut local = [0; 8];
        // Both arrays have SYSTEMTIME layout. Null selects the system time zone.
        if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) } != 0 {
            return ([local[0], local[1], local[3], local[4], local[5]], true);
        }
    }
    #[cfg(unix)]
    if let Ok(raw) = libc::time_t::try_from(seconds) {
        let mut local = std::mem::MaybeUninit::uninit();
        // localtime_r initializes the supplied tm on success.
        if !unsafe { libc::localtime_r(&raw, local.as_mut_ptr()) }.is_null() {
            let t = unsafe { local.assume_init() };
            return (
                [
                    (t.tm_year + 1900) as u16,
                    (t.tm_mon + 1) as u16,
                    t.tm_mday as u16,
                    t.tm_hour as u16,
                    t.tm_min as u16,
                ],
                true,
            );
        }
    }
    (
        [
            date.year() as u16,
            date.month() as u16,
            date.day().into(),
            date.hour().into(),
            date.minute().into(),
        ],
        false,
    )
}
