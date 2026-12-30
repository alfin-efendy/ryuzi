//! What an Anthropic reply's headers say: a subscription's limit levels, and the answer of an
//! error response with its retry and rate-limit headers.

use std::sync::OnceLock;

use regex::{Captures, Regex};
use serde_json::{json, Value};

use crate::domain::image::{Key, Listed, Pointed};
use crate::domain::turn::{Answer, Limit, TurnError};

/// The headers of an error response that bear on a retry or on how the error is shown.
pub(super) const ANSWER_HEADERS: [&str; 4] = [
    "retry-after",
    "x-should-retry",
    "anthropic-ratelimit-unified-representative-claim",
    "anthropic-ratelimit-unified-reset",
];

/// The headers that mark a subscription's 429 as the account's own limit, with any value.
pub(super) const PLAN_LIMIT_HEADERS: [&str; 2] = [
    "anthropic-ratelimit-unified-representative-claim",
    "anthropic-ratelimit-unified-overage-status",
];

pub(super) fn unix_now() -> u64 {
    super::super::process::unix_now()
}

/// A header's finite number.
pub(super) fn plan_seconds(value: Option<&str>) -> Option<f64> {
    value?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// A reset time in seconds since 1970 that lies after `now`, and no further away than a
/// remembered limit is kept.
pub(super) fn plan_reset(seconds: f64, now: u64) -> Option<u64> {
    let seconds = seconds.ceil();
    (seconds > now as f64 && seconds <= now.saturating_add(super::super::quota::MAX_WAIT) as f64)
        .then_some(seconds as u64)
}

/// The account's limit levels a Claude subscription reply carries, as the first-party client
/// reads them from its headers (`header`): none when `anthropic-ratelimit-unified-status` is
/// absent, for the limiter did not run; otherwise the five-hour and the seven-day window, each
/// only with a used fraction from 0 to 1 and a reset in `plan_reset`'s bounds, kept as the
/// percentage and the reset `ryuzi usage` saves.
pub(super) fn plan_levels<'a>(
    header: impl Fn(&str) -> Option<&'a str>,
    now: u64,
) -> Option<(Option<Value>, Option<Value>)> {
    header("anthropic-ratelimit-unified-status")?;
    let window = |abbreviation: &str| {
        let field = |name: &str| {
            plan_seconds(header(&format!(
                "anthropic-ratelimit-unified-{abbreviation}-{name}"
            )))
        };
        let used = field("utilization").filter(|fraction| (0.0..=1.0).contains(fraction))?;
        let reset = plan_reset(field("reset")?, now)?;
        // Hundredths of a percent, so that 0.07 is saved as 7, not 7.000000000000001; -0 as 0,
        // and a fraction below 1 below 100, for only a full window is at the limit.
        let percent = (used.abs() * 10_000.0).round() / 100.0;
        let percent = if used < 1.0 {
            percent.min(99.99)
        } else {
            percent
        };
        Some(json!({"used": percent, "reset": reset}))
    };
    Some((window("5h"), window("7d")))
}

/// Until when a reply that succeeded says that its account goes on beyond the plan, on extra usage:
/// a window is above the full one, or the limiter refused while overage is allowed, or overage is in
/// use (static reading of the reference 2.1.201, `isUsingOverage` and `overageInUse`).
pub(super) fn beyond_plan<'a>(header: impl Fn(&str) -> Option<&'a str>, now: u64) -> Option<u64> {
    let field = |name: &str| header(&format!("anthropic-ratelimit-unified-{name}"));
    let reset = |name: &str| plan_reset(plan_seconds(field(name))?, now);
    let allowed = matches!(field("overage-status"), Some("allowed" | "allowed_warning"));
    let told = field("status")? == "rejected" && allowed || field("overage-in-use") == Some("true");
    let windows = [
        ("5h-utilization", "5h-reset"),
        ("7d-utilization", "7d-reset"),
    ];
    let full = windows.into_iter().filter_map(|(used, until)| {
        let used = plan_seconds(field(used))?;
        (used > 1.0 || told && used == 1.0).then(|| reset(until))?
    });
    full.max().or_else(|| reset("reset").filter(|_| told))
}

