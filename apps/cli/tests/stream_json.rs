//! Print mode's stream-json formats (ADR 0028): `--output-format stream-json` with the
//! `--verbose` it requires, `--input-format stream-json` with user records, and a stream cut after
//! its response started (ADR 0009); and print mode's retries before response content, in text and
//! stream-json (ADR 0009, ADR 0040). They are checked against print fixtures with the
//! packaged binary and `tools/mock-provider` (seams S1 and S3). The live lane runs through
//! OpenCode Free (S6, ADR 0080).

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::json::{quote, Json};
use common::mock::MockProvider;
use common::FreshDirs;

#[test]
fn tool_search_stream_json() {
    let run = Run::new(
        &[
            "-p",
            "find tools",
            "--output-format",
            "stream-json",
            "--verbose",
        ],
        "",
        &["--queue-events", "{dir}/select.sse"],
        &[("select.sse", &common::select_all())],
    );
    common::check_discovery(&run.requests);
}

/// The dummy key the adapter is given.
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
/// The Model the fixtures' requests name, given through `ANTHROPIC_MODEL` (ADR 0020).
const MODEL: &str = "claude-opus-5-5";
/// The terminal message of a stream cut after its response started.
const DROPPED: &str = "API Error: Connection dropped (ECONNRESET). Check the gateway set in \
                       ANTHROPIC_BASE_URL, then try again.";

/// One finished run: its streams, exit status, the requests the mock received, everything it
/// logged, its port and the run's directories.
struct Run {
    stdout: String,
    stderr: String,
    code: Option<i32>,
    requests: Vec<Json>,
    log: Vec<Json>,
    port: u16,
    dirs: FreshDirs,
}

impl Run {
    /// Runs `argv` with `stdin` written at once and closed, against the mock started with `mock`
    /// (`{dir}` stands for the harness directory, where each of `files` is written first).
    fn new<S: AsRef<str>>(argv: &[S], stdin: &str, mock: &[&str], files: &[(&str, &str)]) -> Run {
        Self::launch(argv, stdin, mock, files, Key::Dummy, &[], &|_| {})
    }

    /// As [`Run::new`], with the profile's user settings file holding `settings` first.
    fn with_settings<S: AsRef<str>>(
        argv: &[S],
        mock: &[&str],
        files: &[(&str, &str)],
        settings: &str,
    ) -> Run {
        Self::launch(argv, "", mock, files, Key::Dummy, &[], &|dirs| {
            fs::write(dirs.dir("config").join("settings.json"), settings).unwrap();
        })
    }

    fn openai(argv: &[&str], stdin: &str, mock: &[&str], key: &str) -> Run {
        Self::launch(argv, stdin, mock, &[], Key::OpenAi(key), &[], &|_| {})
    }

    /// Runs as [`Run::new`] with stdin closed at once, the variables `env` added, and `prepare`
    /// called on the run's directories before the launch.
    fn prepared<S: AsRef<str>>(
        argv: &[S],
        mock: &[&str],
        files: &[(&str, &str)],
        env: &[(&str, &str)],
        prepare: &dyn Fn(&FreshDirs),
    ) -> Run {
        Self::launch(argv, "", mock, files, Key::Dummy, env, prepare)
    }

    fn launch<S: AsRef<str>>(
        argv: &[S],
        stdin: &str,
        mock: &[&str],
        files: &[(&str, &str)],
        key: Key,
        env: &[(&str, &str)],
        prepare: &dyn Fn(&FreshDirs),
    ) -> Run {
        let dirs = FreshDirs::new();
        prepare(&dirs);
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
        command.envs(env.iter().copied());
        match key {
            Key::Dummy => {}
            Key::Missing => {
                command.env_remove("ANTHROPIC_API_KEY");
            }
            Key::OpenAi(key) => {
                command
                    .env("OPENAI_API_KEY", key)
                    .env("OPENAI_BASE_URL", provider.openai_base_url())
                    .env("ANTHROPIC_MODEL", format!("openai::{OPENAI_MODEL}"));
            }
        }
        let output = feed(&mut command, stdin);
        let port = provider.port();
        let log = provider.finish_log();
        Run {
            stdout: String::from_utf8(output.stdout).expect("UTF-8 stdout"),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            code: output.status.code(),
            requests: log
                .iter()
                .filter(|record| record["type"].str() == "request")
                .cloned()
                .collect(),
            log,
            port,
            dirs,
        }
    }

    /// The stdout records, after checking their framing.
    fn records(&self) -> Vec<Json> {
        records(&self.stdout)
    }

    /// The workspace's path, as system/init reports it.
    fn workspace(&self) -> String {
        self.dirs.workspace.to_string_lossy().into_owned()
    }

    /// The request bodies, in order.
    fn bodies(&self) -> Vec<Json> {
        self.requests
            .iter()
            .map(|request| Json::parse(request["bodyUtf8"].str()))
            .collect()
    }

    /// Workspace, home and app data stay empty, and the profile holds only the run's Session
    /// journal; the temporary directory holds `ryuzi/`.
    fn assert_entries(&self) {
        assert_eq!(self.dirs.entries("temp"), ["ryuzi/"], "temporary directory");
        for name in ["workspace", "home", "config", "local", "roaming"] {
            let entries = self.dirs.entries_but_journal(name);
            assert!(entries.is_empty(), "{name}: {entries:?}");
        }
    }
}

/// The key a run is given: the dummy key, none, or an OpenAI key with the OpenAI Model.
#[derive(Clone, Copy)]
enum Key<'a> {
    Dummy,
    Missing,
    OpenAi(&'a str),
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
    if stdin.is_empty() {
        // Give the child EOF from the start, even when the test thread cannot
        // run again before the CLI's three-second stdin deadline.
        let (reader, writer) = std::io::pipe().unwrap();
        drop(writer);
        return command
            .stdin(reader)
            .output()
            .expect("run the packaged binary with an empty pipe");
    }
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
                // Built-in inventory for system/init, deferred tools included.
                "{builtInInventory}" if path == "tools" => {
                    let tools = [
                        "Agent",
                        "Bash",
                        "CronCreate",
                        "CronDelete",
                        "CronList",
                        "Edit",
                        "EnterWorktree",
                        "ExitWorktree",
                        "Glob",
                        "Grep",
                        "ListAgents",
                        "Monitor",
                        "NotebookEdit",
                        "Read",
                        "ScheduleWakeup",
                        "SendMessage",
                        "Skill",
                        "TaskStop",
                        "ToolSearch",
                        "WebFetch",
                        "WebSearch",
                        "Workflow",
                        "Write",
                    ]
                    .map(|name| Json::String(name.to_owned()));
                    assert_eq!(actual, &Json::Array(tools.to_vec()), "{path}")
                }
                // The bundled deep-research workflow and /loop
                // (fixtures/background/loop-print.json), the workflow listed as a skill too.
                "{builtInInventory}" if path == "slash_commands" => {
                    assert_eq!(actual.strings(), ["deep-research", "loop"], "{path}")
                }
                "{builtInInventory}" if path == "skills" => {
                    assert_eq!(actual.strings(), ["deep-research"], "{path}")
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

#[test]
fn written_at_requires_both_time_separators() {
    assert!(is_iso_time("2026-12-20T01:02:03.456Z"));
    assert!(!is_iso_time("2026-12-20T01-02:03.456Z"));
    assert!(!is_iso_time("2026-12-20T01:02-03.456Z"));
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
        && text.as_bytes()[13] == b':'
        && text.as_bytes()[16] == b':'
        && &text[19..20] == "."
        && text.ends_with('Z')
}

/// The request's body: the Model ID unchanged, then the messages, the system field, the
/// tools offered, the output limit, thinking off, the effort and a stream, in that order
/// (the recorded `bodyKeysInOrder` of fixtures/print/json-result.json); `texts` are the
/// conversation's roles and first texts, without Ryuzi's context.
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
            "output_config",
            "stream"
        ]
    );
    assert_eq!(body["model"].str(), MODEL);
    assert_eq!(body["thinking"]["type"].str(), "disabled");
    assert!(body["stream"].bool());
    // The Model's default effort, as the comparator sends it with no --effort
    // (print/effort-levels.json, the case with an empty argvSuffix).
    assert_eq!(body["output_config"]["effort"].str(), "medium");
    let messages: Vec<(&str, &str)> = conversation(body)
        .into_iter()
        .map(|(role, texts)| (role, texts[0]))
        .collect();
    assert_eq!(messages, texts);
}

/// How Ryuzi's attribution reminder starts: the context block that opens the first prompt's
/// message in a workspace without instruction files or a repository (ADR 0044).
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
    let mock = ["--target-model", MODEL, "--respond", "reply:Hello world."];
    let run = Run::new(&fixture["argv"].strings(), "", &mock, &[]);
    assert_two_deltas(&run, &fixture["expected"]);
    run.assert_entries();
}

fn assert_two_deltas(run: &Run, expected: &Json) {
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
}

fn stream_orders<'a>(options: &[&'a str]) -> [Vec<&'a str>; 2] {
    let format = &["--output-format", "stream-json", "--verbose"][..];
    [[options, format].concat(), [format, options].concat()]
}

