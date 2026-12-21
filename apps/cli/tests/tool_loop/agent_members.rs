//! Agent calls that carry members besides description and prompt, against
//! fixtures/background/subagent-members-print.json: name, team_name, mode and cwd, which the
//! offer does not list, and isolation "remote" change nothing about the run; model and effort
//! launch as the call without them does; isolation "worktree" outside a git repository is
//! refused before anything is counted.
use super::*;
use common::mock::text_script;
use serde_json::Value;

const ARGS: &[&str] = &[
    "-p",
    "Delegate it.",
    "--model",
    MODEL,
    "--output-format",
    "stream-json",
    "--verbose",
];

fn case(name: &str) -> Value {
    let fixture: Value =
        serde_json::from_str(&common::fixture("background/subagent-members-print.json").to_text())
            .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["name"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// `value` with `{ws}` in its strings replaced by the workspace `ws`.
fn placed(value: &Value, ws: &Path) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace("{ws}", &ws.to_string_lossy())),
        Value::Array(items) => items.iter().map(|item| placed(item, ws)).collect(),
        Value::Object(members) => members
            .iter()
            .map(|(key, item)| (key.clone(), placed(item, ws)))
            .collect(),
        other => other.clone(),
    }
}

/// One run of the recorded case `name`: its queue in order, in a trusted workspace that holds
/// sub/note.txt, with Read and the case's own tools allowed.
fn run(name: &str) -> ToolRun {
    run_case(name, &case(name), false)
}

