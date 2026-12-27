//! A limit that moves a Session between the saved accounts of one Provider, and the pause when all
//! are used up (ADR 0101), with the packaged binary: each Claude account of the profile reaches a
//! mock Provider of its own, so what each mock received tells which account a request went out on.
//!
//! Print mode's cases run with the others. Those of the shell build and run `tools/conpty-capture`,
//! so they run only when asked for:
//! `cargo test --test terminal_account_switch -- --ignored --test-threads=1`.

#![cfg(windows)]

mod common;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::accounts::seed_plan_accounts;
use common::json::Json;
use common::mock::{text_script, tool_use_script, tool_uses_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, exit_when_idle, keys, keys_apart, resize, sleep, text, wait_exit_within,
    wait_for, wait_for_within, wait_gone, Capture, Probe, Step,
};
use common::FreshDirs;
use ryuzi_engine::adapters::output::anthropic::Anthropic;
use ryuzi_engine::adapters::output::process;
use ryuzi_engine::domain::account_limit;
use serde_json::{json, Value};

const MODEL: &str = "anthropic::claude-opus-5-5";
/// The switch, on for Anthropic.
const ON: &str = r#"{"switchAccountAtLimit":{"anthropic":true}}"#;
/// The identifiers of the accounts, in their order, which nothing may show.
const IDS: [&str; 3] = [
    "11111111-2222-4333-8444-555555555555",
    "22222222-2222-4333-8444-555555555555",
    "33333333-2222-4333-8444-555555555555",
];
const HOUR: u64 = 3600;

/// What a mock answers at its account's own limit `claim`, which resets at `reset`.
fn limit(claim: &str, reset: u64) -> String {
    format!(
        "status:429;anthropic-ratelimit-unified-representative-claim={claim};\
         anthropic-ratelimit-unified-reset={reset}"
    )
}

/// That moment as the program tells it now.
fn told(reset: u64) -> String {
    account_limit::when(reset, process::unix_now(), process::local_offset_ms)
}

/// Saves an account for each mock in `profile`, labelled `work`, `home` and `spare`.
fn save(profile: &Path, mocks: &[&MockProvider]) {
    let accounts: Vec<_> = (mocks.iter().zip(["work", "home", "spare"]).zip(IDS))
        .map(|((mock, label), id)| (label, id, Anthropic::mock_grant(mock.port())))
        .collect();
    seed_plan_accounts(profile, "anthropic", &accounts);
}

fn body(request: &Json) -> Value {
    serde_json::from_str(request["bodyUtf8"].str()).unwrap()
}

/// A print run in fresh directories with an account for each of `mocks`' arguments.
struct Print {
    dirs: FreshDirs,
    output: Output,
    /// What each account got.
    got: Vec<Vec<Json>>,
}

impl Print {
    fn run(settings: &str, mocks: &[&[&str]], args: &[&str]) -> Print {
        Print::ready(settings, mocks, args, |_| {})
    }

    fn ready(
        settings: &str,
        mocks: &[&[&str]],
        args: &[&str],
        ready: impl FnOnce(&FreshDirs),
    ) -> Print {
        let dirs = FreshDirs::new();
        let mocks: Vec<MockProvider> = (mocks.iter().enumerate())
            .map(|(n, args)| {
                let folder = dirs.harness().join(format!("mock{n}"));
                fs::create_dir(&folder).unwrap();
                MockProvider::start_with(&folder, args)
            })
            .collect();
        let profile = dirs.dir("config");
        save(profile, &mocks.iter().collect::<Vec<_>>());
        fs::write(profile.join("settings.json"), settings).unwrap();
        ready(&dirs);
        let output = dirs
            .command(&[&["-p", "PROMPT", "--model", MODEL], args].concat())
            .env("RYUZI_CONFIG_DIR", profile)
            .output()
            .unwrap();
        let got = mocks.into_iter().map(MockProvider::finish).collect();
        Print { dirs, output, got }
    }

    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.output.stdout).into_owned()
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn counts(&self) -> Vec<usize> {
        self.got.iter().map(Vec::len).collect()
    }

    /// No account's identifier or token stands in what the run told or kept.
    fn assert_labels_only(&self) {
        let mut kept = vec![self.stdout(), self.stderr()];
        let mut folders = vec![self.dirs.dir("config").join("projects")];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                match entry.path().is_dir() {
                    true => folders.push(entry.path()),
                    false => kept.push(fs::read_to_string(entry.path()).unwrap_or_default()),
                }
            }
        }
        assert!(kept.len() > 2, "the run kept no journal");
        for text in kept {
            assert!(!IDS.iter().any(|id| text.contains(id)), "{text}");
            assert!(!text.contains("mock-claude-"), "{text}");
        }
    }
}

