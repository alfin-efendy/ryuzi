//! Print mode: one prompt, from the prompt argument and piped stdin, answered on stdout as the
//! reply's text, as one JSON result object or as stream-json records; or, with stream-json input,
//! a Turn for the first user record on stdin and one for the records queued behind it. Every run
//! answers in a Session recorded in Ryuzi's journal: a new one, or the one `-c` or `--resume`
//! reopens (ADR 0010, part 4; fixtures/sessions/print-create.json).

mod records;

use std::env;
use std::fmt::Write;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, IsTerminal, Read};
use std::process::ExitCode;
use std::time::Instant;

use serde_json::Value;

use super::cli::{self, OutputFormat, PrintOptions, Reopen};
use super::failure::{self, CONNECTION_DROPPED};
use super::session::{self, Opened, Opener};
use crate::adapters::output::anthropic::Event;
use crate::adapters::output::settings::PROJECT_FILE;
use crate::adapters::output::temporary;
use crate::application::tools::{self, run_turn, Actions, Answer, Cancel, Effects};
use crate::domain::action::ToolUse;
use crate::domain::session::Message;
pub(super) use crate::domain::turn::is_blank;
use crate::domain::turn::{Reply, TurnError, Usage};
use crate::domain::workspace::PrintValues;
use records::Records;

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

/// Reads the prompt from the prompt argument and stdin and answers it on stdout with `provider`,
/// the configured Model's ID and the request that sends the history and the prompt to it, after
/// writing `notices` to stderr. The input errors, then the stream-json output check, then the
/// Session's refusals (an unknown `--resume` value, a Session another process writes), then a
/// missing Model, are reported before anything is sent. Without a usable Provider the prompt is
/// not answered yet; that, and a missing Model, leave nothing behind. With stream-json input the
/// prompts are the user records on stdin instead.
///
/// The Session's journal records the prompt before the request and the Turn as it runs; a
/// reopened Session first writes what it owes (ADR 0010, part 4).
pub fn run<F, E>(
    options: PrintOptions,
    notices: &[String],
    provider: Result<(String, F), Unconfigured>,
    mut actions: Actions<E>,
) -> ExitCode
where
    F: FnMut(&[Message], &mut dyn FnMut(Event)) -> Result<Reply, TurnError>,
    E: Effects,
{
    let started = Instant::now();
    if options.records {
        return answer_records(notices, provider, actions, started);
    }
    let prompt = read_input(options.prompt.as_deref());
    if let Some(message) = input_error(&prompt) {
        temporary::create_directory();
        return cli::refuse(message, 1);
    }
    if options.output == OutputFormat::StreamJson && !options.verbose {
        temporary::create_directory();
        return cli::refuse(STREAM_JSON_NEEDS_VERBOSE, 1);
    }
    let mut session = match open(&options.reopen) {
        Ok(session) => session,
        Err(refusal) => {
            temporary::create_directory();
            return cli::refuse(&refusal, 1);
        }
    };
    let Some((model, mut send)) = configured(provider, notices) else {
        return ExitCode::FAILURE;
    };
    if let Err(code) = record_prompt(&mut session, &prompt) {
        return code;
    }
    let mut messages = session.reopened.history.clone();
    messages.push(Message::User(prompt));
    let recorder = &mut session.recorder;
    let record = &mut |message: &Message| recorder.message(message);
    if options.output == OutputFormat::StreamJson {
        let mut records = Records::new(model, actions.mode(), session.id.clone());
        records.init(&actions);
        return match records.turn(&mut send, &mut actions, &messages, started, record) {
            Ok(_) => ExitCode::SUCCESS,
            Err(code) => code,
        };
    }
    let outcome = run_turn(
        &mut actions,
        &messages,
        &mut |wire| send(wire, &mut |_| {}),
        &mut |_, _| Answer::Unanswerable,
        &mut |_| {},
        &Cancel::default(),
        record,
    );
    match outcome {
        Ok(turn) => cli::answer(&match options.output {
            OutputFormat::Json => json_line(&result(&turn, started, &session.id)),
            OutputFormat::Text | OutputFormat::StreamJson => format!("{}\n", turn.reply.text),
        }),
        // As the comparator does, the message is the turn's text result, and the run fails.
        Err(TurnError::Invalid(message)) if options.output == OutputFormat::Text => {
            let _ = cli::answer(&format!("{message}\n"));
            ExitCode::FAILURE
        }
        Err(TurnError::Dropped(_)) if options.output == OutputFormat::Text => {
            let _ = cli::answer(&format!("{CONNECTION_DROPPED}\n"));
            ExitCode::FAILURE
        }
        Err(error) => fail(&error),
    }
}

