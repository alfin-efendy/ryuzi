//! Print mode: one prompt, from the prompt argument and piped stdin, answered on stdout as the
//! reply's text or as one JSON result object.

use std::hash::{BuildHasher, RandomState};
use std::io::{self, IsTerminal, Read};
use std::process::ExitCode;
use std::time::Instant;

use serde_json::Value;

use super::cli::{self, OutputFormat, PrintOptions};
use crate::adapters::output::settings::PROJECT_FILE;
use crate::adapters::output::temporary;
use crate::domain::turn::{Reply, TurnError};
use crate::domain::workspace::PrintValues;

const NO_INPUT: &str =
    "Error: Input must be provided either through stdin or as a prompt argument when using --print";
const WHITESPACE_ONLY: &str = "Error: Input contained only whitespace. Provide a prompt with text through stdin or as a prompt argument when using --print";
const STREAM_JSON_NEEDS_VERBOSE: &str =
    "Error: When using --print, --output-format=stream-json requires --verbose";
/// ADR 0020's line for print mode without a configured Model.
const NO_MODEL: &str = "Error: No model is configured. Pass --model, set \"model\" in settings, or set ANTHROPIC_MODEL.";

/// Why print mode has no Provider to send a prompt to.
pub enum Unconfigured {
    /// No Model is configured, and Ryuzi has none of its own (ADR 0020).
    NoModel,
    /// The Model names a Provider other than print mode's Anthropic adapter, or its Provider or
    /// model part is empty; or the Provider's key or base URL is missing or empty, or names a
    /// server this build cannot reach yet.
    Unsupported,
}

/// Reads the prompt from the prompt argument and stdin and answers it on stdout with `reply`,
/// the configured Provider, after writing `notices` to stderr. The input errors, then the
/// stream-json output check, then a missing Model, are reported before `reply` is called, so they
/// send nothing. Without a usable Provider the prompt is not answered yet; that, and a missing
/// Model, leave nothing behind.
pub fn run(
    options: PrintOptions,
    notices: &[String],
    reply: Result<impl FnOnce(&str) -> Result<Reply, TurnError>, Unconfigured>,
) -> ExitCode {
    let started = Instant::now();
    let prompt = read_input(options.prompt.as_deref());
    if let Some(message) = input_error(&prompt) {
        temporary::create_directory();
        return cli::refuse(message, 1);
    }
    if options.output == OutputFormat::StreamJson {
        temporary::create_directory();
        return cli::refuse(STREAM_JSON_NEEDS_VERBOSE, 1);
    }
    let reply = match reply {
        Ok(reply) => reply,
        Err(Unconfigured::NoModel) => return cli::refuse(NO_MODEL, 1),
        Err(Unconfigured::Unsupported) => return cli::unsupported(),
    };
    temporary::create_directory();
    for notice in notices {
        cli::report(notice);
    }
    match reply(&prompt) {
        Ok(reply) => cli::answer(&match options.output {
            OutputFormat::Json => format!("{}\n", result(&reply, started)),
            // Stream-json never gets here: it was refused above.
            OutputFormat::Text | OutputFormat::StreamJson => format!("{}\n", reply.text),
        }),
        // As the comparator does, the message is the turn's text result, and the run fails.
        Err(TurnError::Invalid(message)) if options.output == OutputFormat::Text => {
            let _ = cli::answer(&format!("{message}\n"));
            ExitCode::FAILURE
        }
        Err(TurnError::Failed(reason) | TurnError::Invalid(reason)) => {
            cli::report(format_args!("ryuzi: {reason}"));
            ExitCode::FAILURE
        }
    }
}

/// The lines written before the request about what an untrusted Workspace's project settings
/// file sets but print mode ignores: the comparator's notice for allow rules, with Ryuzi's names,
/// then Ryuzi's own for env values withheld under ADR 0006. Both name `key`, the `projects` entry
/// that would trust the Workspace, in `state_file`.
pub fn untrusted_notices(values: &PrintValues, key: &str, state_file: &str) -> Vec<String> {
    let remedy = format!(
        "this workspace has not been trusted. Run Ryuzi interactively here once and accept the \
         trust dialog, or set projects[{}].hasTrustDialogAccepted: true in {state_file}.",
        Value::from(key)
    );
    let entries = |count: usize| if count == 1 { "entry" } else { "entries" };
    let mut notices = Vec::new();
    let allow = values.ignored_allow_rules;
    if allow > 0 {
        notices.push(format!(
            "Ignoring {allow} permissions.allow {} from {PROJECT_FILE}: {remedy}",
            entries(allow)
        ));
    }
    let withheld = &values.withheld_env;
    if !withheld.is_empty() {
        notices.push(format!(
            "Ignoring {} env {} from {PROJECT_FILE} that would change where requests go or the \
             credentials they carry ({}): {remedy}",
            withheld.len(),
            entries(withheld.len()),
            withheld.join(", ")
        ));
    }
    notices
}

