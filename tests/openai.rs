//! A Model of the OpenAI Provider in print mode with piped streams (seams S1 and S3): the user
//! path of the Anthropic Provider, checked against the rows print/stdin-text.json and
//! print/json-result.json record for the comparator's own path. The reply comes from Ryuzi's
//! native OpenAI adapter, configured from `OPENAI_API_KEY` and `OPENAI_BASE_URL` (ADR 0004) and
//! run against the Chat Completions route of `tools/mock-provider`. The Model is named
//! `openai::<id>` and its ID is sent unchanged (ADR 0001). The cases also cover bounded retries
//! at the same destination (ADR 0009, ADR 0040) and the live lane against the local Ollama
//! server's `/v1/chat/completions` (ADR 0017).

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::json::{quote, Json};
use common::mock::MockProvider;
use common::FreshDirs;

/// The dummy key the adapter is given; it must reach the mock unchanged and nothing else.
const KEY: &str = "sk-p09-openai-mock-not-a-real-key";
const MODEL: &str = "gpt-mock";
/// The message of a stream cut after its response started, naming the variable the OpenAI
/// Provider reads its gateway from (ADR 0004), as the Anthropic path's names its own
/// (dropped-stream.json).
const DROPPED: &str = "API Error: Connection dropped (ECONNRESET). Check the gateway set in \
                       OPENAI_BASE_URL, then try again.";

/// One print run against the mock: what it wrote, the requests the mock logged, in order, and
/// the run's directories.
struct Run {
    output: Output,
    requests: Vec<Json>,
    mock_port: u16,
    dirs: FreshDirs,
}

impl Run {
    /// Runs `argv` with `stdin` in fresh directories, with the OpenAI Provider's key and base URL
    /// pointing at a mock started with `mock`, then `extra` variables, `{mockUrl}` in their values
    /// standing for the mock's base URL.
    fn launch(argv: &[&str], stdin: &str, mock: &[&str], extra: &[(&str, &str)]) -> Run {
        Run::launch_with(argv, stdin, mock, extra, &[])
    }