/// Answers the user records on stdin as stream-json records: the first record in a Turn of its
/// own, then the records queued behind it in one more Turn, each Turn's request carrying the
/// exchanges before it. A line that is not JSON ends the run before any Turn; no record at all
/// ends it without output.
fn answer_records<F, E>(
    notices: &[String],
    provider: Result<(String, F), Unconfigured>,
    mut actions: Actions<E>,
    started: Instant,
) -> ExitCode
where
    F: FnMut(&[Message], &mut dyn FnMut(Event)) -> Result<Reply, TurnError>,
    E: Effects,
{
    let prompts = match records::read_prompts(&read_stdin()) {
        Ok(prompts) => prompts,
        Err(records::Unread::Malformed(message)) => {
            temporary::create_directory();
            return cli::refuse(&message, 1);
        }
        Err(records::Unread::Unsupported) => return cli::unsupported(),
    };
    if prompts.is_empty() {
        temporary::create_directory();
        return ExitCode::SUCCESS;
    }
    let mut session = match open(&Reopen::New) {
        Ok(session) => session,
        Err(refusal) => {
            temporary::create_directory();
            return cli::refuse(&refusal, 1);
        }
    };
    let Some((model, mut send)) = configured(provider, notices) else {
        return ExitCode::FAILURE;
    };
    let mut records = Records::new(model, actions.mode(), session.id.clone());
    let mut history = Vec::new();
    for (turn, prompt) in records::turns(prompts).into_iter().enumerate() {
        let started = if turn == 0 { started } else { Instant::now() };
        if let Err(code) = record_prompt(&mut session, &prompt) {
            return code;
        }
        history.push(Message::User(prompt));
        records.init(&actions);
        let recorder = &mut session.recorder;
        let record = &mut |message: &Message| recorder.message(message);
        match records.turn(&mut send, &mut actions, &history, started, record) {
            Ok(turn) => history.extend(turn.messages),
            Err(code) => return code,
        }
    }
    ExitCode::SUCCESS
}

/// Opens the Session `reopen` names in the current directory, or the line that refuses it.
fn open(reopen: &Reopen) -> Result<Opened, String> {
    let cwd = env::current_dir().unwrap_or_default();
    session::open(reopen, Opener::Print, &cwd)
}

/// Records a submitted prompt before its request; a Session that cannot record it fails the run
/// before anything is sent.
fn record_prompt(session: &mut Opened, prompt: &str) -> Result<(), ExitCode> {
    session.recorder.prompt(prompt).map_err(|why| {
        fail(&TurnError::Failed(format!(
            "the Session could not be recorded: {why}"
        )))
    })
}

/// The configured Model's ID and request, after setting up the temporary directory and writing
/// `notices`; `None` after reporting why there is none.
fn configured<F>(
    provider: Result<(String, F), Unconfigured>,
    notices: &[String],
) -> Option<(String, F)> {
    let provider = match provider {
        Ok(provider) => provider,
        Err(Unconfigured::NoModel) => {
            cli::report(NO_MODEL);
            return None;
        }
        Err(Unconfigured::Unsupported) => {
            let _ = cli::unsupported();
            return None;
        }
    };
    temporary::create_directory();
    for notice in notices {
        cli::report(notice);
    }
    Some(provider)
}

/// Reports a Turn that got no reply on stderr; the run fails.
fn fail(error: &TurnError) -> ExitCode {
    cli::report(format_args!("ryuzi: {}", failure::reason(error)));
    ExitCode::FAILURE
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

/// The compact JSON result of a Turn in Session `session`, its keys in the characterized order.
fn result(turn: &tools::Turn, started: Instant, session: &str) -> String {
    let reply = &turn.reply;
    let result = Turn {
        session,
        model: &reply.model,
        usage: &reply.usage,
        total: &reply.usage,
        index: 0,
        started,
        denials: &turn.denials,
    };
    object(&result.result(Some(reply), turn.stopped))
}

/// A Turn as its result reports it: the run's session ID, the Model ID as sent, the Turn's usage
/// and the run's so far, the results before it, when it started, and the calls it denied.
struct Turn<'a> {
    session: &'a str,
    model: &'a str,
    usage: &'a Usage,
    total: &'a Usage,
    index: usize,
    started: Instant,
    denials: &'a [ToolUse],
}