/// Print mode goes on with the next account where the user's settings turn it on, with the same
/// Model, and the line on stderr alone, in the record formats too.
#[test]
fn print_mode_goes_on_with_the_next_account_at_a_limit() {
    let reset = process::unix_now() + 70 * HOUR;
    let limited = limit("seven_day", reset);
    let line = format!(
        "work reached its weekly limit, which resets {}. Going on with home.",
        told(reset)
    );
    for format in ["text", "stream-json"] {
        let mut args = vec!["--output-format", format];
        args.extend((format == "stream-json").then_some("--verbose"));
        let run = Print::run(
            ON,
            &[&["--respond", &limited], &["--reply", "MOVED"]],
            &args,
        );
        assert!(run.output.status.success(), "{}", run.stderr());
        assert!(run.stdout().contains("MOVED"));
        assert_eq!(run.counts(), [1, 1]);
        let (first, second) = (body(&run.got[0][0]), body(&run.got[1][0]));
        assert_eq!(first["model"], second["model"]);
        assert_eq!(first["output_config"], second["output_config"]);
        assert_eq!(first["messages"], second["messages"]);
        assert_eq!(run.stderr().matches(&line).count(), 1, "{}", run.stderr());
        assert!(!run.stdout().contains("Going on with"));
        run.assert_labels_only();
    }
}

/// When all accounts are used up a print run waits for nothing: it ends with the error, which names
/// the limit and its reset.
#[test]
fn print_mode_ends_with_the_error_when_all_accounts_are_used_up() {
    let reset = process::unix_now() + 2 * HOUR;
    let limits = [limit("seven_day", reset + HOUR), limit("five_hour", reset)];
    let mocks = [["--respond", &limits[0]], ["--respond", &limits[1]]];
    let run = Print::run(ON, &[&mocks[0], &mocks[1]], &[]);
    assert_eq!(run.output.status.code(), Some(1));
    assert_eq!(run.counts(), [1, 1]);
    let error = format!(
        "The account's five-hour limit is reached. It resets {}.",
        told(reset)
    );
    let said = run.stdout() + &run.stderr();
    assert!(said.contains(&error), "{said}");
}

/// An account whose limit is known is passed over without a request, in the next run too: by the
/// levels its replies carried, and by the limit a Combo's file remembers.
#[test]
fn an_account_known_to_be_used_up_is_passed_over() {
    let reset = process::unix_now() + 3 * HOUR;
    let levels = format!(
        "{};anthropic-ratelimit-unified-status=rejected;\
         anthropic-ratelimit-unified-5h-utilization=1.0;anthropic-ratelimit-unified-5h-reset={reset}",
        limit("five_hour", reset)
    );
    let burst = limit("seven_day", reset);
    for forgets in ["combo-limits.json", "plan-"] {
        let dirs = FreshDirs::new();
        let args = [
            vec!["--respond", &burst, "--reply", "WORK"],
            vec!["--respond", &levels, "--reply", "HOME"],
            vec!["--reply", "SPARE"],
        ];
        let mocks: Vec<MockProvider> = (args.iter().zip(["work", "home", "spare"]))
            .map(|(args, name)| {
                let folder = dirs.harness().join(format!("mock-{name}"));
                fs::create_dir(&folder).unwrap();
                MockProvider::start_with(&folder, args)
            })
            .collect();
        let profile = dirs.dir("config");
        save(profile, &mocks.iter().collect::<Vec<_>>());
        fs::write(profile.join("settings.json"), ON).unwrap();
        let run = |args: &[&str]| {
            let output = dirs
                .command(&[&["-p", "PROMPT", "--model", MODEL], args].concat())
                .env("RYUZI_CONFIG_DIR", profile)
                .output()
                .unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            assert!(output.status.success(), "{stderr}");
            (String::from_utf8(output.stdout).unwrap(), stderr)
        };
        let (reply, said) = run(&["--account", "home"]);
        assert!(reply.contains("SPARE"), "{reply}");
        assert!(said.contains("home reached its five-hour limit"), "{said}");
        // Each of the two records knows it by itself.
        let mut forgotten = 0;
        for entry in fs::read_dir(profile).unwrap().flatten() {
            let name = entry.file_name().into_string().unwrap();
            if name.starts_with(forgets) && name.ends_with(".json") {
                fs::remove_file(entry.path()).unwrap();
                forgotten += 1;
            }
        }
        assert!(forgotten > 0, "{forgets}");
        let (reply, said) = run(&[]);
        assert!(reply.contains("SPARE"), "{reply}");
        assert!(said.contains("Going on with spare."), "{said}");
        let got: Vec<usize> = mocks.into_iter().map(|mock| mock.finish().len()).collect();
        assert_eq!(got, [1, 1, 2], "{forgets}");
    }
}