#[test]
fn stream_json_print_options_in_either_order() {
    let fixture = common::fixture("print/stream-json-two-deltas.json");
    let mock = ["--target-model", MODEL, "--respond", "reply:Hello world."];
    let prompt = fixture["argv"].array()[1].str();
    let input = common::fixture("print/stream-json-input.json");
    let user = variant(&input, "two-user-records")["stdinUtf8"]
        .str()
        .lines()
        .next()
        .unwrap();
    for (flag, format, stdin) in [("--print", "text", prompt), ("-p", "stream-json", user)] {
        for args in stream_orders(&[flag, "--input-format", format, "--no-session-persistence"]) {
            let run = Run::new(&args, stdin, &mock, &[]);
            assert_two_deltas(&run, &fixture["expected"]);
            assert!(run.dirs.entries("config").is_empty(), "{args:?}");
        }
    }
    let args = [
        "--verbose",
        prompt,
        "--print",
        "--output-format",
        "stream-json",
    ];
    assert_two_deltas(&Run::new(&args, "", &mock, &[]), &fixture["expected"]);
    let repeated = [
        "-p",
        "--verbose",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    assert_two_deltas(
        &Run::new(&repeated, prompt, &mock, &[]),
        &fixture["expected"],
    );
    for args in [&["--print", "--print"][..], &["--print", "-p"]] {
        let run = Run::new(args, prompt, &mock, &[]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(run.stdout, "Hello world.\n");
    }
    let json = ["--print", "--output-format", "json"];
    let run = Run::new(&json, prompt, &mock, &[]);
    assert_eq!(Json::parse(&run.stdout)["result"].str(), "Hello world.");
}

/// Keep the writer open without sending any bytes. A startup refusal must not wait for EOF.
fn refused_before_stdin(command: &mut Command) {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("Session refusal waited for input");
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(child.wait().unwrap().code(), Some(1));
}

#[test]
fn stream_json_print_missing_resume() {
    let fixture = common::fixture("print/session-open-refusals.json");
    for case in fixture["cases"].array() {
        if !case["name"].str().starts_with("miss-") {
            continue;
        }
        let argv = case["argv"].strings();
        let expected = &case["expect"];
        if case["name"].str() == "miss-empty" {
            let dirs = FreshDirs::new();
            let mock = MockProvider::start(dirs.harness(), "unexpected");
            let args: Vec<_> = argv.iter().map(String::as_str).collect();
            refused_before_stdin(command(&dirs, &args).env("ANTHROPIC_BASE_URL", mock.base_url()));
            assert!(mock.finish().is_empty());
        }
        for stdin in [case["stdinUtf8"].str(), "invalid\n"] {
            let run = Run::new(&argv, stdin, &["--reply", "unexpected"], &[]);
            assert_eq!(run.code, Some(1), "{argv:?}");
            assert_eq!(run.stderr, expected["stderrUtf8"].str());
            assert!(run.requests.is_empty());
            if expected.get("stdoutRecords").is_some() {
                let lines = run.records();
                assert_eq!(lines.len(), 1);
                assert_like(&lines[0], &fixture["startupResult"], "", "", &no_extra);
            } else {
                assert!(run.stdout.is_empty());
            }
        }
    }
}

#[test]
fn stream_json_print_taken_id() {
    let fixture = common::fixture("print/session-open-refusals.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|c| c["name"].str() == "taken-empty")
        .unwrap();
    let dirs = FreshDirs::new();
    let mock = MockProvider::start(dirs.harness(), "DONE");
    let launch = |args: &[&str], stdin| {
        feed(
            command(&dirs, args).env("ANTHROPIC_BASE_URL", mock.base_url()),
            stdin,
        )
    };
    let setup = case["setup"]["argv"]
        .array()
        .iter()
        .map(Json::str)
        .collect::<Vec<_>>();
    assert!(launch(&setup, "").status.success());
    refused_before_stdin(command(&dirs, &setup).env("ANTHROPIC_BASE_URL", mock.base_url()));
    for format in [
        &[][..],
        &["--output-format", "json"],
        &["--output-format", "stream-json", "--verbose"],
        &[
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ],
    ] {
        let args = [&["-p", "--session-id", setup[3]][..], format].concat();
        for stdin in [
            "",
            "invalid\n",
            "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"there\"}}\n",
        ] {
            let result = launch(&args, stdin);
            assert_eq!(result.status.code(), Some(1), "{args:?}");
            assert_eq!(result.stderr, case["expect"]["stderrUtf8"].str().as_bytes());
            assert!(result.stdout.is_empty());
        }
    }
    assert_eq!(mock.finish().len(), 1);
}

#[test]
fn stream_json_print_resume_with_and_without_records() {
    let fixture = common::fixture("print/session-open-refusals.json");
    for case in fixture["cases"].array() {
        if !case["name"].str().starts_with("resume-") {
            continue;
        }
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "DONE");
        let launch = |args: &[String], input| {
            let args: Vec<_> = args.iter().map(String::as_str).collect();
            let output = feed(
                command(&dirs, &args).env("ANTHROPIC_BASE_URL", mock.base_url()),
                input,
            );
            assert!(output.status.success(), "{output:?}");
            assert!(output.stderr.is_empty());
            String::from_utf8(output.stdout).unwrap()
        };
        let setup = Json::parse(&launch(&case["setup"]["argv"].strings(), ""));
        let id = setup["session_id"].str();
        let args: Vec<_> = case["argv"]
            .strings()
            .iter()
            .map(|s| s.replace("{sessionId}", id))
            .collect();
        let stdout = launch(&args, case["stdinUtf8"].str());
        let requests = mock.finish();
        let expect = &case["expect"];
        assert_eq!(
            requests.len() as i64,
            1 + expect["providerRequests"].integer()
        );
        if let Some(history) = expect.get("requestHistory") {
            let lines = records(&stdout);
            assert_eq!(kinds(&lines), expect["stdoutRecords"].strings());
            assert_one_session(&lines);
            assert_eq!(lines[0]["session_id"].str(), id);
            let body = Json::parse(requests[1]["bodyUtf8"].str());
            let texts: Vec<_> = conversation(&body)
                .into_iter()
                .flat_map(|(_, texts)| texts)
                .collect();
            assert_eq!(texts, history.strings());
        } else {
            assert!(stdout.is_empty());
        }
    }
}

#[test]
fn stream_json_print_piped_records_override_argument() {
    let fixture = common::fixture("print/session-open-refusals.json");
    for case in fixture["cases"].array() {
        if !matches!(case["name"].str(), "both-pipe" | "both-empty") {
            continue;
        }
        let run = Run::new(
            &case["argv"].strings(),
            case["stdinUtf8"].str(),
            &["--reply", "DONE"],
            &[],
        );
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert!(run.stderr.is_empty());
        let expect = &case["expect"];
        assert_eq!(
            run.requests.len() as i64,
            expect["providerRequests"].integer()
        );
        if let Some(prompt) = expect.get("requestPrompt") {
            assert_eq!(
                conversation(&run.bodies()[0]),
                [("user", vec![prompt.str()])]
            );
            assert_eq!(kinds(&run.records()), expect["stdoutRecords"].strings());
        } else {
            assert!(run.stdout.is_empty());
        }
    }
}

#[cfg(windows)]
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn stream_json_print_terminal_argument() {
    use common::shell::{wait_exit, Probe};
    let fixture = common::fixture("print/session-open-refusals.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|c| c["name"].str() == "both-tty")
        .unwrap();
    let probe = Probe::new();
    let mock = MockProvider::start(&probe.dir("mock"), "DONE");
    let capture = probe.launch_with(
        &case["argv"]
            .array()
            .iter()
            .map(Json::str)
            .collect::<Vec<_>>(),
        &probe.dir("ws"),
        (120, 40),
        &[wait_exit("exit")],
        &[
            ("ANTHROPIC_API_KEY", DUMMY_KEY.into()),
            ("ANTHROPIC_MODEL", MODEL.into()),
            ("ANTHROPIC_BASE_URL", mock.base_url()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 1);
    let body = Json::parse(requests[0]["bodyUtf8"].str());
    assert_eq!(conversation(&body), [("user", vec!["hi"])]);
    assert!(capture.transcript().join("").contains(r#""result":"DONE""#));
}

#[test]
fn stream_json_print_long_output() {
    let fixture = common::fixture("print/long-output-without-persistence.json");
    for case in fixture["cases"].array() {
        let tool = &case["toolUse"];
        let script = common::mock::tool_use_script(
            "msg_count",
            tool["id"].str(),
            "Bash",
            &tool["input"].to_text(),
        );
        let run = Run::new(
            &case["argv"].strings(),
            "",
            &["--queue-events", "{dir}/count.sse", "--reply", "DONE"],
            &[("count.sse", &script)],
        );
        let expect = &case["expect"];
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(run.stdout, expect["stdoutUtf8"].str());
        assert_eq!(run.stderr, "");
        assert_eq!(run.requests.len(), 2);
        let bodies = run.bodies();
        let result = &bodies[1]["messages"].array().last().unwrap()["content"][0];
        let content = result["content"].str();
        let path = content
            .lines()
            .nth(1)
            .and_then(|line| line.split_once("saved to: "))
            .unwrap_or_else(|| panic!("missing saved output: {content:.300}"))
            .1;
        let saved = std::path::Path::new(path);
        let projects = run.dirs.dir("config").join("projects");
        let parts: Vec<_> = saved.strip_prefix(&projects).unwrap().iter().collect();
        assert_eq!(parts.len(), 4);
        assert!(is_uuid_v4(parts[1].to_str().unwrap()));
        assert_eq!(parts[2], "tool-results");
        let output: String = (1..=40000).map(|i| format!("{i}\n")).collect();
        let template = &expect["secondRequestToolResult"];
        assert_eq!(result["tool_use_id"], template["tool_use_id"]);
        assert!(!result["is_error"].bool());
        let expected = template["content"]
            .str()
            .replace(
                r"{profile}\projects\{projectKey}\{sessionId}\tool-results\{id9}.txt",
                path,
            )
            .replace("{previewLines}", &output[..2000]);
        assert_eq!(content, expected);
        if case["name"].str() == "long-keep" {
            assert_eq!(fs::read_to_string(saved).unwrap(), output);
            assert!(saved
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .with_extension("jsonl")
                .exists());
        } else {
            assert!(!projects.exists(), "{:?}", run.dirs.entries("config"));
        }
    }
}

#[test]
fn stream_json_print_refusal_after_long_output() {
    let script = common::mock::tool_use_script(
        "msg_count",
        "toolu_count",
        "Bash",
        r#"{"command":"seq 1 40000"}"#,
    );
    let opts = [
        "-p",
        "--input-format",
        "stream-json",
        "--no-session-persistence",
        "--allowedTools",
        "Bash",
    ];
    let run = Run::new(
        &stream_orders(&opts)[0],
        r#"{"type":"user","message":{"role":"user","content":"count"}}"#,
        &[
            "--queue-events",
            "{dir}/count.sse",
            "--respond",
            "reply",
            "--respond",
            "status:400",
        ],
        &[("count.sse", &script)],
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert_eq!(run.requests.len(), 2);
    let lines = run.records();
    let bodies = run.bodies();
    let result = &bodies[1]["messages"].array().last().unwrap()["content"][0];
    let saved = result["content"].str();
    assert!(saved.starts_with("<persisted-output>"));
    assert!(saved.contains(lines[0]["session_id"].str()));
    assert_eq!(lines.last().unwrap()["api_error_status"].integer(), 400);
    assert!(!run.dirs.dir("config").join("projects").exists());
}

#[test]
fn stream_json_print_transient_resume_preserves_existing_files() {
    let dirs = FreshDirs::new();
    let id = "ba321abc-1aaa-4123-8812-acdef0000000";
    let script = common::mock::tool_use_script(
        "msg_count",
        "toolu_count",
        "Bash",
        r#"{"command":"seq 1 40000"}"#,
    );
    let file = dirs.harness().join("count.sse");
    fs::write(&file, script).unwrap();
    let seed = dirs.harness().join("seed.sse");
    fs::write(&seed, common::mock::text_script("msg_seed", "ok")).unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--queue-events",
            seed.to_str().unwrap(),
            "--queue-events",
            file.to_str().unwrap(),
        ],
    );
    let launch = |args: &[&str], input| {
        feed(
            command(&dirs, args).env("ANTHROPIC_BASE_URL", mock.base_url()),
            input,
        )
    };
    let first = launch(&["-p", "save", "--session-id", id], "");
    assert!(first.status.success(), "{first:?}");
    let projects = dirs.dir("config").join("projects");
    let project = fs::read_dir(projects)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let results = project.join(id).join("tool-results");
    fs::create_dir_all(&results).unwrap();
    let saved = results.join("existing.txt");
    fs::write(&saved, "keep").unwrap();
    let journal = project.join(format!("{id}.jsonl"));
    let history = fs::read(&journal).unwrap();
    let before = dirs.entries("config");
    let opts = [
        "-p",
        "--resume",
        id,
        "--no-session-persistence",
        "--max-turns",
        "1",
        "--allowedTools",
        "Bash",
    ];
    let next = launch(&stream_orders(&opts)[0], "again");
    assert_eq!(next.status.code(), Some(1), "{next:?}");
    let lines = String::from_utf8(next.stdout).unwrap();
    assert!(lines.contains("<persisted-output>"), "{lines}");
    assert!(lines.contains("error_max_turns"));
    assert_eq!(dirs.entries("config"), before);
    assert_eq!(fs::read(&saved).unwrap(), b"keep");
    assert_eq!(fs::read(journal).unwrap(), history);
    mock.finish();
}

#[test]
fn stream_json_print_repeated_output_and_fork_destination() {
    let source = "ba321abc-1aaa-4123-8812-acdef0000000";
    let target = "ba321abc-1aaa-4123-8812-acdef0000001";
    for order in 0..2 {
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "ok");
        let launch = |args: &[&str], id| {
            let argv = &stream_orders(args)[order];
            let output = feed(
                command(&dirs, argv).env("ANTHROPIC_BASE_URL", mock.base_url()),
                "",
            );
            assert!(output.status.success(), "{output:?}");
            let lines = records(std::str::from_utf8(&output.stdout).unwrap());
            assert_eq!(
                kinds(&lines),
                ["system/init", "assistant", "result/success"]
            );
            assert_one_session(&lines);
            assert_eq!(lines[0]["session_id"].str(), id);
        };
        launch(
            &[
                "-p",
                "first",
                "--output-format",
                "stream-json",
                "--session-id",
                source,
            ],
            source,
        );
        launch(
            &[
                "-p",
                "fork",
                "--resume",
                source,
                "--fork-session",
                "--session-id",
                target,
            ],
            target,
        );
        let requests = mock.finish();
        assert_eq!(requests.len(), 2);
        assert_body(
            &Json::parse(requests[1]["bodyUtf8"].str()),
            &[("user", "first"), ("assistant", "ok"), ("user", "fork")],
        );
    }
}

#[test]
fn stream_json_print_named_account() {
    let dirs = FreshDirs::new();
    #[cfg(target_os = "macos")]
    let _keychain =
        ryuzi_engine::adapters::output::credentials::tests::TestKeychain::new(dirs.harness());
    let mock = MockProvider::start(dirs.harness(), "ok");
    for (name, key) in [("primary", "dummy-primary"), ("second", "dummy-second")] {
        let mut login = command(&dirs, &["auth", "login", "anthropic", "--account", name]);
        login
            .env_remove("ANTHROPIC_API_KEY")
            .env("ANTHROPIC_BASE_URL", mock.base_url());
        let output = feed(&mut login, key);
        if !cfg!(any(windows, target_os = "macos")) {
            assert!(!output.status.success());
            assert_eq!(
                String::from_utf8_lossy(&output.stderr).trim(),
                "DPAPI is available only on Windows"
            );
            return;
        }
        assert!(output.status.success(), "{output:?}");
    }
    for args in stream_orders(&["-p", "hi", "--account", "second"]) {
        let output = feed(
            command(&dirs, &args).env("ANTHROPIC_BASE_URL", mock.base_url()),
            "",
        );
        assert!(output.status.success(), "{output:?}");
        let lines = records(std::str::from_utf8(&output.stdout).unwrap());
        assert_eq!(lines[0]["apiKeySource"].str(), "saved");
        assert_eq!(lines.last().unwrap()["result"].str(), "ok");
    }
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    for request in requests {
        assert!(request["headers"]
            .array()
            .iter()
            .any(|h| h[0].str().eq_ignore_ascii_case("x-api-key") && h[1].str() == "dummy-second"));
    }
}

#[test]
fn stream_json_print_permission_decisions() {
    let write = common::mock::tool_use_script(
        "msg_write",
        "toolu_write",
        "Write",
        r#"{"file_path":"note.txt","content":"ok"}"#,
    );
    for (options, denied) in [
        (&["-p", "hi", "--permission-mode", "plan"][..], true),
        (&["-p", "hi", "--dangerously-skip-permissions"], false),
    ] {
        for args in stream_orders(options) {
            let run = Run::new(
                &args,
                "",
                &["--queue-events", "{dir}/write.sse"],
                &[("write.sse", &write)],
            );
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            let lines = run.records();
            let denials = lines.last().unwrap()["permission_denials"].array();
            assert_eq!(denials.len(), usize::from(denied));
            let note = run.dirs.workspace.join("note.txt");
            if denied {
                assert!(!note.exists());
                assert_eq!(denials[0]["tool_name"].str(), "Write");
            } else {
                assert_eq!(fs::read_to_string(note).unwrap(), "ok");
            }
        }
    }
}

#[test]
fn stream_json_print_add_dir_access() {
    for order in 0..2 {
        for added in [false, true] {
            let dirs = FreshDirs::new();
            let outside = dirs.harness().join("outside");
            fs::create_dir(&outside).unwrap();
            let file = outside.join("notes.txt");
            fs::write(&file, "outside line").unwrap();
            let read = common::mock::tool_use_script(
                "msg_read",
                "toolu_read",
                "Read",
                &format!(r#"{{"file_path":{}}}"#, quote(file.to_str().unwrap())),
            );
            let script = dirs.harness().join("read.sse");
            fs::write(&script, read).unwrap();
            let mock = MockProvider::start_with(
                dirs.harness(),
                &["--queue-events", script.to_str().unwrap()],
            );
            let mut opts = vec!["-p", "read"];
            if added {
                opts.extend(["--add-dir", outside.to_str().unwrap()]);
            }
            let output = feed(
                command(&dirs, &stream_orders(&opts)[order])
                    .env("ANTHROPIC_BASE_URL", mock.base_url()),
                "",
            );
            assert!(output.status.success(), "{output:?}");
            let requests = mock.finish();
            assert_eq!(requests.len(), 2);
            let body = Json::parse(requests[1]["bodyUtf8"].str());
            let result = &body["messages"].array().last().unwrap()["content"][0];
            assert_eq!(result["content"].str().contains("outside line"), added);
            assert_eq!(result.get("is_error").is_some_and(Json::bool), !added);
        }
    }
}

#[test]
fn stream_json_print_requirements() {
    let fixture = common::fixture("print/input-and-value-errors.json");
    let output = &["--output-format", "stream-json"][..];
    let input = &["--input-format", "stream-json"][..];
    for (args, case) in [
        ([output, &["-p", "hello"]].concat(), 4),
        ([input, &["--print"], output].concat(), 4),
        ([input, &["--model", MODEL, "--print"]].concat(), 6),
    ] {
        let expected = &fixture["cases"][case]["expect"];
        let run = Run::new(&args, "", &["--reply", "unexpected"], &[]);
        assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{args:?}");
        assert_eq!(run.code, Some(1));
        assert!(run.stdout.is_empty() && run.requests.is_empty());
    }
}

#[test]
fn stream_json_print_session_options() {
    let id = "5f9277c2-cadb-47e3-bffe-9ffb23fd1f8d";
    let input = common::fixture("print/stream-json-input.json");
    let stdin = variant(&input, "two-user-records")["stdinUtf8"].str();
    let aliases = [("--name", "--resume", "--continue"), ("-n", "-r", "-c")];
    for (name, reopen, last) in aliases {
        for order in 0..2 {
            let dirs = FreshDirs::new();
            let mock = MockProvider::start(dirs.harness(), "ok");
            let launch = |options: &[&str], stdin| {
                let args = &stream_orders(options)[order];
                let result = feed(
                    command(&dirs, args).env("ANTHROPIC_BASE_URL", mock.base_url()),
                    stdin,
                );
                assert!(result.status.success(), "{args:?}: {result:?}");
                let lines = records(std::str::from_utf8(&result.stdout).unwrap());
                assert_one_session(&lines);
                assert_eq!(lines.last().unwrap()["subtype"].str(), "success");
                lines[0]["session_id"].str().to_owned()
            };
            let first = ["-p", "first", "--session-id", id, name, "named"];
            let resume = ["-p", reopen, "named", "--input-format", "stream-json"];
            let fork = ["--print", "fork", last, "--fork-session"];
            assert_eq!(launch(&first, ""), id);
            assert_eq!(launch(&resume, stdin), id);
            assert_ne!(launch(&fork, ""), id);
            let requests = mock.finish();
            assert_eq!(requests.len(), 4);
            let body = Json::parse(requests[3]["bodyUtf8"].str());
            let prompts: Vec<_> = conversation(&body)
                .into_iter()
                .filter(|(role, _)| *role == "user")
                .map(|(_, text)| text[0])
                .collect();
            assert_eq!(prompts, ["first", "Say hello.", "Say goodbye.", "fork"]);
        }
    }
}

#[test]
fn stream_json_print_model_and_limits() {
    let settings = r#"{
        "modelSettings":{"anthropic::primary":{"effortLevels":["low","high"],"defaultEffort":"high"}},
        "modelPricing":{"anthropic::primary":{"inputUsdPerMillion":4,"outputUsdPerMillion":20}}
    }"#;
    let model = ["--model", "primary", "--effort", "low", "--betas", "sample"];
    let opts = [&["-p", "hi", "--max-budget-usd", "0.000148"][..], &model].concat();
    for args in stream_orders(&opts) {
        let files = [("config/settings.json", settings)];
        let run = Run::new(&args, "", &["--reply", "ok"], &files);
        assert_eq!(run.stderr, "", "{args:?}");
        assert_eq!(run.code, Some(1));
        assert_eq!(run.requests.len(), 1);
        assert_eq!(run.records()[2]["subtype"].str(), "error_max_budget_usd");
        let body = &run.bodies()[0];
        assert_eq!(body["model"].str(), "primary");
        assert_eq!(body["output_config"]["effort"].str(), "low");
        assert!(run.requests[0]["headers"]
            .array()
            .iter()
            .any(|pair| pair[0].str().eq_ignore_ascii_case("anthropic-beta")
                && pair[1].str() == "sample"));
    }
    for args in stream_orders(&["-p", "hi", "--fallback-model", "backup"]) {
        let mock = ["--respond", "status:529"].repeat(3);
        let run = Run::new(&args, "", &mock, &[]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert_eq!(run.bodies()[3]["model"].str(), "backup");
        assert_eq!(run.records().last().unwrap()["subtype"].str(), "success");
    }
    // A named account must never silently use the environment key.
    for args in stream_orders(&["-p", "hi", "--account", "missing"]) {
        let run = Run::new(&args, "", &["--reply", "unexpected"], &[]);
        assert_eq!(run.code, Some(1));
        let message = "No saved account named missing for anthropic.";
        assert!(run.stderr.contains(message), "{}", run.stderr);
        assert!(run.requests.is_empty());
    }
}

#[test]
fn stream_json_print_permissions_and_max_turns() {
    let script = common::mock::tool_use_script(
        "msg_write",
        "toolu_write",
        "Write",
        r#"{"file_path":"note.txt","content":"ok"}"#,
    );
    for (allow, deny) in [
        ("--allowedTools", "--disallowedTools"),
        ("--allowed-tools", "--disallowed-tools"),
    ] {
        let options = ["-p", allow, "Write", deny, "Bash", "--max-turns", "1"];
        for args in stream_orders(&options) {
            let mock = ["--queue-events", "{dir}/write.sse"];
            let run = Run::new(&args, "write", &mock, &[("write.sse", &script)]);
            assert_eq!(run.stderr, "", "{args:?}");
            assert_eq!(run.code, Some(1));
            let lines = run.records();
            let tools = lines[0]["tools"].strings();
            assert!(!tools.iter().any(|name| name == "Bash"));
            assert_eq!(lines.last().unwrap()["subtype"].str(), "error_max_turns");
            assert_eq!(run.requests.len(), 1);
            let note = run.dirs.workspace.join("note.txt");
            assert_eq!(fs::read_to_string(note).unwrap(), "ok");
        }
    }
    for (options, mode) in [
        (&["-p", "hi", "--permission-mode", "plan"][..], "plan"),
        (
            &["-p", "hi", "--dangerously-skip-permissions"],
            "bypassPermissions",
        ),
    ] {
        for args in stream_orders(options) {
            let run = Run::new(&args, "", &["--reply", "ok"], &[]);
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            assert_eq!(run.records()[0]["permissionMode"].str(), mode);
        }
    }
}

#[test]
fn stream_json_print_context_and_plugins() {
    let options = [
        "-p",
        "hi",
        "--system-prompt",
        "replace",
        "--system-prompt-file",
        "base.txt",
        "--append-system-prompt",
        "append",
        "--append-system-prompt-file",
        "tail.txt",
        "--add-dir",
        "../home",
        "--plugin-dir",
        "./c10-plugin",
    ];
    for args in stream_orders(&options) {
        let dirs = FreshDirs::new();
        common::plugin::write_plugin(&dirs.workspace.join("c10-plugin"), "valid");
        fs::write(dirs.workspace.join("base.txt"), "base").unwrap();
        fs::write(dirs.workspace.join("tail.txt"), "tail").unwrap();
        let mock = MockProvider::start(dirs.harness(), "ok");
        let output = feed(
            command(&dirs, &args).env("ANTHROPIC_BASE_URL", mock.base_url()),
            "",
        );
        assert!(output.status.success(), "{output:?}");
        let lines = records(std::str::from_utf8(&output.stdout).unwrap());
        assert_eq!(lines[0]["plugins"][0]["source"].str(), "c10-plugin@inline");
        let requests = mock.finish();
        let body = Json::parse(requests[0]["bodyUtf8"].str());
        assert_eq!(
            body["system"][2]["text"].str(),
            "base\n\nreplace\n\ntail\n\nappend"
        );
        assert!(requests[0]["bodyUtf8"]
            .str()
            .contains("Additional working directories:"));
    }
}

const OPENAI_MODEL: &str = "gpt-mock";
const OPENAI_KEY: &str = "sk-p09-stream-json-not-a-real-key";

#[test]
fn openai_stream_json_output_reports_a_retry_and_the_assistant_request_id() {
    let run = Run::openai(
        &[
            "-p",
            "Say hello.",
            "--model",
            "openai::gpt-mock",
            "--output-format",
            "stream-json",
            "--verbose",
        ],
        "",
        &["--respond", "status:500", "--respond", "reply:Hello world."],
        OPENAI_KEY,
    );
    assert_eq!(run.stderr, "");
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert!(!run.stdout.contains(OPENAI_KEY));
    let records = run.records();
    assert_eq!(
        kinds(&records),
        [
            "system/init",
            "system/api_retry",
            "assistant",
            "result/success"
        ]
    );
    assert_one_session(&records);
    assert_eq!(records[0]["model"].str(), OPENAI_MODEL);
    assert_eq!(records[0]["apiKeySource"].str(), "OPENAI_API_KEY");
    let retry = &records[1];
    assert_eq!(retry["error_status"].integer(), 500);
    assert_eq!(retry["error"].str(), "server_error");
    assert_eq!(retry["attempt"].integer(), 1);
    assert_eq!(retry["max_retries"].integer(), 10);
    assert_eq!(records[2]["request_id"].str(), "req_mock_000002");
    assert_openai_result(&records[2], &records[3], 2, 0, "Hello world.");

    assert_eq!(run.requests.len(), 2);
    assert_eq!(run.bodies()[0], run.bodies()[1]);
    assert_eq!(run.requests[0]["headers"], run.requests[1]["headers"]);
    for request in &run.requests {
        assert_eq!(request["target"].str(), "/v1/chat/completions");
        let authorization = request["headers"]
            .array()
            .iter()
            .find(|pair| pair[0].str().eq_ignore_ascii_case("authorization"))
            .unwrap();
        assert_eq!(authorization[1].str(), format!("Bearer {OPENAI_KEY}"));
    }
    run.assert_entries();
}

#[test]
fn openai_stream_json_input_runs_two_turns_with_history() {
    let user = |text: &str| {
        format!(
            "{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":{}}}}}\n",
            quote(text),
        )
    };
    let stdin = user("Say hello.") + &user("Say goodbye.");
    let run = Run::openai(
        &[
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ],
        &stdin,
        &[
            "--no-request-id",
            "--respond",
            "reply:Hello world.",
            "--respond",
            "reply:Goodbye.",
        ],
        OPENAI_KEY,
    );
    assert_eq!(run.stderr, "");
    assert_eq!(run.code, Some(0), "{}", run.stdout);
    assert!(!run.stdout.contains(OPENAI_KEY));
    let records = run.records();
    assert_eq!(
        kinds(&records),
        [
            "system/init",
            "assistant",
            "result/success",
            "system/init",
            "assistant",
            "result/success"
        ]
    );
    assert_one_session(&records);
    assert_eq!(records[0]["model"].str(), OPENAI_MODEL);
    assert_eq!(records[3]["model"].str(), OPENAI_MODEL);
    assert_openai_result(&records[1], &records[2], 1, 0, "Hello world.");
    assert_openai_result(&records[4], &records[5], 2, 1, "Goodbye.");
    assert!(records[1].get("request_id").is_none());
    assert!(records[4].get("request_id").is_none());

    assert_eq!(run.requests.len(), 2);
    for request in &run.requests {
        assert_eq!(request["target"].str(), "/v1/chat/completions");
    }
    let bodies = run.bodies();
    let first = bodies[0]["messages"].array();
    let second = bodies[1]["messages"].array();
    assert_eq!(first.len(), 5);
    assert_eq!(&second[..5], first);
    assert_eq!(
        &second[5..],
        [
            Json::parse(r#"{"role":"assistant","content":"Hello world."}"#),
            Json::parse(r#"{"role":"user","content":"Say goodbye."}"#),
        ]
    );
    run.assert_entries();
}

#[test]
fn openai_missing_key_keeps_machine_output_empty_and_sends_nothing() {
    for format in ["json", "stream-json"] {
        let mut argv = vec!["-p", "Say hello.", "--output-format", format];
        if format == "stream-json" {
            argv.push("--verbose");
        }
        let run = Run::openai(&argv, "", &[], "");
        assert_eq!(run.stdout, "", "{format}");
        assert_eq!(
            run.stderr, "Error: Not logged in to provider: openai\n",
            "{format}"
        );
        assert_eq!(run.code, Some(1), "{format}");
        assert!(run.requests.is_empty(), "{format}");
        run.dirs.assert_untouched();
    }
}

fn assert_openai_result(assistant: &Json, result: &Json, seq: usize, index: i64, reply: &str) {
    let message = &assistant["message"];
    assert_eq!(message["id"].str(), format!("chatcmpl-mock-{seq:06}"));
    assert_eq!(message["model"].str(), OPENAI_MODEL);
    assert_eq!(message["role"].str(), "assistant");
    assert_eq!(
        message["content"],
        Json::parse(&format!(
            "[{{\"type\":\"text\",\"text\":{}}}]",
            quote(reply)
        ))
    );
    assert_eq!(result["result"].str(), reply);
    assert!(!result["is_error"].bool());
    assert_eq!(result["result_index"].integer(), index);
    assert_eq!(result["stop_reason"].str(), "end_turn");
    assert_eq!(result["terminal_reason"].str(), "completed");
    assert_eq!(result["usage"]["input_tokens"].integer(), 12);
    assert_eq!(result["usage"]["output_tokens"].integer(), 5);
    let models = &result["modelUsage"];
    assert_eq!(names(models), [OPENAI_MODEL]);
    let usage = &models[OPENAI_MODEL];
    assert_eq!(usage["provider"].str(), "openai");
    assert_eq!(usage["canonicalModel"].str(), OPENAI_MODEL);
    assert_eq!(usage["inputTokens"].integer(), 12 * (index + 1));
    assert_eq!(usage["outputTokens"].integer(), 5 * (index + 1));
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
    let after: Vec<Vec<&str>> = after
        .iter()
        .map(|kind| match *kind {
            "" => vec![],
            kind => vec![kind],
        })
        .collect();
    held_each(argv, mock, files, &after)
}

/// As [`held`], where `after[N]` lists the kinds of the records that follow event N, in order,
/// before the next tick. system/status records are passed over: they come before the first
/// event, where [`assert_partial`] compares them.
fn held_each(
    argv: &[String],
    mock: &[&str],
    files: &[(&str, &str)],
    after: &[Vec<&str>],
) -> Vec<Json> {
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
    let record = |wait: Duration| loop {
        let record = Json::parse(&lines.recv_timeout(wait).ok()?);
        if kinds(std::slice::from_ref(&record)) != ["system/status"] {
            return Some(record);
        }
    };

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
        for kind in expected {
            let next = record(Duration::from_secs(10)).expect("a record");
            assert_eq!(kinds(&[next]), [*kind], "after event {event}");
        }
        assert!(
            record(Duration::from_millis(500)).is_none(),
            "another record after event {event}"
        );
    }
    let status = child.wait().expect("wait for the packaged binary");
    reader.join().unwrap();
    assert_eq!(status.code(), Some(0));
    provider.finish()
}

/// `print/stream-json-partial-messages.json` (evidence 79aaa193-1b05-4489-bf41-7579ba904d48):
/// with `--include-partial-messages`, one text block of two deltas writes system/init, one
/// stream_event record for each of the Provider's seven events with the event as sent, the
/// assistant record before content_block_stop's, and the result; stderr stays empty and the exit
/// status is 0.
#[test]
fn partial_messages_write_a_stream_event_for_each_provider_event() {
    let fixture = common::fixture("print/stream-json-partial-messages.json");
    let expected = &fixture["expected"];
    let mock = ["--target-model", MODEL, "--respond", "reply:Hello world."];
    let run = Run::new(&fixture["argv"].strings(), "", &mock, &[]);

    assert_eq!(run.stderr, expected["stderrUtf8"].str());
    assert_eq!(run.code, Some(expected["exitCode"].integer() as i32));
    assert_partial(&run.stdout, &run.workspace(), &partial_records(expected));
    assert_eq!(run.requests.len(), 1);
}

/// The records of `stdout` other than stream_event records.
fn without_events(stdout: &str) -> Vec<Json> {
    records(stdout)
        .into_iter()
        .filter(|record| record["type"].str() != "stream_event")
        .collect()
}

/// `print/stream-json-partial-messages.json`, the stream_event records left out: with
/// `--include-partial-messages`, one system/status record with the status requesting comes after
/// system/init and before the first Provider event's record, with the recorded members in their
/// order (f01-cli-and-print R31). The same run without the option writes none.
#[test]
fn partial_messages_write_the_requesting_status_after_init() {
    let fixture = common::fixture("print/stream-json-partial-messages.json");
    let expected: Vec<Json> = partial_records(&fixture["expected"])
        .into_iter()
        .map(|(_, template)| template)
        .collect();
    let status = expected
        .iter()
        .position(|template| template["subtype"].str() == "status")
        .expect("the recorded status");
    let first_event = expected
        .iter()
        .position(|template| template["type"].str() == "stream_event")
        .unwrap();
    assert_eq!((status, first_event), (1, 2));
    let mock = ["--target-model", MODEL, "--respond", "reply:Hello world."];
    let run = Run::new(&fixture["argv"].strings(), "", &mock, &[]);
    let records = run.records();
    assert_eq!(kinds(&records[..2]), ["system/init", "system/status"]);
    assert_eq!(records[2]["type"].str(), "stream_event", "{}", run.stdout);
    assert_like(
        &records[1],
        &expected[status],
        "",
        &run.workspace(),
        &no_extra,
    );
    let wanted: Vec<Json> = expected
        .into_iter()
        .filter(|template| template["type"].str() != "stream_event")
        .collect();
    assert_eq!(kinds(&without_events(&run.stdout)), kinds(&wanted));

    let argv: Vec<String> = fixture["argv"]
        .strings()
        .into_iter()
        .filter(|arg| arg != "--include-partial-messages")
        .collect();
    let run = Run::new(&argv, "", &mock, &[]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(
        kinds(&run.records()),
        ["system/init", "assistant", "result/success"]
    );
}

/// `print/stream-json-status-and-notification.json`, the automatic compaction variants: three
/// launches of one Session, the third over the compaction threshold. Each launch writes the
/// recorded records, stream_event and user records left out, and each status record has the
/// recorded members in their order and the recorded values (f01-cli-and-print R31).
#[test]
fn automatic_compaction_writes_the_recorded_status_records() {
    let fixture = common::fixture("print/stream-json-status-and-notification.json");
    let variants = fixture["expected"]["variants"].array();
    let compactions: Vec<&Json> = variants
        .iter()
        .filter(|variant| variant["situation"].str() == "compaction")
        .collect();
    assert_eq!(compactions.len(), 4);
    for variant in compactions {
        let name = variant["name"].str();
        let dirs = FreshDirs::new();
        let mut plan = vec![
            "--respond",
            "reply:EARLY-REPLY",
            "--respond",
            "reply:SECOND-REPLY",
        ];
        if name.contains("fails") {
            plan.extend(["--respond", "status:529"].repeat(3));
        } else {
            plan.extend(["--respond", "reply:<summary>SUMMARY-MARKER</summary>"]);
        }
        plan.extend(["--respond", "reply:AFTER-DONE"]);
        let provider = MockProvider::start_with(dirs.harness(), &plan);
        let port = provider.port().to_string();
        let workspace = dirs.workspace.to_string_lossy().into_owned();
        for (index, launch) in variant["launches"].array().iter().enumerate() {
            let argv = launch["argv"].strings();
            let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
            let stdin = if index == 2 {
                "alpha ".repeat(10_000)
            } else {
                String::new()
            };
            let mut command = command(&dirs, &argv);
            command
                .env("ANTHROPIC_BASE_URL", provider.base_url())
                .env("RYUZI_AUTO_COMPACT_WINDOW", "150000")
                .env("RYUZI_AUTOCOMPACT_PCT_OVERRIDE", "1");
            let output = feed(&mut command, &stdin);
            let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
            let label = format!("{name}, launch {}", index + 1);
            assert_eq!(output.status.code(), Some(0), "{label}");
            assert_eq!(
                String::from_utf8_lossy(&output.stderr),
                launch["stderrUtf8"].str(),
                "{label}"
            );
            // The summary's user record after the boundary is a context change record (R35),
            // not compared here.
            let wanted: Vec<&Json> = launch["records"]
                .array()
                .iter()
                .map(|record| (record, record["record"].str()))
                .filter(|(_, kind)| !kind.starts_with("stream_event") && *kind != "user")
                .map(|(record, _)| record)
                .collect();
            let records: Vec<Json> = without_events(&stdout)
                .into_iter()
                .filter(|record| record["type"].str() != "user")
                .collect();
            let names: Vec<&str> = wanted.iter().map(|record| record["record"].str()).collect();
            assert_eq!(kinds(&records), names, "{label}");
            for (record, want) in records.iter().zip(&wanted) {
                if let Some(template) = want.get("template") {
                    let template = Json::parse(&template.to_text().replace("{mockPort}", &port));
                    assert_like(record, &template, "", &workspace, &no_extra);
                }
            }
        }
        provider.finish();
    }
}

/// The same run with the mock holding each event until a tick releases it: the records of each
/// event, as the recording's `appears` places them, are on stdout before the next tick, and no
/// other record is.
#[test]
fn partial_messages_are_written_as_each_event_arrives() {
    let fixture = common::fixture("print/stream-json-partial-messages.json");
    let mut after: Vec<Vec<String>> = vec![Vec::new(); 7];
    for record in fixture["expected"]["records"].array() {
        let appears = record["appears"].str();
        let Some(event) = appears
            .split("(event ")
            .nth(1)
            .and_then(|rest| rest.strip_suffix(')'))
        else {
            continue;
        };
        let kind = kinds(std::slice::from_ref(&record["template"])).remove(0);
        after[event.parse::<usize>().unwrap()].push(kind);
    }
    let after: Vec<Vec<&str>> = after
        .iter()
        .map(|kinds| kinds.iter().map(String::as_str).collect())
        .collect();
    assert_eq!(after[4], ["assistant", "stream_event"]);
    let mock = [
        "--manual-ticks",
        "--target-model",
        MODEL,
        "--respond",
        "reply:Hello world.",
    ];
    let requests = held_each(&fixture["argv"].strings(), &mock, &[], &after);
    assert_eq!(requests.len(), 1);
}

/// `print/stream-json-partial-thinking-and-tool.json` (evidence
/// f59eb9f0-2f3c-4020-97d1-b4ca3ae87296), variants thinking and tool-use: each event of a
/// thinking block, a text block or a tool_use block is written as a stream_event record;
/// message_start, a thinking block's content_block_start and its thinking delta carry
/// thinking_display; the thinking estimate comes before the thinking delta's record, and the
/// tool's user record and the second request's records after the first message_stop.
#[test]
fn partial_messages_stream_thinking_and_a_tool_call_as_recorded() {
    let fixture = common::fixture("print/stream-json-partial-thinking-and-tool.json");
    for variant in fixture["variants"].array() {
        let name = variant["variant"].str();
        let expected = &variant["expected"];
        let records = partial_records(expected);
        let run = partial_variant(variant, &records, &variant["argv"].strings());

        assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
        assert_partial(&run.stdout, &run.workspace(), &records);
        assert_eq!(
            run.requests.len() as i64,
            expected["providerRequests"].integer(),
            "{name}"
        );
    }
}

/// The same scripts without `--include-partial-messages` write no stream_event record, only the
/// records of `print/stream-json-thinking-and-tool.json`
/// (`expected.withoutPartial` of `print/stream-json-partial-thinking-and-tool.json`).
#[test]
fn without_partial_messages_the_same_streams_write_no_stream_event() {
    let fixture = common::fixture("print/stream-json-partial-thinking-and-tool.json");
    let without = common::fixture("print/stream-json-thinking-and-tool.json");
    assert!(fixture["expected"]["withoutPartial"]
        .str()
        .contains("print/stream-json-thinking-and-tool.json"));
    for (name, recorded) in [("thinking", "thinking"), ("tool-use", "tool-then-text")] {
        let partial = variant(&fixture, name);
        let argv: Vec<String> = partial["argv"]
            .strings()
            .into_iter()
            .filter(|arg| arg != "--include-partial-messages")
            .collect();
        let mut records = partial_records(&partial["expected"]);
        let run = partial_variant(partial, &records, &argv);

        assert_eq!(run.stderr, "", "{name}");
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
        assert!(!run.stdout.contains("stream_event"), "{name}");
        let wanted: Vec<&str> = variant(&without, recorded)["expected"]["records"]
            .array()
            .iter()
            .map(|record| record["record"].str())
            .collect();
        assert_eq!(kinds(&run.records()), wanted, "{name}");
        // The same messages and result, without the events, the requesting status or the list of
        // begun messages.
        records.retain(|(name, template)| {
            template["type"].str() != "stream_event" && name != "system/status"
        });
        let Json::Object(result) = &mut records.last_mut().unwrap().1 else {
            panic!("missing result");
        };
        result.retain(|(key, _)| key != "begun_message_ids");
        assert_partial(&run.stdout, &run.workspace(), &records);
    }
}

/// `print/stream-json-partial-interrupt.json` (evidence 6d31eef5-922f-41d0-83ce-be3e7bae2014):
/// Ctrl+C on the run's console once the held stream has written message_start, the text block's
/// start and its first delta, and before its first event: the records of each variant, with the
/// open block's content_block_stop, a message_delta and a message_stop that names the abandoned
/// blocks after the interruption's user record in the first; empty stderr and exit status 0. The
/// run's console is a pseudo console, whose Ctrl+C reaches the program where a raised console
/// event does not; the program runs under cmd.exe, with its streams redirected to files.
#[cfg(windows)]
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn partial_messages_close_an_interrupted_stream_as_recorded() {
    use common::shell::{keys, sleep, wait_exit, Probe};
    use std::os::windows::process::CommandExt;

    // Ctrl+C handling is process-wide and inherited. Change it only in a hidden child
    // running this one test, never in the runner that shares a console with other tests.
    const CHILD: &str = "RYUZI_TEST_PARTIAL_INTERRUPT_CHILD";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if std::env::var_os(CHILD).is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "partial_messages_close_an_interrupted_stream_as_recorded",
                "--exact",
                "--ignored",
                "--test-threads=1",
            ])
            .env(CHILD, "1")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .unwrap();
        assert!(
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "{output:?}"
        );
        return;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }
    // Ctrl+C processing on, as the recording's shell starts the program: a runner that started
    // this test with it off would pass that on to every process the test starts.
    // SAFETY: a plain call on this process's console state.
    assert_ne!(unsafe { SetConsoleCtrlHandler(None, 0) }, 0);
    let fixture = common::fixture("print/stream-json-partial-interrupt.json");
    for variant in fixture["variants"].array() {
        let name = variant["variant"].str();
        let released = match name {
            "after-text-delta" => 3,
            "before-first-event" => 0,
            other => panic!("no schedule for {other}"),
        };
        let probe = Probe::new();
        let mut args = vec!["--manual-ticks", "--target-model", MODEL];
        let plan = variant["providerPlan"].strings();
        args.extend(plan.iter().map(String::as_str));
        let mock = MockProvider::start_with(&probe.dir("mock"), &args);
        // Ticks wait for the stream: these release its first events as soon as it starts.
        mock.tick(released);
        let out = probe.dir("out");
        // cmd.exe reads its line unquoted: each word that needs quotes comes from a variable.
        let quoted = |text: &str| format!("\"{text}\"");
        let mut extra: Vec<(&'static str, String)> = vec![
            ("ANTHROPIC_API_KEY", DUMMY_KEY.into()),
            ("ANTHROPIC_MODEL", MODEL.into()),
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            (
                "RYUZI_PROBE_PROGRAM",
                quoted(&env!("CARGO_BIN_EXE_ryuzi").replace('/', "\\")),
            ),
            (
                "RYUZI_PROBE_STDOUT",
                quoted(&out.join("stdout.txt").to_string_lossy()),
            ),
            (
                "RYUZI_PROBE_STDERR",
                quoted(&out.join("stderr.txt").to_string_lossy()),
            ),
        ];
        const ARGS: [&str; 8] = [
            "RYUZI_PROBE_ARG0",
            "RYUZI_PROBE_ARG1",
            "RYUZI_PROBE_ARG2",
            "RYUZI_PROBE_ARG3",
            "RYUZI_PROBE_ARG4",
            "RYUZI_PROBE_ARG5",
            "RYUZI_PROBE_ARG6",
            "RYUZI_PROBE_ARG7",
        ];
        let argv = variant["argv"].strings();
        let mut line = "%RYUZI_PROBE_PROGRAM%".to_owned();
        for (variable, arg) in ARGS.iter().zip(&argv) {
            extra.push((*variable, quoted(arg)));
            line.push_str(&format!(" %{variable}%"));
        }
        assert!(argv.len() <= ARGS.len());
        line.push_str(" <nul >%RYUZI_PROBE_STDOUT% 2>%RYUZI_PROBE_STDERR%");
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let cmd = format!(r"{system_root}\System32\cmd.exe");
        // As recorded, the interrupt comes a while after the last event written.
        let steps = [
            sleep("held", 6000),
            keys("ctrl-c", &["Ctrl+C"]),
            wait_exit("exit"),
        ];
        let workspace = probe.dir("ws");
        let capture = probe.launch_program(
            &cmd,
            &["/d", "/s", "/c", &line],
            &workspace,
            (120, 40),
            &steps,
            &extra,
        );
        let log = mock.finish_log();
        let count = |kind: &str| {
            log.iter()
                .filter(|record| record["type"].str() == kind)
                .count()
        };
        assert_eq!((count("request"), count("event")), (1, released), "{name}");
        assert!(
            !log.iter()
                .any(|record| record["type"].str() == "response" && record["completed"].bool()),
            "{name}: {log:?}"
        );
        let expected = &variant["expected"];
        let stdout = fs::read_to_string(out.join("stdout.txt")).unwrap();
        let stderr = fs::read_to_string(out.join("stderr.txt")).unwrap();
        assert_eq!(stderr, expected["stderrUtf8"].str(), "{name}");
        assert_eq!(
            capture.exit_code(),
            expected["exitCode"].integer(),
            "{name}"
        );
        assert_partial(
            &stdout,
            &workspace.to_string_lossy(),
            &partial_records(expected),
        );
    }
}

/// Runs a variant of `print/stream-json-partial-thinking-and-tool.json` with `argv`: the first
/// request is answered with the events of its message's stream_event `records`, as the Provider
/// sent them; the tool-use variant's follow-up gets the mock's reply 'Done.', and its profile
/// the variant's allow rule.
fn partial_variant(variant: &Json, records: &[(String, Json)], argv: &[String]) -> Run {
    let (message, reply) = match variant["variant"].str() {
        "thinking" => ("msg_c05w3_thinking", None),
        "tool-use" => ("msg_c05w3_tool_echo", Some("Done.")),
        other => panic!("no variant {other}"),
    };
    let script = partial_script(records, message);
    let mut mock = vec!["--target-model", MODEL];
    if let Some(reply) = reply {
        mock.extend(["--reply", reply]);
    }
    mock.extend(["--queue-events", "{dir}/first.sse"]);
    let files = [("first.sse", script.as_str())];
    match reply {
        None => Run::new(argv, "", &mock, &files),
        // The variant's condition: the profile's settings.json holds this allow rule.
        Some(_) => Run::with_settings(
            argv,
            &mock,
            &files,
            r#"{"permissions":{"allow":["Bash(ping -n 30 127.0.0.1)","Bash(echo c05w3-marker)"]}}"#,
        ),
    }
}

/// The records a partial-messages fixture expects, each with its name and template;
/// system/init's template is `print/stream-json-partial-messages.json`'s where a fixture refers
/// to it.
fn partial_records(expected: &Json) -> Vec<(String, Json)> {
    let messages = common::fixture("print/stream-json-partial-messages.json");
    let init = &messages["expected"]["records"].array()[0]["template"];
    expected["records"]
        .array()
        .iter()
        .map(|record| {
            let template = match &record["template"] {
                Json::String(_) => init.clone(),
                template => template.clone(),
            };
            (record["record"].str().to_owned(), template)
        })
        .collect()
}

/// The SSE script of the message `message`: the event of each of `records`' stream_event records
/// that names it, in order.
fn partial_script(records: &[(String, Json)], message: &str) -> String {
    records
        .iter()
        .map(|(_, template)| template)
        .filter(|template| {
            template["type"].str() == "stream_event" && template["api_message_id"].str() == message
        })
        .map(|template| {
            let event = &template["event"];
            format!(
                "event: {}\ndata: {}\n\n",
                event["type"].str(),
                event.to_text()
            )
        })
        .collect()
}

/// The records of `stdout`, compared with `expected` one by one: the same kind, the same keys in
/// the same order and equal values, as [`assert_like`] compares them, an input_json_delta's JSON
/// text as a literal.
fn assert_partial(stdout: &str, workspace: &str, expected: &[(String, Json)]) {
    let records = records(stdout);
    let names: Vec<&str> = expected.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(records.len(), expected.len(), "{names:?}\n{stdout}");
    for (index, (record, (name, template))) in records.iter().zip(expected).enumerate() {
        let wanted = kinds(std::slice::from_ref(template));
        assert_eq!(
            kinds(std::slice::from_ref(record)),
            wanted,
            "record {index}, {name}"
        );
        if let Some(event) = template.get("event") {
            assert_eq!(
                record["event"]["type"], event["type"],
                "record {index}, {name}"
            );
        }
        let literal = template
            .get("event")
            .and_then(|event| event.get("delta"))
            .and_then(|delta| delta.get("partial_json"))
            .cloned();
        let streamed = |path: &str| {
            literal
                .clone()
                .filter(|_| path == "event.delta.partial_json")
        };
        assert_like(record, template, "", workspace, &streamed);
    }
    assert_one_session(&records);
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

/// When the server sends no request-id header, the assistant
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

/// `print/failures-json-and-stream-json.json` (evidence 51c71dfe-daf7-47d6-bb02-83575a9cad7d):
/// json output with every streaming attempt reset or dropped after the response started, and
/// stream-json output with a 401 or a 400 on every attempt or a 401 before a success. The records
/// come in the recorded order and the result has the recorded keys in the recorded order at every
/// level, its subtype, is_error and terminal_reason: a failed run keeps the subtype `success` with
/// is_error true and terminal_reason `api_error`. stderr stays empty and the exit status is the
/// recorded one. How often a request is sent follows ADR 0009 and ADR 0040, not this fixture.
#[test]
fn failed_turns_end_with_the_recorded_result_keys() {
    let fixture = common::fixture("print/failures-json-and-stream-json.json");
    thread::scope(|scope| {
        let runs: Vec<_> = fixture["variants"]
            .array()
            .iter()
            // Remove this exclusion when f05-turns-and-streaming/19 resends a 400
            // without beta features so the Provider can return the queued success.
            .filter(|variant| variant["variant"].str() != "stream-json-400-then-success")
            .map(|variant| {
                scope.spawn(move || {
                    let mock = variant["providerArgs"].strings();
                    let mock: Vec<&str> = mock.iter().map(String::as_str).collect();
                    let argv = variant["argv"].strings();
                    (
                        variant,
                        Run::new(&argv, variant["stdinUtf8"].str(), &mock, &[]),
                    )
                })
            })
            .collect();
        for run in runs {
            let (variant, run) = run.join().unwrap();
            let name = variant["variant"].str();
            let expected = &variant["expected"];
            assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
            assert_eq!(
                run.code,
                Some(expected["exitCode"].integer() as i32),
                "{name}: {}",
                run.stdout
            );
            let records = run.records();
            let template = match expected.get("result") {
                Some(template) => {
                    assert_eq!(records.len(), 1, "{name}: {}", run.stdout);
                    template
                }
                None => {
                    let labels: Vec<&str> = expected["records"]
                        .array()
                        .iter()
                        .map(|record| record["record"].str().split(' ').next().unwrap())
                        .collect();
                    assert_eq!(kinds(&records), labels, "{name}");
                    &expected["records"].array().last().unwrap()["template"]
                }
            };
            let result = records.last().unwrap();
            assert_keys(result, template, "");
            for key in ["type", "subtype", "is_error", "terminal_reason"] {
                assert_eq!(result[key], template[key], "{name}: {key}");
            }
        }
    });
}

/// Fails unless `actual` has `template`'s member names in its order, at every level of its
/// objects; an object keyed by Model is compared by its members' members.
fn assert_keys(actual: &Json, template: &Json, path: &str) {
    let (Json::Object(members), Json::Object(expected)) = (actual, template) else {
        return;
    };
    match path {
        "modelUsage" | "model_usage_since_last_result" => {
            assert_eq!(members.len(), expected.len(), "members of {path:?}")
        }
        _ => assert_eq!(names(actual), names(template), "keys of {path:?}"),
    }
    for ((name, actual), (_, template)) in members.iter().zip(expected) {
        let inner = match path {
            "" => name.clone(),
            _ => format!("{path}.{name}"),
        };
        assert_keys(actual, template, &inner);
    }
}

/// `print/no-key-json-and-stream-json.json` (evidence 986df785-508b-4038-9d95-21d60a28e1a3): with
/// no key, json output answers with an error result and stream-json output with system/init, a
/// synthetic assistant record and that result; the message is the line text output writes for the
/// same run, the result's api_error is `no_credential` and its api_error_status null. stderr stays
/// empty, the exit status is 1 and no request is sent. With a key, both complete with the queued
/// reply.
#[test]
fn a_run_without_a_key_answers_with_the_recorded_error_result() {
    let fixture = common::fixture("print/no-key-json-and-stream-json.json");
    let refusal = &common::fixture("print/input-and-value-errors.json")["cases"][7]["expect"];
    let failures = common::fixture("print/failures-json-and-stream-json.json");
    let error_result = &failures["variants"][2]["expected"]["records"][12]["template"];
    let json_result = common::fixture("print/json-result.json");
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let argv = case["argv"].strings();
        let keyed = matches!(case["environment"], Json::Object(_));
        let (mut mock, mut files) = (case["provider"]["args"].strings(), Vec::new());
        for (at, reply) in case["provider"]["scriptedReplies"]
            .array()
            .iter()
            .enumerate()
        {
            let file = format!("queue-{}.sse", at + 1);
            // message_start's usage as the mock's default stream gives it.
            let script = common::mock::text_script(reply["id"].str(), reply["text"].str()).replace(
                r#""input_tokens":12,"#,
                r#""input_tokens":12,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"#,
            );
            let arg = mock.iter_mut().find(|arg| **arg == file).expect("its file");
            *arg = format!("{{dir}}/{file}");
            files.push((file, script));
        }
        mock.extend(["--target-model".to_owned(), MODEL.to_owned()]);
        let mock: Vec<&str> = mock.iter().map(String::as_str).collect();
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(n, s)| (n.as_str(), s.as_str()))
            .collect();
        let key = if keyed { Key::Dummy } else { Key::Missing };
        let stdin = fixture["stdinUtf8"].str();
        let run = Run::launch(&argv, stdin, &mock, &files, key, &[], &|_| {});
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();

        if keyed {
            assert_eq!(run.stderr, expect["stderrUtf8"].str(), "{name}");
            assert_eq!(
                run.code,
                Some(expect["exitCode"].integer() as i32),
                "{name}"
            );
            let sent = expect["providerRequests"].integer() as usize;
            assert_eq!(run.requests.len(), sent, "{name}");
        } else {
            assert_eq!(run.stderr, refusal["stderrUtf8"].str(), "{name}");
            assert_eq!(
                run.code,
                Some(refusal["exitCode"].integer() as i32),
                "{name}"
            );
            assert!(run.requests.is_empty(), "{name}: {:?}", run.requests);
        }
        let records = run.records();
        let templates = match expect.get("records") {
            Some(records) => records.array().to_vec(),
            None => vec![Json::Object(vec![("template".into(), Json::Null)])],
        };
        // The message without a key is the line text output writes for the same run.
        let line = if keyed {
            String::new()
        } else {
            let text: Vec<String> = argv.iter().take(2).cloned().collect();
            let model = ["--model".to_owned(), MODEL.to_owned()];
            let text_run = Run::launch(
                &[&text[..], &model[..]].concat(),
                stdin,
                &[],
                &[],
                key,
                &[],
                &|_| {},
            );
            assert_eq!(text_run.code, Some(1), "{name}: text output");
            assert_eq!(
                text_run.stdout,
                refusal["stdoutUtf8"].str(),
                "{name}: text output"
            );
            text_run.stdout.trim_end_matches('\n').to_owned()
        };
        assert_eq!(records.len(), templates.len(), "{name}: {}", run.stdout);
        for (record, entry) in records.iter().zip(&templates) {
            let template = match (&entry["template"], keyed) {
                // json output: the error result of a 401's last attempt, changed as recorded.
                (Json::Null, false) => {
                    let mut template = error_result.clone();
                    set(&mut template, &["duration_api_ms"], Json::Number(0.0));
                    set(&mut template, &["api_error_status"], Json::Null);
                    let Json::Object(members) = &mut template else {
                        unreachable!()
                    };
                    members.retain(|(name, _)| {
                        !matches!(
                            name.as_str(),
                            "model_usage_since_last_result" | "written_at"
                        )
                    });
                    for (name, value) in members.iter_mut() {
                        if name == "api_error_type" {
                            *name = "api_error".into();
                            *value = expect["fields"]["api_error"].clone();
                        }
                    }
                    template
                }
                // json output with a key: print/json-result.json's result with the queued text.
                (Json::Null, true) => json_result["expected"]["stdoutJsonTemplate"].clone(),
                (template, _) => template.clone(),
            };
            let mut template = fill(template, "{refusal}", &line);
            if let Some(fields) = expect
                .get("fields")
                .filter(|_| record["type"].str() == "result")
            {
                let Json::Object(fields) = fields else {
                    unreachable!()
                };
                for (field, value) in fields {
                    let value = match field.as_str() {
                        "result" if !keyed => Json::String(line.clone()),
                        _ => value.clone(),
                    };
                    set(&mut template, &[field], value);
                }
            }
            assert_like(record, &template, "", &workspace, &no_extra);
            let absent = entry.get("absentKeys").or(expect.get("absentKeys"));
            for key in absent.map(Json::strings).unwrap_or_default() {
                assert!(record.get(&key).is_none(), "{name}: {key} in {record:?}");
            }
        }
        if expect.get("records").is_some() {
            assert_one_session(&records);
        }
        let result = records.last().unwrap();
        let length = expect
            .get("resultLength")
            .or(templates.last().unwrap().get("resultLength"));
        assert_eq!(
            result["result"].str().chars().count(),
            length.unwrap().integer() as usize,
            "{name}"
        );
    }
}

