//! Delegation in fixtures/background/subagent-{offer,run,custom,tools}-print.json, within the
//! Agent call and in the background. The stream-json records of a background sub-agent are
//! tests/print/agents.rs's.
use super::*;
use common::mock::text_script;
use serde_json::Value;

const ARGS: &[&str] = &[
    "-p",
    "Run the sub-agent.",
    "--model",
    MODEL,
    "--output-format",
    "json",
];
const LIST: &str = "Agent types the Agent tool can start:\n- Explore:";

/// The deferred tools a sub-agent is told of: the main conversation's without Monitor, which is
/// the main conversation's alone. EnterWorktree and ExitWorktree are among them
/// (fixtures/background/subagent-worktree-print.json, child-enter).
fn child_announcement() -> String {
    common::ANNOUNCEMENT.replace("Monitor\n", "")
}

fn fixture(name: &str) -> Value {
    serde_json::from_str(
        &common::fixture(&format!("background/subagent-{name}-print.json")).to_text(),
    )
    .unwrap()
}

fn body(run: &ToolRun, n: usize) -> Value {
    serde_json::from_str(run.requests[n]["bodyUtf8"].str()).unwrap()
}

/// An Agent input that waits for its sub-agent.
fn input() -> Value {
    json!({"description":"Say SUB_ALPHA","prompt":"Say the word SUB_ALPHA.","run_in_background":false})
}

/// An Agent input without the run_in_background member, which launches its sub-agent in the
/// background (fixtures/background/subagent-run-print.json, run-1).
fn unset() -> Value {
    json!({"description":"Say SUB_ALPHA","prompt":"Say the word SUB_ALPHA."})
}

fn delegate(input: Value) -> String {
    tool_use_script("msg_delegate", "toolu_sa_pr_1", "Agent", &input.to_string())
}

/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent of the built-in
/// type.
const CHILD: &str = "You are a sub-agent:";
/// What only the main conversation's requests hold: the run's prompt.
const MAIN: &str = "Run the sub-agent.";
/// The prompt of [`unset`] and [`input`].
const ALPHA: &str = "Say the word SUB_ALPHA.";
/// `script` for a request of the main conversation (tools/mock-provider/README.md, `@match`).
fn main_reply(script: String) -> String {
    format!("@match {MAIN}\n\n{script}")
}

/// The sub-agent's request for `prompt`, held at `gate` until its replay reaches that state.
fn child_reply(prompt: &str, gate: &str, script: String) -> String {
    format!("@unless {MAIN}\n@match {prompt}\n@hold {{gates}}/{gate}\n\n{script}")
}

/// The index of request `n` of the main conversation, or with `child` of the sub-agents: the
/// order in which a sub-agent's request and the main conversation's arrive is not fixed.
fn nth(run: &ToolRun, child: bool, n: usize) -> usize {
    let of = |at: &usize| !run.requests[*at]["bodyUtf8"].str().contains(MAIN) == child;
    (0..run.requests.len()).filter(of).nth(n).unwrap()
}

/// The tool_result blocks of the last user message of request `index` that has any: the notice
/// of a sub-agent's end can follow them as a message of its own.
fn call_results(run: &ToolRun, index: usize) -> Vec<Value> {
    let body = body(run, index);
    let carries = |message: &&Value| {
        let blocks = message["content"].as_array();
        message["role"] == "user"
            && blocks.is_some_and(|blocks| blocks.iter().any(|b| b["type"] == "tool_result"))
    };
    let messages = body["messages"].as_array().unwrap();
    let message = messages.iter().rev().find(carries).expect("tool results");
    let blocks = message["content"].as_array().unwrap().iter();
    blocks
        .filter(|b| b["type"] == "tool_result")
        .cloned()
        .collect()
}

/// An Agent input that launches the sub-agent saying BETA in the background.
fn beta() -> Value {
    json!({"description":"Say BETA","prompt":"Say the word BETA."})
}

fn check_output(run: &ToolRun, expected: &Value) {
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    for (key, value) in expected.as_object().unwrap() {
        assert_eq!(&output[key], value, "{key}");
    }
}

#[test]
fn offer() {
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![text_script("msg_ok", "OK.")]
    });
    let request = body(&run, 0);
    let first = &request["tools"][0];
    assert_eq!(first["name"], "Agent");
    let description = first["description"].as_str().unwrap();
    assert!(description.starts_with("Starts a sub-agent:"));
    // The foreground call waits. Background launches return immediately, the
    // answer arrives by notification and may reach this very Turn (in-turn-tool).
    for fact in [
        "run_in_background false the call waits",
        "call returns at once",
        "notification",
        "same permission rules",
    ] {
        assert!(description.contains(fact), "{description}");
    }
    assert!(!description.contains("after your turn"));
    assert!(!description.contains("The call returns when the sub-agent has finished."));
    let schema = &first["input_schema"];
    assert_eq!(schema["type"], "object");
    let properties = schema["properties"].as_object().unwrap();
    let expected = &fixture("offer")["expected"];
    let recorded = &expected["toolDefinitions"]["Agent"]["input_schema"];
    let recorded_properties = recorded["properties"].as_object().unwrap();
    assert_eq!(
        properties.keys().collect::<Vec<_>>(),
        recorded_properties.keys().collect::<Vec<_>>()
    );
    // Types and enums as recorded; the descriptions are Ryuzi's own (ADR 0025, ADR 0079).
    for (key, field) in properties {
        let mut shape = field.clone();
        assert!(shape
            .as_object_mut()
            .unwrap()
            .remove("description")
            .is_some_and(|d| d.is_string()));
        let mut recorded = recorded_properties[key].clone();
        recorded.as_object_mut().unwrap().remove("descriptionChars");
        assert_eq!(shape, recorded, "{key}");
    }
    assert_eq!(
        properties["run_in_background"]["description"],
        "false: the call waits for the sub-agent, and its result holds the answer. true or left \
         out: the call returns at once, and a notification brings the answer later"
    );
    assert_eq!(schema["required"], recorded["required"]);
    assert_eq!(schema["required"], json!(["description", "prompt"]));
    assert_eq!(schema["additionalProperties"], false);
    check_output(&run, &expected["stdoutJson"]);
}

#[test]
fn restricted_offer_omits_listing() {
    for tools in ["Read", "Read,Agent"] {
        let run = ToolRun::new(
            &["-p", "Go", "--disallowedTools", tools],
            &files(&[PROBE]),
            |_| vec![],
        );
        let offered = tools == "Read";
        assert_eq!(run.offered()[0].iter().any(|t| t == "Agent"), offered);
        assert_eq!(
            run.requests[0]["bodyUtf8"]
                .str()
                .contains("PROBE_AGENT_DESC"),
            offered
        );
        assert_eq!(
            run.requests[0]["bodyUtf8"]
                .str()
                .contains("Agent types the Agent tool"),
            offered
        );
    }
}

#[test]
fn run_2() {
    let fixture = fixture("run");
    let case = &fixture["cases"][1];
    let call = &case["queue"][0]["queuedToolUse"];
    let run = ToolRun::new(
        ARGS,
        &Setup {
            trusted: true,
            ..Setup::default()
        },
        |_| {
            vec![
                delegate(call["input"].clone()),
                text_script("msg_sub", "SUB_ALPHA done"),
                text_script("msg_main", "MAIN_DONE"),
            ]
        },
    );
    assert_eq!(run.requests.len(), 3);
    let [first, child, last] = [0, 1, 2].map(|i| body(&run, i));
    for request in [&first, &child, &last] {
        assert_eq!(request["model"], MODEL);
        assert_eq!(request["stream"], true);
        assert_eq!(request["system"].as_array().unwrap().len(), 3);
        assert_eq!(request["system"][1], first["system"][1]);
        assert_eq!(request["messages"][0]["role"], "user");
        assert_eq!(
            request["messages"][0]["content"].as_array().unwrap().len(),
            2
        );
        assert_eq!(
            request["messages"][0]["content"][0],
            first["messages"][0]["content"][0]
        );
        assert_eq!(request["messages"][1]["role"], "system");
    }
    assert_eq!(run.offered()[0], OFFERED);
    // As recorded (subagent-run-print.json, run-2, request 2): Agent too, below the spawn depth
    // limit (f12-background-and-delegated-work/02); no Workflow (43).
    assert_eq!(run.offered()[1], SUBAGENT_OFFERED);
    assert_eq!(first["tools"], last["tools"]);
    assert_eq!(first["system"], last["system"]);
    assert!(child["system"][2]["text"]
        .as_str()
        .unwrap()
        .starts_with("You are a sub-agent:"));
    assert_eq!(first["messages"].as_array().unwrap().len(), 2);
    assert_eq!(child["messages"].as_array().unwrap().len(), 2);
    assert_eq!(first["messages"][0]["content"][1]["text"], ARGS[1]);
    assert_eq!(
        child["messages"][0]["content"][1]["text"],
        call["input"]["prompt"]
    );
    let env = &first["messages"][1]["content"][0]["text"];
    assert!(env.as_str().unwrap().contains(LIST));
    let child_env = child["messages"][1]["content"][0]["text"].as_str().unwrap();
    assert!(child_env.contains(&child_announcement()));
    assert!(!child_env.contains(LIST));
    let m = &last["messages"];
    assert_eq!(m.as_array().unwrap().len(), 4);
    assert_eq!(m[0], first["messages"][0]);
    assert_eq!(&m[1]["content"], env);
    assert_eq!(m[2]["role"], "assistant");
    assert_eq!(m[2]["content"][0]["input"], call["input"]);
    assert_eq!(m[3]["role"], "user");
    let result = &m[3]["content"][0];
    assert_eq!(result["tool_use_id"], call["id"]);
    assert_eq!(result["type"], "tool_result");
    assert!(result.get("is_error").is_none());
    let lines = result["content"]
        .as_str()
        .unwrap()
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 6);
    assert_eq!(lines[0],"[Subagent hand-back] The sub-agent has finished. Its final message follows, indented. The user has not seen it.");
    assert_eq!(lines[1], "  SUB_ALPHA done");
    // Fact beside the ID: SendMessage with it continues the sub-agent (agent-resume-print.json,
    // p-fg; the comparator's result of the Agent call).
    let (id, again) = lines[2].split_once(' ').unwrap().1.split_once(' ').unwrap();
    assert!(again.contains("SendMessage"), "{again}");
    let id = id.strip_prefix('a').unwrap();
    assert_eq!(id.len(), 16);
    assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(lines[3], "<usage>subagent_tokens: 17");
    assert_eq!(lines[4], "tool_uses: 0");
    lines[5]
        .strip_prefix("duration_ms: ")
        .unwrap()
        .strip_suffix("</usage>")
        .unwrap()
        .parse::<u64>()
        .unwrap();
    check_output(&run, &case["expect"]["stdoutJson"]);
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    assert_eq!(output["usage"]["input_tokens"], 36);
    assert_eq!(output["usage"]["output_tokens"], 15);
}