/// The message for a prompt without text, if it has none.
fn input_error(prompt: &str) -> Option<&'static str> {
    if prompt.is_empty() {
        Some(NO_INPUT)
    } else if is_blank(prompt) {
        Some(WHITESPACE_ONLY)
    } else {
        None
    }
}

/// The input a prompt is read from: the prompt argument and piped stdin, joined.
pub(super) fn read_input(argument: Option<&str>) -> String {
    join_input(argument.unwrap_or(""), &read_stdin())
}

/// All of piped stdin, or nothing when stdin is a terminal or cannot be read.
fn read_stdin() -> String {
    let stdin = io::stdin();
    let mut bytes = Vec::new();
    if stdin.is_terminal() || stdin.lock().read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The prompt argument and stdin joined by LF, leaving out an empty part.
fn join_input(argument: &str, stdin: &str) -> String {
    [argument, stdin]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `text` is only whitespace; an empty text is.
pub(super) fn is_blank(text: &str) -> bool {
    text.chars().all(is_whitespace)
}

/// Whitespace and line terminators as the comparator trims them (ECMAScript's set).
fn is_whitespace(c: char) -> bool {
    const SINGLES: &str =
        "\t\n\u{B}\u{C}\r \u{A0}\u{1680}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";
    SINGLES.contains(c) || ('\u{2000}'..='\u{200A}').contains(&c)
}

/// The compact JSON result of a successful reply, its keys in the characterized order.
fn result(reply: &Reply, started: Instant) -> String {
    let usage = &reply.usage;
    let timeline = &reply.timeline;
    let finished = Instant::now();
    let first_content = timeline.first_text.unwrap_or(timeline.first_event);
    let zero = || "0".to_owned();
    let zeros = |names: &[&'static str]| -> Vec<(&'static str, String)> {
        names.iter().map(|name| (*name, zero())).collect()
    };
    let usage_object = object(&[
        ("input_tokens", usage.input_tokens.to_string()),
        (
            "cache_creation_input_tokens",
            usage.cache_creation_input_tokens.to_string(),
        ),
        (
            "cache_read_input_tokens",
            usage.cache_read_input_tokens.to_string(),
        ),
        ("output_tokens", usage.output_tokens.to_string()),
        (
            "output_tokens_details",
            object(&zeros(&["thinking_tokens"])),
        ),
        (
            "server_tool_use",
            object(&zeros(&["web_search_requests", "web_fetch_requests"])),
        ),
        ("service_tier", string("standard")),
        (
            "cache_creation",
            object(&zeros(&[
                "ephemeral_1h_input_tokens",
                "ephemeral_5m_input_tokens",
            ])),
        ),
        ("inference_geo", string("")),
        ("iterations", "[]".to_owned()),
        ("speed", string("standard")),
        ("fallback_credit", "null".to_owned()),
    ]);
    // ADR 0020: no cost, and no context window or output limit without a model listing, which
    // this Provider does not read; the Provider's registry ID; the Model ID as sent; and the
    // comparator's own cost basis for a model with no known price.
    let model_usage = object(&[(
        reply.model.as_str(),
        object(&[
            ("inputTokens", usage.input_tokens.to_string()),
            ("outputTokens", usage.output_tokens.to_string()),
            (
                "cacheReadInputTokens",
                usage.cache_read_input_tokens.to_string(),
            ),
            (
                "cacheCreationInputTokens",
                usage.cache_creation_input_tokens.to_string(),
            ),
            ("webSearchRequests", zero()),
            ("costUSD", zero()),
            ("contextWindow", zero()),
            ("maxOutputTokens", zero()),
            ("thinkingTokens", zero()),
            ("cacheCreationEphemeral5mInputTokens", zero()),
            ("cacheCreationEphemeral1hInputTokens", zero()),
            ("canonicalModel", string(&reply.model)),
            ("provider", string("anthropic")),
            ("costBasis", string("unknown")),
        ]),
    )]);
    let subagent_stats = object(&[
        ("spawned", zero()),
        (
            "requested",
            object(&zeros(&["background", "foreground", "unset"])),
        ),
        ("started_in_background", zero()),
        ("max_depth", zero()),
        ("spawned_by_subagents", zero()),
        ("completed", zero()),
        ("failed", zero()),
        ("killed", object(&zeros(&["parent", "user", "system"]))),
        (
            "refused",
            object(&zeros(&["depth_limit", "concurrency_limit", "budget"])),
        ),
        ("by_type", "{}".to_owned()),
    ]);
    object(&[
        ("duration_api_ms", ms(timeline.sent, timeline.finished)),
        (
            "stop_reason",
            reply
                .stop_reason
                .as_deref()
                .map_or("null".to_owned(), string),
        ),
        ("session_id", string(&uuid_v4())),
        ("total_cost_usd", zero()),
        ("usage", usage_object),
        ("modelUsage", model_usage),
        ("permission_denials", "[]".to_owned()),
        ("terminal_reason", string("completed")),
        ("fast_mode_state", string("off")),
        ("fast_mode_disabled_reason", string("sdk_opt_in_required")),
        ("subagent_stats", subagent_stats),
        ("safety_stops", zero()),
        ("is_error", "false".to_owned()),
        ("num_turns", "1".to_owned()),
        ("subtype", string("success")),
        ("api_error_status", "null".to_owned()),
        ("result", string(&reply.text)),
        ("ttft_ms", ms(started, first_content)),
        ("type", string("result")),
        ("duration_ms", ms(started, finished)),
        ("uuid", string(&uuid_v4())),
        ("ttft_stream_ms", ms(started, timeline.first_event)),
        ("time_to_request_ms", ms(started, timeline.sent)),
        ("first_content_frame_ms", ms(started, first_content)),
        ("queued_turn_count", zero()),
        ("result_index", zero()),
    ])
}

/// A JSON object from members whose values are JSON already, in the given order.
fn object(members: &[(&str, String)]) -> String {
    let members: Vec<String> = members
        .iter()
        .map(|(name, value)| format!("{}:{value}", string(name)))
        .collect();
    format!("{{{}}}", members.join(","))
}

/// A JSON string.
fn string(text: &str) -> String {
    Value::from(text).to_string()
}

/// Whole milliseconds from `from` to `to`.
fn ms(from: Instant, to: Instant) -> String {
    to.saturating_duration_since(from).as_millis().to_string()
}

/// A random (version 4) UUID, from the standard library's randomly keyed hasher.
fn uuid_v4() -> String {
    let half = || u128::from(RandomState::new().hash_one(Instant::now()));
    let bits =
        (half() << 64 | half()) & !(0xF000 << 64 | 0xC000 << 48) | (0x4000 << 64 | 0x8000 << 48);
    let hex = format!("{bits:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untrusted_notices_name_what_is_ignored_and_the_record_that_trusts() {
        let remedy = "this workspace has not been trusted. Run Ryuzi interactively here once and \
                      accept the trust dialog, or set projects[\"D:/o/repo\"].\
                      hasTrustDialogAccepted: true in D:\\p\\.ryuzi.json.";
        let values = PrintValues {
            env: vec![],
            ignored_allow_rules: 2,
            withheld_env: vec!["ANTHROPIC_BASE_URL".into()],
        };
        assert_eq!(
            untrusted_notices(&values, "D:/o/repo", r"D:\p\.ryuzi.json"),
            [
                format!("Ignoring 2 permissions.allow entries from .ryuzi/settings.json: {remedy}"),
                format!(
                    "Ignoring 1 env entry from .ryuzi/settings.json that would change where \
                     requests go or the credentials they carry (ANTHROPIC_BASE_URL): {remedy}"
                ),
            ]
        );
        assert!(untrusted_notices(&PrintValues::default(), "D:/w", "f").is_empty());
    }

    #[test]
    fn the_argument_and_stdin_join_with_lf_leaving_out_an_empty_part() {
        assert_eq!(join_input("", ""), "");
        assert_eq!(join_input("a", ""), "a");
        assert_eq!(join_input("", "b\n"), "b\n");
        assert_eq!(join_input("a", "b\n"), "a\nb\n");
    }

    #[test]
    fn whitespace_follows_the_comparators_trim() {
        assert!(" \t\r\n\u{B}\u{C}\u{A0}\u{2007}\u{3000}\u{FEFF}"
            .chars()
            .all(is_whitespace));
        assert!(!is_whitespace('\u{85}'));
        assert!(!is_whitespace('\u{200B}'));
    }

    #[test]
    fn uuids_are_random_version_4() {
        let (one, two) = (uuid_v4(), uuid_v4());
        assert_ne!(one, two);
        for id in [one, two] {
            let groups: Vec<&str> = id.split('-').collect();
            let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
            assert_eq!(lengths, [8, 4, 4, 4, 12], "{id}");
            assert!(groups[2].starts_with('4'), "{id}");
            assert!(
                matches!(groups[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b'),
                "{id}"
            );
        }
    }

    #[test]
    fn objects_keep_their_member_order_and_escape_names_and_strings() {
        let json = object(&[("b", "1".to_owned()), ("a\"", string("x\ny"))]);
        assert_eq!(json, r#"{"b":1,"a\"":"x\ny"}"#);
    }
}
