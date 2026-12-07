//! Print mode's stream-json records (ADR 0028): system/init at each Turn's start, one assistant
//! record per content block as it completes, and the Turn's result, one compact JSON object per
//! line, each written at once (fixtures/print/stream-json-two-deltas.json,
//! stream-json-thinking-and-tool.json and stream-json-input.json); and the user records
//! stream-json input reads.

use std::env;
use std::process::ExitCode;
use std::time::Instant;

use serde_json::Value;

use super::{cli, fail, model_usage, object, string, uuid_v4, Turn, CONNECTION_DROPPED};
use crate::adapters::output::process;
use crate::domain::session::Message;
use crate::domain::turn::{Block, Part, Reply, TurnError, Usage};

/// One run's records: its session, the Model ID as sent, and the results written so far with
/// their usage.
pub struct Records {
    session: String,
    model: String,
    cwd: String,
    results: usize,
    total: Usage,
}

impl Records {
    pub fn new(model: String) -> Records {
        Records {
            session: uuid_v4(),
            model,
            cwd: env::current_dir()
                .map(|cwd| cwd.display().to_string())
                .unwrap_or_default(),
            results: 0,
            total: Usage::default(),
        }
    }

    /// Writes system/init. Where the comparator reports its built-in inventories, vendor features
    /// or paths Ryuzi has no equivalent of, Ryuzi reports empty lists, its own state and ADR
    /// 0020's zero values (.scratch/full-product/clearances/P08.json).
    pub fn init(&self) {
        let empty = || "[]".to_owned();
        let (yes, no) = (|| "true".to_owned(), || "false".to_owned());
        write(&object(&[
            ("type", string("system")),
            ("subtype", string("init")),
            ("cwd", string(&self.cwd)),
            ("session_id", string(&self.session)),
            ("tools", empty()),
            ("mcp_servers", empty()),
            ("model", string(&self.model)),
            ("permissionMode", string("default")),
            ("slash_commands", empty()),
            ("terminal_slash_commands", empty()),
            ("apiKeySource", string("ANTHROPIC_API_KEY")),
            ("claude_code_version", string(env!("CARGO_PKG_VERSION"))),
            ("output_style", string("default")),
            ("agents", empty()),
            ("skills", empty()),
            ("plugins", empty()),
            ("capabilities", empty()),
            ("analytics_disabled", yes()),
            ("product_feedback_disabled", yes()),
            ("served_by_anthropic", no()),
            ("uuid", string(&uuid_v4())),
            ("sandbox_enabled", no()),
            ("memory_paths", object(&[("auto", string(""))])),
            ("original_cwd", string(&self.cwd)),
            ("additional_directories", empty()),
            ("messaging_socket_path", string("")),
            ("fast_mode_state", string("off")),
            ("fast_mode_disabled_reason", string("sdk_opt_in_required")),
            ("per_turn_effort_active", no()),
            ("ultrathink_available", no()),
            ("ultrathink_typed_raises", no()),
            ("view_mode", string("default")),
            ("powershell_path", string("")),
            ("written_at", string(&now())),
        ]));
    }

    /// Sends `messages` with `send` and writes the Turn's records as its blocks complete, then its
    /// result. A dropped connection writes the comparator's synthetic assistant record and an
    /// error result; the run then fails, as it does after any other failure.
    pub fn turn<F>(
        &mut self,
        send: &mut F,
        messages: &[Message],
        started: Instant,
    ) -> Result<Reply, ExitCode>
    where
        F: FnMut(&[Message], &mut dyn FnMut(Part)) -> Result<Reply, TurnError>,
    {
        let mut thinking = 0;
        let outcome = send(messages, &mut |part| self.part(&part, &mut thinking));
        let usage = match &outcome {
            Ok(reply) => reply.usage,
            Err(TurnError::Dropped(usage)) => *usage,
            Err(error) => return Err(fail(error)),
        };
        self.total = add(self.total, usage);
        if outcome.is_err() {
            self.synthetic();
        }
        let turn = Turn {
            session: &self.session,
            model: &self.model,
            usage,
            total: self.total,
            index: self.results,
            started,
        };
        let mut members = turn.result(outcome.as_ref().ok());
        members.extend([
            (
                "model_usage_since_last_result",
                model_usage(&self.model, &usage),
            ),
            ("written_at", string(&now())),
        ]);
        write(&object(&members));
        self.results += 1;
        outcome.map_err(|_| ExitCode::FAILURE)
    }

