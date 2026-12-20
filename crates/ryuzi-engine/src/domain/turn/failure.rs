//! How the input adapters name a Turn that got no reply: the comparator's message for each
//! failure before response content once the retries are over (ADR 0009, ADR 0040), and for a
//! connection dropped after the response started.

use std::borrow::Cow;

use crate::domain::turn::{Answer, Connection, TurnError};

/// The comparator's message for a connection that ended after the response started
/// (fixtures/print/connection-reset-after-response-start.json), or was closed or reset before it
/// (fixtures/print/connection-error-before-response.json), naming `gateway`, the variable Ryuzi
/// reads that Provider's base URL from: `ANTHROPIC_BASE_URL`, as the comparator's names it (ADR
/// 0004, ADR 0008), or `OPENAI_BASE_URL` for the OpenAI Provider.
pub fn connection_dropped(gateway: &str) -> String {
    format!(
        "API Error: Connection dropped (ECONNRESET). Check the gateway set in {gateway}, then try \
         again."
    )
}

/// The comparator's message for a refused connection
/// (fixtures/print/connection-error-before-response.json).
const CONNECTION_REFUSED: &str =
    "API Error: Connection refused — a firewall or proxy may be blocking it (ECONNREFUSED)";

/// The comparator's message for a 401 with a key from the environment
/// (fixtures/print/invalid-key-401.json).
pub const INVALID_KEY: &str = "Invalid API key · Fix external API key";

/// Why the Turn got no reply, as the user reads it: the comparator's message for an error status
/// (fixtures/print/rate-limit-429.json, x-should-retry.json, retry-after-529-500.json and
/// failures-json-and-stream-json.json), three overloaded answers in a row
/// (retry-notice-terminal-stderr.json) and a connection that failed; Ryuzi's own reason for
/// other failures.
pub fn reason(error: &TurnError) -> Cow<'_, str> {
    match error {
        TurnError::Failed(reason) | TurnError::Invalid(reason) => Cow::Borrowed(reason),
        TurnError::Answered(answer) => Cow::Owned(answered(answer)),
        TurnError::Overloaded(answer) => Cow::Owned(format!(
            "API Error: Repeated 529 Overloaded errors. The API is at capacity — this is usually \
             temporary. Try again in a moment.{}",
            gateway(answer)
        )),
        TurnError::Unreachable(Connection::Refused) => Cow::Borrowed(CONNECTION_REFUSED),
        TurnError::Unreachable(Connection::Other(reason)) => {
            Cow::Owned(format!("API Error: Unable to connect to API ({reason})"))
        }
        TurnError::Dropped { gateway, .. } => Cow::Owned(connection_dropped(gateway)),
        TurnError::StreamStopped {
            idle: Some(limit), ..
        } => Cow::Owned(format!(
            "API Error: No data arrived on the reply stream for {} seconds.",
            limit.as_secs()
        )),
        TurnError::StreamStopped { idle: None, .. } => {
            Cow::Borrowed("API Error: The stream stopped before the reply was complete.")
        }
        // Only the Anthropic adapter retries before response content, so only its requests end
        // this way.
        TurnError::Unreachable(Connection::Dropped) | TurnError::Cut => {
            Cow::Owned(connection_dropped("ANTHROPIC_BASE_URL"))
        }
        TurnError::Interrupted => Cow::Borrowed("Interrupted"),
    }
}

/// The comparator's message for an error status: a 401's own, a 429 as a rejected request with
/// the Provider's message, a server error with its status, the message without its closing
/// punctuation and the server-side advice, and any other status with its message.
fn answered(answer: &Answer) -> String {
    let Answer {
        status, message, ..
    } = answer;
    // Go supplies its own safe diagnosis, shared with the usage command.
    if answer.gateway.as_deref() == Some("OpenCode Go") && matches!(status, 401 | 403 | 429) {
        return message.clone();
    }
    match status {
        401 => INVALID_KEY.to_owned(),
        403 if message.is_empty() => {
            "Failed to authenticate. API Error: 403 status code (no body)".into()
        }
        429 => {
            let mut reason = format!("API Error: Request rejected (429) · {message}");
            if let Some(seconds) = opencode_wait(answer) {
                let unit = if seconds == 1 { "second" } else { "seconds" };
                reason.push_str(&format!(" Retry after {seconds} {unit}."));
            }
            reason
        }
        500.. => format!(
            "API Error: {status} {}. This is a server-side issue, usually temporary — try again \
             in a moment.{}",
            message.trim_end_matches(['.', '!', '?', '…']),
            gateway(answer)
        ),
        _ => format!("API Error: {status} {message}"),
    }
}

/// Only show a numeric wait. A raw header can contain arbitrary provider text.
pub fn opencode_wait(answer: &Answer) -> Option<u64> {
    if answer.status != 429 || answer.gateway.as_deref() != Some("opencode.ai") {
        return None;
    }
    answer
        .retry_after
        .as_deref()?
        .parse()
        .ok()
        .filter(|s| *s > 0)
}