/// `json` with `from` in each string replaced by `to`.
fn fill(json: Json, from: &str, to: &str) -> Json {
    match json {
        Json::String(text) => Json::String(text.replace(from, to)),
        Json::Array(items) => Json::Array(items.into_iter().map(|i| fill(i, from, to)).collect()),
        Json::Object(members) => Json::Object(
            members
                .into_iter()
                .map(|(name, value)| (name, fill(value, from, to)))
                .collect(),
        ),
        other => other,
    }
}

/// `print/stream-json-input-batching.json` (evidence d44326a3-55be-4d56-859c-25eb02c79b97): user
/// records sent as each variant writes them. The first record runs alone, and the records waiting
/// when a Turn ends are joined by LF into the prompt of the next one: three or five records
/// written at once, or two written while the first Turn's stream is held, give two Turns; a host
/// that waits for each result gets one Turn per record; blank lines, CRLF and a line of spaces and
/// a tab are skipped. A line that is not JSON ends the process at once with exit 1 and the
/// recorded stderr line: while the first Turn streams, with no assistant record and no result for
/// it; after a result, after that Turn's records.
#[test]
fn stream_json_input_joins_the_records_waiting_when_a_turn_ends() {
    let fixture = common::fixture("print/stream-json-input-batching.json");
    for name in [
        "three-records-at-once",
        "five-records-at-once",
        "five-records-with-blank-lines",
        "crlf-and-whitespace-line",
        "one-record-per-result",
        "records-written-while-the-first-streams",
        "malformed-line-while-the-first-streams",
        "malformed-line-after-the-first-result",
    ] {
        let variant = variant(&fixture, name);
        let expected = &variant["expected"];
        let (stdout, stderr, code, requests, dirs) = batching(variant);

        assert_eq!(stderr, expected["stderrUtf8"].str(), "{name}");
        assert_eq!(
            code,
            Some(expected["exitCode"].integer() as i32),
            "{name}: {stdout}"
        );
        let records = records(&stdout);
        let entries = expected["records"].array();
        assert_eq!(
            kinds(&records).len(),
            entries.len(),
            "{name}: {:?}",
            kinds(&records)
        );
        let workspace = dirs.workspace.to_string_lossy().into_owned();
        let two_deltas = common::fixture("print/stream-json-two-deltas.json");
        let init = &two_deltas["expected"]["records"][0]["template"];
        let mut first_result: Option<&Json> = None;
        for (record, entry) in records.iter().zip(entries) {
            let template = match (entry.get("template"), first_result) {
                (Some(Json::String(_)), _) => init.clone(),
                (Some(template), _) => {
                    if record["type"].str() == "result" {
                        first_result.get_or_insert(template);
                    }
                    template.clone()
                }
                (None, Some(first)) => {
                    let mut template = first.clone();
                    let Json::Object(changes) = &entry["templateAsTheFirstResultExcept"] else {
                        panic!("{name}: {entry:?}")
                    };
                    for (key, value) in changes {
                        set(&mut template, &[key], value.clone());
                    }
                    template
                }
                (None, None) => panic!("{name}: no first result"),
            };
            assert_like(record, &template, "", &workspace, &no_extra);
        }
        assert_one_session(&records);
        let sent: Vec<Vec<(String, Vec<String>)>> = requests
            .iter()
            .map(|request| {
                let body = Json::parse(request["bodyUtf8"].str());
                conversation(&body)
                    .into_iter()
                    .map(|(role, texts)| {
                        let texts = texts.into_iter().map(str::to_owned).collect();
                        (role.to_owned(), texts)
                    })
                    .collect()
            })
            .collect();
        let recorded: Vec<Vec<(String, Vec<String>)>> = expected["requests"]
            .array()
            .iter()
            .map(|request| {
                request["messages"]
                    .array()
                    .iter()
                    .filter_map(|message| {
                        let texts = match message.get("content")? {
                            Json::String(text) => vec![text.clone()],
                            content => content
                                .array()
                                .iter()
                                .filter_map(|block| block.get("text"))
                                .map(|text| text.str().to_owned())
                                .collect(),
                        };
                        Some((message["role"].str().to_owned(), texts))
                    })
                    .collect()
            })
            .collect();
        assert_eq!(sent, recorded, "{name}");
    }
}

