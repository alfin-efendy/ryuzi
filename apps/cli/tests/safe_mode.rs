//! `--safe-mode` and `RYUZI_SAFE_MODE` in print mode, over a profile and a Workspace that hold
//! every customization (F09 R7, tests/fixtures/settings/safe-mode-print.json): what the requests
//! carry, which hooks and servers run and what the init record lists.
#![cfg(windows)]

mod common;
#[allow(dead_code, reason = "shared with the shell's tests")]
#[path = "common/customized.rs"]
mod customized;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Output, Stdio};

use common::mock::{text_script, tool_use_script, MockProvider};
use common::FreshDirs;
use customized::{marks, Customized};
use serde_json::{json, Value};

const MODEL: &str = "claude-opus-5-5";
const STREAM: [&str; 5] = [
    "-p",
    "Say done.",
    "--output-format",
    "stream-json",
    "--verbose",
];

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/settings/safe-mode-print.json"
    ))
    .unwrap()
}

/// One profile, one Workspace and one Provider for the launches of a test.
struct Bench {
    dirs: FreshDirs,
    made: Customized,
    mock: MockProvider,
}

struct Run {
    output: Output,
    /// The request bodies, one text each.
    bodies: Vec<String>,
    ran: Vec<String>,
    started: Vec<String>,
}

impl Bench {
    fn new() -> Bench {
        Bench::answering(|_| Vec::new())
    }

    /// A Provider that gives the `replies` for the Workspace in order, and then DONE.
    fn answering(replies: impl Fn(&Path) -> Vec<String>) -> Bench {
        let dirs = FreshDirs::new();
        let made = Customized::new(dirs.dir("config"), dirs.dir("workspace"), dirs.harness());
        let mut options = vec!["--reply".to_owned(), "DONE".to_owned()];
        for (at, reply) in replies(dirs.dir("workspace")).iter().enumerate() {
            let path = dirs.harness().join(format!("reply-{at}.sse"));
            fs::write(&path, reply).unwrap();
            options.extend([
                "--queue-events".to_owned(),
                path.to_string_lossy().into_owned(),
            ]);
        }
        let options: Vec<&str> = options.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &options);
        Bench { dirs, made, mock }
    }

    /// The bodies of the requests so far.
    fn requests(&self) -> Vec<String> {
        let log = self.mock.log();
        let bodies = log.iter().filter_map(|record| record.get("bodyUtf8"));
        bodies.map(|body| body.str().to_owned()).collect()
    }

    fn run(&self, args: &[&str]) -> Run {
        self.run_with(args, None)
    }

    fn run_with(&self, args: &[&str], variable: Option<&str>) -> Run {
        let before = self.requests().len();
        let mut command = self.dirs.command(args);
        command
            .env("RYUZI_CONFIG_DIR", self.dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", "sk-ant-mock-not-a-real-key")
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", self.mock.base_url())
            .envs(self.dirs.git_guard())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command.env("RYUZI_PLUGIN_SEED_DIR", self.dirs.harness().join("seed"));
        if let Some(value) = variable {
            command.env("RYUZI_SAFE_MODE", value);
        }
        let mut child = command.spawn().unwrap();
        child.stdin.take().unwrap().write_all(b"").unwrap();
        let output = child.wait_with_output().unwrap();
        let requests = self.requests();
        Run {
            output,
            bodies: requests[before..].to_vec(),
            ran: self.made.ran(),
            started: self.made.started(),
        }
    }
}

impl Run {
    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.output.stdout).into_owned()
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn init(&self) -> Value {
        (self.stdout().lines())
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|record| record["subtype"] == "init")
            .unwrap_or_else(|| panic!("no init record: {} {}", self.stdout(), self.stderr()))
    }

    /// The subtypes of the system records, in order.
    fn system(&self) -> Vec<String> {
        (self.stdout().lines())
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|record| record["type"] == "system")
            .map(|record| record["subtype"].as_str().unwrap().to_owned())
            .collect()
    }

    fn answered(&self, context: &str) {
        assert_eq!(
            self.output.status.code(),
            Some(0),
            "{context}: {}",
            self.stderr()
        );
        assert!(!self.bodies.is_empty(), "{context}");
    }

    /// No customization was read into a request or an init record, and nothing of one ran.
    fn off(&self, context: &str) {
        assert_eq!(marks(&self.bodies.concat()), [""; 0], "{context}");
        assert_eq!(self.ran, [""; 0], "{context}");
        assert_eq!(self.started, [""; 0], "{context}");
    }
}