fn run_case(name: &str, case: &Value, repository: bool) -> ToolRun {
    let allowed = match name {
        "cwd-glob" => r#"["Read","Glob"]"#,
        "cwd-bash" => r#"["Read","Bash"]"#,
        _ => r#"["Read"]"#,
    };
    let mut setup = Setup {
        trusted: true,
        files: vec![("ws/sub/note.txt", "NOTE-F12\n")],
        settings: vec![(
            "local",
            format!(r#"{{"permissions":{{"allow":{allowed}}}}}"#),
        )],
        ..Setup::default()
    };
    if repository {
        setup.files.push(("ws/.git/HEAD", "ref: refs/heads/main\n"));
    }
    // A sub-agent launched in the background runs beside the main conversation (ADR 0090):
    // its reply goes to the request that does not hold the main prompt, once the main
    // conversation's Turn has ended, as the recording's came (its notes: entry 2).
    let background = BACKGROUND.contains(&name);
    let prompt = ARGS[1];
    let route = move |n: usize, script: String| match (background, n) {
        (false, _) | (true, 0) => script,
        (true, 2) => format!("@unless {prompt}\n@hold {{gates}}/waiting\n\n{script}"),
        (true, _) => format!("@match {prompt}\n\n{script}"),
    };
    ToolRun::new(ARGS, &setup, |ws| {
        let queue = case["queue"].as_array().unwrap();
        let script = |(n, reply): (usize, &Value)| match reply.get("queuedToolUse") {
            Some(call) => tool_use_script(
                &format!("msg_f12_{n}"),
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &placed(&call["input"], ws).to_string(),
            ),
            None => text_script(&format!("msg_f12_{n}"), reply["text"].as_str().unwrap()),
        };
        let scripts = queue.iter().enumerate().map(script);
        scripts.enumerate().map(|(n, s)| route(n, s)).collect()
    })
}

/// The cases whose call launches its sub-agent in the background.
const BACKGROUND: [&str; 2] = ["model-effort", "name-bg"];

/// The index of the main conversation's request `n`, counted from 0: a background sub-agent's
/// requests arrive beside them.
fn main_request(run: &ToolRun, n: usize) -> usize {
    let main = |at: &usize| run.requests[*at]["bodyUtf8"].str().contains(ARGS[1]);
    (0..run.requests.len()).filter(main).nth(n).unwrap()
}

fn body(run: &ToolRun, index: usize) -> Value {
    serde_json::from_str(run.requests[index]["bodyUtf8"].str()).unwrap()
}

/// `value` with the run's root in every spelling replaced by `<run>`, a sub-agent's ID by
/// `<agentId>` and a duration by `<ms>`, without the metadata a run names itself by.
fn masked(run: &ToolRun, value: &Value) -> Value {
    let root = run.dirs.harness().to_string_lossy().into_owned();
    let mut text = value.to_string();
    for form in [root.replace('\\', "\\\\"), root.replace('\\', "/")] {
        text = text.replace(&form, "<run>");
    }
    let mut value: Value = serde_json::from_str(&text).unwrap();
    if let Some(members) = value.as_object_mut() {
        members.remove("metadata");
    }
    let text = value.to_string();
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("agentId: a") {
        out.push_str(&rest[..at]);
        out.push_str("agentId: <agentId>");
        rest = &rest[at + "agentId: a".len() + 16..];
    }
    out.push_str(rest);
    let mut text = String::new();
    let mut rest = out.as_str();
    while let Some(at) = rest.find("duration_ms: ") {
        text.push_str(&rest[..at]);
        text.push_str("duration_ms: <ms>");
        rest = rest[at + "duration_ms: ".len()..].trim_start_matches(|c: char| c.is_ascii_digit());
    }
    text.push_str(rest);
    serde_json::from_str(&text).unwrap()
}

/// The stream-json records of a run that succeeded.
fn records(run: &ToolRun) -> Vec<Value> {
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let lines = run.stdout().lines();
    lines
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Each record's type and subtype, as the fixture lists them.
fn kinds(records: &[Value]) -> Vec<String> {
    let kind = |record: &Value| {
        let mut kind = record["type"].as_str().unwrap().to_owned();
        if let Some(subtype) = record["subtype"].as_str() {
            kind = format!("{kind}/{subtype}");
        }
        if record["parent_tool_use_id"].is_string() {
            kind.push_str(" (sub-agent)");
        }
        kind
    };
    records.iter().map(kind).collect()
}

/// The record kinds case `case` recorded.
fn recorded_kinds(case: &Value) -> Vec<String> {
    let kinds = case["expect"]["stdoutRecords"].as_array().unwrap();
    kinds
        .iter()
        .map(|kind| kind.as_str().unwrap().to_owned())
        .collect()
}

/// The subagent_stats of the run's last result record.
fn stats(records: &[Value]) -> Value {
    let result = records
        .iter()
        .rev()
        .find(|record| record["type"] == "result");
    result.unwrap()["subagent_stats"].clone()
}

/// The recorded subagent_stats of case `case`'s last result record.
fn recorded_stats(case: &Value) -> Value {
    let picked = case["expect"]["stdoutPicked"].as_array().unwrap();
    let result = picked
        .iter()
        .rev()
        .find(|record| record["type"] == "result");
    result.unwrap()["subagent_stats"].clone()
}

/// The task_started record's members that the fixture keeps.
fn started(records: &[Value]) -> Value {
    let record = records
        .iter()
        .find(|record| record["subtype"] == "task_started")
        .expect("a task_started record");
    let mut kept = record.clone();
    let members = kept.as_object_mut().unwrap();
    for id in ["uuid", "session_id", "written_at", "run_id", "task_id"] {
        members.remove(id);
    }
    kept
}

/// The text of the first tool result of request `index`'s last message.
fn result_text(run: &ToolRun, index: usize) -> (String, bool) {
    let result = &run.tool_results(index)[0];
    let content = &result["content"];
    let text = match content {
        Json::Array(blocks) => blocks[0]["text"].str().to_owned(),
        other => other.str().to_owned(),
    };
    (text, result.get("is_error").is_some_and(Json::bool))
}

/// The recorded run of a member the offer does not list, or of isolation "remote", with
/// run_in_background false: the same requests, result and records as the call without it
/// (fixtures/background/subagent-members-print.json, `plain`). Only the call's own input, as
/// the follow-up sends it back, names the member.
fn runs_as_plain(name: &str, member: &str) {
    let case = case(name);
    let plain = run("plain");
    let given = run(name);
    let expect = &case["expect"];
    assert_eq!(given.requests.len(), expect["providerRequests"]);
    assert_eq!(plain.requests.len(), given.requests.len());
    let input = given.echoed_input(2);
    let sent = placed(
        &case["queue"][0]["queuedToolUse"]["input"],
        &given.dirs.workspace,
    );
    assert_eq!(input.to_text(), sent.to_string());
    assert!(sent.get(member).is_some());
    // The sub-agent's request equals the plain call's.
    assert_eq!(
        masked(&given, &body(&given, 1)),
        masked(&plain, &body(&plain, 1))
    );
    // So does the follow-up, but for the call's input.
    let mut follow_up = masked(&given, &body(&given, 2));
    follow_up["messages"][2]["content"][0]["input"]
        .as_object_mut()
        .unwrap()
        .remove(member);
    assert_eq!(follow_up, masked(&plain, &body(&plain, 2)));
    let (text, error) = result_text(&given, 2);
    assert!(!error);
    assert!(text.starts_with("[Subagent hand-back]"), "{text}");
    assert!(text.contains("\n  DONE-F12\nagentId: a"), "{text}");
    assert!(
        text.ends_with("tool_uses: 0\nduration_ms: ")
            || text.contains("<usage>subagent_tokens: 17\ntool_uses: 0\nduration_ms: ")
    );
    let (given, plain) = (records(&given), records(&plain));
    assert_eq!(kinds(&given), kinds(&plain));
    assert_eq!(kinds(&given), recorded_kinds(&case));
    assert_eq!(started(&given), started(&plain));
    let picked = &expect["stdoutPicked"][0];
    assert_eq!(started(&given), *picked);
    assert_eq!(stats(&given), recorded_stats(&case));
}

#[test]
fn a_name_changes_nothing() {
    runs_as_plain("name", "name");
}

#[test]
fn a_team_name_changes_nothing() {
    runs_as_plain("team", "team_name");
}

#[test]
fn a_mode_changes_nothing() {
    runs_as_plain("mode", "mode");
}

#[test]
fn a_cwd_changes_nothing() {
    runs_as_plain("cwd", "cwd");
}

#[test]
fn remote_isolation_without_a_repository_runs_here() {
    runs_as_plain("remote", "isolation");
}

/// The sub-agent of a call with cwd works in the workspace, not in the folder cwd names: its
/// request names the workspace (`cwd` there), a Glob without a path lists from the workspace
/// and the shell starts there.
#[test]
fn a_cwd_leaves_the_sub_agent_in_the_workspace() {
    let given = run("cwd");
    let child = body(&given, 1);
    let ws = given.dirs.workspace.to_string_lossy().into_owned();
    let environment = child["messages"][1]["content"][0]["text"].as_str().unwrap();
    assert!(environment.contains(&ws), "{environment}");
    assert!(
        !environment.contains(&format!("{ws}\\sub")),
        "{environment}"
    );

    let recorded_glob = case("cwd-glob");
    let glob = run("cwd-glob");
    assert_eq!(
        glob.requests.len(),
        recorded_glob["expect"]["providerRequests"]
    );
    let recorded = &recorded_glob["expect"]["requests"][2]["toolResults"][0];
    let (text, error) = result_text(&glob, 2);
    assert!(!error);
    assert_eq!(text, recorded["text"].as_str().unwrap());

    let recorded_bash = case("cwd-bash");
    let bash = run("cwd-bash");
    assert_eq!(
        bash.requests.len(),
        recorded_bash["expect"]["providerRequests"]
    );
    let recorded = &recorded_bash["expect"]["requests"][2]["toolResults"][0];
    assert_eq!(recorded["text"], "{wsPosix}");
    let ws = bash.dirs.workspace.to_string_lossy().into_owned();
    let posix = format!("/{}{}", ws[..1].to_lowercase(), ws[2..].replace('\\', "/"));
    let (text, error) = result_text(&bash, 2);
    assert!(!error);
    assert_eq!(text, posix);
}

/// model and effort, which the offer lists, launch the sub-agent in the background as the call
/// without them does.
#[test]
fn model_and_effort_launch() {
    for name in ["model-effort", "name-bg"] {
        let case = case(name);
        let given = run(name);
        let expect = &case["expect"];
        assert_eq!(given.requests.len(), expect["providerRequests"], "{name}");
        let (text, error) = result_text(&given, main_request(&given, 1));
        assert!(!error, "{name}: {text}");
        let first = text.lines().next().unwrap();
        assert_eq!(
            first,
            expect["requests"][1]["toolResults"][0]["launch"]["firstLine"]
        );
        let records = records(&given);
        // The sub-agent's forwarded reply (f01/R27) is not this ticket's: a background
        // sub-agent's records are compared without it.
        let mut recorded = recorded_kinds(&case);
        recorded.retain(|kind| !kind.ends_with(" (sub-agent)"));
        assert_eq!(kinds(&records), recorded, "{name}");
        let mut picked = expect["stdoutPicked"][0].clone();
        picked["is_backgrounded"] = json!(true);
        assert_eq!(started(&records), picked, "{name}");
        assert_eq!(stats(&records), recorded_stats(&case), "{name}");
    }
}

/// isolation "worktree" outside a git repository: the call is refused as an error, the
/// sub-agent is neither started nor counted, and the next request follows at once. The text is
/// Ryuzi's own (ADR 0025); it carries the recording's facts: no worktree, because the folder is
/// in no git repository.
#[test]
fn worktree_isolation_outside_a_repository_is_refused() {
    let case = case("listed");
    let given = run("listed");
    let expect = &case["expect"];
    assert_eq!(given.requests.len(), expect["providerRequests"]);
    let recorded = &expect["requests"][1]["toolResults"][0];
    assert_eq!(recorded["is_error"], true);
    let (text, error) = result_text(&given, 1);
    assert!(error, "{text}");
    assert!(!text.starts_with("<tool_use_error>"), "{text}");
    assert!(text.contains("worktree"), "{text}");
    assert!(text.contains("not in a git repository"), "{text}");
    let records = records(&given);
    assert_eq!(kinds(&records), recorded_kinds(&case));
    assert_eq!(stats(&records), recorded_stats(&case));
}

fn refuses_isolation_in_repository(isolation: &str) {
    let mut listed = case("listed");
    listed["queue"][0]["queuedToolUse"]["input"]["isolation"] = json!(isolation);
    let given = run_case("listed", &listed, true);
    assert_eq!(given.requests.len(), 2);
    let (text, error) = result_text(&given, 1);
    assert!(error, "{text}");
    assert!(text.contains("cannot create a worktree"), "{text}");
    assert!(text.contains("without isolation"), "{text}");
    let records = records(&given);
    assert_eq!(kinds(&records), recorded_kinds(&listed));
    assert_eq!(stats(&records), recorded_stats(&listed));
}

#[test]
fn worktree_isolation_in_repository_is_refused() {
    refuses_isolation_in_repository("worktree");
}

#[test]
fn remote_isolation_in_repository_is_refused() {
    refuses_isolation_in_repository("remote");
}