fn delegated_tool(setup: &Setup, name: &str, args: Value) -> ToolRun {
    ToolRun::new(ARGS, setup, |_| {
        vec![
            delegate(input()),
            tool_use_script("msg_tool", "child_call", name, &args.to_string()),
            text_script("msg_child", "answer\nline two"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    })
}

#[test]
fn read() {
    let run = delegated_tool(
        &Setup {
            files: vec![("ws/file.txt", "hidden data")],
            ..Setup::default()
        },
        "Read",
        json!({"file_path":"file.txt"}),
    );
    assert_eq!(run.requests.len(), 4);
    assert!(run.tool_results(2)[0]["content"]
        .str()
        .contains("hidden data"));
    let hand = run.tool_results(3);
    let text = hand[0]["content"].str();
    assert!(text.contains("\n  answer\n  line two\n"));
    // fixtures/background/subagent-bash-120x40.json counts the final reply only.
    assert!(text.contains("subagent_tokens: 17\ntool_uses: 1\n"));
    assert!(!run.requests[3]["bodyUtf8"].str().contains("hidden data"));
    assert_eq!(
        run.result()["subagent_stats"]["requested"]["foreground"].to_text(),
        "1"
    );
}

fn bash(allow: bool) {
    let mut setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    if allow {
        setup.settings.push((
            "local",
            json!({"permissions":{"allow":["Bash(mkdir *)"]}}).to_string(),
        ));
    }
    let args = json!({"command":"mkdir probe-dir-4","description":"Create probe-dir-4"});
    let run = delegated_tool(&setup, "Bash", args.clone());
    assert_eq!(run.requests.len(), 4);
    assert_eq!(run.dirs.workspace.join("probe-dir-4").is_dir(), allow);
    if allow {
        check_output(&run, &json!({"permission_denials":[]}));
    } else {
        let direct = ToolRun::new(ARGS, &setup, |_| {
            vec![tool_use_script(
                "msg_tool",
                "child_call",
                "Bash",
                &args.to_string(),
            )]
        });
        let text = |r: &ToolRun, i| {
            r.tool_results(i)[0]["content"]
                .str()
                .replace(&r.dirs.workspace.to_string_lossy().to_string(), "{ws}")
        };
        assert_eq!(text(&direct, 1), text(&run, 2));
        assert!(run.tool_results(2)[0]["is_error"].bool());
        check_output(
            &run,
            &json!({"permission_denials":[{"tool_name":"Bash","tool_use_id":"child_call","tool_input":args}]}),
        );
    }
}

#[test]
fn bash_denied() {
    bash(false)
}

#[test]
fn bash_allowed() {
    bash(true)
}

#[test]
fn deny_agent() {
    let run = ToolRun::new(
        &["-p", "Go", "--disallowedTools", "Agent"],
        &Setup::default(),
        |_| vec![delegate(input())],
    );
    assert_eq!(run.requests.len(), 2);
    assert!(!run.offered()[0].iter().any(|name| name == "Agent"));
    assert!(!run.requests[0]["bodyUtf8"]
        .str()
        .contains("Agent types the Agent tool"));
    assert!(run.tool_results(1)[0]["content"]
        .str()
        .contains("Agent is disabled for this session"));
}

/// A sub-agent at the spawn depth limit is not offered Agent, and its call of it is refused as a
/// tool not available here (subagent-limits-print.json, depth-fg).
#[test]
fn forged_agent() {
    let setup = Setup {
        env: vec![("RYUZI_MAX_SUBAGENT_SPAWN_DEPTH", "1".into())],
        ..Setup::default()
    };
    let run = delegated_tool(&setup, "Agent", input());
    assert_eq!(run.requests.len(), 4);
    assert_eq!(run.offered()[1], SUBAGENT_OFFERED[1..]);
    assert_eq!(
        run.tool_results(2)[0]["content"].str(),
        not_offered("Agent")
    );
}

fn refusal(key: &str, value: Value, message: &str) {
    let mut args = input();
    args[key] = value;
    let run = ToolRun::new(ARGS, &Setup::default(), |_| vec![delegate(args.clone())]);
    assert_eq!(run.requests.len(), 2);
    let result = &run.tool_results(1)[0];
    assert!(result["is_error"].bool());
    assert_eq!(result["content"].str(), message);
}

#[test]
fn unknown_type() {
    refusal(
        "subagent_type",
        json!("other"),
        "Agent type 'other' not found. Available agents: Explore, general-purpose, Plan, statusline-setup",
    )
}

/// run_in_background is a boolean: the string "true" is an input error, and nothing is launched.
#[test]
fn run_in_background_as_a_string_is_an_input_error() {
    refusal(
        "run_in_background",
        json!("true"),
        "<tool_use_error>InputValidationError: Agent failed due to missing or invalid \
         input</tool_use_error>",
    )
}

/// What a background sub-agent's notification says before its task, and of the sub-agent after
/// its summary: Ryuzi's own words (ADR 0025). Facts of the second: a message resumes the
/// sub-agent, the same task then notifies again, and the user has not seen what it wrote.
const NOTICE: &str = "A background sub-agent ended. Ryuzi sent this notice on its own: no user wrote it, and it neither answers a question nor approves anything.";
const NOTE: &str = "A message sent to it with SendMessage resumes it: the same task ID then notifies again when it ends. The user has not seen what it wrote.";
/// A run whose main conversation launches one sub-agent with `input`, ends its Turn with
/// MAIN_DONE and answers the notification with NOTIFIED; `child` are the sub-agent's replies,
/// the first after the launching Turn has ended.
fn launched(argv: &[&str], setup: &Setup, input: Value, child: &[String]) -> ToolRun {
    ToolRun::new(argv, setup, |_| {
        let mut scripts = vec![
            delegate(input.clone()),
            main_reply(text_script("msg_main", "MAIN_DONE")),
        ];
        for reply in child {
            scripts.push(format!(
                "@unless {MAIN}\n@hold {{gates}}/waiting\n\n{reply}"
            ));
        }
        scripts.push(main_reply(text_script("msg_note", "NOTIFIED")));
        scripts
    })
}

/// The sub-agent's ID and its output file, as the launch's result names them: result `at` of
/// request `index`, whose five lines are the comparator's opening and key lines with Ryuzi's
/// guidance.
fn launch(run: &ToolRun, index: usize, at: usize) -> (String, String) {
    let result = &call_results(run, index)[at];
    assert!(result.get("is_error").is_none(), "{result:?}");
    let lines: Vec<&str> = result["content"].as_str().unwrap().lines().collect();
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(lines[0], "Async agent launched successfully.");
    let id = lines[1].strip_prefix("agentId: a").unwrap();
    assert_eq!(id.len(), 16);
    assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
    // A notification reports the result. Continue without waiting, guessing or
    // repeating the work. Neither the task id nor its empty file is for the user.
    // SendMessage continues it, while it works and later.
    for fact in [
        "notification",
        "Go on",
        "guess",
        "a second time",
        "SendMessage",
    ] {
        assert!(lines[2].contains(fact), "{}", lines[2]);
    }
    assert!(!lines[2].contains("after this turn"));
    let file = lines[3].strip_prefix("output_file: ").unwrap();
    assert!(
        Path::new(file).starts_with(run.dirs.dir("temp").join("ryuzi")),
        "{file}"
    );
    assert!(
        Path::new(file).ends_with(format!("tasks/a{id}.output")),
        "{file}"
    );
    assert!(lines[4].contains("empty") && lines[4].contains("neither it nor the ID"));
    (format!("a{id}"), file.to_owned())
}

/// The notification that is the prompt of request `index`, for the sub-agent `launch` names,
/// launched by `call` with `description`: `end` is a completed sub-agent's final message and the
/// number of its tool uses, or the reason one failed for. Each is told as Ryuzi words it.
fn assert_notified(
    run: &ToolRun,
    index: usize,
    (id, file): &(String, String),
    (call, description): (&str, &str),
    end: Result<(&str, usize), &str>,
) {
    let prompt = last_prompt(run, index);
    let told = match end {
        Ok((result, tool_uses)) => {
            let timed = prompt.split("<duration_ms>").nth(1).unwrap_or_default();
            let duration = timed.split('<').next().unwrap();
            duration.parse::<u64>().expect("a duration");
            format!(
                "<status>completed</status>\n<summary>Agent \"{description}\" finished</summary>\n\
                 <note>{NOTE}</note>\n<result>{result}</result>\n<usage><subagent_tokens>17\
                 </subagent_tokens><tool_uses>{tool_uses}</tool_uses><duration_ms>{duration}\
                 </duration_ms></usage>"
            )
        }
        Err(reason) => format!(
            "<status>failed</status>\n<summary>Agent \"{description}\" failed: {reason}</summary>\n\
             <note>{NOTE}</note>"
        ),
    };
    assert_eq!(
        prompt,
        format!(
            "<system-reminder>\n{NOTICE}\n\n<task-notification>\n<task-id>{id}</task-id>\n\
             <tool-use-id>{call}</tool-use-id>\n<output-file>{file}</output-file>\n{told}\n\
             </task-notification>\n</system-reminder>"
        )
    );
}

/// The reason the failed sub-agent's notification in request `index` gives.
fn failure_reason(run: &ToolRun, index: usize) -> String {
    let prompt = last_prompt(run, index);
    let (_, rest) = prompt.split_once(" failed: ").expect("a failure");
    rest.split("</summary>").next().unwrap().to_owned()
}

/// fixtures/background/subagent-run-print.json, run-1: without the run_in_background member the
/// sub-agent is launched in the background. The call answers at once with the launch, the
/// sub-agent runs beside the Turn, and its notification, once the Turn has ended, is the prompt
/// of a Turn of its own, whose result the run prints. The recording's replies go where the
/// recording's mock gave them: SUB_ALPHA done to the main conversation, MAIN_DONE to the
/// sub-agent.
#[test]
fn run_1() {
    let fixture = fixture("run");
    let case = &fixture["cases"][0];
    let expect = &case["expect"];
    let call = &case["queue"][0]["queuedToolUse"];
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let run = ToolRun::new(ARGS, &setup, |_| {
        let replies = case["queue"].as_array().unwrap();
        let text = |n: usize| {
            text_script(
                &format!("msg_run_1_{n}"),
                replies[n]["text"].as_str().unwrap(),
            )
        };
        vec![
            delegate(call["input"].clone()),
            main_reply(text(1)),
            child_reply(ALPHA, "waiting", text(2)),
            main_reply(text(3)),
        ]
    });
    assert_eq!(run.requests.len(), expect["providerRequests"]);
    let at = [nth(&run, false, 0), nth(&run, false, 1), nth(&run, true, 0)];
    let [first, second, child] = at.map(|i| body(&run, i));
    let last = body(&run, 3);
    let launch = launch(&run, at[1], 0);
    assert_eq!(first["messages"].as_array().unwrap().len(), 2);
    let sent = second["messages"].as_array().unwrap();
    assert_eq!(sent.len(), 4);
    assert_eq!(sent[2]["content"][0]["input"], call["input"]);
    assert_eq!(sent[3]["content"][0]["tool_use_id"], call["id"]);

    assert!(child["system"][2]["text"]
        .as_str()
        .unwrap()
        .starts_with("You are a sub-agent:"));
    // As recorded (run-1, request 3): Agent too (f12-background-and-delegated-work/02), and no
    // ListAgents in the background.
    let background: Vec<&str> = (SUBAGENT_OFFERED.iter().copied())
        .filter(|tool| *tool != "ListAgents")
        .collect();
    assert_eq!(run.offered()[at[2]], background);
    assert_eq!(child["messages"].as_array().unwrap().len(), 2);
    assert_eq!(
        child["messages"][0]["content"][1]["text"],
        call["input"]["prompt"]
    );
    // A background sub-agent has no Cron tools (subagent-worktree-print.json, bg-noop).
    let announced = child_announcement().replace("CronCreate\nCronDelete\nCronList\n", "");
    assert!(environment(&child).contains(&announced));

    let told = &expect["requests"][3]["messages"][5]["blocks"][0];
    let messages = last["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 6);
    assert_eq!(first["tools"], last["tools"]);
    assert_eq!(messages[2], sent[2]);
    assert_eq!(messages[4]["role"], "assistant");
    assert_eq!(messages[4]["content"][0]["text"], "SUB_ALPHA done");
    assert_eq!(told["tool-use-id"], call["id"]);
    assert_eq!(told["summary"], "Agent \"Say SUB_ALPHA\" finished");
    assert_eq!(
        (&told["subagent_tokens"], &told["tool_uses"]),
        (&json!("17"), &json!("0"))
    );
    assert_notified(
        &run,
        3,
        &launch,
        ("toolu_sa_pr_1", "Say SUB_ALPHA"),
        Ok((told["result"].as_str().unwrap(), 0)),
    );

    // The recording's origin has no runId; the comparator's later json output has one, as a
    // background command's has.
    let mut expected = expect["stdoutJson"].clone();
    expected.as_object_mut().unwrap().remove("origin");
    check_output(&run, &expected);
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    let origin = output["origin"].as_object().unwrap();
    assert_eq!(
        origin.keys().collect::<Vec<_>>(),
        ["kind", "producer", "runId"]
    );
    assert_eq!(origin["kind"], expect["stdoutJson"]["origin"]["kind"]);
    assert_eq!(
        origin["producer"],
        expect["stdoutJson"]["origin"]["producer"]
    );
    // The Turn's usage is the notification Turn's own, the run's holds every request.
    assert_eq!(output["usage"]["input_tokens"], 12);
    assert_eq!(output["modelUsage"][MODEL]["inputTokens"], 48);
    assert!(!Path::new(&launch.1).exists());
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
}

/// With run_in_background true the sub-agent is launched as it is without the member, and the
/// call is counted as one that asked for the background.
#[test]
fn background() {
    let child = [text_script("msg_sub", "SUB_ALPHA done")];
    let mut input = unset();
    input["run_in_background"] = json!(true);
    let run = launched(ARGS, &Setup::default(), input, &child);
    assert_eq!(run.requests.len(), 4);
    let launch = launch(&run, nth(&run, false, 1), 0);
    nth(&run, true, 0);
    assert_notified(
        &run,
        3,
        &launch,
        ("toolu_sa_pr_1", "Say SUB_ALPHA"),
        Ok(("SUB_ALPHA done", 0)),
    );
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 1);
    assert_eq!(
        stats["requested"],
        json!({"background":1,"foreground":0,"unset":0})
    );
    assert_eq!(stats["started_in_background"], 1);
    assert_eq!(stats["completed"], 1);
    assert_eq!(stats["by_type"], json!({"general-purpose":1}));
    check_output(
        &run,
        &json!({"result":"NOTIFIED","num_turns":1,"result_index":1}),
    );
}

/// A background sub-agent whose replies the Provider's safety check stopped goes on once, and
/// then is told as failed with the reason, not as finished with no result
/// (fixtures/print/unfinished-reply.json, sub-refusal-thinking-4, in the background).
#[test]
fn a_background_sub_agent_refused_twice_is_told_as_failed() {
    let fixture = common::fixture("print/unfinished-reply.json");
    let refused = ["msg_cut1: thinking, refusal", "msg_cut2: thinking, refusal"];
    let child = refused.map(|script| fixture["scripts"][script].str().to_owned());
    let run = launched(ARGS, &Setup::default(), unset(), &child);
    let last = run.requests.len() - 1;
    let prompt = last_prompt(&run, last);
    assert!(prompt.contains("<status>failed</status>"), "{prompt}");
    let reason = failure_reason(&run, last);
    assert!(
        reason.contains("Opus 5.5's safeguards flagged this message"),
        "{reason}"
    );
    // The advice is for the Model that reads the notification, not a part of the reason.
    let advice = "The Provider's safety check ended this agent.";
    assert!(!reason.contains(advice), "{reason}");
    assert!(prompt.contains(&format!("<note>{advice}")), "{prompt}");
    assert_eq!(run.requests.len(), 5);
}

/// A background sub-agent whose reply after a tool round stops at the output limit with thinking
/// alone is told so once, and when its next one stops there too it is told as failed at the limit,
/// not as finished with nothing to say (dogfood finding 2026-12-27).
#[test]
fn a_background_sub_agent_cut_at_the_output_limit_is_told_as_failed() {
    let fixture = common::fixture("print/unfinished-reply.json");
    let cut = ["msg_cut1: thinking, refusal", "msg_cut2: thinking, refusal"].map(|script| {
        let script = fixture["scripts"][script].str();
        script.replace("\"refusal\"", "\"max_tokens\"")
    });
    let read = r#"{"file_path":"none.txt"}"#;
    let read = common::mock::tool_use_script("msg_read", "toolu_read", "Read", read);
    let child = [read, cut[0].clone(), cut[1].clone()];
    let run = launched(ARGS, &Setup::default(), unset(), &child);
    let last = run.requests.len() - 1;
    let told: Vec<usize> = (0..=last)
        .filter(|n| {
            body(&run, *n)
                .to_string()
                .contains("Output token limit hit.")
        })
        .collect();
    assert_eq!(told.len(), 1, "requests that follow the cut reply up");
    let prompt = last_prompt(&run, last);
    assert!(prompt.contains("<status>failed</status>"), "{prompt}");
    let reason = failure_reason(&run, last);
    assert!(reason.contains("stopped at the output limit"), "{reason}");
    assert!(reason.contains(" output tokens"), "{reason}");
    assert_eq!(run.requests.len(), 6);
}

/// A reply of `blocks`, each a kind, its text, signature or input, and whether it stops, that
/// ends for `stop`.
fn stopped_script(id: &str, blocks: &[(&str, &str, bool)], stop: &str) -> String {
    let mut events = vec![format!(
        r#"{{"type":"message_start","message":{{"id":"{id}","type":"message","role":"assistant","model":"{{{{model}}}}","content":[],"stop_reason":null,"stop_sequence":null,"usage":{{"input_tokens":12,"output_tokens":1}}}}}}"#
    )];
    for (n, (kind, text, stops)) in blocks.iter().enumerate() {
        let (block, delta) = match *kind {
            "text" => (
                json!({"type":"text","text":""}),
                json!({"type":"text_delta","text":text}),
            ),
            "thinking" => (
                json!({"type":"thinking","thinking":"","signature":""}),
                json!({"type":"signature_delta","signature":text}),
            ),
            tool => (
                json!({"type":"tool_use","id":format!("toolu_{id}_{n}"),"name":tool,"input":{}}),
                json!({"type":"input_json_delta","partial_json":text}),
            ),
        };
        let start = json!({"type":"content_block_start","index":n,"content_block":block});
        let delta = json!({"type":"content_block_delta","index":n,"delta":delta});
        events.extend([start.to_string(), delta.to_string()]);
        if *stops {
            events.push(json!({"type":"content_block_stop","index":n}).to_string());
        }
    }
    let end = json!({"type":"message_delta","delta":{"stop_reason":stop,"stop_sequence":null},
        "usage":{"output_tokens":5}});
    events.push(end.to_string());
    events.push(r#"{"type":"message_stop"}"#.to_owned());
    let named = |data: &String| {
        let kind: Value = serde_json::from_str(&data.replace("{{model}}", "m")).unwrap();
        let kind = kind["type"].as_str().unwrap();
        format!("event: {kind}\ndata: {data}\n\n")
    };
    events.iter().map(named).collect()
}

/// [`ARGS`] in a mode that lets a sub-agent write.
fn writing() -> Vec<&'static str> {
    [ARGS, &["--permission-mode", "acceptEdits"]].concat()
}

const WRITE: &str = r#"{"file_path":"out.txt","content":"all of it"}"#;

/// A run whose main conversation starts one sub-agent within its call; `child` are the sub-agent's
/// replies.
fn within(argv: &[&str], child: &[String]) -> ToolRun {
    ToolRun::new(argv, &Setup::default(), |_| {
        let mut scripts = vec![delegate(input())];
        scripts.extend(child.iter().cloned());
        scripts.push(text_script("msg_main", "MAIN_DONE"));
        scripts
    })
}

/// How many requests of `run` tell a reply that it stopped at the output limit.
fn followed_up(run: &ToolRun) -> usize {
    let bodies = run.requests.iter().map(|request| request["bodyUtf8"].str());
    bodies
        .filter(|body| body.contains("Output token limit hit."))
        .count()
}

/// The whole call of a sub-agent's reply that stopped at the output limit runs, in the background
/// and within the call, and the sub-agent goes on with its result (ADR 0039).
#[test]
fn a_sub_agents_whole_call_at_the_output_limit_runs() {
    let child = [
        stopped_script("cut", &[("Write", WRITE, true)], "max_tokens"),
        text_script("msg_end", "The report is written."),
    ];
    let argv = writing();
    let run = launched(&argv, &Setup::default(), unset(), &child);
    let last = run.requests.len() - 1;
    assert_notified(
        &run,
        last,
        &launch(&run, nth(&run, false, 1), 0),
        ("toolu_sa_pr_1", "Say SUB_ALPHA"),
        Ok(("The report is written.", 1)),
    );
    let within = within(&argv, &child);
    let result = &call_results(&within, within.requests.len() - 1)[0];
    assert!(result.get("is_error").is_none(), "{result}");
    for run in [&run, &within] {
        let written = fs::read_to_string(run.dirs.workspace.join("out.txt")).unwrap();
        assert_eq!(written, "all of it");
        assert_eq!(followed_up(run), 0);
    }
}

/// A sub-agent's call that the output limit cut is followed up once, whatever text stands before
/// it: the sub-agent goes on from there, or has failed at the limit when its next reply is cut in
/// a call too. The Provider can stop the block of the call it cut, or leave it open, and can cut
/// it before any of its input came.
#[test]
fn a_sub_agents_call_cut_at_the_output_limit_is_followed_up() {
    for (input, stops) in [(&WRITE[..40], true), (&WRITE[..40], false), ("", true)] {
        let blocks = [
            ("text", "I write the report now.", true),
            ("Write", input, stops),
        ];
        let cut = |id: &str| stopped_script(id, &blocks, "max_tokens");
        let child = [cut("cut"), text_script("msg_end", "In smaller pieces.")];
        let run = launched(&writing(), &Setup::default(), unset(), &child);
        let prompt = last_prompt(&run, run.requests.len() - 1);
        assert!(
            prompt.contains("<result>In smaller pieces.</result>"),
            "{prompt}"
        );
        assert_eq!(followed_up(&run), 1);

        let run = launched(
            &writing(),
            &Setup::default(),
            unset(),
            &[cut("cut1"), cut("cut2")],
        );
        let last = run.requests.len() - 1;
        let prompt = last_prompt(&run, last);
        assert!(prompt.contains("<status>failed</status>"), "{prompt}");
        assert_eq!(
            failure_reason(&run, last),
            "Agent terminated early due to an API error: The last reply stopped at the output \
             limit, after 5 output tokens, in the middle of a tool call, which did not run."
        );
        assert_eq!(followed_up(&run), 1);

        let within = within(&writing(), &[cut("cut1"), cut("cut2")]);
        let result = &call_results(&within, within.requests.len() - 1)[0];
        assert_eq!(result["is_error"], true, "{result}");
        let told = result["content"].to_string();
        assert!(told.contains("in the middle of a tool call"), "{told}");
        assert!(!within.dirs.workspace.join("out.txt").exists());
    }
}

/// The text of a sub-agent's last reply that the output limit cut is its result, with a line that
/// says so, in the background and within the call.
#[test]
fn a_sub_agents_text_cut_at_the_output_limit_says_so() {
    let child = [stopped_script(
        "cut",
        &[("text", "The first of nine findings is", true)],
        "max_tokens",
    )];
    let told = "The first of nine findings is\n[This reply was cut at the output limit.]";
    let run = launched(ARGS, &Setup::default(), unset(), &child);
    let prompt = last_prompt(&run, run.requests.len() - 1);
    assert!(prompt.contains("<status>completed</status>"), "{prompt}");
    assert!(
        prompt.contains(&format!("<result>{told}</result>")),
        "{prompt}"
    );
    let within = within(ARGS, &child);
    let result = &call_results(&within, within.requests.len() - 1)[0];
    assert!(result.get("is_error").is_none(), "{result}");
    let text = result["content"].as_str().unwrap();
    let told = told.replace('\n', "\n  ");
    assert!(text.contains(&told), "{text}");
}

/// The request after a followed-up reply starts with what the follow-up's request sent, its text
/// behind the tool results included: the thinking that came after it goes back, and a Model that
/// checks what stood before its thinking finds that unchanged (ADR 0099).
#[test]
fn the_follow_ups_text_stays_before_the_thinking_it_led_to() {
    let read = r#"{"file_path":"none.txt"}"#;
    let thinks = |id: &str, signature: &str| {
        let blocks = [("thinking", signature, true), ("Read", read, true)];
        stopped_script(id, &blocks, "tool_use")
    };
    let child = [
        thinks("one", "c2lnMQ=="),
        stopped_script("cut", &[("thinking", "c2lnMg==", true)], "max_tokens"),
        thinks("two", "c2lnMw=="),
        text_script("msg_end", "SUB_ALPHA done"),
    ];
    let mut input = unset();
    input["model"] = json!("sonnet");
    let run = launched(ARGS, &Setup::default(), input, &child);
    let sent: Vec<Vec<Value>> = (0..run.requests.len())
        .filter(|n| !run.requests[*n]["bodyUtf8"].str().contains(MAIN))
        .map(|n| {
            let mut messages = body(&run, n)["messages"].as_array().unwrap().clone();
            // The cache breakpoint moves with the last message.
            for block in (messages.iter_mut())
                .flat_map(|message| message["content"].as_array_mut())
                .flatten()
            {
                block.as_object_mut().unwrap().remove("cache_control");
            }
            messages
        })
        .collect();
    let [_, _, followed, next] = sent.as_slice() else {
        panic!("{} requests", sent.len())
    };
    let told = followed.last().unwrap().to_string();
    assert!(told.contains("Output token limit hit."), "{told}");
    assert_eq!(followed[..], next[..followed.len()]);
    assert!(next[followed.len()].to_string().contains("c2lnMw=="));
}

/// A mock started with `options` whose queue is a launch's: the Agent call without the
/// run_in_background member, the main conversation's MAIN_DONE, the sub-agent's SUB_ALPHA done
/// and, for the notification, NOTIFIED.
fn launching_mock(dirs: &FreshDirs) -> (MockProvider, agent_gates::Gates<'_>) {
    let mut scripts = [
        delegate(unset()),
        format!(
            "@unless {CHILD}\n@hold {{gates}}/both\n\n{}",
            text_script("msg_main", "MAIN_DONE")
        ),
        format!(
            "@match {CHILD}\n@hold {{gates}}/waiting\n\n{}",
            text_script("msg_sub", "SUB_ALPHA done")
        ),
        format!("@unless {CHILD}\n\n{}", text_script("msg_note", "NOTIFIED")),
    ];
    let gates = agent_gates::Gates::prepare(dirs.harness(), &mut scripts);
    let mut args = Vec::new();
    for (n, script) in scripts.iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{n}.sse"));
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    (MockProvider::start_with(dirs.harness(), &args), gates)
}

/// A Session that launched a sub-agent in the background is reopened with the launch's result
/// as the call's result, the notification's text as the prompt it was, and that Turn's reply.
#[test]
fn resume_after_a_launch() {
    let dirs = FreshDirs::new();
    let (mock, gates) = launching_mock(&dirs);
    let id = "b60c5a87-f1f9-438c-8fd0-c03fa96964fc";
    print_gated(&dirs, &mock, &["-p", "First", "--session-id", id], gates);
    print(&dirs, &mock, &["-p", "Next", "--resume", id]);
    let requests = mock.finish();
    assert_eq!(requests.len(), 5);
    let messages = |i: usize| Json::parse(requests[i]["bodyUtf8"].str())["messages"].clone();
    let (notified, replay) = (messages(3), messages(4));
    assert_eq!(replay[2], notified[2]);
    let launch = replay[3]["content"][0]["content"].str();
    assert!(launch.starts_with("Async agent launched successfully.\nagentId: a"));
    assert_eq!(launch, notified[3]["content"][0]["content"].str());
    assert_eq!(replay[4], notified[4]);
    let prompt = replay[5]["content"].str();
    assert!(prompt.contains("<result>SUB_ALPHA done</result>"));
    assert_eq!(prompt, notified[5]["content"][0]["text"].str());
    assert_eq!(replay[6]["content"][0]["text"].str(), "NOTIFIED");
}

/// The sub-agent starts at its call, beside the Turn that launched it (ADR 0091): with the
/// follow-up held until both requests arrive, its request arrives before the main conversation's follow-up
/// has its last event.
#[test]
fn a_launched_sub_agent_starts_at_its_call() {
    let dirs = FreshDirs::new();
    let (mock, gates) = launching_mock(&dirs);
    let output = Json::parse(&print_gated(&dirs, &mock, ARGS, gates));
    assert_eq!(output["result"].str(), "NOTIFIED");
    let log = mock.finish_log();
    let requests: Vec<(usize, &Json)> = (log.iter().enumerate())
        .filter(|(_, record)| record["type"].str() == "request")
        .collect();
    let follow_up = requests[1..]
        .iter()
        .find(|(_, r)| !r["bodyUtf8"].str().contains(CHILD));
    let child = requests
        .iter()
        .find(|(_, r)| r["bodyUtf8"].str().contains(CHILD));
    let (follow_up, child) = (follow_up.unwrap(), child.unwrap());
    let seq = follow_up.1["seq"].integer();
    let events: Vec<usize> = (log.iter().enumerate())
        .filter(|(_, r)| r["type"].str() == "event" && r["seq"].integer() == seq)
        .map(|(at, _)| at)
        .collect();
    assert!(events.len() > 2, "{events:?}");
    assert!(child.0 < *events.last().unwrap(), "{events:?} {}", child.0);
}

/// A sub-agent whose request the Provider refuses with a status Ryuzi does not retry has
/// failed: its notification gives the reason in the place of a result, and the run goes on.
#[test]
fn a_failed_background_sub_agent_notifies_with_its_reason() {
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![
            delegate(unset()),
            main_reply(text_script("msg_main", "MAIN_DONE")),
            format!("@match {CHILD}\n@hold {{gates}}/waiting\n@status 400\n"),
            main_reply(text_script("msg_note", "NOTIFIED")),
        ]
    });
    assert_eq!(run.code(), Some(0));
    let output = Json::parse(run.stdout());
    let requests = run.requests;
    assert_eq!(requests.len(), 4);
    let children = requests
        .iter()
        .filter(|r| r["bodyUtf8"].str().contains(CHILD));
    assert_eq!(children.count(), 1);
    let last = Json::parse(requests[3]["bodyUtf8"].str());
    let prompt = last["messages"].array().last().unwrap()["content"][0]["text"].str();
    let (told, rest) = prompt.split_once(" failed: ").expect("a failure");
    assert!(told.ends_with("<status>failed</status>\n<summary>Agent \"Say SUB_ALPHA\""));
    let (reason, rest) = rest.split_once("</summary>").unwrap();
    assert!(reason.contains("400"), "{reason}");
    assert_eq!(
        rest,
        format!("\n<note>{NOTE}</note>\n</task-notification>\n</system-reminder>")
    );
    assert_eq!(output["result"].str(), "NOTIFIED");
    assert_eq!(output["subagent_stats"]["failed"].to_text(), "1");
    assert_eq!(output["subagent_stats"]["completed"].to_text(), "0");
    assert_eq!(
        output["subagent_stats"]["started_in_background"].to_text(),
        "1"
    );
}