/// The comparator's advice to check the server requests went to, when it is not the Provider's
/// own.
fn gateway(answer: &Answer) -> String {
    answer
        .gateway
        .as_ref()
        .map(|gateway| format!(" If it persists, check your inference gateway ({gateway})."))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_stream_errors_name_the_cause() {
        let stopped = |idle| TurnError::StreamStopped {
            idle,
            partial: None,
        };
        assert_eq!(
            reason(&stopped(Some(std::time::Duration::from_secs(300)))),
            "API Error: No data arrived on the reply stream for 300 seconds."
        );
        assert_eq!(
            reason(&stopped(None)),
            "API Error: The stream stopped before the reply was complete."
        );
    }

    #[test]
    fn opencode_free_429_shows_the_wait_only_for_valid_seconds() {
        let mut answer = Answer {
            status: 429,
            message: "FreeUsageLimitError: Limit reached.".into(),
            gateway: Some("opencode.ai".into()),
            retry_after: Some("3600".into()),
            ..Answer::default()
        };
        let base = "API Error: Request rejected (429) · FreeUsageLimitError: Limit reached.";
        assert_eq!(
            answered(&answer),
            format!("{base} Retry after 3600 seconds.")
        );
        answer.retry_after = Some("1".into());
        assert_eq!(answered(&answer), format!("{base} Retry after 1 second."));
        for header in ["0", "-1", "invalid", "5\nprivate"] {
            answer.retry_after = Some(header.into());
            assert_eq!(answered(&answer), base);
        }
        answer.gateway = None;
        answer.retry_after = Some("99".into());
        assert_eq!(answered(&answer), base);
    }

    #[test]
    fn a_dropped_connection_names_the_providers_gateway() {
        assert_eq!(
            connection_dropped("ANTHROPIC_BASE_URL"),
            "API Error: Connection dropped (ECONNRESET). Check the gateway set in \
             ANTHROPIC_BASE_URL, then try again."
        );
        let dropped = TurnError::Dropped {
            usage: Box::default(),
            gateway: "OPENAI_BASE_URL",
        };
        assert_eq!(
            reason(&dropped),
            "API Error: Connection dropped (ECONNRESET). Check the gateway set in \
             OPENAI_BASE_URL, then try again."
        );
    }

    fn answer(status: u16, message: &str) -> Box<Answer> {
        Box::new(Answer {
            status,
            message: message.into(),
            gateway: Some("127.0.0.1:9".into()),
            ..Answer::default()
        })
    }

    /// The comparator's messages, as the print fixtures record them with the mock's bodies.
    #[test]
    fn failures_read_as_the_comparators_messages() {
        let gateway = " If it persists, check your inference gateway (127.0.0.1:9).";
        let cases = [
            (
                TurnError::Answered(answer(401, "invalid x-api-key")),
                INVALID_KEY.to_owned(),
            ),
            (
                TurnError::Answered(answer(429, "mock-provider: rate limited")),
                "API Error: Request rejected (429) · mock-provider: rate limited".to_owned(),
            ),
            (
                TurnError::Answered(answer(500, "Internal server error")),
                format!(
                    "API Error: 500 Internal server error. This is a server-side issue, usually \
                     temporary — try again in a moment.{gateway}"
                ),
            ),
            (
                TurnError::Answered(answer(529, "Overloaded.")),
                format!(
                    "API Error: 529 Overloaded. This is a server-side issue, usually temporary — \
                     try again in a moment.{gateway}"
                ),
            ),
            (
                TurnError::Answered(answer(400, "mock-provider: invalid request")),
                "API Error: 400 mock-provider: invalid request".to_owned(),
            ),
            (
                TurnError::Overloaded(answer(529, "Overloaded")),
                format!(
                    "API Error: Repeated 529 Overloaded errors. The API is at capacity — this is \
                     usually temporary. Try again in a moment.{gateway}"
                ),
            ),
            (
                TurnError::Unreachable(Connection::Refused),
                CONNECTION_REFUSED.to_owned(),
            ),
            (
                TurnError::Unreachable(Connection::Dropped),
                connection_dropped("ANTHROPIC_BASE_URL"),
            ),
            (TurnError::Cut, connection_dropped("ANTHROPIC_BASE_URL")),
            (
                TurnError::Dropped {
                    usage: Box::default(),
                    gateway: "ANTHROPIC_BASE_URL",
                },
                connection_dropped("ANTHROPIC_BASE_URL"),
            ),
        ];
        for (error, message) in cases {
            assert_eq!(reason(&error), message, "{error:?}");
        }
        let mut own = answer(500, "Internal server error");
        own.gateway = None;
        assert!(reason(&TurnError::Answered(own)).ends_with("try again in a moment."));
    }
}
