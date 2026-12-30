//! How the input adapters name a Turn that got no reply: the comparator's message for each
//! failure before response content once the retries are over (ADR 0009, ADR 0040), and for a
//! connection dropped or a stream stalled after the response started.

use std::borrow::Cow;
use std::time::Duration;

use crate::domain::turn::{Answer, Connection, Reply, TurnError, Unfinished};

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
    reason_in(error, false)
}

/// [`reason`], in a client that has `/compact` when `compact` is set: the shell.
pub fn reason_in(error: &TurnError, compact: bool) -> Cow<'_, str> {
    match error {
        TurnError::Failed(reason) | TurnError::Invalid(reason) => Cow::Borrowed(reason),
        TurnError::Answered(answer) if many_image_refusal(answer) => {
            Cow::Owned(many_images(&answer.message, compact))
        }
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
        // The comparator goes on to name the variables that lengthen the window, which Ryuzi
        // does not read yet (f05-turns-and-streaming/09 and 10).
        TurnError::Unreachable(Connection::NoResponse { waited, retry }) => {
            let waited = match retry {
                Some(retry) => format!(
                    "waited {}, then {} on the retry",
                    rounded(*waited),
                    rounded(*retry)
                ),
                None => format!("waited {}", rounded(*waited)),
            };
            Cow::Owned(format!(
                "API Error: No response from API within the first-byte window ({waited})"
            ))
        }
        TurnError::Dropped { gateway, .. } => Cow::Owned(connection_dropped(gateway)),
        TurnError::Stalled { shown: true, .. } => Cow::Borrowed(
            "API Error: The response stopped arriving. The response above may be incomplete.",
        ),
        TurnError::Stalled { shown: false, .. } => Cow::Borrowed(
            "API Error: The response stalled before a response was produced. Try again.",
        ),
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
        TurnError::SignIn { error, .. } => reason_in(error, compact),
        TurnError::Interrupted => Cow::Borrowed("Interrupted"),
    }
}

/// The comparator's message for a Turn of `model` that ended with an unfinished reply once its
/// tries were spent (fixtures/print/unfinished-reply.json, main-refusal-thinking-4 and
/// main-tooluse-thinking-4). A refusal's ends before the comparator's help link and the IDs of
/// the request and the message, and names Anthropic's policy for its own Models alone.
pub fn unfinished(why: Unfinished, model: &str) -> String {
    match why {
        Unfinished::Refused => {
            let policy = match model.starts_with("claude-") {
                true => " (https://www.anthropic.com/legal/aup)",
                false => "",
            };
            let model = model_name(model);
            format!(
                "API Error: {model}'s safeguards flagged this message{policy}. This sometimes \
                 happens with safe, normal conversations. Ryuzi can't respond to this message \
                 with {model}.\n\nTry rephrasing the request in a new session or change your \
                 model."
            )
        }
        Unfinished::NoCall => {
            "The model's tool call could not be parsed (retry also failed).".to_owned()
        }
    }
}

/// Why a sub-agent failed whose last `reply` was cut short at the output limit
/// ([`Reply::cut_short`]), with its output tokens where the Provider told them: Ryuzi's own words,
/// as the comparator's name a variable that Ryuzi does not read (f05-turns-and-streaming/R8).
pub fn cut_short(reply: &Reply) -> String {
    let after = match reply.usage.missing_output {
        true => String::new(),
        false => {
            let tokens = reply.usage.context().output_tokens;
            format!(", after {tokens} output tokens,")
        }
    };
    let at = match reply.cut_call {
        true => "in the middle of a tool call, which did not run",
        false => "before it had any text",
    };
    format!("The last reply stopped at the output limit{after} {at}.")
}

/// The line behind a sub-agent's last text that the output limit cut, for its caller.
pub const CUT_TEXT: &str = "\n[This reply was cut at the output limit.]";

/// What the user is told as a Turn of `model` goes on from an unfinished reply: the comparator's
/// notice for a refused one, and Ryuzi's own words for one without its call, which the
/// comparator tells only the Model.
pub fn going_on(why: Unfinished, model: &str) -> String {
    match why {
        Unfinished::Refused => format!(
            "{}'s safeguards stopped the response above · continuing once with that noted",
            model_name(model)
        ),
        Unfinished::NoCall => {
            "The response above held no valid tool call · asking for the call again".to_owned()
        }
    }
}

/// The name of the Claude Model `id` as the comparator's messages write it, `Opus 5.5` for
/// claude-opus-5-5, without a dated ID's date; any other ID as it is.
fn model_name(id: &str) -> String {
    let named = || {
        let (family, version) = id.strip_prefix("claude-")?.split_once('-')?;
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if !family.bytes().all(|b| b.is_ascii_lowercase()) || !version.split('-').all(digits) {
            return None;
        }
        let version: Vec<_> = version.split('-').filter(|part| part.len() < 8).collect();
        let (first, rest) = family.split_at_checked(1)?;
        Some(format!(
            "{}{rest} {}",
            first.to_ascii_uppercase(),
            version.join(".")
        ))
    };
    named().unwrap_or_else(|| id.to_owned())
}

