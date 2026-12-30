//! ADR 0009's retries before response content (ADR 0040): which failed requests of a Turn are sent
//! again, after what wait, and when the Turn gives up. Every retry goes to the same destination
//! with the same request; this module only decides whether and when.

use std::time::Duration;

use super::turn::{is_whitespace, Connection, TurnError};

/// How many times a request is sent again before the Turn gives up: 11 attempts in all
/// (fixtures/print/invalid-key-401.json).
pub const MAX_RETRIES: u32 = 10;
// A Codex step sends at most ten requests (one initial request, four request retries
// and five stream retries). The single recovery after a 401 starts a new count.
const CODEX_REQUEST_RETRIES: u32 = 4;
const CODEX_STREAM_RETRIES: u32 = 5;
/// The backoff before retry n is min(500 ms × 2^(n−1), 32000 ms), plus up to a quarter of it
/// (fixtures/print/retry-before-stream.json).
const BASE_MS: f64 = 500.0;
const CAP_MS: f64 = 32_000.0;
const JITTER: f64 = 0.25;
/// A `retry-after` header that asks for longer ends the Turn instead
/// (fixtures/print/retry-after-http-date-and-sixty.json: 60 s is retried, 61 s is not).
const LONGEST_RETRY_AFTER_MS: i64 = 60_000;
/// A wait longer than this is announced again every [`HEARTBEAT`] with the time left
/// (fixtures/print/retry-after-http-date-and-sixty.json, longWaitRecords).
const LONG_WAIT: Duration = Duration::from_secs(60);
const HEARTBEAT: Duration = Duration::from_secs(30);
/// Three overloaded answers in a row end the Turn (fixtures/print/retry-notice-terminal-stderr.json,
/// 529x3).
const OVERLOADED_LIMIT: u32 = 3;
/// A request whose response head did not come within the first-byte window is sent again once
/// (chunk-apeq4vjx.js, `KWo`).
const NO_RESPONSE_RETRIES: u32 = 1;

/// A wait before a retry, as it is announced: the retry's number, counted from 1, the most
/// retries a request gets, the time left until the request is sent again, and the failure it
/// follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retrying {
    pub attempt: u32,
    pub max_retries: u32,
    pub delay: Duration,
    pub error: TurnError,
}

/// What follows a failed request.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// Send the request again after `delay`; `attempt` counts the retries from 1.
    Retry {
        attempt: u32,
        max_retries: u32,
        delay: Duration,
    },
    /// Send it once more without streaming: every streaming attempt was cut after its status line
    /// (fixtures/print/connection-reset-after-response-start.json, nonStreamingFallback), or a
    /// second stream sent no event for its idle limit (chunk-apeq4vjx.js, `LYe`).
    Unstreamed,
    /// Send it again at once and unannounced: the first stream that sent no event for its idle
    /// limit (chunk-apeq4vjx.js, "retrying streaming (1/1)").
    Resend,
    /// Give up: the Turn fails with this error.
    Stop(TurnError),
}

/// Codex counts failures before and after a successful response head separately.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Policy {
    #[default]
    Standard,
    CodexRequest,
    CodexStream,
}

/// The retries a request has had so far.
#[derive(Debug, Default)]
pub struct Retries {
    pub policy: Policy,
    made: u32,
    streams: u32,
    /// Overloaded answers in a row.
    overloaded: u32,
    /// Streams that sent no event for their idle limit.
    stalls: u32,
    /// Requests whose response head did not come within the first-byte window.
    unanswered: u32,
}