/// The diagnostic the comparator's result carries after a tool call was interrupted
/// (fixtures/print/interrupt-during-tool-call.json).
const INTERRUPTED_DIAGNOSTIC: &str =
    "[ede_diagnostic] result_type=user last_content_type=n/a stop_reason=tool_use";

impl Turn<'_> {
    /// The result's members, in the characterized order: of `reply`, or with `None` of a Turn
    /// whose connection dropped after the response started
    /// (fixtures/print/connection-reset-after-response-start.json), which has no first-content
    /// timings. A Turn `stopped` by an interrupted tool call ends as an error during execution,
    /// with the comparator's diagnostic and no result text.
    fn result(&self, reply: Option<&Reply>, stopped: bool) -> Vec<(&'static str, String)> {
        let finished = Instant::now();
        let zero = || "0".to_owned();
        let null = || "null".to_owned();
        let api_ms = reply.map_or(ms(self.started, finished), |reply| {
            ms(reply.timeline.sent, reply.timeline.finished)
        });
        let stop_reason = match reply {
            Some(reply) => reply.stop_reason.as_deref().map_or(null(), string),
            None => string("stop_sequence"),
        };
        let terminal = match (reply, stopped) {
            (None, _) => "api_error",
            (Some(_), true) => "aborted_tools",
            (Some(_), false) => "completed",
        };
        // The interrupted call's result and the interruption count as turns of their own.
        let turns = reply.map_or(1, |reply| reply.requests + if stopped { 2 } else { 0 });
        let mut members = vec![
            ("duration_api_ms", api_ms),
            ("stop_reason", stop_reason),
            ("session_id", string(self.session)),
            ("total_cost_usd", zero()),
            ("usage", usage_object(self.usage)),
            ("modelUsage", model_usage(self.model, self.total)),
            ("permission_denials", denials(self.denials)),
            ("terminal_reason", string(terminal)),
            ("fast_mode_state", string("off")),
            ("fast_mode_disabled_reason", string("sdk_opt_in_required")),
            ("subagent_stats", subagent_stats()),
            ("safety_stops", zero()),
            ("is_error", (reply.is_none() || stopped).to_string()),
            ("num_turns", turns.to_string()),
        ];
        if stopped {
            members.extend([
                ("subtype", string("error_during_execution")),
                ("errors", format!("[{}]", string(INTERRUPTED_DIAGNOSTIC))),
                ("type", string("result")),
                ("duration_ms", ms(self.started, finished)),
                ("uuid", string(&uuid_v4())),
                ("queued_turn_count", zero()),
                ("result_index", self.index.to_string()),
            ]);
            return members;
        }
        members.extend([("subtype", string("success")), ("api_error_status", null())]);
        let Some(reply) = reply else {
            members.extend([
                ("api_error", string("connection_failed")),
                ("result", string(CONNECTION_DROPPED)),
                ("type", string("result")),
                ("duration_ms", ms(self.started, finished)),
                ("uuid", string(&uuid_v4())),
                ("queued_turn_count", zero()),
                ("result_index", self.index.to_string()),
            ]);
            return members;
        };
        // A reply without text has no first-content timings
        // (fixtures/print/no-content-block-follow-up.json, repeated-json).
        let timeline = &reply.timeline;
        let first_text = |name| timeline.first_text.map(|at| (name, ms(self.started, at)));
        members.push(("result", string(&reply.text)));
        members.extend(first_text("ttft_ms"));
        members.extend([
            ("type", string("result")),
            ("duration_ms", ms(self.started, finished)),
            ("uuid", string(&uuid_v4())),
            ("ttft_stream_ms", ms(self.started, timeline.first_event)),
            ("time_to_request_ms", ms(self.started, timeline.sent)),
        ]);
        members.extend(first_text("first_content_frame_ms"));
        members.extend([
            ("queued_turn_count", zero()),
            ("result_index", self.index.to_string()),
        ]);
        members
    }
}