fn strings(value: &Value) -> Vec<&str> {
    let values = value.as_array().unwrap().iter();
    values.map(|value| value.as_str().unwrap()).collect()
}

/// `everything`: without safe mode each source is in the request or runs; with it none is.
#[test]
fn every_source_is_on_without_safe_mode_and_off_with_it() {
    let recorded = recorded();
    let without = &recorded["expected"]["everything"]["without"];
    let bench = Bench::new();

    let on = bench.run(&STREAM);
    on.answered("without");
    let found = marks(&on.bodies.concat());
    // Ryuzi has no auto memory, and reads no rules of the user.
    let instructions = strings(&without["instructions"]).into_iter();
    let instructions =
        instructions.filter(|name| !["auto memory index", "user rule"].contains(name));
    for name in instructions {
        let mark = format!("{name} instructions");
        assert!(found.contains(&mark), "{mark}: {found:?}");
    }
    for kind in ["skills", "commands", "agentTypes", "workflows"] {
        for name in strings(&without[kind]) {
            let mark = name.trim_start_matches("inst:").to_owned();
            let known = found.contains(&mark) || name == "statusline-setup";
            assert!(known, "{mark}: {found:?}");
        }
    }
    let ran: Vec<&str> = on.ran.iter().map(String::as_str).collect();
    let mut expected = strings(&without["hooksRun"]);
    expected.sort_unstable();
    assert_eq!(ran, expected);
    // An installed plugin's server is not started without safe mode either (ADR 0052).
    let mut expected = strings(&without["mcpServersStarted"]);
    expected.retain(|name| *name != "minst");
    expected.sort_unstable();
    assert_eq!(on.started, expected, "{}", on.init()["mcp_servers"]);
    assert!(on.bodies[0].contains("statusline-setup"));

    let off = bench.run(&[&STREAM[..], &["--safe-mode"]].concat());
    off.answered("--safe-mode");
    off.off("--safe-mode");
    assert!(!off.bodies[0].contains("statusline-setup"));
    let records = strings(&recorded["expected"]["everything"]["safeMode"]["systemRecords"]);
    assert_eq!(off.system(), records);
    assert!(!on.system().contains(&"ui_invalidate".to_owned()));
    let (on, off) = (on.init(), off.init());
    assert_eq!(off["mcp_servers"], json!([]));
    let listed = off.to_string();
    for name in ["user-", "project-", "inst", "mproj"] {
        assert!(!listed.contains(&format!("\"{name}")), "{name}: {listed}");
    }
    // The settings' own values stay: the Model, the denied tool, the permission mode.
    for key in ["model", "permissionMode", "tools"] {
        assert_eq!(off[key], on[key], "{key}");
    }
    assert!(!off["tools"].to_string().contains("WebSearch"));
}

/// `given`: the options that name a source are off too, but for the appended system prompt.
#[test]
fn the_sources_an_option_names_are_off_too() {
    let agents = r#"{"flag-agent":{"description":"MARK flag-agent","prompt":"BODY"}}"#;
    let given = [
        &STREAM[..],
        &["--mcp-config", "given-mcp.json", "--agents", agents],
        &[
            "--plugin-dir",
            "given",
            "--append-system-prompt",
            "APPENDED WORDS",
        ],
    ]
    .concat();
    let bench = Bench::new();
    let on = bench.run(&given);
    on.answered("without");
    let found = marks(&on.bodies.concat());
    for mark in ["flag-agent", "given-skill", "given-command", "given-agent"] {
        assert!(found.iter().any(|found| found == mark), "{mark}: {found:?}");
    }
    assert!(on.ran.iter().any(|name| name == "given"));
    for server in ["mflag", "mgiven"] {
        assert!(on.started.iter().any(|name| name == server), "{server}");
    }

    let off = bench.run(&[&["--safe-mode"], &given[..]].concat());
    off.answered("--safe-mode");
    off.off("--safe-mode");
    assert!(off.bodies[0].contains("APPENDED WORDS"));
}