/// The comparator's message for an error status ([`status_text`]). One about the key names a
/// Provider that is none of the conversation's, whose key a person takes for the one refused
/// otherwise: Ryuzi's own.
fn answered(answer: &Answer) -> String {
    let text = status_text(answer);
    match &answer.provider {
        Some(provider) if matches!(answer.status, 401 | 403) => format!("{provider}: {text}"),
        _ => text,
    }
}

/// The comparator's message for an error status: a 401's own, a 429 as a rejected request with
/// the Provider's message, a server error with its status, the message without its closing
/// punctuation and the server-side advice, and any other status with its message.
fn status_text(answer: &Answer) -> String {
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
            if let Some(reached) = &answer.reached {
                reason.push_str(&reached.sentence(message));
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

/// Whether `answer` refuses a request for a picture over the many-image limit (chunk-apeq4vjx.js,
/// `Vro`).
fn many_image_refusal(answer: &Answer) -> bool {
    answer.status == 400
        && answer.message.contains("image dimensions exceed")
        && answer.message.contains("many-image")
}

/// The comparator's message for a request still refused for a picture over the many-image limit
/// once no picture is left to replace: the limit when `message` names it, then `/compact` in a
/// client that has it (`compact`), else a new Session (chunk-apeq4vjx.js, `Ijs` and `p4o`).
fn many_images(message: &str, compact: bool) -> String {
    let limit = message
        .split_once("many-image requests: ")
        .and_then(|(_, rest)| {
            let digits = &rest[..rest.bytes().take_while(u8::is_ascii_digit).count()];
            let named = !digits.is_empty() && rest[digits.len()..].starts_with(" pixels");
            named.then(|| format!(" ({digits}px)"))
        })
        .unwrap_or_default();
    let opening = format!(
        "An image in the conversation exceeds the dimension limit for many-image requests{limit}."
    );
    match compact {
        true => format!(
            "{opening} Run /compact to remove old images from context, or start a new session."
        ),
        false => format!("{opening} Start a new session with fewer images."),
    }
}

/// The comparator's notice for a request that went again without a picture: the shell, when
/// `shell` is set, names the keys that edit the message (chunk-apeq4vjx.js, `lue` and `Vxe`).
pub fn pictures_removed(shell: bool) -> &'static str {
    match shell {
        true => {
            "API Error: an image in the conversation could not be processed and was removed. \
             Double press esc to edit your message, or re-read the file if you still need it."
        }
        false => {
            "API Error: an image in the conversation could not be processed and was removed. \
             Re-read the file with a different approach if you still need it."
        }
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

/// `duration` as the comparator writes a wait in a message: whole seconds under a minute, else
/// rounded to whole minutes, as hours and minutes from an hour on (chunk-k1v8mcjf.js, `hS`).
fn rounded(duration: Duration) -> String {
    let ms = duration.as_millis();
    if ms < 60_000 {
        return format!("{}s", ms / 1000);
    }
    let minutes = (ms + 30_000) / 60_000;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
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
            reason(&stopped(Some(Duration::from_secs(300)))),
            "API Error: No data arrived on the reply stream for 300 seconds."
        );
        assert_eq!(
            reason(&stopped(None)),
            "API Error: The stream stopped before the reply was complete."
        );
    }

    /// A Provider that is none of the conversation's is named where it refuses the key: a person
    /// has one for each. Its other answers and those of the conversation's own are as recorded.
    #[test]
    fn a_refused_key_names_a_provider_that_is_not_the_conversations() {
        let told = |provider: Option<&str>, status, message: &str| {
            let answer = Answer {
                status,
                message: message.into(),
                provider: provider.map(str::to_owned),
                ..Answer::default()
            };
            reason(&TurnError::Answered(Box::new(answer))).into_owned()
        };
        let there = Some("OpenAI");
        for (status, message) in [(401, "Wrong key."), (403, ""), (403, "Not allowed.")] {
            let own = told(None, status, message);
            assert!(!own.contains("OpenAI"), "{own}");
            assert_eq!(told(there, status, message), format!("OpenAI: {own}"));
        }
        assert_eq!(told(there, 429, "Slow."), told(None, 429, "Slow."));
    }

    /// The recorded text names Anthropic's policy, which holds for no other Provider's Model.
    #[test]
    fn a_refusal_names_anthropics_policy_for_its_own_models_alone() {
        let text = |model| unfinished(Unfinished::Refused, model);
        let link = " (https://www.anthropic.com/legal/aup)";
        assert!(text("claude-opus-5-5").contains(&format!("flagged this message{link}. This")));
        assert!(text("gpt-5").starts_with("API Error: gpt-5's safeguards flagged this message. "));
    }

    #[test]
    fn a_claude_model_is_named_by_its_family_and_version() {
        for (id, name) in [
            ("claude-opus-5-5", "Opus 5.5"),
            ("claude-haiku-4-5-20251001", "Haiku 4.5"),
            ("claude-fable-5", "Fable 5"),
            ("claude-opus-5-5[1m]", "claude-opus-5-5[1m]"),
            ("claude-3-5-sonnet-20241022", "claude-3-5-sonnet-20241022"),
            ("big-pickle", "big-pickle"),
        ] {
            assert_eq!(model_name(id), name);
        }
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

    /// The comparator's messages for a stream that stalled after the response started
    /// (chunk-apeq4vjx.js, line 2511) and for a response head that never came, with its wait
    /// written as `hS` writes it (chunk-apeq4vjx.js line 2088, chunk-k1v8mcjf.js).
    #[test]
    fn a_stall_and_a_missing_response_read_as_the_comparators_messages() {
        let stalled = |shown| TurnError::Stalled {
            usage: Box::default(),
            shown,
        };
        assert_eq!(
            reason(&stalled(true)),
            "API Error: The response stopped arriving. The response above may be incomplete."
        );
        assert_eq!(
            reason(&stalled(false)),
            "API Error: The response stalled before a response was produced. Try again."
        );
        let unanswered = |waited, retry: Option<u64>| {
            TurnError::Unreachable(Connection::NoResponse {
                waited: Duration::from_millis(waited),
                retry: retry.map(Duration::from_millis),
            })
        };
        assert_eq!(
            reason(&unanswered(185_000, None)),
            "API Error: No response from API within the first-byte window (waited 3m)"
        );
        assert_eq!(
            reason(&unanswered(181_000, Some(599_000))),
            "API Error: No response from API within the first-byte window (waited 3m, then \
             10m on the retry)"
        );
        let waits = [
            (500, "0s"),
            (59_999, "59s"),
            (60_000, "1m"),
            (89_999, "1m"),
            (90_000, "2m"),
            (3_600_000, "1h"),
            (5_400_000, "1h 30m"),
        ];
        for (ms, text) in waits {
            assert_eq!(rounded(Duration::from_millis(ms)), text, "{ms} ms");
        }
    }

    fn answer(status: u16, message: &str) -> Box<Answer> {
        Box::new(Answer {
            status,
            message: message.into(),
            gateway: Some("127.0.0.1:9".into()),
            ..Answer::default()
        })
    }

    /// At a limit of the account the message goes on with the limit and its reset. Another 429 with
    /// the same words does not (ADR 0101).
    #[test]
    fn a_failure_at_the_accounts_limit_names_it_and_its_reset() {
        let message = "This request would exceed your account's rate limit.";
        let mut limited = answer(429, message);
        let recorded = format!("API Error: Request rejected (429) · {message}");
        assert_eq!(reason(&TurnError::Answered(limited.clone())), recorded);
        limited.reached = Some(crate::domain::account_limit::Reached {
            window: Some("five-hour"),
            reset: Some(1),
            at: Some("at 13:30".into()),
        });
        assert_eq!(
            reason(&TurnError::Answered(limited)),
            format!("{recorded} The account's five-hour limit is reached. It resets at 13:30.")
        );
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

    /// A request still refused for a picture over the many-image limit, once no picture is left
    /// to replace, reads as the comparator's message: the shell names `/compact`, print mode a
    /// new Session (chunk-apeq4vjx.js, `Ijs` and `p4o`). Without the limit in the message it
    /// names none.
    #[test]
    fn a_refusal_for_many_images_names_the_way_out() {
        let refused = TurnError::Answered(answer(
            400,
            "messages.53.content.1.image.source.base64.data: At least one of the image dimensions \
             exceed max allowed size for many-image requests: 3000 pixels",
        ));
        let opening =
            "An image in the conversation exceeds the dimension limit for many-image requests";
        assert_eq!(
            reason(&refused),
            format!("{opening} (3000px). Start a new session with fewer images.")
        );
        assert_eq!(
            reason_in(&refused, true),
            format!(
                "{opening} (3000px). Run /compact to remove old images from context, or start a \
                 new session."
            )
        );
        let unnamed = TurnError::Answered(answer(
            400,
            "image dimensions exceed max allowed size for many-image requests",
        ));
        assert_eq!(
            reason(&unnamed),
            format!("{opening}. Start a new session with fewer images.")
        );
        let other = TurnError::Answered(answer(400, "image exceeds 5 MB maximum"));
        assert_eq!(
            reason_in(&other, true),
            "API Error: 400 image exceeds 5 MB maximum"
        );
    }
}
