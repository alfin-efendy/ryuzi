//! `/batch` in print mode with the packaged binary against the mock Provider: the replays of
//! fixtures/background/batch-command-print.json. The command's name, its tags and its argument
//! are the comparator's; the usage text, the refusal and the expansion are a bundled prompt,
//! which Ryuzi words itself, so they are compared by the facts listed beside each test (ADR 0025,
//! ADR 0079). No case runs gh or reaches a remote: each ends after one reply.

use super::worktree::{git_environment, path_with_git, strings};
use super::worktree_tools::repository;
use super::{state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::Value;
use std::fs;
use std::process::Stdio;

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/batch-command-print.json"
    ))
    .unwrap()
}

/// What a run showed: its records and the bodies of its Model requests.
struct Run {
    records: Vec<Value>,
    bodies: Vec<Value>,
}

/// Runs the recorded case `name` in a fresh workspace, a git repository unless the case is
/// batch-nogit.
fn replay(name: &str) -> (Value, Run) {
    let recorded = recording();
    let case = recorded["cases"][name].clone();
    assert!(case.is_object(), "no case {name}");
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    if name != "batch-nogit" {
        repository(&dirs, &[]);
    }
    let mut mock_args = Vec::new();
    for (n, event) in case["queueEvents"].as_array().unwrap().iter().enumerate() {
        let script = match event.get("queuedToolUse") {
            Some(call) => tool_use_script(
                &format!("msg_b_{n}"),
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &call["input"].to_string(),
            ),
            None => text_script(&format!("msg_b_{n}"), event["text"].as_str().unwrap()),
        };
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        fs::write(&file, script).unwrap();
        mock_args.push("--queue-events".to_owned());
        mock_args.push(file.to_string_lossy().into_owned());
    }
    let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &mock_args);
    let argv: Vec<&str> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let output = dirs
        .command(&argv)
        .current_dir(&dirs.workspace)
        .env(
            "ANTHROPIC_MODEL",
            recorded["provider"]["targetModel"].as_str().unwrap(),
        )
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("PATH", path_with_git())
        .envs(git_environment(&dirs))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{name}: {output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{name}");
    let bodies: Vec<Value> = mock
        .finish()
        .into_iter()
        .filter(|request| request["path"].str() == "/v1/messages")
        .map(|request| serde_json::from_str::<Value>(request["bodyUtf8"].str()).unwrap())
        .filter(|body| body["tools"].is_array())
        .collect();
    let records: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(dirs.ssh_log(), "", "git tried ssh");
    let expected = &case["expected"];
    assert_eq!(
        bodies.len() as u64,
        expected["providerRequests"].as_u64().unwrap(),
        "{name}: requests"
    );
    let kind = |record: &Value| {
        format!(
            "{} {}",
            record["type"].as_str().unwrap(),
            record["subtype"].as_str().unwrap_or("")
        )
    };
    let recorded_kinds: Vec<String> = expected["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(kind)
        .collect();
    assert_eq!(
        records.iter().map(kind).collect::<Vec<_>>(),
        recorded_kinds,
        "{name}: records"
    );
    (case, Run { records, bodies })
}

/// The text blocks of the first request's prompt that are no reminder: for a command, its tags
/// and its prompt.
fn prompt_blocks(run: &Run) -> Vec<String> {
    let content = &run.bodies[0]["messages"][0]["content"];
    let blocks = match content {
        Value::String(text) => vec![text.clone()],
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| b["text"].as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    blocks
        .into_iter()
        .filter(|text| !text.starts_with("<system-reminder>"))
        .collect()
}

/// The command's tags as recorded, word for word, and its prompt.
fn tagged(case: &Value, run: &Run) -> String {
    let recorded = case["expected"]["requests"][0]["promptBlocks"]
        .as_array()
        .unwrap();
    let got = prompt_blocks(run);
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0], recorded[0].as_str().unwrap());
    // Nothing offers the command to the Model.
    let mut texts = Vec::new();
    strings(&run.bodies[0], &mut texts);
    assert!(!texts.iter().any(|t| t.contains("- batch:")), "listed");
    got[1].clone()
}