    /// Writes the records of a completed block. Before a thinking block's, system/thinking_tokens
    /// estimates the Turn's thinking so far, `thinking` characters, at four characters a token.
    fn part(&self, part: &Part, thinking: &mut usize) {
        let (content, extra) = match &part.block {
            Block::Text(text) => (
                object(&[("type", string("text")), ("text", string(text))]),
                vec![],
            ),
            Block::Thinking {
                thinking: text,
                signature,
                duration,
            } => {
                let before = estimate(*thinking);
                *thinking += text.chars().count();
                let after = estimate(*thinking);
                write(&object(&[
                    ("type", string("system")),
                    ("subtype", string("thinking_tokens")),
                    ("estimated_tokens", after.to_string()),
                    ("estimated_tokens_delta", (after - before).to_string()),
                    ("session_id", string(&self.session)),
                    ("uuid", string(&uuid_v4())),
                ]));
                (
                    object(&[
                        ("type", string("thinking")),
                        ("thinking", string(text)),
                        ("signature", string(signature)),
                    ]),
                    vec![
                        ("thinking_duration_ms", duration.as_millis().to_string()),
                        ("thinking_display", string("updates")),
                    ],
                )
            }
        };
        let usage = &part.usage;
        let null = || "null".to_owned();
        // The comparator copies message_start's usage object as the Provider sent it.
        let usage = part.started_usage.clone().unwrap_or_else(|| {
            object(&[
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
            ])
        });
        let message = object(&[
            ("id", string(&part.message_id)),
            ("type", string("message")),
            ("role", string("assistant")),
            ("model", string(&part.model)),
            ("content", format!("[{content}]")),
            ("stop_reason", null()),
            ("stop_sequence", null()),
            ("usage", usage),
            ("context_management", null()),
        ]);
        let mut members = vec![
            ("type", string("assistant")),
            ("message", message),
            ("parent_tool_use_id", null()),
            ("session_id", string(&self.session)),
            ("uuid", string(&uuid_v4())),
            ("timestamp", string(&now())),
            (
                "request_id",
                string(part.request_id.as_deref().unwrap_or_default()),
            ),
        ];
        members.extend(extra);
        write(&object(&members));
    }

    /// The comparator's synthetic assistant record for a dropped connection.
    fn synthetic(&self) {
        let zeros = r#"{"web_search_requests":0,"web_fetch_requests":0}"#;
        let cache = r#"{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0}"#;
        let usage = format!(
            r#"{{"output_tokens_details":null,"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"server_tool_use":{zeros},"service_tier":null,"cache_creation":{cache},"inference_geo":null,"iterations":null,"speed":null,"fallback_credit":null}}"#
        );
        let content = format!(
            r#"[{{"type":"text","text":{}}}]"#,
            string(CONNECTION_DROPPED)
        );
        let message = object(&[
            ("diagnostics", "null".to_owned()),
            ("id", string(&uuid_v4())),
            ("container", "null".to_owned()),
            ("model", string("<synthetic>")),
            ("role", string("assistant")),
            ("stop_details", "null".to_owned()),
            ("stop_reason", string("stop_sequence")),
            ("stop_sequence", string("")),
            ("type", string("message")),
            ("usage", usage),
            ("content", content),
            ("context_management", "null".to_owned()),
        ]);
        write(&object(&[
            ("type", string("assistant")),
            ("message", message),
            ("parent_tool_use_id", "null".to_owned()),
            ("session_id", string(&self.session)),
            ("uuid", string(&uuid_v4())),
            ("timestamp", string(&now())),
            ("error", string("server_error")),
            ("is_api_error_message", "true".to_owned()),
            ("api_error", string("connection_failed")),
        ]));
    }
}

/// Tokens for `characters` of text, at four characters a token, rounded.
fn estimate(characters: usize) -> usize {
    (characters + 2) / 4
}