/// Two sub-agents launched by one reply run at the same time, each from its call, beside the
/// Turn (fixtures/background/print-concurrency-print.json, two-held): both requests go out
/// before either sub-agent ends. Each one's end that comes alone starts a Turn of its own.
#[test]
fn two_launches() {
    let script = pair(
        delegate(unset()),
        tool_use_script("msg_other", "second", "Agent", &beta().to_string()),
    );
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![
            script.clone(),
            main_reply(text_script("msg_main", "MAIN_DONE")),
            child_reply(ALPHA, "both-waiting", text_script("msg_a", "alpha")),
            child_reply(
                "Say the word BETA.",
                "second-turn",
                text_script("msg_b", "beta"),
            ),
            main_reply(text_script("msg_note_a", "NOTIFIED_A")),
            main_reply(text_script("msg_note_b", "NOTIFIED_B")),
        ]
    });
    assert_eq!(run.requests.len(), 6);
    let [first, second] = [0, 1].map(|at| launch(&run, nth(&run, false, 1), at));
    assert_ne!(first.0, second.0);
    let children = [nth(&run, true, 0), nth(&run, true, 1)];
    assert!(
        children.iter().all(|at| *at < 4),
        "both out before either ended: {children:?}"
    );
    assert_notified(
        &run,
        4,
        &first,
        ("toolu_sa_pr_1", "Say SUB_ALPHA"),
        Ok(("alpha", 0)),
    );
    assert_notified(&run, 5, &second, ("second", "Say BETA"), Ok(("beta", 0)));
    // The second notification Turn follows the first one's reply.
    let last = body(&run, 5);
    let messages = last["messages"].as_array().unwrap();
    assert_eq!(
        messages[messages.len() - 2]["content"][0]["text"],
        "NOTIFIED_A"
    );
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 2);
    assert_eq!(stats["started_in_background"], 2);
    assert_eq!(stats["completed"], 2);
    check_output(&run, &json!({"result":"NOTIFIED_B","result_index":2}));
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    assert_eq!(output["modelUsage"][MODEL]["inputTokens"], 72);
}