impl Retries {
    /// What follows `error`, the latest attempt's failure; `random` gives numbers in [0, 1) for
    /// the waits' jitter.
    pub fn after(&mut self, error: TurnError, random: &mut dyn FnMut() -> f64) -> Decision {
        let answer = match &error {
            TurnError::Answered(answer) => Some(answer),
            _ => None,
        };
        self.overloaded = match answer {
            Some(answer) if answer.status == 529 => self.overloaded + 1,
            _ => 0,
        };
        if self.overloaded >= OVERLOADED_LIMIT {
            if let TurnError::Answered(answer) = error {
                return Decision::Stop(TurnError::Overloaded(answer));
            }
        }
        if !retried(&error) {
            return Decision::Stop(error);
        }
        if self.policy == Policy::Standard {
            match &error {
                // The comparator sends a stream that stalled before its first event again at
                // once, and the next one without streaming.
                TurnError::StreamStopped { partial: None, .. } => {
                    self.stalls += 1;
                    return match self.stalls {
                        1 => Decision::Resend,
                        _ => Decision::Unstreamed,
                    };
                }
                // A head that did not come within the first-byte window is sent again once, at
                // once, announced as the last retry (chunk-apeq4vjx.js, `KWo` and `GWo`).
                TurnError::Unreachable(Connection::NoResponse { .. }) => {
                    if self.unanswered >= NO_RESPONSE_RETRIES || self.made >= MAX_RETRIES {
                        return Decision::Stop(error);
                    }
                    self.unanswered += 1;
                    self.made += 1;
                    return Decision::Retry {
                        attempt: self.made,
                        max_retries: self.made,
                        delay: Duration::ZERO,
                    };
                }
                _ => {}
            }
        }
        let (made, max_retries) = match self.policy {
            Policy::Standard => (&mut self.made, MAX_RETRIES),
            Policy::CodexRequest => (&mut self.made, CODEX_REQUEST_RETRIES),
            Policy::CodexStream => (&mut self.streams, CODEX_STREAM_RETRIES),
        };
        if *made >= max_retries {
            return match error {
                TurnError::Cut if self.policy == Policy::Standard => Decision::Unstreamed,
                error => Decision::Stop(error),
            };
        }
        let attempt = *made + 1;
        let backoff = match self.policy {
            Policy::Standard => backoff(attempt, random()),
            Policy::CodexRequest | Policy::CodexStream => {
                let base = 200 << (attempt - 1);
                (f64::from(base) * (0.9 + random() * 0.2)) as i64
            }
        };
        let delay = match answer.and_then(|answer| answer.retry_after.as_deref()) {
            None => backoff,
            Some(header) => match parse_int(header).map(|seconds| seconds.saturating_mul(1000)) {
                Some(ms) if ms > LONGEST_RETRY_AFTER_MS => return Decision::Stop(error),
                Some(ms) => backoff.max((ms as f64 * (1.0 + random() * JITTER)).round() as i64),
                None => backoff,
            },
        };
        *made = attempt;
        Decision::Retry {
            attempt,
            max_retries,
            delay: Duration::from_millis(delay.max(0) as u64),
        }
    }
}

/// An explicit service restriction takes precedence over a retry hint. For other
/// answers the Provider's `x-should-retry` header decides when present. Otherwise
/// retry 401, 408, 409, 429 and 5xx responses, or a connection lost before the
/// message started.
fn retried(error: &TurnError) -> bool {
    match error {
        TurnError::Answered(answer) if answer.is_service_restriction() => false,
        TurnError::Answered(answer) => match answer.should_retry.as_deref() {
            Some("false") => false,
            Some("true") => true,
            _ => matches!(answer.status, 401 | 408 | 409 | 429 | 500..),
        },
        TurnError::Unreachable(_)
        | TurnError::Cut
        | TurnError::StreamStopped { partial: None, .. } => true,
        _ => false,
    }
}

/// The backoff before retry `attempt` (counted from 1), with the jitter `random` in [0, 1) gives,
/// in whole milliseconds.
fn backoff(attempt: u32, random: f64) -> i64 {
    let base = (BASE_MS * 2f64.powi(attempt.saturating_sub(1).min(16) as i32)).min(CAP_MS);
    (base * (1.0 + random * JITTER)).round() as i64
}

/// The times left that a wait of `delay` is announced with, in order: the whole delay, then, for a
/// wait longer than a minute, what is left every 30 s while some is left.
pub fn announcements(delay: Duration) -> Vec<Duration> {
    if delay <= LONG_WAIT {
        return vec![delay];
    }
    let mut left = delay;
    let mut times = Vec::new();
    while !left.is_zero() {
        times.push(left);
        left = left.saturating_sub(HEARTBEAT);
    }
    times
}