/// Without the switch nothing moves, and no settings but the user's own can turn it on: the consent
/// is the user's. The error still names the limit.
#[test]
fn only_the_users_own_settings_turn_the_switch_on() {
    let reset = process::unix_now() + 70 * HOUR;
    let limited = limit("seven_day", reset);
    let mocks = [&["--respond", limited.as_str()][..], &["--reply", "MOVED"]];
    let run = Print::ready("{}", &mocks, &[], |dirs| {
        let folder = dirs.workspace.join(".ryuzi");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("settings.json"), ON).unwrap();
        fs::write(folder.join("settings.local.json"), ON).unwrap();
    });
    assert_eq!(run.output.status.code(), Some(1));
    assert_eq!(run.counts(), [1, 0]);
    let said = run.stdout() + &run.stderr();
    let error = format!("weekly limit is reached. It resets {}.", told(reset));
    assert!(said.contains(&error), "{said}");
    assert!(!said.contains("Going on with"), "{said}");
}

/// A 429 without the proof of an account's limit waits and goes out again to the same account.
#[test]
fn a_burst_keeps_its_retries_on_the_same_account() {
    let burst = "status:429;retry-after=1";
    let run = Print::run(
        ON,
        &[
            &["--respond", burst, "--reply", "SAME"],
            &["--reply", "MOVED"],
        ],
        &[],
    );
    assert!(run.stdout().contains("SAME"), "{}", run.stderr());
    assert_eq!(run.counts(), [2, 0]);
}

/// Print mode's sub-agents, one within its call and one beside the conversation, go on as the
/// conversation does, with one line for both.
#[test]
fn print_modes_sub_agents_go_on_with_the_next_account() {
    let reset = process::unix_now() + 70 * HOUR;
    let status = limit("seven_day", reset).replace("status:", "@status ");
    for background in [false, true] {
        let dirs = FreshDirs::new();
        let input = json!({"description": "Look", "prompt": "SUB_TASK", "run_in_background": background,
                           "subagent_type": "general-purpose"});
        let call = tool_use_script("msg_call", "toolu_a", "Agent", &input.to_string());
        let script = |name: &str, text: String| {
            let file = dirs.harness().join(name);
            fs::write(&file, text).unwrap();
            file.to_string_lossy().into_owned()
        };
        let call = script("call.sse", format!("@unless SUB_TASK\n\n{call}"));
        let limited = script("limit.sse", format!("@match SUB_TASK\n{status}\n\n"));
        let answer = text_script("msg_sub", "SUB_DONE");
        let answer = script("answer.sse", format!("@match SUB_TASK\n\n{answer}"));
        let first = ["--queue-events", &call, "--queue-events", &limited];
        let first = [&first[..], &["--reply", "MAIN_DONE"]].concat();
        let second = ["--queue-events", &answer, "--reply", "MAIN_DONE"];
        let run = Print::run(ON, &[&first, &second], &["--allowedTools", "Agent"]);
        assert!(run.output.status.success(), "{}", run.stderr());
        let asked = |request: &Json| request["bodyUtf8"].str().contains("SUB_DONE");
        assert!(run.got.iter().flatten().any(asked), "{background}");
        let moves = run.stderr().matches("Going on with home.").count();
        assert_eq!(moves, 1, "{}", run.stderr());
        run.assert_labels_only();
    }
}

/// What the main conversation's requests hold and no sub-agent's does.
const MAIN: &str = "MAIN_PROMPT look into it.";
const LANE: &str = "Going on with home.";
const USED_UP: &str = "All Anthropic accounts are used up.";

