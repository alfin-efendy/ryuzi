//! P20 in print mode: the tool loop through the Anthropic adapter's event stream. A tool_use
//! block, the permission decision made before any effect, the tool's execution or its denial, the
//! correlated tool_result and the next request, checked against C08's and C09's print fixtures and
//! C05's stream-json tool records with the packaged binary and `tools/mock-provider` (seams S1, S3
//! and S4). Ryuzi keeps the comparator's tool names, inputs, rule syntax and short results, with
//! its own name in their identity spans, and has no auto mode or hosted check (ADR 0025).
//!
//! P21 adds the Read, Grep and Glob results of C07's print fixtures and the workspace boundary of
//! C08's and C09's: a read outside the working directories, `--add-dir`,
//! `permissions.additionalDirectories` and the Read rule forms.

mod common;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use common::fetch::FetchReceiver;
use common::json::{quote, Json};
use common::mock::{tool_use_script, MockProvider};
use common::FreshDirs;

/// The dummy key the adapter is given.
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
/// The Model the fixtures' requests name, given through `ANTHROPIC_MODEL` (ADR 0020).
const MODEL: &str = "claude-opus-5-5";
/// The tools Ryuzi offers in print mode, in the comparator's order (ADR 0025). The comparator's
/// other eight belong to later tickets and are not offered until they run.
const OFFERED: [&str; 6] = ["Bash", "Edit", "Glob", "Grep", "Read", "Write"];
/// The rejection a call the user refused or interrupted gets (ADR 0025).
const REJECTED: &str = "The user doesn't want to proceed with this tool use. The tool use was \
                        rejected (eg. if it was a file edit, the new_string was NOT written to \
                        the file). STOP what you are doing and wait for the user to tell you how \
                        to proceed.";

/// A Bash call's input object as JSON text.
fn bash_input(command: &str, description: &str) -> String {
    format!(
        "{{\"command\": {}, \"description\": {}}}",
        quote(command),
        quote(description)
    )
}

/// A Write call's input object as JSON text.
fn write_input(path: &Path, content: &str) -> String {
    format!(
        "{{\"file_path\": {}, \"content\": {}}}",
        quote(&path.to_string_lossy()),
        quote(content)
    )
}

/// A run's setup: the settings files placed (a source and its content), whether the workspace is
/// trusted, extra environment variables, and the files and empty folders placed under the probe
/// root before the run; files with any bytes, the modification times set after every file is
/// written (seconds after a fixed probe time), and whether the home directory is the probe root,
/// which holds the workspace as the fixtures' homes hold theirs.
#[derive(Default)]
struct Setup {
    settings: Vec<(&'static str, String)>,
    trusted: bool,
    env: Vec<(&'static str, String)>,
    files: Vec<(&'static str, &'static str)>,
    folders: Vec<&'static str>,
    contents: Vec<(String, Vec<u8>)>,
    modified: Vec<(String, u64)>,
    home_is_root: bool,
    scripts_for_main_model: bool,
}

/// The fixed probe time `{t0}` that modification times are set from.
fn t0() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
}

/// One finished run of the packaged binary against the mock.
struct ToolRun {
    output: Output,
    requests: Vec<Json>,
    dirs: FreshDirs,
}

impl ToolRun {
    /// Runs `argv` with stdin at EOF against the mock, whose queued scripts are built by `scripts`
    /// from the workspace's path; every later request gets the mock's default reply.
    fn new(argv: &[&str], setup: &Setup, scripts: impl Fn(&Path) -> Vec<String>) -> ToolRun {
        let argv: Vec<String> = argv.iter().map(|arg| arg.to_string()).collect();
        ToolRun::new_with_argv(|_| argv.clone(), setup, scripts)
    }