fn add(one: Usage, other: Usage) -> Usage {
    Usage {
        input_tokens: one.input_tokens + other.input_tokens,
        output_tokens: one.output_tokens + other.output_tokens,
        cache_creation_input_tokens: one.cache_creation_input_tokens
            + other.cache_creation_input_tokens,
        cache_read_input_tokens: one.cache_read_input_tokens + other.cache_read_input_tokens,
    }
}

/// Writes one record and LF in one write; a closed stdout is not a failure.
fn write(record: &str) {
    let _ = cli::answer(&format!("{record}\n"));
}

/// Why stream-json input gave no prompts to answer.
pub enum Unread {
    /// A line is not JSON; holds the message that names it.
    Malformed(String),
    /// A record this build does not read yet.
    Unsupported,
}

/// The prompts of the user records in `input`, one per line, in order. Blank lines are skipped.
/// Any line that is not JSON refuses the whole input, before any Turn
/// (fixtures/print/stream-json-input.json).
pub fn read_prompts(input: &str) -> Result<Vec<String>, Unread> {
    let mut prompts = Vec::new();
    for line in input.split('\n').filter(|line| !line.trim().is_empty()) {
        let record: Value =
            serde_json::from_str(line).map_err(|_| Unread::Malformed(malformed(line)))?;
        let message = &record["message"];
        match (record["type"].as_str(), message["role"].as_str()) {
            (Some("user"), Some("user")) => match message["content"].as_str() {
                Some(text) => prompts.push(text.to_owned()),
                None => return Err(Unread::Unsupported),
            },
            _ => return Err(Unread::Unsupported),
        }
    }
    Ok(prompts)
}

/// The comparator's message for a line that is not JSON: the type a `"type":"..."` member in it
/// names, or `unknown`, its length in UTF-16 units, as its runtime counts, and the parse error's
/// name.
fn malformed(line: &str) -> String {
    let kind = line
        .split_once("\"type\":\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or("unknown", |(kind, _)| kind);
    let length = line.encode_utf16().count();
    format!("Error parsing streaming input line (type={kind}, {length} chars): SyntaxError")
}

/// The current UTC time in ISO 8601 with milliseconds.
fn now() -> String {
    iso_time(process::now_ms())
}

/// `ms` since the Unix epoch as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
fn iso_time(ms: u64) -> String {
    let (days, of_day) = (ms / 86_400_000, ms % 86_400_000);
    // Days to a civil date in the proleptic Gregorian calendar, by 400-year eras of 146097 days
    // that start on 1 March.
    let days = days as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3_600_000,
        of_day / 60_000 % 60,
        of_day / 1000 % 60,
        of_day % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_times_are_utc_with_milliseconds() {
        assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_time(1_733_616_000_123), "2024-12-08T00:00:00.123Z");
        assert_eq!(
            iso_time(951_782_400_000 + 3_723_004),
            "2000-02-29T01:02:03.004Z"
        );
        assert_eq!(iso_time(4_102_444_799_999), "2099-12-31T23:59:59.999Z");
    }

    #[test]
    fn user_records_give_their_prompts_and_a_malformed_line_refuses_all() {
        let user = r#"{"type":"user","message":{"role":"user","content":"Say hello."}}"#;
        let input = format!("{user}\n\n{user}\n");
        assert_eq!(
            read_prompts(&input).ok(),
            Some(vec!["Say hello.".to_owned(), "Say hello.".to_owned()])
        );
        assert_eq!(read_prompts("").ok(), Some(vec![]));
        let Err(Unread::Malformed(message)) = read_prompts(&format!("{user}\nthis is not json\n"))
        else {
            panic!("a malformed line was read");
        };
        assert_eq!(
            message,
            "Error parsing streaming input line (type=unknown, 16 chars): SyntaxError"
        );
        assert_eq!(
            malformed(r#"{"type":"user","message":"#),
            "Error parsing streaming input line (type=user, 25 chars): SyntaxError"
        );
        assert!(matches!(
            read_prompts(r#"{"type":"control_request"}"#),
            Err(Unread::Unsupported)
        ));
    }

    #[test]
    fn thinking_is_estimated_at_four_characters_a_token() {
        assert_eq!(estimate(32), 8);
        assert_eq!(estimate(6), 2);
        assert_eq!(estimate(12), 3);
        assert_eq!(estimate(0), 0);
    }
}
