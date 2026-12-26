//! The permission mode and the skills of a `--agents` definition in print mode (F12 R14), against
//! fixtures/background/agent-modes-print.json: every pair of a Session's mode and a definition's.
//! What the recording says after a refusal's first sentence is guidance, which is Ryuzi's own
//! (ADR 0025), and its `.claude/` files are `.ryuzi/` files here (ADR 0005).
use super::*;
use common::mock::{text_script, tool_uses_script};
use serde_json::Value;

const ARGS: [&str; 7] = [
    "-p",
    "Do the work.",
    "--output-format",
    "stream-json",
    "--verbose",
    "--agents",
    "agents.json",
];

fn recording() -> Value {
    serde_json::from_str(&common::fixture("background/agent-modes-print.json").to_text()).unwrap()
}

/// The definitions of one type for each mode of `named`, which its instructions name too.
fn types<'a>(named: impl Iterator<Item = &'a str>) -> Value {
    let types = named.map(|mode| {
        let mut definition = json!({
            "description": "DESC", "prompt": prompt(mode), "tools": ["Read", "Write"]
        });
        if mode != "none" {
            definition["permissionMode"] = json!(mode);
        }
        (mode.to_owned(), definition)
    });
    Value::Object(types.collect())
}

/// The instructions of the type that names `mode`, which only its sub-agent's requests hold.
fn prompt(mode: &str) -> String {
    format!("PROMPT_{mode}.")
}

fn agent(id: &str, kind: &str, background: bool) -> (String, String) {
    let input = json!({"description": "Review it", "prompt": "Review CHILD_TASK.",
        "subagent_type": kind, "run_in_background": background});
    (id.to_owned(), input.to_string())
}

fn delegate(kind: &str) -> String {
    let (id, input) = agent(&format!("call_{kind}"), kind, false);
    tool_use_script(&format!("msg_{kind}"), &id, "Agent", &input)
}

/// `script` for the main conversation alone, whose requests hold no type's instructions.
fn main_reply(script: String) -> String {
    format!("@unless PROMPT_\n\n{script}")
}

/// The directive that keeps a reply for the sub-agents of the type `kind`.
fn route(kind: &str) -> String {
    format!("@match {}\n", prompt(kind))
}

/// The file the sub-agent of the type `kind` writes in the workspace, and the one outside it.
fn files(workspace: &Path, kind: &str) -> [PathBuf; 2] {
    let root = workspace.parent().unwrap();
    [
        workspace.join(format!("{kind}-in.txt")),
        root.join("outside").join(format!("{kind}-out.txt")),
    ]
}

/// The replies of the sub-agent of the type `kind`, each after `route`: its two Writes, then its
/// report.
fn writes(workspace: &Path, kind: &str, route: &str) -> Vec<String> {
    let calls = files(workspace, kind).into_iter().zip(["in", "out"]);
    let calls = calls.map(|(path, place)| {
        let input = json!({"file_path": path, "content": "TEXT\n"}).to_string();
        let id = format!("{kind}_{place}");
        tool_use_script(&format!("msg_{id}"), &id, "Write", &input)
    });
    let report = text_script(&format!("msg_{kind}_end"), "CHILD_DONE");
    calls
        .chain([report])
        .map(|script| format!("{route}{script}"))
        .collect()
}

/// A run with the definitions `types` and `args` after the other arguments, however it ends.
fn started(args: &[&str], types: &Value, scripts: impl Fn(&Path) -> Vec<String>) -> ToolRun {
    configured(json!({}), args, types, scripts)
}

/// The same with the user's settings `user`.
fn configured(
    user: Value,
    args: &[&str],
    types: &Value,
    scripts: impl Fn(&Path) -> Vec<String>,
) -> ToolRun {
    let argv = [&ARGS[..], args].concat();
    ToolRun::new(&argv, &setup(user, types), scripts)
}

/// What a run with the definitions `types` and the user's settings `user` starts from.
fn setup(user: Value, types: &Value) -> Setup {
    // The skills of the recording, which a type has only where its definition names them.
    let recording = recording();
    let skills = recording["skills"]["files"].as_object().unwrap().iter();
    let skills = skills.map(|(file, text)| {
        let file = format!("ws/{}", file.replace(".claude/", ".ryuzi/"));
        (file, text.as_str().unwrap().into())
    });
    let types = ("ws/agents.json".to_owned(), types.to_string().into_bytes());
    Setup {
        settings: vec![
            ("local", recording["skills"]["localSettings"].to_string()),
            ("user", user.to_string()),
        ],
        contents: skills.chain([types]).collect(),
        folders: vec!["root/outside"],
        ..Setup::default()
    }
}

