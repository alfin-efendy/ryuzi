//! Print mode with piped streams: the prompt on stdin or as an argument, text and JSON results,
//! and the input and option errors, checked against the C01 print fixtures (seams S1 and S3).
//! The reply comes from the Anthropic Messages adapter, configured from the environment and run
//! against `tools/mock-provider` (ADR 0008).

mod common;

use std::io::Write;
use std::process::{Output, Stdio};

use common::json::Json;
use common::mock::MockProvider;
use common::FreshDirs;

/// The dummy key the adapter is given; it must reach the mock unchanged and nothing else.
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";

/// The comparator's identity headers that Ryuzi does not send (ADR 0017), by the fixture's
/// `identity.undecided.headers` names; a final `*` stands for any rest of the name.
fn identity_headers(fixture: &Json) -> Vec<String> {
    match &fixture["identity"]["undecided"]["headers"] {
        Json::Object(members) => members.iter().map(|(name, _)| name.clone()).collect(),
        other => panic!("identity headers: {other:?}"),
    }
}

/// `-p` with the prompt on stdin: the reply and LF on stdout, from one streamed request whose last
/// user text block is the prompt, trailing LF included.
#[test]
fn print_stdin_text_against_the_mock_provider() {
    let fixture = common::fixture("print/stdin-text.json");
    let expected = &fixture["expected"];
    let run = Run::print(&fixture, Some(expected["request"]["model"].str()));

    run.assert_streams(expected);
    assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
    run.assert_request(&fixture);
    run.assert_entries(expected);
}

/// `-p "<prompt>" --output-format json`: one compact JSON object and LF, with the measured keys in
/// order. Timings and IDs are normalized; cost and model usage come from the comparator's
/// built-in catalog, so only their shape and token counts are compared.
#[test]
fn print_json_result_against_the_mock_provider() {
    let fixture = common::fixture("print/json-result.json");
    let expected = &fixture["expected"];
    let run = Run::print(&fixture, Some(expected["request"]["model"].str()));

    run.assert_streams(expected);
    let stdout = run.stdout();
    let object = stdout
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("no final LF: {stdout:?}"));
    assert!(
        !object.contains(['\n', '\r']),
        "more than one line: {stdout:?}"
    );
    assert_compact(object);
    let result = Json::parse(object);
    assert_like_template(&result, &expected["stdoutJsonTemplate"], "");
    assert_ne!(
        result["session_id"].str(),
        result["uuid"].str(),
        "the result's uuid repeats the session ID"
    );
    run.assert_request(&fixture);
    run.assert_entries(expected);
}

/// `-p` with stdin at EOF and no prompt argument: the input error, and no request, whether or not
/// a model is configured.
#[test]
fn print_no_input_sends_nothing() {
    let fixture = common::fixture("print/no-input.json");
    let expected = &fixture["expected"];
    for model in [None, Some("claude-opus-5-5")] {
        let run = Run::print(&fixture, model);

        run.assert_streams(expected);
        assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
        run.assert_no_request();
        run.assert_entries(expected);
    }
}

/// Whitespace on stdin, or a whitespace prompt argument with empty stdin: the whitespace error and
/// no request. Empty input gets the no-input error instead.
#[test]
fn print_whitespace_only_input_sends_nothing() {
    let fixture = common::fixture("print/whitespace-only-input.json");
    let expected = &fixture["expected"];
    let run = Run::print(&fixture, Some("claude-opus-5-5"));
    run.assert_streams(expected);
    assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
    run.assert_no_request();
    run.assert_entries(expected);

    let [argument, empty] = fixture["negativePaths"].array() else {
        panic!("two negative paths")
    };
    let run = Run::with(
        &argument["argv"].strings(),
        argument["stdinUtf8"].str(),
        Some("claude-opus-5-5"),
    );
    run.assert_streams(expected);
    assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
    run.assert_no_request();
    run.assert_entries(expected);

    let no_input = common::fixture("print/no-input.json");
    assert!(empty["expect"]
        .str()
        .starts_with("fixtures/print/no-input.json"));
    let run = Run::with(
        &empty["argv"].strings(),
        empty["stdinUtf8"].str(),
        Some("claude-opus-5-5"),
    );
    run.assert_streams(&no_input["expected"]);
    run.assert_no_request();
}