/// A shell in a workspace of its own on the accounts `work` and `home`, each with the scripts and
/// the options of its mock.
struct Shell {
    probe: Probe,
    ws: PathBuf,
    /// Moves the program's clock on, once it holds the seconds.
    clock: PathBuf,
    args: [Vec<String>; 2],
    /// What answers on an API key that is saved as `key`, if one is.
    key: Option<&'static str>,
    vars: Vec<(&'static str, String)>,
}

/// What a run left: its screens and what each account got.
struct Left {
    capture: Capture,
    work: Vec<Json>,
    home: Vec<Json>,
    key: Vec<Json>,
    probe: Probe,
}

impl Shell {
    fn new(settings: &str) -> Shell {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        let mut all: Value = serde_json::from_str(settings).unwrap();
        all["theme"] = json!("auto");
        all["permissions"] = json!({"allow": ["Agent", "Workflow"]});
        probe.write_settings(&all.to_string());
        let clock = probe.dir("clock").join("ahead");
        Shell {
            probe,
            ws,
            clock,
            args: Default::default(),
            key: None,
            vars: Vec::new(),
        }
    }

    /// Saves the API key `key` beside the accounts, with a mock that answers `says` on it.
    fn save_key(&mut self, says: &str) -> MockProvider {
        let mock = MockProvider::start_with(&self.probe.dir("key"), &["--reply", says]);
        let base = format!("http://127.0.0.1:{}", mock.port());
        let mut login = Command::new(env!("CARGO_BIN_EXE_ryuzi"))
            .args(["auth", "login", "anthropic", "--account", "key"])
            .env_remove("ANTHROPIC_API_KEY")
            .env("RYUZI_CONFIG_DIR", self.probe.dir("profile"))
            .env("USERPROFILE", &self.probe.home)
            .env("HOME", &self.probe.home)
            .env("ANTHROPIC_BASE_URL", &base)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = login.stdin.take().unwrap();
        input.write_all(b"sk-ant-synthetic-key").unwrap();
        drop(input);
        let login = login.wait_with_output().unwrap();
        assert!(login.status.success(), "{login:?}");
        self.vars.push(("ANTHROPIC_BASE_URL", base));
        (self.vars).push(("NO_PROXY", "127.0.0.1,localhost".into()));
        mock
    }

    /// The mock of account `at` takes `args` too.
    fn mock(&mut self, at: usize, args: &[&str]) {
        self.args[at].extend(args.iter().map(|arg| (*arg).to_owned()));
    }

    /// The next request on account `at` that the `directives` match gets `script`.
    fn queue(&mut self, at: usize, directives: &str, script: &str) {
        let name = format!("{at}-{}.sse", self.args[at].len());
        let file = self.probe.dir("scripts").join(name);
        fs::write(&file, format!("{directives}\n\n{script}")).unwrap();
        self.mock(at, &["--queue-events", &file.to_string_lossy()]);
    }

    /// Runs the shell; as the step `label` is done, its clock goes on by `seconds`.
    fn run(mut self, steps: &[Step], later: Option<(&str, u64)>) -> Left {
        let start = |at: usize, name: &str| {
            let args: Vec<&str> = self.args[at].iter().map(String::as_str).collect();
            MockProvider::start_with(&self.probe.dir(name), &args)
        };
        let (work, home) = (start(0, "work"), start(1, "home"));
        save(&self.probe.dir("profile"), &[&work, &home]);
        let key = self.key.map(|says| self.save_key(says));
        let clock = self.clock.clone();
        let mut env = self.vars.clone();
        env.push(("RYUZI_TEST_CLOCK", clock.to_string_lossy().into_owned()));
        let args = ["--model", MODEL];
        let capture =
            (self.probe).launch_saved(&args, &self.ws, (120, 40), steps, &env, |record| {
                if let Some((label, seconds)) = later {
                    if record.get("label").is_some_and(|at| at.str() == label) {
                        fs::write(&clock, seconds.to_string()).unwrap();
                    }
                }
            });
        assert_eq!(capture.exit_code(), 0);
        Left {
            capture,
            work: work.finish(),
            home: home.finish(),
            key: key.map_or_else(Vec::new, MockProvider::finish),
            probe: self.probe,
        }
    }
}

impl Left {
    fn rows(&self, label: &str) -> Vec<String> {
        self.capture.screen(label)["rows"].strings()
    }

    fn row(&self, label: &str, words: &str) -> String {
        let rows = self.rows(label);
        let row = rows.iter().find(|row| row.contains(words));
        row.unwrap_or_else(|| panic!("{words}: {rows:#?}")).clone()
    }