/// The same for a run that succeeds.
fn launched(args: &[&str], types: &Value, scripts: impl Fn(&Path) -> Vec<String>) -> ToolRun {
    let run = started(args, types, scripts);
    assert_eq!(run.code(), Some(0), "{args:?}: {}", run.stderr());
    run
}

/// The text and the error flag of the last result any request carries for the call `id`.
fn answer(run: &ToolRun, id: &str) -> (String, bool) {
    let bodies = run.requests.iter().rev();
    let mut bodies = bodies.map(|request| request["bodyUtf8"].str());
    let found = bodies.find_map(|body| {
        let body: Value = serde_json::from_str(body).unwrap();
        let messages = body["messages"].as_array()?.clone();
        let mut blocks = (messages.iter())
            .filter_map(|message| message["content"].as_array())
            .flatten();
        blocks.find(|block| block["tool_use_id"] == id).cloned()
    });
    let block = found.unwrap_or_else(|| panic!("no result of {id}"));
    let text = match &block["content"] {
        Value::String(text) => text.clone(),
        blocks => (blocks.as_array().unwrap().iter())
            .filter_map(|block| block["text"].as_str())
            .collect(),
    };
    (text, block["is_error"] == true)
}

/// The IDs of the denied calls the run's results list.
fn denied(run: &ToolRun) -> Vec<String> {
    let records = run.stdout().lines().map(|line| {
        let record: Value = serde_json::from_str(line).unwrap();
        record["permission_denials"].clone()
    });
    let denials = records.filter_map(|denials| denials.as_array().cloned());
    denials
        .flatten()
        .map(|denial| denial["tool_use_id"].as_str().unwrap().to_owned())
        .collect()
}

/// Asserts that the Writes of the type `kind` ended as `recorded` says, by the names of the
/// recording's texts.
fn assert_writes(run: &ToolRun, kind: &str, recorded: &[Value]) {
    let texts = &recording()["texts"];
    let denied = denied(run);
    let files = files(&run.dirs.workspace, kind);
    for ((path, place), name) in files.iter().zip(["in", "out"]).zip(recorded) {
        let id = format!("{kind}_{place}");
        let (text, error) = answer(run, &id);
        let expected = texts[name.as_str().unwrap()].as_str().unwrap();
        let expected = ryuzi_text(expected, &run.dirs.workspace);
        let expected = expected.replace("{path}", &path.to_string_lossy());
        match expected.split_once(" IMPORTANT: ") {
            Some((first, _)) => assert!(
                text.starts_with(&format!("{first} ")) && text.len() > first.len() + 1,
                "{id}: {text}"
            ),
            None => assert_eq!(text, expected, "{id}"),
        }
        let written = *name == "written";
        assert_eq!(error, !written, "{id}: {text}");
        assert_eq!(path.exists(), written, "{id}: {text}");
        assert_eq!(denied.contains(&id), !written, "{id}: {denied:?}");
    }
}

/// Runs one Session in the mode `session` whose sub-agents of every recorded type write in turn,
/// each within its call.
fn foreground(session: &str) {
    let recording = recording();
    let recorded = recording["foreground"][session].as_object().unwrap();
    let kinds = || recorded.keys().map(String::as_str);
    let run = launched(
        &["--permission-mode", session],
        &types(kinds()),
        |workspace| {
            let each = kinds()
                .flat_map(|kind| [vec![delegate(kind)], writes(workspace, kind, "")].concat());
            each.chain([text_script("msg_main", "MAIN_DONE")]).collect()
        },
    );
    assert_eq!(run.requests.len(), 4 * recorded.len() + 1, "{session}");
    for (kind, recorded) in recorded {
        assert_writes(&run, kind, recorded.as_array().unwrap());
    }
}

/// Ticket 76 (AC1, AC2): in the default mode a definition's own mode counts, but for
/// bypassPermissions and an auto that is not available.
#[test]
fn a_definitions_mode_counts_in_the_default_mode() {
    foreground("default");
}

/// A Session that asks nobody holds none of its definitions to that: one that names default is
/// asked about, and one that names acceptEdits writes.
#[test]
fn a_definitions_mode_counts_in_a_session_that_asks_nobody() {
    foreground("dontAsk");
}