/// An invalid `--output-format` or `--input-format` value: the allowed choices on stderr, while
/// parsing, so no request and no entry anywhere.
#[test]
fn print_invalid_formats_are_rejected_while_parsing() {
    for name in [
        "print/invalid-output-format.json",
        "print/invalid-input-format.json",
    ] {
        let fixture = common::fixture(name);
        let expected = &fixture["expected"];
        let run = Run::print(&fixture, Some("claude-opus-5-5"));

        run.assert_streams(expected);
        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{name}");
        run.assert_no_request();
        run.assert_entries(expected);
    }
}

/// Print invocations beside the cleared entries that stay uncleared (P05-uncleared-boundaries.json):
/// no configured model (no decision names Ryuzi's model then); another spelling, order or
/// repetition of the cleared argument lists; explicit text formats; a prompt argument as text
/// other than whitespace with empty stdin; JSON output with the prompt on stdin, or with a prompt
/// argument that has no text; a prompt argument together with non-empty stdin; a format option
/// after `-p` without its value; and the stream-json formats. Each must fail with `ryuzi:
/// unsupported invocation`, with no request, nothing on stdout and no entry in any observed
/// directory. None of them is a parity claim.
#[test]
fn print_boundaries_stay_non_successful_without_a_request() {
    const MODEL: Option<&str> = Some("claude-opus-5-5");
    let prompt = "Reply with one line.";
    let line = "Reply with one line.\n";
    let (output, input) = ("--output-format", "--input-format");
    let cases: [(&[&str], &str, Option<&str>); 20] = [
        (&["-p"], line, None),
        (&["-p", prompt, output, "json"], "", None),
        (&["--print"], line, MODEL),
        (&["-p", "-p"], line, MODEL),
        (&[prompt, "-p"], "", MODEL),
        (&[output, "json", "-p", prompt], "", MODEL),
        (&["-p", prompt, output, "json", output, "json"], "", MODEL),
        (&[output, "nope", "-p"], "", MODEL),
        (&["-p", output, "text"], line, MODEL),
        (&["-p", input, "text"], line, MODEL),
        (&["-p", prompt], "", MODEL),
        (&["-p", ""], "", MODEL),
        (&["-p", output, "json"], line, MODEL),
        (&["-p", " \t ", output, "json"], "", MODEL),
        (&["-p", prompt, output, "json"], line, MODEL),
        (&["-p", " \t "], line, MODEL),
        (&["-p", output], line, MODEL),
        (&["-p", input], line, MODEL),
        (&["-p", output, "stream-json"], line, MODEL),
        (&["-p", input, "stream-json"], line, MODEL),
    ];
    for (argv, stdin, model) in cases {
        let argv: Vec<String> = argv.iter().map(|arg| arg.to_string()).collect();
        let run = Run::with(&argv, stdin, model);

        assert_eq!(
            String::from_utf8_lossy(&run.output.stderr),
            "ryuzi: unsupported invocation\n",
            "{argv:?} with stdin {stdin:?}"
        );
        assert!(!run.output.status.success(), "{argv:?} succeeded");
        assert_eq!(run.stdout(), "", "{argv:?}");
        run.assert_no_request();
        run.dirs.assert_untouched();
    }
}

/// The live lane (seam S6, ADR 0017): the same stdin-text invocation against the local Ollama
/// server's Anthropic-compatible endpoint. The reply is the model's own, so only its framing is
/// checked.
#[test]
#[ignore = "live lane: needs the local Ollama server at 127.0.0.1:11434 with qwen3:0.6b"]
fn print_stdin_text_against_the_local_ollama_server() {
    let dirs = FreshDirs::new();
    let mut command = dirs.command(&["-p"]);
    command
        .env("ANTHROPIC_API_KEY", "ollama")
        .env("ANTHROPIC_BASE_URL", "http://127.0.0.1:11434")
        .env("ANTHROPIC_MODEL", "qwen3:0.6b")
        .env("NO_PROXY", "127.0.0.1,localhost");
    let output = feed(&mut command, "Reply with one line.\n");

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    let reply = stdout.strip_suffix('\n').expect("a final LF");
    assert!(!reply.trim().is_empty(), "an empty reply");
}

