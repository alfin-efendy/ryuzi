//! Print mode's stream-json formats (P08, ADR 0028): `--output-format stream-json` with the
//! `--verbose` it requires, `--input-format stream-json` with user records, and a stream cut after
//! its response started (ADR 0009), checked against C05's print fixtures with the packaged binary
//! and `tools/mock-provider` (seams S1 and S3). The live lane runs against the local Ollama
//! server (S6, ADR 0017).

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::json::Json;
use common::mock::MockProvider;
use common::FreshDirs;

/// The dummy key the adapter is given.
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
/// The Model the fixtures' requests name, given through `ANTHROPIC_MODEL` (ADR 0020).
const MODEL: &str = "claude-opus-5-5";
/// The terminal message of a stream cut after its response started.
const DROPPED: &str = "API Error: Connection dropped (ECONNRESET). Check the gateway set in \
                       ANTHROPIC_BASE_URL, then try again.";

/// One finished run: its streams, exit status, the requests the mock received and its
/// directories.
struct Run {
    stdout: String,
    stderr: String,
    code: Option<i32>,
    requests: Vec<Json>,
    dirs: FreshDirs,
}

impl Run {
    /// Runs `argv` with `stdin` written at once and closed, against the mock started with `mock`
    /// (`{dir}` stands for the harness directory, where each of `files` is written first).
    fn new<S: AsRef<str>>(argv: &[S], stdin: &str, mock: &[&str], files: &[(&str, &str)]) -> Run {
        let dirs = FreshDirs::new();
        for (name, content) in files {
            fs::write(dirs.harness().join(name), content).unwrap();
        }
        let harness = dirs.harness().to_string_lossy().into_owned();
        let args: Vec<String> = mock
            .iter()
            .map(|arg| arg.replace("{dir}", &harness))
            .collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let provider = MockProvider::start_with(dirs.harness(), &args);
        let argv: Vec<&str> = argv.iter().map(AsRef::as_ref).collect();
        let mut command = command(&dirs, &argv);
        command.env("ANTHROPIC_BASE_URL", provider.base_url());
        let output = feed(&mut command, stdin);
        Run {
            stdout: String::from_utf8(output.stdout).expect("UTF-8 stdout"),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            code: output.status.code(),
            requests: provider.finish(),
            dirs,
        }
    }

    /// The stdout records, after checking their framing.
    fn records(&self) -> Vec<Json> {
        records(&self.stdout)
    }

    /// The request bodies, in order.
    fn bodies(&self) -> Vec<Json> {
        self.requests
            .iter()
            .map(|request| Json::parse(request["bodyUtf8"].str()))
            .collect()
    }

    /// Workspace, home, profile and app data stay empty; the temporary directory holds `ryuzi/`.
    fn assert_entries(&self) {
        assert_eq!(self.dirs.entries("temp"), ["ryuzi/"], "temporary directory");
        for name in ["workspace", "home", "config", "local", "roaming"] {
            assert!(self.dirs.entries(name).is_empty(), "{name}");
        }
    }
}

/// The packaged binary in `dirs` with `argv`, a dummy key and `ANTHROPIC_MODEL`, its profile in
/// the config directory, behind the git egress guard, as its Bash tool may find git.
fn command(dirs: &FreshDirs, argv: &[&str]) -> Command {
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .envs(dirs.git_guard());
    command
}

/// Starts `command` with piped streams, writes `stdin` and closes it, and waits for the output.
fn feed(command: &mut Command, stdin: &str) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    // A child that exits without reading stdin leaves the write a broken pipe.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child
        .wait_with_output()
        .expect("wait for the packaged binary")
}

/// The records of `stdout`: compact JSON objects, one per line, each ended by LF, with no CR and
/// no blank line.
fn records(stdout: &str) -> Vec<Json> {
    assert!(!stdout.contains('\r'), "CR on stdout: {stdout:?}");
    let body = stdout
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("no final LF: {stdout:?}"));
    body.split('\n')
        .map(|line| {
            assert!(line.starts_with('{'), "not a record: {line:?}");
            assert_compact(line);
            Json::parse(line)
        })
        .collect()
}

/// `type` and `subtype` of each record, joined by `/`.
fn kinds(records: &[Json]) -> Vec<String> {
    records
        .iter()
        .map(|record| match record.get("subtype") {
            Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
            None => record["type"].str().to_owned(),
        })
        .collect()
}

/// Fails if `json` has whitespace outside its strings.
fn assert_compact(json: &str) {
    let mut in_string = false;
    let mut escaped = false;
    for (at, c) in json.char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
        } else if c == '"' {
            in_string = true;
        } else {
            assert!(!c.is_whitespace(), "whitespace at byte {at}: {json}");
        }
    }
}