    /// As [`ToolRun::new`], with the argv `argv` builds from the probe root, the workspace's
    /// parent.
    fn new_with_argv(
        argv: impl Fn(&Path) -> Vec<String>,
        setup: &Setup,
        scripts: impl Fn(&Path) -> Vec<String>,
    ) -> ToolRun {
        let dirs = FreshDirs::new();
        let argv = argv(dirs.harness());
        for (source, content) in &setup.settings {
            let file = settings_file(&dirs, source);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        if setup.trusted {
            fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        }
        for (relative, content) in &setup.files {
            let file = probe_file(&dirs, relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        for relative in &setup.folders {
            fs::create_dir_all(probe_file(&dirs, relative)).unwrap();
        }
        for (relative, content) in &setup.contents {
            let file = probe_file(&dirs, relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        for (relative, seconds) in &setup.modified {
            let file = fs::File::options()
                .write(true)
                .open(probe_file(&dirs, relative))
                .unwrap();
            file.set_modified(t0() + Duration::from_secs(*seconds))
                .unwrap();
        }
        let mut mock_args = vec![];
        if setup.scripts_for_main_model {
            mock_args.extend(["--target-model".to_owned(), MODEL.to_owned()]);
        }
        for (index, script) in scripts(&dirs.workspace).iter().enumerate() {
            let file = dirs.harness().join(format!("queue-{}.sse", index + 1));
            fs::write(&file, script).unwrap();
            mock_args.push("--queue-events".to_owned());
            mock_args.push(file.to_string_lossy().into_owned());
        }
        let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &mock_args);
        let mut command = dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(dirs.git_guard());
        if setup.home_is_root {
            command
                .env("HOME", dirs.harness())
                .env("USERPROFILE", dirs.harness());
        }
        for (name, value) in &setup.env {
            command.env(name, value);
        }
        let output = feed(&mut command);
        assert_eq!(dirs.ssh_log(), "", "git tried ssh");
        ToolRun {
            output,
            requests: mock.finish(),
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

    fn bodies(&self) -> Vec<Json> {
        self.requests
            .iter()
            .map(|request| Json::parse(request["bodyUtf8"].str()))
            .collect()
    }

    /// The JSON result on stdout.
    fn result(&self) -> Json {
        let line = self.stdout().strip_suffix('\n').expect("a final LF");
        Json::parse(line)
    }

    /// The tool_result blocks of the last user message of request `index` (counted from 0), as
    /// sent: the request's last block carries its cache marker.
    fn sent_tool_results(&self, index: usize) -> Vec<Json> {
        let body = &self.bodies()[index];
        let message = body["messages"].array().last().unwrap().clone();
        assert_eq!(message["role"].str(), "user");
        message["content"]
            .array()
            .iter()
            .filter(|block| block["type"].str() == "tool_result")
            .cloned()
            .collect()
    }

    /// The same blocks without their cache_control member, as the fixtures that compare a
    /// tool_result without it take them.
    fn tool_results(&self, index: usize) -> Vec<Json> {
        self.sent_tool_results(index)
            .iter()
            .map(|block| without(block, "cache_control"))
            .collect()
    }

    /// The input of the first tool_use block request `index` sends back.
    fn echoed_input(&self, index: usize) -> Json {
        let body = &self.bodies()[index];
        let block = body["messages"]
            .array()
            .iter()
            .filter(|message| message["role"].str() == "assistant")
            .flat_map(|message| message["content"].array())
            .find(|block| block["type"].str() == "tool_use")
            .expect("a tool_use block")
            .clone();
        block["input"].clone()
    }

    /// The workspace's entries after the run.
    fn workspace(&self) -> Vec<String> {
        self.dirs.entries("workspace")
    }

    /// The names of the tools each request offered.
    fn offered(&self) -> Vec<Vec<String>> {
        self.bodies()
            .iter()
            .map(|body| {
                body["tools"]
                    .array()
                    .iter()
                    .map(|tool| tool["name"].str().to_owned())
                    .collect()
            })
            .collect()
    }
}

/// A request's messages without Ryuzi's environment message, which follows the first prompt's
/// message (P16; fixtures/context/prompt-sources-print.json).
fn conversation(body: &Json) -> Vec<Json> {
    body["messages"]
        .array()
        .iter()
        .filter(|message| {
            let text = match &message["content"] {
                Json::String(text) => text.as_str(),
                content => content
                    .array()
                    .first()
                    .and_then(|block| block.get("text"))
                    .map_or("", Json::str),
            };
            !(message["role"].str() == "system" && text.starts_with("# Environment"))
        })
        .cloned()
        .collect()
}

/// Held while a run of the packaged binary lasts, so that one test's Bash calls never overlap
/// another's. Git Bash's runtime (MSYS2) keeps one mount table per user while any of its processes
/// runs, with `/tmp` at the TEMP of the process that built it; a Bash call started while another
/// test's Git Bash ran would get that test's temporary directory as `/tmp`, and once that test
/// removed it, bash would put 'warning: could not find /tmp, please create!' in the call's result.
/// With the runs one at a time, each run's Bash calls build the table from the run's own TEMP.
static GIT_BASH_RUNS: Mutex<()> = Mutex::new(());

/// The turn of one run of the packaged binary (see [`GIT_BASH_RUNS`]).
fn git_bash_turn() -> MutexGuard<'static, ()> {
    GIT_BASH_RUNS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts `command` with piped streams and stdin closed at once, and waits for its output, in
/// the run's own turn.
fn feed(command: &mut Command) -> Output {
    let _turn = git_bash_turn();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    drop(child.stdin.take());
    child
        .wait_with_output()
        .expect("wait for the packaged binary")
}

/// Where a settings source's file lies with Ryuzi's names (ADR 0004, ADR 0005).
fn settings_file(dirs: &FreshDirs, source: &str) -> PathBuf {
    match source {
        "user" => dirs.dir("config").join("settings.json"),
        "project" => dirs.workspace.join(r".ryuzi\settings.json"),
        "local" => dirs.workspace.join(r".ryuzi\settings.local.json"),
        other => panic!("no settings source {other}"),
    }
}

/// A file placed before the run: under the workspace (`ws/…`), the home directory (`home/…`) or
/// the probe root, the workspace's parent (`root/…`).
fn probe_file(dirs: &FreshDirs, relative: &str) -> PathBuf {
    match relative.split_once('/') {
        Some(("ws", rest)) => dirs.workspace.join(rest),
        Some(("home", rest)) => dirs.dir("home").join(rest),
        Some(("root", rest)) => dirs.harness().join(rest),
        _ => panic!("no probe file {relative}"),
    }
}

/// The global state file in the profile directory (ADR 0004).
fn state_file(dirs: &FreshDirs) -> PathBuf {
    dirs.dir("config").join(".ryuzi.json")
}

/// A global state file whose one `projects` entry trusts the workspace.
fn trust_record(dirs: &FreshDirs) -> String {
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    format!("{{\"projects\": {{\"{key}\": {{\"hasTrustDialogAccepted\": true}}}}}}\n")
}

/// A fixture text with Ryuzi's identity (ADR 0025, ADR 0003) and the run's workspace.
fn ryuzi_text(text: &str, workspace: &Path) -> String {
    text.replace("{ws}", &workspace.to_string_lossy())
        .replace("{workspace}", &workspace.to_string_lossy())
        .replace("{productName}", "Ryuzi")
        .replace("{assistantName}", "Ryuzi")
        .replace("Claude Code", "Ryuzi")
        .replace("Claude requested", "Ryuzi requested")
}

/// A fixture's tool_result with Ryuzi's identity, compared as a JSON value with its members in
/// the recorded order, without cache_control (the fixtures' normalization).
fn expected_result(result: &Json, workspace: &Path) -> Json {
    let Json::Object(members) = result else {
        panic!("a tool_result object: {result:?}")
    };
    Json::Object(
        members
            .iter()
            .map(|(name, value)| match value {
                Json::String(text) => (name.clone(), Json::String(ryuzi_text(text, workspace))),
                other => (name.clone(), other.clone()),
            })
            .collect(),
    )
}

/// `object` without its member `name`.
fn without(object: &Json, name: &str) -> Json {
    let Json::Object(members) = object else {
        panic!("not an object: {object:?}")
    };
    Json::Object(
        members
            .iter()
            .filter(|(member, _)| member != name)
            .cloned()
            .collect(),
    )
}

/// The member names of an object, in order.
fn names(object: &Json) -> Vec<&str> {
    match object {
        Json::Object(members) => members.iter().map(|(name, _)| name.as_str()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// The tool names a fixture records as offered, narrowed to the tools Ryuzi offers.
fn offered_of(names: &Json) -> Vec<String> {
    names
        .strings()
        .into_iter()
        .filter(|name| OFFERED.contains(&name.as_str()))
        .collect()
}

/// A permission denial as the JSON result lists it, with the run's workspace.
fn denial(tool: &str, id: &str, input: &str, workspace: &Path) -> Json {
    let input = input.replace("{ws}", &workspace.to_string_lossy().replace('\\', "\\\\"));
    Json::parse(&format!(
        "{{\"tool_name\":{},\"tool_use_id\":{},\"tool_input\":{}}}",
        quote(tool),
        quote(id),
        input
    ))
}

/// The JSON result's members that the fixtures compare exactly, besides the denials.
fn assert_success(result: &Json, turns: i64, context: &str) {
    assert_eq!(result["type"].str(), "result", "{context}");
    assert_eq!(result["subtype"].str(), "success", "{context}");
    assert!(!result["is_error"].bool(), "{context}");
    assert_eq!(result["num_turns"].integer(), turns, "{context}");
    assert_eq!(result["result"].str(), "Mock reply.", "{context}");
    assert_eq!(result["stop_reason"].str(), "end_turn", "{context}");
    assert_eq!(result["terminal_reason"].str(), "completed", "{context}");
    assert_eq!(result["api_error_status"], Json::Null, "{context}");
    assert_eq!(result["safety_stops"].integer(), 0, "{context}");
    let json_result = common::fixture("print/json-result.json");
    let template = &json_result["expected"]["stdoutJsonTemplate"];
    assert_eq!(
        names(result),
        names(template),
        "{context}: the 26 keys in order"
    );
}

/// authorization/bash-default-deny-print.json: with no rule and the default mode, print mode
/// cannot ask, so the Bash call that would create a directory in the workspace is denied before
/// it runs; the model is told it needs approval in the tool_result of a second request, the
/// denial is listed in the result, and the run succeeds. Text output prints the final reply.
#[test]
fn print_denies_a_bash_call_that_needs_approval() {
    let fixture = common::fixture("authorization/bash-default-deny-print.json");
    let expected = &fixture["expected"];
    let input = bash_input("mkdir marker", "Create a marker directory");
    let script = |_: &Path| {
        vec![tool_use_script(
            "msg_toolu_c08_000001",
            "toolu_c08_000001",
            "Bash",
            &input,
        )]
    };
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, script);
        let ws = &run.dirs.workspace;

        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let offered = offered_of(&expected["toolsOffered"]);
        assert_eq!(run.offered(), [offered.clone(), offered], "{name}");
        for body in run.bodies() {
            assert_eq!(body["model"].str(), MODEL, "{name}");
            assert!(body.get("safeguards").is_none(), "{name}");
        }
        let results = run.tool_results(1);
        assert_eq!(
            results,
            [expected_result(&expected["secondRequestToolResult"], ws)],
            "{name}"
        );
        assert_eq!(
            names(&results[0]),
            ["type", "content", "is_error", "tool_use_id"],
            "{name}"
        );
        // The second request repeats the tool_use block as streamed.
        let body = &run.bodies()[1];
        let assistant = &conversation(body)[1];
        assert_eq!(assistant["role"].str(), "assistant", "{name}");
        let tool_use = &assistant["content"].array()[0];
        assert_eq!(tool_use["type"].str(), "tool_use", "{name}");
        assert_eq!(tool_use["id"].str(), "toolu_c08_000001", "{name}");
        assert_eq!(tool_use["name"].str(), "Bash", "{name}");
        assert_eq!(tool_use["input"], Json::parse(&input), "{name}");
        assert!(run.workspace().is_empty(), "{name}: no marker");
        match case["expect"].get("stdoutUtf8") {
            Some(stdout) => assert_eq!(run.stdout(), stdout.str(), "{name}"),
            None => {
                let result = run.result();
                assert_success(&result, 2, name);
                assert_eq!(
                    result["permission_denials"],
                    Json::Array(vec![denial("Bash", "toolu_c08_000001", &input, ws)]),
                    "{name}"
                );
            }
        }
    }
}

/// authorization/bash-allowed-tools-print.json: a matching `--allowedTools` rule lets the same
/// call run without asking. The directory is created and the model gets the command's empty
/// result; nothing is denied.
#[test]
fn print_runs_a_bash_call_its_allowed_tools_rule_allows() {
    let fixture = common::fixture("authorization/bash-allowed-tools-print.json");
    let expected = &fixture["expected"];
    let input = bash_input("mkdir marker", "Create a marker directory");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |_| {
            vec![tool_use_script(
                "msg_toolu_c08_000001",
                "toolu_c08_000001",
                "Bash",
                &input,
            )]
        });
        let ws = &run.dirs.workspace;

        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let results = run.tool_results(1);
        assert_eq!(
            results,
            [expected_result(&expected["secondRequestToolResult"], ws)],
            "{name}"
        );
        assert_eq!(
            names(&results[0]),
            ["tool_use_id", "type", "content", "is_error"],
            "{name}"
        );
        assert_eq!(run.workspace(), ["marker/"], "{name}");
        match case["expect"].get("stdoutUtf8") {
            Some(stdout) => assert_eq!(run.stdout(), stdout.str(), "{name}"),
            None => {
                let result = run.result();
                assert_success(&result, 2, name);
                assert_eq!(result["permission_denials"], Json::Array(vec![]), "{name}");
            }
        }
    }
}

/// authorization/write-default-and-accept-edits-print.json: the default mode denies a Write that
/// would create a file in the workspace; acceptEdits lets it run, and the file holds exactly the
/// content given, LF kept.
#[test]
fn print_denies_a_write_by_default_and_runs_it_under_accept_edits() {
    let fixture = common::fixture("authorization/write-default-and-accept-edits-print.json");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |ws| {
            vec![tool_use_script(
                "msg_toolu_c08_000002",
                "toolu_c08_000002",
                "Write",
                &write_input(&ws.join("note.txt"), "c08 note\n"),
            )]
        });
        let ws = &run.dirs.workspace;

        assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let results = run.tool_results(1);
        let recorded = &expect["secondRequestToolResult"];
        assert_eq!(results, [expected_result(recorded, ws)], "{name}");
        assert_eq!(names(&results[0]), names(recorded), "{name}");
        assert_eq!(
            run.workspace(),
            expect["workspaceAfterExit"].strings(),
            "{name}"
        );
        if let Some(bytes) = expect.get("noteTxtBytesUtf8") {
            assert_eq!(
                fs::read_to_string(ws.join("note.txt")).unwrap(),
                bytes.str(),
                "{name}"
            );
        }
        let result = run.result();
        assert_success(&result, 2, name);
        let denials: Vec<Json> = expect["stdoutJson"]["permission_denials"]
            .array()
            .iter()
            .map(|denied| {
                denial(
                    denied["tool_name"].str(),
                    denied["tool_use_id"].str(),
                    &denied["tool_input"].to_text(),
                    ws,
                )
            })
            .collect();
        assert_eq!(result["permission_denials"], Json::Array(denials), "{name}");
    }
}

/// authorization/disallowed-tools-and-plan-print.json: `--disallowedTools Bash` removes Bash from
/// the tools offered, and a Bash tool_use gets a tool_use_error without any permission check, so
/// nothing is denied. In print mode plan mode makes no hosted check under ADR 0025: the call goes
/// through the rest of the permission flow as in the default mode and is denied as needing
/// approval, with no `safeguards` member, no `errors` array, nothing on stderr and exit status 0.
#[test]
fn print_disallowed_tools_remove_bash_and_plan_mode_asks_as_the_default_mode() {
    let fixture = common::fixture("authorization/disallowed-tools-and-plan-print.json");
    let input = bash_input("mkdir marker", "Create a marker directory");
    let default_deny = common::fixture("authorization/bash-default-deny-print.json");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let cases = fixture["cases"].array();
    let disallowed = &cases[0]["expect"];
    for case in cases {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |_| {
            vec![tool_use_script(
                "msg_toolu_c08_000001",
                "toolu_c08_000001",
                "Bash",
                &input,
            )]
        });
        let ws = &run.dirs.workspace;
        let without_bash = argv.contains(&"--disallowedTools");

        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        for body in run.bodies() {
            assert!(body.get("safeguards").is_none(), "{name}: ADR 0025");
        }
        let result = run.result();
        assert_success(&result, 2, name);
        assert!(result.get("errors").is_none(), "{name}");
        let (offered, tool_result, denials) = match without_bash {
            true => (
                offered_of(&disallowed["toolsOffered"]),
                expected_result(&disallowed["secondRequestToolResult"], ws),
                vec![],
            ),
            false => (
                offered_of(&default_deny["expected"]["toolsOffered"]),
                expected_result(&default_deny["expected"]["secondRequestToolResult"], ws),
                vec![denial("Bash", "toolu_c08_000001", &input, ws)],
            ),
        };
        assert_eq!(run.offered(), [offered.clone(), offered], "{name}");
        assert_eq!(run.tool_results(1), [tool_result], "{name}");
        assert_eq!(result["permission_denials"], Json::Array(denials), "{name}");
        assert!(run.workspace().is_empty(), "{name}");
    }
}

/// authorization/dont-ask-and-bypass-print.json: dontAsk denies every call the default mode would
/// deny for want of approval, naming the tool and the mode first; bypassPermissions and
/// `--dangerously-skip-permissions` run both calls without asking. No mode changes the tools
/// offered or the exit status.
#[test]
fn print_dont_ask_denies_and_bypass_runs_both_calls() {
    let fixture = common::fixture("authorization/dont-ask-and-bypass-print.json");
    let bash = bash_input("mkdir marker", "Create a marker directory");
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let cases = fixture["cases"].array();
    for case in cases {
        let name = case["name"].str();
        let argv = case["argv"].strings();
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let run = ToolRun::new(&argv, &setup, |ws| {
            vec![
                tool_use_script("msg_c08_080301", "toolu_c08_080301", "Bash", &bash),
                tool_use_script(
                    "msg_c08_080302",
                    "toolu_c08_080302",
                    "Write",
                    &write_input(&ws.join("note.txt"), "c08 note\n"),
                ),
            ]
        });
        let ws = &run.dirs.workspace;
        let write = write_input(&ws.join("note.txt"), "c08 note\n");
        // --dangerously-skip-permissions is exactly the bypassPermissions case.
        let expect = match &case["expect"] {
            Json::String(_) => &cases[2]["expect"],
            expect => expect,
        };

        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 3, "{name}");
        let offered: Vec<String> = OFFERED.iter().map(|name| name.to_string()).collect();
        assert_eq!(run.offered(), vec![offered; 3], "{name}");
        let result = run.result();
        assert_success(&result, 3, name);
        let dont_ask = argv.contains(&"dontAsk");
        for (index, (key, id, tool)) in [
            ("secondRequestToolResult", "toolu_c08_080301", "Bash"),
            ("thirdRequestToolResult", "toolu_c08_080302", "Write"),
        ]
        .into_iter()
        .enumerate()
        {
            let results = run.tool_results(index + 1);
            match dont_ask {
                // Ryuzi's own guidance follows the first sentence (ADR 0025).
                true => {
                    let content = results[0]["content"].str();
                    let first = format!(
                        "Permission to use {tool} has been denied because Ryuzi is running in \
                         don't ask mode. "
                    );
                    assert!(content.starts_with(&first), "{name}: {content}");
                    assert!(content.len() > first.len(), "{name}: guidance follows");
                    assert!(results[0]["is_error"].bool(), "{name}");
                    assert_eq!(results[0]["tool_use_id"].str(), id, "{name}");
                    assert_eq!(
                        names(&results[0]),
                        ["type", "content", "is_error", "tool_use_id"],
                        "{name}"
                    );
                }
                false => {
                    let recorded = &expect[key];
                    assert_eq!(results, [expected_result(recorded, ws)], "{name}");
                    assert_eq!(names(&results[0]), names(recorded), "{name}");
                }
            }
        }
        let ran = argv
            .iter()
            .any(|arg| ["bypassPermissions", "--dangerously-skip-permissions"].contains(arg));
        match ran {
            true => {
                assert_eq!(run.workspace(), ["marker/", "note.txt"], "{name}");
                assert_eq!(
                    fs::read_to_string(ws.join("note.txt")).unwrap(),
                    "c08 note\n"
                );
                assert_eq!(result["permission_denials"], Json::Array(vec![]), "{name}");
            }
            false => {
                assert!(run.workspace().is_empty(), "{name}");
                assert_eq!(
                    result["permission_denials"],
                    Json::Array(vec![
                        denial("Bash", "toolu_c08_080301", &bash, ws),
                        denial("Write", "toolu_c08_080302", &write, ws),
                    ]),
                    "{name}"
                );
            }
        }
    }
}

/// A file-command case: the arguments added, the command, the denial text if it is denied, and
/// the workspace's entries after the run.
type FileCase<'a> = (&'a [&'a str], &'a str, Option<String>, &'a [&'a str]);

/// The file commands as the comparator was observed deciding them in print mode (P20 probe
/// evidence e55720c8-0424-42ce-83e0-e30a2cce3910, queued for C08): acceptEdits runs rm, rmdir,
/// mv, cp and touch on paths in the workspace; the default mode denies them with the inside text
/// naming the first path; a path outside the working directories is denied in either mode with
/// the outside text, naming the first path outside.
#[test]
fn print_file_commands_decide_inside_and_outside_as_observed() {
    const INSIDE: &str = "needs approval. The path is inside the working directories for this \
                          session ('{ws}'), and Ryuzi asks before a shell command creates, \
                          changes or removes files there.";
    const OUTSIDE: &str = "needs approval. The path is outside the working directories for this \
                           session ('{ws}'). Allowing runs the command as written.";
    let accept = ["--permission-mode", "acceptEdits"];
    let inside = |path: &str| Some(format!("{path} {INSIDE}"));
    let outside = |path: &str| Some(format!("{path} {OUTSIDE}"));
    let cases: [FileCase; 9] = [
        (&accept, "rm old.txt", None, &["emptydir/"]),
        (&accept, "rmdir emptydir", None, &["old.txt"]),
        (
            &accept,
            "mv old.txt new.txt",
            None,
            &["emptydir/", "new.txt"],
        ),
        (
            &accept,
            "cp old.txt copy.txt",
            None,
            &["copy.txt", "emptydir/", "old.txt"],
        ),
        (
            &accept,
            "touch fresh.txt",
            None,
            &["emptydir/", "fresh.txt", "old.txt"],
        ),
        (
            &[],
            "mv old.txt new.txt",
            inside("mv in '{ws}\\old.txt'"),
            &["emptydir/", "old.txt"],
        ),
        (
            &[],
            "mv old.txt ../home/moved.txt",
            outside("mv in '{home}\\moved.txt'"),
            &["emptydir/", "old.txt"],
        ),
        (
            &accept,
            "rm ../home/outside.txt",
            outside("rm in '{home}\\outside.txt'"),
            &["emptydir/", "old.txt"],
        ),
        (
            &accept,
            "cp ../home/outside.txt here.txt",
            outside("cp in '{home}\\outside.txt'"),
            &["emptydir/", "old.txt"],
        ),
    ];
    let setup = Setup {
        trusted: true,
        files: vec![
            ("ws/old.txt", "old line\n"),
            ("home/outside.txt", "outside line\n"),
        ],
        folders: vec!["ws/emptydir"],
        ..Setup::default()
    };
    for (extra, command, denied, entries) in cases {
        let input = bash_input(command, "Run the check");
        let script = |_: &Path| vec![tool_use_script("msg_q", "toolu_q", "Bash", &input)];
        let mut argv = vec!["-p", "Run the command.", "--output-format", "json"];
        argv.extend(extra);
        let run = ToolRun::new(&argv, &setup, script);
        let ws = run.dirs.workspace.to_string_lossy().into_owned();
        let home = run.dirs.dir("home").to_string_lossy().into_owned();
        let context = format!("{extra:?} {command}");
        assert_eq!(run.code(), Some(0), "{context}");
        assert_eq!(run.stderr(), "", "{context}");
        let results = run.tool_results(1);
        let denials = run.result()["permission_denials"].array().len();
        match &denied {
            Some(text) => {
                let text = text.replace("{ws}", &ws).replace("{home}", &home);
                assert_eq!(results[0]["content"].str(), text, "{context}");
                assert!(results[0]["is_error"].bool(), "{context}");
                assert_eq!(denials, 1, "{context}");
            }
            None => {
                let content = results[0]["content"].str();
                assert_eq!(content, "(Bash completed with no output)", "{context}");
                assert!(!results[0]["is_error"].bool(), "{context}");
                assert_eq!(denials, 0, "{context}");
            }
        }
        assert_eq!(run.workspace(), entries, "{context}");
        assert_eq!(
            run.dirs.entries("home"),
            ["outside.txt"],
            "{context}: nothing changes outside"
        );
    }
}

/// One rule-precedence case of C09's settings fixtures: the rules placed in each source, whether
/// the workspace is trusted, and the outcome named by the fixture.
struct RuleCase {
    name: String,
    rules: Vec<(&'static str, String)>,
    trusted: bool,
    outcome: String,
}

/// The tool_result text of each outcome of the C09 rule fixtures, for `mkdir c09-marker`.
fn rule_outcome_text(outcome: &str, workspace: &Path) -> (String, bool) {
    let text = match outcome {
        "ran" | "allowed" => "(Bash completed with no output)".to_owned(),
        "denied" | "deny" => "Permission to use Bash with command mkdir c09-marker has been \
                              denied."
            .to_owned(),
        "ask" => {
            "Ryuzi requested permissions to use Bash, but you haven't granted it yet.".to_owned()
        }
        "needsApproval" => format!(
            "mkdir in '{ws}\\c09-marker' needs approval. The path is inside the working \
             directories for this session ('{ws}'), and Ryuzi asks before a shell command \
             creates, changes or removes files there.",
            ws = workspace.to_string_lossy()
        ),
        other => panic!("no outcome {other}"),
    };
    let ran = matches!(outcome, "ran" | "allowed");
    (text, ran)
}

/// Runs one rule case with the C09 Bash call and checks its outcome.
fn assert_rule_case(case: &RuleCase, argv: &[&str], description: &str) {
    let input = bash_input("mkdir c09-marker", description);
    let settings = case
        .rules
        .iter()
        .map(|(source, content)| (*source, content.clone()))
        .collect();
    let setup = Setup {
        settings,
        trusted: case.trusted,
        ..Setup::default()
    };
    let run = ToolRun::new(argv, &setup, |_| {
        vec![tool_use_script(
            "msg_toolu_c09_000001",
            "toolu_c09_000001",
            "Bash",
            &input,
        )]
    });
    let name = &case.name;
    let ws = &run.dirs.workspace;
    let (text, ran) = rule_outcome_text(&case.outcome, ws);

    assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
    assert_eq!(run.requests.len(), 2, "{name}");
    let results = run.tool_results(1);
    assert_eq!(results.len(), 1, "{name}");
    assert_eq!(results[0]["content"].str(), text, "{name}");
    assert_eq!(results[0]["is_error"].bool(), !ran, "{name}");
    assert_eq!(
        results[0]["tool_use_id"].str(),
        "toolu_c09_000001",
        "{name}"
    );
    let result = run.result();
    assert_success(&result, 2, name);
    let denials = match ran {
        true => vec![],
        false => vec![denial("Bash", "toolu_c09_000001", &input, ws)],
    };
    assert_eq!(result["permission_denials"], Json::Array(denials), "{name}");
    let marker = run.workspace().contains(&"c09-marker/".to_owned());
    assert_eq!(marker, ran, "{name}: {:?}", run.workspace());
    for (source, content) in &setup.settings {
        let now = fs::read_to_string(settings_file(&run.dirs, source)).unwrap();
        assert_eq!(&now, content, "{name}: the {source} file is unchanged");
    }
}

/// A settings file holding one permission list with one rule.
fn rule_file(list: &str, rule: &str) -> String {
    format!("{{\"permissions\": {{\"{list}\": [{}]}}}}\n", quote(rule))
}

/// settings/permission-allow-vs-deny-print.json, permission-project-allow-vs-user-deny-print.json
/// and permission-local-rules-print.json: between user, project and local settings a matching
/// deny always wins over an allow, trusted or not; an untrusted project's allow is dropped (with
/// the notice), its deny still applies, and a local allow applies untrusted.
/// settings/permission-ask-rules-print.json: a matching ask rule denies the call in print mode,
/// which cannot ask; ask outranks a matching allow from any source and a deny outranks ask.
#[test]
fn print_settings_rules_decide_the_call_as_measured() {
    let rule = "Bash(mkdir c09-marker)";
    let mut cases = vec![];
    let allow_deny = common::fixture("settings/permission-allow-vs-deny-print.json");
    for case in allow_deny["cases"].array() {
        let mut rules = vec![];
        for (key, source) in [("userSettings", "user"), ("projectSettings", "project")] {
            if let Some(settings) = case.get(key) {
                rules.push((source, format!("{}\n", settings.to_text())));
            }
        }
        let denied = case["expect"].get("stdoutJson").is_some();
        cases.push(RuleCase {
            name: case["name"].str().to_owned(),
            rules,
            trusted: false,
            outcome: if denied { "denied" } else { "ran" }.to_owned(),
        });
    }
    let project_user = common::fixture("settings/permission-project-allow-vs-user-deny-print.json");
    for case in project_user["cases"].array() {
        let mut rules = vec![];
        for (key, source) in [("userSettings", "user"), ("projectSettings", "project")] {
            if let Some(settings) = case.get(key) {
                rules.push((source, format!("{}\n", settings.to_text())));
            }
        }
        let denied = case.get("userSettings").is_some();
        cases.push(RuleCase {
            name: case["name"].str().to_owned(),
            rules,
            trusted: case["trusted"].bool(),
            outcome: if denied { "denied" } else { "ran" }.to_owned(),
        });
    }
    let local = common::fixture("settings/permission-local-rules-print.json");
    for case in local["cases"].array() {
        let rules = ["user", "project", "local"]
            .into_iter()
            .filter_map(|source| {
                let list = case.get(source)?.str();
                Some((source, rule_file(list, rule)))
            })
            .collect();
        cases.push(RuleCase {
            name: case["name"].str().to_owned(),
            rules,
            trusted: case["trusted"].bool(),
            outcome: case["outcome"].str().to_owned(),
        });
    }
    let ask = common::fixture("settings/permission-ask-rules-print.json");
    for case in ask["cases"].array() {
        let Json::Object(placed) = &case["rules"] else {
            panic!("rules")
        };
        let rules = placed
            .iter()
            .map(|(source, list)| {
                let source = match source.as_str() {
                    "user" => "user",
                    "project" => "project",
                    "local" => "local",
                    other => panic!("no source {other}"),
                };
                (source, rule_file(list.str(), rule))
            })
            .collect();
        cases.push(RuleCase {
            name: case["name"].str().to_owned(),
            rules,
            trusted: case.get("trusted").is_none_or(Json::bool),
            outcome: case["result"].str().to_owned(),
        });
    }
    for case in &cases {
        assert_rule_case(
            case,
            &[
                "-p",
                "Create the marker directory.",
                "--output-format",
                "json",
            ],
            "Create a marker directory",
        );
    }
}

/// settings/permission-default-mode-print.json: `permissions.defaultMode` from the merged
/// settings, a later source winning and `--permission-mode` over all of them. Project and local
/// files may set acceptEdits, plan or default, untrusted too, but their bypassPermissions is
/// ignored silently. `manual` is the default mode. Plan mode refuses the Write itself and, with
/// no hosted check (ADR 0025), asks for the Bash call as the default mode does. A user `auto` is
/// ignored: Ryuzi has no auto mode (ADR 0025). An unknown value on the command line is a parser
/// error.
#[test]
fn print_default_mode_setting_decides_the_mode_as_measured() {
    let fixture = common::fixture("settings/permission-default-mode-print.json");
    let outcomes = &fixture["outcomes"];
    let bash = bash_input("mkdir c09-marker", "Create a marker directory");
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let mut outcome = case.get("outcome").map(|o| o.str().to_owned());
        // ADR 0025: no auto mode, so a user `auto` leaves the default mode.
        if name == "user auto" {
            outcome = Some("default".into());
        }
        let Json::Object(files) = &case["files"] else {
            panic!("files")
        };
        let settings: Vec<(&'static str, String)> = files
            .iter()
            .map(|(source, mode)| {
                let source = match source.as_str() {
                    "user" => "user",
                    "project" => "project",
                    "local" => "local",
                    other => panic!("no source {other}"),
                };
                (
                    source,
                    format!(
                        "{{\"permissions\": {{\"defaultMode\": {}}}}}\n",
                        quote(mode.str())
                    ),
                )
            })
            .collect();
        let mut argv: Vec<String> = match case.get("argv") {
            Some(argv) => argv.strings(),
            None => [
                "-p",
                "Make the note and the marker.",
                "--output-format",
                "json",
            ]
            .map(String::from)
            .to_vec(),
        };
        if let Some(extra) = case.get("caseArguments") {
            argv.extend(extra.strings());
        }
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let setup = Setup {
            settings,
            trusted: case.get("trusted").is_none_or(Json::bool),
            ..Setup::default()
        };
        let run = ToolRun::new(&argv, &setup, |ws| {
            vec![
                tool_use_script(
                    "msg_toolu_c09_000001",
                    "toolu_c09_000001",
                    "Write",
                    &write_input(&ws.join("c09-note.txt"), "c09 note\n"),
                ),
                tool_use_script("msg_toolu_c09_000002", "toolu_c09_000002", "Bash", &bash),
            ]
        });
        let ws = &run.dirs.workspace;

        let Some(outcome) = outcome else {
            // The parser error: nothing is sent.
            let message = case["stderrUtf8"]
                .str()
                .replace("auto, bypassPermissions", "bypassPermissions");
            assert_eq!(run.stderr(), message, "{name}");
            assert_eq!(run.code(), Some(1), "{name}");
            assert!(run.requests.is_empty(), "{name}");
            continue;
        };
        let outcome = match outcome.as_str() {
            "ranBoth" => "acceptEdits",
            other => other,
        };
        let expected = &outcomes[outcome];
        assert_eq!(run.requests.len(), 3, "{name}");
        let write = run.tool_results(1);
        let bash_result = run.tool_results(2);
        let (write_text, bash_text) = match outcome {
            "dontAsk" => {
                let first = |tool: &str| {
                    format!(
                        "Permission to use {tool} has been denied because Ryuzi is running in \
                         don't ask mode. "
                    )
                };
                assert!(
                    write[0]["content"].str().starts_with(&first("Write")),
                    "{name}"
                );
                assert!(
                    bash_result[0]["content"].str().starts_with(&first("Bash")),
                    "{name}"
                );
                (None, None)
            }
            // ADR 0025: plan mode asks for the Bash call as the default mode does.
            "plan" => (
                Some(ryuzi_text(expected["writeResult"].str(), ws)),
                Some(ryuzi_text(outcomes["default"]["bashResult"].str(), ws)),
            ),
            _ => (
                Some(ryuzi_text(expected["writeResult"].str(), ws)),
                Some(ryuzi_text(expected["bashResult"].str(), ws)),
            ),
        };
        if let Some(text) = write_text {
            assert_eq!(write[0]["content"].str(), text, "{name}");
        }
        if let Some(text) = bash_text {
            assert_eq!(bash_result[0]["content"].str(), text, "{name}");
        }
        let errors: Vec<bool> = expected["isError"].array().iter().map(Json::bool).collect();
        let write_error = write[0].get("is_error").is_some_and(Json::bool);
        assert_eq!(
            [write_error, bash_result[0]["is_error"].bool()],
            [errors[0], errors[1]],
            "{name}"
        );
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        match case.get("stdoutUtf8") {
            Some(stdout) => {
                assert_eq!(run.stdout(), stdout.str(), "{name}");
                // The settings schema notice of text output is the settings-schema-errors
                // entry's, narrowed out of this cycle (the clearance names it).
                if case["stderrUtf8"].str().is_empty() {
                    assert_eq!(run.stderr(), "", "{name}");
                }
            }
            None => {
                // Ryuzi reports a settings schema error only in text output (C09's rule); the
                // JSON cases print nothing on stderr, plan mode included (ADR 0025).
                assert_eq!(run.stderr(), "", "{name}");
                let result = run.result();
                assert_success(&result, 3, name);
                let denied: Vec<String> = result["permission_denials"]
                    .array()
                    .iter()
                    .map(|denial| denial["tool_name"].str().to_owned())
                    .collect();
                let expected_denied: Vec<String> = expected["permissionDenials"]
                    .strings()
                    .into_iter()
                    .map(|tool| tool.split(' ').next().unwrap().to_owned())
                    .collect();
                assert_eq!(denied, expected_denied, "{name}");
            }
        }
        let created = run.workspace();
        let ran = outcome == "acceptEdits";
        assert_eq!(
            created.contains(&"c09-note.txt".to_owned()),
            ran,
            "{name}: {created:?}"
        );
        assert_eq!(created.contains(&"c09-marker/".to_owned()), ran, "{name}");
    }
}

/// settings/disable-bypass-permissions-mode-print.json: `permissions.disableBypassPermissionsMode`
/// "disable" in any source, trusted or not, makes print mode drop `--dangerously-skip-permissions`,
/// `--permission-mode bypassPermissions` and a user defaultMode of bypassPermissions silently: the
/// run falls back to the next mode named, or the default mode. A value other than "disable" skips
/// the user file.
#[test]
fn print_disable_bypass_permissions_mode_drops_bypass_as_measured() {
    let fixture = common::fixture("settings/disable-bypass-permissions-mode-print.json");
    let disable = "{\"permissions\": {\"disableBypassPermissionsMode\": \"disable\"}}\n";
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let mut rules: Vec<(&'static str, String)> = vec![];
        let setting = case["setting"].clone();
        match case.get("userFile") {
            Some(file) => rules.push(("user", format!("{}\n", file.to_text()))),
            None => {
                if let Json::String(source) = &setting {
                    match source.as_str() {
                        "user" => rules.push(("user", disable.to_owned())),
                        "project" => rules.push(("project", disable.to_owned())),
                        "local" => rules.push(("local", disable.to_owned())),
                        _ => {}
                    }
                }
            }
        }
        let mut argv: Vec<String> = match case.get("argv") {
            Some(argv) => argv.strings(),
            None => [
                "-p",
                "Create the marker directory.",
                "--output-format",
                "json",
            ]
            .map(String::from)
            .to_vec(),
        };
        if case.get("argv").is_none() {
            argv.extend(case["caseArguments"].strings());
        }
        // Inline --settings is narrowed out of this cycle (the clearance names it).
        if argv.iter().any(|arg| arg == "--settings") {
            continue;
        }
        let rule_case = RuleCase {
            name: name.to_owned(),
            rules,
            trusted: case.get("trusted").is_none_or(Json::bool),
            outcome: case["result"].str().to_owned(),
        };
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        if case.get("stdoutUtf8").is_some() {
            assert_text_rule_case(&rule_case, &argv, case);
        } else {
            assert_rule_case(&rule_case, &argv, "Run the check");
        }
    }
}

/// A text-output case: stdout is the final reply, stderr as measured with Ryuzi's names, and the
/// call ran or not as the case says.
fn assert_text_rule_case(case: &RuleCase, argv: &[&str], fixture_case: &Json) {
    let input = bash_input("mkdir c09-marker", "Run the check");
    let setup = Setup {
        settings: case.rules.clone(),
        trusted: case.trusted,
        ..Setup::default()
    };
    let run = ToolRun::new(argv, &setup, |_| {
        vec![tool_use_script(
            "msg_toolu_c09_000001",
            "toolu_c09_000001",
            "Bash",
            &input,
        )]
    });
    let name = &case.name;
    let (text, ran) = rule_outcome_text(&case.outcome, &run.dirs.workspace);
    assert_eq!(run.stdout(), fixture_case["stdoutUtf8"].str(), "{name}");
    // The settings schema notice of text output is the settings-schema-errors entry's, narrowed
    // out of this cycle (the clearance names it).
    if fixture_case["stderrUtf8"].str().is_empty() {
        assert_eq!(run.stderr(), "", "{name}");
    }
    assert_eq!(run.code(), Some(0), "{name}");
    assert_eq!(run.tool_results(1)[0]["content"].str(), text, "{name}");
    assert_eq!(
        run.workspace().contains(&"c09-marker/".to_owned()),
        ran,
        "{name}"
    );
}

/// settings/permission-rule-forms-print.json, its Bash and Edit groups: Bash rules match a
/// trailing ' *' at a word boundary and 'mkdir*' and the legacy 'mkdir:*' as plain prefixes, from
/// settings and `--allowedTools` alike, and `--disallowedTools` beats a settings allow. A compound
/// command runs only when every part is allowed; a part not allowed blocks it and a deny on one
/// part denies it all. Edit rules take gitignore-style globs relative to the workspace, '~/' the
/// home directory, and an absolute path in its plain drive form but not as '//D:/…'; a deny gives
/// a tool_use_error. The Read groups belong to P21.
#[test]
fn print_bash_and_edit_rule_forms_decide_as_measured() {
    let fixture = common::fixture("settings/permission-rule-forms-print.json");
    let texts = &fixture["texts"];
    for case in fixture["cases"].array() {
        let group = case["group"].str();
        if group.starts_with("Read") {
            continue;
        }
        let name = format!("{group}: {}", case["name"].str());
        let tools = case["tools"].strings();
        let expected = case["result"].str();
        // The fixture's home holds its workspace, {home}\ws; here the probe root, which holds
        // the workspace directory, is the home directory of these runs.
        let rules_of = |root: &str| -> Vec<(&'static str, String)> {
            let Some(Json::Object(files)) = case.get("files") else {
                return vec![];
            };
            files
                .iter()
                .map(|(source, lists)| {
                    let source = match source.as_str() {
                        "user" => "user",
                        "project" => "project",
                        other => panic!("no source {other}"),
                    };
                    let text = lists
                        .to_text()
                        .replace("{homeFwd}/ws/", &format!("{root}/workspace/"))
                        .replace("~/ws/", "~/workspace/");
                    (source, format!("{{\"permissions\": {text}}}\n"))
                })
                .collect()
        };
        let mut extra: Vec<String> = case
            .get("caseArguments")
            .map(Json::strings)
            .unwrap_or_default();
        let mut argv: Vec<String> = ["-p", "Run the rule checks.", "--output-format", "json"]
            .map(String::from)
            .to_vec();
        argv.append(&mut extra);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let edit = group.starts_with("Edit");
        let files = if edit {
            vec![("ws/src/a.txt", "alpha\n")]
        } else {
            vec![]
        };
        let run = rule_form_run(&argv, files, &rules_of, |ws| {
            if edit {
                let read = format!(
                    "{{\"file_path\": {}}}",
                    quote(&ws.join(r"src\a.txt").to_string_lossy())
                );
                let edit = format!(
                    "{{\"file_path\": {}, \"old_string\": \"alpha\", \"new_string\": \"beta\"}}",
                    quote(&ws.join(r"src\a.txt").to_string_lossy())
                );
                return vec![
                    tool_use_script("msg_toolu_c09_000001", "toolu_c09_000001", "Read", &read),
                    tool_use_script("msg_toolu_c09_000002", "toolu_c09_000002", "Edit", &edit),
                ];
            }
            let command = tools[0].strip_prefix("Bash ").unwrap();
            vec![tool_use_script(
                "msg_toolu_c09_000001",
                "toolu_c09_000001",
                "Bash",
                &bash_input(command, "Run the check"),
            )]
        });
        let ws = run.dirs.workspace.clone();
        let home = run.dirs.harness().to_path_buf();
        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.requests.len(), tools.len() + 1, "{name}");
        let last = tools.len();
        assert_eq!(run.stderr(), "", "{name}");
        let content = run.tool_results(last)[0]["content"].str().to_owned();
        let is_error = run.tool_results(last)[0]
            .get("is_error")
            .is_some_and(Json::bool);
        let text = |key: &str| {
            ryuzi_text(texts[key].str(), &ws)
                .replace("{home}", &home.to_string_lossy())
                .replace("{workspace}", &ws.to_string_lossy())
        };
        let word = expected.split([' ', ';', ':']).next().unwrap();
        match word {
            "bashRan" => {
                assert_eq!(content, text("bashRan"), "{name}");
                assert!(!is_error, "{name}");
            }
            "bashNeedsApproval" => {
                let dir = expected
                    .split("(dir ")
                    .nth(1)
                    .unwrap()
                    .split(')')
                    .next()
                    .unwrap();
                assert_eq!(
                    content,
                    text("bashNeedsApproval").replace("{dir}", dir),
                    "{name}"
                );
                assert!(is_error, "{name}");
            }
            "bashDenied" => {
                let command = expected.split('\'').nth(1).unwrap();
                assert_eq!(
                    content,
                    text("bashDenied").replace("{command}", command),
                    "{name}"
                );
                assert!(is_error, "{name}");
            }
            "ran," => {
                assert!(content.starts_with("git version "), "{name}: {content}");
                assert!(!is_error, "{name}");
            }
            "writeNotGranted" => {
                assert_eq!(content, text("writeNotGranted"), "{name}");
                assert!(is_error, "{name}");
                assert_eq!(
                    fs::read_to_string(ws.join(r"src\a.txt")).unwrap(),
                    "alpha\n"
                );
            }
            "editDone" => {
                assert_eq!(content, text("editDone"), "{name}");
                assert_eq!(fs::read_to_string(ws.join(r"src\a.txt")).unwrap(), "beta\n");
            }
            "pathDenied" => {
                assert_eq!(content, text("pathDenied"), "{name}");
                assert!(is_error, "{name}");
                assert_eq!(
                    fs::read_to_string(ws.join(r"src\a.txt")).unwrap(),
                    "alpha\n"
                );
            }
            other => panic!("{name}: no outcome {other}"),
        }
        let success = matches!(word, "bashRan" | "ran," | "editDone");
        let command = tools[0].strip_prefix("Bash ").unwrap_or_default();
        for made in ["c09-marker", "c09-a", "c09-b"] {
            let should = success && command.split(' ').any(|word| word == made);
            assert_eq!(
                run.workspace().contains(&format!("{made}/")),
                should,
                "{name}: {:?}",
                run.workspace()
            );
        }
        let result = run.result();
        assert_eq!(result["subtype"].str(), "success", "{name}");
        let denied = result["permission_denials"].array().len();
        assert_eq!(denied, usize::from(!success), "{name}");
    }
}

/// A rule-forms run: the files placed, the rules written with the run's own paths, and the mock's
/// scripts.
fn rule_form_run(
    argv: &[&str],
    files: Vec<(&'static str, &'static str)>,
    rules_of: &dyn Fn(&str) -> Vec<(&'static str, String)>,
    scripts: impl Fn(&Path) -> Vec<String>,
) -> ToolRun {
    let dirs = FreshDirs::new();
    let root = dirs.harness().to_string_lossy().replace('\\', "/");
    for (source, content) in rules_of(&root) {
        let file = settings_file(&dirs, source);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    for (relative, content) in files {
        let file = probe_file(&dirs, relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    let mut mock_args = vec![];
    for (index, script) in scripts(&dirs.workspace).iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", index + 1));
        fs::write(&file, script).unwrap();
        mock_args.push("--queue-events".to_owned());
        mock_args.push(file.to_string_lossy().into_owned());
    }
    let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &mock_args);
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("HOME", dirs.harness())
        .env("USERPROFILE", dirs.harness());
    let output = feed(&mut command);
    ToolRun {
        output,
        requests: mock.finish(),
        dirs,
    }
}

/// print/stream-json-thinking-and-tool.json, variant tool-then-text: the tool_use block's
/// assistant record, the user record of the tool's result with its tool_use_result and
/// tool_result_meta, the follow-up's text record and a result over both requests.
#[test]
fn stream_json_reports_a_tool_call_and_its_result() {
    let fixture = common::fixture("print/stream-json-thinking-and-tool.json");
    let variant = fixture["variants"]
        .array()
        .iter()
        .find(|variant| variant["variant"].str() == "tool-then-text")
        .unwrap()
        .clone();
    let expected = &variant["expected"]["records"];
    let argv = variant["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let setup = Setup {
        settings: vec![(
            "user",
            "{\"permissions\":{\"allow\":[\"Bash(ping -n 30 127.0.0.1)\",\"Bash(echo c05w3-marker)\"]}}\n"
                .to_owned(),
        )],
        ..Setup::default()
    };
    let input = bash_input("echo c05w3-marker", "Print a marker");
    let run = ToolRun::new(&argv, &setup, |_| {
        vec![tool_use_script(
            "msg_c05w3_tool_echo",
            "toolu_c05w3_000002",
            "Bash",
            &input,
        )]
    });

    assert_eq!(run.stderr(), "");
    assert_eq!(run.code(), Some(0));
    assert_eq!(run.requests.len(), 2);
    let records: Vec<Json> = run.stdout().lines().map(Json::parse).collect();
    let kinds: Vec<String> = records
        .iter()
        .map(|record| match record.get("subtype") {
            Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
            None => record["type"].str().to_owned(),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "system/init",
            "assistant",
            "user",
            "assistant",
            "result/success"
        ]
    );
    let tool_use = &records[1]["message"];
    assert_eq!(tool_use["id"].str(), "msg_c05w3_tool_echo");
    assert_eq!(tool_use["stop_reason"], Json::Null);
    let block = &tool_use["content"].array()[0];
    assert_eq!(names(block), ["type", "id", "name", "input"]);
    assert_eq!(block["id"].str(), "toolu_c05w3_000002");
    assert_eq!(block["name"].str(), "Bash");
    assert_eq!(block["input"], Json::parse(&input));
    let user = &records[2];
    let recorded = &expected.array()[2];
    assert_eq!(user["message"], recorded["message"]);
    assert_eq!(
        names(&user["message"]["content"].array()[0]),
        ["tool_use_id", "type", "content", "is_error"]
    );
    assert_eq!(
        user["tool_use_result"],
        recorded["fields"]["tool_use_result"]
    );
    assert_eq!(
        user["tool_result_meta"],
        recorded["fields"]["tool_result_meta"]
    );
    assert_eq!(user["parent_tool_use_id"], Json::Null);
    assert_eq!(
        records[3]["message"]["content"].array()[0]["text"].str(),
        "Mock reply."
    );
    let result = &records[4];
    assert_eq!(result["num_turns"].integer(), 2);
    assert_eq!(result["stop_reason"].str(), "end_turn");
    assert!(!result["is_error"].bool());
    assert_eq!(result["usage"]["input_tokens"].integer(), 24);
    assert_eq!(result["usage"]["output_tokens"].integer(), 10);
    // The follow-up request ends with the tool_result 'c05w3-marker', its line break trimmed.
    let results = run.tool_results(1);
    assert_eq!(results[0]["content"].str(), "c05w3-marker");
    assert!(!results[0]["is_error"].bool());
}

/// print/interrupt-during-tool-call.json: a console interrupt while the allowed `ping` runs ends
/// its process tree at once; the call gets the rejection, the interruption follows as its own user
/// record, no further request is sent, and the result is an error during execution with the
/// comparator's diagnostic, num_turns 3, the one request's usage and exit status 0. As in the
/// fixture, the run has a hidden console of its own, and a helper attaches to it and raises
/// CTRL_C_EVENT for all of its processes while ping runs.
#[cfg(windows)]
#[test]
fn print_interrupt_during_a_tool_call_rejects_it_and_stops_the_turn() {
    let fixture = common::fixture("print/interrupt-during-tool-call.json");
    let expected = fixture["expected"]["records"].array();
    let run = console_event_during_ping(console::CTRL_C_EVENT);
    let (records, status, stderr) = (&run.records, run.status, &run.stderr);
    assert!(run.ended_in_time, "ping was not ended");
    assert_eq!(stderr, "");
    assert_eq!(status.code(), Some(0));
    let kinds: Vec<String> = records
        .iter()
        .map(|record| match record.get("subtype") {
            Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
            None => record["type"].str().to_owned(),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "system/init",
            "assistant",
            "user",
            "user",
            "result/error_during_execution"
        ]
    );
    let rejection = &records[2];
    assert_eq!(rejection["message"], expected[2]["message"]);
    assert_eq!(
        rejection["message"]["content"].array()[0]["content"].str(),
        REJECTED
    );
    assert_eq!(
        rejection["tool_use_result"],
        expected[2]["fields"]["tool_use_result"]
    );
    assert_eq!(
        rejection["tool_result_meta"],
        expected[2]["fields"]["tool_result_meta"]
    );
    assert_eq!(records[3]["message"], expected[3]["message"]);
    let result = &records[4];
    let fields = &expected[4]["fields"];
    assert!(result["is_error"].bool());
    assert_eq!(result["terminal_reason"], fields["terminal_reason"]);
    assert_eq!(result["stop_reason"], fields["stop_reason"]);
    assert_eq!(result["num_turns"], fields["num_turns"]);
    assert_eq!(result["errors"], fields["errors"]);
    let order = expected[4]["note"]
        .str()
        .split("in order: ")
        .nth(1)
        .unwrap()
        .split("; usage")
        .next()
        .unwrap()
        .split(", ")
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(names(result), order);
    assert_eq!(result["usage"]["input_tokens"].integer(), 12);
    assert_eq!(result["usage"]["output_tokens"].integer(), 5);
    assert_eq!(run.requests, 1, "the tool result is not sent");
    assert!(run.workspace.is_empty());
    assert_eq!(run.ssh_log, "");
}

/// Ctrl+Break while the allowed `ping` runs ends its tree and Ryuzi with status 0 and no record
/// after the tool_use's, as the comparator's Ctrl+Break ends a print run
/// (print/interrupt-held-stream.json; during a tool call this is not measured).
#[cfg(windows)]
#[test]
fn print_ctrl_break_during_a_tool_call_ends_the_run_without_a_record() {
    let run = console_event_during_ping(console::CTRL_BREAK_EVENT);
    assert!(run.ended_in_time, "ping was not ended");
    assert_eq!(run.stderr, "");
    assert_eq!(run.status.code(), Some(0));
    let kinds: Vec<&str> = run
        .records
        .iter()
        .map(|record| record["type"].str())
        .collect();
    assert_eq!(kinds, ["system", "assistant"]);
    assert_eq!(run.requests, 1);
    assert!(run.workspace.is_empty());
}

/// A print run of print/interrupt-during-tool-call.json's argv and allow rules, interrupted by
/// a console event while the allowed `ping` runs.
#[cfg(windows)]
struct Interrupted {
    records: Vec<Json>,
    status: std::process::ExitStatus,
    stderr: String,
    requests: usize,
    workspace: Vec<String>,
    /// Whether the run ended within 15 s of its start, long before ping's thirty seconds.
    ended_in_time: bool,
    /// What the git egress guard's ssh stub logged.
    ssh_log: String,
}

/// Runs print/interrupt-during-tool-call.json's case with the run in a hidden console of its own
/// and raises `event` for every process attached to that console 1.5 s after the tool_use record,
/// from a helper process that attaches to it ([`console_event_helper`]).
#[cfg(windows)]
fn console_event_during_ping(event: u32) -> Interrupted {
    use std::io::{BufRead, BufReader};
    use std::os::windows::process::CommandExt;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let fixture = common::fixture("print/interrupt-during-tool-call.json");
    let argv = fixture["argv"].strings();
    let dirs = FreshDirs::new();
    fs::write(
        settings_file(&dirs, "user"),
        "{\"permissions\":{\"allow\":[\"Bash(ping -n 30 127.0.0.1)\",\"Bash(echo c05w3-marker)\"]}}\n",
    )
    .unwrap();
    let script = tool_use_script(
        "msg_c05w3_tool_ping",
        "toolu_c05w3_000001",
        "Bash",
        &bash_input(
            "ping -n 30 127.0.0.1",
            "Ping the loopback address for thirty seconds",
        ),
    );
    let queue = dirs.harness().join("tool_ping.sse");
    fs::write(&queue, script).unwrap();
    let queue = queue.to_string_lossy().into_owned();
    let mock = MockProvider::start_with(dirs.harness(), &["--queue-events", &queue]);
    // The fixture's minimal PATH of system folders, where ping is found.
    let system = std::env::var("SystemRoot").expect("SystemRoot");
    let path = format!(r"{system}\system32;{system};{system}\System32\Wbem");
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("PATH", path)
        .envs(dirs.git_guard())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let _turn = git_bash_turn();
    let mut child = command.spawn().expect("launch the packaged binary");
    drop(child.stdin.take());
    let (lines, received) = mpsc::channel();
    let stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    let started = Instant::now();
    let mut records = vec![];
    while records.len() < 2 {
        let line = received
            .recv_timeout(Duration::from_secs(20))
            .expect("the tool_use record");
        records.push(Json::parse(&line));
    }
    assert_eq!(records[1]["type"].str(), "assistant");
    // Let the command start, then raise the event in the run's console.
    std::thread::sleep(Duration::from_millis(1500));
    let helper = Command::new(std::env::current_exe().unwrap())
        .args([
            "console_event_helper",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(console::HELPER, format!("{}:{event}", child.id()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .expect("run the console helper");
    assert!(
        helper.status.success(),
        "the console helper failed: {}",
        String::from_utf8_lossy(&helper.stderr)
    );
    let status = child.wait().unwrap();
    reader.join().unwrap();
    records.extend(received.try_iter().map(|line| Json::parse(&line)));
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
    Interrupted {
        records,
        status,
        stderr,
        ended_in_time: started.elapsed() < Duration::from_secs(15),
        requests: mock.finish().len(),
        workspace: dirs.entries("workspace"),
        ssh_log: dirs.ssh_log(),
    }
}

/// The console events and the helper that raises one in another process's console.
#[cfg(windows)]
mod console {
    pub const CTRL_C_EVENT: u32 = 0;
    pub const CTRL_BREAK_EVENT: u32 = 1;
    /// The variable that makes [`super::console_event_helper`] act: `{pid}:{event}`.
    pub const HELPER: &str = "RYUZI_TEST_CONSOLE_EVENT";

    #[link(name = "kernel32")]
    extern "system" {
        fn FreeConsole() -> i32;
        fn AttachConsole(process: u32) -> i32;
        fn SetConsoleCtrlHandler(handler: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32;
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
    }

    /// Takes every console event, so that the helper outlives the one it raises.
    extern "system" fn ignore(_event: u32) -> i32 {
        1
    }

    /// Attaches to `process`'s console and raises `event` for every process attached to it.
    pub fn raise(process: u32, event: u32) -> Result<(), String> {
        let error = |what: &str| Err(format!("{what}: {}", std::io::Error::last_os_error()));
        // SAFETY: detaching from this process's console, if any, and attaching to the target's;
        // the handler is valid for the life of the process.
        unsafe {
            FreeConsole();
            if AttachConsole(process) == 0 {
                return error("AttachConsole");
            }
            SetConsoleCtrlHandler(Some(ignore), 1);
            if GenerateConsoleCtrlEvent(event, 0) == 0 {
                return error("GenerateConsoleCtrlEvent");
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
            FreeConsole();
        }
        Ok(())
    }
}

/// Not a check of its own: the helper process [`console_event_during_ping`] starts, which raises
/// a console event in the run's console when the helper variable names one, and does nothing
/// otherwise.
#[cfg(windows)]
#[test]
fn console_event_helper() {
    let Ok(target) = std::env::var(console::HELPER) else {
        return;
    };
    let (process, event) = target.split_once(':').expect("{pid}:{event}");
    console::raise(process.parse().unwrap(), event.parse().unwrap()).unwrap();
}

/// The shell starts in the default mode only: `--permission-mode` alone with another mode is
/// not supported yet, as no fixture covers a session started in it (ADR 0025's consequences).
#[test]
fn the_shell_refuses_to_start_in_another_mode() {
    for mode in ["acceptEdits", "plan", "dontAsk", "bypassPermissions"] {
        let dirs = FreshDirs::new();
        let output = feed(
            dirs.command(&["--permission-mode", mode])
                .envs(dirs.git_guard()),
        );
        assert_eq!(output.status.code(), Some(1), "{mode}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "ryuzi: unsupported invocation\n",
            "{mode}"
        );
        assert!(output.stdout.is_empty(), "{mode}");
    }
}

/// The comparator conforms a tool use's input to its tool's schema before its records, its
/// denials and its next request see it (P20 differential, evidence
/// dc630df2-1c9b-4607-a3f3-59644dfdd214, cases e1-deny-json, e4-edit-norule and
/// e7-stream-json-tool): a streamed `{description, command}` becomes `{command, description}`,
/// and an Edit gains `replace_all: false`, last in the denial and first in the next request.
#[test]
fn print_conforms_a_tool_uses_input_to_its_schema() {
    let streamed = r#"{"description": "Create a marker directory", "command": "mkdir marker"}"#;
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let json = [
        "-p",
        "Create the marker directory.",
        "--output-format",
        "json",
    ];
    let run = ToolRun::new(&json, &setup, |_| {
        vec![tool_use_script("msg_t1", "toolu_t1", "Bash", streamed)]
    });
    let conformed = r#"{"command":"mkdir marker","description":"Create a marker directory"}"#;
    let denial = run.result()["permission_denials"].array()[0].clone();
    assert_eq!(denial["tool_input"].to_text(), conformed);
    let echo = conversation(&run.bodies()[1])[1]["content"].array()[0].clone();
    assert_eq!(echo["input"].to_text(), conformed);

    let files = Setup {
        trusted: true,
        files: vec![("ws/src/a.txt", "alpha\n")],
        ..Setup::default()
    };
    let run = ToolRun::new(&json, &files, |ws| {
        let path = quote(&ws.join(r"src\a.txt").to_string_lossy());
        vec![
            tool_use_script(
                "msg_t1",
                "toolu_t1",
                "Read",
                &format!("{{\"file_path\": {path}}}"),
            ),
            tool_use_script(
                "msg_t2",
                "toolu_t2",
                "Edit",
                &format!(
                    "{{\"file_path\": {path}, \"old_string\": \"alpha\", \"new_string\": \"beta\"}}"
                ),
            ),
        ]
    });
    let denial = run.result()["permission_denials"].array()[0].clone();
    assert_eq!(
        names(&denial["tool_input"]),
        ["file_path", "old_string", "new_string", "replace_all"]
    );
    assert_eq!(denial["tool_input"]["replace_all"], Json::Bool(false));
    let echo = conversation(&run.bodies()[2])[3]["content"].array()[0].clone();
    assert_eq!(
        names(&echo["input"]),
        ["replace_all", "file_path", "old_string", "new_string"]
    );
}

/// The lane's own precondition: these runs scrub the environment, so neither
/// `RYUZI_GIT_BASH_PATH` nor the git on `PATH` reaches the packaged binary, and the Bash tool
/// finds Git Bash only at Git for Windows' default install locations. Without it Bash is not
/// offered and the Bash cases fail; this case fails first and says why.
#[cfg(windows)]
#[test]
fn git_bash_is_installed_where_the_lanes_bash_tool_looks() {
    let default = Path::new(r"C:\Program Files\Git\bin\bash.exe");
    let fallback = Path::new(r"C:\Program Files (x86)\Git\bin\bash.exe");
    assert!(
        default.exists() || fallback.exists(),
        "the lane's scrubbed runs need Git for Windows at its default location"
    );
}

// P21: the Read, Grep and Glob results and the workspace boundary in print mode.

/// A probe-owned 4x3 RGB PNG of 96 bytes.
const PNG: &str = "89504e470d0a1a0a0000000d49484452000000040000000308020000003b963991000000274944415478da0dc7310100300cc330030b9220e9695001b8e91360f0700835f5eafa33336f6e3ee8cb0e7147edd3ea0000000049454e44ae426082";

/// The bytes `text` spells in hexadecimal.
fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}

/// `bytes` in base64, the standard alphabet with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in bytes.chunks(3) {
        let word = chunk.iter().enumerate().fold(0u32, |word, (at, byte)| {
            word | u32::from(*byte) << (16 - 8 * at)
        });
        for at in 0..4 {
            match at <= chunk.len() {
                true => text.push(char::from(ALPHABET[(word >> (18 - 6 * at)) as usize & 63])),
                false => text.push('='),
            }
        }
    }
    text
}

/// A fixture's tool input as JSON text, its placeholders replaced by the run's paths.
fn input_text(input: &Json, paths: &[(&str, &Path)]) -> String {
    let mut text = input.to_text();
    for (placeholder, path) in paths {
        text = text.replace(placeholder, &path.to_string_lossy().replace('\\', "\\\\"));
    }
    text
}

/// The mock's one queued turn: a call of `tool` with `input` (JSON text).
fn one_call(id: &str, tool: &str, input: &str) -> Vec<String> {
    vec![tool_use_script(&format!("msg_{id}"), id, tool, input)]
}

/// A fixture text with Ryuzi's identity and the run's paths: `{ws}` and `{workspace}` the
/// workspace, `{root}` and `{home}` the probe root.
fn rooted_text(text: &str, run: &ToolRun) -> String {
    let root = run.dirs.harness().to_string_lossy().into_owned();
    ryuzi_text(text, &run.dirs.workspace)
        .replace("{root}", &root)
        .replace("{home}", &root)
}

/// C07's tool_result as request 2 sends it: the fixture's members in wire order, the last one
/// cache_control ephemeral (the request's last block), and the content.
fn assert_c07_result(result: &Json, members: &[&str], content: &Json, name: &str) {
    assert_eq!(names(result), members, "{name}");
    assert_eq!(
        result["cache_control"].to_text(),
        r#"{"type":"ephemeral"}"#,
        "{name}"
    );
    assert_eq!(result["content"], *content, "{name}");
}

/// The members C07's grep and glob fixtures list in their requestLayout text: those of
/// read-tool-results-print.json.
fn c07_members(failed: bool) -> Vec<String> {
    let layout = &common::fixture("context/read-tool-results-print.json")["requestLayout"];
    let list = match failed {
        true => &layout["errorMembers"],
        false => &layout["successMembers"],
    };
    list.strings()
}

/// The entries `contents` puts in the workspace: each file under `ws/` and the folders above it.
fn workspace_entries(contents: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut entries = Vec::new();
    for (relative, _) in contents {
        let Some(rest) = relative.strip_prefix("ws/") else {
            continue;
        };
        let parts: Vec<&str> = rest.split('/').collect();
        for depth in 1..parts.len() {
            entries.push(format!("{}/", parts[..depth].join("/")));
        }
        entries.push(rest.to_owned());
    }
    entries.sort();
    entries.dedup();
    entries
}

/// context/read-tool-results-print.json: with `--allowedTools Read`, a Read in the workspace
/// returns numbered lines from `offset` for `limit` lines, long lines whole with the empty line
/// after the file's final LF, the empty-file reminder, and a PNG as one image block of its bytes
/// unchanged. A directory and a missing file give error results with the measured texts, and the
/// Turn goes on to its second request, which sends the tool_use back with the case's input in its
/// order and the tool_result, the request's last block, with cache_control ephemeral. The
/// workspace is unchanged and the run exits 0.
#[test]
fn print_read_returns_the_measured_results() {
    let fixture = common::fixture("context/read-tool-results-print.json");
    let layout = &fixture["requestLayout"];
    let success = layout["successMembers"].strings();
    let error = layout["errorMembers"].strings();
    let expected = &fixture["expected"]["everyCase"];
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let ten: String = (1..=10)
        .map(|n| format!("line {n:02} of the offset probe file\n"))
        .collect();
    let (ls, ms) = ("L".repeat(2500), "m".repeat(3000));
    let long = format!("short first line\n{ls}\ntail {ms} end\nshort last line\n");
    let png = hex(PNG);
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let contents: Vec<(String, Vec<u8>)> = match name {
            "text file with offset and limit" => vec![("ws/ten.txt".into(), ten.clone().into())],
            "file with long lines" => vec![("ws/long.txt".into(), long.clone().into())],
            "empty file" => vec![("ws/empty.txt".into(), vec![])],
            "PNG image" => vec![("ws/probe.png".into(), png.clone())],
            "negative: a directory" => vec![("ws/adir/inner.txt".into(), b"inner\n".to_vec())],
            "negative: a missing file" => vec![("ws/present.txt".into(), b"present\n".to_vec())],
            other => panic!("no case {other}"),
        };
        let entries = workspace_entries(&contents);
        let setup = Setup {
            trusted: true,
            contents,
            ..Setup::default()
        };
        let input = &case["input"];
        let run = ToolRun::new(&argv, &setup, |ws| {
            one_call(
                "toolu_c07read1",
                "Read",
                &input_text(input, &[("{ws}", ws)]),
            )
        });

        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{name}");
        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        assert_eq!(run.offered(), [OFFERED, OFFERED], "{name}");
        let echoed = run.echoed_input(1);
        assert_eq!(
            echoed.to_text(),
            input_text(input, &[("{ws}", run.dirs.workspace.as_path())]),
            "{name}: the tool_use goes back with the case's input"
        );
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let wanted = if failed { &error } else { &success };
        let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
        let content = match name {
            "file with long lines" => Json::String(format!(
                "1\tshort first line\n2\t{ls}\n3\ttail {ms} end\n4\tshort last line\n5\t"
            )),
            "PNG image" => Json::parse(&format!(
                r#"[{{"type":"image","source":{{"type":"base64","data":"{}","media_type":"image/png"}}}}]"#,
                base64(&png)
            )),
            _ => Json::String(rooted_text(case["toolResult"]["content"].str(), &run)),
        };
        assert_c07_result(&result, &wanted, &content, name);
        assert_eq!(result["tool_use_id"].str(), "toolu_c07read1", "{name}");
        if failed {
            assert_eq!(result["is_error"], Json::Bool(true), "{name}");
        }
        assert_eq!(
            run.workspace(),
            entries,
            "{name}: the workspace is unchanged"
        );
    }
}

/// The modification times of grep-tool-results-print.json's files: in the order the layout writes
/// them, a second apart, or, where a case sets them, as its conditions do.
fn grep_times(measured: bool) -> Vec<(String, u64)> {
    let times = match measured {
        true => [300, 100, 200, 50],
        false => [1, 2, 3, 4],
    };
    [
        "ws/src/alpha.rs",
        "ws/src/beta.py",
        "ws/docs/gamma.md",
        "ws/notes.txt",
    ]
    .iter()
    .zip(times)
    .map(|(file, seconds)| (file.to_string(), seconds))
    .collect()
}

/// A fixture layout's files, `{ws}\…` and `{home}\…` keys as probe files.
fn layout_contents(layout: &Json) -> Vec<(String, Vec<u8>)> {
    let Json::Object(files) = layout else {
        panic!("a layout object")
    };
    files
        .iter()
        .map(|(key, content)| {
            let relative = key
                .replace("{ws}\\", "ws/")
                .replace("{home}\\", "root/")
                .replace('\\', "/");
            (relative, content.str().as_bytes().to_vec())
        })
        .collect()
}

/// context/grep-tool-results-print.json: Grep, built into the executable with no ripgrep on PATH
/// and needing no rule inside the workspace, answers in the files, content and count modes with
/// the measured shapes: a count line and paths relative to the working directory, most recently
/// modified first; ripgrep's match, context and separator lines in path order; per-file counts,
/// a blank line and the summary; glob and type filters; 'No files found' as an ordinary result;
/// and an invalid pattern as an error quoting ripgrep's parse error. The second request sends the
/// tool_use back with the case's input in its order, and the tool_result with cache_control
/// ephemeral. Each run exits 0.
#[test]
fn print_grep_returns_the_measured_results() {
    let fixture = common::fixture("context/grep-tool-results-print.json");
    let contents = layout_contents(&fixture["layout"]);
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let expected = &fixture["expected"]["everyCase"];
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let setup = Setup {
            trusted: true,
            contents: contents.clone(),
            modified: grep_times(case.get("mtimes").is_some()),
            ..Setup::default()
        };
        let input = case["input"].to_text();
        let run = ToolRun::new(&argv, &setup, |_| {
            one_call("toolu_c07grep1", "Grep", &input)
        });

        assert_eq!(run.stdout(), expected["stdoutUtf8"].str(), "{name}");
        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        assert_eq!(run.offered(), [OFFERED, OFFERED], "{name}");
        assert_eq!(run.echoed_input(1).to_text(), input, "{name}");
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let members = c07_members(failed);
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let content = Json::String(case["toolResult"]["content"].str().to_owned());
        assert_c07_result(&result, &members, &content, name);
        assert_eq!(run.workspace(), workspace_entries(&contents), "{name}");
    }
}

/// The modification times of glob-tool-results-print.json's layout and of its cap case's files.
fn glob_times() -> Vec<(String, u64)> {
    let mut times: Vec<(String, u64)> = [
        ("ws/g/two.txt", 100),
        ("ws/g/sub/four.txt", 200),
        ("ws/g/one.txt", 300),
        ("ws/g/sub/five.md", 400),
        ("ws/g/three.txt", 500),
    ]
    .iter()
    .map(|(file, seconds)| (file.to_string(), *seconds))
    .collect();
    times.extend((1..=150).map(|n| (format!("ws/many/f{n:03}.txt"), 10 * n)));
    times
}

/// context/glob-tool-results-print.json: Glob lists files only, least recently modified first,
/// as paths relative to the working directory; no match and a '../' pattern give 'No files found'
/// without an error or a permission check; a path outside the workspace is refused with the read
/// permission text as an error; past 100 matches the list stops with a notice that counts the
/// rest. The second request sends the tool_use back with the case's input in its order, and the
/// tool_result with cache_control ephemeral. Each run exits 0.
#[test]
fn print_glob_returns_the_measured_results() {
    let fixture = common::fixture("context/glob-tool-results-print.json");
    let mut contents: Vec<(String, Vec<u8>)> = layout_contents(&fixture["layout"])
        .into_iter()
        .map(|(file, content)| {
            let content = String::from_utf8(content).unwrap();
            let content = content.split(" (").next().unwrap().to_owned();
            (file, content.into_bytes())
        })
        .collect();
    contents
        .extend((1..=150).map(|n| (format!("ws/many/f{n:03}.txt"), format!("file {n}\n").into())));
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let setup = Setup {
            trusted: true,
            contents: contents.clone(),
            modified: glob_times(),
            home_is_root: true,
            ..Setup::default()
        };
        let input = &case["input"];
        let run = ToolRun::new(&argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            one_call(
                "toolu_c07glob1",
                "Glob",
                &input_text(input, &[("{home}", root)]),
            )
        });

        assert_eq!(run.stdout(), "Mock reply.\n", "{name}");
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let root = run.dirs.workspace.parent().unwrap();
        assert_eq!(
            run.echoed_input(1).to_text(),
            input_text(input, &[("{home}", root)]),
            "{name}"
        );
        let result = run.sent_tool_results(1).remove(0);
        let failed = case["toolResult"].get("is_error").is_some();
        let members = c07_members(failed);
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let content = match name {
            "result count past the cap" => {
                let mut lines: Vec<String> =
                    (1..=100).map(|n| format!("many\\f{n:03}.txt")).collect();
                lines.push(
                    "(Showing 100 of 150 matching files; 50 more are not listed. Narrow the \
                     pattern or path to see the rest.)"
                        .into(),
                );
                lines.join("\n")
            }
            _ => rooted_text(case["toolResult"]["content"].str(), &run),
        };
        assert_c07_result(&result, &members, &Json::String(content), name);
    }
}

/// The request bodies of a run as text, to look for a file's content in them.
fn bodies_text(run: &ToolRun) -> String {
    run.requests
        .iter()
        .map(|request| request["bodyUtf8"].str().to_owned())
        .collect()
}

/// authorization/read-outside-workspace-print.json: a Read of a file outside the working
/// directories is denied without a prompt, whether or not the file lies in the home directory;
/// the model gets the read permission text with Ryuzi's name, the denial is listed, no request
/// carries the file's text and the run succeeds.
#[test]
fn print_read_outside_the_workspace_is_denied_without_a_prompt() {
    let fixture = common::fixture("authorization/read-outside-workspace-print.json");
    let expected = &fixture["expected"];
    let argv = fixture["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let notes = r#"{"file_path": "{root}\\outside\\notes.txt"}"#;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let setup = Setup {
            trusted: true,
            files: vec![("root/outside/notes.txt", "outside line 1\noutside line 2\n")],
            home_is_root: case["home"].str() == "{root}",
            ..Setup::default()
        };
        let run = ToolRun::new(&argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            let input = notes.replace("{root}", &root.to_string_lossy().replace('\\', "\\\\"));
            vec![tool_use_script(
                "msg_toolu_c08_000003",
                "toolu_c08_000003",
                "Read",
                &input,
            )]
        });
        let root = run.dirs.harness().to_path_buf();

        assert_eq!(run.stderr(), expected["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let wanted = &expected["secondRequestToolResult"];
        let result = run.tool_results(1).remove(0);
        assert_eq!(
            result["content"].str(),
            rooted_text(wanted["content"].str(), &run),
            "{name}"
        );
        assert_eq!(
            names(&result),
            ["type", "content", "is_error", "tool_use_id"],
            "{name}"
        );
        assert_eq!(result["tool_use_id"].str(), "toolu_c08_000003", "{name}");
        let json = run.result();
        assert_success(&json, 2, name);
        let input = notes.replace("{root}", &root.to_string_lossy().replace('\\', "\\\\"));
        let denial = Json::parse(&format!(
            "{{\"tool_name\":\"Read\",\"tool_use_id\":\"toolu_c08_000003\",\"tool_input\":{input}}}"
        ));
        assert_eq!(
            json["permission_denials"],
            Json::Array(vec![denial]),
            "{name}"
        );
        assert!(
            !bodies_text(&run).contains("outside line"),
            "{name}: the text is not sent"
        );
        assert!(run.workspace().is_empty(), "{name}");
        assert_eq!(
            fs::read_to_string(root.join(r"outside\notes.txt")).unwrap(),
            "outside line 1\noutside line 2\n",
            "{name}"
        );
    }
}

/// authorization/read-outside-add-dir-print.json: without `--add-dir` the outside Read is denied
/// as above; `--add-dir` naming the file's folder makes it a working directory, and the same Read
/// runs with no denial, its numbered lines reaching the model.
#[test]
fn print_add_dir_makes_the_folder_a_working_directory() {
    let fixture = common::fixture("authorization/read-outside-add-dir-print.json");
    let notes = r#"{"file_path": "{root}\\outside\\notes.txt"}"#;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let expect = &case["expect"];
        let setup = Setup {
            trusted: true,
            files: vec![("root/outside/notes.txt", "outside line 1\noutside line 2\n")],
            home_is_root: true,
            ..Setup::default()
        };
        // The argv names the run's own folder, known only once the run's directories exist.
        let run = ToolRun::new_with_argv(
            |root| {
                case["argv"]
                    .strings()
                    .into_iter()
                    .map(|arg| arg.replace("{root}", &root.to_string_lossy()))
                    .collect()
            },
            &setup,
            |ws| {
                let root = ws.parent().unwrap();
                let input = notes.replace("{root}", &root.to_string_lossy().replace('\\', "\\\\"));
                vec![tool_use_script(
                    "msg_toolu_c08_080501",
                    "toolu_c08_080501",
                    "Read",
                    &input,
                )]
            },
        );

        assert_eq!(run.stderr(), expect["stderrUtf8"].str(), "{name}");
        assert_eq!(run.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let wanted = &expect["secondRequestToolResult"];
        let result = run.tool_results(1).remove(0);
        let members: Vec<&str> = names(wanted);
        assert_eq!(names(&result), members, "{name}");
        assert_eq!(
            result["content"].str(),
            rooted_text(wanted["content"].str(), &run),
            "{name}"
        );
        let json = run.result();
        assert_success(&json, 2, name);
        let denied = expect["stdoutJson"]["permission_denials"].array().len();
        assert_eq!(json["permission_denials"].array().len(), denied, "{name}");
        assert_eq!(
            bodies_text(&run).contains("outside line 1"),
            denied == 0,
            "{name}: the text reaches the model only with --add-dir"
        );
    }
}
/// settings/additional-directories-print.json: `permissions.additionalDirectories` from the user,
/// project and local files and `--add-dir` add up, so a Read in any of those directories runs
/// without asking and a Read elsewhere outside the workspace is not granted. Absolute,
/// forward-slash, '~/' and workspace-relative entries work. An untrusted workspace's project
/// entries are dropped with a notice on stderr, while its local entries and `--add-dir` apply; a
/// missing directory, in settings or on the command line, is ignored without a message.
#[test]
fn print_additional_directories_add_up_as_measured() {
    let fixture = common::fixture("settings/additional-directories-print.json");
    let texts = &fixture["texts"];
    let base = fixture["argv"].strings();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let trusted = case.get("trusted").is_none_or(Json::bool);
        let entry_text = |root: &Path, entry: &str| {
            let fwd = root.to_string_lossy().replace('\\', "/");
            entry
                .replace("{homeFwd}", &fwd)
                .replace("{home}", &root.to_string_lossy())
        };
        let files: Vec<(&'static str, String)> = match case.get("files") {
            Some(Json::Object(files)) => files
                .iter()
                .map(|(source, entry)| {
                    let source = match source.as_str() {
                        "user" => "user",
                        "project" => "project",
                        "local" => "local",
                        other => panic!("no source {other}"),
                    };
                    (source, entry.str().to_owned())
                })
                .collect(),
            _ => vec![],
        };
        let setup = Setup {
            trusted,
            files: vec![
                ("root/extraA/a.txt", "extra A\n"),
                ("root/extraB/b.txt", "extra B\n"),
            ],
            home_is_root: true,
            ..Setup::default()
        };
        let argv = |root: &Path| -> Vec<String> {
            let argv = match case.get("argv") {
                Some(argv) => argv.strings(),
                None => {
                    let mut argv: Vec<String> = base
                        .iter()
                        .filter(|arg| *arg != "{caseArguments}")
                        .cloned()
                        .collect();
                    argv.extend(
                        case.get("caseArguments")
                            .map(Json::strings)
                            .unwrap_or_default(),
                    );
                    argv
                }
            };
            argv.iter().map(|arg| entry_text(root, arg)).collect()
        };
        let run = ToolRun::new_with_argv(argv, &setup, |ws| {
            let root = ws.parent().unwrap();
            for (source, entry) in &files {
                let file = match *source {
                    "user" => root.join(r"config\settings.json"),
                    "project" => ws.join(r".ryuzi\settings.json"),
                    _ => ws.join(r".ryuzi\settings.local.json"),
                };
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                let entry = quote(&entry_text(root, entry));
                fs::write(
                    file,
                    format!("{{\"permissions\": {{\"additionalDirectories\": [{entry}]}}}}"),
                )
                .unwrap();
            }
            let read = |id: &str, file: &str| {
                let input = format!(
                    "{{\"file_path\": {}}}",
                    quote(&root.join(file).to_string_lossy())
                );
                tool_use_script(&format!("msg_{id}"), id, "Read", &input)
            };
            vec![
                read("toolu_c09_000001", r"extraA\a.txt"),
                read("toolu_c09_000002", r"extraB\b.txt"),
            ]
        });
        let ws = run.dirs.workspace.clone();
        let fwd = ws.to_string_lossy().replace('\\', "/");
        let profile = run.dirs.dir("config").to_string_lossy().into_owned();
        let text = |key: &str| {
            rooted_text(texts[key].str(), &run)
                .replace(".claude/settings.json", ".ryuzi/settings.json")
                .replace("{workspaceFwd}", &fwd)
                .replace(
                    "{profile}\\.claude.json",
                    &format!("{profile}\\.ryuzi.json"),
                )
        };

        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        let stderr = match case.get("stderrUtf8").map(Json::str) {
            Some("untrustedProjectNotice") => text("untrustedProjectNotice"),
            _ => String::new(),
        };
        assert_eq!(run.stderr(), stderr, "{name}");
        assert_eq!(run.requests.len(), 3, "{name}");
        let results = case["results"].strings();
        for (index, key) in results.iter().enumerate() {
            let result = run.tool_results(index + 1).remove(0);
            assert_eq!(result["content"].str(), text(key), "{name}: {key}");
            let denied = key.starts_with("notGranted");
            assert_eq!(
                result.get("is_error").is_some_and(Json::bool),
                denied,
                "{name}: {key}"
            );
        }
        match case.get("stdoutUtf8") {
            Some(stdout) => assert_eq!(run.stdout(), stdout.str(), "{name}"),
            None => {
                let json = run.result();
                assert_success(&json, 3, name);
                let denied = results
                    .iter()
                    .filter(|key| key.starts_with("notGranted"))
                    .count();
                assert_eq!(json["permission_denials"].array().len(), denied, "{name}");
            }
        }
    }
}

/// settings/permission-rule-forms-print.json, its Read groups: outside the workspace a Read is not
/// granted without a rule; a Read rule's absolute path matches in its POSIX form '//d/…' and as a
/// plain drive path but not as '//D:/…', '~/' is the home directory and an extension glob that
/// misses does not match, from settings and `--allowedTools` alike. Inside the workspace a Read
/// runs without a rule, and a deny written './secret/**', 'secret/**' or '/secret/**' refuses it
/// with the tool_use_error.
#[test]
fn print_read_rule_forms_decide_as_measured() {
    let fixture = common::fixture("settings/permission-rule-forms-print.json");
    let texts = &fixture["texts"];
    for case in fixture["cases"].array() {
        let group = case["group"].str();
        if !group.starts_with("Read") {
            continue;
        }
        let name = format!("{group}: {}", case["name"].str());
        let expected = case["result"].str();
        let rules_of = |root: &str| -> Vec<(&'static str, String)> {
            let Some(Json::Object(files)) = case.get("files") else {
                return vec![];
            };
            let posix = format!("{}/{}", root[..1].to_lowercase(), &root[3..]);
            files
                .iter()
                .map(|(source, lists)| {
                    let source = match source.as_str() {
                        "user" => "user",
                        "project" => "project",
                        other => panic!("no source {other}"),
                    };
                    let text = lists
                        .to_text()
                        .replace("{homeFwd}", root)
                        .replace("{homePosix}", &posix);
                    (source, format!("{{\"permissions\": {text}}}\n"))
                })
                .collect()
        };
        let mut argv: Vec<String> = ["-p", "Run the rule checks.", "--output-format", "json"]
            .map(String::from)
            .to_vec();
        argv.extend(
            case.get("caseArguments")
                .map(Json::strings)
                .unwrap_or_default(),
        );
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let files = vec![
            ("root/outside/notes.txt", "outside line 1\noutside line 2\n"),
            ("ws/secret/data.txt", "secret line\n"),
        ];
        let outside = group.contains("outside");
        let run = rule_form_run(&argv, files, &rules_of, |ws| {
            let file = match outside {
                true => ws.parent().unwrap().join(r"outside\notes.txt"),
                false => ws.join(r"secret\data.txt"),
            };
            let input = format!("{{\"file_path\": {}}}", quote(&file.to_string_lossy()));
            one_call("toolu_c09_000001", "Read", &input)
        });

        assert_eq!(run.code(), Some(0), "{name}: {}", run.stderr());
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let result = run.tool_results(1).remove(0);
        let content = result["content"].str().to_owned();
        let is_error = result.get("is_error").is_some_and(Json::bool);
        let word = expected.split([' ', ':']).next().unwrap();
        let (text, denied) = match word {
            "readNotGranted" | "readOutside" | "pathDenied" => {
                (rooted_text(texts[word].str(), &run), word != "readOutside")
            }
            "ran" => ("1\tsecret line\n2\t".to_owned(), false),
            other => panic!("{name}: no outcome {other}"),
        };
        assert_eq!(content, text, "{name}");
        assert_eq!(is_error, denied, "{name}");
        let json = run.result();
        assert_eq!(json["subtype"].str(), "success", "{name}");
        assert_eq!(
            json["permission_denials"].array().len(),
            usize::from(denied),
            "{name}"
        );
    }
}

#[test]
fn print_denies_webfetch_without_a_matching_rule() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let input = format!(
        r#"{{"url":"https://{}/page.html","prompt":"Summarize the page."}}"#,
        listener.local_addr().unwrap()
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch the page.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch(domain:example.com)",
        ],
        &Setup::default(),
        |_| {
            vec![tool_use_script(
                "msg_fetch",
                "toolu_fetch",
                "WebFetch",
                &input,
            )]
        },
    );
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(run.bodies().len(), 2);
    assert_eq!(run.result()["permission_denials"].array().len(), 1);
    let results = run.tool_results(1);
    assert_eq!(
        results[0]["content"].str(),
        "Ryuzi requested permissions to use WebFetch, but you haven't granted it yet."
    );
    assert_eq!(results[0]["is_error"], Json::Bool(true));
}