/// One run of the packaged binary in fresh directories, with the adapter's environment pointing at
/// a running mock.
struct Run {
    output: Output,
    requests: Vec<Json>,
    port: u16,
    dirs: FreshDirs,
}

impl Run {
    /// Runs a fixture's argv with its stdin.
    fn print(fixture: &Json, model: Option<&str>) -> Run {
        Run::with(
            &fixture["argv"].strings(),
            fixture["stdinUtf8"].str(),
            model,
        )
    }

    /// Runs `argv` with `stdin`, a dummy key, the mock's base URL and, when given, the model.
    fn with(argv: &[String], stdin: &str, model: Option<&str>) -> Run {
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let mut command = dirs.command(argv);
        command
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url());
        if let Some(model) = model {
            command.env("ANTHROPIC_MODEL", model);
        }
        let output = feed(&mut command, stdin);
        let port = mock.port();
        Run {
            output,
            requests: mock.finish(),
            port,
            dirs,
        }
    }

    fn stdout(&self) -> &str {
        std::str::from_utf8(&self.output.stdout).expect("UTF-8 stdout")
    }

    fn assert_streams(&self, expected: &Json) {
        let stderr = String::from_utf8_lossy(&self.output.stderr);
        assert_eq!(stderr, expected["stderrUtf8"].str(), "stderr");
        assert_eq!(
            self.output.status.code().map(i64::from),
            Some(expected["exitCode"].integer()),
            "exit status; stdout {:?}",
            self.stdout()
        );
    }

    fn assert_no_request(&self) {
        assert!(
            self.requests.is_empty(),
            "the mock received {:?}",
            self.requests
        );
    }

    /// One request: the fixture's method and path without the comparator's beta query, a stream,
    /// the configured model, and the prompt as the last user text block. Ryuzi sends its own
    /// User-Agent and none of the comparator's identity headers; the API headers it shares with
    /// the comparator keep their recorded spelling and value.
    fn assert_request(&self, fixture: &Json) {
        let expected = &fixture["expected"]["request"];
        let count = fixture["expected"]["providerRequests"].integer() as usize;
        assert_eq!(self.requests.len(), count, "{:?}", self.requests);
        let request = &self.requests[0];
        assert_eq!(request["method"].str(), expected["method"].str());
        let path = expected["target"].str().split('?').next().unwrap();
        assert_eq!(request["target"].str(), path);

        let body_text = request["bodyUtf8"].str();
        let body = Json::parse(body_text);
        assert_eq!(body["model"].str(), expected["model"].str());
        assert_eq!(body["stream"].bool(), expected["stream"].bool());
        assert_eq!(last_user_text(&body), expected["promptBlockUtf8"].str());

        let headers: Vec<(&str, &str)> = request["headers"]
            .array()
            .iter()
            .map(|pair| (pair[0].str(), pair[1].str()))
            .collect();
        let user_agent = format!("ryuzi/{}", env!("CARGO_PKG_VERSION"));
        assert_eq!(header(&headers, "User-Agent"), Some(user_agent.as_str()));
        let identity = identity_headers(fixture);
        let recorded: Vec<(String, String)> = expected["headersInOrder"]
            .array()
            .iter()
            .map(|pair| {
                let value = pair[1]
                    .str()
                    .replace("{dummyKey}", DUMMY_KEY)
                    .replace("{mockPort}", &self.port.to_string())
                    .replace("{bodyLength}", &body_text.len().to_string());
                (pair[0].str().to_owned(), value)
            })
            .collect();
        for (name, value) in &headers {
            let is_identity = identity
                .iter()
                .any(|identity| match identity.strip_suffix('*') {
                    Some(prefix) => name
                        .to_ascii_lowercase()
                        .starts_with(&prefix.to_ascii_lowercase()),
                    None => name.eq_ignore_ascii_case(identity),
                });
            if name.eq_ignore_ascii_case("User-Agent") {
                continue;
            }
            assert!(!is_identity, "sent the comparator's identity header {name}");
            let (recorded_name, recorded_value) = recorded
                .iter()
                .find(|(recorded, _)| recorded.eq_ignore_ascii_case(name))
                .unwrap_or_else(|| panic!("sent {name}, which the comparator does not send"));
            assert_eq!(name, recorded_name, "header name spelling");
            assert_eq!(value, recorded_value, "{name}");
        }
        for required in ["Content-Type", "anthropic-version", "x-api-key", "Host"] {
            assert!(
                header(&headers, required).is_some(),
                "{required} was not sent"
            );
        }
    }

    /// The fixture's effects with Ryuzi's names: workspace, home and app data stay empty; the
    /// temporary directory holds the comparator's entries except its transient file-watch probe
    /// (ADR 0015), with `claude/` named `ryuzi/`. The profile's layout is the comparator's own;
    /// Ryuzi writes none, and with no profile override its profile would be in home.
    fn assert_entries(&self, expected: &Json) {
        let temp: Vec<String> = expected["entriesAfterExit"]
            .get("temporary directory")
            .map(Json::strings)
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| !entry.contains("fswatch-probe-"))
            .map(|entry| entry.replacen("claude/", "ryuzi/", 1))
            .collect();
        assert_eq!(self.dirs.entries("temp"), temp, "temporary directory");
        for name in ["workspace", "home", "config", "local", "roaming"] {
            assert!(
                self.dirs.entries(name).is_empty(),
                "{name}: {:?}",
                self.dirs.entries(name)
            );
        }
    }
}