/// In plan mode every definition plans; one that names dontAsk asks nobody.
#[test]
fn a_session_in_plan_mode_holds_over_a_definitions_mode() {
    foreground("plan");
}

#[test]
fn a_session_that_accepts_edits_holds_over_a_definitions_mode() {
    foreground("acceptEdits");
}

#[test]
fn a_session_that_bypasses_permissions_holds_over_a_definitions_mode() {
    foreground("bypassPermissions");
}

/// In the background, where nobody can be asked, a definition's mode counts as it does within the
/// call. The recording has one text for every question that is refused there; here each says what
/// it says within the call, as for a type without a mode (ledger, R14).
#[test]
fn a_definitions_mode_counts_in_the_background() {
    let recording = recording();
    for (session, recorded) in recording["background"].as_object().unwrap() {
        let recorded = recorded.as_object().unwrap();
        let kinds = || recorded.keys().map(String::as_str);
        let run = launched(
            &["--permission-mode", session],
            &types(kinds()),
            |workspace| {
                let calls = kinds().map(|kind| agent(&format!("call_{kind}"), kind, true));
                let calls: Vec<(String, String)> = calls.collect();
                let calls = calls
                    .iter()
                    .map(|(id, input)| (id.as_str(), "Agent", input.as_str()));
                let all = tool_uses_script("msg_all", &calls.collect::<Vec<_>>());
                let main = [all, text_script("msg_main", "MAIN_DONE")].map(main_reply);
                let each = kinds().flat_map(|kind| writes(workspace, kind, &(route(kind) + "\n")));
                main.into_iter().chain(each).collect()
            },
        );
        for (kind, recorded) in recorded {
            let within = recording["foreground"][session][kind].as_array().unwrap();
            let wrote = |name: &Value| *name == "written";
            let recorded = recorded.as_array().unwrap().iter().map(wrote);
            assert!(recorded.eq(within.iter().map(wrote)), "{session}, {kind}");
            assert_writes(&run, kind, within);
        }
    }
}

/// The mode of a sub-agent that another one starts builds on that one's: where that one accepts
/// edits, one whose definition names plan writes, as one without a mode does. The outer type of
/// the recording lists Agent among its tools, which gives it none here (ADR 0066): it lists none.
#[test]
fn a_nested_sub_agents_mode_builds_on_that_of_the_one_that_starts_it() {
    let recording = recording();
    let mut types = types(["acceptEdits", "plan", "none"].into_iter());
    types["acceptEdits"]
        .as_object_mut()
        .unwrap()
        .remove("tools");
    let run = launched(&[], &types, |workspace| {
        let mut scripts = vec![delegate("acceptEdits")];
        for kind in ["plan", "none"] {
            let mut writes = writes(workspace, kind, "");
            writes.remove(1);
            scripts.push(delegate(kind));
            scripts.extend(writes);
        }
        scripts.push(text_script("msg_outer", "OUTER_DONE"));
        scripts.push(text_script("msg_main", "MAIN_DONE"));
        scripts
    });
    assert_eq!(run.requests.len(), 9);
    for kind in ["plan", "none"] {
        let recorded = [recording["nested"][kind].clone()];
        assert_writes(&run, kind, &recorded);
    }
}

/// A mode or skills that the recorded schema does not take end the launch with its words, and
/// `manual` is the default mode. What it says of the other members is not all built (ledger, R14).
#[test]
fn a_mode_or_skills_the_schema_does_not_take_end_the_launch() {
    for case in recording()["schema"]["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        if name == "wrong-all" {
            continue;
        }
        let mut types = types(["none"].into_iter());
        let mut definition = types["none"].take();
        let members = case["members"].as_object().unwrap().clone();
        definition.as_object_mut().unwrap().extend(members);
        let types = json!({"reviewer": definition});
        let run = started(&["--permission-mode", "dontAsk"], &types, |workspace| {
            let mut writes = writes(workspace, "reviewer", "");
            writes.remove(1);
            let main = text_script("msg_main", "MAIN_DONE");
            [vec![delegate("reviewer")], writes, vec![main]].concat()
        });
        let code = case["exitCode"].as_i64().unwrap_or(0);
        let said = case["stderr"].as_str().unwrap_or("");
        let expected = ryuzi_text(said, &run.dirs.workspace);
        assert_eq!(run.stderr().replace("\r\n", "\n"), expected, "{name}");
        assert_eq!(run.code(), Some(code as i32), "{name}");
        match case.get("write") {
            Some(write) => assert_writes(&run, "reviewer", std::slice::from_ref(write)),
            None => assert!(run.requests.is_empty() && run.stdout().is_empty(), "{name}"),
        }
    }
}