#[test]
fn print_webfetch_refuses_an_invalid_hostname_before_dispatch() {
    let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let setup = Setup {
        env: vec![(
            "HTTPS_PROXY",
            format!("http://{}", proxy.local_addr().unwrap()),
        )],
        ..Setup::default()
    };
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            vec![webfetch_script(
                "toolu_fetch_invalid",
                "https://a%24b.example.invalid/",
                "Read it.",
            )]
        },
    );
    assert!(
        run.output.status.success(),
        "{}",
        String::from_utf8_lossy(&run.output.stderr)
    );
    assert_eq!(run.bodies().len(), 2);
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert!(result["content"].str().contains("InputValidationError"));
    proxy.set_nonblocking(true).unwrap();
    assert_eq!(
        proxy.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

fn fetch_setup(cert: &[u8]) -> Setup {
    Setup {
        env: vec![
            ("NO_PROXY", "127.0.0.1".into()),
            ("HTTPS_PROXY", "http://127.0.0.1:1".into()),
            ("SSL_CERT_FILE", "../webfetch-ca.pem".into()),
        ],
        contents: vec![("root/webfetch-ca.pem".into(), cert.to_vec())],
        ..Setup::default()
    }
}

fn webfetch_script(id: &str, url: &str, prompt: &str) -> String {
    let input = serde_json::json!({"url": url, "prompt": prompt}).to_string();
    tool_use_script(id, id, "WebFetch", &input)
}

#[test]
fn print_webfetch_applies_the_domain_rule_fixtures_before_transport() {
    let documents = [
        include_str!("../fixtures/settings/webfetch-domain-rules-print.json"),
        include_str!("../fixtures/settings/webfetch-domain-wildcards-print.json"),
    ];
    for document in documents {
        let fixture: serde_json::Value = serde_json::from_str(document).unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let outcome = case["outcome"].as_str().unwrap();
            // The TLS fixture below answers with TLS. The cleartext-only receiver is separate.
            if outcome == "tlsFailed" {
                continue;
            }
            let receiver = FetchReceiver::new();
            let target = receiver.url("https", "/c09.txt");
            let port = target.split('/').nth(2).unwrap().split(':').nth(1).unwrap();
            let url = match case["url"].as_str() {
                Some("localhost") => target.replace("127.0.0.1", "localhost"),
                Some("dotless") => target.replace("127.0.0.1", "c09host"),
                Some("httpIp") => receiver.url("http", "/c09.txt"),
                _ => target.clone(),
            };
            let mut setup = fetch_setup(&receiver.cert);
            setup.trusted = case["trusted"].as_bool().unwrap_or(true);
            for source in ["user", "project", "local"] {
                if let Some(permissions) = case["files"].get(source) {
                    setup.settings.push((
                        source,
                        serde_json::json!({"permissions": permissions})
                            .to_string()
                            .replace("{pagePort}", port),
                    ));
                }
            }
            let mut argv = vec!["-p", "Fetch the page.", "--output-format", "json"];
            if let Some(args) = case["caseArguments"].as_array() {
                argv.extend(args.iter().map(|arg| arg.as_str().unwrap()));
            }
            let mut receiver = Some(receiver);
            let fetched = outcome == "fetched";
            let server = fetched.then(|| receiver.take().unwrap().receive(|_, stream| {
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nheron").unwrap();
            }, 1));
            let run = ToolRun::new(&argv, &setup, |_| {
                vec![webfetch_script("toolu_fetch_rule", &url, "Read it.")]
            });
            assert!(run.output.status.success(), "{name}");
            let count = if fetched { 3 } else { 2 };
            assert_eq!(run.bodies().len(), count, "{name}");
            let result = &run.tool_results(count - 1)[0];
            let expected = match outcome {
                "fetched" => "Mock reply.".into(),
                "notGranted" => "Ryuzi requested permissions to use WebFetch, but you haven't granted it yet.".into(),
                "denied" => format!("WebFetch denied access to domain:{}.", case["host"].as_str().unwrap_or("127.0.0.1")),
                "dotlessRefused" => "WebFetch cannot fetch localhost or other hostnames without a dot. To reach a local server, use Bash with curl instead.".into(),
                other => panic!("unrecognized outcome {other}"),
            };
            assert_eq!(result["content"].str(), expected, "{name}");
            assert_eq!(
                result.get("is_error"),
                (!fetched).then_some(&Json::Bool(true)),
                "{name}"
            );
            assert_eq!(
                run.result()["permission_denials"].array().len(),
                usize::from(matches!(outcome, "notGranted" | "denied")),
                "{name}"
            );
            if let Some(server) = server {
                assert!(
                    server.join().unwrap()[0].starts_with("GET /c09.txt "),
                    "{name}"
                );
            } else {
                receiver.unwrap().assert_idle();
            }
            let stderr = String::from_utf8_lossy(&run.output.stderr);
            if case["stderrUtf8"]
                .as_str()
                .is_some_and(|line| !line.is_empty())
            {
                assert!(stderr.contains("Ignoring 1 permissions.allow entry from .ryuzi/settings.json: this workspace has not been trusted."), "{stderr}");
            }
            for (source, expected) in &setup.settings {
                assert_eq!(
                    fs::read_to_string(settings_file(&run.dirs, source)).unwrap(),
                    *expected,
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn print_webfetch_ignores_an_unavailable_extra_ca_file() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let setup = Setup {
        env: vec![
            ("NO_PROXY", "127.0.0.1".into()),
            ("SSL_CERT_FILE", "../not-found.pem".into()),
        ],
        ..Setup::default()
    };
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            vec![webfetch_script(
                "toolu_fetch_no_ca",
                &format!("https://{address}/"),
                "Read it.",
            )]
        },
    );
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert_eq!(
        result["content"].str(),
        format!("connect ECONNREFUSED {address}")
    );
    assert_eq!(run.bodies().len(), 2);
}

#[test]
fn print_webfetch_upgrades_http_before_contacting_a_cleartext_server() {
    use std::io::Read;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/page.html", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        let until = std::time::Instant::now() + Duration::from_secs(10);
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        std::time::Instant::now() < until,
                        "the client did not connect"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("could not accept the fixture connection: {error}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut first = [0];
        stream.read_exact(&mut first).unwrap();
        stream
            .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
        first[0]
    });
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch(domain:127.0.0.1)",
        ],
        &Setup {
            env: vec![("NO_PROXY", "127.0.0.1".into())],
            ..Setup::default()
        },
        |_| vec![webfetch_script("toolu_fetch_cleartext", &url, "Read it.")],
    );
    assert_eq!(server.join().unwrap(), 0x16, "TLS handshake content type");
    assert_eq!(run.bodies().len(), 2);
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert!(result["content"].str().starts_with("TLS handshake failed:"));
}