/// The result's permission denials: each denied call's tool, ID and input as streamed.
fn denials(calls: &[ToolUse]) -> String {
    let denials: Vec<String> = calls
        .iter()
        .map(|call| {
            object(&[
                ("tool_name", string(&call.name)),
                ("tool_use_id", string(&call.id)),
                ("tool_input", Value::Object(call.input.clone()).to_string()),
            ])
        })
        .collect();
    format!("[{}]", denials.join(","))
}

fn zeros(names: &[&'static str]) -> Vec<(&'static str, String)> {
    names.iter().map(|name| (*name, "0".to_owned())).collect()
}

/// A result's usage object: the Turn's counts and what the Provider said about serving it, with
/// the comparator's values where it said nothing: tier and speed 'standard' and no region
/// (fixtures/print/stream-json-usage-and-request-id.json).
fn usage_object(usage: &Usage) -> String {
    let count = |tokens: u64| tokens.to_string();
    let named = |name: &Option<String>, otherwise| string(name.as_deref().unwrap_or(otherwise));
    object(&[
        ("input_tokens", count(usage.input_tokens)),
        (
            "cache_creation_input_tokens",
            count(usage.cache_creation_input_tokens),
        ),
        (
            "cache_read_input_tokens",
            count(usage.cache_read_input_tokens),
        ),
        ("output_tokens", count(usage.output_tokens)),
        (
            "output_tokens_details",
            object(&[("thinking_tokens", count(usage.thinking_tokens))]),
        ),
        (
            "server_tool_use",
            object(&[
                ("web_search_requests", count(usage.web_search_requests)),
                ("web_fetch_requests", count(usage.web_fetch_requests)),
            ]),
        ),
        ("service_tier", named(&usage.service_tier, "standard")),
        (
            "cache_creation",
            object(&[
                (
                    "ephemeral_1h_input_tokens",
                    count(usage.cache_creation_1h_tokens),
                ),
                (
                    "ephemeral_5m_input_tokens",
                    count(usage.cache_creation_5m_tokens),
                ),
            ]),
        ),
        ("inference_geo", named(&usage.inference_geo, "")),
        ("iterations", "[]".to_owned()),
        ("speed", named(&usage.speed, "standard")),
        ("fallback_credit", "null".to_owned()),
    ])
}

/// A result's model usage of `usage` for `model`. ADR 0020: no cost, and no context window or
/// output limit without a model listing, which this Provider does not read; the Provider's
/// registry ID; the Model ID as sent; and the comparator's own cost basis for a model with no
/// known price. The cache writes by duration are the counted ones, each request's capped by its
/// own cache-creation count as the comparator counts them (chunk-48dbct1s.js, IKn).
fn model_usage(model: &str, usage: &Usage) -> String {
    let zero = || "0".to_owned();
    object(&[(
        model,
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
            ("webSearchRequests", usage.web_search_requests.to_string()),
            ("costUSD", zero()),
            ("contextWindow", zero()),
            ("maxOutputTokens", zero()),
            ("thinkingTokens", usage.thinking_tokens.to_string()),
            (
                "cacheCreationEphemeral5mInputTokens",
                usage.counted_5m_tokens.to_string(),
            ),
            (
                "cacheCreationEphemeral1hInputTokens",
                usage.counted_1h_tokens.to_string(),
            ),
            ("canonicalModel", string(model)),
            ("provider", string("anthropic")),
            ("costBasis", string("unknown")),
        ]),
    )])
}