/// Runs a variant of `print/stream-json-input-batching.json`: writes its stdin writes in order, each
/// when the recorded host wrote it (after the results before it were read, or once the first
/// request is held), releasing a held stream's events as the recorded driver did. Gives stdout,
/// stderr, the exit status, the requests and the run's directories.
fn batching(variant: &Json) -> (String, String, Option<i32>, Vec<Json>, FreshDirs) {
    let name = variant["variant"].str();
    let dirs = FreshDirs::new();
    let mock = variant["providerArgs"].strings();
    let mock: Vec<&str> = mock.iter().map(String::as_str).collect();
    let provider = MockProvider::start_with(dirs.harness(), &mock);
    let argv = variant["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut child = command(&dirs, &argv)
        .env("ANTHROPIC_BASE_URL", provider.base_url())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let (sender, lines) = mpsc::channel();
    let stdout = thread::spawn(move || {
        let mut all = String::new();
        let mut line = String::new();
        while out.read_line(&mut line).expect("read stdout") > 0 {
            let _ = sender.send(line.clone());
            all.push_str(&line);
            line.clear();
        }
        all
    });
    let mut err = child.stderr.take().unwrap();
    let stderr = thread::spawn(move || {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut err, &mut text).expect("read stderr");
        text
    });
    let mut results = 0;
    let mut results_seen = |count: usize| {
        while results < count {
            let line = lines
                .recv_timeout(Duration::from_secs(30))
                .unwrap_or_else(|_| panic!("{name}: no result {}", results + 1));
            if line.starts_with(r#"{"type":"result""#) || line.contains(r#","type":"result","#) {
                results += 1;
            }
        }
    };
    let events_seen = |kind: &str, count: usize| {
        let deadline = Instant::now() + Duration::from_secs(30);
        while (provider.log().iter())
            .filter(|entry| entry["type"].str() == kind)
            .count()
            < count
        {
            assert!(Instant::now() < deadline, "{name}: no {kind} {count}");
            thread::sleep(Duration::from_millis(20));
        }
    };
    let held = mock.contains(&"--manual-ticks");
    let mut stdin = Some(child.stdin.take().unwrap());
    for (at, write) in variant["stdinWrites"].array().iter().enumerate() {
        match (held, write["label"].str()) {
            (false, "record-2" | "record-3" | "malformed") => results_seen(at),
            (false, "close") if at > 1 => results_seen(at),
            // The host writes the next records while the first request's stream is held.
            (true, "record-2") => events_seen("request", 1),
            // The malformed line comes after the held stream's first three events.
            (true, "malformed") => {
                events_seen("request", 1);
                provider.tick(3);
                events_seen("event", 3);
            }
            _ => {}
        }
        match write.get("closed") {
            Some(_) => drop(stdin.take()),
            None => {
                let pipe = stdin.as_mut().unwrap();
                pipe.write_all(write["utf8"].str().as_bytes()).unwrap();
                pipe.flush().unwrap();
                thread::sleep(Duration::from_millis(300));
            }
        }
    }
    // A held stream that the run still reads is released, the first's and then the second's.
    if held && stdin.is_none() {
        provider.tick(14);
    }
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait for the packaged binary") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("{name}: the run did not end");
        }
        thread::sleep(Duration::from_millis(50));
    };
    drop(stdin);
    let stdout = stdout.join().unwrap();
    let stderr = stderr.join().unwrap();
    let log = provider.finish_log();
    let requests = (log.into_iter())
        .filter(|entry| entry["type"].str() == "request")
        .collect();
    (stdout, stderr, status.code(), requests, dirs)
}

/// The runs of `print/replay-user-messages.json` with stream-json input, or with a prompt
/// argument and text output.
fn replay_runs(fixture: &Json, records: bool) -> Vec<&Json> {
    let runs = fixture["expected"]["runs"].array().iter();
    runs.filter(|run| run.get("stdinWrites").is_some() == records)
        .collect()
}