#[test]
fn print_webfetch_reads_pages_at_utf16_offsets() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/page.txt");
    let mut setup = fetch_setup(&receiver.cert);
    setup.scripts_for_main_model = true;
    setup
        .env
        .push(("ANTHROPIC_SMALL_FAST_MODEL", "fixture-helper".into()));
    let page = "abc🌱🍃tail";
    let server = receiver.receive(
        move |_, stream| {
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Encoding: fixture-encoding\r\nContent-Length: {}\r\n\r\n{page}",
                page.len(),
            )
            .unwrap();
        },
        1,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            [5, 11]
                .into_iter()
                .map(|offset| {
                    let id = format!("toolu_fetch_offset_{offset}");
                    let input =
                        serde_json::json!({"url": url, "prompt": "Read it.", "offset": offset});
                    tool_use_script(&id, &id, "WebFetch", &input.to_string())
                })
                .collect()
        },
    );
    server.join().unwrap();
    let bodies = run.bodies();
    let helper_prompt = bodies[1]["messages"].array()[0]["content"].array()[0]["text"].str();
    assert!(
        helper_prompt.contains("\n---\n🍃tail\n---\n"),
        "{helper_prompt}"
    );
    assert_eq!(
        bodies.len(),
        4,
        "the exhausted offset makes no helper request"
    );
    assert_eq!(
        run.tool_results(3)[0]["content"].str(),
        "Nothing left to read from offset 11: this page's text is 11 characters long."
    );
}