    /// How many of an account's requests hold `words` and are none of the main conversation's.
    fn agents(requests: &[Json], words: &str) -> usize {
        let bodies = requests.iter().map(|request| request["bodyUtf8"].str());
        let own = bodies.filter(|body| body.contains(words) && !body.contains("MAIN_PROMPT"));
        own.count()
    }
}

fn prompt(steps: Vec<Step>, exit: impl IntoIterator<Item = Step>) -> Vec<Step> {
    let mut all = vec![
        wait_for("composer", "claude-opus-5-5"),
        sleep("ready", 400),
        text("type-main", MAIN),
        keys("submit-main", &["Enter"]),
    ];
    all.extend(steps);
    all.extend(exit);
    all
}

/// The case that led here: several background agents at the limit of one account. A person turns
/// the switch on in /connect, the agents go on with the other account and end with their results,
/// one of them with an agent of its own, and one line tells of it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn background_agents_go_on_with_the_next_account() {
    let reset = process::unix_now() + 70 * HOUR;
    let status = limit("seven_day", reset).replace("status:", "@status ");
    let mut shell = Shell::new("{}");
    let input = |n: usize| {
        json!({"description": format!("Look {n}"), "prompt": format!("SUB_TASK_{n}"),
               "run_in_background": true, "subagent_type": "general-purpose"})
        .to_string()
    };
    let inputs: Vec<String> = (0..5).map(input).collect();
    let ids: Vec<String> = (0..5).map(|n| format!("toolu_{n}")).collect();
    let calls: Vec<_> = (ids.iter().zip(&inputs))
        .map(|(id, input)| (id.as_str(), "Agent", input.as_str()))
        .collect();
    let calls = tool_uses_script("msg_calls", &calls);
    shell.queue(0, &format!("@match {MAIN}"), &calls);
    for _ in 0..5 {
        shell.queue(
            0,
            &format!("@match SUB_TASK\n@unless MAIN_PROMPT\n{status}"),
            "",
        );
    }
    shell.mock(0, &["--reply", "MAIN_NOTED"]);
    let nested = json!({"description": "Deeper", "prompt": "NESTED_TASK",
                        "run_in_background": false, "subagent_type": "general-purpose"});
    let nested = tool_use_script("msg_nested", "toolu_n", "Agent", &nested.to_string());
    shell.queue(1, "@match SUB_TASK_0\n@unless MAIN_PROMPT", &nested);
    shell.mock(1, &["--reply", "HOME_DONE"]);
    let mut steps = vec![
        wait_for("composer", "claude-opus-5-5"),
        sleep("ready", 400),
        text("type-connect", "/connect"),
        sleep("typed-connect", 300),
        keys("open-connect", &["Enter"]),
        wait_for("providers", "Select a provider:"),
        keys("open-accounts", &["Enter"]),
        wait_for("accounts", "When an account reaches its limit › Off"),
        keys_apart("to-switch", &["Up", "Up"], 100),
        wait_for("help", "On: this conversation, and the sub-agents' own"),
        keys("turn-on", &["Enter"]),
        wait_for("on", "When an account reaches its limit › On"),
        keys_apart("close", &["Esc", "Esc"], 200),
        wait_gone("closed", "Select a provider:"),
    ];
    steps.extend(
        prompt(
            vec![
                wait_for_within("moved", LANE, 60_000),
                wait_for_within("noted", "HOME_DONE", 60_000),
                wait_gone("ended", "Working"),
                sleep("settled", 3_000),
            ],
            exit_when_idle(),
        )
        .split_off(2),
    );
    let left = shell.run(&steps, None);
    let profile = left.probe.dir("profile");
    let settings: Value =
        serde_json::from_slice(&fs::read(profile.join("settings.json")).unwrap()).unwrap();
    assert_eq!(settings["switchAccountAtLimit"], json!({"anthropic": true}));
    let line = format!(
        "work reached its weekly limit, which resets {}. {LANE}",
        told(reset)
    );
    assert!(left.row("moved", LANE).contains(&line));
    let screens = left.rows("settled").join("\n");
    assert_eq!(screens.matches(LANE).count(), 1, "{screens}");
    assert!(!screens.contains("limit is reached"), "{screens}");
    // Each agent that ran into the limit went out again there, and the nested one went there.
    let refused = Left::agents(&left.work, "SUB_TASK");
    assert!((1..=5).contains(&refused), "{refused}");
    for n in 0..5 {
        assert!(
            Left::agents(&left.home, &format!("SUB_TASK_{n}")) >= 1,
            "{n}"
        );
    }
    assert_eq!(Left::agents(&left.work, "NESTED_TASK"), 0);
    assert!(Left::agents(&left.home, "NESTED_TASK") >= 1);
    // The metadata of each names its Model and no account, and it completed.
    let root = profile.join("projects");
    let kept: Vec<String> = common::shell::tree(&root);
    let metas = kept.iter().filter(|path| path.ends_with(".meta.json"));
    let metas: Vec<String> = metas
        .map(|path| fs::read_to_string(root.join(path)).unwrap())
        .collect();
    assert!(metas.len() >= 5, "{kept:#?}");
    for meta in metas {
        assert!(meta.contains("claude-opus-5-5"), "{meta}");
        assert!(
            !meta.contains("home") && !IDS.iter().any(|id| meta.contains(id)),
            "{meta}"
        );
    }
    // Nor does anything else the Session kept.
    for path in kept.iter().filter(|path| root.join(path).is_file()) {
        let text = fs::read_to_string(root.join(path)).unwrap_or_default();
        assert!(!IDS.iter().any(|id| text.contains(id)), "{path}");
        assert!(!text.contains("mock-claude-"), "{path}");
    }
}