/// Starts `command` with piped streams, writes `stdin` and closes it, and waits for the output.
/// A child that exits without reading stdin leaves the write a broken pipe, which is not a failure.
fn feed(command: &mut std::process::Command, stdin: &str) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    let mut pipe = child.stdin.take().unwrap();
    match pipe.write_all(stdin.as_bytes()) {
        Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => {
            panic!("write stdin: {error}")
        }
        _ => drop(pipe),
    }
    child
        .wait_with_output()
        .expect("wait for the packaged binary")
}

fn header<'a>(headers: &[(&'a str, &'a str)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, value)| *value)
}

/// The text of the last text block of the last user message.
fn last_user_text(body: &Json) -> &str {
    let message = body["messages"]
        .array()
        .iter()
        .rev()
        .find(|message| message["role"].str() == "user")
        .expect("a user message");
    match &message["content"] {
        Json::String(text) => text,
        content => content
            .array()
            .iter()
            .rev()
            .find(|block| block["type"].str() == "text")
            .expect("a text block")["text"]
            .str(),
    }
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

/// Model usage fields the comparator takes from its built-in catalog and price list
/// (`identity.undecided.result`); their values are unverified.
const CATALOG_MODEL_USAGE: [&str; 6] = [
    "costUSD",
    "contextWindow",
    "maxOutputTokens",
    "canonicalModel",
    "provider",
    "costBasis",
];

/// Compares a JSON result with the fixture's template: the same keys in the same order at every
/// level, and equal values, except the normalized placeholders and the catalog-derived values.
fn assert_like_template(actual: &Json, template: &Json, path: &str) {
    match (actual, template) {
        (Json::Number(ms), Json::String(placeholder)) if placeholder == "{ms}" => {
            assert!(*ms >= 0.0 && ms.fract() == 0.0, "{path}: {ms} is not ms");
        }
        (Json::String(id), Json::String(placeholder))
            if placeholder == "{sessionId}" || placeholder == "{uuid}" =>
        {
            assert!(is_uuid_v4(id), "{path}: {id:?} is not a UUID v4");
        }
        (Json::Number(_), Json::Number(_)) if path == "total_cost_usd" => {}
        (Json::Object(actual), Json::Object(template)) => {
            let names = |members: &[(String, Json)]| -> Vec<String> {
                members.iter().map(|(name, _)| name.clone()).collect()
            };
            assert_eq!(names(actual), names(template), "keys of {path:?}");
            for ((name, actual), (_, template)) in actual.iter().zip(template) {
                let inner = if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path}.{name}")
                };
                let catalog =
                    path.starts_with("modelUsage.") && CATALOG_MODEL_USAGE.contains(&name.as_str());
                if !catalog {
                    assert_like_template(actual, template, &inner);
                }
            }
        }
        (Json::Array(actual), Json::Array(template)) => {
            assert_eq!(actual.len(), template.len(), "length of {path}");
            for (index, (actual, template)) in actual.iter().zip(template).enumerate() {
                assert_like_template(actual, template, &format!("{path}[{index}]"));
            }
        }
        (actual, template) => assert_eq!(actual, template, "{path}"),
    }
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