/// AC3: `/batch` alone asks for the missing instruction with examples of its kinds. Facts: an
/// instruction is missing and the user is asked for it; three example instructions after
/// `/batch`, a framework migration (React to Vue), a library replaced by built-in code (lodash)
/// and type annotations added.
#[test]
fn batch_without_an_instruction() {
    let (case, run) = replay("batch-usage");
    let text = tagged(&case, &run);
    for fact in [
        "instruction",
        "Ask the user",
        "React",
        "Vue",
        "lodash",
        "type",
    ] {
        assert!(text.contains(fact), "{fact:?} in {text:?}");
    }
    let examples = text.lines().filter(|l| l.starts_with("  /batch ")).count();
    assert_eq!(examples, 3, "{text}");
}

/// AC3: `/batch <instruction>` in a git repository carries Ryuzi's expansion. Facts: the
/// instruction itself; research and plan first, in plan mode (EnterPlanMode, then ExitPlanMode
/// for approval); a split into 5 to 30 independent units; one Agent call per unit with isolation
/// "worktree" and run_in_background true; each unit's agent opens a pull request
/// (`gh pr create`) and reports `PR: <url>`.
#[test]
fn batch_expands_in_a_repository() {
    let (case, run) = replay("batch-git");
    let text = tagged(&case, &run);
    let recorded = case["expected"]["requests"][0]["promptBlocks"][1]
        .as_str()
        .unwrap();
    for fact in [
        "5",
        "30",
        "EnterPlanMode",
        "isolation: \"worktree\"",
        "gh pr create",
    ] {
        assert!(recorded.contains(fact), "recorded {fact:?}");
    }
    for fact in [
        "\n\nmigrate from react to vue\n\n",
        "EnterPlanMode",
        "ExitPlanMode",
        "Research and plan",
        "5 to 30 units that do not depend on one another",
        "call the Agent tool once for each unit",
        "isolation \"worktree\" and run_in_background true",
        "pull request with `gh pr create`",
        "`PR: <url>`",
    ] {
        assert!(text.contains(fact), "{fact:?} in {text:?}");
    }
    let plan = text.find("EnterPlanMode").unwrap();
    let approval = text.find("ExitPlanMode").unwrap();
    assert!(plan < approval && approval < text.find("isolation \"worktree\"").unwrap());
}

/// AC3: outside a git repository `/batch <instruction>` carries a short refusal. Facts: /batch
/// gives every agent a worktree, none can be made here, the folder is not in a git repository.
#[test]
fn batch_refuses_outside_a_repository() {
    let (case, run) = replay("batch-nogit");
    let text = tagged(&case, &run);
    for fact in [
        "/batch",
        "worktree",
        "none can be made",
        "not in a git repository",
    ] {
        assert!(text.contains(fact), "{fact:?} in {text:?}");
    }
    assert!(!text.contains("EnterPlanMode"), "{text}");
}

/// AC3: the Model's Skill tool refuses batch with the recorded first sentence; the rest is
/// Ryuzi's own. Facts: only the user starts it, by typing /batch; it is not to be carried out
/// another way.
#[test]
fn batch_is_the_users_alone() {
    let (case, run) = replay("batch-skill");
    let records = case["expected"]["records"].as_array().unwrap();
    let recorded = records.iter().find(|r| r["type"] == "user").unwrap();
    let want = recorded["content"][0]["content"].as_str().unwrap();
    let head = &want[..want.find("disable-model-invocation.").unwrap() + 25];
    let got = run.records.iter().find(|r| r["type"] == "user").unwrap();
    let block = &got["message"]["content"][0];
    let text = block["content"].as_str().unwrap();
    assert!(text.starts_with(head), "{text}");
    assert!(text.ends_with("</tool_use_error>"), "{text}");
    assert_eq!(block["is_error"], true);
    for fact in ["/batch", "user"] {
        assert!(text.contains(fact), "{fact:?} in {text}");
    }
    // The record's tool_use_result of a refused Skill call is the Skill tool's, as for any skill
    // (fixtures/extensions/skill-tool-print.json), not this command's.
}