/// `--replay-user-messages` with both stream-json formats (`print/replay-user-messages.json`):
/// each Turn writes one user record, the message it was sent, between its system/init and its
/// first assistant record; records joined into one Turn are replayed as that Turn's one joined
/// prompt, and a record whose content is a list of one text block keeps it. The writes go in the
/// recorded order, at once: the records each recorded Turn joined are waiting when the Turn before
/// it ends, and a record the comparator ran alone is the only one waiting.
#[test]
fn replay_user_messages_writes_each_turns_user_record_after_its_init() {
    let fixture = common::fixture("print/replay-user-messages.json");
    let runs = replay_runs(&fixture, true);
    assert_eq!(runs.len(), 4);
    for case in runs {
        let name = case["run"].str();
        let stdin: String = (case["stdinWrites"].array().iter())
            .filter_map(|write| write.get("utf8"))
            .map(Json::str)
            .collect();
        let replies: Vec<String> = (case["provider"]["replies"].strings().iter())
            .map(|reply| format!("reply:{reply}"))
            .collect();
        let mut mock = vec!["--reply", "ok", "--target-model", MODEL];
        for reply in &replies {
            mock.extend(["--respond", reply.as_str()]);
        }
        let run = Run::new(&case["argv"].strings(), &stdin, &mock, &[]);

        let expected = &case["expected"];
        assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
        let records = run.records();
        let templates = expected["records"].array();
        let want: Vec<&str> = templates.iter().map(|t| t["record"].str()).collect();
        assert_eq!(kinds(&records), want, "{name}");
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();
        for (record, template) in records.iter().zip(templates) {
            if let Some(template) = template.get("template") {
                assert_like(record, template, "", &workspace, &no_extra);
            }
        }
        assert_one_session(&records);
        let sent: Vec<String> = run.bodies().iter().map(last_user_text).collect();
        let recorded: Vec<String> = (expected["requests"].array().iter())
            .map(|request| request["lastUserText"].str().to_owned())
            .collect();
        assert_eq!(sent, recorded, "{name}");
    }
}

/// A queued block stays a block. Mixed batches put LF at the end of each preceding
/// text block (2.1.337, chunk-7pst6nva.js OC and chunk-apeq4vjx.js KRa).
#[test]
fn replay_user_messages_keeps_queued_text_blocks() {
    let fixture = common::fixture("print/replay-user-messages.json");
    let argv = fixture["expected"]["runs"][0]["argv"].strings();
    let first = r#"{"type":"user","message":{"role":"user","content":"First"}}"#;
    let block =
        r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"Next"}]}}"#;
    let mut replays = Vec::new();
    for tail in [block.to_owned(), format!("{block}\n{first}")] {
        let run = Run::new(
            &argv,
            &format!("{first}\n{tail}\n"),
            &["--reply", "ok", "--target-model", MODEL],
            &[],
        );
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        let records = run.records();
        let second = records.iter().filter(|r| r["type"].str() == "user").nth(1);
        replays.push(second.unwrap()["message"]["content"].clone());
    }
    assert_eq!(
        replays,
        [
            Json::parse(r#"[{"type":"text","text":"Next"}]"#),
            Json::parse(r#"[{"type":"text","text":"Next\n"},{"type":"text","text":"First"}]"#),
        ]
    );
}

/// The text of the last user message of a request body.
fn last_user_text(body: &Json) -> String {
    let message = (body["messages"].array().iter())
        .rev()
        .find(|message| message["role"].str() == "user")
        .expect("a user message");
    match &message["content"] {
        Json::String(text) => text.clone(),
        blocks => (blocks.array().iter())
            .rev()
            .find(|block| block["type"].str() == "text")
            .map(|block| block["text"].str().to_owned())
            .expect("a text block"),
    }
}

/// `-p` with a prompt argument, text output and `--replay-user-messages`
/// (`print/replay-user-messages.json`, prompt-text): the comparator's refusal on stderr, nothing on
/// stdout, exit 1 and no request.
#[test]
fn replay_user_messages_without_both_stream_json_formats_is_refused() {
    let fixture = common::fixture("print/replay-user-messages.json");
    let runs = replay_runs(&fixture, false);
    assert_eq!(runs.len(), 1);
    let case = runs[0];
    let expected = &case["expected"];
    let run = Run::new(
        &case["argv"].strings(),
        case["stdinUtf8"].str(),
        &["--reply", "ok", "--target-model", MODEL],
        &[],
    );

    assert_eq!(run.stdout, expected["stdoutUtf8"].str());
    assert_eq!(run.stderr, expected["stderrUtf8"].str());
    assert_eq!(run.code, Some(expected["exitCode"].integer() as i32));
    assert_eq!(run.requests.len(), expected["requests"].integer() as usize);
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

// Retries before response content (ADR 0009 and ADR 0040): print fixtures with their
// mock plans, text and stream-json, compared record by record.

/// The mock arguments of a retry fixture's variant: the targeted Model, the fixture's canned reply
/// if it names one, and the variant's plan, with `(N times)` repeating the plan before it and
/// `{httpDate+Ns}` an HTTP-date N seconds ahead.
fn plan_args(fixture: &Json, variant: &Json) -> Vec<String> {
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    let provider = fixture["provider"]["args"].strings();
    if let Some(at) = provider.iter().position(|arg| arg == "--reply") {
        args.extend(["--reply".to_owned(), provider[at + 1].clone()]);
    }
    for arg in variant["providerPlan"].strings() {
        let times = arg
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix(" times)"))
            .and_then(|count| count.parse::<usize>().ok());
        match times {
            Some(count) => {
                let respond = args[args.len() - 2..].to_vec();
                for _ in 1..count {
                    args.extend(respond.iter().cloned());
                }
            }
            None => args.push(fill_dates(&arg)),
        }
    }
    args
}

/// `text` with each `{httpDate+Ns}` an HTTP-date N seconds from now and `{resetEpoch}` the Unix
/// time an hour from now.
fn fill_dates(text: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut text = text.replace("{resetEpoch}", &(now + 3600).to_string());
    while let Some(start) = text.find("{httpDate+") {
        let end = start + text[start..].find("s}").expect("an HTTP-date placeholder");
        let ahead: u64 = text[start + 10..end].parse().unwrap();
        text.replace_range(start..end + 2, &http_date(now + ahead));
    }
    text
}

/// `seconds` since the Unix epoch as an IMF-fixdate.
fn http_date(seconds: u64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (days, of_day) = (seconds / 86_400, seconds % 86_400);
    let shifted = days as i64 + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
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
        "{}, {day:02} {} {year} {:02}:{:02}:{:02} GMT",
        DAYS[(days % 7) as usize],
        MONTHS[month as usize - 1],
        of_day / 3600,
        of_day / 60 % 60,
        of_day % 60
    )
}

/// Runs a retry fixture's variant with its argv, the fixture's stdin and its mock plan.
fn run_plan(fixture: &Json, variant: &Json) -> Run {
    let args = plan_args(fixture, variant);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    Run::new(
        &variant["argv"].strings(),
        fixture["stdinUtf8"].str(),
        &args,
        &[],
    )
}