    /// As `launch`, with each of `settings` written first: a file in the profile directory and
    /// its content.
    fn launch_with(
        argv: &[&str],
        stdin: &str,
        mock: &[&str],
        extra: &[(&str, &str)],
        settings: &[(&str, &str)],
    ) -> Run {
        let dirs = FreshDirs::new();
        for (file, content) in settings {
            std::fs::write(dirs.dir("config").join(file), content).unwrap();
        }
        let provider = MockProvider::start_with(dirs.harness(), mock);
        let mut command = dirs.command(argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("OPENAI_API_KEY", KEY)
            .env("OPENAI_BASE_URL", provider.openai_base_url())
            .env("ANTHROPIC_BASE_URL", provider.base_url());
        for (name, value) in extra {
            command.env(name, value.replace("{mockUrl}", &provider.base_url()));
        }
        let output = feed(&mut command, stdin);
        Run {
            output,
            mock_port: provider.port(),
            requests: provider.finish(),
            dirs,
        }
    }

    fn stdout(&self) -> &str {
        std::str::from_utf8(&self.output.stdout).expect("UTF-8 stdout")
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn code(&self) -> Option<i32> {
        self.output.status.code()
    }

    /// The paths of the requests the mock received.
    fn paths(&self) -> Vec<&str> {
        self.requests
            .iter()
            .map(|request| request["path"].str())
            .collect()
    }

    /// The temporary directory holds `ryuzi/` alone, the comparator's `claude/` under Ryuzi's
    /// name without its transient file-watch probe (ADR 0015), and every other directory stays
    /// empty.
    fn assert_entries(&self, expected: &Json) {
        let temp: Vec<String> = expected["entriesAfterExit"]["temporary directory"]
            .strings()
            .into_iter()
            .filter(|entry| !entry.contains("fswatch-probe-"))
            .map(|entry| entry.replacen("claude/", "ryuzi/", 1))
            .collect();
        assert_eq!(self.dirs.entries("temp"), temp, "temporary directory");
        for name in ["workspace", "home", "local", "roaming"] {
            assert!(self.dirs.entries(name).is_empty(), "{name}");
        }
    }
}

/// Starts `command` with piped streams, writes `stdin` and closes it, and waits for the output.
fn feed(command: &mut Command, stdin: &str) -> Output {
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

/// The fixture's argv with the OpenAI Model named on the command line.
fn with_model(fixture: &Json, model: &str) -> Vec<String> {
    let mut argv = fixture["argv"].strings();
    argv.extend(["--model".to_owned(), format!("openai::{model}")]);
    argv
}

fn refs(argv: &[String]) -> Vec<&str> {
    argv.iter().map(String::as_str).collect()
}

/// Checks the Chat Completions request, including the Session context, function tools and key.
fn assert_chat_request(request: &Json, model: &str, workspace: &Path, prompt: &str) {
    assert_eq!(request["method"].str(), "POST");
    assert_eq!(request["target"].str(), "/v1/chat/completions");
    let body = request["bodyUtf8"].str();
    let parsed = Json::parse(body);
    assert_eq!(
        parsed,
        Json::Object(vec![
            ("model".into(), Json::String(model.into())),
            ("messages".into(), parsed["messages"].clone()),
            ("reasoning_effort".into(), Json::String("none".into())),
            ("stream".into(), Json::Bool(true)),
            (
                "stream_options".into(),
                Json::parse(r#"{"include_usage":true}"#)
            ),
            ("tools".into(), parsed["tools"].clone()),
        ])
    );
    let messages = parsed["messages"].array();
    let roles: Vec<_> = messages
        .iter()
        .map(|message| message["role"].str())
        .collect();
    assert_eq!(roles, ["system", "system", "system", "user", "system"]);
    assert_eq!(
        messages[0]["content"].str(),
        format!("Ryuzi {}, print mode.", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(
        messages[1]["content"].str(),
        "You are Ryuzi, a coding agent that works in the user's terminal."
    );
    assert!(messages[2]["content"]
        .str()
        .starts_with("You help the user with software engineering work"));
    let reminder = messages[3]["content"]
        .str()
        .strip_suffix(&format!("\n</system-reminder>\n\n{prompt}"))
        .expect("the user message ends with the exact prompt");
    assert!(reminder.starts_with("<system-reminder>\nCommit and pull request attribution:"));
    let platform = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        os => os,
    };
    // fixtures/context/tool-search-select-print.json, same environment for every Provider. Print
    // mode offers Agent, so the paragraph of agent types stands before the announcement.
    let agent_types = "Agent types the Agent tool can start:\n- general-purpose: For a task of many steps that needs searching, reading and running commands: a question to research across the code, something to find, or a self-contained piece of work to carry out.";
    assert_eq!(
        messages[4]["content"].str(),
        format!("# Environment\nRyuzi runs in this environment:\n - Primary working directory: {}\n - Is a git repository: false\n - Platform: {platform}\n\n{agent_types}\n\n{}", workspace.display(),common::with_tasks(common::ANNOUNCEMENT))
    );
    let mut names = Vec::new();
    for tool in parsed["tools"].array() {
        assert_eq!(tool["type"].str(), "function");
        let function = &tool["function"];
        names.push(function["name"].str());
        assert!(!function["description"].str().is_empty());
        let schema = &function["parameters"];
        assert_eq!(schema["type"].str(), "object");
        assert_eq!(schema["additionalProperties"], Json::Bool(false));
        for required in schema["required"].array() {
            assert!(schema["properties"].get(required.str()).is_some());
        }
    }
    assert_eq!(names, common::OFFERED);
    let headers: Vec<(&str, &str)> = request["headers"]
        .array()
        .iter()
        .map(|pair| (pair[0].str(), pair[1].str()))
        .collect();
    let names: Vec<&str> = headers.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "Accept",
            "Content-Type",
            "User-Agent",
            "Authorization",
            "Host",
            "Content-Length"
        ]
    );
    let user_agent = format!("ryuzi/{}", env!("CARGO_PKG_VERSION"));
    let bearer = format!("Bearer {KEY}");
    assert_eq!(headers[0].1, "application/json");
    assert_eq!(headers[1].1, "application/json");
    assert_eq!(headers[2].1, user_agent);
    assert_eq!(headers[3].1, bearer);
    assert_eq!(headers[5].1, body.len().to_string());
}

/// `-p` with the prompt on stdin and an OpenAI Model: the reply and LF on stdout, stderr empty,
/// exit 0, from one streamed request with the Session context and the prompt's trailing LF.
/// The fixture's file effects are checked too.
#[test]
fn print_stdin_text_from_an_openai_model() {
    let fixture = common::fixture("print/stdin-text.json");
    let expected = &fixture["expected"];
    let argv = with_model(&fixture, MODEL);
    let reply = fixture["provider"]["reply"].str();
    let run = Run::launch(
        &refs(&argv),
        fixture["stdinUtf8"].str(),
        &["--reply", reply],
        &[],
    );

    assert_eq!(run.stdout(), expected["stdoutUtf8"].str());
    assert_eq!(run.stderr(), expected["stderrUtf8"].str());
    assert_eq!(
        run.code().map(i64::from),
        Some(expected["exitCode"].integer())
    );
    assert_eq!(
        run.requests.len() as i64,
        expected["providerRequests"].integer()
    );
    let prompt = expected["request"]["promptBlockUtf8"].str();
    assert_chat_request(&run.requests[0], MODEL, &run.dirs.workspace, prompt);
    run.assert_entries(expected);
}

/// `-p "<prompt>" --output-format json` with an OpenAI Model: one compact JSON object and LF,
/// with the fixture's keys in order and its values, the mock's usage (12 prompt and 5 completion
/// tokens) as the input and output counts and finish_reason `stop` as `end_turn`. Timings and IDs
/// are normalized, and where the comparator takes a value from its catalog and price list, Ryuzi
/// reports ADR 0020's, its `provider` the Provider's registry ID, `openai`.
#[test]
fn print_json_result_from_an_openai_model() {
    let fixture = common::fixture("print/json-result.json");
    let expected = &fixture["expected"];
    let argv = with_model(&fixture, MODEL);
    let reply = fixture["provider"]["reply"].str();
    let run = Run::launch(
        &refs(&argv),
        fixture["stdinUtf8"].str(),
        &["--reply", reply],
        &[],
    );

    assert_eq!(run.stderr(), expected["stderrUtf8"].str());
    assert_eq!(
        run.code().map(i64::from),
        Some(expected["exitCode"].integer())
    );
    assert_json_result(run.stdout(), &expected["stdoutJsonTemplate"], MODEL);
    let prompt = expected["request"]["promptBlockUtf8"].str();
    assert_chat_request(&run.requests[0], MODEL, &run.dirs.workspace, prompt);
    assert_eq!(run.requests.len(), 1);
    run.assert_entries(expected);
}

/// The Model ID goes on the wire unchanged, only the first `::` naming the Provider (ADR 0001),
/// from `--model` and from the `model` user setting, and keys the result's model usage.
#[test]
fn an_openai_model_id_is_sent_unchanged_from_the_option_or_the_settings() {
    let id = "org/gpt-mock::v1";
    let selector = format!("openai::{id}");
    let run = Run::launch(
        &[
            "-p",
            "Reply with one line.",
            "--output-format",
            "json",
            "--model",
            &selector,
        ],
        "",
        &["--reply", "Mock reply."],
        &[],
    );
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_chat_request(
        &run.requests[0],
        id,
        &run.dirs.workspace,
        "Reply with one line.",
    );
    let result = Json::parse(run.stdout().trim_end());
    let usage = &result["modelUsage"][id];
    assert_eq!(usage["canonicalModel"].str(), id);
    assert_eq!(usage["provider"].str(), "openai");

    let settings = format!("{{\"model\": {}}}\n", quote(&format!("openai::{MODEL}")));
    let run = Run::launch_with(
        &["-p"],
        "Reply with one line.\n",
        &["--reply", "Mock reply."],
        &[],
        &[("settings.json", &settings)],
    );
    assert_eq!(run.stdout(), "Mock reply.\n");
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_chat_request(
        &run.requests[0],
        MODEL,
        &run.dirs.workspace,
        "Reply with one line.\n",
    );
}

/// The OpenAI Provider lists no Model before its catalog is read, so a bare ID never resolves to
/// it (ADR 0036): with the Anthropic Provider configured too it goes there, and without the
/// Anthropic key only the Anthropic Provider, without access, lists it, so the dispatch check
/// refuses the prompt with the measured missing-key line after print mode's set-up and sends
/// nothing (ADR 0036, print-submit.json). A qualified OpenAI ID goes to the OpenAI Provider
/// only, whatever else is configured.
#[test]
fn a_bare_model_id_never_resolves_to_the_openai_provider() {
    let anthropic = [
        ("ANTHROPIC_API_KEY", "sk-ant-p09-mock-not-a-real-key"),
        ("ANTHROPIC_BASE_URL", "{mockUrl}"),
    ];
    let run = Run::launch(&["-p", "--model", MODEL], "Hi.\n", &[], &anthropic);
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.paths(), ["/v1/messages"]);

    let run = Run::launch(&["-p", "--model", MODEL], "Hi.\n", &[], &[]);
    assert_eq!(run.stdout(), "Not logged in · Please run /login\n");
    assert_eq!(run.stderr(), "");
    assert_eq!(run.code(), Some(1));
    assert!(run.requests.is_empty(), "{:?}", run.requests);
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);

    let selector = format!("openai::{MODEL}");
    let run = Run::launch(&["-p", "--model", &selector], "Hi.\n", &[], &anthropic);
    assert_eq!(run.stdout(), "Mock reply.\n");
    assert_eq!(run.paths(), ["/v1/chat/completions"]);
}

/// A 400 ends at once. A 401 or 500 retries the same request and ends when the Provider
/// sends x-should-retry: false. Each final error uses the retry engine's text display (ADR 0040).
#[test]
fn openai_describes_terminal_errors_and_retries_only_eligible_statuses() {
    let anthropic = [
        ("ANTHROPIC_API_KEY", "sk-ant-p09-mock-not-a-real-key"),
        ("ANTHROPIC_BASE_URL", "{mockUrl}"),
    ];
    let selector = format!("openai::{MODEL}");
    let cases = [
        (400, 1, "API Error: 400 mock-provider: invalid request"),
        (401, 2, "Invalid API key · Fix external API key"),
        (
            500,
            2,
            "API Error: 500 The server had an error while processing your request. This is a \
             server-side issue, usually temporary — try again in a moment.",
        ),
    ];
    for (status, attempts, message) in cases {
        let plan = format!("status:{status}");
        let terminal = format!("status:{status};x-should-retry=false");
        let mut script = vec!["--respond", &plan];
        if attempts > 1 {
            script.extend(["--respond", &terminal]);
        }
        let run = Run::launch(
            &["-p", "--model", &selector],
            "Reply with one line.\n",
            &script,
            &anthropic,
        );
        let gateway = if status == 500 {
            format!(
                " If it persists, check your inference gateway (127.0.0.1:{}).",
                run.mock_port
            )
        } else {
            String::new()
        };
        assert_eq!(run.stdout(), format!("{message}{gateway}\n"), "{status}");
        assert_eq!(run.stderr(), "", "{status}");
        assert_eq!(run.code(), Some(1), "{status}");
        assert_eq!(
            run.paths(),
            vec!["/v1/chat/completions"; attempts],
            "{status}"
        );
        assert_chat_request(
            &run.requests[0],
            MODEL,
            &run.dirs.workspace,
            "Reply with one line.\n",
        );
        for retried in &run.requests[1..] {
            assert_eq!(retried["bodyUtf8"], run.requests[0]["bodyUtf8"]);
            assert_eq!(retried["headers"], run.requests[0]["headers"]);
        }
        assert_eq!(run.dirs.entries("temp"), ["ryuzi/"], "{status}");
    }
}

/// A stream cut after its response started and before its finish_reason, by an orderly close or
/// a reset, ends the Turn once with the dropped-connection message on stdout, naming
/// OPENAI_BASE_URL, stderr empty and exit 1, after one request: no re-send (ADR 0009). A stream
/// that ends after its finish_reason holds the complete reply, as the Anthropic path completes a
/// stream that ends after its stop reason (dropped-stream.json).
#[test]
fn a_dropped_openai_stream_ends_the_run_once() {
    let selector = format!("openai::{MODEL}");
    // The mock's stream: the role chunk (0), "Mock " (1), "reply." (2), finish_reason (3), the
    // usage chunk (4) and [DONE] (5).
    for plan in ["drop:1", "reset:2", "drop:3", "reset:3"] {
        let run = Run::launch(
            &["-p", "--model", &selector],
            "Reply with one line.\n",
            &["--tick-ms", "50", "--respond", plan],
            &[],
        );
        assert_eq!(run.stdout(), format!("{DROPPED}\n"), "{plan}");
        assert_eq!(run.stderr(), "", "{plan}");
        assert_eq!(run.code(), Some(1), "{plan}");
        assert_eq!(run.requests.len(), 1, "{plan}");
    }
    for plan in ["drop:4", "reset:4", "drop:5"] {
        let run = Run::launch(
            &["-p", "--model", &selector],
            "Reply with one line.\n",
            &["--tick-ms", "50", "--respond", plan],
            &[],
        );
        assert_eq!(run.stdout(), "Mock reply.\n", "{plan}");
        assert_eq!(run.stderr(), "", "{plan}");
        assert_eq!(run.code(), Some(0), "{plan}");
        assert_eq!(run.requests.len(), 1, "{plan}");
    }
}

/// The dummy key of the live lane, distinctive so that its absence from stdout means something.
const LIVE_KEY: &str = "ryuzi-p09-live-dummy-key-8d2e61";

/// Runs `argv` with `stdin` against the local Ollama server's OpenAI-compatible endpoint, with
/// NO_PROXY naming the loopback address (ADR 0017).
fn live(argv: &[&str], stdin: &str) -> Output {
    let dirs = FreshDirs::new();
    let mut command = dirs.command(argv);
    command
        .env("OPENAI_API_KEY", LIVE_KEY)
        .env("OPENAI_BASE_URL", "http://127.0.0.1:11434/v1")
        .env("NO_PROXY", "127.0.0.1,localhost");
    feed(&mut command, stdin)
}

/// The live lane (seam S6, ADR 0017): the stdin-text invocation with `openai::qwen3:0.6b`
/// against the local Ollama server's `/v1/chat/completions`. The reply is the model's own, so
/// only its framing is checked, and the key is not on stdout.
#[test]
#[ignore = "live lane: needs the local Ollama server at 127.0.0.1:11434 with qwen3:0.6b"]
fn print_stdin_text_against_the_local_ollama_chat_completions() {
    let output = live(
        &["-p", "--model", "openai::qwen3:0.6b"],
        "Reply with one line.\n",
    );

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    let reply = stdout.strip_suffix('\n').expect("a final LF");
    assert!(!reply.trim().is_empty(), "an empty reply");
    assert!(!stdout.contains(LIVE_KEY));
}

/// The live lane's JSON result: a success with the model's reply, `end_turn`, the server's usage
/// and model usage keyed by the ID as sent, from the `openai` Provider.
#[test]
#[ignore = "live lane: needs the local Ollama server at 127.0.0.1:11434 with qwen3:0.6b"]
fn print_json_result_against_the_local_ollama_chat_completions() {
    let output = live(
        &[
            "-p",
            "Reply with one line.",
            "--output-format",
            "json",
            "--model",
            "openai::qwen3:0.6b",
        ],
        "",
    );

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert!(!stdout.contains(LIVE_KEY));
    let result = Json::parse(stdout.strip_suffix('\n').expect("a final LF"));
    assert_eq!(result["subtype"].str(), "success");
    assert!(!result["is_error"].bool());
    assert_eq!(result["stop_reason"].str(), "end_turn");
    assert_eq!(result["terminal_reason"].str(), "completed");
    assert!(!result["result"].str().trim().is_empty());
    assert!(result["usage"]["input_tokens"].integer() > 0);
    assert!(result["usage"]["output_tokens"].integer() > 0);
    let usage = &result["modelUsage"]["qwen3:0.6b"];
    assert_eq!(usage["provider"].str(), "openai");
    assert_eq!(usage["canonicalModel"].str(), "qwen3:0.6b");
}

/// One compact JSON result and LF on stdout, like the fixture's template for a reply from
/// `model`, with a `uuid` other than its `session_id`.
fn assert_json_result(stdout: &str, template: &Json, model: &str) {
    let object = stdout
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("no final LF: {stdout:?}"));
    assert!(!object.contains(['\n', '\r']), "{stdout:?}");
    let result = Json::parse(object);
    assert_eq!(result.to_text(), object, "not compact");
    assert_like_template(&result, template, "", model);
    assert_ne!(result["session_id"].str(), result["uuid"].str());
}

