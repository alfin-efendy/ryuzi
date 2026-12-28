//! Teammate mode and a teammate launched alone in print mode (F12 R62 and R63;
//! fixtures/background/teammate-mode-print.json and teammate-alone-print.json), with the packaged
//! binary against the mock Provider (seam AS3). Each recorded case runs with the recorded options,
//! settings, files and replies, and what its run shares with the recording is compared. The
//! comparator's CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS is RYUZI_EXPERIMENTAL_AGENT_TEAMS (ADR
//! 0004) and its .claude folder .ryuzi (ADR 0005). Prose to the Model is Ryuzi's own (ADR 0025):
//! the facts each check names are compared.

use super::{state_file, trust_record, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
const VARIABLE: &str = "RYUZI_EXPERIMENTAL_AGENT_TEAMS";
/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent.
const CHILD: &str = "You are a sub-agent:";
/// No recorded case waits for a lead, so each ends well within this.
const BOUND: Duration = Duration::from_secs(60);
/// What Ryuzi's identity line ends with once text was added to the system field (ADR 0081).
const APPENDED: &str = "with instructions the user added below.";
/// The comparator's identity line with and without added text.
const RECORDED_APPENDED: &str = "running within the Claude Agent SDK.";

fn mode_recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/teammate-mode-print.json"
    ))
    .unwrap()
}

fn alone_recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/teammate-alone-print.json"
    ))
    .unwrap()
}

fn case(recording: &Value, name: &str) -> Value {
    let cases = recording["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["name"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// The recorded requests of `case`, which may be those of another case of the recording.
fn recorded_requests(recording: &Value, case_: &Value) -> Vec<Value> {
    let expect = &case_["expect"];
    let expect = match expect["sameRequestsAs"].as_str() {
        Some(other) => case(recording, other)["expect"].clone(),
        None => expect.clone(),
    };
    expect["requests"].as_array().cloned().unwrap_or_default()
}

struct Ran {
    code: Option<i32>,
    stderr: String,
    requests: Vec<Value>,
    /// The profile folder of the run.
    profile: String,
    /// The team files the run left, by their paths in the profile.
    files: BTreeMap<String, Value>,
    /// Where the test keeps the folders until it has read them.
    _dirs: FreshDirs,
}

/// A queued reply of the recording as the mock sends it.
fn script(n: usize, reply: &Value) -> String {
    match reply["toolUse"].as_object() {
        Some(call) => tool_use_script(
            &format!("msg_70_{n}"),
            call["id"].as_str().unwrap(),
            call["name"].as_str().unwrap(),
            &call["input"].to_string(),
        ),
        None => text_script(&format!("msg_70_{n}"), reply["text"].as_str().unwrap()),
    }
}

/// Runs `case`, with the replies `scripts` in place of the recorded queue when there are any.
fn run_with(case: &Value, scripts: Option<Vec<String>>) -> Ran {
    let dirs = FreshDirs::new();
    let scripts = scripts.unwrap_or_else(|| {
        let queue = case["queue"]["main"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        queue
            .iter()
            .enumerate()
            .map(|(n, r)| script(n, r))
            .collect()
    });
    let mut mock_args = Vec::new();
    for (n, script) in scripts.iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{n}.sse"));
        fs::write(&file, script).unwrap();
        mock_args.push("--queue-events".to_owned());
        mock_args.push(file.to_string_lossy().into_owned());
    }
    let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &mock_args);
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    fs::write(dirs.workspace.join("note.txt"), "NOTE_CONTENT_70\n").unwrap();
    for (path, text) in case["workspaceFiles"].as_object().into_iter().flatten() {
        let path = dirs.workspace.join(path.replace(".claude/", ".ryuzi/"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text.as_str().unwrap()).unwrap();
    }
    let profile = dirs.dir("config");
    if let Some(settings) = case["userSettings"].as_object() {
        fs::write(profile.join("settings.json"), json!(settings).to_string()).unwrap();
    }
    // A case whose process reads nothing of its inbox starts with what the recording shows it.
    if case["name"] == "a-mailbox" {
        for (path, messages) in case["expect"]["teamFiles"].as_object().unwrap() {
            let path = profile.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, messages.to_string()).unwrap();
        }
    }
    let given: Vec<&str> = case["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let mut argv = vec![
        "-p",
        "Run the team probe.",
        "--output-format",
        "stream-json",
        "--verbose",
        "--model",
        MODEL,
    ];
    if case["argsAreWholeLaunch"] == true {
        argv.clear();
    }
    argv.extend(given);
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", profile)
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    if case["env"]["CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS"] == "1" {
        command.env(VARIABLE, "1");
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    let drain = |mut stream: Box<dyn Read + Send>| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stream.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let out = drain(Box::new(child.stdout.take().unwrap()));
    let err = drain(Box::new(child.stderr.take().unwrap()));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > BOUND {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{}: the run did not end", case["name"]);
        }
        thread::sleep(Duration::from_millis(20));
    };
    let _ = out.join();
    let log = fs::read_to_string(dirs.harness().join("mock.jsonl")).unwrap_or_default();
    let requests = log
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|r| r["type"] == "request" && r["path"] == "/v1/messages")
        .map(|r| serde_json::from_str(r["bodyUtf8"].as_str().unwrap()).unwrap())
        .collect();
    let mut files = BTreeMap::new();
    read_files(&profile.join("teams"), "teams", &mut files);
    Ran {
        code: status.code(),
        stderr: err.join().unwrap(),
        requests,
        profile: profile.display().to_string(),
        files,
        _dirs: dirs,
    }
}