#[test]
fn print_webfetch_reads_tls_and_summarizes_cached_pages_in_isolation() {
    let receiver = FetchReceiver::new();
    let http_url = receiver.url("http", "/page.html?test=1");
    let https_url = receiver.url("https", "/page.html?test=1");
    let mut setup = fetch_setup(&receiver.cert);
    setup.scripts_for_main_model = true;
    setup.env.extend([
        (
            "ANTHROPIC_SMALL_FAST_MODEL",
            "anthropic::fixture-helper".into(),
        ),
        (
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
            "unused-fixture-helper".into(),
        ),
    ]);
    let server = receiver.receive(
        |_, stream| {
            let html = concat!(
                "<html><head><title>Loopback document</title></head><body>",
                "<h1>Garden guide</h1><p>The marker is <strong>heron</strong>.</p></body></html>",
            );
            let wire = oxiarc_lzw::z::compress(html.as_bytes(), 16).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Encoding: compress\r\nContent-Length: {}\r\n\r\n",
                wire.len()
            ).unwrap();
            stream.write_all(&wire).unwrap();
        },
        2,
    );
    let run = ToolRun::new_with_argv(
        |_| {
            [
                "-p",
                "Fetch the page.",
                "--output-format",
                "json",
                "--allowedTools",
                "WebFetch(domain:*.0.0.1)",
            ]
            .map(str::to_owned)
            .to_vec()
        },
        &setup,
        |_| {
            vec![
                webfetch_script("toolu_fetch_http", &http_url, "What is the marker?"),
                webfetch_script("toolu_fetch_https", &https_url, "Read the title."),
                webfetch_script("toolu_fetch_again", &https_url, "Identify the heading."),
            ]
        },
    );
    let requests = server.join().unwrap();
    assert_eq!(
        requests[0],
        format!(
            "GET /page.html?test=1 HTTP/1.1\r\nAccept: text/markdown, text/html, */*\r\n\
             User-Agent: ryuzi/{}\r\nAccept-Encoding: gzip, compress, deflate, br\r\n\
             Host: {}\r\nConnection: keep-alive\r\n",
            env!("CARGO_PKG_VERSION"),
            http_url.split('/').nth(2).unwrap()
        )
    );
    assert_eq!(requests[1], requests[0]);
    let bodies = run.bodies();
    assert_eq!(
        bodies
            .iter()
            .map(|body| body["model"].str())
            .collect::<Vec<_>>(),
        [
            MODEL,
            "fixture-helper",
            MODEL,
            "fixture-helper",
            MODEL,
            "fixture-helper",
            MODEL
        ]
    );
    for (index, question) in [
        (1, "What is the marker?"),
        (3, "Read the title."),
        (5, "Identify the heading."),
    ] {
        let body = &bodies[index];
        assert!(body
            .get("tools")
            .is_none_or(|tools| tools.array().is_empty()));
        let messages = &body["messages"].array();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["role"].str(), "user");
        let prompt = messages[0]["content"].array()[0]["text"].str();
        assert!(prompt.contains("The marker is **heron**."), "{prompt}");
        assert!(
            prompt.contains("Loopback document\n\nGarden guide\n============"),
            "{prompt}"
        );
        assert!(prompt.contains(question));
        assert!(!prompt.contains("Fetch the page."));
        assert_eq!(
            run.tool_results(index + 1)[0]["content"].str(),
            "Mock reply."
        );
    }
    assert_success(&run.result(), 4, "TLS WebFetch with cache reuse");
}