/// ADR 0020's value at `path` of a JSON result for `model` of the OpenAI Provider, where the
/// comparator's comes from its catalog and price list.
fn adr_0020_value(path: &str, model: &str) -> Option<Json> {
    let usage = path
        .strip_prefix("modelUsage.")
        .and_then(|rest| rest.strip_prefix(model))
        .and_then(|rest| rest.strip_prefix('.'));
    let text = |value: &str| Some(Json::String(value.to_owned()));
    match (path, usage) {
        ("total_cost_usd", _) | (_, Some("costUSD" | "contextWindow" | "maxOutputTokens")) => {
            Some(Json::Number(0.0))
        }
        (_, Some("canonicalModel")) => text(model),
        (_, Some("provider")) => text("openai"),
        (_, Some("costBasis")) => text("unknown"),
        _ => None,
    }
}

/// The same keys in the same order at every level as the template, and equal values, except the
/// normalized placeholders, the model usage key and ADR 0020's values.
fn assert_like_template(actual: &Json, template: &Json, path: &str, model: &str) {
    if let Some(value) = adr_0020_value(path, model) {
        assert_eq!(actual, &value, "{path} (ADR 0020)");
        return;
    }
    match (actual, template) {
        (Json::Number(ms), Json::String(placeholder)) if placeholder == "{ms}" => {
            assert!(*ms >= 0.0 && ms.fract() == 0.0, "{path}: {ms} is not ms");
        }
        (Json::String(id), Json::String(placeholder))
            if placeholder == "{sessionId}" || placeholder == "{uuid}" =>
        {
            assert_eq!(id.len(), 36, "{path}: {id:?}");
            assert_eq!(id.as_bytes()[14], b'4', "{path}: {id:?} is not a UUID v4");
        }
        (Json::Object(actual), Json::Object(template)) => {
            let names = |members: &[(String, Json)]| -> Vec<String> {
                members.iter().map(|(name, _)| name.clone()).collect()
            };
            let expected = match path {
                "modelUsage" => vec![model.to_owned(); template.len()],
                _ => names(template),
            };
            assert_eq!(names(actual), expected, "keys of {path:?}");
            for ((name, value), (_, wanted)) in actual.iter().zip(template) {
                let at = match path {
                    "" => name.clone(),
                    _ => format!("{path}.{name}"),
                };
                assert_like_template(value, wanted, &at, model);
            }
        }
        _ => assert_eq!(actual, template, "{path}"),
    }
}