/// The marketplaces of a seed folder are no more registered than the installed plugins are loaded.
#[test]
fn a_seed_folder_is_not_registered() {
    let bench = Bench::new();
    let seed = bench.dirs.harness().join("seed");
    let market = seed.join("marketplaces/seeded/.ryuzi-plugin");
    fs::create_dir_all(&market).unwrap();
    let manifest = json!({"name": "seeded", "owner": {"name": "Probe"}, "plugins": []});
    fs::write(market.join("marketplace.json"), manifest.to_string()).unwrap();
    let known = json!({"seeded": {"source": {"source": "github", "repo": "a/b"}}});
    fs::write(seed.join("known_marketplaces.json"), known.to_string()).unwrap();
    let file = bench
        .dirs
        .dir("config")
        .join("plugins/known_marketplaces.json");
    let before = fs::read_to_string(&file).unwrap();
    bench
        .run(&["-p", "hi", "--safe-mode"])
        .answered("--safe-mode");
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    bench.run(&["-p", "hi"]).answered("without");
    assert!(fs::read_to_string(&file).unwrap().contains("seeded"));
}

/// The commands beside a Session tell and keep what is on the disk, in safe mode too.
#[test]
fn the_commands_beside_a_session_are_the_same() {
    let bench = Bench::new();
    let config = bench.dirs.dir("config");
    let files = [
        config.join("plugins/known_marketplaces.json"),
        config.join("plugins/installed_plugins.json"),
        config.join("settings.json"),
    ];
    let kept = || {
        files
            .each_ref()
            .map(|file| fs::read_to_string(file).unwrap())
    };
    let before = kept();
    let list = ["plugin", "marketplace", "list"];
    let normal = bench.run(&list);
    assert!(normal.stdout().contains("market"), "{}", normal.stderr());
    assert_eq!(bench.run_with(&list, Some("1")).stdout(), normal.stdout());
    assert_eq!(kept(), before);

    // One server more, beside those that a Session in safe mode does not load.
    let state = config.join(".ryuzi.json");
    let servers = || {
        let state: Value = serde_json::from_str(&fs::read_to_string(&state).unwrap()).unwrap();
        state["mcpServers"].as_object().unwrap().clone()
    };
    let mut expected: Vec<String> = servers().keys().cloned().collect();
    assert_eq!(expected, ["muser"]);
    let add = ["mcp", "add", "-s", "user", "more", "--", "more-server"];
    let added = bench.run_with(&add, Some("1"));
    assert_eq!(added.output.status.code(), Some(0), "{}", added.stderr());
    expected.push("more".into());
    assert_eq!(servers().keys().cloned().collect::<Vec<_>>(), expected);
    assert_eq!(kept(), before);
}

/// `variable`: the values that turn it on.
#[test]
fn the_variable_turns_it_on_for_a_true_word() {
    let recorded = recorded();
    let bench = Bench::new();
    let cases = recorded["expected"]["variable"]["values"]
        .as_array()
        .unwrap();
    for case in cases {
        let value = case["value"].as_str().unwrap();
        let run = bench.run_with(&STREAM, Some(value));
        run.answered(value);
        match case["safeMode"].as_bool().unwrap() {
            true => run.off(value),
            false => assert!(!marks(&run.bodies.concat()).is_empty(), "{value:?}"),
        }
    }
}