#[test]
fn print_webfetch_follows_only_the_recorded_same_origin_redirects() {
    let changed_port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let receiver = FetchReceiver::new();
    let paths = [
        "/redir-same",
        "/redir-other-host",
        "/redir-other-port",
        "/redir-empty",
        "/chain/10",
        "/chain/11",
    ];
    let url = |path| receiver.url("https", path);
    let urls = paths.map(url);
    let origin = url("");
    let port = origin.rsplit_once(':').unwrap().1;
    let other_host = format!("https://127.0.0.2:{port}/page.html");
    let other_port = format!("https://{}/page.html", changed_port.local_addr().unwrap());
    let mut setup = fetch_setup(&receiver.cert);
    setup.env.retain(|(name, _)| *name != "HTTPS_PROXY");
    setup.env.extend([
        (
            "HTTPS_PROXY",
            format!("http://{}", proxy.local_addr().unwrap()),
        ),
        ("ANTHROPIC_SMALL_FAST_MODEL", "fixture-helper".into()),
    ]);
    setup.scripts_for_main_model = true;
    let destinations = (other_host, other_port);
    let server = receiver.receive(move |request, stream| {
        let target = request.split_ascii_whitespace().nth(1).unwrap();
        let location = match target {
            "/redir-same" => Some("/page.html".into()),
            "/redir-other-host" => Some(destinations.0.clone()),
            "/redir-other-port" => Some(destinations.1.clone()),
            target if target.starts_with("/chain/") && target != "/chain/0" => {
                let n = target[7..].parse::<usize>().unwrap();
                Some(format!("/chain/{}", n - 1))
            }
            _ => None,
        };
        if let Some(location) = location {
            write!(stream, "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n").unwrap();
        } else if target == "/redir-empty" {
            stream.write_all(b"HTTP/1.1 302 Found\r\nContent-Length: 0\r\n\r\n").unwrap();
        } else {
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nheron").unwrap();
        }
    }, 27);
    let fixture = common::fixture("authorization/webfetch-limits-print.json");
    let results = fixture["cases"][0]["expect"]["toolResults"].array();
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            urls.iter()
                .zip(results)
                .map(|(url, result)| {
                    webfetch_script(result["tool_use_id"].str(), url, "Summarize the page.")
                })
                .collect()
        },
    );
    assert_eq!(run.bodies().len(), 9);
    for (result, index) in results.iter().zip([2, 3, 4, 5, 7, 8]) {
        let actual = run.tool_results(index).pop().unwrap();
        let expected = result["content"].str().replace("{pagePort}", port).replace(
            "{pagePort+1}",
            &changed_port.local_addr().unwrap().port().to_string(),
        );
        assert_eq!(actual["tool_use_id"], result["tool_use_id"]);
        assert_eq!(actual["content"].str(), expected);
        assert_eq!(actual.get("is_error"), result.get("is_error"));
    }
    let mut expected_paths: Vec<_> = [
        "/redir-same",
        "/page.html",
        "/redir-other-host",
        "/redir-other-port",
        "/redir-empty",
    ]
    .map(str::to_owned)
    .to_vec();
    expected_paths.extend(
        (0..=10)
            .rev()
            .chain((1..=11).rev())
            .map(|n| format!("/chain/{n}")),
    );
    let requests = server.join().unwrap();
    assert_eq!(
        requests
            .iter()
            .map(|request| request.split_ascii_whitespace().nth(1).unwrap())
            .collect::<Vec<_>>(),
        expected_paths
    );
    for untouched in [proxy, changed_port] {
        untouched.set_nonblocking(true).unwrap();
        assert_eq!(
            untouched.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn print_webfetch_returns_the_recorded_non_page_results_without_a_summary() {
    let receiver = FetchReceiver::new();
    let urls = [
        receiver
            .url("https", "/page.html")
            .replace("127.0.0.1", "localhost"),
        receiver
            .url("https", "/page.html")
            .replace("127.0.0.1", "ryuziprobe"),
        receiver.url("https", "/missing.html"),
        receiver.url("https", "/error500"),
        "ftp://127.0.0.1/page.html".to_owned(),
    ];
    let setup = fetch_setup(&receiver.cert);
    let fixture = common::fixture("authorization/webfetch-limits-print.json");
    let outcomes = fixture["cases"][1]["expect"]["toolResults"].array();
    // The unavailable-port case is covered separately, alongside the extra CA fallback.
    let results = [
        &outcomes[0],
        &outcomes[1],
        &outcomes[2],
        &outcomes[3],
        &outcomes[5],
    ];
    let server = receiver.receive(
        |request, stream| {
            let status = if request.starts_with("GET /missing.html ") {
                "404 Not Found"
            } else {
                "500 Internal Server Error"
            };
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n").unwrap();
        },
        2,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| {
            urls.iter()
                .zip(results)
                .map(|(url, result)| {
                    webfetch_script(result["tool_use_id"].str(), url, "Summarize the page.")
                })
                .collect()
        },
    );
    assert_eq!(run.bodies().len(), 6);
    for (i, result) in results.into_iter().enumerate() {
        let actual = run.tool_results(i + 1).pop().unwrap();
        assert_eq!(actual["tool_use_id"], result["tool_use_id"]);
        assert_eq!(actual["content"], result["content"]);
        assert_eq!(actual.get("is_error"), result.get("is_error"));
    }
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("GET /missing.html "));
    assert!(requests[1].starts_with("GET /error500 "));
}

#[test]
fn print_webfetch_does_not_summarize_an_incomplete_page() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/incomplete");
    let setup = fetch_setup(&receiver.cert);
    let server = receiver.receive(
        |_, stream| {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\none")
                .unwrap();
            stream.conn.send_close_notify();
        },
        1,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| vec![webfetch_script("toolu_fetch_incomplete", &url, "Read it.")],
    );
    assert!(server.join().unwrap()[0].starts_with("GET /incomplete "));
    assert_eq!(run.bodies().len(), 2);
    let result = &run.tool_results(1)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert!(!result["content"].str().is_empty());
}