/// A hook of the Session is told the mode a sub-agent's call is judged in, not the Session's own.
#[test]
fn a_hook_is_told_the_mode_a_definition_names() {
    let hook = json!([{"matcher": "Write", "hooks": [
        {"type": "command", "command": "cat >> hook.jsonl"}
    ]}]);
    let user = json!({"hooks": {"PreToolUse": hook}});
    for (session, recorded) in recording()["hookModes"]["told"].as_object().unwrap() {
        let kinds = || recorded.as_object().unwrap().keys().map(String::as_str);
        let args = ["--permission-mode", session];
        let run = configured(user.clone(), &args, &types(kinds()), |workspace| {
            let each = kinds().flat_map(|kind| {
                let mut writes = writes(workspace, kind, "");
                writes.remove(1);
                [vec![delegate(kind)], writes].concat()
            });
            each.chain([text_script("msg_main", "MAIN_DONE")]).collect()
        });
        let told = std::fs::read_to_string(run.dirs.workspace.join("hook.jsonl")).unwrap();
        let told = told.lines().map(|line| {
            let input: Value = serde_json::from_str(line).unwrap();
            let id = input["tool_use_id"].as_str().unwrap();
            let kind = id.strip_suffix("_in").unwrap().to_owned();
            (kind, input["permission_mode"].clone())
        });
        assert_eq!(Value::Object(told.collect()), *recorded, "{session}");
    }
}

/// The bodies of the requests that hold the instructions of the type `kind`.
fn requests<'a>(run: &'a ToolRun, kind: &str) -> Vec<&'a str> {
    let bodies = run.requests.iter().map(|request| request["bodyUtf8"].str());
    bodies.filter(|body| body.contains(&prompt(kind))).collect()
}

/// A sub-agent that a message resumes runs in its definition's mode again, and its conversation
/// has the skill it started with once.
#[test]
fn a_resumed_sub_agent_has_its_mode_and_its_skill_again() {
    let recording = recording();
    for mode in ["acceptEdits", "default"] {
        let recorded = &recording["resumed"][mode];
        let mut types = types([mode].into_iter());
        types[mode]["skills"] = json!(["probe-skill"]);
        let run = launched(&[], &types, |workspace| {
            let call = |id: &str, name: &str, input: Value| {
                let input = input.to_string();
                main_reply(tool_use_script(&format!("msg_{id}"), id, name, &input))
            };
            let (id, input) = agent("call_alpha", mode, true);
            let mut input: Value = serde_json::from_str(&input).unwrap();
            input["name"] = json!("alpha");
            let mut writes = writes(workspace, mode, &(route(mode) + "\n"));
            writes.remove(1);
            let first = text_script("msg_first", "CHILD_ONE");
            let first = format!("{}@hold {{gates}}/waiting\n\n{first}", route(mode));
            let message = json!({"to": "alpha", "message": "Write it."});
            let main = [
                call("load", "ToolSearch", json!({"query": "select:SendMessage"})),
                call(&id, "Agent", input),
                main_reply(text_script("msg_main", "MAIN_DONE")),
                call("send", "SendMessage", message),
            ];
            main.into_iter().chain([first]).chain(writes).collect()
        });
        let requests = requests(&run, mode);
        assert_eq!(json!(requests.len()), recorded["requests"], "{mode}");
        for body in requests {
            let tags = "<command-name>probe-skill</command-name>";
            let tags = body.matches(tags).count();
            assert_eq!(json!(tags), recorded["skillTags"], "{mode}: {body}");
        }
        let within = &recording["foreground"]["default"][mode][0];
        let written = recorded["write"] == "written";
        assert_eq!(*within == "written", written, "{mode}");
        assert_writes(&run, mode, std::slice::from_ref(within));
    }
}