fn run(case: &Value) -> Ran {
    run_with(case, None)
}

fn read_files(folder: &Path, name: &str, files: &mut BTreeMap<String, Value>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = format!("{name}/{}", entry.file_name().to_string_lossy());
        match path.is_dir() {
            true => read_files(&path, &name, files),
            false => {
                let text = fs::read_to_string(&path).unwrap();
                files.insert(name, serde_json::from_str(&text).unwrap_or(json!(text)));
            }
        }
    }
}

/// `files` with each message's ID and time replaced, once checked to have their shapes.
fn masked(mut files: BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    for messages in files.values_mut() {
        for message in messages.as_array_mut().into_iter().flatten() {
            if let Some(id) = message["msg_id"].as_str() {
                if id != "{uuid}" {
                    assert_uuid(id);
                    message["msg_id"] = json!("{uuid}");
                }
            }
            let time = message["timestamp"].as_str().unwrap();
            if time != "{time}" && !time.starts_with("2026-12-23T00:00:00") {
                assert!(time.len() == 24 && time.ends_with('Z'), "{time}");
                message["timestamp"] = json!("{time}");
            }
        }
    }
    files
}

fn assert_uuid(id: &str) {
    let parts: Vec<usize> = id.split('-').map(str::len).collect();
    assert_eq!(parts, [8, 4, 4, 4, 12], "{id}");
}

/// The results the request carries since the last reply, as (call ID, text, error).
fn results(request: &Value) -> Vec<(String, String, bool)> {
    let messages = request["messages"].as_array().unwrap();
    let after = messages
        .iter()
        .rposition(|m| m["role"] == "assistant")
        .map_or(0, |at| at + 1);
    messages[after..]
        .iter()
        .filter_map(|m| m["content"].as_array())
        .flatten()
        .filter(|block| block["type"] == "tool_result")
        .map(|block| {
            let text = match &block["content"] {
                Value::String(text) => text.clone(),
                blocks => blocks[0]["text"].as_str().unwrap_or_default().to_owned(),
            };
            let id = block["tool_use_id"].as_str().unwrap().to_owned();
            (id, text, block["is_error"] == true)
        })
        .collect()
}