/// A result's subagent statistics: none.
fn subagent_stats() -> String {
    let zero = || "0".to_owned();
    object(&[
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

/// `json` as the comparator writes a JSON line on stdout: as it is, except that U+007F to U+009F,
/// U+2028, U+2029 and the format characters (Cf), which can only stand in its strings, are
/// written as lowercase `\uXXXX` escapes of their UTF-16 code units; then LF.
fn json_line(json: &str) -> String {
    let mut line = String::with_capacity(json.len() + 1);
    for c in json.chars() {
        if !is_escaped(c) {
            line.push(c);
            continue;
        }
        for unit in c.encode_utf16(&mut [0; 2]) {
            let _ = write!(line, "\\u{unit:04x}");
        }
    }
    line.push('\n');
    line
}

/// Whether the comparator's writer escapes `c`: U+007F to U+009F, U+2028 and U+2029, and the
/// format characters of its runtime's Unicode tables (evidence
/// f9391fa4-092d-4289-bc24-c02191e9f370, x-all-sj and x-all-json, which cover every code point of
/// the BMP and of planes 1 and 14; Unicode places no format character in the other planes).
fn is_escaped(c: char) -> bool {
    const RANGES: [(char, char); 22] = [
        ('\u{7F}', '\u{9F}'),
        ('\u{AD}', '\u{AD}'),
        ('\u{600}', '\u{605}'),
        ('\u{61C}', '\u{61C}'),
        ('\u{6DD}', '\u{6DD}'),
        ('\u{70F}', '\u{70F}'),
        ('\u{890}', '\u{891}'),
        ('\u{8E2}', '\u{8E2}'),
        ('\u{180E}', '\u{180E}'),
        ('\u{200B}', '\u{200F}'),
        ('\u{2028}', '\u{202E}'),
        ('\u{2060}', '\u{2064}'),
        ('\u{2066}', '\u{206F}'),
        ('\u{FEFF}', '\u{FEFF}'),
        ('\u{FFF9}', '\u{FFFB}'),
        ('\u{110BD}', '\u{110BD}'),
        ('\u{110CD}', '\u{110CD}'),
        ('\u{13430}', '\u{1343F}'),
        ('\u{1BCA0}', '\u{1BCA3}'),
        ('\u{1D173}', '\u{1D17A}'),
        ('\u{E0001}', '\u{E0001}'),
        ('\u{E0020}', '\u{E007F}'),
    ];
    RANGES.iter().any(|(low, high)| (*low..=*high).contains(&c))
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

    /// fixtures/print/stream-json-usage-and-request-id.json: the result's usage with the
    /// comparator's values where the Provider said nothing, and with what it said; the model
    /// usage's cache writes by duration as counted, the usage's as reported.
    #[test]
    fn a_results_usage_reports_what_the_provider_said_about_serving_it() {
        assert_eq!(
            usage_object(&Usage::default()),
            r#"{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0,"output_tokens_details":{"thinking_tokens":0},"server_tool_use":{"web_search_requests":0,"web_fetch_requests":0},"service_tier":"standard","cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0},"inference_geo":"","iterations":[],"speed":"standard","fallback_credit":null}"#
        );
        let rich = Usage {
            input_tokens: 21,
            output_tokens: 9,
            cache_creation_input_tokens: 3,
            cache_read_input_tokens: 5,
            thinking_tokens: 4,
            web_search_requests: 1,
            web_fetch_requests: 2,
            cache_creation_1h_tokens: 2,
            cache_creation_5m_tokens: 1,
            counted_1h_tokens: 2,
            counted_5m_tokens: 1,
            service_tier: Some("priority".into()),
            inference_geo: Some("us".into()),
            speed: Some("fast".into()),
        };
        assert_eq!(
            usage_object(&rich),
            r#"{"input_tokens":21,"cache_creation_input_tokens":3,"cache_read_input_tokens":5,"output_tokens":9,"output_tokens_details":{"thinking_tokens":4},"server_tool_use":{"web_search_requests":1,"web_fetch_requests":2},"service_tier":"priority","cache_creation":{"ephemeral_1h_input_tokens":2,"ephemeral_5m_input_tokens":1},"inference_geo":"us","iterations":[],"speed":"fast","fallback_credit":null}"#
        );
        assert_eq!(
            model_usage("m", &rich),
            r#"{"m":{"inputTokens":21,"outputTokens":9,"cacheReadInputTokens":5,"cacheCreationInputTokens":3,"webSearchRequests":1,"costUSD":0,"contextWindow":0,"maxOutputTokens":0,"thinkingTokens":4,"cacheCreationEphemeral5mInputTokens":1,"cacheCreationEphemeral1hInputTokens":2,"canonicalModel":"m","provider":"anthropic","costBasis":"unknown"}}"#
        );
        // Two requests, the second with more one-hour writes than its cache-creation count: the
        // usage reports the writes as summed, the model usage as each request counted them
        // (evidence 99829239-4ecb-4eff-95c9-c75187536876, j12 and j13).
        let turn = Usage {
            cache_creation_input_tokens: 5,
            cache_creation_1h_tokens: 6,
            cache_creation_5m_tokens: 2,
            counted_1h_tokens: 4,
            counted_5m_tokens: 1,
            ..Usage::default()
        };
        let usage: Value = serde_json::from_str(&usage_object(&turn)).unwrap();
        assert_eq!(
            (
                usage["cache_creation"]["ephemeral_1h_input_tokens"].as_u64(),
                usage["cache_creation"]["ephemeral_5m_input_tokens"].as_u64(),
            ),
            (Some(6), Some(2))
        );
        let model: Value = serde_json::from_str(&model_usage("m", &turn)).unwrap();
        assert_eq!(
            (
                model["m"]["cacheCreationInputTokens"].as_u64(),
                model["m"]["cacheCreationEphemeral5mInputTokens"].as_u64(),
                model["m"]["cacheCreationEphemeral1hInputTokens"].as_u64(),
            ),
            (Some(5), Some(1), Some(4))
        );
    }

    #[test]
    fn objects_keep_their_member_order_and_escape_names_and_strings() {
        let json = object(&[("b", "1".to_owned()), ("a\"", string("x\ny"))]);
        assert_eq!(json, r#"{"b":1,"a\"":"x\ny"}"#);
    }

    /// The comparator's JSON writer also escapes U+007F to U+009F, U+2028, U+2029 and every
    /// format character (Cf), as lowercase `\uXXXX`, an astral one as its surrogate pair
    /// (evidence f9391fa4-092d-4289-bc24-c02191e9f370, x-all-sj and x-all-json: every code point
    /// of the BMP and of planes 1 and 14; static: chunk-9w54w8k8.js and chunk-vd2fm24t.js).
    #[test]
    fn json_lines_escape_what_the_comparators_writer_escapes() {
        // Both ends of each escaped range.
        let escaped = "\u{7F}\u{85}\u{9F}\u{AD}\u{600}\u{605}\u{61C}\u{6DD}\u{70F}\u{890}\u{891}\
                       \u{8E2}\u{180E}\u{200B}\u{200F}\u{2028}\u{2029}\u{202A}\u{202E}\u{2060}\
                       \u{2064}\u{2066}\u{206F}\u{FEFF}\u{FFF9}\u{FFFB}\u{110BD}\u{110CD}\u{13430}\
                       \u{1343F}\u{1BCA0}\u{1BCA3}\u{1D173}\u{1D17A}\u{E0001}\u{E0020}\u{E007F}";
        for c in escaped.chars() {
            let units: String = c
                .encode_utf16(&mut [0; 2])
                .iter()
                .map(|unit| format!("\\u{unit:04x}"))
                .collect();
            let line = json_line(&string(&c.to_string()));
            assert_eq!(line, format!("\"{units}\"\n"), "U+{:04X}", u32::from(c));
        }
        assert_eq!(
            json_line(&string("\u{2029}\u{E0001}\u{1D173}")),
            "\"\\u2029\\udb40\\udc01\\ud834\\udd73\"\n"
        );
        // Their neighbours stay as they are.
        let raw = "~\u{A0}\u{AC}\u{AE}\u{5FF}\u{606}\u{61B}\u{61D}\u{6DC}\u{6DE}\u{70E}\u{710}\
                   \u{88F}\u{892}\u{8E1}\u{8E3}\u{180D}\u{180F}\u{200A}\u{2010}\u{2027}\u{202F}\
                   \u{205F}\u{2065}\u{2070}\u{FEFE}\u{FF00}\u{FFF8}\u{FFFC}\u{110BC}\u{110BE}\
                   \u{110CC}\u{110CE}\u{1342F}\u{13440}\u{1BC9F}\u{1BCA4}\u{1D172}\u{1D17B}\
                   \u{E0000}\u{E0002}\u{E001F}\u{E0080}\u{F0000} é✓\u{1F600}<>";
        assert_eq!(json_line(&string(raw)), format!("\"{raw}\"\n"));
        // JSON's own escapes, and JSON outside strings, are unchanged.
        assert_eq!(
            json_line(&string("\"\\\u{1}\t\u{B}")),
            "\"\\\"\\\\\\u0001\\t\\u000b\"\n"
        );
        assert_eq!(
            json_line(r#"{"a":[1,true,null]}"#),
            "{\"a\":[1,true,null]}\n"
        );
    }
}