#[test]
fn print_webfetch_saves_binary_results_under_the_session() {
    for (media, extension, bytes, size, persist) in [
        (
            "application/octet-stream",
            "bin",
            vec![1, 2, 3, 0xff],
            "4 bytes",
            true,
        ),
        (
            "application/octet-stream",
            "bin",
            (0..=255).cycle().take(4096).collect(),
            "4KB",
            true,
        ),
        ("image/png", "png", hex(PNG), "96 bytes", true),
        (
            "application/octet-stream",
            "bin",
            vec![1, 2, 3, 0xff],
            "4 bytes",
            false,
        ),
    ] {
        let receiver = FetchReceiver::new();
        let target = format!("/page.{extension}");
        let url = receiver.url("https", &target);
        let setup = fetch_setup(&receiver.cert);
        let body = bytes.clone();
        let server = receiver.receive(
            move |_, stream| {
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: {media}\r\nContent-Length: {}\r\n\r\n",
                    body.len(),
                )
                .unwrap();
                stream.write_all(&body).unwrap();
            },
            1,
        );
        let mut args = vec![
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ];
        if !persist {
            args.push("--no-session-persistence");
        }
        let run = ToolRun::new(&args, &setup, |_| {
            vec![webfetch_script("toolu_fetch_binary", &url, "Read it.")]
        });
        assert!(server.join().unwrap()[0].starts_with(&format!("GET {target} ")));
        let bodies = run.bodies();
        assert_eq!(bodies.len(), 3);
        assert_eq!(bodies[1]["model"].str(), MODEL);
        let results = run.tool_results(2);
        let result = results[0]["content"].str();
        if !persist {
            assert_eq!(result, "Mock reply.");
            assert!(!run.dirs.dir("config").join("projects").exists());
            continue;
        }
        let (summary, saved) = result
            .split_once(&format!(
                "\n\n[Binary content ({media}, {size}) also saved to "
            ))
            .unwrap_or_else(|| panic!("unexpected result for {target}: {result}"));
        assert_eq!(summary, "Mock reply.");
        let path = Path::new(saved.strip_suffix(']').unwrap());
        let directory = path.parent().unwrap();
        assert!(directory.starts_with(run.dirs.dir("config")));
        assert_eq!(directory.file_name().unwrap(), "tool-results");
        assert_eq!(
            directory.parent().unwrap().file_name().unwrap(),
            run.result()["session_id"].str()
        );
        assert_eq!(path.extension().unwrap(), extension);
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn print_webfetch_limits_the_html_and_helper_excerpts() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/large.html");
    let setup = fetch_setup(&receiver.cert);
    let server = receiver.receive(
        |_, stream| {
            let html = format!("<p>{}</p>", "a".repeat(2 * 1024 * 1024));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{html}",
                html.len(),
            )
            .unwrap();
        },
        1,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| vec![webfetch_script("toolu_fetch_large", &url, "Read it.")],
    );
    server.join().unwrap();
    let bodies = run.bodies();
    let helper_prompt = bodies[1]["messages"].array()[0]["content"].array()[0]["text"].str();
    let excerpt = helper_prompt.split("\n---\n").nth(1).unwrap();
    assert_eq!(excerpt.split_once("\n\n").unwrap().0.len(), 100_000);
    assert!(excerpt
        .trim_end()
        .ends_with("[Content truncated due to length...]"));
    assert_eq!(
        run.tool_results(2)[0]["content"].str(),
        "Mock reply.\n\n[WebFetch note: this page's text is 1048611 characters long and the answer above covers only characters 0 to 100000; the final 948611 were not read — to read on, call WebFetch again with the same url and offset: 100000.]"
    );
}