/// Runs the recorded case `case`, in which a message resumes beta, and asserts what the Writes of
/// its resumed run came to. The definition of beta's type names the mode `own`, that of alpha's
/// `other`: alpha sends the message, or started beta where the main conversation does.
fn resumed(case: &Value) {
    let member = |name: &str| case[name].as_str().unwrap();
    let (by, how) = member("by").split_once(", ").unwrap_or((member("by"), ""));
    let types = ["other", "own"].map(|kind| {
        let mut definition = types([member(kind)].into_iter())[member(kind)].take();
        definition.as_object_mut().unwrap().remove("tools");
        definition["prompt"] = json!(prompt(kind));
        (kind.to_owned(), definition)
    });
    let types = Value::Object(types.into_iter().collect());
    // A reply that is held until `gate`, if it names one ([`agent_gates`]).
    let reply = |gate: &str, script: String| match gate {
        "" => format!("\n{script}"),
        gate => format!("@hold {{gates}}/{gate}\n\n{script}"),
    };
    let says = |gate: &str, id: &str| reply(gate, text_script(&format!("msg_{id}"), "SAID"));
    let uses = |gate: &str, id: &str, tool: &str, input: Value| {
        let script = tool_use_script(&format!("msg_{id}"), id, tool, &input.to_string());
        reply(gate, script)
    };
    let launch = |name: &str, kind: &str, background: bool| {
        let input = json!({"name": name, "description": "Work", "prompt": "Look.",
            "subagent_type": kind, "run_in_background": background});
        uses("", name, "Agent", input)
    };
    let load = || {
        let search = json!({"query": "select:SendMessage"});
        uses("", "load", "ToolSearch", search)
    };
    let send = |gate: &str, id: &str| {
        let message = json!({"to": "beta", "message": "Write it."});
        uses(gate, id, "SendMessage", message)
    };
    // A message that is to wait is sent once beta's first reply is held, which is let go once the
    // sender's next request shows that it was sent.
    let waits = how == "waiting";
    let (asked, sent) = match waits {
        true => ("both", "read-request"),
        false => ("", ""),
    };
    let mut own = vec![says(sent, "beta_1")];
    let (main, other): (Vec<String>, Vec<String>) = match by {
        "sibling" => {
            let apart = how.is_empty() || waits;
            let asked = if how.is_empty() { "one-end" } else { asked };
            let launches = [("beta", "own"), ("alpha", "other")];
            let launches = launches.map(|(name, kind)| launch(name, kind, apart));
            (
                launches.into_iter().chain([says("", "main")]).collect(),
                vec![load(), send(asked, "send"), says(sent, "alpha_1")],
            )
        }
        "starter" => (
            vec![launch("alpha", "other", false), says("", "main")],
            vec![
                launch("beta", "own", false),
                load(),
                send("", "send"),
                says("", "alpha_1"),
            ],
        ),
        _ => {
            let launches = [load(), launch("alpha", "other", false)];
            let sends = [send(asked, "send"), says(sent, "main")];
            let mut main: Vec<String> = launches.into_iter().chain(sends).collect();
            if by == "main twice" {
                own.push(says("waiting", "beta_2"));
                main.extend([send("", "again"), says("", "main_2")]);
            }
            (
                main,
                vec![launch("beta", "own", waits), says("", "alpha_1")],
            )
        }
    };
    let recorded = case["writes"].as_array().unwrap();
    let mut setup = setup(json!({}), &types);
    if how == "no background" {
        let off = ("RYUZI_DISABLE_BACKGROUND_TASKS", "1".to_owned());
        setup.env.push(off);
    }
    let argv = [&ARGS[..], &["--permission-mode", member("session")]].concat();
    let run = ToolRun::new(&argv, &setup, |workspace| {
        let mut writes = writes(workspace, "own", "\n");
        writes.drain(recorded.len()..2);
        let routed = |route: String, replies: &[String]| -> Vec<String> {
            replies
                .iter()
                .map(|script| format!("{route}{script}"))
                .collect()
        };
        [
            routed("@unless PROMPT_\n".to_owned(), &main),
            routed(route("other"), &other),
            routed(route("own"), &own),
            routed(route("own"), &writes),
        ]
        .concat()
    });
    assert_eq!(run.code(), Some(0), "{case}: {}", run.stderr());
    // What a refusal says is what it says within the call that starts one ([`background`] above).
    let expected = recorded.iter().map(|end| match end.as_str().unwrap() {
        "denied" if case["plans"] == true => json!("planning"),
        "denied" => json!("ungranted"),
        end => json!(end),
    });
    println!("{case}");
    assert_writes(&run, "own", &expected.collect::<Vec<_>>());
}

