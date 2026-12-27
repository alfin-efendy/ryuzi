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
use std::path::Path;
use std::process::Output;

use common::accounts::seed_plan_accounts;
use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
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