/// All accounts used up: the running Turn says until when, on a narrow screen too, and goes on by
/// itself once the clock has passed the earliest reset, as after a machine's sleep.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_paused_turn_goes_on_by_itself_at_the_reset() {
    let reset = process::unix_now() + 2 * HOUR + 600;
    let mut shell = Shell::new(ON);
    shell.mock(0, &["--respond", &limit("seven_day", reset + 60 * HOUR)]);
    shell.mock(
        1,
        &[
            "--respond",
            &limit("five_hour", reset),
            "--reply",
            "GONE_ON",
        ],
    );
    let steps = prompt(
        vec![
            wait_for_within("paused", USED_UP, 60_000),
            resize("narrow", 80, 40),
            wait_for("at-80", USED_UP),
            resize("narrower", 60, 40),
            wait_for("at-60", USED_UP),
            resize("wide", 120, 40),
            wait_for("slept", USED_UP),
            wait_for_within("replied", "GONE_ON", 30_000),
            wait_gone("ended", USED_UP),
        ],
        exit_when_idle(),
    );
    let left = shell.run(&steps, Some(("slept", 2 * HOUR + 620)));
    let goes_on = format!("Going on {} (in 2 h 1", told(reset));
    let row = left.row("paused", USED_UP);
    assert!(row.contains(&format!("{USED_UP} {goes_on}")), "{row}");
    assert!(row.trim_end().ends_with("· Esc to stop"), "{row}");
    for (label, width) in [("at-80", 80), ("at-60", 60)] {
        let rows = left.rows(label);
        let at = rows.iter().position(|row| row.contains(USED_UP)).unwrap();
        assert_eq!(rows[at].trim(), USED_UP);
        assert!(rows[at + 1].contains(&goes_on), "{rows:#?}");
        assert!(
            rows[at + 1].trim_end().ends_with("Esc to stop"),
            "{width}: {rows:#?}"
        );
    }
    assert_eq!((left.work.len(), left.home.len()), (1, 2));
    // One line for the one move, which came before the pause.
    let screen = left.rows("ended").join("\n");
    assert_eq!(screen.matches(LANE).count(), 1, "{screen}");
}

/// Esc ends the wait of the Turn and gives its prompt back, as before any reply.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn escape_ends_a_pause() {
    let reset = process::unix_now() + 2 * HOUR;
    let mut shell = Shell::new(ON);
    shell.mock(0, &["--respond", &limit("seven_day", reset)]);
    shell.mock(1, &["--respond", &limit("five_hour", reset)]);
    let steps = prompt(
        vec![
            wait_for_within("paused", USED_UP, 60_000),
            keys("escape", &["Esc"]),
            wait_gone("stopped", USED_UP),
            sleep("settled", 1_500),
            // The prompt is back in the composer: the first press clears it.
            keys("clear", &["Ctrl+C"]),
            sleep("cleared", 1_000),
        ],
        exit_by_ctrl_c_twice(),
    );
    let left = shell.run(&steps, None);
    assert_eq!((left.work.len(), left.home.len()), (1, 1));
}