/// The recorded cases of a sub-agent that `by` resumes.
fn resumed_by(by: &str) {
    let recording = recording();
    let cases = recording["resumers"]["cases"].as_array().unwrap().iter();
    let cases: Vec<&Value> = cases.filter(|case| case["by"] == by).collect();
    assert!(!cases.is_empty(), "{by}");
    cases.into_iter().for_each(resumed);
}

/// Ticket 76: one that the main conversation resumes goes on in the Session's mode and its
/// definition's, also where a sub-agent in another mode started it.
#[test]
fn a_sub_agent_the_main_conversation_resumes_is_in_no_mode_of_the_one_that_started_it() {
    for by in ["main", "main twice", "main, no background"] {
        resumed_by(by);
    }
}

/// One that goes on by itself with a message that waited for its run to end does so too, whoever
/// sent the message.
#[test]
fn a_sub_agent_that_goes_on_with_a_message_is_in_no_mode_of_its_sender() {
    for by in ["main, waiting", "sibling, waiting"] {
        resumed_by(by);
    }
}

/// One that another sub-agent resumes goes on in the mode of that one: in all of it where that one
/// started it, and else where it allows no more than the Session's.
#[test]
fn a_sub_agent_another_one_resumes_builds_its_mode_on_that_ones() {
    for by in ["starter", "sibling"] {
        resumed_by(by);
    }
}

/// The same for a sender that runs within its call, which print mode judges apart from the
/// Session, and for a run within the send, with background tasks off.
#[test]
fn a_sub_agent_that_one_within_its_call_resumes_builds_its_mode_on_that_ones() {
    for by in ["sibling, within calls", "sibling, no background"] {
        resumed_by(by);
    }
}

/// Ticket 76 (AC3): the skills a definition names follow the sub-agent's prompt in their order,
/// once each: one without text, one that would run in a fork and one that names arguments too.
/// The tools one allows are not allowed for that. The recording also has the one a rule of the
/// Session denies, which stays out here.
#[test]
fn a_definitions_skills_follow_the_prompt_as_recorded() {
    let recording = recording();
    let recorded = &recording["skills"];
    let mut types = types(["none"].into_iter());
    types["none"]["skills"] = recorded["skills"].clone();
    let run = launched(&[], &types, |workspace| {
        let main = text_script("msg_main", "MAIN_DONE");
        [
            vec![delegate("none")],
            writes(workspace, "none", ""),
            vec![main],
        ]
        .concat()
    });
    let child: Value = serde_json::from_str(requests(&run, "none")[0]).unwrap();
    let text = |block: &Value| block["text"].as_str().unwrap().to_owned();
    let blocks = child["messages"][0]["content"].as_array().unwrap();
    let blocks: Vec<String> = blocks.iter().map(text).collect();
    let mut expected: Vec<String> = (recorded["firstMessage"].as_array().unwrap().iter())
        .map(|text| text.as_str().unwrap().replace(".claude", ".ryuzi"))
        .map(|text| ryuzi_text(&text, &run.dirs.workspace))
        .collect();
    let denied = "<command-name>denied</command-name>";
    let denied = expected.iter().position(|text| text.contains(denied));
    let denied = denied.unwrap();
    expected.drain(denied..denied + 2);
    assert_eq!(blocks, expected);
    assert_writes(&run, "none", &[recorded["write"].clone()]);
}

/// The main conversation that runs as a definition gets none of its skills.
#[test]
fn the_main_conversation_gets_no_skill_of_its_definition() {
    let recording = recording();
    let mut types = types(["none"].into_iter());
    types["none"]["skills"] = json!(["probe-skill"]);
    let reply = |_: &Path| vec![text_script("msg_main", "MAIN_DONE")];
    let run = launched(&["--agent", "none"], &types, reply);
    let main: Value = serde_json::from_str(requests(&run, "none")[0]).unwrap();
    let kinds = main["messages"].as_array().unwrap().iter().map(|message| {
        let kind = match &message["content"] {
            Value::String(_) => "string",
            _ => "blocks",
        };
        json!([message["role"], kind])
    });
    let kinds: Vec<Value> = kinds.collect();
    assert_eq!(json!(kinds), recording["skills"]["mainMessages"]);
    assert_eq!(main["messages"][0]["content"], "Do the work.");
}