/// The integer at the start of `text`, as ECMAScript's `parseInt(text, 10)` reads it: leading
/// whitespace, an optional sign, then decimal digits up to the first other character. `None`
/// without a digit, as for an HTTP-date; `60.5` reads as 60.
pub fn parse_int(text: &str) -> Option<i64> {
    let text = text.trim_start_matches(is_whitespace);
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    if end == 0 {
        return None;
    }
    let value = digits[..end].bytes().fold(0i64, |value, digit| {
        value
            .saturating_mul(10)
            .saturating_add(i64::from(digit - b'0'))
    });
    Some(if negative { -value } else { value })
}

/// The number the comparator's `k_` reads from `value` (chunk-71qygjwr.js, `k_` and `DRl`): the
/// text trimmed of JavaScript's white space; of at most 32 UTF-16 units, one in exponent form
/// gives its number when it is whole and NaN otherwise, and digits grouped by threes with one
/// separator (`_`, `,`, a space or a no-break space) give their number; anything else gives
/// what a decimal parseInt reads at its start.
pub fn js_integer(value: &str) -> f64 {
    let parsed = |text: &str| match parse_int(text) {
        None => f64::NAN,
        // More than an i64 holds: the digits themselves, infinite when there are enough of them.
        Some(number) if number.unsigned_abs() == i64::MAX as u64 => {
            let digits = text.trim_start_matches(|c: char| !c.is_ascii_digit());
            let end = digits.find(|c: char| !c.is_ascii_digit());
            let whole: f64 = digits[..end.unwrap_or(digits.len())].parse().unwrap();
            whole.copysign(number as f64)
        }
        Some(number) => number as f64,
    };
    let text = value.trim_matches(is_whitespace);
    if text.encode_utf16().count() <= 32 {
        if exponent_form(text) {
            let number: f64 = text.parse().unwrap_or(f64::NAN);
            return match number.is_finite() && number.fract() == 0.0 {
                true => number,
                false => f64::NAN,
            };
        }
        if grouped_form(text) {
            return parsed(&text.replace(['_', ',', '\u{a0}', '\u{202f}', ' '], ""));
        }
    }
    parsed(text)
}

/// Whether `text` is `[+-]?(\d+(\.\d*)?|\.\d+)[eE][+-]?\d+`, whole.
fn exponent_form(text: &str) -> bool {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let Some((mantissa, exponent)) = text.split_once(['e', 'E']) else {
        return false;
    };
    let mantissa = match mantissa.split_once('.') {
        Some((whole, part)) => {
            digits(whole) == whole.len()
                && digits(part) == part.len()
                && (!whole.is_empty() || !part.is_empty())
        }
        None => !mantissa.is_empty() && digits(mantissa) == mantissa.len(),
    };
    let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    mantissa && !exponent.is_empty() && digits(exponent) == exponent.len()
}