/// `calls`: a customization a call names is not found, nothing is loaded on the way, a durable
/// job stays in the Session, and the permission checks are those of a normal launch.
#[test]
fn a_call_reaches_no_customization_and_asks_as_before() {
    let call = |id: &str, tool: &str, input: Value| {
        tool_use_script(&format!("msg_{id}"), id, tool, &input.to_string())
    };
    let replies = |workspace: &Path| {
        vec![
            call(
                "toolu_read",
                "Read",
                json!({"file_path": workspace.join("sub/note.txt")}),
            ),
            call(
                "toolu_bash",
                "Bash",
                json!({"command": "printenv RYUZI_SAFE_MODE", "description": "Print"}),
            ),
            call(
                "toolu_echo",
                "Bash",
                json!({"command": "echo allowed by the project", "description": "Print"}),
            ),
            call(
                "toolu_mkdir",
                "Bash",
                json!({"command": "mkdir made", "description": "Make"}),
            ),
            call("toolu_skill", "Skill", json!({"skill": "project-skill"})),
            call(
                "toolu_agent",
                "Agent",
                json!({"description": "Probe", "prompt": "Say hi.", "subagent_type": "project-agent"}),
            ),
            call(
                "toolu_sub",
                "Agent",
                json!({"description": "Probe", "prompt": "SUB PROMPT", "subagent_type": "general-purpose"}),
            ),
            text_script("msg_sub", "SUB REPLY"),
        ]
    };
    let bench = Bench::answering(replies);
    let allowed = ["--allowedTools", "Skill,Agent,Bash(printenv:*)"];
    let args = [&STREAM[..], &allowed, &["--safe-mode"]].concat();
    let run = bench.run(&args);
    run.answered("calls");
    run.off("calls");
    let last = run.bodies.last().unwrap();
    assert!(run.bodies.iter().any(|body| body.contains("SUB PROMPT")));
    let result = |id: &str| {
        let body: Value = serde_json::from_str(last).unwrap();
        let messages = body["messages"].as_array().unwrap().iter();
        messages
            .filter_map(|message| message["content"].as_array())
            .flatten()
            .find(|block| block["tool_use_id"] == id)
            .unwrap_or_else(|| panic!("no result of {id}"))
            .clone()
    };
    let printed = result("toolu_bash").to_string();
    assert!(printed.contains(r#""content":"1""#), "{printed}");
    assert_ne!(result("toolu_echo")["is_error"], true);
    for id in ["toolu_mkdir", "toolu_skill", "toolu_agent"] {
        assert_eq!(result(id)["is_error"], true, "{id}: {}", result(id));
    }
    assert!(result("toolu_agent").to_string().contains("Explore"));
    assert!(!bench.dirs.dir("workspace").join("made").exists());
}

/// `agentOption`, `agent-setting`, `bad-agents`, `bad-plugin`, `bad-mcp`, `loopFile`.
#[test]
fn the_options_that_name_a_source_end_as_recorded() {
    let recorded = recorded();
    let expected = &recorded["expected"];
    let bench = Bench::new();
    let safe = |args: &[&str]| bench.run(&[&STREAM[..], &["--safe-mode"], args].concat());

    let run = safe(&["--agent", "project-agent"]);
    assert_eq!(run.output.status.code(), Some(1), "{}", run.stdout());
    assert_eq!(run.bodies, [""; 0]);
    for name in strings(&expected["agentOption"]["stderrNames"]) {
        // Ryuzi's name for the built-in type `claude` is its own.
        let known = run.stderr().contains(name) || name == "claude";
        assert!(known, "{name}: {}", run.stderr());
    }
    for (case, args) in [
        ("bad-agents", ["--agents", "{bad"]),
        ("bad-plugin", ["--plugin-dir", "missing"]),
        ("bad-mcp", ["--mcp-config", "missing.json"]),
    ] {
        let run = safe(&args);
        let code = expected[case]["exitCode"].as_i64().map(|code| code as i32);
        assert_eq!(run.output.status.code(), code, "{case}: {}", run.stderr());
        assert_eq!(
            run.bodies.is_empty(),
            code == Some(1),
            "{case}: {}",
            run.stderr()
        );
        run.off(case);
    }
    bench.made.settings(json!({"agent": "project-agent"}));
    let run = safe(&[]);
    run.answered("agent-setting");
    run.off("agent-setting");
    assert!(!run.bodies.concat().contains("BODY project-agent"));

    let run = bench.run(&["-p", "/loop", "--safe-mode"]);
    run.answered("loopFile");
    assert_eq!(marks(&run.bodies.concat()), ["loop file"]);
}

/// `resume`: a resumed Session is in the mode of its own launch.
#[test]
fn each_launch_of_a_session_has_its_own_mode() {
    let bench = Bench::new();
    let first = bench.run(&[&STREAM[..], &["--safe-mode"]].concat());
    first.off("first");
    let session = first.init()["session_id"].as_str().unwrap().to_owned();
    let resumed = [&STREAM[..], &["--resume", &session]].concat();
    let safe = bench.run(&[&resumed[..], &["--safe-mode"]].concat());
    safe.answered("safe");
    safe.off("safe");
    let normal = bench.run(&resumed);
    normal.answered("normal");
    assert!(!marks(&normal.bodies.concat()).is_empty());
    assert!(normal.ran.iter().any(|name| name == "user"));
}