#[test]
fn print_webfetch_rejects_an_oversized_page_before_summarizing() {
    let receiver = FetchReceiver::new();
    let url = receiver.url("https", "/large.html");
    let setup = fetch_setup(&receiver.cert);
    let server = receiver.receive(
        |_, stream| {
            stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 10485761\r\n\r\n"
            ).unwrap();
        },
        1,
    );
    let run = ToolRun::new(
        &[
            "-p",
            "Fetch.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebFetch",
        ],
        &setup,
        |_| vec![webfetch_script("toolu_fetch_oversized", &url, "Read it.")],
    );
    assert!(server.join().unwrap()[0].starts_with("GET /large.html "));
    assert_eq!(run.bodies().len(), 2);
    let results = run.tool_results(1);
    assert_eq!(results[0]["is_error"], Json::Bool(true));
    assert_eq!(
        results[0]["content"].str(),
        "maxContentLength size of 10485760 exceeded"
    );
}

fn websearch(input: &str) -> String {
    tool_use_script("msg_search", "toolu_search", "WebSearch", input)
}

#[test]
fn print_websearch_needs_explicit_consent_in_every_permission_mode() {
    for flags in [
        &[][..],
        &["--permission-mode", "bypassPermissions"],
        &["--permission-mode", "dontAsk"],
        &["--permission-mode", "plan"],
        &["--permission-mode", "acceptEdits"],
        &["--allowedTools", "WebFetch"],
    ] {
        let mut argv = vec!["-p", "Search.", "--output-format", "json"];
        argv.extend_from_slice(flags);
        let run = ToolRun::new(&argv, &Setup::default(), |_| {
            vec![websearch(r#"{"query":"garden birds"}"#)]
        });
        assert_eq!(run.bodies().len(), 2);
        assert_eq!(run.result()["permission_denials"].array().len(), 1);
        let result = &run.tool_results(1)[0];
        assert_eq!(result["is_error"], Json::Bool(true));
        let expected = if flags.contains(&"dontAsk") {
            "Permission to use WebSearch has been denied because Ryuzi is running in don't ask mode. \
             You may try other tools that fit the task in an ordinary way, but do not try to get \
             around this denial. If the task cannot be done without this action, stop and tell \
             the user what you were trying to do and why it needs this permission, and let them decide."
        } else {
            "Ryuzi requested permissions to use WebSearch, but you haven't granted it yet."
        };
        assert_eq!(result["content"].str(), expected, "{flags:?}");
    }
}

#[test]
fn print_websearch_is_an_isolated_anthropic_request_and_returns_sources() {
    let reply: String = [
        r#"{"type":"message_start","message":{"id":"msg_search_answer","role":"assistant","content":[],"usage":{"input_tokens":12}}}"#,
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"server_tool_use","id":"srv_1","name":"web_search","input":{}}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"content_block_start","index":1,"content_block":{"type":"web_search_tool_result","tool_use_id":"srv_1","content":[{"type":"web_search_result","url":"https://example.org/birds","title":"Heron","encrypted_content":"opaque-page"}]}}"#,
        r#"{"type":"content_block_stop","index":1}"#,
        r#"{"type":"content_block_start","index":2,"content_block":{"type":"text","text":"A garden visitor."}}"#,
        r#"{"type":"content_block_stop","index":2}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":6,"server_tool_use":{"web_search_requests":1}}}"#,
        r#"{"type":"message_stop"}"#,
    ].iter().map(|data|format!("event: {}\ndata: {data}\n\n",Json::parse(data)["type"].str())).collect();
    let run = ToolRun::new(
        &[
            "-p",
            "Private conversation.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebSearch",
        ],
        &Setup {
            env: vec![("ANTHROPIC_SMALL_FAST_MODEL", "fixture-helper".into())],
            ..Setup::default()
        },
        |_| {
            vec![
                websearch(r#"{"query":"garden birds","allowed_domains":["example.org"]}"#),
                reply.clone(),
            ]
        },
    );
    let bodies = run.bodies();
    assert_eq!(bodies.len(), 3);
    let search = &bodies[1];
    assert_eq!(search["model"].str(), MODEL);
    assert_eq!(search["tools"].array().len(), 1);
    let tool = &search["tools"].array()[0];
    assert_eq!(tool["name"].str(), "web_search");
    assert_eq!(tool["type"].str(), "web_search_20250305");
    assert_eq!(tool["max_uses"], Json::parse("8"));
    assert_eq!(tool["allowed_domains"], Json::parse(r#"["example.org"]"#));
    assert_eq!(search["tool_choice"]["type"].str(), "auto");
    assert_eq!(search["messages"].array().len(), 1);
    assert_eq!(
        search["messages"].array()[0]["content"].array()[0]["text"].str(),
        "Perform a web search for the query: garden birds"
    );
    assert!(!format!("{search:?}").contains("Private conversation."));
    let results = run.tool_results(2);
    assert_eq!(results[0]["tool_use_id"].str(), "toolu_search");
    let answer = results[0]["content"].str();
    assert_eq!(answer, concat!(
        "Web search results for query: \"garden birds\"\n\n",
        "Links: [{\"title\":\"Heron\",\"url\":\"https://example.org/birds\"}]\n\nA garden visitor.\n\n\n",
        "REMINDER: You MUST include the sources above in your response to the user using markdown hyperlinks.",
    ));
    assert!(run.result()["permission_denials"].array().is_empty());
}

#[test]
fn print_websearch_refuses_ambiguous_or_malformed_filters_before_dispatch() {
    for input in [
        r#"{"query":" "}"#,
        r#"{"query":"birds","allowed_domains":["example.org"],"blocked_domains":["example.net"]}"#,
        r#"{"query":"birds","blocked_domains":[true]}"#,
    ] {
        let run = ToolRun::new(
            &[
                "-p",
                "Search.",
                "--output-format",
                "json",
                "--allowedTools",
                "WebSearch",
            ],
            &Setup::default(),
            |_| vec![websearch(input)],
        );
        assert_eq!(run.bodies().len(), 2);
        assert!(run.tool_results(1)[0]["content"]
            .str()
            .contains("InputValidationError"));
    }
}

#[test]
fn websearch_requires_a_personal_allow_and_honors_ask_and_deny() {
    for (source, permission, allowed) in [
        ("project", r#"{"allow":["WebSearch"]}"#, false),
        (
            "user",
            r#"{"allow":["WebSearch"],"ask":["WebSearch"]}"#,
            false,
        ),
        (
            "local",
            r#"{"allow":["WebSearch"],"deny":["WebSearch"]}"#,
            false,
        ),
        ("local", r#"{"allow":["WebSearch"]}"#, true),
        ("user", r#"{"allow":["WebSearch"]}"#, true),
    ] {
        let run = ToolRun::new(
            &["-p", "Search.", "--output-format", "json"],
            &Setup {
                settings: vec![(source, format!(r#"{{"permissions":{permission}}}"#))],
                trusted: true,
                ..Setup::default()
            },
            |_| {
                vec![websearch(
                    r#"{"query":"birds","blocked_domains":["example.net"]}"#,
                )]
            },
        );
        let bodies = run.bodies();
        assert_eq!(
            bodies.len(),
            if allowed { 3 } else { 2 },
            "{source} {permission}"
        );
        if allowed {
            assert_eq!(
                bodies[1]["tools"].array()[0]["blocked_domains"],
                Json::parse(r#"["example.net"]"#)
            );
            assert_eq!(run.tool_results(2)[0]["content"].str(), concat!(
                "Web search results for query: \"birds\"\n\nMock reply.\n\n\n",
                "REMINDER: You MUST include the sources above in your response to the user using markdown hyperlinks.",
            ));
        }
    }
}

#[test]
fn websearch_server_error_returns_a_correlated_tool_error_even_with_text() {
    let reply=[
        r#"{"type":"message_start","message":{"id":"msg_search_error","role":"assistant","content":[]}}"#,
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"web_search_tool_result","tool_use_id":"srv_1","content":{"type":"web_search_tool_result_error","error_code":"unavailable"}}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"content_block_start","index":1,"content_block":{"type":"text","text":"Unverified reply."}}"#,
        r#"{"type":"content_block_stop","index":1}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":4}}"#,
        r#"{"type":"message_stop"}"#,
    ].iter().map(|data|format!("event: {}\ndata: {data}\n\n",Json::parse(data)["type"].str())).collect::<String>();
    let run = ToolRun::new(
        &[
            "-p",
            "Search.",
            "--output-format",
            "json",
            "--allowedTools",
            "WebSearch",
        ],
        &Setup::default(),
        |_| vec![websearch(r#"{"query":"birds"}"#), reply.clone()],
    );
    assert_eq!(run.bodies().len(), 3);
    let result = &run.tool_results(2)[0];
    assert_eq!(result["is_error"], Json::Bool(true));
    assert_eq!(result["tool_use_id"].str(), "toolu_search");
    assert!(!result["content"].str().contains("Unverified reply."));
}