/// Whether `text` is `[+-]?\d{1,3}(S\d{3})+` for one separator S of `_`, `,`, a no-break space,
/// a narrow no-break space or a space.
fn grouped_form(text: &str) -> bool {
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let lead = text.bytes().take_while(u8::is_ascii_digit).count();
    let Some(separator) = text[lead..].chars().next() else {
        return false;
    };
    if !(1..=3).contains(&lead) || !['_', ',', '\u{a0}', '\u{202f}', ' '].contains(&separator) {
        return false;
    }
    text[lead..]
        .split(separator)
        .skip(1)
        .all(|group| group.len() == 3 && group.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::turn::{Answer, Connection};

    fn answered(status: u16, headers: &[(&str, &str)]) -> TurnError {
        let header = |name: &str| {
            headers
                .iter()
                .find(|(other, _)| *other == name)
                .map(|(_, value)| value.to_string())
        };
        TurnError::Answered(Box::new(Answer {
            status,
            message: "m".into(),
            retry_after: header("retry-after"),
            should_retry: header("x-should-retry"),
            ..Answer::default()
        }))
    }

    fn delay(decision: Decision) -> Option<(u32, u64)> {
        match decision {
            Decision::Retry { attempt, delay, .. } => Some((attempt, delay.as_millis() as u64)),
            _ => None,
        }
    }

    /// min(500 × 2^(n−1), 32000) ms plus 0–25 %: 500–625, 1000–1250, ... then 32000–40000 ms
    /// for retries 7 to 10 (fixtures/print/invalid-key-401.json).
    #[test]
    fn the_backoff_doubles_from_half_a_second_up_to_32_seconds_plus_a_quarter() {
        let lows: Vec<i64> = (1..=10).map(|attempt| backoff(attempt, 0.0)).collect();
        assert_eq!(
            lows,
            [500, 1000, 2000, 4000, 8000, 16000, 32000, 32000, 32000, 32000]
        );
        assert_eq!(backoff(1, 0.999_999), 625);
        assert_eq!(backoff(10, 0.999_999), 40000);
        assert_eq!(backoff(4, 0.5), 4500);
    }

    #[test]
    fn codex_backoff_and_budgets_are_independent() {
        for sample in [0.0, 0.5, 0.999_999] {
            let mut retries = Retries::default();
            for attempt in 1..=5 {
                for policy in [Policy::CodexRequest, Policy::CodexStream] {
                    retries.policy = policy;
                    let error = match policy {
                        Policy::CodexRequest => TurnError::Unreachable(Connection::Dropped),
                        _ => TurnError::StreamStopped {
                            idle: None,
                            partial: None,
                        },
                    };
                    let decision = retries.after(error.clone(), &mut || sample);
                    if attempt == 5 && policy == Policy::CodexRequest {
                        assert_eq!(decision, Decision::Stop(error));
                    } else {
                        let base = 200 << (attempt - 1);
                        let (number, ms) = delay(decision).unwrap();
                        assert_eq!(number, attempt);
                        assert!((base * 9 / 10..=base * 11 / 10).contains(&ms));
                        assert_eq!(ms.cmp(&base), sample.partial_cmp(&0.5).unwrap());
                    }
                }
            }
        }
    }

    #[test]
    fn codex_keeps_the_requested_wait_and_its_cutoff() {
        let first = |value, sample| {
            let mut retries = Retries {
                policy: Policy::CodexRequest,
                ..Default::default()
            };
            delay(retries.after(answered(429, &[("retry-after", value)]), &mut || sample))
        };
        assert_eq!(first("0", 0.0), Some((1, 180)));
        assert_eq!(first("2", 0.999_999), Some((1, 2500)));
        assert_eq!(first("60.5", 0.0), Some((1, 60000)));
        assert_eq!(first("61", 0.0), None);
    }

    /// A persistent 401: ten retries, by the backoff rule, then the Turn gives up with the last
    /// error (fixtures/print/invalid-key-401.json, 401-always-text).
    #[test]
    fn a_persistent_401_is_retried_ten_times_and_then_stops() {
        let mut retries = Retries::default();
        let mut random = || 0.0;
        for attempt in 1..=10 {
            let expected = backoff(attempt, 0.0) as u64;
            assert_eq!(
                delay(retries.after(answered(401, &[]), &mut random)),
                Some((attempt, expected))
            );
        }
        assert_eq!(
            retries.after(answered(401, &[]), &mut random),
            Decision::Stop(answered(401, &[]))
        );
    }

    /// 401, 408, 409, 429 and 5xx are retried, and so are requests that got no response or were
    /// cut before the message started; a 400, a 404 and failures after content are not.
    #[test]
    fn only_failures_before_content_with_a_retried_status_are_sent_again() {
        let mut random = || 0.0;
        for status in [401, 408, 409, 429, 500, 502, 503, 529] {
            let decision = Retries::default().after(answered(status, &[]), &mut random);
            assert_eq!(delay(decision), Some((1, 500)), "{status}");
        }
        for error in [
            TurnError::Unreachable(Connection::Refused),
            TurnError::Unreachable(Connection::Dropped),
            TurnError::Unreachable(Connection::Other("x".into())),
            TurnError::Cut,
        ] {
            let decision = Retries::default().after(error.clone(), &mut random);
            assert_eq!(delay(decision), Some((1, 500)), "{error:?}");
        }
        for error in [
            answered(400, &[]),
            answered(403, &[]),
            answered(404, &[]),
            TurnError::Dropped {
                usage: Box::default(),
                gateway: "ANTHROPIC_BASE_URL",
            },
            TurnError::Failed("x".into()),
            TurnError::Invalid("x".into()),
            TurnError::Interrupted,
        ] {
            let decision = Retries::default().after(error.clone(), &mut random);
            assert_eq!(decision, Decision::Stop(error));
        }
    }

    /// `x-should-retry: false` stops a 500, a 529 or a 429 at once; `true` makes a 400 retried
    /// (fixtures/print/x-should-retry.json, x-should-retry-429.json).
    #[test]
    fn x_should_retry_decides_before_the_status() {
        let mut random = || 0.0;
        for status in [429, 500, 529] {
            let error = answered(status, &[("x-should-retry", "false")]);
            let decision = Retries::default().after(error.clone(), &mut random);
            assert_eq!(decision, Decision::Stop(error), "{status}");
            let error = answered(status, &[("x-should-retry", "true")]);
            assert_eq!(
                delay(Retries::default().after(error, &mut random)),
                Some((1, 500))
            );
        }
        let error = answered(400, &[("x-should-retry", "true")]);
        assert_eq!(
            delay(Retries::default().after(error, &mut random)),
            Some((1, 500))
        );
    }

    #[test]
    fn explicit_service_restrictions_override_a_positive_retry_hint() {
        for kind in ["FreeUsageLimitError", "FreeTierError"] {
            let error = TurnError::Answered(Box::new(Answer {
                status: 429,
                kind: Some(kind.into()),
                should_retry: Some("true".into()),
                ..Answer::default()
            }));
            assert_eq!(
                Retries::default().after(error.clone(), &mut || 0.0),
                Decision::Stop(error)
            );
        }
    }

    /// Three 529s in a row end the Turn as overloaded; another failure between them starts the
    /// count again (fixtures/print/retry-notice-terminal-stderr.json, 529x3;
    /// retry-after-529-long-and-short.json, two 500s and then two 529s).
    #[test]
    fn three_overloaded_answers_in_a_row_end_the_turn() {
        let mut random = || 0.0;
        let mut retries = Retries::default();
        assert_eq!(
            delay(retries.after(answered(529, &[]), &mut random)),
            Some((1, 500))
        );
        assert_eq!(
            delay(retries.after(answered(529, &[]), &mut random)),
            Some((2, 1000))
        );
        let TurnError::Answered(answer) = answered(529, &[]) else {
            unreachable!()
        };
        assert_eq!(
            retries.after(answered(529, &[]), &mut random),
            Decision::Stop(TurnError::Overloaded(answer))
        );
        let mut retries = Retries::default();
        for (status, attempt) in [(529, 1), (529, 2), (500, 3), (529, 4), (529, 5)] {
            let decision = retries.after(answered(status, &[]), &mut random);
            assert_eq!(delay(decision).map(|(n, _)| n), Some(attempt), "{status}");
        }
    }

    /// `retry-after` sets the wait where it is longer than the backoff, with up to a quarter more;
    /// above 60 s it ends the Turn; an HTTP-date, `retry-after-ms` and a negative value leave the
    /// backoff; 60.5 reads as 60 (fixtures/print/rate-limit-429.json, retry-after-529-500.json,
    /// retry-after-529-long-and-short.json, retry-after-http-date-and-sixty.json).
    #[test]
    fn retry_after_sets_a_longer_wait_and_ends_the_turn_above_a_minute() {
        let mut low = || 0.0;
        let header = |value| answered(429, &[("retry-after", value)]);
        let first = |value, random: &mut dyn FnMut() -> f64| {
            delay(Retries::default().after(header(value), random))
        };
        assert_eq!(first("2", &mut low), Some((1, 2000)));
        assert_eq!(first("2", &mut || 0.999_999), Some((1, 2500)));
        assert_eq!(first("60", &mut low), Some((1, 60000)));
        assert_eq!(first("60.5", &mut low), Some((1, 60000)));
        assert_eq!(first(" 7", &mut low), Some((1, 7000)));
        for ignored in ["Wed, 09 Dec 2026 10:00:00 GMT", "", "-5", "soon"] {
            assert_eq!(first(ignored, &mut low), Some((1, 500)), "{ignored:?}");
        }
        for too_long in ["61", "120", "3600"] {
            let decision = Retries::default().after(header(too_long), &mut low);
            assert_eq!(decision, Decision::Stop(header(too_long)), "{too_long}");
        }
        // Below the backoff the header changes nothing: retry 3 waits 2000 ms, not 1000.
        let mut retries = Retries::default();
        let one = |retries: &mut Retries| {
            delay(retries.after(answered(500, &[("retry-after", "1")]), &mut || 0.0))
        };
        assert_eq!(one(&mut retries), Some((1, 1000)));
        assert_eq!(one(&mut retries), Some((2, 1000)));
        assert_eq!(one(&mut retries), Some((3, 2000)));
        assert_eq!(one(&mut retries), Some((4, 4000)));
    }

    /// After the last streaming attempt is cut after its status line, the request is sent once
    /// more without streaming; any other last failure gives up.
    #[test]
    fn a_cut_on_every_attempt_ends_with_one_unstreamed_request() {
        let mut random = || 0.0;
        let mut retries = Retries::default();
        for attempt in 1..=10 {
            let decision = retries.after(TurnError::Cut, &mut random);
            assert_eq!(delay(decision).map(|(n, _)| n), Some(attempt));
        }
        assert_eq!(
            retries.after(TurnError::Cut, &mut random),
            Decision::Unstreamed
        );
    }

    /// A stream that sends no event for its idle limit is sent again at once and unannounced,
    /// and the next such stream once more without streaming (chunk-apeq4vjx.js, "retrying
    /// streaming (1/1)" and `LYe`); Codex keeps its own stream retries.
    #[test]
    fn a_stalled_stream_is_sent_again_and_then_without_streaming() {
        let stalled = || TurnError::StreamStopped {
            idle: Some(Duration::from_secs(300)),
            partial: None,
        };
        let mut random = || 0.0;
        let mut retries = Retries::default();
        assert_eq!(retries.after(stalled(), &mut random), Decision::Resend);
        assert_eq!(retries.after(stalled(), &mut random), Decision::Unstreamed);
        let mut retries = Retries {
            policy: Policy::CodexStream,
            ..Retries::default()
        };
        assert_eq!(delay(retries.after(stalled(), &mut || 0.5)), Some((1, 200)));
    }

    /// A response head that did not come within the first-byte window is sent again once, at
    /// once, announced as the last retry; the second gives up (chunk-apeq4vjx.js, `KWo`, `GWo`).
    #[test]
    fn a_missing_response_head_is_sent_again_once() {
        let unanswered = |retry| {
            TurnError::Unreachable(Connection::NoResponse {
                waited: Duration::from_secs(181),
                retry,
            })
        };
        let mut random = || 0.0;
        let mut retries = Retries::default();
        assert_eq!(
            retries.after(answered(529, &[]), &mut random),
            Decision::Retry {
                attempt: 1,
                max_retries: MAX_RETRIES,
                delay: Duration::from_millis(500),
            }
        );
        assert_eq!(
            retries.after(unanswered(None), &mut random),
            Decision::Retry {
                attempt: 2,
                max_retries: 2,
                delay: Duration::ZERO,
            }
        );
        let last = unanswered(Some(Duration::from_secs(599)));
        assert_eq!(
            retries.after(last.clone(), &mut random),
            Decision::Stop(last)
        );
    }

    /// A wait over a minute is announced with the whole delay, then the time left every 30 s
    /// (60666, 30666 and 666 ms); a shorter one once.
    #[test]
    fn a_wait_over_a_minute_is_announced_every_thirty_seconds() {
        let ms = |values: Vec<Duration>| -> Vec<u64> {
            values
                .iter()
                .map(|value| value.as_millis() as u64)
                .collect()
        };
        assert_eq!(
            ms(announcements(Duration::from_millis(60_666))),
            [60_666, 30_666, 666]
        );
        assert_eq!(ms(announcements(Duration::from_millis(60_000))), [60_000]);
        assert_eq!(
            ms(announcements(Duration::from_millis(90_000))),
            [90_000, 60_000, 30_000]
        );
        assert_eq!(ms(announcements(Duration::from_millis(39_000))), [39_000]);
    }

    #[test]
    fn integers_read_as_parse_int_reads_them() {
        assert_eq!(parse_int("60"), Some(60));
        assert_eq!(parse_int("60.5"), Some(60));
        assert_eq!(parse_int(" \t+3x"), Some(3));
        assert_eq!(parse_int("-12"), Some(-12));
        assert_eq!(parse_int("Wed, 09 Dec 2026"), None);
        assert_eq!(parse_int(""), None);
        assert_eq!(parse_int("-"), None);
        assert_eq!(parse_int("99999999999999999999999"), Some(i64::MAX));
    }
}