/// The answer of an error `status` with `body`, its headers as `header` gives them: the error's
/// message and type from the body (the whole body when it names no message), the request's ID,
/// the `retry-after` and `x-should-retry` headers, the rate limit the Provider names as the one
/// the request reached, and the server's `gateway`.
pub(crate) fn answered<'a>(
    status: u16,
    header: impl Fn(&str) -> Option<&'a str>,
    body: &str,
    request_id: Option<String>,
    gateway: Option<String>,
) -> TurnError {
    let owned = |name: &str| header(name).map(str::to_owned);
    let reset =
        header("anthropic-ratelimit-unified-reset").and_then(|reset| reset.trim().parse().ok());
    let limit = owned("anthropic-ratelimit-unified-representative-claim")
        .or_else(|| reset.map(|_| String::new()))
        .map(|claim| Limit { claim, reset });
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let field = |name: &str| {
        parsed
            .as_ref()
            .and_then(|parsed| parsed["error"][name].as_str())
            .map(str::to_owned)
    };
    let kind = field("type");
    TurnError::Answered(Box::new(Answer {
        status,
        account_refused: super::super::credentials::refused(status, kind.as_deref(), None),
        message: field("message").unwrap_or_else(|| body.to_owned()),
        body: body.to_owned(),
        kind,
        request_id,
        retry_after: owned("retry-after"),
        should_retry: owned("x-should-retry"),
        limit,
        reached: None,
        gateway,
        provider: None,
        pictures: Default::default(),
    }))
}