fn identity_line(request: &Value) -> &str {
    request["system"][1]["text"].as_str().unwrap()
}

fn main_prompt(request: &Value) -> &str {
    let system = request["system"].as_array().unwrap();
    system.last().unwrap()["text"].as_str().unwrap()
}

/// The team block of the request's system message.
fn team_block(request: &Value) -> Option<String> {
    let messages = request["messages"].as_array().unwrap();
    let system = messages.iter().filter(|m| m["role"] == "system");
    system
        .map(|m| match &m["content"] {
            Value::String(text) => text.clone(),
            blocks => (blocks.as_array().unwrap().iter())
                .filter_map(|block| block["text"].as_str())
                .collect(),
        })
        .find_map(|text| Some(text[text.find("# Team Coordination")?..].to_owned()))
}

fn tool_names(request: &Value) -> Vec<String> {
    let tools = request["tools"].as_array().unwrap();
    tools
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

fn agent_description(request: &Value) -> Option<&str> {
    let tools = request["tools"].as_array().unwrap();
    let agent = tools.iter().find(|t| t["name"] == "Agent")?;
    agent["description"].as_str()
}

/// What the Agent description adds for a teammate: `name` cannot be used by one.
fn says_name_unavailable(request: &Value) -> Option<bool> {
    let description = agent_description(request)?;
    let last = description.lines().last().unwrap_or_default();
    Some(last.contains("`name`") && last.contains("teammate"))
}

/// The facts of a conversation's first request that the recording gives.
fn check_opening(name: &str, ran: &Ran, request: &Value, recorded: &Value) {
    let appended = recorded["identityLine"]
        .as_str()
        .unwrap()
        .ends_with(RECORDED_APPENDED);
    assert_eq!(
        identity_line(request).ends_with(APPENDED),
        appended,
        "{name}: {}",
        identity_line(request)
    );
    let prompt = main_prompt(request);
    let addendum = prompt.find("# Agent Teammate Communication");
    assert_eq!(
        addendum.is_some(),
        recorded["teammateAddendum"] == true,
        "{name}: {prompt}"
    );
    if let Some(at) = addendum {
        // Its facts: one of a team; only SendMessage to a name reaches others; plain text is
        // not seen; the user mostly talks with the lead; tasks and messages coordinate.
        let text = &prompt[at..];
        for fact in [
            "team",
            "SendMessage",
            "`to: \"<name>\"`",
            "team lead",
            "task",
            "message",
        ] {
            assert!(text.contains(fact), "{name}: {fact} in {text}");
        }
    }
    let agent_prompts: Vec<&str> = ["OTHER_MATE_PROMPT_70", "PROBE_MATE_PROMPT_70"]
        .into_iter()
        .filter(|marker| prompt.contains(marker))
        .collect();
    assert_eq!(json!(agent_prompts), recorded["agentPrompt"], "{name}");
    let block = team_block(request);
    let theirs = &recorded["teamBlock"];
    assert_eq!(block.is_some(), !theirs.is_null(), "{name}: {block:?}");
    if let Some(block) = block {
        let member = theirs["name"].as_str().unwrap();
        let config = theirs["teamConfig"]
            .as_str()
            .unwrap()
            .replace("{profile}", &ran.profile);
        for fact in [member, config.as_str(), "team-lead", "agentId"] {
            assert!(block.contains(fact), "{name}: {fact} in {block}");
        }
        assert!(!block.contains("Task list:"), "{name}: {block}");
        let example = block.split("```json\n").nth(1).unwrap();
        let example: Value = serde_json::from_str(example.split("\n```").next().unwrap()).unwrap();
        assert_eq!(example["to"], theirs["example"]["to"], "{name}");
        assert!(example["message"].is_string() && example["summary"].is_string());
    }
}

/// A SendMessage answer or a refusal as it must match the recorded one.
fn check_result(name: &str, call: &str, ours: &str, theirs: &str) {
    if theirs == "tool_reference" {
        return;
    }
    let Ok(theirs) = serde_json::from_str::<Value>(theirs) else {
        if call == "toolu_f70_a" {
            // The named call's sub-agent handed back its reply.
            assert!(ours.contains("ALPHA-ONE"), "{name}: {ours}");
            return;
        }
        let first = theirs.split_inclusive('.').next().unwrap();
        assert!(ours.starts_with(first), "{name} {call}: {ours}");
        return;
    };
    let ours: Value = serde_json::from_str(ours).unwrap_or_else(|_| panic!("{name}: {ours}"));
    assert_eq!(ours["success"], theirs["success"], "{name} {call}: {ours}");
    let (ours_text, theirs_text) = (
        ours["message"].as_str().unwrap(),
        theirs["message"].as_str().unwrap(),
    );
    // The comparator's first sentence, which a program parses.
    let first = theirs_text.split_inclusive('.').next().unwrap();
    assert!(ours_text.starts_with(first), "{name} {call}: {ours_text}");
    assert_eq!(ours["routing"], theirs["routing"], "{name} {call}");
    if theirs["success"] == true {
        assert_uuid(ours["msg_id"].as_str().unwrap());
    }
}

/// Runs the recorded case `name` and compares it with the recording.
fn replay(recording: &Value, name: &str) -> Ran {
    let recorded = case(recording, name);
    let ran = run(&recorded);
    let expect = &recorded["expect"];
    assert_eq!(
        ran.code.map(i64::from),
        expect["exitCode"].as_i64(),
        "{name}: {}",
        ran.stderr
    );
    assert_eq!(ran.stderr, expect["stderr"].as_str().unwrap(), "{name}");
    assert_eq!(
        ran.requests.len() as u64,
        expect["requestCount"].as_u64().unwrap(),
        "{name}"
    );
    let theirs = recorded_requests(recording, &recorded);
    for (request, theirs) in ran.requests.iter().zip(&theirs) {
        if theirs["identityLine"].is_string() {
            check_opening(name, &ran, request, theirs);
        }
        if let Some(said) = theirs["agentSaysNameUnavailable"].as_bool() {
            assert_eq!(says_name_unavailable(request), Some(said), "{name}");
        }
        let ours = results(request);
        for result in theirs["results"].as_array().unwrap() {
            let call = result["tool_use_id"].as_str().unwrap();
            let (_, text, error) = (ours.iter().find(|(id, _, _)| id == call))
                .unwrap_or_else(|| panic!("{name}: no result of {call}"));
            assert_eq!(*error, result["is_error"] == true, "{name} {call}: {text}");
            check_result(name, call, text, result["content"].as_str().unwrap());
        }
    }
    let theirs: BTreeMap<String, Value> = (expect["teamFiles"].as_object().into_iter())
        .flatten()
        .map(|(path, messages)| (path.clone(), messages.clone()))
        .collect();
    assert_eq!(masked(ran.files.clone()), masked(theirs), "{name}");
    ran
}

fn replay_all(recording: &Value, names: &[&str]) {
    for name in names {
        replay(recording, name);
    }
}

/// Every accepted value of the option and of the setting leaves print mode as it is: no team, and
/// a named call is an ordinary sub-agent.
#[test]
fn print_mode_takes_every_teammate_mode_and_setting_and_has_no_team() {
    replay_all(
        &mode_recording(),
        &[
            "s-auto",
            "s-tmux",
            "s-iterm2",
            "s-in-process",
            "s-bogus",
            "o-auto",
            "o-tmux",
            "o-iterm2",
            "o-in-process",
            "c-tmux-in-process",
            "c-in-process-tmux",
            "c-bogus-in-process",
            "o-equals",
        ],
    );
}

#[test]
fn an_invalid_teammate_mode_option_ends_the_launch_before_any_request() {
    replay_all(
        &mode_recording(),
        &[
            "o-bogus",
            "c-in-process-bogus",
            "o-bogus-off",
            "o-empty",
            "o-case",
            "o-bogus-then-auto",
            "o-missing",
        ],
    );
}

#[test]
fn an_identity_adds_the_teammate_section_and_the_team_block() {
    let recording = alone_recording();
    replay_all(
        &recording,
        &[
            "a-all",
            "a-ids",
            "a-bad-values",
            "a-unknown-type",
            "a-twice",
        ],
    );
    let plain = replay(&recording, "a-plain");
    let ran = replay(&recording, "a-all");
    assert_eq!(tool_names(&ran.requests[0]), tool_names(&plain.requests[0]));
}

/// The options are ignored with agent teams off, and alone when they name no identity.
#[test]
fn teammate_options_without_an_identity_or_without_teams_change_nothing() {
    let recording = alone_recording();
    let names = [
        "a-plain",
        "a-plain-off",
        "a-all-off",
        "a-name-only-off",
        "a-color-only",
        "a-type-only",
        "a-key-only",
        "a-empty",
        "a-custom-off",
    ];
    let runs: Vec<Ran> = names.iter().map(|name| replay(&recording, name)).collect();
    for (name, ran) in names.iter().zip(&runs) {
        assert_eq!(
            tool_names(&ran.requests[0]),
            tool_names(&runs[0].requests[0]),
            "{name}"
        );
    }
}

#[test]
fn a_partial_identity_or_no_prompt_ends_the_launch_without_waiting() {
    replay_all(
        &alone_recording(),
        &["a-id-only", "a-name-team", "a-no-prompt"],
    );
}

#[test]
fn the_agent_type_runs_the_main_conversation_as_the_agent_option_does() {
    let recording = alone_recording();
    for (typed, control) in [
        ("a-explore", "a-agent-explore"),
        ("a-custom", "a-agent-custom"),
    ] {
        let typed = replay(&recording, typed);
        let control = replay(&recording, control);
        assert_eq!(
            tool_names(&typed.requests[0]),
            tool_names(&control.requests[0])
        );
    }
    replay(&recording, "a-type-and-agent");
}

/// The refusal comes before the worktree `-w` asks for (chunk-8wnzpmd9.js), so that it leaves none
/// behind: here, outside a repository, it is the refusal that is told.
#[test]
fn a_partial_identity_is_refused_before_a_worktree_is_made() {
    let recording = alone_recording();
    let mut case = case(&recording, "a-id-only");
    let refusal = case["expect"]["stderr"].clone();
    case["args"] = json!(["--agent-id", "alpha@probe-team", "-w", "kept"]);
    let ran = run(&case);
    assert_eq!((ran.code, json!(ran.stderr)), (Some(1), refusal));
}

/// Read from the source and unmeasured (chunk-8wnzpmd9.js): the `agent` setting names the agent
/// of a teammate whose `--agent-type` names none, and gives way to one that does.
#[test]
fn an_unknown_agent_type_leaves_the_agent_setting_in_force() {
    let mut case = case(&alone_recording(), "a-type-and-agent");
    case["userSettings"] = json!({"agent": "probe-mate"});
    for (agent_type, marker) in [
        ("other-mate", "OTHER_MATE_PROMPT_70"),
        ("nobody", "PROBE_MATE_PROMPT_70"),
    ] {
        case["args"] = json!([
            "--agent-id",
            "alpha@probe-team",
            "--agent-name",
            "alpha",
            "--team-name",
            "probe-team",
            "--agent-type",
            agent_type
        ]);
        let ran = run(&case);
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
        let prompt = main_prompt(&ran.requests[0]);
        assert!(prompt.contains(marker), "{agent_type}: {prompt}");
        assert!(prompt.contains("# Agent Teammate Communication"));
    }
}

#[test]
fn a_lone_teammates_messages_go_to_the_inbox_files_of_its_team() {
    replay_all(
        &alone_recording(),
        &["a-send", "a-send-twice", "a-recipients", "a-odd-names"],
    );
}

#[test]
fn without_an_identity_nobody_is_called_team_lead() {
    replay_all(&alone_recording(), &["a-send-plain", "a-send-off"]);
}

/// It starts, answers its one prompt and exits: nothing that waits in its inbox reaches it.
#[test]
fn a_lone_teammate_leaves_its_own_inbox_alone() {
    let ran = replay(&alone_recording(), "a-mailbox");
    let text = ran.requests[0].to_string();
    assert!(!text.contains("FROM_LEAD_70"), "{text}");
}

/// The roster is flat: a named call is refused, and a background sub-agent still starts
/// (a-spawn). Its requests have no order of their own beside the main conversation's, so the
/// replies are matched to their conversations.
#[test]
fn a_lone_teammate_starts_sub_agents_but_no_teammate() {
    let recording = alone_recording();
    let case = case(&recording, "a-spawn");
    let queue = case["queue"]["main"].as_array().unwrap();
    let mut scripts: Vec<String> = (queue.iter().enumerate())
        .filter(|(_, reply)| reply["toolUse"].is_object())
        .map(|(n, reply)| format!("@unless {CHILD}\n\n{}", script(n, reply)))
        .collect();
    scripts.push(format!(
        "@match {CHILD}\n\n{}",
        text_script("msg_70_s", "GAMMA-ONE")
    ));
    scripts.push(format!(
        "@unless {CHILD}\n\n{}",
        text_script("msg_70_d", "MAIN-DONE")
    ));
    scripts.push(format!(
        "@unless {CHILD}\n\n{}",
        text_script("msg_70_e", "NOTED")
    ));
    let ran = run_with(&case, Some(scripts));
    assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
    let theirs = recorded_requests(&recording, &case);
    let result = |call: &str| {
        let found = ran.requests.iter().flat_map(results);
        let found = found.into_iter().find(|(id, _, _)| id == call);
        found.unwrap_or_else(|| panic!("no result of {call}"))
    };
    let (_, refusal, error) = result("toolu_f70_named");
    let recorded = theirs[1]["results"][0]["content"].as_str().unwrap();
    let first = recorded.split_inclusive('.').next().unwrap();
    assert!(error && refusal.starts_with(first), "{refusal}");
    let (_, launched, error) = result("toolu_f70_bg");
    assert!(
        !error && launched.starts_with("Async agent launched successfully."),
        "{launched}"
    );
    let child = (ran.requests.iter())
        .find(|r| main_prompt(r).contains(CHILD))
        .expect("the sub-agent's request");
    // The sub-agent has neither the teammate section nor the team block, and no name to give.
    assert!(!main_prompt(child).contains("# Agent Teammate Communication"));
    assert_eq!(team_block(child), None);
    assert_eq!(says_name_unavailable(child), Some(true));
}

/// What an append option gives a teammate launched alone stands between the instructions of its
/// type and what it is told as a teammate (chunk-apeq4vjx.js, `dKs`, read from source; a-custom
/// has the other two).
#[test]
fn an_appended_text_follows_the_instructions_of_a_teammates_type() {
    let mut case = case(&alone_recording(), "a-custom");
    let args = case["args"].as_array_mut().unwrap();
    args.extend(["--append-system-prompt", "APPENDED_TEXT"].map(Value::from));
    let ran = run(&case);
    assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
    let prompt = main_prompt(&ran.requests[0]);
    let expected = "PROBE_MATE_PROMPT_70\n\nAPPENDED_TEXT\n\n";
    assert!(prompt.starts_with(expected), "{prompt}");
    assert!(
        prompt[expected.len()..]
            .trim_start()
            .starts_with("# Agent Teammate"),
        "{prompt}"
    );
}
