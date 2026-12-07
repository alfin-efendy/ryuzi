//! Print mode with piped streams: the prompt on stdin or as an argument, text and JSON results,
//! and the input and option errors, checked against the C01 print fixtures (seams S1 and S3).
//! The reply comes from the Anthropic Messages adapter, configured from the environment and run
//! against `tools/mock-provider` (ADR 0008).

mod common;

use std::io::Write;
use std::process::{Output, Stdio};

use common::json::{quote, Json};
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

/// `-p` with empty stdin and stderr's read end closed before the start: the status and effects of
/// no input, nothing on stdout and no crash (the stderr case of
/// `fixtures/print/input-and-value-errors.json`).
#[test]
fn print_no_input_with_stderr_closed() {
    let fixture = common::fixture("print/input-and-value-errors.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case.get("stderr").is_some())
        .expect("the stderr case");
    let expect = &case["expect"];
    assert_eq!(expect["stderrDelivered"].str(), "nothing");
    assert_eq!(expect["entries"].str(), "initialized");

    for _ in 0..2 {
        let dirs = FreshDirs::new();
        let mock = MockProvider::start(dirs.harness(), "Mock reply.");
        let (read_end, write_end) = std::io::pipe().unwrap();
        drop(read_end);
        let mut command = dirs.command(&case["argv"].strings());
        command
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(write_end);
        let mut child = command.spawn().expect("launch the packaged binary");
        drop(command);
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(case["stdinUtf8"].str().as_bytes()).unwrap();
        drop(stdin);
        let output = child
            .wait_with_output()
            .expect("wait for the packaged binary");

        assert_eq!(
            output.status.code().map(i64::from),
            Some(expect["exitCode"].integer())
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expect["stdoutUtf8"].str()
        );
        let requests = mock.finish();
        assert!(requests.is_empty(), "the mock received {requests:?}");
        // The no-input effects (ADR 0019): an empty ryuzi/ in the temporary directory only.
        let initialized = &fixture["expected"]["entriesInitialized"];
        let temp: Vec<String> = initialized["temporary directory"]
            .strings()
            .iter()
            .map(|entry| entry.replacen("claude/", "ryuzi/", 1))
            .collect();
        assert_eq!(dirs.entries("temp"), temp, "temporary directory");
        for name in ["workspace", "home", "config", "local", "roaming"] {
            assert!(
                dirs.entries(name).is_empty(),
                "{name}: {:?}",
                dirs.entries(name)
            );
        }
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

/// The workspace's settings in `print-trust-home-and-repo-subfolder.json`: one project allow rule.
const ALLOW_RULE: &str = "{\"permissions\": {\"allow\": [\"Bash(mkdir c09-marker)\"]}}\n";

/// Print mode decides trust by one `projects` entry: the home directory's own entry when the
/// workspace is the home directory, and the repository root's entry in a repository subfolder,
/// where the subfolder's own entry does not count. Untrusted, the project allow rule is ignored
/// with a one-line notice whose remedy names that entry, in Ryuzi's own files (ADR 0004, 0005).
/// The mock replies with text, so there is one request: the fixture's Bash call and second
/// request need the tool loop (M4).
#[test]
fn print_trust_comes_from_the_home_or_repository_root_entry() {
    let fixture = common::fixture("settings/print-trust-home-and-repo-subfolder.json");
    assert_eq!(fixture["argv"].strings(), ARGV);
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let layout = TrustLayout::new(case["layout"].str());
        let home = forward(layout.dirs.dir("home"));
        let repo = format!("{home}/outer/repo");
        let keys: Vec<String> = match &case["profileProjects"] {
            Json::Null => Vec::new(),
            Json::Object(members) => members
                .iter()
                .map(|(key, _)| key.replace("{homeFwd}", &home).replace("{repoFwd}", &repo))
                .collect(),
            other => panic!("{name}: profileProjects {other:?}"),
        };
        if !keys.is_empty() {
            layout.seed(&keys);
        }
        let expected = &case["expect"];
        let stderr = match expected["stderrUtf8"].str() {
            text if text.starts_with("as in the previous case") => previous_stderr(&fixture, case),
            text => text.to_string(),
        };
        let run = layout.run(ALLOW_RULE, &[]);

        assert_eq!(run.stderr(), layout.notice(&stderr), "{name}");
        assert_eq!(run.output.status.code(), Some(0), "{name}");
        assert_eq!(run.result()["result"].str(), "Mock reply.", "{name}");
        assert_eq!(run.primary.len(), 1, "{name}: {:?}", run.primary);
        layout.assert_untouched(&keys, name);
    }
}

/// `untrusted-project-values.json`'s print cases without the project model, which waits for a
/// print-mode model setting (ADR 0020): the project env applies before trust, here a header on
/// every request, and only the allow rule is ignored, with the notice.
#[test]
fn print_applies_project_env_before_trust_and_ignores_its_allow_rules() {
    let fixture = common::fixture("settings/untrusted-project-values.json");
    let project = &fixture["projectSettings"];
    let Json::Object(env) = &project["env"] else {
        panic!("an env object")
    };
    let env: Vec<String> = env
        .iter()
        .map(|(name, value)| format!("{}: {}", quote(name), quote(value.str())))
        .collect();
    let allow: Vec<String> = project["permissions"]["allow"]
        .strings()
        .iter()
        .map(|rule| quote(rule))
        .collect();
    let settings = format!(
        "{{\"env\": {{{}}}, \"permissions\": {{\"allow\": [{}]}}}}\n",
        env.join(", "),
        allow.join(", ")
    );
    let [untrusted, trusted] = fixture["print"]["cases"].array() else {
        panic!("two print cases")
    };
    for (case, trust) in [(untrusted, false), (trusted, true)] {
        let name = case["name"].str();
        let expected = &case["expect"];
        let layout = TrustLayout::new("workspace");
        let key = forward(&layout.cwd);
        if trust {
            layout.seed(std::slice::from_ref(&key));
        }
        let run = layout.run(&settings, &[]);

        let stderr = expected["stderrUtf8"].str().replace("{workspaceFwd}", &key);
        assert_eq!(run.stderr(), layout.notice(&stderr), "{name}");
        assert_eq!(run.output.status.code(), Some(0), "{name}");
        let header = expected["eachRequest"]["header"].strings();
        assert_eq!(run.primary.len(), 1, "{name}");
        assert_eq!(
            request_header(&run.primary[0], &header[0]),
            Some(header[1].as_str()),
            "{name}"
        );
        let seeded = if trust { vec![key] } else { vec![] };
        layout.assert_untouched(&seeded, name);
    }
}

/// ADR 0006: untrusted, project env values that would change a request's destination or its
/// credentials are not applied, with Ryuzi's one-line notice naming them; the request goes where
/// the process environment says, with its key. Trusted, they apply, over the process environment,
/// as the comparator applies them trusted or not (this cycle's differential).
#[test]
fn print_withholds_untrusted_destinations_and_credentials() {
    let settings = "{\"env\": {\"ANTHROPIC_BASE_URL\": \"{mockB}\", \"ANTHROPIC_API_KEY\": \
                    \"sk-ant-project-key-not-real\", \"ANTHROPIC_CUSTOM_HEADERS\": \"X-Project: \
                    from-project-env\"}}\n";
    let layout = TrustLayout::new("workspace");
    let key = forward(&layout.cwd);
    let run = layout.run(
        settings,
        &[("ANTHROPIC_CUSTOM_HEADERS", "X-Project: from-process")],
    );
    assert_eq!(
        run.stderr(),
        format!(
            "Ignoring 2 env entries from .ryuzi/settings.json that would change where requests \
             go or the credentials they carry (ANTHROPIC_BASE_URL, ANTHROPIC_API_KEY): this \
             workspace has not been trusted. Run Ryuzi interactively here once and accept the \
             trust dialog, or set projects[\"{key}\"].hasTrustDialogAccepted: true in {}.\n",
            layout.state_file().display()
        )
    );
    assert_eq!(run.output.status.code(), Some(0));
    assert!(run.secondary.is_empty(), "{:?}", run.secondary);
    assert_eq!(run.primary.len(), 1);
    assert_eq!(
        request_header(&run.primary[0], "x-api-key"),
        Some(DUMMY_KEY)
    );
    assert_eq!(
        request_header(&run.primary[0], "X-Project"),
        Some("from-project-env")
    );
    layout.assert_untouched(&[], "untrusted");

    let layout = TrustLayout::new("workspace");
    let key = forward(&layout.cwd);
    layout.seed(std::slice::from_ref(&key));
    let run = layout.run(
        settings,
        &[("ANTHROPIC_CUSTOM_HEADERS", "X-Project: from-process")],
    );
    assert_eq!(run.stderr(), "");
    assert_eq!(run.output.status.code(), Some(0));
    assert!(run.primary.is_empty(), "{:?}", run.primary);
    assert_eq!(run.secondary.len(), 1);
    assert_eq!(
        request_header(&run.secondary[0], "x-api-key"),
        Some("sk-ant-project-key-not-real")
    );
    assert_eq!(
        request_header(&run.secondary[0], "X-Project"),
        Some("from-project-env")
    );
    layout.assert_untouched(&[key], "trusted");
}

/// The argv of the print trust fixtures.
const ARGV: [&str; 4] = [
    "-p",
    "Create the marker directory.",
    "--output-format",
    "json",
];

/// The stderr of the case before `case`, for a case that says it is the same.
fn previous_stderr(fixture: &Json, case: &Json) -> String {
    let cases = fixture["cases"].array();
    let index = cases
        .iter()
        .position(|other| std::ptr::eq(other, case))
        .unwrap();
    cases[index - 1]["expect"]["stderrUtf8"].str().to_string()
}

fn forward(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The value of the request header `name`, by its exact spelling.
fn request_header<'a>(request: &'a Json, name: &str) -> Option<&'a str> {
    request["headers"]
        .array()
        .iter()
        .find(|pair| pair[0].str() == name)
        .map(|pair| pair[1].str())
}

/// The print fixtures' layouts in fresh directories: the workspace directory, the home directory
/// itself, or the empty subfolder `sub` of a repository at home\outer\repo made as `git init`
/// leaves it. The profile is the config directory, through `RYUZI_CONFIG_DIR`.
struct TrustLayout {
    dirs: FreshDirs,
    cwd: std::path::PathBuf,
    profile: std::path::PathBuf,
}

/// A print run against two mocks: the one the process environment names, and a second one that
/// project settings can name as `{mockB}`.
struct TrustRun {
    output: Output,
    primary: Vec<Json>,
    secondary: Vec<Json>,
}

impl TrustRun {
    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn result(&self) -> Json {
        Json::parse(
            std::str::from_utf8(&self.output.stdout)
                .expect("UTF-8 stdout")
                .trim_end(),
        )
    }
}

impl TrustLayout {
    fn new(kind: &str) -> TrustLayout {
        let dirs = FreshDirs::new();
        let cwd = match kind {
            "workspace" => dirs.workspace.clone(),
            "home" => dirs.dir("home").to_path_buf(),
            "repoSubfolder" => {
                let repo = dirs.dir("home").join(r"outer\repo");
                for dir in [r".git\objects", r".git\refs\heads", "sub"] {
                    std::fs::create_dir_all(repo.join(dir)).unwrap();
                }
                std::fs::write(repo.join(r".git\HEAD"), "ref: refs/heads/main\n").unwrap();
                repo.join("sub")
            }
            other => panic!("no layout {other}"),
        };
        let profile = dirs.dir("config").to_path_buf();
        TrustLayout { dirs, cwd, profile }
    }

    fn state_file(&self) -> std::path::PathBuf {
        self.profile.join(".ryuzi.json")
    }

    /// A global state file that holds only these trusted entries.
    fn seed(&self, keys: &[String]) {
        let entries: Vec<String> = keys
            .iter()
            .map(|key| format!("\"{key}\": {{\"hasTrustDialogAccepted\": true}}"))
            .collect();
        let state = format!("{{\"projects\": {{{}}}}}\n", entries.join(", "));
        std::fs::write(self.state_file(), state).unwrap();
    }

    /// The comparator's notice with Ryuzi's names: its project file (ADR 0005), its name, and its
    /// global state file (ADR 0004).
    fn notice(&self, text: &str) -> String {
        text.replace(".claude/settings.json", ".ryuzi/settings.json")
            .replace("{productName}", "Ryuzi")
            .replace(
                "{profile}\\.claude.json",
                &self.state_file().display().to_string(),
            )
            .replace("{homeFwd}", &forward(self.dirs.dir("home")))
            .replace(
                "{repoFwd}",
                &format!("{}/outer/repo", forward(self.dirs.dir("home"))),
            )
    }

    /// Writes the project settings, with `{mockB}` naming the second mock, and runs the fixtures'
    /// argv with stdin at end of file, a dummy key and a configured model (ADR 0020).
    fn run(&self, settings: &str, env: &[(&str, &str)]) -> TrustRun {
        let primary = MockProvider::start(self.dirs.harness(), "Mock reply.");
        let secondary_dir = self.dirs.harness().join("secondary");
        std::fs::create_dir(&secondary_dir).unwrap();
        let secondary = MockProvider::start(&secondary_dir, "Mock reply.");
        let project = self.cwd.join(".ryuzi");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("settings.json"),
            settings.replace("{mockB}", &secondary.base_url()),
        )
        .unwrap();
        let mut command = self.dirs.command(&ARGV);
        command
            .current_dir(&self.cwd)
            .env("RYUZI_CONFIG_DIR", &self.profile)
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", primary.base_url())
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .envs(env.iter().copied());
        let output = feed(&mut command, "");
        TrustRun {
            output,
            primary: primary.finish(),
            secondary: secondary.finish(),
        }
    }

    /// The run changed no file: the global state file still holds exactly the seeded entries,
    /// the workspace only its settings, and the temporary directory only `ryuzi/` (ADR 0019).
    fn assert_untouched(&self, keys: &[String], context: &str) {
        let state = std::fs::read_to_string(self.state_file()).ok();
        match keys {
            [] => assert_eq!(state, None, "{context}: a state file was written"),
            _ => {
                let state = Json::parse(&state.unwrap());
                let Json::Object(projects) = &state["projects"] else {
                    panic!("{context}: no projects")
                };
                let names: Vec<&String> = projects.iter().map(|(name, _)| name).collect();
                assert_eq!(names, keys.iter().collect::<Vec<_>>(), "{context}");
            }
        }
        let settings = [".ryuzi/", ".ryuzi/settings.json"];
        assert_eq!(common::entries_of(&self.cwd), settings, "{context}");
        assert_eq!(self.dirs.entries("temp"), ["ryuzi/"], "{context}");
        assert_eq!(
            common::entries_of(&self.profile),
            if keys.is_empty() {
                vec![]
            } else {
                vec![".ryuzi.json".to_string()]
            },
            "{context}"
        );
    }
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