/// The member names of an object, in order.
fn names(object: &Json) -> Vec<&str> {
    match object {
        Json::Object(members) => members.iter().map(|(name, _)| name.as_str()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// Every record carries the same session ID, and each its own uuid.
fn assert_one_session(records: &[Json]) {
    let session = records[0]["session_id"].str();
    assert!(is_uuid_v4(session), "{session:?}");
    let mut uuids: Vec<&str> = Vec::new();
    for record in records {
        assert_eq!(record["session_id"].str(), session, "{record:?}");
        let uuid = record["uuid"].str();
        assert!(uuid != session && !uuids.contains(&uuid), "{uuid} repeats");
        uuids.push(uuid);
    }
}

/// What a record's value at a path is where Ryuzi's differs from the fixture's by decision:
/// ADR 0020's values where the comparator's come from its catalog or price list, and ADR 0037's
/// values for what names the product or its vendor features in system/init (tests' `extra`
/// first).
fn decided(path: &str, extra: &dyn Fn(&str) -> Option<Json>) -> Option<Json> {
    if let Some(value) = extra(path) {
        return Some(value);
    }
    let text = |value: &str| Some(Json::String(value.to_owned()));
    let usage = ["modelUsage.", "model_usage_since_last_result."]
        .iter()
        .find_map(|prefix| path.strip_prefix(prefix))
        .and_then(|rest| rest.strip_prefix(MODEL))
        .and_then(|rest| rest.strip_prefix('.'));
    match (path, usage) {
        ("total_cost_usd", _) | (_, Some("costUSD" | "contextWindow" | "maxOutputTokens")) => {
            Some(Json::Number(0.0))
        }
        (_, Some("canonicalModel")) => text(MODEL),
        (_, Some("provider")) => text("anthropic"),
        (_, Some("costBasis")) => text("unknown"),
        ("memory_paths.auto" | "messaging_socket_path" | "powershell_path", _) => text(""),
        ("per_turn_effort_active", _) => Some(Json::Bool(false)),
        _ => None,
    }
}

/// Compares a record with a fixture's template: the same keys in the same order at every level
/// and equal values, except the normalized placeholders and the decided values.
fn assert_like(
    actual: &Json,
    template: &Json,
    path: &str,
    workspace: &str,
    extra: &dyn Fn(&str) -> Option<Json>,
) {
    if let Some(value) = decided(path, extra) {
        assert_eq!(actual, &value, "{path} (decided)");
        return;
    }
    match (actual, template) {
        (actual, Json::String(placeholder)) if placeholder.starts_with('{') => {
            match placeholder.as_str() {
                "{ms}" => assert!(
                    matches!(actual, Json::Number(ms) if *ms >= 0.0 && ms.fract() == 0.0),
                    "{path}: {actual:?} is not ms"
                ),
                // `{uuid1}`, `{uuid2}`, ... number a run's UUIDs.
                "{sessionId}" => assert!(is_uuid_v4(actual.str()), "{path}: {actual:?}"),
                uuid if uuid.starts_with("{uuid") => {
                    assert!(is_uuid_v4(actual.str()), "{path}: {actual:?}")
                }
                "{isoTime}" => assert!(is_iso_time(actual.str()), "{path}: {actual:?}"),
                "{workspace}" => assert_eq!(actual.str(), workspace, "{path}"),
                "{packageVersion}" => {
                    assert_eq!(actual.str(), env!("CARGO_PKG_VERSION"), "{path}")
                }
                // Print mode offers the tools Ryuzi runs (P20, ADR 0025), and no commands,
                // agents, skills, plugins or capabilities yet.
                "{builtInInventory}" if path == "tools" => {
                    let tools =
                        ["Bash", "Edit", "Read", "Write"].map(|name| Json::String(name.to_owned()));
                    assert_eq!(actual, &Json::Array(tools.to_vec()), "{path}")
                }
                "{builtInInventory}" => assert_eq!(actual, &Json::Array(vec![]), "{path}"),
                other => panic!("{path}: no rule for {other}"),
            }
        }
        (Json::Object(members), Json::Object(expected)) => {
            let keyed_by_model = matches!(path, "modelUsage" | "model_usage_since_last_result");
            let expected_names: Vec<&str> = match keyed_by_model {
                true => vec![MODEL; expected.len()],
                false => expected.iter().map(|(name, _)| name.as_str()).collect(),
            };
            assert_eq!(names(actual), expected_names, "keys of {path:?}");
            for ((name, actual), (_, template)) in members.iter().zip(expected) {
                let inner = match path {
                    "" => name.clone(),
                    _ => format!("{path}.{name}"),
                };
                assert_like(actual, template, &inner, workspace, extra);
            }
        }
        (Json::Array(actual), Json::Array(expected)) => {
            assert_eq!(actual.len(), expected.len(), "length of {path}");
            for (index, (actual, template)) in actual.iter().zip(expected).enumerate() {
                let inner = format!("{path}[{index}]");
                assert_like(actual, template, &inner, workspace, extra);
            }
        }
        (actual, template) => assert_eq!(actual, template, "{path}"),
    }
}

fn no_extra(_: &str) -> Option<Json> {
    None
}

fn is_uuid_v4(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
    lengths == [8, 4, 4, 4, 12]
        && id
            .bytes()
            .all(|byte| byte == b'-' || matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        && groups[2].starts_with('4')
        && matches!(groups[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b')
}

/// `YYYY-MM-DDTHH:MM:SS.mmmZ`.
fn is_iso_time(text: &str) -> bool {
    let digits = |range: std::ops::Range<usize>| {
        text.get(range)
            .is_some_and(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
    };
    text.len() == 24
        && digits(0..4)
        && digits(5..7)
        && digits(8..10)
        && digits(11..13)
        && digits(14..16)
        && digits(17..19)
        && digits(20..23)
        && text.as_bytes()[4] == b'-'
        && text.as_bytes()[7] == b'-'
        && &text[10..11] == "T"
        && &text[19..20] == "."
        && text.ends_with('Z')
}

/// The request's body: the Model ID unchanged, then the messages, the system field (P16), the
/// tools offered (P20), the output limit, thinking off and a stream, in that order; `texts` are
/// the conversation's roles and first texts, without Ryuzi's context.
fn assert_body(body: &Json, texts: &[(&str, &str)]) {
    assert_eq!(
        names(body),
        [
            "model",
            "messages",
            "system",
            "tools",
            "max_tokens",
            "thinking",
            "stream"
        ]
    );
    assert_eq!(body["model"].str(), MODEL);
    assert_eq!(body["thinking"]["type"].str(), "disabled");
    assert!(body["stream"].bool());
    let messages: Vec<(&str, &str)> = conversation(body)
        .into_iter()
        .map(|(role, texts)| (role, texts[0]))
        .collect();
    assert_eq!(messages, texts);
}

/// How Ryuzi's attribution reminder starts: the context block that opens the first prompt's
/// message in a workspace without instruction files or a repository (P16, ADR 0044).
const ATTRIBUTION: &str = "<system-reminder>\nCommit and pull request attribution:";

/// The request's messages without Ryuzi's context (fixtures/context/prompt-sources-print.json):
/// each message's role and text blocks, the environment message and the attribution reminder
/// left out.
fn conversation(body: &Json) -> Vec<(&str, Vec<&str>)> {
    body["messages"]
        .array()
        .iter()
        .filter_map(|message| {
            let texts: Vec<&str> = match &message["content"] {
                Json::String(text) => vec![text.as_str()],
                content => content
                    .array()
                    .iter()
                    .map(|block| block["text"].str())
                    .filter(|text| !text.starts_with(ATTRIBUTION))
                    .collect(),
            };
            let environment = message["role"].str() == "system"
                && texts
                    .first()
                    .is_some_and(|text| text.starts_with("# Environment"));
            (!environment).then(|| (message["role"].str(), texts))
        })
        .collect()
}

/// `-p "Say hello." --output-format stream-json --verbose`
/// (`print/stream-json-two-deltas.json`): system/init, one assistant record for the text block and
/// the result, each record compact on its own line, from one request.
#[test]
fn stream_json_writes_init_one_assistant_record_per_block_and_the_result() {
    let fixture = common::fixture("print/stream-json-two-deltas.json");
    let expected = &fixture["expected"];
    let mock = ["--target-model", MODEL, "--respond", "reply:Hello world."];
    let run = Run::new(&fixture["argv"].strings(), "", &mock, &[]);

    assert_eq!(run.stderr, expected["stderrUtf8"].str());
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let records = run.records();
    let templates = expected["records"].array();
    assert_eq!(records.len(), templates.len(), "{}", run.stdout);
    let workspace = run.dirs.workspace.to_string_lossy().into_owned();
    for (record, template) in records.iter().zip(templates) {
        assert_like(record, &template["template"], "", &workspace, &no_extra);
    }
    assert_one_session(&records);
    assert_eq!(run.requests.len(), 1);
    assert_body(&run.bodies()[0], &[("user", "Say hello.")]);
    run.assert_entries();
}

/// The same run with the mock holding each event until a tick releases it: system/init comes
/// before the first event, the assistant record only after `content_block_stop` and the result
/// only after `message_stop`; no other event adds a record.
#[test]
fn stream_json_writes_each_record_once_its_event_arrives() {
    let fixture = common::fixture("print/stream-json-two-deltas.json");
    let mock = [
        "--manual-ticks",
        "--target-model",
        MODEL,
        "--respond",
        "reply:Hello world.",
    ];
    let after = ["", "", "", "", "assistant", "", "result/success"];
    let requests = held(&fixture["argv"].strings(), &mock, &[], &after);
    assert_eq!(requests.len(), 1);
    assert_body(
        &Json::parse(requests[0]["bodyUtf8"].str()),
        &[("user", "Say hello.")],
    );
}

/// The thinking variant's ten events, held: system/thinking_tokens is written as soon as the
/// thinking delta (event 2) arrives, the thinking block's assistant record at its
/// `content_block_stop` (event 4), the text block's at event 7 and the result after
/// `message_stop` (evidence b3333d0e-73a6-4ba7-bec1-2b08caa6d01d, b-thinking-ticks).
#[test]
fn stream_json_writes_thinking_tokens_as_each_thinking_delta_arrives() {
    let mock = [
        "--manual-ticks",
        "--reply",
        "ok",
        "--target-model",
        MODEL,
        "--queue-events",
        "{dir}/thinking.sse",
    ];
    let after = [
        "",
        "",
        "system/thinking_tokens",
        "",
        "assistant",
        "",
        "",
        "assistant",
        "",
        "result/success",
    ];
    let fixture = common::fixture("print/stream-json-thinking-and-tool.json");
    let argv = variant(&fixture, "thinking")["argv"].strings();
    let requests = held(&argv, &mock, &[("thinking.sse", THINKING_SSE)], &after);
    assert_eq!(requests.len(), 1);
}

/// Runs `argv` with stdin closed against the mock started with `mock`, which holds each event
/// until a tick releases it (`{dir}` stands for the harness directory, where each of `files` is
/// written first). system/init must come before the first event; after event N, `after[N]` is the
/// kind of the one record that follows it, or "" for none. Returns the requests the mock logged.
fn held(argv: &[String], mock: &[&str], files: &[(&str, &str)], after: &[&str]) -> Vec<Json> {
    let dirs = FreshDirs::new();
    for (name, content) in files {
        fs::write(dirs.harness().join(name), content).unwrap();
    }
    let harness = dirs.harness().to_string_lossy().into_owned();
    let mock: Vec<String> = mock
        .iter()
        .map(|arg| arg.replace("{dir}", &harness))
        .collect();
    let mock: Vec<&str> = mock.iter().map(String::as_str).collect();
    let provider = MockProvider::start_with(dirs.harness(), &mock);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut child = command(&dirs, &argv)
        .env("ANTHROPIC_BASE_URL", provider.base_url())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    let stdout = child.stdout.take().unwrap();
    let (sender, lines) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let _ = sender.send(line.expect("read stdout"));
        }
    });
    let record = |wait: Duration| lines.recv_timeout(wait).ok().map(|line| Json::parse(&line));

    let init = record(Duration::from_secs(30)).expect("system/init");
    assert_eq!(kinds(&[init]), ["system/init"]);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !provider
        .log()
        .iter()
        .any(|entry| entry["type"].str() == "request")
    {
        assert!(Instant::now() < deadline, "no request reached the mock");
        thread::sleep(Duration::from_millis(50));
    }
    for (event, expected) in after.iter().enumerate() {
        provider.tick(1);
        match *expected {
            "" => assert!(
                record(Duration::from_millis(500)).is_none(),
                "a record after event {event}"
            ),
            kind => {
                let next = record(Duration::from_secs(10)).expect("a record");
                assert_eq!(kinds(&[next]), [kind], "after event {event}");
            }
        }
    }
    let status = child.wait().expect("wait for the packaged binary");
    reader.join().unwrap();
    assert_eq!(status.code(), Some(0));
    provider.finish()
}

/// The thinking variant's ten events (`print/stream-json-thinking-and-tool.json`).
const THINKING_SSE: &str = "event: message_start
data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_c05w3_thinking\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"{{model}}\",\"content\":[],\"stop_reason\":null,\"stop_sequence\":null,\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}

event: content_block_start
data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"The user wants a short greeting.\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2lnbmF0dXJlLWMwNXcz\"}}

event: content_block_stop
data: {\"type\":\"content_block_stop\",\"index\":0}

event: content_block_start
data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello world.\"}}

event: content_block_stop
data: {\"type\":\"content_block_stop\",\"index\":1}

event: message_delta
data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":20}}

event: message_stop
data: {\"type\":\"message_stop\"}
";

/// A thinking block, then a text block (`print/stream-json-thinking-and-tool.json`, variant
/// thinking): system/thinking_tokens with the estimate, one assistant record per block in block
/// order with the same message id, the thinking record with its duration and display, and the
/// result of the text.
#[test]
fn stream_json_reports_a_thinking_block_and_its_token_estimate() {
    let fixture = common::fixture("print/stream-json-thinking-and-tool.json");
    let variant = &fixture["variants"].array()[0];
    assert_eq!(variant["variant"].str(), "thinking");
    let mock = [
        "--reply",
        "ok",
        "--target-model",
        MODEL,
        "--queue-events",
        "{dir}/thinking.sse",
    ];
    let run = Run::new(
        &variant["argv"].strings(),
        "",
        &mock,
        &[("thinking.sse", THINKING_SSE)],
    );

    let expected = &variant["expected"];
    assert_eq!(run.stderr, expected["stderrUtf8"].str());
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let records = run.records();
    assert_eq!(
        kinds(&records),
        [
            "system/init",
            "system/thinking_tokens",
            "assistant",
            "assistant",
            "result/success"
        ]
    );
    assert_one_session(&records);
    let tokens = &records[1];
    assert_eq!(
        names(tokens),
        expected["records"].array()[1]["keys"].strings()
    );
    assert_eq!(tokens["estimated_tokens"].integer(), 8);
    assert_eq!(tokens["estimated_tokens_delta"].integer(), 8);

    let base = [
        "type",
        "message",
        "parent_tool_use_id",
        "session_id",
        "uuid",
        "timestamp",
    ];
    let thinking = &records[2];
    let mut keys = base.map(str::to_owned).to_vec();
    keys.extend(expected["records"].array()[2]["extraKeys"].strings());
    assert_eq!(names(thinking), keys);
    assert_eq!(thinking["thinking_display"].str(), "updates");
    assert!(thinking["thinking_duration_ms"].integer() >= 0);
    let message = &thinking["message"];
    assert_eq!(message["id"].str(), "msg_c05w3_thinking");
    assert_eq!(message["stop_reason"], Json::Null);
    let block = &message["content"].array()[0];
    assert_eq!(names(block), ["type", "thinking", "signature"]);
    assert_eq!(block["thinking"].str(), "The user wants a short greeting.");
    assert_eq!(block["signature"].str(), "c2lnbmF0dXJlLWMwNXcz");
    // message_start's usage object as the Provider sent it (evidence of this entry's
    // differential: the comparator copies it, here without the cache counts).
    assert_eq!(names(&message["usage"]), ["input_tokens", "output_tokens"]);
    assert_eq!(message["usage"]["output_tokens"].integer(), 1);

    let text = &records[3];
    assert_eq!(names(text), [&base[..], &["request_id"][..]].concat());
    assert_eq!(text["message"]["id"].str(), "msg_c05w3_thinking");
    assert_eq!(
        text["message"]["content"].array()[0]["text"].str(),
        "Hello world."
    );

    let result = &records[4];
    let fields = &expected["records"].array()[4]["fields"];
    for name in ["is_error", "result", "stop_reason", "num_turns"] {
        assert_eq!(result[name], fields[name], "{name}");
    }
    assert_eq!(result["usage"]["output_tokens"].integer(), 20);
    assert_eq!(run.requests.len(), 1);
}

/// Two thinking blocks and a text block in one message: the first block's thinking arrives in two
/// deltas (15 and 17 characters) and is followed by a 200-character signature, the second's in
/// one delta of 29 characters with a 20-character signature.
const THINKING_ESTIMATES_SSE: &str = "event: message_start
data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_p08_estimates\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"{{model}}\",\"content\":[],\"stop_reason\":null,\"stop_sequence\":null,\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}

event: content_block_start
data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"The user wants \"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"a short greeting.\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"{{signature200}}\"}}

event: content_block_stop
data: {\"type\":\"content_block_stop\",\"index\":0}

event: content_block_start
data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"The user wants a short greet.\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2lnbmF0dXJlLWMwNXcz\"}}

event: content_block_stop
data: {\"type\":\"content_block_stop\",\"index\":1}

event: content_block_start
data: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello world.\"}}

event: content_block_stop
data: {\"type\":\"content_block_stop\",\"index\":2}

event: message_delta
data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":20}}

event: message_stop
data: {\"type\":\"message_stop\"}
";

/// system/thinking_tokens follows each thinking delta with the block's running estimate, at the
/// ceiling of the delta's UTF-16 length over four (15 and 17 characters give 4 and 5, so 4 then
/// 9; 29 characters give 8, not 7), and a signature longer than the thinking it signs raises the
/// estimate to the ceiling of three quarters of its length, rounded, over four (200 characters
/// give 38). Each content block starts the estimate from zero (chunk-nnhbb6n2.js and
/// chunk-apeq4vjx.js; evidence b3333d0e-73a6-4ba7-bec1-2b08caa6d01d, b-thinking-two-deltas-ticks,
/// b-thinking-29-chars and b-thinking-long-signature).
#[test]
fn stream_json_estimates_thinking_per_delta_and_from_a_longer_signature() {
    let fixture = common::fixture("print/stream-json-thinking-and-tool.json");
    let mock = [
        "--reply",
        "ok",
        "--target-model",
        MODEL,
        "--queue-events",
        "{dir}/thinking.sse",
    ];
    let script = THINKING_ESTIMATES_SSE.replace("{{signature200}}", &"c2ln".repeat(50));
    let run = Run::new(
        &variant(&fixture, "thinking")["argv"].strings(),
        "",
        &mock,
        &[("thinking.sse", script.as_str())],
    );

    assert_eq!(run.stderr, "");
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let records = run.records();
    assert_eq!(
        kinds(&records),
        [
            "system/init",
            "system/thinking_tokens",
            "system/thinking_tokens",
            "system/thinking_tokens",
            "assistant",
            "system/thinking_tokens",
            "assistant",
            "assistant",
            "result/success"
        ]
    );
    assert_one_session(&records);
    let estimates: Vec<(i64, i64)> = records
        .iter()
        .filter(|record| record.get("subtype").map(Json::str) == Some("thinking_tokens"))
        .map(|record| {
            (
                record["estimated_tokens"].integer(),
                record["estimated_tokens_delta"].integer(),
            )
        })
        .collect();
    assert_eq!(estimates, [(4, 4), (9, 5), (38, 29), (8, 8)]);
    let thinking: Vec<&str> = [&records[4], &records[6]]
        .iter()
        .map(|record| record["message"]["content"].array()[0]["thinking"].str())
        .collect();
    assert_eq!(
        thinking,
        [
            "The user wants a short greeting.",
            "The user wants a short greet."
        ]
    );
    assert_eq!(run.requests.len(), 1);
}

/// Runs a variant of a fixture that gives its own mock arguments, where `{script:NAME}` stands for
/// a file holding the fixture's script NAME, with the fixture's stdin.
fn run_variant(fixture: &Json, variant: &Json) -> Run {
    run_variant_as(fixture, variant, &variant["argv"].strings())
}

/// Runs a variant of a fixture as `run_variant` does, with `argv` in place of the variant's.
fn run_variant_as(fixture: &Json, variant: &Json, argv: &[String]) -> Run {
    let mut files: Vec<(String, String)> = Vec::new();
    let mock: Vec<String> = variant["providerArgs"]
        .strings()
        .into_iter()
        .map(|arg| {
            let Some(name) = arg
                .strip_prefix("{script:")
                .and_then(|rest| rest.strip_suffix('}'))
            else {
                return arg;
            };
            let file = format!("{name}.sse");
            files.push((file.clone(), fixture["scripts"][name].str().to_owned()));
            format!("{{dir}}/{file}")
        })
        .collect();
    let mock: Vec<&str> = mock.iter().map(String::as_str).collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(name, content)| (name.as_str(), content.as_str()))
        .collect();
    Run::new(argv, fixture["stdinUtf8"].str(), &mock, &files)
}

/// The template of each expected record, with system/init's taken from
/// `print/stream-json-two-deltas.json`, where the fixture refers to it.
fn templates(expected: &Json) -> Vec<Json> {
    let two_deltas = common::fixture("print/stream-json-two-deltas.json");
    let init = &two_deltas["expected"]["records"].array()[0]["template"];
    expected["records"]
        .array()
        .iter()
        .map(|record| match &record["template"] {
            Json::String(reference) if reference.contains("stream-json-two-deltas") => init.clone(),
            template => template.clone(),
        })
        .collect()
}

/// The raw text of a number member in a record line, as written.
fn raw_number<'a>(line: &'a str, name: &str) -> &'a str {
    let rest = line
        .split(&format!("\"{name}\":"))
        .nth(1)
        .unwrap_or_else(|| panic!("no {name} in {line}"));
    &rest[..rest.find([',', '}']).unwrap_or(rest.len())]
}

/// `print/stream-json-thinking-tokens-and-signatures.json` (evidence
/// 51c71dfe-daf7-47d6-bb02-83575a9cad7d): each thinking delta writes the block's running estimate,
/// a carried `estimated_tokens` counts as given whatever JSON number it is (7 and 7.0 print as 7,
/// 7.5 as 7.5, and the sum after it as 8.5), each signature delta re-estimates upward only, and
/// the assistant record keeps the block's last signature delta.
#[test]
fn stream_json_thinking_estimates_and_signatures_follow_the_comparator() {
    let fixture = common::fixture("print/stream-json-thinking-tokens-and-signatures.json");
    for variant in fixture["variants"].array() {
        let name = variant["variant"].str();
        let expected = &variant["expected"];
        let run = run_variant(&fixture, variant);

        assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
        let records = run.records();
        let templates = templates(expected);
        let wanted: Vec<&str> = expected["records"]
            .array()
            .iter()
            .map(|record| record["record"].str())
            .collect();
        assert_eq!(kinds(&records), wanted, "{name}");
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();
        for (record, template) in records.iter().zip(&templates) {
            assert_like(record, template, "", &workspace, &no_extra);
        }
        // The numbers as the comparator writes them, which parsing would not tell apart.
        let lines: Vec<&str> = run
            .stdout
            .lines()
            .filter(|line| line.contains("\"subtype\":\"thinking_tokens\""))
            .collect();
        let estimates: Vec<&Json> = templates
            .iter()
            .filter(|template| template.get("subtype").map(Json::str) == Some("thinking_tokens"))
            .collect();
        assert_eq!(lines.len(), estimates.len(), "{name}");
        for (line, template) in lines.iter().zip(estimates) {
            for member in ["estimated_tokens", "estimated_tokens_delta"] {
                let Json::Number(value) = template[member] else {
                    panic!("{name}: {member} is not a number");
                };
                assert_eq!(
                    raw_number(line, member),
                    value.to_string(),
                    "{name}: {line}"
                );
            }
        }
        assert_one_session(&records);
        assert_eq!(run.requests.len(), 1, "{name}");
    }
}

/// `print/no-content-block-follow-up.json` (evidence 51c71dfe-daf7-47d6-bb02-83575a9cad7d, ADR
/// 0039): a reply that ends with end_turn, stop_sequence or max_tokens and no text block with
/// non-blank text (no block, a whitespace-only text block or a thinking block only) is followed up
/// once in the same Turn. The follow-up's prompt block gains a LF and the nudge block follows it
/// in the same user message (the output-limit reminder after max_tokens); the empty reply is not
/// sent back. Text output prints the follow-up's reply; JSON and stream-json report two turns and
/// both requests' usage, stream-json the nudge as a synthetic user record; a repeated empty reply
/// ends the Turn with an empty result after two requests.
#[test]
fn a_reply_with_no_visible_output_is_followed_up_once() {
    let fixture = common::fixture("print/no-content-block-follow-up.json");
    for variant in fixture["variants"].array() {
        let name = variant["variant"].str();
        let expected = &variant["expected"];
        let run = run_variant(&fixture, variant);

        assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();
        if let Some(stdout) = expected.get("stdoutUtf8") {
            assert_eq!(run.stdout, stdout.str(), "{name}");
        } else if let Some(result) = expected.get("result") {
            let records = run.records();
            assert_eq!(records.len(), 1, "{name}: {}", run.stdout);
            assert_like(&records[0], result, "", &workspace, &no_extra);
        } else {
            let records = run.records();
            let templates = templates(expected);
            assert_eq!(records.len(), templates.len(), "{name}: {}", run.stdout);
            for (record, template) in records.iter().zip(&templates) {
                assert_like(record, template, "", &workspace, &no_extra);
            }
            assert_one_session(&records);
        }
        let requests = expected["requests"].array();
        let bodies = run.bodies();
        assert_eq!(bodies.len(), requests.len(), "{name}");
        for (body, request) in bodies.iter().zip(requests) {
            // The comparator's attribution and environment messages are its own.
            let wanted: Vec<&str> = request["messages"][0]["content"]
                .array()
                .iter()
                .filter(|block| !matches!(block, Json::String(_)))
                .map(|block| block["text"].str())
                .collect();
            let messages = conversation(body);
            assert_eq!(messages.len(), 1, "{name}: {body:?}");
            assert_eq!(messages[0].0, "user", "{name}");
            assert_eq!(messages[0].1, wanted, "{name}");
        }
        run.assert_entries();
    }
}

/// ADR 0037: system/init keeps every key of the comparator's, in its order and JSON type, with
/// Ryuzi's version, the key source Ryuzi used, and the values that describe Ryuzi for the vendor
/// features it does not have.
#[test]
fn system_init_keeps_every_key_with_ryuzis_values() {
    let fixture = common::fixture("print/stream-json-two-deltas.json");
    let template = &fixture["expected"]["records"].array()[0]["template"];
    let mock = ["--target-model", MODEL, "--respond", "reply:Hello world."];
    let run = Run::new(&fixture["argv"].strings(), "", &mock, &[]);

    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let init = &run.records()[0];
    assert_eq!(names(init), names(template));
    let text = |value: &str| Json::String(value.to_owned());
    let values = [
        ("apiKeySource", text("ANTHROPIC_API_KEY")),
        ("claude_code_version", text(env!("CARGO_PKG_VERSION"))),
        ("analytics_disabled", Json::Bool(true)),
        ("product_feedback_disabled", Json::Bool(true)),
        ("served_by_anthropic", Json::Bool(false)),
        ("sandbox_enabled", Json::Bool(false)),
        ("messaging_socket_path", text("")),
        ("fast_mode_state", text("off")),
        ("fast_mode_disabled_reason", text("sdk_opt_in_required")),
        ("per_turn_effort_active", Json::Bool(false)),
        ("ultrathink_available", Json::Bool(false)),
        ("ultrathink_typed_raises", Json::Bool(false)),
        ("view_mode", text("default")),
        ("powershell_path", text("")),
    ];
    for (name, value) in values {
        assert_eq!(init[name], value, "{name}");
    }
    assert_eq!(init["memory_paths"]["auto"], text(""));
}

/// `print/stream-json-usage-and-request-id.json`, variant message-start-usage-with-extra-fields
/// (evidence 51c71dfe-daf7-47d6-bb02-83575a9cad7d): the assistant record copies message_start's
/// usage object as sent, while the result's usage takes message_start's members and then
/// message_delta's, with the members beyond the four counts (service tier, cache creation by
/// duration, server tool use and inference region), and its model usage counts the web searches
/// and the cache writes by duration.
#[test]
fn stream_json_result_usage_keeps_the_members_beyond_the_four_counts() {
    usage_and_request_id_variants(&["message-start-usage-with-extra-fields"]);
}

/// The same fixture's request-id variants: request_id comes from the request-id header, else
/// from x-amzn-requestid, and is left out without either value (an empty one names none).
#[test]
fn stream_json_request_id_falls_back_to_x_amzn_requestid() {
    usage_and_request_id_variants(&[
        "no-request-id-header",
        "empty-request-id-header",
        "only-x-amzn-requestid",
        "request-id-and-x-amzn-requestid",
    ]);
}

/// Runs the named variants of `print/stream-json-usage-and-request-id.json` and compares their
/// records, request and entries with the fixture's.
fn usage_and_request_id_variants(names: &[&str]) {
    let fixture = common::fixture("print/stream-json-usage-and-request-id.json");
    for name in names {
        let variant = variant(&fixture, name);
        let expected = &variant["expected"];
        let run = run_variant(&fixture, variant);

        assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
        let records = run.records();
        let templates = templates(expected);
        let wanted: Vec<&str> = expected["records"]
            .array()
            .iter()
            .map(|record| record["record"].str())
            .collect();
        assert_eq!(kinds(&records), wanted, "{name}");
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();
        for (record, template) in records.iter().zip(&templates) {
            assert_like(record, template, "", &workspace, &no_extra);
        }
        assert_one_session(&records);
        assert_eq!(run.requests.len(), 1, "{name}");
        assert_body(&run.bodies()[0], &[("user", fixture["stdinUtf8"].str())]);
        run.assert_entries();
    }
}

/// The same fixture's five variants with `-p --output-format json`: the JSON result is the
/// variant's result/success record without model_usage_since_last_result and written_at, so its
/// usage keeps the members beyond the four counts and its model usage counts the web searches and
/// the cache writes by duration (evidence 99829239-4ecb-4eff-95c9-c75187536876, j00 to j04: the
/// comparator's JSON result was that record without those two members in every variant).
#[test]
fn json_result_usage_keeps_the_members_beyond_the_four_counts() {
    let fixture = common::fixture("print/stream-json-usage-and-request-id.json");
    let argv = ["-p", "--output-format", "json"].map(String::from);
    for variant in fixture["variants"].array() {
        let name = variant["variant"].str();
        let run = run_variant_as(&fixture, variant, &argv);

        assert_eq!(run.stderr, "", "{name}");
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
        let records = run.records();
        assert_eq!(records.len(), 1, "{name}: {}", run.stdout);
        let result = variant["expected"]["records"]
            .array()
            .iter()
            .find(|record| record["record"].str() == "result/success")
            .expect("a result template");
        let Json::Object(members) = &result["template"] else {
            panic!("{name}: the result template is not an object");
        };
        let template = Json::Object(
            members
                .iter()
                .filter(|(member, _)| {
                    !matches!(
                        member.as_str(),
                        "model_usage_since_last_result" | "written_at"
                    )
                })
                .cloned()
                .collect(),
        );
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();
        assert_like(&records[0], &template, "", &workspace, &no_extra);
        assert_eq!(run.requests.len(), 1, "{name}");
        run.assert_entries();
    }
}

/// Usage over more than one request (evidence 99829239-4ecb-4eff-95c9-c75187536876, j10 to j17,
/// the comparator's values below): the two requests of a follow-up (ADR 0039) add their counts
/// and take the later request's service tier, inference region and speed, a request that names
/// none giving 'standard', '' and 'standard'. Model usage counts each request's cache writes by
/// duration on their own, the one-hour writes up to that request's cache-creation count and the
/// five-minute writes up to the rest, then adds them up: in the result of JSON output and of
/// stream-json alike, and over the results of a session (stream-json input) in modelUsage, while
/// model_usage_since_last_result counts the requests since the last result.
#[test]
fn usage_adds_up_over_requests_as_the_comparator_counts_it() {
    let first = r#"{"input_tokens":21,"cache_creation_input_tokens":3,"cache_read_input_tokens":4,"output_tokens":2,"service_tier":"priority","cache_creation":{"ephemeral_5m_input_tokens":1,"ephemeral_1h_input_tokens":2},"server_tool_use":{"web_search_requests":1,"web_fetch_requests":2},"output_tokens_details":{"thinking_tokens":3},"inference_geo":"us","speed":"fast"}"#;
    let first_end = r#"{"output_tokens":9,"cache_read_input_tokens":5}"#;
    let second = r#"{"input_tokens":30,"cache_creation_input_tokens":4,"cache_read_input_tokens":6,"output_tokens":1,"cache_creation":{"ephemeral_1h_input_tokens":1,"ephemeral_5m_input_tokens":3},"server_tool_use":{"web_search_requests":2,"web_fetch_requests":0},"output_tokens_details":{"thinking_tokens":5},"inference_geo":"eu"}"#;
    // One hour writes beyond this request's cache-creation count of 2.
    let exceeding = r#"{"input_tokens":30,"cache_creation_input_tokens":2,"cache_read_input_tokens":6,"output_tokens":1,"cache_creation":{"ephemeral_1h_input_tokens":4,"ephemeral_5m_input_tokens":1},"service_tier":"batch","speed":"fast"}"#;
    let one_exceeding = r#"{"input_tokens":21,"cache_creation_input_tokens":2,"cache_read_input_tokens":4,"output_tokens":2,"cache_creation":{"ephemeral_1h_input_tokens":4,"ephemeral_5m_input_tokens":1}}"#;
    // No cache-creation count: the writes by duration give it.
    let durations_only = r#"{"input_tokens":21,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":2,"cache_creation":{"ephemeral_1h_input_tokens":2,"ephemeral_5m_input_tokens":3}}"#;
    let later_end = r#"{"output_tokens":7}"#;
    let one_end = r#"{"output_tokens":9}"#;
    let scripts = [
        ("noblock.sse", stream(first, "", first_end)),
        ("first.sse", stream(first, "Hello world.", first_end)),
        ("second.sse", stream(second, "Hello again.", later_end)),
        (
            "exceeding.sse",
            stream(exceeding, "Hello again.", later_end),
        ),
        (
            "one-exceeding.sse",
            stream(one_exceeding, "Hello world.", one_end),
        ),
        (
            "durations.sse",
            stream(durations_only, "Hello world.", one_end),
        ),
    ];
    let files: Vec<(&str, &str)> = scripts
        .iter()
        .map(|(name, script)| (*name, script.as_str()))
        .collect();

    // The comparator's usage and model usage of each result (cost, context window, output limit,
    // provider and cost basis are ADR 0020's decided values in Ryuzi's).
    let follow_up = (
        r#"{"input_tokens":51,"cache_creation_input_tokens":7,"cache_read_input_tokens":11,"output_tokens":16,"output_tokens_details":{"thinking_tokens":8},"server_tool_use":{"web_search_requests":3,"web_fetch_requests":2},"service_tier":"standard","cache_creation":{"ephemeral_1h_input_tokens":3,"ephemeral_5m_input_tokens":4},"inference_geo":"eu","iterations":[],"speed":"standard","fallback_credit":null}"#,
        r#"{"claude-opus-5-5":{"inputTokens":51,"outputTokens":16,"cacheReadInputTokens":11,"cacheCreationInputTokens":7,"webSearchRequests":3,"costUSD":0.0309134,"contextWindow":1000000,"maxOutputTokens":128000,"thinkingTokens":8,"cacheCreationEphemeral5mInputTokens":4,"cacheCreationEphemeral1hInputTokens":3,"canonicalModel":"claude-opus-5-5","provider":"firstParty","costBasis":"list"}}"#,
    );
    let follow_up_exceeding = (
        r#"{"input_tokens":51,"cache_creation_input_tokens":5,"cache_read_input_tokens":11,"output_tokens":16,"output_tokens_details":{"thinking_tokens":3},"server_tool_use":{"web_search_requests":1,"web_fetch_requests":2},"service_tier":"batch","cache_creation":{"ephemeral_1h_input_tokens":6,"ephemeral_5m_input_tokens":2},"inference_geo":"","iterations":[],"speed":"fast","fallback_credit":null}"#,
        r#"{"claude-opus-5-5":{"inputTokens":51,"outputTokens":16,"cacheReadInputTokens":11,"cacheCreationInputTokens":5,"webSearchRequests":1,"costUSD":0.0111836,"contextWindow":1000000,"maxOutputTokens":128000,"thinkingTokens":3,"cacheCreationEphemeral5mInputTokens":1,"cacheCreationEphemeral1hInputTokens":4,"canonicalModel":"claude-opus-5-5","provider":"firstParty","costBasis":"list"}}"#,
    );
    let one = (
        r#"{"input_tokens":21,"cache_creation_input_tokens":2,"cache_read_input_tokens":4,"output_tokens":9,"output_tokens_details":{"thinking_tokens":0},"server_tool_use":{"web_search_requests":0,"web_fetch_requests":0},"service_tier":"standard","cache_creation":{"ephemeral_1h_input_tokens":4,"ephemeral_5m_input_tokens":1},"inference_geo":"","iterations":[],"speed":"standard","fallback_credit":null}"#,
        r#"{"claude-opus-5-5":{"inputTokens":21,"outputTokens":9,"cacheReadInputTokens":4,"cacheCreationInputTokens":2,"webSearchRequests":0,"costUSD":0.00028080000000000005,"contextWindow":1000000,"maxOutputTokens":128000,"thinkingTokens":0,"cacheCreationEphemeral5mInputTokens":0,"cacheCreationEphemeral1hInputTokens":2,"canonicalModel":"claude-opus-5-5","provider":"firstParty","costBasis":"list"}}"#,
    );
    let durations = (
        r#"{"input_tokens":21,"cache_creation_input_tokens":5,"cache_read_input_tokens":0,"output_tokens":9,"output_tokens_details":{"thinking_tokens":0},"server_tool_use":{"web_search_requests":0,"web_fetch_requests":0},"service_tier":"standard","cache_creation":{"ephemeral_1h_input_tokens":2,"ephemeral_5m_input_tokens":3},"inference_geo":"","iterations":[],"speed":"standard","fallback_credit":null}"#,
        r#"{"claude-opus-5-5":{"inputTokens":21,"outputTokens":9,"cacheReadInputTokens":0,"cacheCreationInputTokens":5,"webSearchRequests":0,"costUSD":0.000295,"contextWindow":1000000,"maxOutputTokens":128000,"thinkingTokens":0,"cacheCreationEphemeral5mInputTokens":3,"cacheCreationEphemeral1hInputTokens":2,"canonicalModel":"claude-opus-5-5","provider":"firstParty","costBasis":"list"}}"#,
    );
    let first_prompt = (
        r#"{"input_tokens":21,"cache_creation_input_tokens":3,"cache_read_input_tokens":5,"output_tokens":9,"output_tokens_details":{"thinking_tokens":3},"server_tool_use":{"web_search_requests":1,"web_fetch_requests":2},"service_tier":"priority","cache_creation":{"ephemeral_1h_input_tokens":2,"ephemeral_5m_input_tokens":1},"inference_geo":"us","iterations":[],"speed":"fast","fallback_credit":null}"#,
        r#"{"claude-opus-5-5":{"inputTokens":21,"outputTokens":9,"cacheReadInputTokens":5,"cacheCreationInputTokens":3,"webSearchRequests":1,"costUSD":0.0106292,"contextWindow":1000000,"maxOutputTokens":128000,"thinkingTokens":3,"cacheCreationEphemeral5mInputTokens":1,"cacheCreationEphemeral1hInputTokens":2,"canonicalModel":"claude-opus-5-5","provider":"firstParty","costBasis":"list"}}"#,
    );
    let second_prompt_exceeding = (
        r#"{"input_tokens":30,"cache_creation_input_tokens":2,"cache_read_input_tokens":6,"output_tokens":7,"output_tokens_details":{"thinking_tokens":0},"server_tool_use":{"web_search_requests":0,"web_fetch_requests":0},"service_tier":"batch","cache_creation":{"ephemeral_1h_input_tokens":4,"ephemeral_5m_input_tokens":1},"inference_geo":"","iterations":[],"speed":"fast","fallback_credit":null}"#,
        r#"{"claude-opus-5-5":{"inputTokens":30,"outputTokens":7,"cacheReadInputTokens":6,"cacheCreationInputTokens":2,"webSearchRequests":0,"costUSD":0.0005543999999999999,"contextWindow":1000000,"maxOutputTokens":128000,"thinkingTokens":0,"cacheCreationEphemeral5mInputTokens":0,"cacheCreationEphemeral1hInputTokens":2,"canonicalModel":"claude-opus-5-5","provider":"firstParty","costBasis":"list"}}"#,
    );
    let second_prompt = (
        r#"{"input_tokens":30,"cache_creation_input_tokens":4,"cache_read_input_tokens":6,"output_tokens":7,"output_tokens_details":{"thinking_tokens":5},"server_tool_use":{"web_search_requests":2,"web_fetch_requests":0},"service_tier":"standard","cache_creation":{"ephemeral_1h_input_tokens":1,"ephemeral_5m_input_tokens":3},"inference_geo":"eu","iterations":[],"speed":"standard","fallback_credit":null}"#,
        r#"{"claude-opus-5-5":{"inputTokens":30,"outputTokens":7,"cacheReadInputTokens":6,"cacheCreationInputTokens":4,"webSearchRequests":2,"costUSD":0.0202842,"contextWindow":1000000,"maxOutputTokens":128000,"thinkingTokens":5,"cacheCreationEphemeral5mInputTokens":3,"cacheCreationEphemeral1hInputTokens":1,"canonicalModel":"claude-opus-5-5","provider":"firstParty","costBasis":"list"}}"#,
    );

    let sj = ["-p", "--output-format", "stream-json", "--verbose"];
    let json = ["-p", "--output-format", "json"];
    let input = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let prompts = concat!(
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Say hello.\"}}\n",
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Say goodbye.\"}}\n",
    );
    // (case, argv, stdin, queued scripts, then each result's usage, its model usage and, with
    // stream-json, its model usage since the last result).
    type Expected<'a> = (&'a str, &'a str, Option<&'a str>);
    type Case<'a> = (
        &'a str,
        &'a [&'a str],
        &'a str,
        &'a [&'a str],
        Vec<Expected<'a>>,
    );
    let cases: [Case; 8] = [
        (
            "j10",
            &sj,
            "Say hello.\n",
            &["noblock", "second"],
            vec![(follow_up.0, follow_up.1, Some(follow_up.1))],
        ),
        (
            "j11",
            &json,
            "Say hello.\n",
            &["noblock", "second"],
            vec![(follow_up.0, follow_up.1, None)],
        ),
        (
            "j12",
            &sj,
            "Say hello.\n",
            &["noblock", "exceeding"],
            vec![(
                follow_up_exceeding.0,
                follow_up_exceeding.1,
                Some(follow_up_exceeding.1),
            )],
        ),
        (
            "j13",
            &json,
            "Say hello.\n",
            &["noblock", "exceeding"],
            vec![(follow_up_exceeding.0, follow_up_exceeding.1, None)],
        ),
        (
            "j14",
            &sj,
            "Say hello.\n",
            &["one-exceeding"],
            vec![(one.0, one.1, Some(one.1))],
        ),
        (
            "j15",
            &sj,
            "Say hello.\n",
            &["durations"],
            vec![(durations.0, durations.1, Some(durations.1))],
        ),
        (
            "j16",
            &input,
            prompts,
            &["first", "exceeding"],
            vec![
                (first_prompt.0, first_prompt.1, Some(first_prompt.1)),
                // The session's model usage: the first prompt's request and this one's, each
                // counted on its own.
                (
                    second_prompt_exceeding.0,
                    follow_up_exceeding.1,
                    Some(second_prompt_exceeding.1),
                ),
            ],
        ),
        (
            "j17",
            &input,
            prompts,
            &["first", "second"],
            vec![
                (first_prompt.0, first_prompt.1, Some(first_prompt.1)),
                (second_prompt.0, follow_up.1, Some(second_prompt.1)),
            ],
        ),
    ];
    for (case, argv, stdin, queued, expected) in cases {
        // Names the case in a failure's output.
        eprintln!("case {case}");
        let mut mock = vec!["--reply", "Follow-up reply.", "--target-model", MODEL];
        let paths: Vec<String> = queued
            .iter()
            .map(|name| format!("{{dir}}/{name}.sse"))
            .collect();
        for path in &paths {
            mock.extend(["--queue-events", path.as_str()]);
        }
        let run = Run::new(argv, stdin, &mock, &files);

        assert_eq!(run.stderr, "", "{case}");
        assert_eq!(run.code, Some(0), "{case}: {}", run.stdout);
        assert_eq!(run.requests.len(), queued.len(), "{case}");
        let records = run.records();
        let results: Vec<&Json> = records
            .iter()
            .filter(|record| record["type"].str() == "result")
            .collect();
        assert_eq!(results.len(), expected.len(), "{case}: {}", run.stdout);
        for (result, (usage, model_usage, since)) in results.into_iter().zip(expected) {
            let checks = [
                ("usage", Some(usage)),
                ("modelUsage", Some(model_usage)),
                ("model_usage_since_last_result", since),
            ];
            for (member, wanted) in checks {
                match wanted {
                    Some(wanted) => {
                        assert_like(&result[member], &Json::parse(wanted), member, "", &no_extra)
                    }
                    None => assert!(result.get(member).is_none(), "{case}: {member}"),
                }
            }
        }
    }
}

/// A Messages stream with `start` as message_start's usage, one text block holding `text` unless
/// it is empty, and `end` as the usage of message_delta, which ends the turn.
fn stream(start: &str, text: &str, end: &str) -> String {
    let block = match text {
        "" => String::new(),
        text => format!(
            "event: content_block_start\n\
             data: {{\"type\":\"content_block_start\",\"index\":0,\"content_block\":{{\"type\":\"text\",\"text\":\"\"}}}}\n\n\
             event: content_block_delta\n\
             data: {{\"type\":\"content_block_delta\",\"index\":0,\"delta\":{{\"type\":\"text_delta\",\"text\":\"{text}\"}}}}\n\n\
             event: content_block_stop\n\
             data: {{\"type\":\"content_block_stop\",\"index\":0}}\n\n"
        ),
    };
    format!(
        "event: message_start\n\
         data: {{\"type\":\"message_start\",\"message\":{{\"id\":\"msg_usage\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"{{{{model}}}}\",\"content\":[],\"stop_reason\":null,\"stop_sequence\":null,\"usage\":{start}}}}}\n\n\
         {block}\
         event: message_delta\n\
         data: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":\"end_turn\",\"stop_sequence\":null}},\"usage\":{end}}}\n\n\
         event: message_stop\n\
         data: {{\"type\":\"message_stop\"}}\n"
    )
}

/// A server that sends no request-id header, as the local Ollama server does: the assistant
/// records leave request_id out, so the thinking record's duration and display follow its
/// timestamp (chunk-8r26603b.js adds the key only for a request ID the response gave).
#[test]
fn assistant_records_leave_out_a_request_id_the_server_did_not_send() {
    let fixture = common::fixture("print/stream-json-thinking-and-tool.json");
    let variant = variant(&fixture, "thinking");
    let mock = [
        "--no-request-id",
        "--reply",
        "ok",
        "--target-model",
        MODEL,
        "--queue-events",
        "{dir}/thinking.sse",
    ];
    let run = Run::new(
        &variant["argv"].strings(),
        "",
        &mock,
        &[("thinking.sse", THINKING_SSE)],
    );

    assert_eq!(run.stderr, "");
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let records = run.records();
    assert_eq!(
        kinds(&records),
        [
            "system/init",
            "system/thinking_tokens",
            "assistant",
            "assistant",
            "result/success"
        ]
    );
    let base = [
        "type",
        "message",
        "parent_tool_use_id",
        "session_id",
        "uuid",
        "timestamp",
    ];
    assert_eq!(
        names(&records[2]),
        [&base[..], &["thinking_duration_ms", "thinking_display"][..]].concat()
    );
    assert_eq!(names(&records[3]), base);
    assert_eq!(run.requests.len(), 1);
}

/// Print mode's JSON writers escape what the comparator's do: U+007F to U+009F, U+2028, U+2029
/// and the format characters (Cf) as lowercase `\uXXXX`, an astral one as its surrogate pair,
/// in every stream-json record (here the assistant record and the result, with stream-json output
/// and with stream-json input) and in `--output-format json`'s result. Text output writes the reply
/// as it came (evidence f9391fa4-092d-4289-bc24-c02191e9f370, x-all-sj, x-all-json, x-all-text
/// and x-all-input; evidence 86ddc7f9-361b-4d5f-9466-1a56d1fa8512, a-escapes2, a-escapes2-input
/// and a-escapes-text).
#[test]
fn json_output_escapes_what_the_comparator_escapes() {
    let reply = "p2029[\u{2029}] nel[\u{85}] del[\u{7F}] bom[\u{FEFF}] zwsp[\u{200B}] \
                 shy[\u{AD}] c1[\u{9F}] tag[\u{E0001}] ctl[\u{1}] q[\"\\] \
                 kept[\u{A0}\u{2027}\u{202F}é✓\u{1F600}<>]";
    let escaped = "p2029[\\u2029] nel[\\u0085] del[\\u007f] bom[\\ufeff] zwsp[\\u200b] \
                   shy[\\u00ad] c1[\\u009f] tag[\\udb40\\udc01] ctl[\\u0001] q[\\\"\\\\] \
                   kept[\u{A0}\u{2027}\u{202F}é✓\u{1F600}<>]";
    let mock = [
        "--target-model",
        MODEL,
        "--respond",
        &format!("reply:{reply}"),
    ];
    let user = "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Say hello.\"}}\n";
    let input = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let streams = [
        Run::new(
            &[
                "-p",
                "Say hello.",
                "--output-format",
                "stream-json",
                "--verbose",
            ],
            "",
            &mock,
            &[],
        ),
        Run::new(&input, user, &mock, &[]),
    ];
    for run in &streams {
        assert_eq!(
            (run.stderr.as_str(), run.code),
            ("", Some(0)),
            "{}",
            run.stdout
        );
        let records = run.records();
        assert_eq!(
            kinds(&records),
            ["system/init", "assistant", "result/success"]
        );
        assert_eq!(
            records[1]["message"]["content"].array()[0]["text"].str(),
            reply
        );
        assert_eq!(records[2]["result"].str(), reply);
        let lines: Vec<&str> = run.stdout.lines().collect();
        assert!(
            lines[1].contains(&format!("\"text\":\"{escaped}\"")),
            "{}",
            lines[1]
        );
        assert!(
            lines[2].contains(&format!("\"result\":\"{escaped}\"")),
            "{}",
            lines[2]
        );
    }

    let json = Run::new(
        &["-p", "Say hello.", "--output-format", "json"],
        "",
        &mock,
        &[],
    );
    assert_eq!((json.stderr.as_str(), json.code), ("", Some(0)));
    assert!(
        json.stdout.contains(&format!("\"result\":\"{escaped}\"")),
        "{}",
        json.stdout
    );
    assert_eq!(Json::parse(json.stdout.trim_end())["result"].str(), reply);

    let text = Run::new(&["-p", "Say hello."], "", &mock, &[]);
    assert_eq!(
        (text.stdout, text.stderr, text.code),
        (format!("{reply}\n"), String::new(), Some(0))
    );
}

/// The type a line that is not JSON names is the first `"type"` member the comparator's pattern
/// finds there: whitespace allowed around the colon, then 1 to 40 word characters or '-' in
/// quotes; otherwise `unknown` (chunk-f1f52pf1.js; evidence
/// b3333d0e-73a6-4ba7-bec1-2b08caa6d01d, c-malformed-typed-spaced, c-malformed-empty-type,
/// c-malformed-type-with-space and c-malformed-type-41-chars).
#[test]
fn a_malformed_line_names_the_type_the_comparators_pattern_finds() {
    let fixture = common::fixture("print/stream-json-input.json");
    let (u40, u41) = ("u".repeat(40), "u".repeat(41));
    let cases = [
        (r#"{"type": "user", "message": "#.to_owned(), "user"),
        (r#"{"type":"","message":"#.to_owned(), "unknown"),
        (r#"{"type":"a b","message":"#.to_owned(), "unknown"),
        (format!(r#"{{"type":"{u41}","message":"#), "unknown"),
        (format!(r#"{{"type":"{u40}","message":"#), u40.as_str()),
        (
            "{\"type\":\"\",\"x\":{\"type\"\u{A0}:\t\"control-request\"".to_owned(),
            "control-request",
        ),
    ];
    for (line, kind) in &cases {
        let run = Run::new(
            &fixture["argv"].strings(),
            &format!("{line}\n"),
            &["--reply", "ok"],
            &[],
        );
        let length = line.encode_utf16().count();
        assert_eq!(
            run.stderr,
            format!(
                "Error parsing streaming input line (type={kind}, {length} chars): SyntaxError\n"
            ),
            "{line}"
        );
        assert_eq!(run.stdout, "", "{line}");
        assert_eq!(run.code, Some(1), "{line}");
        assert!(run.requests.is_empty(), "{line}: {:?}", run.requests);
    }
}

/// `-p --input-format stream-json --output-format stream-json --verbose` with two user records
/// (`print/stream-json-input.json`, variant two-user-records): two Turns one after the other, each
/// with its own init, assistant and result records under one session; the second request carries
/// the first exchange, and the second result counts the run's usage in modelUsage.
#[test]
fn stream_json_input_runs_two_user_records_one_after_the_other() {
    let fixture = common::fixture("print/stream-json-input.json");
    let variant = variant(&fixture, "two-user-records");
    let run = two_turns(&fixture, variant["stdinUtf8"].str());
    assert_body(
        &run.bodies()[1],
        &[
            ("user", "Say hello."),
            ("assistant", "Hello world."),
            ("user", "Say goodbye."),
        ],
    );
}

/// Five user records written at once, with blank lines between them: the first runs as its own
/// Turn, and the comparator joins the four queued behind it with LF, as written, into the prompt of
/// one more Turn. The run writes the records of the fixture's two-user-records variant (evidence
/// f9391fa4-092d-4289-bc24-c02191e9f370, q-five, q-multiline, q-padded and q-blank-between;
/// evidence 86ddc7f9-361b-4d5f-9466-1a56d1fa8512, b-three and b-four).
#[test]
fn stream_json_input_joins_the_records_queued_behind_the_first() {
    let fixture = common::fixture("print/stream-json-input.json");
    let user = |text: &str| {
        format!(
            "{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":{}}}}}\n",
            common::json::quote(text)
        )
    };
    let prompts = [
        "Say hello.",
        "Say goodbye.",
        "Line one.\nLine two.\n",
        "  Padded.  ",
        "\tLast.",
    ];
    let stdin = prompts.map(user).join("\n");
    let run = two_turns(&fixture, &stdin);
    assert_body(
        &run.bodies()[1],
        &[
            ("user", "Say hello."),
            ("assistant", "Hello world."),
            (
                "user",
                "Say goodbye.\nLine one.\nLine two.\n\n  Padded.  \n\tLast.",
            ),
        ],
    );
}

/// Runs `stdin` against the plan of `print/stream-json-input.json`'s two-user-records variant and
/// checks that it wrote that variant's records from two requests, the first with the first record
/// alone.
fn two_turns(fixture: &Json, stdin: &str) -> Run {
    let variant = variant(fixture, "two-user-records");
    let mut mock = vec!["--reply", "ok", "--target-model", MODEL];
    let plan = variant["providerPlan"].strings();
    mock.extend(plan.iter().map(String::as_str));
    let run = Run::new(&fixture["argv"].strings(), stdin, &mock, &[]);

    let expected = &variant["expected"];
    assert_eq!(run.stderr, expected["stderrUtf8"].str());
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    let records = run.records();
    let templates = expected["records"].array();
    assert_eq!(records.len(), templates.len(), "{}", run.stdout);
    let workspace = run.dirs.workspace.to_string_lossy().into_owned();
    // The init template is "as in print/stream-json-two-deltas.json".
    let two_deltas = common::fixture("print/stream-json-two-deltas.json");
    let init = &two_deltas["expected"]["records"].array()[0]["template"];
    for (record, template) in records.iter().zip(templates) {
        let template = match &template["template"] {
            Json::String(reference) if reference.contains("stream-json-two-deltas") => init,
            template => template,
        };
        assert_like(record, template, "", &workspace, &no_extra);
    }
    assert_one_session(&records);
    let bodies = run.bodies();
    assert_eq!(bodies.len(), 2);
    assert_body(&bodies[0], &[("user", "Say hello.")]);
    run.assert_entries();
    run
}

fn variant<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["variants"]
        .array()
        .iter()
        .find(|variant| variant["variant"].str() == name)
        .unwrap_or_else(|| panic!("no variant {name}"))
}

/// stdin closed with no record: exit 0 with nothing on stdout or stderr and no request.
#[test]
fn stream_json_input_without_records_answers_nothing() {
    let fixture = common::fixture("print/stream-json-input.json");
    let expected = &variant(&fixture, "no-record")["expected"];
    let run = Run::new(&fixture["argv"].strings(), "", &["--reply", "ok"], &[]);

    assert_eq!(run.stdout, expected["stdoutUtf8"].str());
    assert_eq!(run.stderr, expected["stderrUtf8"].str());
    assert_eq!(run.code, Some(0));
    assert!(run.requests.is_empty(), "{:?}", run.requests);
}

/// A line that is not JSON, alone or after a valid record in the same read: one stderr line that
/// names it, exit 1, nothing on stdout and no request.
#[test]
fn stream_json_input_with_a_malformed_line_sends_nothing() {
    let fixture = common::fixture("print/stream-json-input.json");
    for name in ["malformed-line", "user-record-then-malformed-line"] {
        let variant = variant(&fixture, name);
        let expected = &variant["expected"];
        let run = Run::new(
            &fixture["argv"].strings(),
            variant["stdinUtf8"].str(),
            &["--reply", "ok"],
            &[],
        );

        assert_eq!(run.stdout, expected["stdoutUtf8"].str(), "{name}");
        assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code, Some(1), "{name}");
        assert!(run.requests.is_empty(), "{name}: {:?}", run.requests);
    }
}

/// A stream cut after `message_start` (event 1) or after the first text delta (event 3), by a
/// reset or an orderly close, ends the Turn once and is not re-sent (ADR 0009's deliberate
/// difference): text output prints the comparator's terminal message on stdout with exit 1;
/// stream-json writes init, the synthetic assistant record and the error result of
/// `print/connection-reset-after-response-start.json`, with the one attempt's usage.
#[test]
fn a_stream_cut_after_its_response_started_ends_the_turn_once() {
    let fixture = common::fixture("print/connection-reset-after-response-start.json");
    let templates = variant(&fixture, "reset-after-text-delta-on-every-attempt-sj")["expected"]
        ["records"]
        .array();
    let (synthetic, result) = (&templates[11]["template"], &templates[12]["template"]);
    // The one attempt's message_start usage, where the comparator adds eleven.
    let usage = |path: &str| {
        let count = |value: f64| Some(Json::Number(value));
        match path.rsplit('.').next() {
            Some("input_tokens" | "inputTokens") if !path.contains("details") => count(12.0),
            Some("output_tokens" | "outputTokens") => count(1.0),
            _ => None,
        }
    };
    for plan in ["reset:1", "drop:1", "reset:3", "drop:3"] {
        let mock = ["--tick-ms", "50", "--respond", plan];
        let text = Run::new(&["-p"], "Say hello.\n", &mock, &[]);
        assert_eq!(text.stdout, format!("{DROPPED}\n"), "{plan}");
        assert_eq!(text.stderr, "", "{plan}");
        assert_eq!(text.code, Some(1), "{plan}");
        assert_eq!(text.requests.len(), 1, "{plan}: re-sent");

        let argv = ["-p", "--output-format", "stream-json", "--verbose"];
        let run = Run::new(&argv, "Say hello.\n", &mock, &[]);
        assert_eq!(run.stderr, "", "{plan}");
        assert_eq!(run.code, Some(1), "{plan}");
        assert_eq!(run.requests.len(), 1, "{plan}: re-sent");
        let records = run.records();
        assert_eq!(
            kinds(&records),
            ["system/init", "assistant", "result/success"],
            "{plan}"
        );
        assert_one_session(&records);
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();
        assert_like(&records[1], synthetic, "", &workspace, &no_extra);
        assert_like(&records[2], result, "", &workspace, &usage);
    }
}

/// A stream that ends after message_delta has given its stop reason, before message_stop, holds a
/// complete reply on the comparator, whether the body ends in order or the connection is closed
/// (FIN) or reset (RST) in place of message_stop: the Turn succeeds after one request with the
/// records of a complete stream (`print/stream-json-two-deltas.json`), and text output prints the
/// reply (evidence 368d52d8-24fd-4111-8492-bf7eb6905ff7, r-end, r-drop6 and r-reset6 with these
/// mock arguments; evidence 2d901d77-efe7-4fc8-a19a-2acb8b65c325, n-nostop-then-reply,
/// p-drop5-then-reply and p-reset5-then-reply).
#[test]
fn a_stream_that_ends_after_its_stop_reason_completes_the_turn() {
    let fixture = common::fixture("print/stream-json-two-deltas.json");
    let templates = fixture["expected"]["records"].array();
    let endings: [(&str, &[&str]); 3] = [
        (
            "an orderly end",
            &["--queue-events", "{dir}/no-message-stop.sse"],
        ),
        ("a close", &["--respond", "drop:6"]),
        ("a reset", &["--respond", "reset:6"]),
    ];
    let files = [("no-message-stop.sse", NO_MESSAGE_STOP_SSE)];
    for (ending, plan) in endings {
        let mut mock = vec![
            "--reply",
            "Hello world.",
            "--target-model",
            MODEL,
            "--tick-ms",
            "50",
        ];
        mock.extend(plan);
        let text = Run::new(&["-p"], "Say hello.\n", &mock, &files);
        assert_eq!(text.stdout, "Hello world.\n", "{ending}");
        assert_eq!(text.stderr, "", "{ending}");
        assert_eq!(text.code, Some(0), "{ending}");
        assert_eq!(text.requests.len(), 1, "{ending}: re-sent");

        let run = Run::new(&fixture["argv"].strings(), "", &mock, &files);
        assert_eq!(run.stderr, "", "{ending}");
        assert_eq!(run.code, Some(0), "{ending}: {}", run.stdout);
        let records = run.records();
        assert_eq!(records.len(), templates.len(), "{ending}: {}", run.stdout);
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();
        for (record, template) in records.iter().zip(templates) {
            assert_like(record, &template["template"], "", &workspace, &no_extra);
        }
        assert_one_session(&records);
        assert_eq!(run.requests.len(), 1, "{ending}: re-sent");
        assert_body(&run.bodies()[0], &[("user", "Say hello.")]);
        run.assert_entries();
    }
}

/// The mock's own stream for "Hello world." without its last event, message_stop.
const NO_MESSAGE_STOP_SSE: &str = "event: message_start
data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_mock_000001\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"{{model}}\",\"content\":[],\"stop_reason\":null,\"stop_sequence\":null,\"usage\":{\"input_tokens\":12,\"cache_creation_input_tokens\":0,\"cache_read_input_tokens\":0,\"output_tokens\":1}}}

event: content_block_start
data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello \"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"world.\"}}

event: content_block_stop
data: {\"type\":\"content_block_stop\",\"index\":0}

event: message_delta
data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":5}}
";

/// The live lane (ADR 0017): stream-json output from the local Ollama server's `/v1/messages`.
/// The reply, its usage and the timings are the server's and are not compared.
#[test]
#[ignore = "live lane: needs the local Ollama server at 127.0.0.1:11434 with qwen3:0.6b"]
fn stream_json_against_the_local_ollama_server() {
    let records = live(
        &["-p", "--output-format", "stream-json", "--verbose"],
        "Reply with one line.\n",
    );
    assert_live_turns(&records, 1);
}

/// Each of `turns` Turns in `records`: system/init naming the Model as sent, at least one
/// assistant record holding one text block and no request_id (the server sends no request-id
/// header), and a successful result with a reply, completed, counting the results before it.
fn assert_live_turns(records: &[Json], turns: usize) {
    let mut rest = records;
    for turn in 0..turns {
        let end = rest
            .iter()
            .position(|record| record["type"].str() == "result")
            .unwrap_or_else(|| panic!("no result for Turn {turn}: {:?}", kinds(rest)));
        assert_eq!(kinds(&rest[..1]), ["system/init"], "Turn {turn}");
        assert_eq!(rest[0]["model"].str(), LIVE_MODEL);
        let assistants = &rest[1..end];
        assert!(!assistants.is_empty(), "Turn {turn}: {:?}", kinds(rest));
        for record in assistants {
            assert_eq!(record["type"].str(), "assistant", "{record:?}");
            let content = record["message"]["content"].array();
            assert_eq!(content.len(), 1, "{record:?}");
            assert_eq!(content[0]["type"].str(), "text", "{record:?}");
            assert!(record.get("request_id").is_none(), "{record:?}");
        }
        let result = &rest[end];
        assert_eq!(kinds(&rest[end..=end]), ["result/success"]);
        assert!(!result["is_error"].bool());
        assert_eq!(result["terminal_reason"].str(), "completed");
        assert!(!result["result"].str().trim().is_empty(), "an empty reply");
        assert_eq!(result["result_index"].integer(), turn as i64);
        rest = &rest[end + 1..];
    }
    assert!(rest.is_empty(), "{:?}", kinds(rest));
    assert_one_session(records);
}

/// The live lane with two user records: two Turns, the second result counting one before it.
#[test]
#[ignore = "live lane: needs the local Ollama server at 127.0.0.1:11434 with qwen3:0.6b"]
fn stream_json_input_against_the_local_ollama_server() {
    let user = |text: &str| {
        format!("{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}}}\n")
    };
    let stdin = user("Reply with one line.") + &user("Reply with another line.");
    let argv = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let records = live(&argv, &stdin);
    assert_live_turns(&records, 2);
}

/// The Model the live lane names.
const LIVE_MODEL: &str = "qwen3:0.6b";
/// The live lane's key, which the server accepts whatever it is; distinctive, so that its absence
/// from the output can be checked.
const LIVE_KEY: &str = "ryuzi-live-lane-dummy-key-5f0c2a";

/// Runs `argv` with `stdin` against the local Ollama server and returns its records after
/// checking for an empty stderr, exit 0 and no key in the output.
fn live(argv: &[&str], stdin: &str) -> Vec<Json> {
    let dirs = FreshDirs::new();
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", LIVE_KEY)
        .env("ANTHROPIC_BASE_URL", "http://127.0.0.1:11434")
        .env("ANTHROPIC_MODEL", LIVE_MODEL)
        .env("NO_PROXY", "127.0.0.1,localhost");
    let output = feed(&mut command, stdin);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert!(!stdout.contains(LIVE_KEY), "the key on stdout");
    records(&stdout)
}