/// Runs the named variants of `fixture` at the same time, each in its own directories and with
/// its own mock, and returns each variant with its run, in the given order.
fn run_plans(fixture: &Json, names: &[&str]) -> Vec<(Json, Run)> {
    thread::scope(|scope| {
        let runs: Vec<_> = names
            .iter()
            .map(|name| {
                let variant = variant(fixture, name).clone();
                scope.spawn(move || {
                    let run = run_plan(fixture, &variant);
                    (variant, run)
                })
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    })
}

/// The status and `retry-after` header of each `status:` plan of a variant, in order; `None` for
/// any other plan.
fn plan_answers(variant: &Json) -> Vec<Option<(u16, Option<String>)>> {
    variant["providerPlan"]
        .strings()
        .iter()
        .filter(|arg| *arg != "--respond" && !arg.starts_with('('))
        .map(|plan| {
            let rest = plan.strip_prefix("status:")?;
            let mut parts = rest.split(';');
            let status = parts.next()?.parse().ok()?;
            let retry_after = parts
                .find_map(|part| part.strip_prefix("retry-after="))
                .map(str::to_owned);
            Some((status, retry_after))
        })
        .collect()
}

/// The wait the rule allows before retry `attempt` after an answer with `retry_after`, in ms:
/// min(500 × 2^(n−1), 32000) plus up to a quarter, or the header's whole seconds plus up to a
/// quarter where that is longer (an HTTP-date is not read).
fn wait_range(attempt: usize, retry_after: Option<&str>) -> (u64, u64) {
    let base = (500u64 << (attempt - 1).min(6)).min(32_000);
    let seconds = retry_after
        .and_then(|value| value.split('.').next())
        .and_then(|whole| whole.trim().parse::<u64>().ok());
    match seconds {
        Some(seconds) => (base.max(seconds * 1000), (base * 5 / 4).max(seconds * 1250)),
        None => (base, base * 5 / 4),
    }
}

/// The time from each failed attempt's end to the next request, on the mock's clock, in ms.
fn request_gaps(run: &Run) -> Vec<u64> {
    let time = |record: &Json| record["tMs"].integer() as u64;
    run.requests
        .windows(2)
        .map(|pair| {
            let seq = pair[0]["seq"].integer();
            let ended = run
                .log
                .iter()
                .filter(|record| record["type"].str() == "response")
                .find(|record| record["seq"].integer() == seq)
                .map(time)
                .unwrap_or_else(|| panic!("no response for request {seq}"));
            time(&pair[1]) - ended
        })
        .collect()
}

/// Every request is the first one again: the same target, headers in the same order and the same
/// body, byte for byte.
fn assert_identical_requests(run: &Run, context: &str) {
    let first = &run.requests[0];
    for request in &run.requests[1..] {
        for key in ["target", "headers", "bodyUtf8"] {
            assert_eq!(request[key], first[key], "{context}: {key} changed");
        }
    }
}

/// The template a retry fixture gives for a record, resolved: system/init and the assistant and
/// result records of `print/retry-before-stream.json` where it refers to them, the placeholders
/// `req_mock_{seq}` and `{mockPort}` and a referenced subagent_stats filled in, and the API
/// duration as a number of ms, which the fixtures write either way.
fn resolve_template(record: &Json, requests: usize, port: u16) -> Json {
    fill_port(resolve_records(record, requests), &port.to_string())
}

/// `json` with `{mockPort}` in each string replaced by `port`.
fn fill_port(json: Json, port: &str) -> Json {
    match json {
        Json::String(text) => Json::String(text.replace("{mockPort}", port)),
        Json::Array(items) => Json::Array(
            items
                .into_iter()
                .map(|item| fill_port(item, port))
                .collect(),
        ),
        Json::Object(members) => Json::Object(
            members
                .into_iter()
                .map(|(name, value)| (name, fill_port(value, port)))
                .collect(),
        ),
        other => other,
    }
}

/// The template of `resolve_template` before `{mockPort}` is filled in.
fn resolve_records(record: &Json, requests: usize) -> Json {
    let before = common::fixture("print/retry-before-stream.json");
    let canonical = templates(&variant(&before, "529-sj")["expected"]);
    let id = |prefix: &str| Json::String(format!("{prefix}_{requests:06}"));
    let template = match &record["template"] {
        Json::String(text) if text.contains("stream-json-two-deltas") => {
            return templates(&Json::Object(vec![(
                "records".into(),
                Json::Array(vec![record.clone()]),
            )]))[0]
                .clone()
        }
        Json::String(text) if text.starts_with("the assistant record") => {
            let mut assistant = canonical[3].clone();
            set(&mut assistant, &["message", "id"], id("msg_mock"));
            set(&mut assistant, &["request_id"], id("req_mock"));
            assistant
        }
        Json::String(text) if text.starts_with("the result/success record") => canonical[4].clone(),
        template => template.clone(),
    };
    let mut template = template;
    if matches!(template.get("request_id"), Some(Json::String(text)) if text.contains("{seq}")) {
        set(&mut template, &["request_id"], id("req_mock"));
    }
    if matches!(template.get("subagent_stats"), Some(Json::String(_))) {
        set(
            &mut template,
            &["subagent_stats"],
            canonical[4]["subagent_stats"].clone(),
        );
    }
    if template.get("duration_api_ms").is_some() {
        set(
            &mut template,
            &["duration_api_ms"],
            Json::String("{ms}".into()),
        );
    }
    template
}

/// Sets the member at `path` of an object.
fn set(json: &mut Json, path: &[&str], value: Json) {
    let Json::Object(members) = json else {
        panic!("not an object: {json:?}");
    };
    let member = members
        .iter_mut()
        .find(|(name, _)| name == path[0])
        .unwrap_or_else(|| panic!("no member {}", path[0]));
    match path {
        [_] => member.1 = value,
        [_, rest @ ..] => set(&mut member.1, rest, value),
        [] => unreachable!(),
    }
}

/// Checks a retry fixture's variant against its run: stdout with the mock's port, an empty
/// stderr, the exit status, the number of requests, each one the first again, each wait within
/// the rule on the mock's clock, and for stream-json every record against its template, each
/// api_retry record announcing a wait within the rule.
fn assert_retry_variant(variant: &Json, run: &Run) {
    let name = variant["variant"].str();
    let expected = &variant["expected"];
    let port = run.port.to_string();
    if let Some(stdout) = expected.get("stdoutUtf8") {
        assert_eq!(
            run.stdout,
            stdout.str().replace("{mockPort}", &port),
            "{name}"
        );
    }
    assert_eq!(run.stderr, "", "{name}");
    assert_eq!(
        run.code,
        Some(expected["exitCode"].integer() as i32),
        "{name}: {}",
        run.stdout
    );
    let requests = expected["providerRequests"].integer() as usize;
    assert_eq!(run.requests.len(), requests, "{name}: {}", run.stdout);
    assert_identical_requests(run, name);
    let answers = plan_answers(variant);
    for (at, gap) in request_gaps(run).into_iter().enumerate() {
        let retry_after = answers
            .get(at)
            .cloned()
            .flatten()
            .and_then(|(_, header)| header);
        let (low, high) = wait_range(at + 1, retry_after.as_deref());
        assert!(
            // A loaded computer sends late; a wait never ends early.
            gap + 2 >= low && gap <= high + 10_000,
            "{name}: wait {} took {gap} ms, outside {low}-{high} ms",
            at + 1
        );
    }
    let Some(records) = expected.get("records") else {
        return;
    };
    let records_run = run.records();
    let templates = records.array();
    assert_eq!(
        records_run.len(),
        templates.len(),
        "{name}: {:?}",
        kinds(&records_run)
    );
    assert_one_session(&records_run);
    let workspace = run.dirs.workspace.to_string_lossy().into_owned();
    let mut announced = 0;
    for (record, template) in records_run.iter().zip(templates) {
        let resolved = resolve_template(template, requests, run.port);
        assert_like(record, &resolved, "", &workspace, &no_extra);
        if record.get("subtype").map(Json::str) == Some("api_retry") {
            let attempt = record["attempt"].integer() as usize;
            let delay = record["retry_delay_ms"].integer() as u64;
            let retry_after = answers
                .get(attempt - 1)
                .cloned()
                .flatten()
                .and_then(|(_, header)| header);
            let (low, high) = wait_range(attempt, retry_after.as_deref());
            if announced < attempt {
                assert!(
                    (low..=high).contains(&delay),
                    "{name}: attempt {attempt} announced {delay} ms, outside {low}-{high} ms"
                );
            }
            announced = attempt;
        }
    }
}

/// `print/retry-before-stream.json` (evidence 5788674f-5fec-4724-9528-e722033fbf10): two 529s or
/// two 500s before streaming are sent again to the same destination, byte for byte, after waits
/// of 500-625 and 1000-1250 ms; stream-json announces each wait with system/api_retry, text output
/// says nothing of them, and the third request's reply ends the Turn with exit 0.
#[test]
fn errors_before_the_stream_are_retried_after_the_backoff_rules_waits() {
    let fixture = common::fixture("print/retry-before-stream.json");
    for (variant, run) in run_plans(&fixture, &["529-text", "529-sj", "500-text", "500-sj"]) {
        assert_retry_variant(&variant, &run);
        run.assert_entries();
    }
}

/// `print/invalid-key-401.json` (evidence ef6cd06c-f10f-4ede-b5c8-e7202ae848f0): a 401 is retried
/// like a server error. One 401 is followed by the reply; a persistent one makes 11 requests, the
/// waits growing to 32-40 s, then 'Invalid API key · Fix external API key' ends the Turn with exit
/// 1, in stream-json as a synthetic assistant record and an error result.
#[test]
fn a_401_is_retried_and_eleven_end_the_turn_with_the_invalid_key_message() {
    let fixture = common::fixture("print/invalid-key-401.json");
    let names = ["401-text", "401-sj", "401-always-text", "401-always-sj"];
    for (variant, run) in run_plans(&fixture, &names) {
        assert_retry_variant(&variant, &run);
    }
}

/// `print/rate-limit-429.json` (evidence 61f7fc77-199f-4dcd-a337-7e5de57d26a9): a 429 is retried
/// like a 529; `retry-after: 2` makes each wait 2.0-2.5 s and `retry-after-ms` is not read;
/// `retry-after: 61` ends the Turn after one request with 'API Error: Request rejected (429) · …';
/// a persistent 429 ends it after 11.
#[test]
fn a_429_is_retried_and_its_retry_after_header_sets_or_refuses_the_wait() {
    let fixture = common::fixture("print/rate-limit-429.json");
    let names: Vec<&str> = fixture["variants"]
        .array()
        .iter()
        .map(|variant| variant["variant"].str())
        .collect();
    for (variant, run) in run_plans(&fixture, &names) {
        assert_retry_variant(&variant, &run);
    }
}

/// `print/rate-limit-unified-429.json` (evidence fec2f29f-ec8a-42e4-aee8-b94e51a6fab8): with the
/// `anthropic-ratelimit-unified-*` headers print mode behaves as without them.
#[test]
fn unified_rate_limit_headers_change_nothing_in_print_mode() {
    let fixture = common::fixture("print/rate-limit-unified-429.json");
    let names = [
        "unified-429-twice-then-reply-text",
        "unified-429-twice-then-reply-sj",
        "unified-429-persistent-text",
        "unified-429-persistent-sj",
    ];
    for (variant, run) in run_plans(&fixture, &names) {
        assert_retry_variant(&variant, &run);
    }
}

/// `print/rate-limit-unified-200.json` (evidence 07296b63-5a11-4912-a834-b401bdfda1ad): with an
/// API key a reply that carries `anthropic-ratelimit-unified-*` headers writes the same stdout as
/// the reply without them, and no `rate_limit_event` record.
#[test]
fn unified_rate_limit_headers_on_a_reply_write_no_rate_limit_event() {
    let fixture = common::fixture("print/rate-limit-unified-200.json");
    let argv = fixture["argv"].strings();
    let variants = fixture["expected"]["variants"].array();
    let runs: Vec<Run> = thread::scope(|scope| {
        let runs: Vec<_> = variants
            .iter()
            .map(|variant| {
                let (fixture, argv) = (&fixture, &argv);
                scope.spawn(move || {
                    let args = plan_args(fixture, variant);
                    let args: Vec<&str> = args.iter().map(String::as_str).collect();
                    Run::new(argv, fixture["stdinUtf8"].str(), &args, &[])
                })
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    for (variant, run) in variants.iter().zip(&runs) {
        assert_retry_variant(variant, run);
        let events = run
            .records()
            .iter()
            .filter(|record| record["type"].str() == "rate_limit_event")
            .count();
        assert_eq!(
            events,
            variant["expected"]["rateLimitEventRecords"].integer() as usize,
            "{}",
            variant["variant"].str()
        );
    }
}

/// The rows of the run's Session journal, in the file's order.
fn journal_rows(run: &Run) -> Vec<Json> {
    let config = run.dirs.dir("config");
    let journal = run
        .dirs
        .entries("config")
        .into_iter()
        .find(|entry| entry.ends_with(".jsonl"))
        .expect("a journal");
    fs::read_to_string(config.join(journal))
        .unwrap()
        .lines()
        .map(Json::parse)
        .collect()
}

/// `row` without the envelope members the fixtures leave out of a Session file's conversation
/// rows, and without Ryuzi's own envelope: the journal checksum and the recipient binding.
fn without_envelope(row: &Json, envelope: &[&str]) -> Json {
    let Json::Object(members) = row else {
        panic!("not an object: {row:?}");
    };
    Json::Object(
        members
            .iter()
            .filter(|(name, _)| !envelope.contains(&name.as_str()))
            .cloned()
            .collect(),
    )
}

const ENVELOPE: [&str; 17] = [
    "userType",
    "entrypoint",
    "cwd",
    "sessionId",
    "version",
    "gitBranch",
    "timestamp",
    "isSidechain",
    "permissionMode",
    "promptSource",
    "sentAtMs",
    "rowSource",
    "turnOrigin",
    "turnPosition",
    "slug",
    "recipient",
    "crc",
];

/// Compare the retry rows for a lost connection before and just after the status line with
/// the reset and drop rows in print/failures-json-and-stream-json.json.
#[test]
fn retried_connections_write_linked_api_error_rows() {
    let failures = common::fixture("print/failures-json-and-stream-json.json");
    for (file, name, recorded, count) in [
        (
            "print/connection-reset-before-response.json",
            "reset-twice-then-reply-sj",
            "json-every-stream-reset",
            2,
        ),
        (
            "print/connection-reset-after-response-start.json",
            "close-after-status-line-then-reply-sj",
            "json-every-stream-dropped",
            1,
        ),
    ] {
        let fixture = common::fixture(file);
        let templates = variant(&failures, recorded)["expected"]["sessionFile"]["conversation"]
            .array()
            .iter()
            .filter(|row| row.get("subtype").map(Json::str) == Some("api_error"));
        let run = run_plan(&fixture, variant(&fixture, name));
        assert_eq!(run.code, Some(0), "{name}");
        let rows = journal_rows(&run);
        assert!(templates.clone().count() >= count);
        let errors: Vec<_> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.get("subtype").map(Json::str) == Some("api_error"))
            .collect();
        assert_eq!(errors.len(), count, "{name}");
        for ((at, row), template) in errors.into_iter().zip(templates) {
            assert_like(
                &without_envelope(row, &ENVELOPE),
                template,
                "",
                "",
                &no_extra,
            );
            assert_eq!(row["parentUuid"], rows[at - 1]["uuid"]);
            assert_eq!(rows[at + 1]["parentUuid"], row["uuid"]);
        }
    }
}

/// `print/retry-after-http-date-529-500.json` and `print/x-should-retry-true-529.json` (evidence
/// 8154651c-421f-41c1-9bf1-021eafc58799): a 529 or a 500 that is retried writes one `system`
/// `api_error` row into the Session journal, between the user row and the assistant row of the
/// retried request, with the status's own `error`; stdout keeps its `api_retry` record and holds no
/// `api_error` record.
#[test]
fn a_retried_error_status_writes_an_api_error_row_into_the_session_journal() {
    let cases = [
        (
            "print/retry-after-http-date-529-500.json",
            "529-retry-after-http-date-text",
        ),
        (
            "print/retry-after-http-date-529-500.json",
            "529-retry-after-http-date-sj",
        ),
        (
            "print/retry-after-http-date-529-500.json",
            "500-retry-after-http-date-text",
        ),
        (
            "print/retry-after-http-date-529-500.json",
            "500-retry-after-http-date-sj",
        ),
        (
            "print/x-should-retry-true-529.json",
            "529-x-should-retry-true-text",
        ),
        (
            "print/x-should-retry-true-529.json",
            "529-x-should-retry-true-sj",
        ),
    ];
    let runs: Vec<(Json, Run)> = thread::scope(|scope| {
        let runs: Vec<_> = cases
            .iter()
            .map(|(file, name)| {
                scope.spawn(move || {
                    let fixture = common::fixture(file);
                    let variant = variant(&fixture, name).clone();
                    let args: Vec<String> = variant["providerArgs"]
                        .strings()
                        .iter()
                        .map(|arg| fill_dates(arg))
                        .collect();
                    let args: Vec<&str> = args.iter().map(String::as_str).collect();
                    let run = Run::new(
                        &variant["argv"].strings(),
                        variant["stdinUtf8"].str(),
                        &args,
                        &[],
                    );
                    (variant, run)
                })
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    for (variant, run) in &runs {
        let name = variant["variant"].str();
        let expected = &variant["expected"];
        assert_eq!(run.stderr, "", "{name}");
        assert_eq!(run.code, Some(0), "{name}: {}", run.stdout);
        assert_eq!(run.requests.len(), 2, "{name}");
        let template = expected["sessionFile"]["conversation"]
            .array()
            .iter()
            .find(|row| row.get("subtype").map(Json::str) == Some("api_error"))
            .expect("an api_error row in the fixture");
        let rows = journal_rows(run);
        let errors: Vec<usize> = (0..rows.len())
            .filter(|&at| rows[at].get("subtype").map(Json::str) == Some("api_error"))
            .collect();
        assert_eq!(errors.len(), 1, "{name}: {rows:?}");
        let at = errors[0];
        let user = rows.iter().position(|row| row["type"].str() == "user");
        let assistant = rows.iter().position(|row| row["type"].str() == "assistant");
        assert!(
            user.is_some_and(|user| user < at) && assistant.is_some_and(|assistant| at < assistant),
            "{name}: rows {user:?}, {at}, {assistant:?}"
        );
        let row = &rows[at];
        assert_like(
            &without_envelope(row, &ENVELOPE),
            template,
            "",
            "",
            &no_extra,
        );
        assert_eq!(row["parentUuid"], rows[at - 1]["uuid"], "{name}");
        assert_eq!(
            rows[assistant.unwrap()]["parentUuid"],
            row["uuid"],
            "{name}"
        );
        if let Some(records) = expected.get("records") {
            let records_run = run.records();
            let kinds_run = kinds(&records_run);
            let kinds_expected: Vec<&str> = records
                .array()
                .iter()
                .map(|record| record["record"].str())
                .collect();
            assert_eq!(kinds_run, kinds_expected, "{name}");
            assert!(!kinds_run.iter().any(|kind| kind.ends_with("api_error")));
        }
    }
}

/// `print/retry-after-529-500.json` (evidence 3152df38-b23c-42bb-bd0e-3a7f0377df45) and
/// `print/retry-after-529-long-and-short.json` (evidence 566e7210-2249-4f0c-aaa4-47ced321e4db):
/// `retry-after` replaces the backoff where it asks for longer and is ignored where the backoff
/// is longer; above 60 s it ends the Turn after one request with the status's own message.
#[test]
fn retry_after_on_a_529_or_500_sets_a_longer_wait_or_ends_the_turn() {
    for name in [
        "print/retry-after-529-500.json",
        "print/retry-after-529-long-and-short.json",
    ] {
        let fixture = common::fixture(name);
        let names: Vec<&str> = fixture["variants"]
            .array()
            .iter()
            .map(|variant| variant["variant"].str())
            .collect();
        for (variant, run) in run_plans(&fixture, &names) {
            assert_retry_variant(&variant, &run);
        }
    }
}

/// `print/retry-after-http-date-and-sixty.json` (evidence 3f38301a-c57b-459b-bbe5-4e8c2c58681a): an
/// HTTP-date is not read, so the backoff sets the wait, even for a date two minutes ahead;
/// `retry-after: 60` and `60.5` are waited for, 60-75 s, and stream-json announces such a wait
/// three times, with the time left every 30 s.
#[test]
fn retry_after_as_an_http_date_is_ignored_and_sixty_seconds_is_waited_for() {
    let fixture = common::fixture("print/retry-after-http-date-and-sixty.json");
    let names: Vec<&str> = fixture["variants"]
        .array()
        .iter()
        .map(|variant| variant["variant"].str())
        .collect();
    for (variant, run) in run_plans(&fixture, &names) {
        assert_retry_variant(&variant, &run);
        let records = match variant["variant"].str().ends_with("-sj") {
            true => run.records(),
            false => continue,
        };
        // The heartbeats count down from the whole delay by 30 s.
        let delays: Vec<i64> = records
            .iter()
            .filter(|record| record.get("subtype").map(Json::str) == Some("api_retry"))
            .map(|record| record["retry_delay_ms"].integer())
            .collect();
        for pair in delays.windows(2) {
            assert_eq!(pair[0] - pair[1], 30_000, "{delays:?}");
        }
    }
}

/// `print/x-should-retry.json` (evidence 9930ffde-18f1-41c8-a7ac-877ec4171bf4) and
/// `print/x-should-retry-429.json` (evidence a67ddc89-870f-467b-befa-55a157971c80):
/// `x-should-retry: false` on a 500, a 529 or a 429 ends the Turn after one request with no wait
/// and no api_retry record; `true` on a 429 changes nothing.
#[test]
fn x_should_retry_false_ends_the_turn_after_one_request() {
    let fixture = common::fixture("print/x-should-retry.json");
    let names = [
        "500-x-should-retry-false-text",
        "500-x-should-retry-false-sj",
        "529-x-should-retry-false-text",
        "529-x-should-retry-false-sj",
    ];
    for (variant, run) in run_plans(&fixture, &names) {
        assert_retry_variant(&variant, &run);
    }
    let fixture = common::fixture("print/x-should-retry-429.json");
    let names: Vec<&str> = fixture["variants"]
        .array()
        .iter()
        .map(|variant| variant["variant"].str())
        .collect();
    for (variant, run) in run_plans(&fixture, &names) {
        assert_retry_variant(&variant, &run);
    }
}

/// `print/connection-error-before-response.json` (evidence 134efd8f-7755-4aa3-a5cc-6e390e701459)
/// and `print/connection-reset-before-response.json` (evidence
/// b1e1b875-76ba-495b-a7fb-0212530b902d): a connection closed or reset before the status line is
/// retried like a 529, two such failures then the reply exit 0, and eleven end the Turn with
/// 'API Error: Connection dropped (ECONNRESET). …' and exit 1; stream-json's api_retry records
/// carry no status and the error 'unknown'.
#[test]
fn connections_closed_or_reset_before_the_status_line_are_retried() {
    let fixture = common::fixture("print/connection-reset-before-response.json");
    let names: Vec<&str> = fixture["variants"]
        .array()
        .iter()
        .map(|variant| variant["variant"].str())
        .collect();
    for (variant, run) in run_plans(&fixture, &names) {
        assert_retry_variant(&variant, &run);
    }
}

/// A loopback port that refuses every connection while the returned pair lives: the client end of
/// a connection the test holds. Nothing listens on it, and the system hands a port in use to no
/// other socket that binds port 0, as the mocks of the same run do. A port taken and closed again
/// is free for them: one was handed out again within some 13,000 binds.
fn held_refused_port() -> (u16, std::net::TcpStream, std::net::TcpStream) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    (client.local_addr().unwrap().port(), client, server)
}

/// Whether a connection to `port` on loopback is refused.
fn refused(port: u16) -> bool {
    std::net::TcpStream::connect(("127.0.0.1", port))
        .is_err_and(|error| error.kind() == std::io::ErrorKind::ConnectionRefused)
}

/// `print/connection-error-before-response.json`, refused: nothing listens on the port, so no
/// request arrives; each of the 11 attempts is refused and the Turn ends with 'API Error:
/// Connection refused — a firewall or proxy may be blocking it (ECONNREFUSED)' and exit 1, after
/// ten api_retry records with no status and the error 'unknown', the synthetic assistant record
/// and the error result.
#[test]
fn a_refused_connection_is_retried_ten_times() {
    let fixture = common::fixture("print/connection-error-before-response.json");
    let (port, _client, _server) = held_refused_port();
    assert!(refused(port), "port {port} before the runs");
    thread::scope(|scope| {
        let runs: Vec<_> = ["refused-text", "refused-sj"]
            .iter()
            .map(|name| {
                let variant = variant(&fixture, name);
                let fixture = &fixture;
                scope.spawn(move || {
                    let dirs = FreshDirs::new();
                    let argv = variant["argv"].strings();
                    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
                    let mut command = command(&dirs, &argv);
                    command.env("ANTHROPIC_BASE_URL", format!("http://127.0.0.1:{port}"));
                    let started = Instant::now();
                    let output = feed(&mut command, fixture["stdinUtf8"].str());
                    (variant, output, started.elapsed(), dirs)
                })
            })
            .collect();
        for run in runs {
            let (variant, output, took, dirs) = run.join().unwrap();
            let name = variant["variant"].str();
            let expected = &variant["expected"];
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(output.stderr.is_empty(), "{name}");
            assert_eq!(output.status.code(), Some(1), "{name}");
            // The ten waits add up to 159.5-199.4 s by the rule.
            assert!(took >= Duration::from_millis(159_500), "{name}: {took:?}");
            if let Some(text) = expected.get("stdoutUtf8") {
                assert_eq!(stdout, text.str(), "{name}");
                continue;
            }
            let records = records(&stdout);
            let templates = expected["records"].array();
            assert_eq!(
                records.len(),
                templates.len(),
                "{name}: {:?}",
                kinds(&records)
            );
            assert_one_session(&records);
            let workspace = dirs.workspace.to_string_lossy().into_owned();
            for (record, template) in records.iter().zip(templates) {
                let template = resolve_template(template, 0, port);
                assert_like(record, &template, "", &workspace, &no_extra);
            }
        }
    });
    assert!(refused(port), "port {port} after the runs");
}

/// `print/retry-notice-terminal-stderr.json`, 529x3, with stderr piped (evidence
/// 5d437463-f5b5-4284-8e18-85c590e08275): a third 529 in a row ends the Turn after three requests
/// with the repeated-529 message on stdout and exit 1, and two 529s and then the reply exit 0.
#[test]
fn three_529s_in_a_row_end_the_turn() {
    let fixture = common::fixture("print/retry-notice-terminal-stderr.json");
    for (name, plan) in [
        ("529x3", &["status:529", "status:529", "status:529"][..]),
        ("529x2", &["status:529", "status:529"][..]),
    ] {
        let expected = &variant(&fixture, name)["expected"];
        let mut mock = vec!["--target-model", MODEL];
        for step in plan {
            mock.extend(["--respond", step]);
        }
        mock.extend(["--respond", "reply:Hello world."]);
        let run = Run::new(&["-p", "Say hello."], "", &mock, &[]);
        let stdout = expected["stdoutFileUtf8"]
            .str()
            .replace("{mockHostPort}", &format!("127.0.0.1:{}", run.port));
        assert_eq!(run.stdout, stdout, "{name}");
        assert_eq!(run.stderr, "", "{name}");
        assert_eq!(
            run.code,
            Some(expected["exitCode"].integer() as i32),
            "{name}"
        );
        assert_eq!(
            run.requests.len(),
            expected["providerRequests"].integer() as usize,
            "{name}"
        );
        assert_identical_requests(&run, name);
    }
}

/// `print/stream-json-model-change-records.json`, "three 529s, then the fallback model" (evidence
/// 98d2355d-358f-423d-9d2e-8fef50e11cf1): the switch writes system/model_fallback after the two
/// retries' records and before the fallback Model's assistant record, with the recorded keys in
/// their order. The content names Models by the comparator's catalog, so it is compared by type.
#[test]
fn a_fallback_after_three_529s_writes_model_fallback() {
    let fixture = common::fixture("print/stream-json-model-change-records.json");
    let case = &fixture["expected"]["cases"][0];
    let expected = &case["expected"];
    let run = Run::new(
        &case["argv"].strings(),
        "",
        &["--respond", "status:529"].repeat(3),
        &[],
    );
    assert_eq!(run.code, Some(expected["exitCode"].integer() as i32));
    assert_eq!(run.stderr, expected["stderrUtf8"].str());
    let records = run.records();
    assert_eq!(kinds(&records), expected["stdoutKinds"].strings());
    let record = &records[3];
    let template = &expected["records"][0];
    let Json::Object(members) = template else {
        panic!("not a record: {template:?}")
    };
    assert!(matches!(record["content"], Json::String(_)), "{record:?}");
    let template = Json::Object(
        members
            .iter()
            .map(|(name, value)| match name.as_str() {
                "content" => (name.clone(), record["content"].clone()),
                _ => (name.clone(), value.clone()),
            })
            .collect(),
    );
    assert_like(record, &template, "", "", &no_extra);
}

/// `print/connection-reset-after-response-start.json` (evidence
/// a0a55cfb-ac31-4603-93c2-8e09bb532611): a connection reset or closed right after the status line
/// and headers, before message_start, carries no response content, so ADR 0009 retries it as the
/// comparator does (dropped-stream.json's boundary): one cut and then the reply exit 0 with no
/// extra usage; eleven cuts are followed by one request without streaming to the same
/// destination, and when that fails too the Turn ends with the dropped-connection message.
#[test]
fn a_cut_after_the_status_line_is_retried_and_then_sent_once_without_streaming() {
    let fixture = common::fixture("print/connection-reset-after-response-start.json");
    let short = [
        "reset-after-status-line-then-reply-text",
        "reset-after-status-line-then-reply-sj",
        "close-after-status-line-then-reply-text",
        "close-after-status-line-then-reply-sj",
    ];
    let every = [
        "reset-after-status-line-on-every-attempt-text",
        "reset-after-status-line-on-every-attempt-sj",
    ];
    let names: Vec<&str> = short.iter().chain(&every).copied().collect();
    // Eleven cuts, then a reply to the request without streaming, which the Turn takes; a case
    // the comparator was not measured in after cuts at this point (after-status-line-cut.json).
    let answered = thread::spawn(|| {
        let mut mock = vec!["--target-model", MODEL];
        for _ in 0..11 {
            mock.extend(["--respond", "reset:0"]);
        }
        mock.extend(["--respond", "reply:Hello world."]);
        Run::new(&["-p"], "Say hello.\n", &mock, &[])
    });
    for (variant, run) in run_plans(&fixture, &names) {
        let name = variant["variant"].str();
        if short.contains(&name) {
            assert_retry_variant(&variant, &run);
            continue;
        }
        // Eleven streaming attempts, byte for byte, then the same request without streaming.
        let expected = &variant["expected"];
        assert_eq!(run.stderr, "", "{name}");
        assert_eq!(run.code, Some(1), "{name}");
        assert_eq!(run.requests.len(), 12, "{name}");
        let bodies = run.bodies();
        for body in &bodies[1..11] {
            assert_eq!(body, &bodies[0], "{name}");
        }
        // The same headers, but for the length of the longer body.
        let headers = |request: &Json| -> Vec<Json> {
            request["headers"]
                .array()
                .iter()
                .filter(|header| header[0].str() != "Content-Length")
                .cloned()
                .collect()
        };
        assert_eq!(
            headers(&run.requests[11]),
            headers(&run.requests[0]),
            "{name}"
        );
        let mut unstreamed = bodies[0].clone();
        set(&mut unstreamed, &["stream"], Json::Bool(false));
        assert_eq!(bodies[11], unstreamed, "{name}");
        let gaps = request_gaps(&run);
        assert!(
            gaps[10] < 500,
            "{name}: the request without streaming waited {gaps:?}"
        );
        if let Some(stdout) = expected.get("stdoutUtf8") {
            assert_eq!(run.stdout, stdout.str(), "{name}");
            continue;
        }
        let records = run.records();
        let templates = expected["records"].array();
        assert_eq!(
            records.len(),
            templates.len(),
            "{name}: {:?}",
            kinds(&records)
        );
        let workspace = run.dirs.workspace.to_string_lossy().into_owned();
        for (record, template) in records.iter().zip(templates) {
            let template = resolve_template(template, 12, run.port);
            assert_like(record, &template, "", &workspace, &no_extra);
        }
    }
    let run = answered.join().unwrap();
    assert_eq!(
        (run.stdout.as_str(), run.stderr.as_str(), run.code),
        ("Hello world.\n", "", Some(0))
    );
    assert_eq!(run.requests.len(), 12);
    assert!(!run.bodies()[11]["stream"].bool());
}

/// Prefer Messages, falling back to the first available format (ADR 0080).
#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn stream_json_against_opencode_free() {
    live(
        &["-p", "--output-format", "stream-json", "--verbose"],
        "Reply with one line.\n",
        1,
    );
}

/// Two user records produce two Turns in one Session. Prefer Messages,
/// falling back to the first available format.
#[test]
#[ignore = "live lane: needs network access to OpenCode Free"]
fn stream_json_input_against_opencode_free() {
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
    live(&argv, &stdin, 2);
}

fn live(argv: &[&str], stdin: &str, turns: usize) {
    let models = common::live::FreeModels::fetch();
    let model = models.pick("messages", None);
    let dirs = FreshDirs::new();
    let mut command = dirs.command(argv);
    command.args(["--model", &format!("opencode-free::{model}")]);
    let stdout = common::live::stdout(feed(&mut command, stdin));
    assert_live_turns(&records(&stdout), turns, model);
}

fn assert_live_turns(records: &[Json], turns: usize, model: &str) {
    let mut rest = records;
    for turn in 0..turns {
        let end = rest
            .iter()
            .position(|record| record["type"].str() == "result")
            .unwrap_or_else(|| panic!("no result for Turn {turn}: {:?}", kinds(rest)));
        assert_eq!(kinds(&rest[..1]), ["system/init"], "Turn {turn}");
        assert_eq!(rest[0]["model"].str(), model);
        let mut text = false;
        for record in &rest[1..end] {
            if record["type"].str() == "system" {
                assert_eq!(record["subtype"].str(), "thinking_tokens");
                continue;
            }
            assert_eq!(record["type"].str(), "assistant", "{record:?}");
            for block in record["message"]["content"].array() {
                match block["type"].str() {
                    "thinking" => {}
                    "text" => text |= !block["text"].str().trim().is_empty(),
                    _ => panic!("unexpected assistant block: {block:?}"),
                }
            }
        }
        assert!(text, "no assistant text for Turn {turn}: {:?}", kinds(rest));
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

/// The comparator's built-in helper model, which the summary fixture's helper requests name; a
/// run of Ryuzi names it with `ANTHROPIC_SMALL_FAST_MODEL` (ADR 0042).
const HELPER_MODEL: &str = "claude-haiku-5-5";

/// A queued mock script of one reply that stops for tool use: an optional text block `lead`,
/// the `calls` (ID, tool name, input as JSON text) and an optional text block `trail`, in that
/// order.
fn batch_script(
    message: &str,
    lead: Option<&str>,
    calls: &[(&str, &str, String)],
    trail: Option<&str>,
) -> String {
    let mut events = vec![format!(
        r#"{{"type":"message_start","message":{{"id":"{message}","type":"message","role":"assistant","model":"{{{{model}}}}","content":[],"stop_reason":null,"stop_sequence":null,"usage":{{"input_tokens":12,"output_tokens":1}}}}}}"#
    )];
    let text = |events: &mut Vec<String>, index: usize, text: &str| {
        events.push(format!(
            r#"{{"type":"content_block_start","index":{index},"content_block":{{"type":"text","text":""}}}}"#
        ));
        events.push(format!(
            r#"{{"type":"content_block_delta","index":{index},"delta":{{"type":"text_delta","text":{}}}}}"#,
            quote(text)
        ));
        events.push(format!(
            r#"{{"type":"content_block_stop","index":{index}}}"#
        ));
    };
    let mut index = 0;
    if let Some(lead) = lead {
        text(&mut events, index, lead);
        index += 1;
    }
    for (id, name, input) in calls {
        events.push(format!(
            r#"{{"type":"content_block_start","index":{index},"content_block":{{"type":"tool_use","id":"{id}","name":"{name}","input":{{}}}}}}"#
        ));
        events.push(format!(
            r#"{{"type":"content_block_delta","index":{index},"delta":{{"type":"input_json_delta","partial_json":{}}}}}"#,
            quote(input)
        ));
        events.push(format!(
            r#"{{"type":"content_block_stop","index":{index}}}"#
        ));
        index += 1;
    }
    if let Some(trail) = trail {
        text(&mut events, index, trail);
    }
    events.push(
        r#"{"type":"message_delta","delta":{"stop_reason":"tool_use","stop_sequence":null},"usage":{"output_tokens":5}}"#
            .to_owned(),
    );
    events.push(r#"{"type":"message_stop"}"#.to_owned());
    events
        .iter()
        .map(|data| {
            let kind = Json::parse(&data.replace("{{model}}", "m"))["type"]
                .str()
                .to_owned();
            format!("event: {kind}\ndata: {data}\n\n")
        })
        .collect()
}

/// Runs a case of `print/stream-json-tool-use-summary.json`: its files in a fresh workspace, its
/// queue as the case's `mock` describes it, and its variables under Ryuzi's names (ADR 0004),
/// with [`HELPER_MODEL`] as the helper Model. Other requests than the main Model's get `ok`.
fn summary_run(case: &Json) -> Run {
    let dirs = FreshDirs::new();
    let Json::Object(files) = &case["files"] else {
        panic!("no files: {case:?}")
    };
    for (name, content) in files {
        fs::write(dirs.workspace.join(name), content.str()).unwrap();
    }
    let read = |id: &'static str, name: &str| {
        let path = dirs.workspace.join(name).to_string_lossy().into_owned();
        (id, "Read", format!("{{\"file_path\":{}}}", quote(&path)))
    };
    let both = [read("toolu_a1", "alpha.txt"), read("toolu_b2", "beta.txt")];
    let mut scripts = match case["name"].str() {
        "two calls in one batch, with the variable"
        | "two calls in one batch, without the variable" => {
            vec![batch_script("msg_batch", None, &both, None)]
        }
        "the batch's reply ends with text after the two calls" => vec![batch_script(
            "msg_batch",
            None,
            &both,
            Some("Checking the notes for the release."),
        )],
        "the batch's reply starts with text before the two calls" => vec![batch_script(
            "msg_batch",
            Some("Reading both notes now."),
            &both,
            None,
        )],
        "two batches in one Turn" => vec![
            batch_script("msg_batch", None, &both, None),
            batch_script("msg_batch2", None, &[read("toolu_c3", "alpha.txt")], None),
        ],
        other => panic!("no queue for {other}"),
    };
    scripts.push(common::mock::text_script("msg_done", "Both notes read."));
    let mut mock = ["--target-model", MODEL, "--reply", "ok"]
        .map(str::to_owned)
        .to_vec();
    for (index, script) in scripts.iter().enumerate() {
        let path = dirs.harness().join(format!("queue-{index}.sse"));
        fs::write(&path, script).unwrap();
        mock.push("--queue-events".to_owned());
        mock.push(path.to_string_lossy().into_owned());
    }
    let mock: Vec<&str> = mock.iter().map(String::as_str).collect();
    let provider = MockProvider::start_with(dirs.harness(), &mock);
    let argv = case["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut command = command(&dirs, &argv);
    command
        .env("ANTHROPIC_BASE_URL", provider.base_url())
        .env("ANTHROPIC_SMALL_FAST_MODEL", HELPER_MODEL);
    let Json::Object(env) = &case["env"] else {
        panic!("no env: {case:?}")
    };
    for (name, value) in env {
        command.env(name.replace("CLAUDE_CODE_", "RYUZI_"), value.str());
    }
    let output = feed(&mut command, "");
    let port = provider.port();
    let log = provider.finish_log();
    Run {
        stdout: String::from_utf8(output.stdout).expect("UTF-8 stdout"),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        code: output.status.code(),
        requests: log
            .iter()
            .filter(|record| record["type"].str() == "request")
            .cloned()
            .collect(),
        log,
        port,
        dirs,
    }
}

/// The text of a request's user messages, joined.
fn user_text(body: &Json) -> String {
    let mut text = String::new();
    for message in body["messages"].array() {
        if message["role"].str() != "user" {
            continue;
        }
        match &message["content"] {
            Json::String(line) => text.push_str(line),
            content => {
                for block in content.array() {
                    if let Some(Json::String(line)) = block.get("text") {
                        text.push_str(line);
                    }
                }
            }
        }
        text.push('\n');
    }
    text
}

/// The result `body` sends back for the latest call of `name` with `input`: its tool_result
/// content as text.
fn sent_result(body: &Json, name: &str, input: &Json) -> String {
    let blocks: Vec<&Json> = body["messages"]
        .array()
        .iter()
        .filter_map(|message| match &message["content"] {
            Json::Array(blocks) => Some(blocks),
            _ => None,
        })
        .flatten()
        .collect();
    let call = blocks
        .iter()
        .rev()
        .find(|block| {
            block["type"].str() == "tool_use"
                && block["name"].str() == name
                && &block["input"] == input
        })
        .unwrap_or_else(|| panic!("no call of {name} with {input:?}"));
    let result = blocks
        .iter()
        .find(|block| {
            block["type"].str() == "tool_result" && block["tool_use_id"].str() == call["id"].str()
        })
        .expect("the call's result");
    match &result["content"] {
        Json::String(text) => text.clone(),
        parts => parts
            .array()
            .iter()
            .filter_map(|part| part.get("text").map(|text| text.str().to_owned()))
            .collect(),
    }
}

/// Checks one case of `print/stream-json-tool-use-summary.json` against Ryuzi's run: exit status,
/// stderr and the record kinds in order; each tool_use_summary record in full, with the recorded
/// keys in their order; the number and Models of the requests; and the facts of each helper
/// request, not its words (ADR 0079): each call's tool name, input and the result the next main
/// request sends back, in call order, the last assistant text when one was recorded and none
/// otherwise, and the number of tools offered.
fn assert_summary_case(case: &Json) {
    let name = case["name"].str();
    let expected = &case["expected"];
    let run = summary_run(case);
    assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
    assert_eq!(
        run.code,
        Some(expected["exitCode"].integer() as i32),
        "{name}"
    );
    let records = run.records();
    assert_eq!(kinds(&records), expected["stdoutKinds"].strings(), "{name}");
    let summaries: Vec<&Json> = records
        .iter()
        .filter(|record| record["type"].str() == "tool_use_summary")
        .collect();
    let templates = expected["records"].array();
    assert_eq!(summaries.len(), templates.len(), "{name}");
    for (record, template) in summaries.iter().zip(templates) {
        assert_like(record, template, "", "", &no_extra);
        assert_eq!(record["session_id"], records[0]["session_id"], "{name}");
    }
    let wanted = expected["requests"].array();
    let bodies = run.bodies();
    let models: Vec<&str> = bodies.iter().map(|body| body["model"].str()).collect();
    let recorded: Vec<&str> = wanted
        .iter()
        .map(|request| request["model"].str())
        .collect();
    assert_eq!(models, recorded, "{name}");
    let Json::Object(usage) = &records.last().unwrap()["modelUsage"] else {
        panic!("{name}: expected usage by Model")
    };
    let keys: Vec<_> = usage.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, expected["modelUsageKeys"].strings(), "{name}");
    let workspace = quote(&run.dirs.workspace.to_string_lossy());
    let workspace = &workspace[1..workspace.len() - 1];
    for (index, (body, request)) in bodies.iter().zip(wanted).enumerate() {
        if request["kind"].str() != "helper" {
            continue;
        }
        let next = bodies[index + 1..]
            .iter()
            .find(|body| body["model"].str() == MODEL)
            .expect("a main request after the helper's");
        let text = user_text(body);
        let mut from = 0;
        for tool in request["tools"].array() {
            let recorded = tool["input"].to_text();
            let input = if cfg!(windows) {
                recorded
            } else {
                recorded.replace(r"{workspace}\\", "{workspace}/")
            };
            let input = Json::parse(&input.replace("{workspace}", workspace));
            let output = sent_result(next, tool["name"].str(), &input);
            for fact in [tool["name"].str().to_owned(), input.to_text(), output] {
                let at = text[from..].find(&fact).unwrap_or_else(|| {
                    panic!("{name}: request {index} lacks {fact:?} after byte {from}: {text:?}")
                });
                from += at + fact.len();
            }
        }
        match &request["lastAssistantText"] {
            Json::String(last) => assert!(text.contains(last.as_str()), "{name}: no {last:?}"),
            _ => {
                for other in [
                    "Reading both notes now.",
                    "Checking the notes for the release.",
                ] {
                    assert!(!text.contains(other), "{name}: {other:?} sent");
                }
            }
        }
        let offered = body.get("tools").map_or(0, |tools| tools.array().len());
        assert_eq!(offered as i64, request["toolsOffered"].integer(), "{name}");
    }
}

/// `print/stream-json-tool-use-summary.json` (evidence 60b6f335-d5ad-46e6-bbab-878de52b81e1), the
/// cases with the variable: after each batch of tool calls the helper Model is asked for a summary
/// of the batch's calls, results and last assistant text before the next main request, and its
/// answer is written as a tool_use_summary record after the next reply's assistant records.
#[test]
fn tool_use_summaries_with_the_variable_as_recorded() {
    let fixture = common::fixture("print/stream-json-tool-use-summary.json");
    let with: Vec<&Json> = fixture["expected"]["cases"]
        .array()
        .iter()
        .filter(|case| case["env"] != Json::Object(vec![]))
        .collect();
    assert_eq!(with.len(), 4);
    for case in with {
        assert_summary_case(case);
    }
}

/// The same fixture's case without the variable: no helper request and no tool_use_summary
/// record.
#[test]
fn no_tool_use_summary_without_the_variable() {
    let fixture = common::fixture("print/stream-json-tool-use-summary.json");
    let case = &fixture["expected"]["cases"][1];
    assert_eq!(case["env"], Json::Object(vec![]));
    assert_summary_case(case);
}

/// The cases of `print/stream-json-session-state-records.json` named `names`.
fn session_state_cases<'a>(fixture: &'a Json, names: &[&str]) -> Vec<&'a Json> {
    let cases = fixture["expected"]["cases"].array();
    names
        .iter()
        .map(|name| {
            cases
                .iter()
                .find(|case| case["name"].str() == *name)
                .unwrap_or_else(|| panic!("no case {name}"))
        })
        .collect()
}

/// Checks a run of the fixture's `case`: its exit status, stderr and record kinds, and each
/// record of a subtype the fixture lists, in order, like the recorded one.
fn assert_session_state_case(fixture: &Json, case: &Json, run: &Run) {
    let name = case["name"].str();
    let expected = &case["expected"];
    assert_eq!(
        run.code,
        Some(expected["exitCode"].integer() as i32),
        "{name}: {}",
        run.stderr
    );
    assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
    let records = run.records();
    assert_eq!(kinds(&records), expected["stdoutKinds"].strings(), "{name}");
    let listed = names(&fixture["subtypes"]);
    let actual: Vec<&Json> = records
        .iter()
        .filter(|record| {
            record
                .get("subtype")
                .is_some_and(|s| listed.contains(&s.str()))
        })
        .collect();
    let recorded = expected["records"].array();
    assert_eq!(actual.len(), recorded.len(), "{name}: {actual:?}");
    let workspace = run.dirs.workspace.display().to_string();
    for (actual, template) in actual.into_iter().zip(recorded) {
        assert_like(actual, template, "", &workspace, &no_extra);
    }
    assert_one_session(&records);
}

/// The fixture's variables with Ryuzi's names (ADR 0004).
fn ryuzi_env(case: &Json) -> Vec<(String, String)> {
    let Json::Object(env) = &case["env"] else {
        panic!("no env: {case:?}")
    };
    env.iter()
        .map(|(name, value)| {
            let name = name
                .strip_prefix("CLAUDE_CODE_")
                .unwrap_or_else(|| panic!("not a comparator variable: {name}"));
            (format!("RYUZI_{name}"), value.str().to_owned())
        })
        .collect()
}

/// `print/stream-json-session-state-records.json`, the switch cases and the Session name cases:
/// system/session_state_changed `running` before system/init and `idle` after the result when
/// `RYUZI_EMIT_SESSION_STATE_EVENTS` is set, with `sdk_host_only` when only
/// `RYUZI_SDK_READS_SESSION_STATE` is, none with neither; system/session_title_changed first for
/// a Session named by `--name`.
#[test]
fn session_state_and_title_records_as_recorded() {
    let fixture = common::fixture("print/stream-json-session-state-records.json");
    let names = ["neither", "name", "emit", "sdk", "both", "name-emit"];
    for case in session_state_cases(&fixture, &names) {
        let env = ryuzi_env(case);
        let env: Vec<(&str, &str)> = env.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        let run = Run::prepared(&case["argv"].strings(), &[], &[], &env, &|_| {});
        assert_session_state_case(&fixture, case, &run);
    }
}

/// A Read call between replies adds no Session state transition.
#[test]
fn session_state_during_read_as_recorded() {
    let fixture = common::fixture("print/stream-json-session-state-records.json");
    let case = session_state_cases(&fixture, &["emit-read"])[0];
    let env = ryuzi_env(case);
    let env: Vec<(&str, &str)> = env.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    let run = Run::prepared(
        &case["argv"].strings(),
        &["--queue-events", "{dir}/read.sse", "--reply", "Done."],
        &[],
        &env,
        &|dirs| {
            let file = dirs.workspace.join("README.md");
            fs::write(&file, "hello\n").unwrap();
            let input = format!(r#"{{"file_path":{}}}"#, quote(file.to_str().unwrap()));
            let read = common::mock::tool_use_script("msg_read", "toolu_read1", "Read", &input);
            fs::write(dirs.harness().join("read.sse"), read).unwrap();
        },
    );
    assert_session_state_case(&fixture, case, &run);
    let bodies = run.bodies();
    let result = &bodies[1]["messages"].array().last().unwrap()["content"][0];
    assert!(result["content"].str().contains("hello"));
}

/// Seeds the fixture's repository with two commits on main, a diverging feature branch and
/// the bare remote `../origin.git`. `feature` selects the feature branch.
#[cfg(windows)]
fn seed_repository(dirs: &FreshDirs, feature: bool) {
    use std::os::windows::process::CommandExt;
    let path = std::env::var_os("PATH").unwrap();
    let program = std::env::split_paths(&path)
        .map(|dir| dir.join("git.exe"))
        .find(|git| git.is_file())
        .expect("git on PATH");
    let git = |args: &[&str]| {
        let run = dirs
            .command_of(&program, args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "NUL")
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(run.status.success(), "{args:?}: {run:?}");
    };
    let write = |name: &str, text: &str| fs::write(dirs.workspace.join(name), text).unwrap();
    git(&["init", "-q", "--bare", "-b", "main", "../origin.git"]);
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.name", "Probe"]);
    git(&["config", "user.email", "probe@example.invalid"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["remote", "add", "origin", "../origin.git"]);
    for (branch, file, message) in [
        (None, "a.txt", "first"),
        (Some("-b"), "f.txt", "feature"),
        (Some("main"), "m.txt", "main"),
    ] {
        match branch {
            Some("-b") => git(&["checkout", "-q", "-b", "feature"]),
            Some(branch) => git(&["checkout", "-q", branch]),
            None => {}
        }
        write(file, &format!("{}\n", &file[..1]));
        git(&["add", file]);
        git(&["commit", "-q", "-m", message]);
    }
    if feature {
        git(&["checkout", "-q", "feature"]);
    }
}

/// `print/stream-json-session-state-records.json`, the shell cases: a Bash call that pushes,
/// merges, rebases or commits writes system/vcs_state_changed after the call's assistant record
/// and before its user record, with the recorded kind, the branch of a push or a commit, and the
/// working folder. Bash is allowed by `--allowedTools` where the comparator's case allowed it in
/// its local settings.
#[cfg(windows)]
#[test]
fn shell_commands_that_change_the_repository_write_vcs_state_changed() {
    let fixture = common::fixture("print/stream-json-session-state-records.json");
    for case in session_state_cases(&fixture, &["push", "merge", "rebase", "commit"]) {
        let name = case["name"].str();
        let command = quote(case["command"].str());
        let input = format!(r#"{{"command":{command},"description":"Run git"}}"#);
        let script = common::mock::tool_use_script("msg_vcs", "toolu_vcs1", "Bash", &input);
        let mut argv = case["argv"].strings();
        argv.extend(["--allowedTools".to_owned(), "Bash".to_owned()]);
        let run = Run::prepared(
            &argv,
            &["--queue-events", "{dir}/vcs.sse", "--respond", "reply"],
            &[("vcs.sse", &script)],
            &[],
            &|dirs| seed_repository(dirs, name == "rebase"),
        );
        assert_session_state_case(&fixture, case, &run);
        assert_eq!(run.dirs.ssh_log(), "", "git tried ssh");
    }
}

/// The case of `print/stream-json-plugin-install.json` named `name`.
fn plugin_install_case<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["expected"]["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

/// Checks a stream-json launch against `expected` of `print/stream-json-plugin-install.json`: its
/// record kinds, each record of a subtype the fixture lists, in order, like the recorded one, and
/// the result, from the first record on (sync-simple's first is system/ui_invalidate).
fn assert_plugin_install_launch(fixture: &Json, name: &str, expected: &Json, stdout: &str) {
    let Json::Object(subtypes) = &fixture["subtypes"] else {
        panic!("no subtypes")
    };
    let listed: Vec<&str> = subtypes.iter().map(|(name, _)| name.as_str()).collect();
    let records = records(stdout);
    let recorded = expected["records"].array();
    assert_eq!(kinds(&records), expected["stdoutKinds"].strings(), "{name}");
    let actual: Vec<&Json> = records
        .iter()
        .filter(|record| {
            record
                .get("subtype")
                .is_some_and(|s| listed.contains(&s.str()))
        })
        .collect();
    assert_eq!(actual.len(), recorded.len(), "{name}: {actual:?}");
    for (actual, template) in actual.into_iter().zip(recorded) {
        assert_like(actual, template, "", "", &no_extra);
    }
    let result = records
        .iter()
        .rfind(|record| record["type"].str() == "result");
    let result = result.unwrap_or_else(|| panic!("{name}: no result"));
    for key in ["subtype", "is_error", "num_turns"] {
        assert_eq!(result[key], expected["result"][key], "{name}: {key}");
    }
    assert_one_session(&records);
}

/// `print/stream-json-plugin-install.json` (evidence 360e3756-1840-466d-8b50-f3f65af4252c), the
/// stream-json cases Ryuzi runs: with `RYUZI_SYNC_PLUGIN_INSTALL` truthy, system/plugin_install
/// `started` and `completed` come before system/init, around the Session's title and running
/// state; none without it, with `0`, or in simple mode (`RYUZI_SIMPLE`). No marketplace is
/// configured, so nothing is fetched.
#[test]
fn plugin_install_records_as_recorded() {
    let fixture = common::fixture("print/stream-json-plugin-install.json");
    let names = [
        "sync",
        "unset",
        "sync-true",
        "sync-yes",
        "sync-zero",
        "sync-simple",
        "sync-simple-zero",
        "sync-name-emit",
    ];
    for name in names {
        let case = plugin_install_case(&fixture, name);
        let env = ryuzi_env(case);
        let env: Vec<(&str, &str)> = env.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        let run = Run::prepared(&case["argv"].strings(), &[], &[], &env, &|_| {});
        let expected = &case["expected"];
        assert_eq!(
            run.code,
            Some(expected["exitCode"].integer() as i32),
            "{name}: {}",
            run.stderr
        );
        assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
        assert_plugin_install_launch(&fixture, name, expected, &run.stdout);
        assert_eq!(run.requests.len(), 1, "{name}");
    }
}

/// The same fixture's cases without plugin_install records: json output, and `--bare` with and
/// without the variable (Ryuzi does not take `--bare` yet; its minimal mode is f10's R75).
#[test]
fn no_plugin_install_in_json_output_or_with_bare() {
    let fixture = common::fixture("print/stream-json-plugin-install.json");
    for name in ["sync-json", "sync-bare", "bare"] {
        let case = plugin_install_case(&fixture, name);
        let expected = &case["expected"];
        let kinds = expected["stdoutKinds"].strings();
        assert!(
            !kinds.contains(&"system/plugin_install".to_owned()),
            "{name}"
        );
        let env = ryuzi_env(case);
        let env: Vec<(&str, &str)> = env.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
        let run = Run::prepared(&case["argv"].strings(), &[], &[], &env, &|_| {});
        assert!(
            !run.stdout.contains("plugin_install"),
            "{name}: {}",
            run.stdout
        );
        if name == "sync-json" {
            assert_eq!(run.code, Some(0), "{}", run.stderr);
            assert_eq!(run.stderr, expected["stderrUtf8"].str());
            assert_eq!(Json::parse(&run.stdout)["subtype"].str(), "success");
        }
    }
}

/// The task cases of `print/stream-json-plugin-install.json`: two TaskCreate calls, with or
/// without an explicit TaskUpdate, then a resumed Turn. No launch writes
/// system/task_list_statuses, and the task tools answer as recorded.
#[test]
fn no_task_list_statuses_around_task_calls_as_recorded() {
    const ID: &str = "44e454d0-2b24-4600-841b-ffe4881e4b95";
    let fixture = common::fixture("print/stream-json-plugin-install.json");
    for name in ["tasks-no-update", "tasks-update"] {
        let case = plugin_install_case(&fixture, name);
        let dirs = FreshDirs::new();
        let mut scripts: Vec<String> = case["calls"]
            .array()
            .iter()
            .map(|call| {
                let id = call["id"].str();
                let input = call["input"].to_text();
                common::mock::tool_use_script(&format!("msg_{id}"), id, call["name"].str(), &input)
            })
            .collect();
        scripts.push(common::mock::text_script("msg_tk_done", "TK-DONE"));
        let mut mock = Vec::new();
        for (index, script) in scripts.iter().enumerate() {
            let path = dirs.harness().join(format!("queue-{index}.sse"));
            fs::write(&path, script).unwrap();
            mock.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        mock.extend(["--reply".to_owned(), "ok".to_owned()]);
        let mock: Vec<&str> = mock.iter().map(String::as_str).collect();
        let provider = MockProvider::start_with(dirs.harness(), &mock);
        let env = ryuzi_env(case);
        for launch in case["launches"].array() {
            let argv: Vec<String> = launch["argv"]
                .strings()
                .into_iter()
                .map(|word| word.replace("{givenSessionId}", ID))
                .collect();
            let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
            let mut command = command(&dirs, &argv);
            command
                .env("ANTHROPIC_BASE_URL", provider.base_url())
                .envs(env.iter().map(|(n, v)| (n.as_str(), v.as_str())));
            let output = feed(&mut command, "");
            let expected = &launch["expected"];
            let stdout = String::from_utf8(output.stdout).unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(
                output.status.code(),
                Some(expected["exitCode"].integer() as i32),
                "{name}: {stderr}"
            );
            assert_eq!(stderr, expected["stderrUtf8"].str(), "{name}");
            assert_plugin_install_launch(&fixture, name, expected, &stdout);
            // The task tools' results; ToolSearch's, recorded as blocks, are not compared.
            let recorded: Vec<(String, String)> =
                expected.get("toolResults").map_or(vec![], |results| {
                    results
                        .array()
                        .iter()
                        .filter(|result| !result["content"].str().starts_with('('))
                        .map(|result| {
                            let id = result["tool_use_id"].str().to_owned();
                            (id, result["content"].str().to_owned())
                        })
                        .collect()
                });
            let results: Vec<(String, String)> = records(&stdout)
                .iter()
                .filter(|record| record["type"].str() == "user")
                .flat_map(|record| record["message"]["content"].array().to_vec())
                .filter(|block| {
                    let id = block["tool_use_id"].str();
                    recorded.iter().any(|(recorded, _)| recorded == id)
                })
                .map(|block| {
                    let id = block["tool_use_id"].str().to_owned();
                    (id, block["content"].str().to_owned())
                })
                .collect();
            assert_eq!(results, recorded, "{name}");
        }
        provider.finish();
    }
}

/// Runs the case of `print/stream-json-ui-invalidate.json` named `name` with its variables under
/// Ryuzi's names, its stdin records, and the recorded replies.
fn ui_invalidate_run<'a>(fixture: &'a Json, name: &str) -> (&'a Json, Run) {
    let case = fixture["expected"]["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let env = ryuzi_env(case);
    let env: Vec<(&str, &str)> = env.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    let stdin: String = case.get("stdin").map_or(String::new(), |records| {
        records.array().iter().map(|r| r.to_text() + "\n").collect()
    });
    let replies = match case.get("stdin") {
        Some(_) => vec!["reply:Mock reply.", "reply:Second reply."],
        None => vec!["reply:Mock reply."],
    };
    let mock: Vec<&str> = replies
        .iter()
        .flat_map(|plan| ["--respond", *plan])
        .collect();
    let argv = case["argv"].strings();
    let run = Run::launch(&argv, &stdin, &mock, &[], Key::Dummy, &env, &|_| {});
    let expected = &case["expected"];
    assert_eq!(
        run.code,
        Some(expected["exitCode"].integer() as i32),
        "{name}: {}",
        run.stderr
    );
    assert_eq!(run.stderr, expected["stderrUtf8"].str(), "{name}");
    (expected, run)
}

/// `print/stream-json-ui-invalidate.json` (evidence 74f53ca5-e1bc-4c4d-a25d-6bbbf1e82b8b), the
/// stream-json cases: in simple mode (`RYUZI_SIMPLE` 1, true, yes or on) one
/// system/ui_invalidate with event ui.render is written just before the first system/init, the
/// first record unless the Session's title and running state come first, and not again for a
/// second Turn of streamed input; none with the variable unset or 0, or for streamed input alone.
#[test]
fn ui_invalidate_records_as_recorded() {
    let fixture = common::fixture("print/stream-json-ui-invalidate.json");
    let Json::Object(subtypes) = &fixture["subtypes"] else {
        panic!("no subtypes")
    };
    let listed: Vec<&str> = subtypes.iter().map(|(name, _)| name.as_str()).collect();
    let names = [
        "simple",
        "sync-simple",
        "simple-true",
        "simple-yes",
        "simple-on",
        "simple-unset",
        "simple-zero",
        "simple-stream-in",
        "stream-in",
        "simple-name-emit",
    ];
    for name in names {
        let (expected, run) = ui_invalidate_run(&fixture, name);
        let records = records(&run.stdout);
        assert_eq!(kinds(&records), expected["stdoutKinds"].strings(), "{name}");
        let actual: Vec<&Json> = records
            .iter()
            .filter(|record| {
                record
                    .get("subtype")
                    .is_some_and(|s| listed.contains(&s.str()))
            })
            .collect();
        let recorded = expected["records"].array();
        assert_eq!(actual.len(), recorded.len(), "{name}: {actual:?}");
        for (actual, template) in actual.into_iter().zip(recorded) {
            assert_like(actual, template, "", "", &no_extra);
        }
        let results: Vec<&Json> = records
            .iter()
            .filter(|record| record["type"].str() == "result")
            .collect();
        let recorded = expected["results"].array();
        assert_eq!(results.len(), recorded.len(), "{name}");
        for (result, recorded) in results.into_iter().zip(recorded) {
            for key in ["subtype", "is_error", "num_turns", "result"] {
                assert_eq!(result[key], recorded[key], "{name}: {key}");
            }
        }
        assert_one_session(&records);
        assert_eq!(run.requests.len(), recorded.len(), "{name}");
    }
}

/// The same fixture's json and text cases in simple mode: the one json result, or the reply
/// alone, with no ui_invalidate anywhere on stdout.
#[test]
fn no_ui_invalidate_in_json_or_text_output() {
    let fixture = common::fixture("print/stream-json-ui-invalidate.json");
    for name in ["simple-json", "simple-text"] {
        let (expected, run) = ui_invalidate_run(&fixture, name);
        assert!(
            !run.stdout.contains("ui_invalidate"),
            "{name}: {}",
            run.stdout
        );
        if let Some(text) = expected.get("stdoutUtf8") {
            assert_eq!(run.stdout, text.str(), "{name}");
            continue;
        }
        assert_eq!(
            run.stdout.matches('\n').count(),
            1,
            "{name}: {}",
            run.stdout
        );
        let result = Json::parse(&run.stdout);
        let kind = format!("{}/{}", result["type"].str(), result["subtype"].str());
        assert_eq!([kind], expected["stdoutKinds"].strings()[..], "{name}");
        for key in ["subtype", "is_error", "num_turns"] {
            assert_eq!(result[key], expected["result"][key], "{name}: {key}");
        }
    }
}

/// A loopback Messages API that refuses every request carrying a picture's bytes for a picture
/// over a many-image limit of 10 pixels, asks to Read `pic.png` of `dirs`' workspace when a
/// request with tools holds no result yet, and answers "Seen." otherwise. Returns its base URL
/// and the bodies of the requests it received. Its thread ends with the test's process.
fn refusing_pictures(dirs: &FreshDirs) -> (String, mpsc::Receiver<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let path = dirs.workspace.join("pic.png");
    // A PNG's signature and an IHDR chunk that says 100 by 100.
    fs::write(
        &path,
        b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x64\0\0\0\x64\x08\x06\0\0\0",
    )
    .unwrap();
    let input = format!(r#"{{"file_path":{}}}"#, quote(&path.to_string_lossy()));
    let (received, requests) = mpsc::channel();
    thread::spawn(move || {
        use std::io::Read as _;
        for socket in listener.incoming() {
            let mut reader = BufReader::new(socket.unwrap());
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some((name, value)) = line.split_once(':') {
                    if name.eq_ignore_ascii_case("content-length") {
                        length = value.trim().parse().unwrap();
                    }
                }
            }
            let mut body = vec![0; length];
            if reader.read_exact(&mut body).is_err() {
                continue;
            }
            let body = String::from_utf8_lossy(&body).into_owned();
            let refused = body.contains(r#""type":"base64""#);
            let read = body.contains(r#""tools":"#) && !body.contains(r#""tool_result""#);
            let _ = received.send(body);
            let event = |name: &str, data: String| format!("event: {name}\ndata: {data}\n\n");
            let (status, kind, answer) = if refused {
                let message =
                    "messages.2.content.0.tool_result.content.0.image.source.base64.data: \
                               At least one of the image dimensions exceed max allowed size for \
                               many-image requests: 10 pixels";
                let answer = format!(
                    r#"{{"type":"error","error":{{"type":"invalid_request_error","message":{}}}}}"#,
                    quote(message)
                );
                ("400 Bad Request", "application/json", answer)
            } else {
                let (block, delta, stop) = match read {
                    true => (
                        r#"{"type":"tool_use","id":"toolu_1","name":"Read","input":{}}"#,
                        format!(
                            r#"{{"type":"input_json_delta","partial_json":{}}}"#,
                            quote(&input)
                        ),
                        "tool_use",
                    ),
                    false => (
                        r#"{"type":"text","text":""}"#,
                        r#"{"type":"text_delta","text":"Seen."}"#.to_owned(),
                        "end_turn",
                    ),
                };
                let answer = [
                    event(
                        "message_start",
                        r#"{"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"claude-opus-5-5","content":[],"stop_reason":null,"usage":{"input_tokens":12,"output_tokens":1}}}"#.to_owned(),
                    ),
                    event(
                        "content_block_start",
                        format!(r#"{{"type":"content_block_start","index":0,"content_block":{block}}}"#),
                    ),
                    event(
                        "content_block_delta",
                        format!(r#"{{"type":"content_block_delta","index":0,"delta":{delta}}}"#),
                    ),
                    event(
                        "content_block_stop",
                        r#"{"type":"content_block_stop","index":0}"#.to_owned(),
                    ),
                    event(
                        "message_delta",
                        format!(r#"{{"type":"message_delta","delta":{{"stop_reason":"{stop}"}},"usage":{{"output_tokens":5}}}}"#),
                    ),
                    event("message_stop", r#"{"type":"message_stop"}"#.to_owned()),
                ]
                .concat();
                ("200 OK", "text/event-stream", answer)
            };
            let socket = reader.get_mut();
            let _ = write!(
                socket,
                "HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n\
                 connection: close\r\n\r\n{answer}",
                answer.len()
            );
        }
    });
    (base, requests)
}

/// The notice print mode writes once a request went again without a picture (chunk-apeq4vjx.js,
/// `lue` and `Vxe`, the wording of a run that is not interactive).
const PICTURE_REMOVED: &str = "API Error: an image in the conversation could not be processed and \
                               was removed. Re-read the file with a different approach if you \
                               still need it.";

/// One stream-json print run of `argv` in `dirs` against `base`: its records.
fn picture_run(dirs: &FreshDirs, base: &str, argv: &[&str]) -> Vec<Json> {
    let format = ["--output-format", "stream-json", "--verbose"];
    let argv: Vec<&str> = argv.iter().copied().chain(format).collect();
    let mut command = command(dirs, &argv);
    command.env("ANTHROPIC_BASE_URL", base);
    let output = feed(&mut command, "");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    records(&stdout)
}

/// The text of each assistant record's first block; empty for a tool use.
fn replies(records: &[Json]) -> Vec<&str> {
    records
        .iter()
        .filter(|record| record["type"].str() == "assistant")
        .map(|record| {
            let block = &record["message"]["content"].array()[0];
            block.get("text").map_or("", Json::str)
        })
        .collect()
}

/// A request refused for a picture over the many-image limit goes again without it, and
/// stream-json then has the reference's notice as a synthetic assistant record after the reply,
/// which stays the run's result (chunk-apeq4vjx.js, `lue`; from the source, not recorded).
#[test]
fn a_request_sent_again_without_a_picture_writes_the_notice_record() {
    let dirs = FreshDirs::new();
    let (base, _requests) = refusing_pictures(&dirs);
    let records = picture_run(&dirs, &base, &["-p", "Look at pic.png."]);
    assert_eq!(replies(&records), ["", "Seen.", PICTURE_REMOVED]);
    let notice = records
        .iter()
        .rfind(|record| record["type"].str() == "assistant")
        .unwrap();
    assert_eq!(notice["error"].str(), "invalid_request");
    assert!(matches!(notice["is_api_error_message"], Json::Bool(true)));
    assert_eq!(records.last().unwrap()["result"].str(), "Seen.");
}

/// A continued Session replaces from its journal the picture the first run went again without,
/// so no request of the second run carries it and none is refused (chunk-apeq4vjx.js, `Q2` on
/// the stored notice; from the source, not recorded).
#[test]
fn a_continued_session_sends_no_refused_picture_again() {
    let dirs = FreshDirs::new();
    let (base, requests) = refusing_pictures(&dirs);
    picture_run(&dirs, &base, &["-p", "Look at pic.png."]);
    let first: Vec<String> = requests.try_iter().collect();
    assert!(first.iter().any(|b| b.contains(r#""type":"base64""#)));
    let records = picture_run(&dirs, &base, &["-p", "--continue", "Again."]);
    assert_eq!(replies(&records), ["Seen."]);
    let second: Vec<String> = requests.try_iter().collect();
    assert!(second.iter().any(|b| b.contains("could not process")));
    let refused = second.iter().any(|b| b.contains(r#""type":"base64""#));
    assert!(!refused, "{second:?}");
}