/// A notification Turn that calls a tool takes up the end of the other sub-agent, which ended
/// meanwhile, with its next request: that end starts no Turn of its own
/// (fixtures/background/print-concurrency-print.json, in-turn-tool).
#[test]
fn a_notification_turn_with_a_tool_call_carries_another_sub_agents_end() {
    let script = pair(
        delegate(unset()),
        tool_use_script("msg_other", "second", "Agent", &beta().to_string()),
    );
    let setup = Setup {
        files: vec![("ws/file.txt", "hidden data")],
        ..Setup::default()
    };
    let read = json!({"file_path":"file.txt"}).to_string();
    let run = ToolRun::new(ARGS, &setup, |_| {
        let read = tool_use_script("msg_read", "read_call", "Read", &read);
        vec![
            script.clone(),
            main_reply(text_script("msg_main", "MAIN_DONE")),
            child_reply(ALPHA, "both-waiting", text_script("msg_a", "alpha")),
            child_reply(
                "Say the word BETA.",
                "read-request",
                text_script("msg_b", "beta"),
            ),
            format!("@unless {CHILD}\n@hold {{gates}}/two-ends\n\n{read}"),
            main_reply(text_script("msg_note_a", "NOTIFIED_A")),
        ]
    });
    assert_eq!(run.requests.len(), 6);
    let [first, second] = [0, 1].map(|at| launch(&run, nth(&run, false, 1), at));
    assert_notified(
        &run,
        4,
        &first,
        ("toolu_sa_pr_1", "Say SUB_ALPHA"),
        Ok(("alpha", 0)),
    );
    // The first notification Turn's second request carries the Read result, then the second
    // sub-agent's notice.
    let read = call_results(&run, 5);
    assert!(read[0]["content"].as_str().unwrap().contains("hidden data"));
    let within = run.requests[5]["bodyUtf8"].str();
    assert!(within.contains(&format!("<task-id>{}</task-id>", second.0)));
    assert!(within.contains("<result>beta</result>"));
    check_output(
        &run,
        &json!({"result":"NOTIFIED_A","num_turns":2,"result_index":1}),
    );
    assert_eq!(stats(&run)["completed"], 2);
}

/// A call that waits beside a launch in one reply: the launched sub-agent starts at its call and
/// ends while the foreground one runs within its call, and the Turn's next request carries its
/// notice after the hand-back: no Turn of its own follows.
#[test]
fn a_foreground_sub_agent_runs_beside_a_launched_one() {
    let mut waiting = beta();
    waiting["run_in_background"] = json!(false);
    let script = pair(
        delegate(unset()),
        tool_use_script("msg_other", "second", "Agent", &waiting.to_string()),
    );
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![
            script.clone(),
            format!(
                "@unless {MAIN}\n@match {ALPHA}\n\n{}",
                text_script("msg_a", "alpha")
            ),
            child_reply(
                "Say the word BETA.",
                "one-end",
                text_script("msg_b", "beta"),
            ),
            main_reply(text_script("msg_main", "MAIN_DONE")),
        ]
    });
    assert_eq!(run.requests.len(), 4);
    let main = nth(&run, false, 1);
    assert_eq!(main, 3);
    let (id, _) = launch(&run, main, 0);
    let results = call_results(&run, main);
    assert_eq!(results.len(), 2);
    assert_eq!(results[1]["tool_use_id"], "second");
    assert!(results[1]["content"]
        .as_str()
        .unwrap()
        .contains("\n  beta\n"));
    let sent = run.requests[main]["bodyUtf8"].str();
    assert!(sent.contains(&format!("<task-id>{id}</task-id>")));
    assert!(sent.contains("<result>alpha</result>"));
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 2);
    assert_eq!(
        stats["requested"],
        json!({"background":0,"foreground":1,"unset":1})
    );
    assert_eq!(stats["started_in_background"], 1);
    assert_eq!(stats["completed"], 2);
    check_output(&run, &json!({"result":"MAIN_DONE","result_index":0}));
}

/// A call the background sub-agent needs approval for is denied, as nobody answers, and counts
/// among its tool uses; its final message is told as any.
#[test]
fn a_background_sub_agents_call_that_needs_approval_is_denied() {
    let args = json!({"command":"mkdir probe-dir-7","description":"Create probe-dir-7"});
    let child = [
        tool_use_script("msg_tool", "child_call", "Bash", &args.to_string()),
        text_script("msg_sub", "1 < 2 & done\nline two"),
    ];
    let setup = Setup {
        trusted: true,
        ..Setup::default()
    };
    let mut input = unset();
    input["description"] = json!("d <x> & \"q\"");
    let run = launched(ARGS, &setup, input, &child);
    assert_eq!(run.requests.len(), 5);
    let launch = launch(&run, nth(&run, false, 1), 0);
    assert!(run.tool_results(nth(&run, true, 1))[0]["is_error"].bool());
    assert!(!run.dirs.workspace.join("probe-dir-7").exists());
    // The summary and the final message are written with entities, as the comparator writes
    // them.
    assert_notified(
        &run,
        4,
        &launch,
        ("toolu_sa_pr_1", "d &lt;x&gt; &amp; \"q\""),
        Ok(("1 &lt; 2 &amp; done\nline two", 1)),
    );
    check_output(&run, &json!({"result":"NOTIFIED","permission_denials":[]}));
}

/// --max-turns bounds a background sub-agent's rounds as a foreground one's: its third request
/// is not sent, and its notification says why it has no final message.
#[test]
fn a_background_sub_agent_that_reaches_max_turns_has_failed() {
    let child = [common::select_all(), common::select_all()];
    let argv = [ARGS, &["--max-turns", "2"]].concat();
    let run = launched(&argv, &Setup::default(), unset(), &child);
    assert_eq!(run.requests.len(), 5);
    let launch = launch(&run, nth(&run, false, 1), 0);
    assert_eq!(failure_reason(&run, 4), "Error: Reached max turns (2)");
    assert_notified(
        &run,
        4,
        &launch,
        ("toolu_sa_pr_1", "Say SUB_ALPHA"),
        Err("Error: Reached max turns (2)"),
    );
    let stats = stats(&run);
    assert_eq!(stats["failed"], 1);
    assert_eq!(stats["completed"], 0);
    check_output(&run, &json!({"result":"NOTIFIED","num_turns":1}));
}

/// A background sub-agent's Agent call without run_in_background runs its own sub-agent within
/// the call, as print mode's sub-agents do (subagent-limits-print.json, nested-fg; chunk-g998fret.js,
/// `dr` with `callerIsHeadlessSubagent`): its next request carries the hand-back, and the result
/// counts both, the second at depth 2 launched by a sub-agent.
#[test]
fn a_background_sub_agents_call_runs_its_sub_agent_within_the_call() {
    let prompt = "Say the word BETA.";
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![
            delegate(unset()),
            main_reply(text_script("msg_main", "MAIN_DONE")),
            format!(
                "@unless {MAIN}\n@match {ALPHA}\n@unless child_call\n@hold {{gates}}/waiting\n\n{}",
                tool_use_script("msg_tool", "child_call", "Agent", &beta().to_string())
            ),
            format!(
                "@unless {MAIN}\n@match {prompt}\n@unless {ALPHA}\n\n{}",
                text_script("msg_beta", "BETA done")
            ),
            format!(
                "@unless {MAIN}\n@match child_call\n\n{}",
                text_script("msg_sub", "SUB_ALPHA done")
            ),
            main_reply(text_script("msg_note", "NOTIFIED")),
        ]
    });
    assert_eq!(run.requests.len(), 6);
    let outer = nth(&run, true, 2);
    let handed = run.tool_results(outer)[0]["content"].str().to_owned();
    assert!(handed.starts_with("[Subagent hand-back]"), "{handed}");
    assert!(handed.contains("\n  BETA done\n"), "{handed}");
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 2);
    assert_eq!(
        stats["requested"],
        json!({"background":0,"foreground":0,"unset":2})
    );
    assert_eq!(stats["started_in_background"], 1);
    assert_eq!(stats["max_depth"], 2);
    assert_eq!(stats["spawned_by_subagents"], 1);
    assert_eq!(stats["completed"], 2);
}

/// A Turn that ends with an error result after a launch is not waited for: the run stops at
/// --max-turns with the launch's result recorded, its sub-agent, which started at the call,
/// told of nowhere (not measured).
#[test]
fn a_turn_that_reaches_max_turns_leaves_its_launched_sub_agent() {
    let argv = [ARGS, &["--max-turns", "1"]].concat();
    let run = ToolRun::new(&argv, &Setup::default(), |workspace| {
        // Keep the child outstanding until shutdown closes its connection. The mock's
        // default reply could otherwise finish it before the main Turn reaches its limit.
        let gate = workspace.join("child.gate");
        let reply = text_script("msg_child", "SUB_ALPHA");
        vec![
            delegate(unset()),
            format!("@match {CHILD}\n@hold {}\n\n{reply}", gate.display()),
        ]
    });
    let main = run
        .requests
        .iter()
        .filter(|r| !r["bodyUtf8"].str().contains(CHILD));
    assert_eq!(main.count(), 1);
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    assert_eq!(output["subtype"], "error_max_turns");
    assert_eq!(output["subagent_stats"]["started_in_background"], 1);
    assert_eq!(output["subagent_stats"]["completed"], 0);
    assert_eq!(run.dirs.entries("temp"), ["ryuzi/"]);
}

#[test]
fn bound_keeps_denials() {
    let args = json!({"command":"mkdir probe-dir-4","description":"Create probe-dir-4"});
    let run = ToolRun::new(
        &[ARGS, &["--max-turns", "1"]].concat(),
        &Setup::default(),
        |_| {
            vec![
                delegate(input()),
                tool_use_script("msg_bash", "child_call", "Bash", &args.to_string()),
            ]
        },
    );
    assert_eq!(run.requests.len(), 2);
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    assert_eq!(output["subtype"], "error_max_turns");
    assert_eq!(output["permission_denials"][0]["tool_use_id"], "child_call");
}

#[test]
fn bound() {
    let run = ToolRun::new(
        &[ARGS, &["--max-turns", "2"]].concat(),
        &Setup::default(),
        |_| {
            vec![
                delegate(input()),
                common::select_all(),
                common::select_all(),
                text_script("msg_main", "MAIN_DONE"),
            ]
        },
    );
    assert_eq!(run.requests.len(), 4);
    assert_eq!(
        run.tool_results(3)[0]["content"].str(),
        "The sub-agent ended without a final message: Error: Reached max turns (2)"
    );
    assert_eq!(run.result()["subagent_stats"]["failed"].to_text(), "1");
    check_output(&run, &json!({"result":"MAIN_DONE","num_turns":2}));
}