/// Another account chosen in /connect ends the wait of the running Turn at once, also one whose
/// limit is remembered.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_account_chosen_in_connect_ends_a_pause() {
    let reset = process::unix_now() + 2 * HOUR;
    let mut shell = Shell::new(ON);
    let limited = limit("seven_day", reset);
    shell.mock(
        0,
        &[
            "--respond",
            "reply:FIRST",
            "--respond",
            &limited,
            "--reply",
            "GONE_ON",
        ],
    );
    shell.mock(1, &["--respond", &limit("five_hour", reset)]);
    let steps = prompt(
        vec![
            wait_for_within("first", "FIRST", 60_000),
            text("type-second", "Go on."),
            keys("submit-second", &["Enter"]),
            wait_for_within("paused", USED_UP, 60_000),
            text("type-connect", "/connect"),
            sleep("typed-connect", 300),
            keys("open-connect", &["Enter"]),
            wait_for("providers", "Select a provider:"),
            keys("open-accounts", &["Enter"]),
            wait_for("accounts", "When an account reaches its limit › On"),
            keys("choose-work", &["s"]),
            wait_for("asked", "work"),
            sleep("asked-settled", 700),
            keys("accept", &["Up", "Enter"]),
            wait_for_within("replied", "GONE_ON", 30_000),
        ],
        exit_when_idle(),
    );
    let left = shell.run(&steps, None);
    assert_eq!(
        (left.work.len(), left.home.len()),
        (3, 1),
        "{:#?}",
        left.rows("asked")
    );
}

/// A workflow's agents wait with no Turn running, which the shell says without naming a key, and go
/// on at the reset. Leaving the shell while they wait takes no longer than ever.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_workflows_agents_wait_and_the_shell_can_be_left() {
    let script = "export const meta = { name: 'three', description: 'Three looks' };\n\
                  const all = await parallel(['A', 'B', 'C'].map((n) => () => \
                  agent('FLOW_TASK_' + n, { label: 'look-' + n })));\n\
                  return { all };\n";
    let reset = process::unix_now() + 2 * HOUR;
    for goes_on in [true, false] {
        let mut shell = Shell::new(ON);
        // The first agent runs into both limits, and the others start while it waits.
        (shell.vars).push(("RYUZI_WORKFLOW_PREFIX_STAGGER_MS", "5000".into()));
        let call = json!({ "script": script }).to_string();
        let call = tool_use_script("msg_flow", "toolu_flow", "Workflow", &call);
        shell.queue(0, &format!("@match {MAIN}"), &call);
        for (at, claim) in [(0, "seven_day"), (1, "five_hour")] {
            let status = limit(claim, reset).replace("status:", "@status ");
            shell.queue(
                at,
                // The Turn has ended by then, and does not come to wait itself.
                &format!("@match FLOW_TASK\n@unless MAIN_PROMPT\n@delay 1200\n{status}"),
                "",
            );
        }
        shell.mock(0, &["--reply", "WORK_SAYS"]);
        shell.mock(1, &["--reply", "HOME_SAYS"]);
        let waits = "Background agents go on";
        let mut steps = vec![wait_for_within("paused", waits, 60_000)];
        if goes_on {
            steps.push(wait_gone("went-on", waits));
            steps.push(wait_gone("ended", "Working"));
            steps.push(sleep("settled", 3_000));
        }
        // While they wait the shell asks about them, as about any work that ends with it.
        let exit = match goes_on {
            true => exit_when_idle().to_vec(),
            false => vec![
                wait_gone("idle", "Working"),
                keys_apart("quit", &["Ctrl+C", "Ctrl+C"], 100),
                wait_for("asked", "Exit and stop tasks"),
                keys("confirm", &["Enter"]),
                wait_exit_within("exit", 5_000),
            ],
        };
        let steps = prompt(steps, exit);
        let left = shell.run(&steps, goes_on.then_some(("paused", 2 * HOUR + 10)));
        let row = left.row("paused", waits);
        assert!(
            row.contains(&format!("{USED_UP} {waits} {}", told(reset))),
            "{row}"
        );
        assert!(!row.contains("Esc"), "{row}");
        let sent = Left::agents(&left.work, "FLOW_TASK") + Left::agents(&left.home, "FLOW_TASK");
        match goes_on {
            // They joined the wait without asking an account that is known to refuse.
            true => {
                assert_eq!(sent, 5);
                assert_eq!(left.rows("settled").join("\n").matches(LANE).count(), 1);
            }
            false => assert_eq!(sent, 2),
        }
    }
}

