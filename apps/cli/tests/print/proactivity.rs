//! `--proactivity` in print mode, with the packaged binary against the mock Provider (seam AS3,
//! and AS1 for the choices): the replay of fixtures/background/proactivity-print.json
//! (F12 R75). The recording gives where the level's text sits, its heading, which of
//! AskUserQuestion, EnterPlanMode, ScheduleWakeup and CronCreate it names, which limits it states
//! and the permission mode the run starts in. The text itself is Ryuzi's own (ADR 0025,
//! ADR 0079): it is compared by those and by the facts listed in [`FACTS`]. Ryuzi has no auto
//! mode, so the modes are those of the recorded `noauto-*` cases.

use super::{feed, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;

const MODEL: &str = "claude-opus-5-5";
const HEADING: &str = "## Proactivity: ";
const FOUR: [&str; 4] = [
    "AskUserQuestion",
    "EnterPlanMode",
    "ScheduleWakeup",
    "CronCreate",
];
const LIMITS: [&str; 3] = ["plan mode", "permission mode", "destructive"];

/// What each level's text has to say besides the tools and the limits.
const FACTS: [(&str, &[&str]); 3] = [
    // Confirm before any change, file edits included; agree a plan; edits prompt, and no shell
    // goes around that; a small request is just done; no commit, push or pull request unless
    // confirmed; report and stop.
    (
        "## Proactivity: low",
        &[
            "before changing anything",
            "file edits",
            "plan",
            "prompt",
            "shell",
            "small",
            "commit",
            "push",
            "pull request",
            "confirm",
            "stop",
        ],
    ),
    // Ask only when the work cannot go on; edit and check without asking; no commit, push or
    // pull request unless asked.
    (
        "## Proactivity: medium",
        &["cannot", "checks", "commit", "push", "pull request", "asks"],
    ),
    // Do not ask about what can be undone, state the assumption; ask before an irreversible
    // step; commit, push and open a pull request unasked, never force-push; do the follow-up
    // work; check back on what finishes later, experiments included; report briefly.
    (
        "## Proactivity: high",
        &[
            "undone",
            "assum",
            "deleting",
            "Commit, push",
            "without asking",
            "force-push",
            "tests",
            "check-in",
            "experiment",
            "Keep the user informed",
        ],
    ),
];

fn cases() -> Vec<Value> {
    let text = include_str!("../../../../tests/fixtures/background/proactivity-print.json");
    let fixture: Value = serde_json::from_str(text).unwrap();
    fixture["cases"].as_array().unwrap().clone()
}

fn case(name: &str) -> Value {
    cases()
        .into_iter()
        .find(|case| case["name"] == name)
        .unwrap()
}

/// One launch's stream records and the bodies of the main Model's requests so far.
struct Ran {
    status: Option<i32>,
    stdout: String,
    stderr: String,
    records: Vec<Value>,
    bodies: Vec<Value>,
}

/// Runs the launches of the recorded case `name` in one workspace, the reference's variables
/// read under their `RYUZI_` names (ADR 0004), against a mock that answers from `queue`.
fn run(name: &str, queue: &[String]) -> (FreshDirs, Vec<Ran>) {
    let case = case(name);
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    if let Some(settings) = case.get("userSettings") {
        fs::write(
            dirs.dir("config").join("settings.json"),
            settings.to_string(),
        )
        .unwrap();
    }
    if let Some(settings) = case.get("localSettings") {
        fs::create_dir_all(dirs.workspace.join(".ryuzi")).unwrap();
        let file = dirs.workspace.join(".ryuzi").join("settings.local.json");
        fs::write(file, settings.to_string()).unwrap();
    }
    // Forward slashes, which need no escape in the reply's doubly encoded input.
    let workspace = dirs.workspace.display().to_string().replace('\\', "/");
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (n, script) in queue.iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        fs::write(&file, script.replace("{ws}", &workspace)).unwrap();
        args.extend(["--queue-events".to_owned(), file.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let argv = case["argv"].as_array().unwrap();
    let launches: Vec<Vec<Value>> = match argv[0].is_array() {
        true => argv.iter().map(|l| l.as_array().unwrap().clone()).collect(),
        false => vec![argv.clone()],
    };
    let mut session = String::new();
    let mut ran = Vec::new();
    for launch in launches {
        let mut argv: Vec<String> = launch
            .iter()
            .map(|word| word.as_str().unwrap().replace("{sid}", &session))
            .collect();
        argv.extend(["--model".to_owned(), MODEL.to_owned()]);
        let mut command = dirs.command(&argv);
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(dirs.git_guard());
        for (key, value) in case["environment"].as_object().unwrap() {
            let key = key.replace("CLAUDE_CODE_", "RYUZI_");
            command.env(key, value.as_str().unwrap());
        }
        let output = feed(&mut command, "");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let records: Vec<Value> = stdout
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        if let Some(id) = records.iter().find_map(|r| r["session_id"].as_str()) {
            session = id.to_owned();
        }
        ran.push(Ran {
            status: output.status.code(),
            stderr: String::from_utf8(output.stderr).unwrap(),
            stdout,
            records,
            bodies: Vec::new(),
        });
    }
    let bodies: Vec<Value> = mock
        .finish()
        .iter()
        .map(|request| serde_json::from_str::<Value>(request["bodyUtf8"].str()).unwrap())
        .filter(|body| body["model"] == MODEL && body.get("tools").is_some())
        .collect();
    if let Some(last) = ran.last_mut() {
        last.bodies = bodies;
    }
    (dirs, ran)
}

fn replies(count: usize) -> Vec<String> {
    (0..count)
        .map(|n| text_script(&format!("msg_p_{n}"), "Done."))
        .collect()
}

fn texts(message: &Value) -> Vec<String> {
    match message["content"].as_array() {
        Some(blocks) => blocks
            .iter()
            .filter_map(|block| block["text"].as_str())
            .map(str::to_owned)
            .collect(),
        None => vec![message["content"].as_str().unwrap_or_default().to_owned()],
    }
}

/// The level's texts in a request: each one's message, role, heading, the four tools it names
/// and the limits it states, in the recording's form. Each text is its heading, one paragraph
/// and its list.
fn attachment(body: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    for (at, message) in body["messages"].as_array().unwrap().iter().enumerate() {
        for text in texts(message) {
            let Some(start) = text.find(HEADING) else {
                continue;
            };
            let paragraph: Vec<&str> = text[start..].split("\n\n").take(3).collect();
            let paragraph = paragraph.join("\n\n");
            let named = |names: &[&str]| -> Vec<String> {
                names
                    .iter()
                    .filter(|name| paragraph.contains(**name))
                    .map(|name| name.to_string())
                    .collect()
            };
            found.push(json!({"message": at, "role": message["role"],
                "heading": paragraph.lines().next().unwrap(),
                "names": named(&FOUR), "statesLimits": named(&LIMITS)}));
            let heading = paragraph.lines().next().unwrap();
            let (_, facts) = FACTS.iter().find(|(h, _)| *h == heading).unwrap();
            for fact in *facts {
                assert!(paragraph.contains(fact), "{heading} lacks {fact:?}");
            }
        }
    }
    found
}

/// Runs the case `name` with one text reply a launch and compares what its requests hold with
/// the recording.
fn assert_texts(name: &str) {
    let observed = case(name)["observed"].clone();
    let (_dirs, ran) = run(
        name,
        &replies(observed["exitCodes"].as_array().unwrap().len()),
    );
    for launch in &ran {
        assert_eq!(launch.status, Some(0), "{name}: {}", launch.stderr);
    }
    let bodies = &ran.last().unwrap().bodies;
    let recorded = observed["requests"].as_array().unwrap();
    assert_eq!(bodies.len(), recorded.len(), "{name}");
    for (body, recorded) in bodies.iter().zip(recorded) {
        assert_eq!(json!(attachment(body)), recorded["attachment"], "{name}");
    }
}

#[test]
fn ask_adds_its_level_and_a_plain_run_adds_nothing() {
    for name in ["plain", "ask", "noauto-plain", "noauto-ask"] {
        assert_texts(name);
    }
}

#[test]
fn default_adds_its_level_and_no_option_adds_nothing() {
    for name in ["default", "noauto-default"] {
        assert_texts(name);
    }
}

#[test]
fn proactive_adds_its_level_and_the_last_option_counts() {
    for name in ["proactive", "noauto-proactive", "joined", "last-wins"] {
        assert_texts(name);
    }
}

#[test]
fn the_proactive_variable_changes_nothing_and_the_disable_variable_removes_the_text() {
    for name in [
        "env-proactive",
        "env-proactive-flag",
        "env-proactive-ask",
        "env-disable-ask",
        "env-disable-proactive",
        "env-disable-zero",
    ] {
        assert_texts(name);
    }
}

#[test]
fn the_text_names_the_tools_the_conversation_has() {
    for name in [
        "ask-no-tools",
        "default-no-tools",
        "proactive-no-tools",
        "proactive-no-wakeup",
        "proactive-no-cron",
    ] {
        assert_texts(name);
    }
}

#[test]
fn the_text_stays_with_plan_mode_a_replaced_prompt_and_a_resumed_session() {
    for name in ["ask-plan", "ask-system-prompt", "resume-same"] {
        assert_texts(name);
    }
}

#[test]
fn a_sub_agent_is_told_the_level_with_its_own_tools() {
    let agent = json!({"description":"Look around","prompt":"Say what you see.",
        "subagent_type":"general-purpose","run_in_background":false});
    let queue = [
        tool_use_script("msg_p_agent", "toolu_p_agent", "Agent", &agent.to_string()),
        text_script("msg_p_sub", "Nothing."),
        text_script("msg_p_done", "Done."),
    ];
    let (_dirs, ran) = run("noauto-ask-subagent", &queue);
    let recorded = case("noauto-ask-subagent")["observed"]["requests"].clone();
    let bodies = &ran[0].bodies;
    assert_eq!(bodies.len(), 3, "{}", ran[0].stderr);
    for (body, recorded) in bodies.iter().zip(recorded.as_array().unwrap()) {
        assert_eq!(json!(attachment(body)), recorded["attachment"]);
    }
}

#[test]
fn proactive_starts_in_accept_edits_unless_the_launch_names_a_mode() {
    for name in [
        "noauto-plain",
        "noauto-ask",
        "noauto-default",
        "noauto-proactive",
        // noauto-proactive-allow-bypass is not replayed: print mode does not take
        // --allow-dangerously-skip-permissions yet.
        "noauto-proactive-skip",
        "noauto-proactive-manual",
        "noauto-proactive-dontask",
        "noauto-proactive-settings-mode",
        "noauto-proactive-settings-plan",
        "noauto-proactive-local-mode",
        "noauto-proactive-disabled",
        // The second launch resumes the first one's Session with the level, or without it.
        "noauto-resume-proactive",
        "noauto-resume-unset",
    ] {
        let (_dirs, ran) = run(name, &replies(2));
        let modes: Vec<&Value> = ran
            .iter()
            .flat_map(|launch| &launch.records)
            .filter(|record| record["subtype"] == "init")
            .map(|record| &record["permissionMode"])
            .collect();
        assert_eq!(
            json!(modes),
            case(name)["observed"]["permissionModes"],
            "{name}: {}",
            ran[0].stderr
        );
    }
}

#[test]
fn a_level_changes_what_an_edit_may_do_only_through_the_mode() {
    for name in [
        "noauto-plain-write",
        "noauto-proactive-write",
        "noauto-ask-write",
        "noauto-ask-accept-write",
        "noauto-ask-bypass-write",
        "noauto-ask-allow-write",
        "noauto-default-accept-write",
    ] {
        let write = json!({"file_path":"{ws}/note.txt","content":"hi\n"});
        let queue = [
            tool_use_script("msg_p_write", "toolu_p_write", "Write", &write.to_string()),
            text_script("msg_p_done", "Done."),
        ];
        let (dirs, ran) = run(name, &queue);
        let observed = &case(name)["observed"];
        assert_eq!(
            dirs.workspace.join("note.txt").exists(),
            observed["fileWritten"].as_bool().unwrap(),
            "{name}: {}",
            ran[0].stdout
        );
        let denied: Vec<Vec<&Value>> = ran[0]
            .records
            .iter()
            .filter(|record| record["type"] == "result")
            .map(|record| {
                let denials = record["permission_denials"].as_array().unwrap();
                denials.iter().map(|d| &d["tool_name"]).collect()
            })
            .collect();
        assert_eq!(json!(denied), observed["denied"], "{name}");
    }
}

#[test]
fn an_unknown_level_ends_the_launch_before_any_request() {
    for name in ["bogus", "bogus-case", "bogus-empty"] {
        let observed = case(name)["observed"].clone();
        let (_dirs, ran) = run(name, &replies(1));
        assert_eq!(ran[0].status, Some(1), "{name}");
        assert_eq!(ran[0].stderr, observed["stderrUtf8"].as_str().unwrap());
        assert_eq!(ran[0].stdout, "", "{name}");
        assert!(ran[0].bodies.is_empty(), "{name}");
    }
}