/// The pictures of the request `sent` that a 400's `answer` points at: the one at the path its
/// message names (chunk-xprtf9ga.js, `qAa`), and, when it lists pictures over a side limit,
/// those at its `error.details.paths` (chunk-1b4j8rqh.js `rec`, chunk-apeq4vjx.js `AZt`).
pub(super) fn pointed(sent: &str, answer: &Answer) -> Pointed {
    static NAMED: OnceLock<Regex> = OnceLock::new();
    static LISTED: OnceLock<Regex> = OnceLock::new();
    if answer.status != 400 {
        return Pointed::default();
    }
    let body: Value = serde_json::from_str(&answer.body).unwrap_or_default();
    let details = &body["error"]["details"];
    let paths: Option<Vec<&str>> = details["paths"]
        .as_array()
        .filter(|paths| !paths.is_empty())
        .filter(|_| details["error_code"] == "image_dimensions_too_large")
        .and_then(|paths| paths.iter().map(Value::as_str).collect());
    let listed = paths.zip(details["max_side_length_pixels"].as_u64());
    let named = NAMED
        .get_or_init(|| {
            Regex::new(
                r"messages[.\[](\d+)[\].]+content[.\[](\d+)[\].]+(?:tool_result[.\[]content[.\[](\d+)[\].]+)?image",
            )
            .expect("a valid pattern")
        })
        .captures(&answer.message);
    // A request with pictures is large: it is read only for an error that points into it.
    if named.is_none() && listed.is_none() {
        return Pointed::default();
    }
    let sent: Value = serde_json::from_str(sent).unwrap_or_default();
    let picture = |path: &Captures<'_>| {
        let number = |at: usize| path.get(at).and_then(|found| found.as_str().parse().ok());
        let message: usize = number(1)?;
        let block: usize = number(2)?;
        let block = &sent["messages"][message]["content"][block];
        let block = match number(3) {
            Some(nested) => &block["content"][nested],
            // A result's path without a place in its content names the picture it holds.
            None if block["type"] == "tool_result" => {
                let blocks = block["content"].as_array()?;
                blocks.iter().find(|block| block["type"] == "image")?
            }
            None => block,
        };
        let data = block["source"]["data"].as_str();
        data.filter(|_| block["type"] == "image").map(Key::of)
    };
    let listed = listed.map(|(paths, max_side)| {
        let path = LISTED.get_or_init(|| {
            Regex::new(r"^messages\.(\d+)\.content\.(\d+)(?:\.content\.(\d+))?$")
                .expect("a valid pattern")
        });
        let found = paths.iter().filter_map(|listed| path.captures(listed));
        Listed {
            pictures: found.filter_map(|path| picture(&path)).collect(),
            max_side,
        }
    });
    Pointed {
        listed,
        named: named.as_ref().and_then(picture),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_reset_header_can_stand_alone() {
        let header =
            |name: &str| (name == "anthropic-ratelimit-unified-reset").then_some("2000000000");
        let TurnError::Answered(answer) = answered(429, header, "limited", None, None) else {
            panic!("missing answer");
        };
        assert_eq!(answer.limit.unwrap().reset, Some(2_000_000_000));
    }

    /// Served beyond the plan is a reply with a window above the full one, or one that says so: its
    /// limiter refused and overage is allowed, or overage is in use (tests/fixtures/print/
    /// rate-limit-unified-200.json, `unified-rejected-overage-reply-sj`). A full window alone is not.
    #[test]
    fn a_reply_beyond_the_plan_says_so() {
        let beyond = |status: &str, used: &str, word: Option<(&str, &str)>| {
            let mut headers = vec![
                ("status", status),
                ("reset", "1800003600"),
                ("7d-utilization", used),
                ("7d-reset", "1800691200"),
            ];
            headers.extend(word);
            let header = |name: &str| {
                let name = name.strip_prefix("anthropic-ratelimit-unified-")?;
                let mut headers = headers.iter().filter(|(other, _)| *other == name);
                headers.next().map(|(_, value)| *value)
            };
            beyond_plan(header, 1_800_000_000)
        };
        let (week, told) = (Some(1_800_691_200), Some(1_800_003_600));
        assert_eq!(beyond("allowed", "1.02", None), week);
        assert_eq!(beyond("allowed", "1", None), None);
        assert_eq!(beyond("rejected", "1", None), None);
        for allowed in ["allowed", "allowed_warning"] {
            let word = Some(("overage-status", allowed));
            assert_eq!(beyond("rejected", "1", word), week);
            assert_eq!(beyond("rejected", "0.4", word), told);
            assert_eq!(beyond("allowed", "1", word), None);
        }
        let word = Some(("overage-status", "rejected"));
        assert_eq!(beyond("rejected", "1", word), None);
        assert_eq!(
            beyond("allowed", "1", Some(("overage-in-use", "true"))),
            week
        );
    }

    /// The levels need the status header; a window needs a used fraction from 0 to 1 and a reset
    /// ahead within eight days, and is kept as a percentage.
    #[test]
    fn plan_levels_keep_only_a_fraction_with_a_reset_ahead() {
        fn levels(headers: &[(&str, &str)]) -> Option<(Option<Value>, Option<Value>)> {
            plan_levels(
                |name| {
                    headers
                        .iter()
                        .find(|(other, _)| *other == name)
                        .map(|(_, value)| *value)
                },
                1_800_000_000,
            )
        }
        let status = ("anthropic-ratelimit-unified-status", "allowed");
        let both = [
            ("anthropic-ratelimit-unified-5h-utilization", "0.07"),
            ("anthropic-ratelimit-unified-5h-reset", "1800003600"),
            ("anthropic-ratelimit-unified-5h-status", "allowed"),
            ("anthropic-ratelimit-unified-7d-utilization", "1"),
            ("anthropic-ratelimit-unified-7d-reset", "1800691200"),
            ("anthropic-ratelimit-unified-7d-status", "rejected"),
        ];
        assert_eq!(levels(&both), None);
        let mut carried = vec![status];
        carried.extend(both);
        assert_eq!(
            levels(&carried),
            Some((
                Some(json!({"used": 7.0, "reset": 1_800_003_600u64})),
                Some(json!({"used": 100.0, "reset": 1_800_691_200u64})),
            ))
        );
        for (utilization, reset) in [
            ("1.5", Some("1800003600")),
            ("-0.1", Some("1800003600")),
            ("NaN", Some("1800003600")),
            ("42%", Some("1800003600")),
            ("0.5", None),
            ("0.5", Some("1799999999")),
            ("0.5", Some("1800000000")),
            ("0.5", Some("1800691201")),
            ("0.5", Some("inf")),
        ] {
            let mut headers = vec![
                status,
                ("anthropic-ratelimit-unified-5h-utilization", utilization),
            ];
            headers.extend(reset.map(|reset| ("anthropic-ratelimit-unified-5h-reset", reset)));
            assert_eq!(
                levels(&headers),
                Some((None, None)),
                "{utilization} {reset:?}"
            );
        }
        // Only a fraction of 1 is at the limit, and -0 is 0.
        for (utilization, expected) in [
            ("0.999996", 99.99),
            ("0.99995", 99.99),
            ("0.99994", 99.99),
            ("1", 100.0),
            ("-0", 0.0),
            ("0", 0.0),
        ] {
            let headers = [
                status,
                ("anthropic-ratelimit-unified-5h-utilization", utilization),
                ("anthropic-ratelimit-unified-5h-reset", "1800003600"),
            ];
            let (session, _) = levels(&headers).unwrap();
            let used = session.unwrap()["used"].as_f64().unwrap();
            assert_eq!(used, expected, "{utilization}");
            assert!(used.is_sign_positive(), "{utilization}");
            assert_eq!(format!("{used}% used"), format!("{expected}% used"));
        }
    }

    /// An error answer names the body's message and type, or the whole body when it is not an
    /// API error; the headers that bear on a retry, as sent; and the rate limit of a rejected
    /// request (fixtures/print/rate-limit-unified-429.json).
    #[test]
    fn error_answers_name_their_message_type_and_retry_headers() {
        let body = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        let none = |_: &str| None;
        let TurnError::Answered(answer) = answered(401, none, body, Some("req_1".into()), None)
        else {
            panic!("not an answer");
        };
        assert_eq!(
            *answer,
            Answer {
                status: 401,
                account_refused: true,
                message: "invalid x-api-key".into(),
                body: body.into(),
                kind: Some("authentication_error".into()),
                request_id: Some("req_1".into()),
                ..Answer::default()
            }
        );
        let TurnError::Answered(answer) = answered(502, none, "Bad gateway", None, None) else {
            panic!("not an answer");
        };
        assert_eq!(
            (answer.message.as_str(), answer.kind),
            ("Bad gateway", None)
        );
        let headers = [
            ("retry-after", "2"),
            ("x-should-retry", "false"),
            (
                "anthropic-ratelimit-unified-representative-claim",
                "five_hour",
            ),
            ("anthropic-ratelimit-unified-reset", "1800000000"),
        ];
        let header = |name: &str| {
            headers
                .iter()
                .find(|(other, _)| *other == name)
                .map(|(_, value)| *value)
        };
        let gateway = Some("127.0.0.1:9".to_owned());
        let TurnError::Answered(answer) = answered(429, header, body, None, gateway.clone()) else {
            panic!("not an answer");
        };
        assert_eq!(answer.retry_after.as_deref(), Some("2"));
        assert_eq!(answer.should_retry.as_deref(), Some("false"));
        assert_eq!(
            answer.limit,
            Some(Limit {
                claim: "five_hour".into(),
                reset: Some(1_800_000_000)
            })
        );
        assert_eq!(answer.gateway, gateway);
    }
}