/// A workflow waits in the background, and the person puts the conversation on a saved API key, which
/// is billed by use. At the reset the agent that waited goes on on a subscription, and so does the one
/// that the workflow starts after that.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_workflow_at_work_starts_no_agent_on_a_chosen_key() {
    let script = "export const meta = { name: 'two', description: 'Two looks' };\n\
                  const a = await agent('FLOW_TASK_A', { label: 'look-a' });\n\
                  const b = await agent('FLOW_TASK_B', { label: 'look-b' });\n\
                  return { a, b };\n";
    let reset = process::unix_now() + 2 * HOUR;
    let mut shell = Shell::new(ON);
    shell.key = Some("KEY_SAYS");
    let call = json!({ "script": script }).to_string();
    let call = tool_use_script("msg_flow", "toolu_flow", "Workflow", &call);
    shell.queue(0, &format!("@match {MAIN}"), &call);
    for (at, claim) in [(0, "seven_day"), (1, "five_hour")] {
        let status = limit(claim, reset).replace("status:", "@status ");
        let directives = format!("@match FLOW_TASK\n@unless MAIN_PROMPT\n@delay 1200\n{status}");
        shell.queue(at, &directives, "");
    }
    shell.mock(0, &["--reply", "WORK_SAYS"]);
    shell.mock(1, &["--reply", "HOME_SAYS"]);
    let waits = "Background agents go on";
    let steps = vec![
        wait_for_within("paused", waits, 60_000),
        text("type-connect", "/connect"),
        sleep("typed-connect", 300),
        keys("open-connect", &["Enter"]),
        wait_for("providers", "Select a provider:"),
        keys("open-accounts", &["Enter"]),
        wait_for("accounts", "When an account reaches its limit › On"),
        keys("choose-key", &["Down", "Down", "s"]),
        sleep("asked", 1_500),
        keys("accept", &["Up", "Enter"]),
        wait_for("chosen", "Using anthropic account key for this Session."),
        wait_gone("went-on", waits),
        sleep("later", 8_000),
    ];
    let later = Some(("chosen", 2 * HOUR + 10));
    let left = shell.run(&prompt(steps, exit_when_idle()), later);
    for task in ["FLOW_TASK_A", "FLOW_TASK_B"] {
        let sent = Left::agents(&left.work, task) + Left::agents(&left.home, task);
        assert!(sent > 0, "{task}: {:#?}", left.rows("later"));
        assert_eq!(Left::agents(&left.key, task), 0, "{task}");
    }
    // The end of the workflow is the conversation's to hear of.
    assert!(!left.key.is_empty(), "{:#?}", left.rows("later"));
}

/// A teammate goes on with the next account too.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_teammate_goes_on_with_the_next_account() {
    let reset = process::unix_now() + 2 * HOUR;
    let mut shell = Shell::new(ON);
    (shell.vars).push(("RYUZI_EXPERIMENTAL_AGENT_TEAMS", "1".into()));
    let input = json!({"description": "Scout", "prompt": "MATE_TASK", "name": "scout",
                       "subagent_type": "general-purpose"});
    let call = tool_use_script("msg_mate", "toolu_mate", "Agent", &input.to_string());
    shell.queue(0, &format!("@match {MAIN}"), &call);
    let status = limit("seven_day", reset).replace("status:", "@status ");
    let directives = format!("@match MATE_TASK\n@unless MAIN_PROMPT\n{status}");
    shell.queue(0, &directives, "");
    shell.mock(0, &["--reply", "WORK_SAYS"]);
    shell.mock(1, &["--reply", "HOME_SAYS"]);
    let steps = vec![
        wait_for_within("moved", LANE, 60_000),
        wait_gone("ended", "Working"),
        sleep("settled", 3_000),
    ];
    let left = shell.run(&prompt(steps, exit_when_idle()), None);
    assert_eq!(Left::agents(&left.work, "MATE_TASK"), 1);
    assert!(Left::agents(&left.home, "MATE_TASK") >= 1);
    assert!(left.home.iter().any(|request| {
        let body = request["bodyUtf8"].str();
        body.contains("MATE_TASK") && body.contains("You are a teammate")
    }));
    assert_eq!(left.rows("settled").join("\n").matches(LANE).count(), 1);
}
