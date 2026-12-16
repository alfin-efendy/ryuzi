//! Subscription windows have percentages and durations, unlike the API quota observer.
use super::{Access, Answer, Response, Value};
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
    name: String,
    primary: Option<Window>,
    secondary: Option<Window>,
}

const MAX_MINUTES: u64 = 31 * 24 * 60;
/// The default limit's header family.
const DEFAULT: &str = "codex";

fn now() -> u64 {
    OffsetDateTime::now_utc().unix_timestamp().max(0) as u64
}

fn timestamp(seconds: u64, now: u64) -> Option<u64> {
    (now..=now + MAX_MINUTES * 60)
        .contains(&seconds)
        .then_some(seconds)
}

impl Limits {
    pub(super) fn parse(response: &Response) -> Self {
        let id = response
            .header("x-codex-active-limit")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT)
            .to_ascii_lowercase()
            .replace('_', "-");
        Self::family(response, &id)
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
                .unwrap_or(id)
                .to_owned(),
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

    pub(super) fn usage_limit(&self, error: &Value, access: Access<'_>, answer: &mut Answer) {
        let now = now();
        let minutes = error["limit_window_minutes"]
            .as_u64()
            .filter(|m| (1..=MAX_MINUTES).contains(m));
        let exhausted = [self.primary.as_ref(), self.secondary.as_ref()]
            .into_iter()
            .flatten()
            .filter(|w| w.used_percent == 100.0 && minutes.is_none_or(|m| w.minutes == Some(m)))
            .max_by_key(|w| w.reset);
        let reset = error["resets_at"]
            .as_u64()
            .and_then(|seconds| timestamp(seconds, now))
            .or_else(|| exhausted.and_then(|w| w.reset).filter(|t| *t >= now));
        let mut claim = self.name.clone();
        if let Some(plan) = error["plan_type"].as_str() {
            claim.push_str(&format!(" {plan}"));
        }
        if let Some(minutes) = minutes.or_else(|| exhausted.and_then(|w| w.minutes)) {
            claim.push_str(&format!(" {minutes}-minute"));
        }
        let claim = access.redact(
            &claim
                .chars()
                .filter(|c| !c.is_control())
                .take(160)
                .collect::<String>(),
        );
        let kind = if error["code"] == "spend_limit_reached" {
            "spend"
        } else {
            "usage"
        };
        answer.kind = Some("usage_limit_reached".into());
        answer.should_retry = Some("false".into());
        answer.message = format!("{claim} {kind} limit reached.");
        answer.retry_after = reset.map(|seconds| (seconds - now).to_string());
        if let Some(seconds) = reset {
            answer
                .message
                .push_str(&format!(" Resets at {}.", local_time(seconds)));
        }
        answer.limit = Some(Limit { claim, reset });
    }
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
        let reply = http::post(&endpoint, "/responses", &[], b"{}", &mut |_| {}).unwrap();
        Limits::parse(&reply)
    };
    let normal = read();
    assert_eq!(normal.name, "codex");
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
    assert_eq!(active.name, "Other");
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
    assert!(answer.message.contains("spend limit reached"));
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
        let reply = http::post(&endpoint, "/responses", &[], b"{}", &mut |_| {}).unwrap();
        let limits = Limits::parse(&reply);
        assert_eq!(limits.primary.is_some(), valid, "{head}");
        if !valid {
            let mut answer = Answer::default();
            let error = serde_json::json!({"type":"usage_limit_reached"});
            limits.usage_limit(&error, access, &mut answer);
            assert_eq!(answer.message, "codex usage limit reached.");
            assert!(answer.retry_after.is_none());
        }
        worker.join().unwrap();
    }
    let limits = Limits {
        name: "codex".into(),
        primary: None,
        secondary: None,
    };
    for minutes in [0, 1, 44640, 44641] {
        let error =
            serde_json::json!({"type":"usage_limit_reached","limit_window_minutes":minutes});
        let mut answer = Answer::default();
        limits.usage_limit(&error, access, &mut answer);
        assert_eq!(
            answer.message.contains("-minute"),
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
        let reply = http::post(&endpoint, "/responses", &[], b"{}", &mut |_| {}).unwrap();
        let key = super::Credential::api_key("fixture");
        let super::TurnError::Answered(answer) =
            super::answered(reply, None, Access::Codex(&key, None))
        else {
            panic!()
        };
        assert_eq!(answer.message, "codex 300-minute usage limit reached.");
        assert_eq!(answer.limit.unwrap().reset, None);
        assert_eq!(answer.retry_after, None);
        worker.join().unwrap();
    }
}

fn local_time(seconds: u64) -> String {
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
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02} local",
                local[0], local[1], local[3], local[4], local[5]
            );
        }
    }
    #[cfg(unix)]
    if let Ok(raw) = libc::time_t::try_from(seconds) {
        let mut local = std::mem::MaybeUninit::uninit();
        // localtime_r initializes the supplied tm on success.
        if !unsafe { libc::localtime_r(&raw, local.as_mut_ptr()) }.is_null() {
            let t = unsafe { local.assume_init() };
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02} local",
                t.tm_year + 1900,
                t.tm_mon + 1,
                t.tm_mday,
                t.tm_hour,
                t.tm_min
            );
        }
    }
    format!(
        "{} {:02}:{:02} UTC",
        date.date(),
        date.hour(),
        date.minute()
    )
}