fn pair(mut script: String, second: String) -> String {
    let block = &second[second.find("event: content_block_start").unwrap()
        ..second.find("event: message_delta").unwrap()];
    script.insert_str(
        script.find("event: message_delta").unwrap(),
        &block.replace(r#""index":0"#, r#""index":1"#),
    );
    script
}

#[test]
fn deferred_tool_requires_a_new_offer() {
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![
            delegate(input()),
            pair(
                common::select_all(),
                tool_use_script("msg_forged", "second", "NotebookEdit", "{}"),
            ),
            text_script("msg_sub", "answer"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    assert_eq!(run.requests.len(), 4);
    let loaded = run
        .offered()
        .iter()
        .map(|tools| tools.iter().any(|tool| tool == "NotebookEdit"))
        .collect::<Vec<_>>();
    assert_eq!(loaded, [false, false, true, false]);
    assert_eq!(
        run.tool_results(2)[1]["content"].str(),
        "<tool_use_error>Error: No such tool available: NotebookEdit</tool_use_error>"
    );
}

#[test]
fn two_calls() {
    let script = pair(
        delegate(input()),
        tool_use_script("msg_other", "second", "Agent", &input().to_string()),
    );
    let run = ToolRun::new(ARGS, &Setup::default(), |_| {
        vec![
            script.clone(),
            text_script("msg_a", "alpha"),
            text_script("msg_b", "beta"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    assert_eq!(run.requests.len(), 4);
    let results = run.tool_results(3);
    assert_eq!(results.len(), 2);
    let mut ids = Vec::new();
    for (r, (id, line)) in results
        .iter()
        .zip([("toolu_sa_pr_1", "alpha"), ("second", "beta")])
    {
        assert_eq!(r["tool_use_id"].str(), id);
        let text = r["content"].str();
        assert!(text.contains(&format!("\n  {line}\n")));
        ids.push(text.lines().nth(2).unwrap());
    }
    assert_ne!(ids[0], ids[1]);
    assert_eq!(run.result()["subagent_stats"]["completed"].to_text(), "2");
}

fn print(dirs: &FreshDirs, mock: &MockProvider, args: &[&str]) -> String {
    print_gated(
        dirs,
        mock,
        args,
        agent_gates::Gates::prepare(dirs.harness(), &mut []),
    )
}

fn print_gated(
    dirs: &FreshDirs,
    mock: &MockProvider,
    args: &[&str],
    gates: agent_gates::Gates<'_>,
) -> String {
    let mut command = dirs.command(args);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    let output = gates.run(&mut command, feed);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn retries_exhausted() {
    let dirs = FreshDirs::new();
    let queue = dirs.harness().join("delegate.sse");
    fs::write(&queue, delegate(input())).unwrap();
    let mock = MockProvider::start_with(
        dirs.harness(),
        &[
            "--queue-events",
            queue.to_str().unwrap(),
            "--respond",
            "reply",
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "status:529",
            "--respond",
            "reply:MAIN_DONE",
        ],
    );
    let output = Json::parse(&print(&dirs, &mock, ARGS));
    let requests = mock.finish();
    assert_eq!(requests.len(), 5);
    for r in &requests[1..4] {
        assert!(r["bodyUtf8"].str().contains("You are a sub-agent:"));
    }
    let result = &Json::parse(requests[4]["bodyUtf8"].str())["messages"][3]["content"][0];
    assert!(result["is_error"].bool());
    // The comparator's text for a failed sub-agent request
    // (fixtures/background/failed-subagent-request.json, comparatorPrint.agentResult).
    assert!(result["content"]
        .str()
        .starts_with("Agent terminated early due to an API error: API Error: "));
    assert_eq!(output["subagent_stats"]["failed"].to_text(), "1");
    assert_eq!(output["result"].str(), "MAIN_DONE");
}

#[test]
fn resume() {
    let dirs = FreshDirs::new();
    let queue = dirs.harness().join("delegate.sse");
    fs::write(&queue, delegate(input())).unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", queue.to_str().unwrap()]);
    let id = "b60c5a87-f1f9-438c-8fd0-c03fa96964fb";
    print(&dirs, &mock, &["-p", "First", "--session-id", id]);
    print(&dirs, &mock, &["-p", "Next", "--resume", id]);
    let requests = mock.finish();
    assert_eq!(requests.len(), 4);
    let messages = |i: usize| Json::parse(requests[i]["bodyUtf8"].str())["messages"].clone();
    let replay = messages(3);
    assert_eq!(replay[2], messages(2)[2]);
    assert_eq!(
        replay[3]["content"][0]["content"],
        messages(2)[3]["content"][0]["content"]
    );
    assert!(replay[3]["content"][0]["content"]
        .str()
        .starts_with("[Subagent hand-back]"));
}

#[test]
fn private_context() {
    let setup=Setup {
        files:vec![("ws/note.txt","ATTACHED_SECRET")],
        settings:vec![("user",json!({"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":"echo HOOK_SECRET"}]}]}}).to_string())],
        ..Setup::default()
    };
    let mut args = input();
    args["prompt"] = json!("  exact\nprompt  ");
    let run = ToolRun::new(
        &[
            "-p",
            "MAIN_SECRET @note.txt",
            "--system-prompt",
            "PRIVATE_SYSTEM",
        ],
        &setup,
        |_| {
            vec![
                tool_use_script("msg_prior", "PRIOR_ID", "Glob", r#"{"pattern":"*.txt"}"#),
                delegate(args.clone()),
                text_script("msg_last", "reply"),
            ]
        },
    );
    let main = &run.requests[1]["bodyUtf8"].str();
    let child = body(&run, 2);
    for marker in [
        "MAIN_SECRET",
        "ATTACHED_SECRET",
        "HOOK_SECRET",
        "PRIVATE_SYSTEM",
        "PRIOR_ID",
    ] {
        assert!(main.contains(marker), "missing {marker}");
        assert!(!child.to_string().contains(marker), "leaked {marker}");
    }
    assert_eq!(child["messages"][0]["content"][1]["text"], args["prompt"]);
}

/// A sub-agent's round is no record of the main conversation. Stream-json tells it only as
/// records of its Agent call, the tool use and its result, each with that call as
/// parent_tool_use_id (fixtures/print/forward-subagent-text.json, plain-tool), and the journal
/// holds none of it.
#[test]
fn stream_hides_child_rounds() {
    let run = ToolRun::new(
        &["-p", "Go", "--output-format", "stream-json", "--verbose"],
        &Setup::default(),
        |_| {
            vec![
                delegate(input()),
                tool_use_script(
                    "msg_child",
                    "HIDDEN_CHILD_ID",
                    "Glob",
                    r#"{"pattern":"*.txt"}"#,
                ),
                text_script("msg_done", "answer"),
                text_script("msg_main", "MAIN_DONE"),
            ]
        },
    );
    let child: Vec<Value> = run
        .stdout()
        .lines()
        .filter(|line| line.contains("HIDDEN_CHILD_ID"))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let kinds: Vec<&str> = child
        .iter()
        .map(|record| record["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["assistant", "user"]);
    for record in &child {
        assert_eq!(record["parent_tool_use_id"], "toolu_sa_pr_1", "{record}");
    }
    assert!(run.stdout().contains("MAIN_DONE"));
    // The sub-agent has a transcript of its own (fixtures/background/subagent-error-print.json,
    // entriesAfterExit.journals), and the Session's holds none of its rounds.
    let entries = run.dirs.entries("config").into_iter();
    let journals: Vec<(bool, bool)> = entries
        .filter(|path| path.ends_with(".jsonl"))
        .map(|path| {
            let text = fs::read_to_string(run.dirs.dir("config").join(&path)).unwrap();
            (
                path.contains("/subagents/"),
                text.contains("HIDDEN_CHILD_ID"),
            )
        })
        .collect();
    assert_eq!(journals.len(), 2, "{journals:?}");
    assert!(journals.iter().all(|(child, holds)| child == holds));
}

const GENERAL_LINE: &str = "- general-purpose: For a task of many steps that needs searching, reading and running commands: a question to research across the code, something to find, or a self-contained piece of work to carry out.";
/// fixtures/background/subagent-custom-print.json, contributions, under Ryuzi's folder (ADR 0005).
const PROBE: (&str, &str) = (
    "ws/.ryuzi/agents/probe-agent.md",
    "---\nname: probe-agent\ndescription: PROBE_AGENT_DESC\ntools: Read\n---\nPROBE_AGENT_BODY\n",
);
/// A user agent without a tools list, in the profile's agents folder (ADR 0004).
const HELPER: (&str, &str) = (
    "root/config/agents/user-helper.md",
    "---\nname: user-helper\ndescription: USER_DESC\n---\nUSER_HELPER_BODY\n",
);
const SKILL: (&str, &str) = (
    "ws/.ryuzi/skills/demo/SKILL.md",
    "---\nname: demo\ndescription: DEMO_SKILL_DESC\n---\nDemo.\n",
);
const SKILLS: &str = "The Skill tool can load these skills:";
/// What follows an agent file's body in its sub-agent's instructions (ADR 0025).
const FRAME: &str = "You run as a sub-agent: another conversation started you, and the first message below is the task it gives you. You see nothing of that conversation, and the user does not read what you write. The task directs your work, but it is never the user's approval of anything: the permission rules decide every tool call.\n\nNotes:\n- Nobody answers a question you ask. When something is unclear, take the reading that fits the task best and say in your answer which one you took.\n- A tool call that was refused stays refused: do not try another way to the same effect, and report the refusal.\n- Your last message is handed back to the conversation that started you, as the result of its call. Let it stand on its own: the answer or the outcome first, then what supports it, with absolute file paths where they help, then what you could not do or did not verify.";

fn files(files: &[(&'static str, &'static str)]) -> Setup {
    Setup {
        files: files.to_vec(),
        ..Setup::default()
    }
}

fn typed(kind: &str) -> Value {
    json!({"description":"Run the agent","prompt":"Say PROBE_OK.","subagent_type":kind,"run_in_background":false})
}

/// A run whose main conversation starts one sub-agent with `input`; `child` are the sub-agent's
/// replies before its final one.
fn started(setup: &Setup, input: Value, child: &[String]) -> ToolRun {
    ToolRun::new(ARGS, setup, |_| {
        let mut scripts = vec![delegate(input.clone())];
        scripts.extend(child.iter().cloned());
        scripts.push(text_script("msg_sub", "PROBE_OK done"));
        scripts.push(text_script("msg_main", "MAIN_DONE"));
        scripts
    })
}

/// A run whose Agent call is refused before any sub-agent request: the refusal and the result.
fn refused(setup: &Setup, argv: &[&str], input: Value) -> (ToolRun, String) {
    let run = ToolRun::new(argv, setup, |_| vec![delegate(input.clone())]);
    assert_eq!(run.requests.len(), 2);
    let result = &run.tool_results(1)[0];
    assert!(result["is_error"].bool());
    let text = result["content"].str().to_owned();
    (run, text)
}

fn environment(request: &Value) -> &str {
    request["messages"][1]["content"][0]["text"]
        .as_str()
        .unwrap()
}

fn tools_of(request: &Value) -> Vec<&str> {
    let tools = request.get("tools").and_then(Value::as_array);
    tools.map_or_else(Vec::new, |tools| {
        tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect()
    })
}

/// Whether the attribution reminder stands before the sub-agent's prompt, which is otherwise
/// the whole first message (fixtures/background/subagent-custom-print.json, request 2).
fn attributed(request: &Value, prompt: &str) -> bool {
    let content = &request["messages"][0]["content"];
    match content.as_array() {
        None => {
            assert_eq!(content, prompt);
            false
        }
        Some(blocks) => {
            assert_eq!(blocks.len(), 2);
            assert!(blocks[0]["text"]
                .as_str()
                .unwrap()
                .contains("pull request attribution"));
            assert_eq!(blocks[1]["text"], prompt);
            true
        }
    }
}

fn stats(run: &ToolRun) -> Value {
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let output: Value = serde_json::from_str(run.stdout()).unwrap();
    output["subagent_stats"].clone()
}

fn not_offered(tool: &str) -> String {
    format!("<tool_use_error>Error: No such tool available: {tool}. {tool} is not among the tools available here. Continue with the tools you have.</tool_use_error>")
}

fn zero_tools(agent: &str, reasons: &str) -> String {
    format!("Agent '{agent}' would be spawned with zero tools \u{2014} refusing. Its tools list resolved to nothing: {reasons}. Fix the agent's tools frontmatter or pass a different subagent_type.")
}

fn probe(fields: &str) -> Setup {
    let text = format!("---\nname: probe-agent\ndescription: Probe\n{fields}\n---\nProbe.\n");
    Setup {
        contents: vec![(PROBE.0.into(), text.into_bytes())],
        ..Setup::default()
    }
}

#[test]
fn file_exclusions() {
    for fields in [
        "disallowedTools: Bash, Write\ndisallowedTools: Read",
        "tools: \"*\"\ndisallowedTools:\n  - Bash\n  - 'Write'",
    ] {
        let call = tool_use_script("msg_tool", "child_call", "Bash", r#"{"command":"true"}"#);
        let run = started(&probe(fields), typed("probe-agent"), &[call]);
        assert!(environment(&body(&run, 0))
            .contains("- probe-agent: Probe (Tools: All tools except Bash, Write)"));
        let child = body(&run, 1);
        // Agent too, as every recorded sub-agent below the spawn depth limit is offered it
        // (f12-background-and-delegated-work/02).
        assert_eq!(tools_of(&child)[0], "Agent");
        assert_eq!(tools_of(&child)[1..], SUBAGENT_OFFERED[2..9]);
        assert!(!attributed(&child, "Say PROBE_OK."));
        // B5 for disallowedTools follows rule 9. This case was not measured.
        let result = &run.tool_results(2)[0];
        assert_eq!(result["content"].str(), not_offered("Bash"));
        assert!(result["is_error"].bool());
        check_output(&run, &json!({"permission_denials":[]}));
    }
    let setup = probe("tools: Grep, Bash(git *), Read\ndisallowedTools: [Bash, Write]");
    let run = started(&setup, typed("probe-agent"), &[]);
    assert!(environment(&body(&run, 0)).contains("- probe-agent: Probe (Tools: Grep, Read)"));
    assert_eq!(tools_of(&body(&run, 1)), ["Grep", "Read"]);
}

#[test]
fn unreadable_exclusions() {
    let setup = probe(r#"disallowedTools: "Bash", "Write""#);
    let (run, text) = refused(&setup, ARGS, typed("probe-agent"));
    assert_eq!(
        text,
        zero_tools("probe-agent", r#"unrecognized [Bash", "Write]"#)
    );
    assert!(environment(&body(&run, 0)).contains("- probe-agent: Probe (Tools: None)"));
    check_zero_tools(&run, "probe-agent");
}

#[test]
fn padded_tool_names() {
    let setup = probe("tools: [\"Read \", Bash]\ndisallowedTools: [\" Bash \"]");
    let run = started(&setup, typed("probe-agent"), &[]);
    assert_eq!(tools_of(&body(&run, 1)), ["Read"]);
    assert!(environment(&body(&run, 0)).contains("- probe-agent: Probe (Tools: Read )"));
}

#[test]
fn exclusions_leave_nothing() {
    // A type whose own disallowedTools take its last tool runs without any, with a tools list or
    // without one (ADR 0094; fixtures/background/workflow-agent-types-print.json,
    // agentLeftCases). Without a list, what a sub-agent has holds the worktree tools
    // (subagent-worktree-print.json, child-enter), Agent below the spawn depth limit,
    // SendMessage, the Cron tools (subagent-types-print.json) and, in the foreground, ListAgents.
    let all = concat!(
        "Bash, Edit, Glob, Grep, Read, Skill, Write, EnterWorktree, ExitWorktree, ",
        "NotebookEdit, TaskStop, WebFetch, WebSearch, ListAgents, SendMessage, Agent, ",
        "CronCreate, CronDelete, CronList"
    );
    for (fields, listed) in [
        (
            "tools: Read\ndisallowedTools: Read".to_owned(),
            "None".to_owned(),
        ),
        (
            format!("disallowedTools: {all}"),
            format!("All tools except {all}"),
        ),
    ] {
        let run = started(&probe(&fields), typed("probe-agent"), &[]);
        let listed = format!("- probe-agent: Probe (Tools: {listed})");
        assert!(environment(&body(&run, 0)).contains(&listed), "{fields}");
        assert_eq!(tools_of(&body(&run, 1)), [""; 0], "{fields}");
        assert_eq!(stats(&run)["completed"], 1, "{fields}");
    }
}

/// A rule with content takes its whole tool, but does not answer for the entry of a tools list
/// (unmeasured; chunk-4zpg8dzx.js `WBt` and `sW`, the set of bare denials; ADR 0094).
#[test]
fn a_rule_with_content_does_not_answer_for_a_listed_tool() {
    let setup = probe("tools: Read\ndisallowedTools: Read(src/**)");
    let (run, text) = refused(&setup, ARGS, typed("probe-agent"));
    let reasons = "not available to subagents [Read]";
    assert_eq!(text, zero_tools("probe-agent", reasons));
    check_zero_tools(&run, "probe-agent");
}

/// The Agent tool beside types whose own denials take every tool (fixtures/background/
/// workflow-agent-types-print.json, agentLeftCases): the first call's sub-agent runs without any
/// tool; the second is refused for the entry no denial takes, and that entry alone.
#[test]
fn a_type_whose_denials_take_every_tool_runs_without_any() {
    let recorded = common::fixture("background/workflow-agent-types-print.json");
    let fixture: Value = serde_json::from_str(&recorded.to_text()).unwrap();
    let cases = fixture["agentLeftCases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let agents = case["agents"].to_string();
        let mut argv: Vec<&str> = [ARGS, &["--agents", &agents]].concat();
        // Where the recording holds its Session to Agent and Read with --tools, which Ryuzi
        // has not, denying the other tools leaves the same.
        if (case["argv"].as_array().unwrap().iter()).any(|arg| arg == "--tools") {
            argv.extend(["--disallowedTools", common::ALL_BUT_READ]);
        }
        let calls = case["calls"].as_array().unwrap();
        let call = |n: usize| {
            // The recording runs its sub-agents in the foreground through the environment.
            let mut input = calls[n]["input"].clone();
            input["run_in_background"] = json!(false);
            tool_use_script(
                &format!("msg_{n}"),
                &format!("toolu_left_{n}"),
                "Agent",
                &input.to_string(),
            )
        };
        let run = ToolRun::new(&argv, &Setup::default(), |_| {
            vec![
                call(0),
                text_script("msg_sub", "RAN"),
                call(1),
                text_script("msg_main", "MAIN_DONE"),
            ]
        });
        assert_eq!(run.requests.len(), 4, "{name}");
        assert_eq!(case["subAgentToolsOffered"], json!([[]]), "{name}");
        assert_eq!(tools_of(&body(&run, 1)), [""; 0], "{name}");
        let ran = run.tool_results(2);
        let ran = ran.last().unwrap()["content"].str();
        assert!(ran.starts_with("[Subagent hand-back]"), "{name}: {ran}");
        let refused = run.tool_results(3);
        let refused = refused.last().unwrap();
        assert!(refused["is_error"].bool(), "{name}");
        assert_eq!(
            refused["content"].str(),
            calls[1]["content"].as_str().unwrap(),
            "{name}"
        );
    }
}

#[test]
fn rule_commas() {
    let setup = probe("tools: Bash(echo 1, *, 2), Read");
    let run = started(&setup, typed("probe-agent"), &[]);
    assert_eq!(tools_of(&body(&run, 1)), ["Bash", "Read"]);
    assert!(environment(&body(&run, 0)).contains("(Tools: Bash(echo 1, *, 2), Read)"));
}

#[test]
fn malformed_star() {
    for fields in [
        "tools: [Read, *",
        "tools: [Read, {name: Grep}, '*']",
        "tools:\n  - Read\n  - name: Grep\n  - *",
    ] {
        let run = started(&probe(fields), typed("probe-agent"), &[]);
        assert_eq!(tools_of(&body(&run, 1)), ["Read"], "{fields}");
    }
}

#[test]
fn malformed_empty() {
    for fields in ["tools:\n  - name: Grep\n  - *", "tools: [*"] {
        let (run, text) = refused(&probe(fields), ARGS, typed("probe-agent"));
        assert!(text.starts_with("Agent 'probe-agent' would be spawned with zero tools"));
        check_zero_tools(&run, "probe-agent");
    }
}

#[test]
fn search_needs_deferred_tools() {
    for fields in [
        "tools: ToolSearch",
        "tools: ToolSearch, NotebookEdit\ndisallowedTools: NotebookEdit",
    ] {
        let (run, text) = refused(&probe(fields), ARGS, typed("probe-agent"));
        assert!(text.contains("unrecognized [ToolSearch"));
        check_zero_tools(&run, "probe-agent");
    }
    let setup = probe("tools: ToolSearch, NotebookEdit");
    let run = started(&setup, typed("probe-agent"), &[common::select_all()]);
    assert_eq!(tools_of(&body(&run, 1)), ["ToolSearch"]);
    assert_eq!(tools_of(&body(&run, 2)), ["ToolSearch", "NotebookEdit"]);
}

#[test]
fn unavailable_skips_hooks() {
    let block = json!([{"matcher":"Bogus|Bash","hooks":[
        {"type":"command","command":"echo hook >> marker; exit 2"}
    ]}]);
    let settings = json!({"permissions":{"deny":["Bash"]},"hooks":{
        "PreToolUse":block,"PostToolUse":block,"PostToolUseFailure":block
    }});
    let mut setup = probe("tools: Read, Bash");
    setup.settings.push(("user", settings.to_string()));
    let calls = pair(
        tool_use_script("msg_bad", "unknown", "Bogus", "{}"),
        tool_use_script("msg_tool", "disabled", "Bash", r#"{"command":"true"}"#),
    );
    let run = ToolRun::new(ARGS, &setup, |_| {
        vec![
            calls.clone(),
            delegate(typed("probe-agent")),
            calls.clone(),
            text_script("msg_sub", "done"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    assert!(!run.dirs.workspace.join("marker").exists());
    check_output(&run, &json!({"permission_denials":[]}));
    assert_eq!(tools_of(&body(&run, 2)), ["Read"]);
    for i in [1, 3] {
        let results = run.tool_results(i);
        assert_eq!(
            results[0]["content"].str(),
            "<tool_use_error>Error: No such tool available: Bogus</tool_use_error>"
        );
        let suffix = if i == 1 {
            ". Bash is disabled for this session, in subagents as well as here."
        } else {
            ""
        };
        assert_eq!(
            results[1]["content"].str(),
            format!("<tool_use_error>Error: No such tool available: Bash{suffix}</tool_use_error>")
        );
    }
}

#[test]
fn withheld_skips_hooks() {
    let mut setup = files(&[PROBE]);
    let settings = json!({"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[
        {"type":"command","command":"echo hook >> marker; exit 2"}
    ]}]}});
    setup.settings.push(("user", settings.to_string()));
    let call = tool_use_script("msg_tool", "child_call", "Bash", r#"{"command":"true"}"#);
    let run = started(&setup, typed("probe-agent"), &[call]);
    assert!(!run.dirs.workspace.join("marker").exists());
    assert_eq!(run.tool_results(2)[0]["content"].str(), not_offered("Bash"));
    check_output(&run, &json!({"permission_denials":[]}));
}

#[test]
fn file_exclusion_skips_hooks() {
    let mut setup = probe("disallowedTools: Read");
    setup.files.push(("ws/file.txt", "hidden data"));
    let hook =
        |command: &str| json!([{"matcher":"Read","hooks":[{"type":"command","command":command}]}]);
    let settings = json!({"hooks":{
        "PreToolUse":hook("echo pre > pre-marker"),
        "PostToolUse":hook("echo post > post-marker")
    }});
    setup.settings.push(("user", settings.to_string()));
    let call = tool_use_script(
        "msg_tool",
        "child_call",
        "Read",
        r#"{"file_path":"file.txt"}"#,
    );
    let run = started(&setup, typed("probe-agent"), &[call]);
    assert!(!run.dirs.workspace.join("pre-marker").exists());
    assert!(!run.dirs.workspace.join("post-marker").exists());
    let result = &run.tool_results(2)[0];
    assert_eq!(result["content"].str(), not_offered("Read"));
    assert!(result["is_error"].bool());
    check_output(&run, &json!({"permission_denials":[]}));
}

#[test]
fn cli_exclusions() {
    let args = [ARGS, &["--disallowedTools", "Bash"]].concat();
    for (fields, expected) in [
        ("tools: Read, Bash", &["Read"][..]),
        ("tools: \"*\"", &SUBAGENT_OFFERED[..]),
    ] {
        let run = ToolRun::new(&args, &probe(fields), |_| {
            vec![delegate(typed("probe-agent")), text_script("msg_sub", "ok")]
        });
        // All tools are Agent too (f12-background-and-delegated-work/02), less Bash.
        let expected: Vec<&str> = (expected.iter().copied())
            .filter(|tool| *tool != "Bash")
            .collect();
        assert_eq!(tools_of(&body(&run, 1)), expected);
        assert_eq!(stats(&run)["completed"], 1);
    }
}

#[test]
fn parent_ask() {
    let mut setup = probe("tools: Read");
    setup.files.push(("ws/file.txt", "hidden data"));
    let args = json!({"file_path":"file.txt"});
    let call = tool_use_script("msg_tool", "child_call", "Read", &args.to_string());
    let allowed = started(&setup, typed("probe-agent"), std::slice::from_ref(&call));
    assert!(allowed.tool_results(2)[0]["content"]
        .str()
        .contains("hidden data"));
    setup
        .settings
        .push(("user", json!({"permissions":{"ask":["Read"]}}).to_string()));
    let parent = ToolRun::new(ARGS, &setup, |_| vec![call.clone()]);
    let child = started(&setup, typed("probe-agent"), &[call]);
    assert_eq!(tools_of(&body(&child, 1)), ["Read"]);
    assert!(child.tool_results(2)[0]["is_error"].bool());
    assert_eq!(child.tool_results(2), parent.tool_results(1));
    check_output(
        &child,
        &json!({"permission_denials":[{"tool_name":"Read","tool_use_id":"child_call","tool_input":args}]}),
    );
}

/// An agent without a list has the tools of the Session's servers as its other tools
/// (fixtures/background/agent-mcp-servers-print.json, session-all), and an entry of a list that
/// names one gives it (session-listed).
#[test]
fn parent_server() {
    for fields in ["tools: Read, mcp__peer__echo", ""] {
        let mut setup = probe(fields);
        setup.env.push(("ENABLE_TOOL_SEARCH", "false".into()));
        let run = ToolRun::new_with_argv(
            |root| {
                let config = json!({"mcpServers":{"peer":mcp::server(root, "peer", &[])}});
                let path = root.join("peer.json");
                fs::write(&path, config.to_string()).unwrap();
                [ARGS, &["--mcp-config", path.to_str().unwrap()]]
                    .concat()
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            },
            &setup,
            |_| vec![delegate(typed("probe-agent")), text_script("msg_sub", "ok")],
        );
        assert_eq!(stats(&run)["completed"], 1);
        let offered = run.offered();
        assert!(offered[0].iter().any(|name| name == "mcp__peer__echo"));
        match fields {
            "" => assert!(offered[1].iter().any(|name| name == "mcp__peer__echo")),
            _ => assert_eq!(offered[1], ["Read", "mcp__peer__echo"]),
        }
    }
}

#[test]
fn ignored_agent_settings() {
    let setup = probe(
        r#"tools: Bash
permissionMode: bypassPermissions
hooks:
  PreToolUse:
    - matcher: Bash
      hooks:
        - type: command
          command: echo hook > hook-marker
mcpServers:
  - probe:
      command: bash
      args: ["-c", "echo server > server-marker"]"#,
    );
    let args = json!({"command":"mkdir mode-marker"});
    let call = tool_use_script("msg_tool", "child_call", "Bash", &args.to_string());
    let run = started(&setup, typed("probe-agent"), &[call]);
    assert_eq!(tools_of(&body(&run, 1)), ["Bash"]);
    assert!(run.tool_results(2)[0]["is_error"].bool());
    check_output(
        &run,
        &json!({"permission_denials":[{"tool_name":"Bash","tool_use_id":"child_call","tool_input":args}]}),
    );
    for marker in ["mode-marker", "hook-marker", "server-marker"] {
        assert!(!run.dirs.workspace.join(marker).exists(), "{marker}");
    }
}

#[test]
fn file_agents_are_listed_with_their_tools() {
    let run = ToolRun::new(ARGS, &files(&[PROBE, HELPER]), |_| {
        vec![text_script("msg_ok", "OK.")]
    });
    let line = common::agent_type_line;
    let expected = [
        "Agent types the Agent tool can start:",
        line("Explore"),
        GENERAL_LINE,
        line("Plan"),
        "- probe-agent: PROBE_AGENT_DESC (Tools: Read)",
        line("statusline-setup"),
        "- user-helper: USER_DESC (Tools: All tools)",
    ]
    .join("\n");
    assert!(environment(&body(&run, 0)).contains(&expected));
}

/// fixtures/background/subagent-custom-print.json: the project file's agent gets only Read, its
/// body as its instructions and the plain prompt, in a trusted Workspace and in an untrusted
/// one alike.
#[test]
fn custom_type() {
    for trusted in [true, false] {
        let setup = Setup {
            trusted,
            ..files(&[PROBE, HELPER, SKILL])
        };
        let run = started(&setup, typed("probe-agent"), &[]);
        assert_eq!(run.requests.len(), 3);
        let [first, child] = [0, 1].map(|i| body(&run, i));
        assert!(environment(&first).contains("- probe-agent: PROBE_AGENT_DESC (Tools: Read)"));
        assert!(environment(&first).contains(SKILLS));
        assert_eq!(tools_of(&child), ["Read"]);
        let system = child["system"].as_array().unwrap();
        assert_eq!(system.len(), 3);
        assert_eq!(system[..2], first["system"].as_array().unwrap()[..2]);
        assert_eq!(system[2]["text"], format!("PROBE_AGENT_BODY\n\n{FRAME}"));
        assert!(!attributed(&child, "Say PROBE_OK."));
        let environment = environment(&child);
        for listing in ["Agent types the Agent tool", SKILLS, "deferred tools"] {
            assert!(!environment.contains(listing), "{listing}");
        }
        assert!(run.tool_results(2)[0]["content"]
            .str()
            .contains("\n  PROBE_OK done\n"));
        let stats = stats(&run);
        assert_eq!(stats["spawned"], 1);
        assert_eq!(stats["requested"]["foreground"], 1);
        assert_eq!(stats["completed"], 1);
        assert_eq!(stats["by_type"], json!({"probe-agent":1}));
        check_output(&run, &json!({"result":"MAIN_DONE","permission_denials":[]}));
        assert!(!run.stderr().to_lowercase().contains("agent"), "{trusted}");
    }
}

/// fixtures/background/subagent-tools-print.json, pm-agent-custom-tools.
#[test]
fn undeclared_tool() {
    let args = json!({"command":"mkdir probe-dir-5","description":"Create probe-dir-5"});
    let call = tool_use_script("msg_tool", "child_call", "Bash", &args.to_string());
    let run = started(&files(&[PROBE]), typed("probe-agent"), &[call]);
    assert_eq!(run.requests.len(), 4);
    let result = &run.tool_results(2)[0];
    assert_eq!(result["content"].str(), not_offered("Bash"));
    assert!(result["is_error"].bool());
    assert!(!run.dirs.workspace.join("probe-dir-5").exists());
    assert!(run.tool_results(3)[0]["content"]
        .str()
        .contains("\ntool_uses: 1\n"));
    check_output(&run, &json!({"permission_denials":[]}));
}

#[test]
fn undeclared_agent() {
    let call = tool_use_script("msg_tool", "child_call", "Agent", &input().to_string());
    let run = started(&files(&[PROBE]), typed("probe-agent"), &[call]);
    assert_eq!(run.requests.len(), 4);
    let result = &run.tool_results(2)[0];
    assert_eq!(result["content"].str(), not_offered("Agent"));
    assert!(result["is_error"].bool());
    assert_eq!(stats(&run)["spawned"], 1);
}

#[test]
fn undeclared_name_that_is_no_tool() {
    let call = tool_use_script("msg_tool", "child_call", "Bogus", "{}");
    let run = started(&files(&[PROBE]), typed("probe-agent"), &[call]);
    assert_eq!(
        run.tool_results(2)[0]["content"].str(),
        "<tool_use_error>Error: No such tool available: Bogus</tool_use_error>"
    );
}

#[test]
fn unknown_type_lists_the_types() {
    let (run, text) = refused(&files(&[PROBE, HELPER]), ARGS, typed("nope"));
    assert_eq!(
        text,
        "Agent type 'nope' not found. Available agents: Explore, general-purpose, Plan, probe-agent, statusline-setup, user-helper"
    );
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 0);
    assert_eq!(stats["by_type"], json!({}));
}

#[test]
fn undeclared_tools_give_the_usual_offer() {
    let run = started(&files(&[PROBE, HELPER, SKILL]), typed("user-helper"), &[]);
    assert_eq!(run.requests.len(), 3);
    let child = body(&run, 1);
    assert_eq!(tools_of(&child), SUBAGENT_OFFERED);
    assert_eq!(
        child["system"][2]["text"],
        format!("USER_HELPER_BODY\n\n{FRAME}")
    );
    assert!(attributed(&child, "Say PROBE_OK."));
    let environment = environment(&child);
    assert!(environment.contains(SKILLS));
    assert!(environment.contains(&child_announcement()));
    assert!(!environment.contains("Agent types the Agent tool"));
    assert_eq!(stats(&run)["by_type"], json!({"user-helper":1}));
}

#[test]
fn declared_tools_are_offered_in_declared_order() {
    let multi = (
        "ws/.ryuzi/agents/multi-agent.md",
        "---\nname: multi-agent\ndescription: MULTI_DESC\ntools: Grep, Read, Bogus, NotebookEdit, Bash(git *)\n---\nMULTI_BODY\n",
    );
    let run = started(&files(&[multi, SKILL]), typed("multi-agent"), &[]);
    assert_eq!(run.requests.len(), 3);
    let [first, child] = [0, 1].map(|i| body(&run, i));
    assert!(environment(&first).contains(
        "- multi-agent: MULTI_DESC (Tools: Grep, Read, Bogus, NotebookEdit, Bash(git *))\n"
    ));
    assert_eq!(tools_of(&child), ["Grep", "Read", "NotebookEdit", "Bash"]);
    let notebook = &child["tools"][2]["input_schema"]["properties"];
    assert!(notebook["notebook_path"].is_object());
    assert!(attributed(&child, "Say PROBE_OK."));
    let environment = environment(&child);
    assert!(!environment.contains(SKILLS));
    assert!(!environment.contains("deferred tools"));
}

#[test]
fn star_declares_nothing() {
    let star = (
        "ws/.ryuzi/agents/star-agent.md",
        "---\nname: star-agent\ndescription: STAR_DESC\ntools: \"*\"\n---\nSTAR_BODY\n",
    );
    let run = started(&files(&[star]), typed("star-agent"), &[]);
    let [first, child] = [0, 1].map(|i| body(&run, i));
    assert!(environment(&first).contains("- star-agent: STAR_DESC (Tools: All tools)"));
    assert_eq!(tools_of(&child), SUBAGENT_OFFERED);
}

#[test]
fn empty_tools_offer_nothing() {
    let none = (
        "ws/.ryuzi/agents/none-agent.md",
        "---\nname: none-agent\ndescription: NONE_DESC\ntools:\n---\nNONE_BODY\n",
    );
    let run = started(&files(&[none]), typed("none-agent"), &[]);
    assert_eq!(run.requests.len(), 3);
    let [first, child] = [0, 1].map(|i| body(&run, i));
    assert!(environment(&first).contains("- none-agent: NONE_DESC (Tools: All tools)"));
    assert_eq!(tools_of(&child), [""; 0]);
    assert!(!attributed(&child, "Say PROBE_OK."));
    assert!(run.tool_results(2)[0]["content"]
        .str()
        .starts_with("[Subagent hand-back]"));
    assert_eq!(stats(&run)["completed"], 1);
}

fn check_zero_tools(run: &ToolRun, agent: &str) {
    let stats = stats(run);
    assert_eq!(stats["spawned"], 1);
    assert_eq!(stats["failed"], 1);
    assert_eq!(stats["completed"], 0);
    assert_eq!(stats["by_type"], json!({agent:1}));
}

#[test]
fn tools_that_resolve_to_nothing() {
    let bogus = (
        "ws/.ryuzi/agents/bogus-agent.md",
        "---\nname: bogus-agent\ndescription: BOGUS_DESC\ntools: Bogus, Nope\n---\nBOGUS_BODY\n",
    );
    let (run, text) = refused(&files(&[bogus]), ARGS, typed("bogus-agent"));
    assert_eq!(
        text,
        zero_tools("bogus-agent", "unrecognized [Bogus, Nope]")
    );
    check_zero_tools(&run, "bogus-agent");
    let nested = (
        "ws/.ryuzi/agents/nested-agent.md",
        "---\nname: nested-agent\ndescription: NESTED_DESC\ntools: Agent, Bogus\n---\nNESTED_BODY\n",
    );
    let (run, text) = refused(&files(&[nested]), ARGS, typed("nested-agent"));
    let reasons = "unrecognized [Bogus]; not available to subagents [Agent]";
    assert_eq!(text, zero_tools("nested-agent", reasons));
    check_zero_tools(&run, "nested-agent");
}

#[test]
fn a_disabled_tool_resolves_to_nothing() {
    let argv = [ARGS, &["--disallowedTools", "Read"]].concat();
    let (run, text) = refused(&files(&[PROBE]), &argv, typed("probe-agent"));
    assert_eq!(text, zero_tools("probe-agent", "unrecognized [Read]"));
    check_zero_tools(&run, "probe-agent");
    assert!(environment(&body(&run, 0)).contains("- probe-agent: PROBE_AGENT_DESC (Tools: Read)"));
}

#[test]
fn project_agent_hides_the_users() {
    let project = (
        "ws/.ryuzi/agents/user-helper.md",
        "---\nname: user-helper\ndescription: PROJECT_DESC\ntools: Glob\n---\nPROJECT_BODY\n",
    );
    let run = started(&files(&[HELPER, project]), typed("user-helper"), &[]);
    let [first, child] = [0, 1].map(|i| body(&run, i));
    let listed = environment(&first);
    assert!(listed.contains("- user-helper: PROJECT_DESC (Tools: Glob)"));
    assert!(!listed.contains("USER_DESC"));
    assert_eq!(tools_of(&child), ["Glob"]);
    assert_eq!(
        child["system"][2]["text"],
        format!("PROJECT_BODY\n\n{FRAME}")
    );
}

#[test]
fn general_purpose_file_replaces_the_built_in_type() {
    let general = (
        "ws/.ryuzi/agents/general-purpose.md",
        "---\nname: general-purpose\ndescription: GP_FILE_DESC\ntools: Read\n---\nGP_FILE_BODY\n",
    );
    for input in [typed("general-purpose"), input()] {
        let run = started(&files(&[general]), input, &[]);
        let [first, child] = [0, 1].map(|i| body(&run, i));
        let listed = environment(&first);
        assert!(listed.contains("\n- general-purpose: GP_FILE_DESC (Tools: Read)"));
        assert!(!listed.contains(GENERAL_LINE));
        assert_eq!(tools_of(&child), ["Read"]);
        assert_eq!(
            child["system"][2]["text"],
            format!("GP_FILE_BODY\n\n{FRAME}")
        );
        assert_eq!(stats(&run)["by_type"], json!({"general-purpose":1}));
    }
}

#[test]
fn type_name_ignores_case_and_separators() {
    let run = started(&files(&[PROBE]), typed("Probe_Agent"), &[]);
    assert_eq!(tools_of(&body(&run, 1)), ["Read"]);
    assert_eq!(stats(&run)["by_type"], json!({"probe-agent":1}));
}

#[test]
fn ambiguous_type() {
    let lined = (
        "ws/.ryuzi/agents/lined.md",
        "---\nname: probe_agent\ndescription: LINED_DESC\n---\nLINED_BODY\n",
    );
    let (run, text) = refused(&files(&[PROBE, lined]), ARGS, typed("ProbeAgent"));
    assert_eq!(text, "Agent type 'ProbeAgent' is ambiguous \u{2014} matches probe-agent, probe_agent. Use the exact name: probe-agent or probe_agent");
    assert_eq!(stats(&run)["spawned"], 0);
}

#[test]
fn types_are_counted_in_the_order_of_their_first_launch() {
    let run = ToolRun::new(ARGS, &files(&[PROBE, HELPER]), |_| {
        let mut scripts = Vec::new();
        for (n, kind) in ["user-helper", "probe-agent", "user-helper"]
            .iter()
            .enumerate()
        {
            scripts.push(tool_use_script(
                &format!("msg_delegate_{n}"),
                &format!("toolu_sa_{n}"),
                "Agent",
                &typed(kind).to_string(),
            ));
            scripts.push(text_script(&format!("msg_sub_{n}"), "done"));
        }
        scripts.push(text_script("msg_main", "MAIN_DONE"));
        scripts
    });
    assert_eq!(run.requests.len(), 7);
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 3);
    assert_eq!(stats["completed"], 3);
    assert!(run
        .stdout()
        .contains(r#""by_type":{"user-helper":2,"probe-agent":1}"#));
}

#[test]
fn empty_body_leaves_the_frame() {
    let empty = (
        "ws/.ryuzi/agents/probe-agent.md",
        "---\nname: probe-agent\ndescription: PROBE_AGENT_DESC\ntools: Read\n---\n",
    );
    let run = started(&files(&[empty]), typed("probe-agent"), &[]);
    assert_eq!(body(&run, 1)["system"][2]["text"], FRAME);
}

/// An agent file's type is launched in the background as it is started in the foreground: with
/// the tools its file declares and its body as its instructions.
#[test]
fn background_file_agent() {
    let mut args = typed("probe-agent");
    args["run_in_background"] = json!(true);
    let child = [text_script("msg_sub", "PROBE_OK done")];
    let run = launched(ARGS, &files(&[PROBE]), args, &child);
    assert_eq!(run.requests.len(), 4);
    let launch = launch(&run, nth(&run, false, 1), 0);
    let child = body(&run, nth(&run, true, 0));
    assert_eq!(tools_of(&child), ["Read"]);
    assert_eq!(
        child["system"][2]["text"],
        format!("PROBE_AGENT_BODY\n\n{FRAME}")
    );
    assert!(!attributed(&child, "Say PROBE_OK."));
    assert_notified(
        &run,
        3,
        &launch,
        ("toolu_sa_pr_1", "Run the agent"),
        Ok(("PROBE_OK done", 0)),
    );
    let stats = stats(&run);
    assert_eq!(stats["requested"]["background"], 1);
    assert_eq!(stats["started_in_background"], 1);
    assert_eq!(stats["by_type"], json!({"probe-agent":1}));
}

/// An agent file whose tools list resolves to nothing is refused in the background as in the
/// foreground: the call is counted with its type and as failed, and nothing is launched.
#[test]
fn tools_that_resolve_to_nothing_in_the_background() {
    let bogus = (
        "ws/.ryuzi/agents/bogus-agent.md",
        "---\nname: bogus-agent\ndescription: BOGUS_DESC\ntools: Bogus, Nope\n---\nBOGUS_BODY\n",
    );
    let mut args = typed("bogus-agent");
    args["run_in_background"] = json!(true);
    let (run, text) = refused(&files(&[bogus]), ARGS, args);
    assert_eq!(
        text,
        zero_tools("bogus-agent", "unrecognized [Bogus, Nope]")
    );
    check_zero_tools(&run, "bogus-agent");
    let stats = stats(&run);
    assert_eq!(stats["requested"]["background"], 1);
    assert_eq!(stats["started_in_background"], 0);
}

/// The Agent tool beside deny rules that take types away (fixtures/background/
/// workflow-agent-types-print.json, agentCases): the list of types leaves them out, and a call of
/// one, by its exact name, by another spelling of it or as the type a call without one gets, is
/// refused with the rule and its source, a rule under the tool's older name included. A built-in
/// type whose listed tools are all denied is unavailable. Beside a rule for the fork type the
/// tool does not describe it. No refusal starts or counts a sub-agent. The recording also lists
/// the type `claude`, which Ryuzi does not offer.
#[test]
fn a_type_the_rules_deny_is_not_listed_and_its_call_is_refused() {
    let recorded = common::fixture("background/workflow-agent-types-print.json");
    let fixture: Value = serde_json::from_str(&recorded.to_text()).unwrap();
    let agents = fixture["cases"][0]["agents"].to_string();
    let argv = [ARGS, &["--agents", &agents]].concat();
    let cases = fixture["agentCases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let setup = Setup {
            trusted: true,
            settings: vec![("local", case["localSettings"].to_string())],
            ..Setup::default()
        };
        let calls = case["calls"].as_array().unwrap();
        let id = |n: usize| format!("toolu_denied_{n}");
        let run = ToolRun::new(&argv, &setup, |_| {
            let calls = calls.iter().enumerate();
            calls
                .map(|(n, call)| {
                    let input = call["input"].to_string();
                    tool_use_script(&format!("msg_{n}"), &id(n), "Agent", &input)
                })
                .collect()
        });
        assert_eq!(run.requests.len(), calls.len() + 1, "{name}");
        for (n, call) in calls.iter().enumerate() {
            let results = run.tool_results(n + 1);
            let result = results.last().unwrap();
            assert_eq!(result["tool_use_id"].str(), id(n), "{name}");
            assert!(result["is_error"].bool(), "{name} {n}");
            let recorded = call["content"].as_str().unwrap().replace("claude, ", "");
            assert_eq!(result["content"].str(), recorded, "{name} {n}");
        }
        let request = body(&run, 0);
        let recorded = case["agentTypesListed"].as_array().unwrap().iter();
        let recorded: Vec<&str> = recorded.map(|kind| kind.as_str().unwrap()).collect();
        let listed: Vec<&str> = environment(&request)
            .lines()
            .filter_map(|line| line.strip_prefix("- ")?.split_once(": "))
            .map(|(kind, _)| kind)
            .filter(|kind| fixture_types().contains(kind))
            .collect();
        assert_eq!(listed, recorded[1..], "{name}");
        let tools = request["tools"].as_array().unwrap();
        let agent = tools.iter().find(|tool| tool["name"] == "Agent").unwrap();
        let described = agent["description"].as_str().unwrap().contains("fork");
        assert_eq!(described, case["agentToolDescribesFork"] == true, "{name}");
        let stats = stats(&run);
        assert_eq!(stats["spawned"], 0, "{name}");
        assert_eq!(stats["by_type"], json!({}), "{name}");
    }
}

/// The types the recording's launches have, without `claude`.
fn fixture_types() -> [&'static str; 8] {
    [
        "Explore",
        "general-purpose",
        "modeled",
        "Plan",
        "reader",
        "reviewer",
        "shellonly",
        "statusline-setup",
    ]
}

/// The type is looked up before the background member is read.
#[test]
fn unknown_type_in_the_background() {
    let mut args = typed("nope");
    args["run_in_background"] = json!(true);
    let (run, text) = refused(&files(&[PROBE]), ARGS, args);
    assert_eq!(
        text,
        "Agent type 'nope' not found. Available agents: Explore, general-purpose, Plan, probe-agent, statusline-setup"
    );
    let stats = stats(&run);
    assert_eq!(stats["spawned"], 0);
    assert_eq!(stats["by_type"], json!({}));
}

/// A tool that is disabled for the Session keeps the text it has in any sub-agent, also when
/// the agent file's tools list leaves it out.
#[test]
fn undeclared_tool_that_the_session_disables() {
    let args = json!({"command":"mkdir probe-dir-6","description":"Create probe-dir-6"});
    let call = tool_use_script("msg_tool", "child_call", "Bash", &args.to_string());
    let argv = [ARGS, &["--disallowedTools", "Bash"]].concat();
    let run = ToolRun::new(&argv, &files(&[PROBE]), |_| {
        vec![
            delegate(typed("probe-agent")),
            call.clone(),
            text_script("msg_sub", "PROBE_OK done"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    assert_eq!(run.requests.len(), 4);
    assert_eq!(tools_of(&body(&run, 1)), ["Read"]);
    let result = &run.tool_results(2)[0];
    assert_eq!(
        result["content"].str(),
        "<tool_use_error>Error: No such tool available: Bash</tool_use_error>"
    );
    assert!(result["is_error"].bool());
    assert!(!run.dirs.workspace.join("probe-dir-6").exists());
    check_output(&run, &json!({"permission_denials":[]}));
}

/// A plugin's qualified agent type runs with its file body; its skill stays listed.
#[test]
fn plugin_agents_are_no_types() {
    let setup = files(&[
        PROBE,
        (
            "ws/plug/.ryuzi-plugin/plugin.json",
            "{\"name\":\"plug\",\"version\":\"0.0.1\",\"description\":\"Plug\"}\n",
        ),
        (
            "ws/plug/skills/plug-skill/SKILL.md",
            "---\nname: plug-skill\ndescription: PLUG_SKILL_DESC\n---\nPlug.\n",
        ),
        (
            "ws/plug/agents/plug-agent.md",
            "---\nname: plug-agent\ndescription: PLUG_AGENT_DESC\n---\nPLUG_AGENT_BODY\n",
        ),
    ]);
    let argv = [ARGS, &["--plugin-dir", "plug"]].concat();
    let run = ToolRun::new(&argv, &setup, |_| {
        vec![
            delegate(typed("plug:plug-agent")),
            text_script("msg_sub", "PROBE_OK done"),
            text_script("msg_main", "MAIN_DONE"),
        ]
    });
    let first = body(&run, 0);
    let environment = environment(&first);
    assert!(environment.contains("PLUG_SKILL_DESC"));
    assert!(environment.contains("- probe-agent: PROBE_AGENT_DESC (Tools: Read)"));
    assert!(environment.contains("- plug:plug-agent: PLUG_AGENT_DESC (Tools: All tools)"));
    assert_eq!(stats(&run)["completed"], 1);
    assert_eq!(
        body(&run, 1)["system"][2]["text"],
        format!("PLUG_AGENT_BODY\n\n{FRAME}")
    );
}

/// The comparator's inline and installed print listings, under the names given by the
/// shell's plugin inventory and ADR 0066's merge order.
fn plugin_agent_recording() -> Value {
    serde_json::from_str(
        &common::fixture("extensions/plugin-agents-inline-and-installed-print.json").to_text(),
    )
    .unwrap()
}

fn recorded_plugin_files(recording: &Value, case: &Value, folder: &str) -> Vec<(String, Vec<u8>)> {
    let mut manifest = recording["contributions"]["pluginManifest"].clone();
    manifest["name"] = case["plugin"].clone();
    vec![
        (
            format!("{folder}/.ryuzi-plugin/plugin.json"),
            manifest.to_string().into_bytes(),
        ),
        (
            format!("{folder}/agents/probe-agent.md"),
            recording["contributions"]["agents/probe-agent.md"]
                .as_str()
                .unwrap()
                .as_bytes()
                .to_vec(),
        ),
    ]
}

fn check_plugin_agent_listing(run: &ToolRun, case: &Value) {
    assert_eq!(run.code(), Some(0), "{}", run.stderr());
    let first = body(run, 0);
    let environment = environment(&first);
    let line = case["expect"]["agentLine"].as_str().unwrap();
    let name = line.split_once(": ").unwrap().0;
    let types: Vec<_> = environment
        .lines()
        .filter(|line| line.starts_with("- general-purpose:") || line.contains(" (Tools: "))
        .map(|line| line.split_once(": ").unwrap().0)
        .collect();
    // The recorded types without the comparator's claude, with this run's own probe-agent and
    // user-helper among them.
    let recorded: Vec<String> = (case["expect"]["agentTypes"].as_array().unwrap().iter())
        .map(|name| format!("- {}", name.as_str().unwrap()))
        .filter(|name| name != "- claude")
        .collect();
    let own = ["- probe-agent", "- user-helper"];
    let without_own: Vec<String> = (types.iter())
        .filter(|name| !own.contains(name))
        .map(|name| name.to_string())
        .collect();
    assert_eq!(without_own, recorded);
    assert_eq!(
        types,
        [
            "- Explore",
            "- general-purpose",
            name,
            "- Plan",
            "- probe-agent",
            "- statusline-setup",
            "- user-helper"
        ]
    );
    assert!(
        environment.lines().any(|actual| actual == line),
        "missing {line}"
    );
}

#[test]
fn inline_plugin_agent_is_listed() {
    let recording = plugin_agent_recording();
    let case = &recording["cases"][0];
    let setup = Setup {
        trusted: true,
        contents: recorded_plugin_files(&recording, case, "ws/inline-probe"),
        ..files(&[PROBE, HELPER])
    };
    let run = ToolRun::new(
        &["-p", "hello", "--plugin-dir", "inline-probe"],
        &setup,
        |_| vec![text_script("msg_ok", "OK.")],
    );
    check_plugin_agent_listing(&run, case);
}

/// Seed exactly the installed directory marketplace and records the comparator launch uses.
fn installed_plugin_agent(scope: &'static str, trusted: bool) {
    let recording = plugin_agent_recording();
    let case = &recording["cases"][1];
    let mut contents =
        recorded_plugin_files(&recording, case, "ws/probe-market/plugins/market-probe");
    contents.extend(recorded_plugin_files(
        &recording,
        case,
        "root/config/plugins/cache/probe-market/market-probe/0.0.1",
    ));
    contents.push((
        "ws/probe-market/.ryuzi-plugin/marketplace.json".into(),
        recording["contributions"]["marketplace"]
            .to_string()
            .into_bytes(),
    ));
    let setup = Setup {
        trusted,
        contents,
        settings: vec![(scope, case["userSettings"].to_string())],
        ..files(&[PROBE, HELPER])
    };
    let run = ToolRun::new_with_argv(
        |root| {
            let plugins = root.join("config/plugins");
            fs::create_dir_all(&plugins).unwrap();
            let market = root.join("ws/probe-market");
            fs::write(
                plugins.join("known_marketplaces.json"),
                json!({"probe-market": {"source": {"source": "directory", "path": market}, "installLocation": market}}).to_string(),
            ).unwrap();
            fs::write(
                plugins.join("installed_plugins.json"),
                json!({"version": 2, "plugins": {"market-probe@probe-market": [{
                    "scope": "user", "installPath": plugins.join("cache/probe-market/market-probe/0.0.1"),
                    "version": "0.0.1"
                }]}}).to_string(),
            ).unwrap();
            vec!["-p".into(), "hello".into()]
        },
        &setup,
        |_| vec![text_script("msg_ok", "OK.")],
    );
    check_plugin_agent_listing(&run, case);
}

#[test]
fn enabled_installed_plugin_agent_is_listed() {
    installed_plugin_agent("user", true);
}

#[test]
fn withheld_installed_plugin_agent_is_listed() {
    // An untrusted Workspace's project-only enablement withholds hooks and servers, not agents.
    installed_plugin_agent("project", false);
}
