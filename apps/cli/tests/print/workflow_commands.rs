//! Named workflows as slash commands in print mode, with the packaged binary against the mock
//! Provider: the replay of fixtures/background/workflow-commands-print.json (F12 R80, ticket
//! 58). The prompt a submitted command sends and the init record's names (AC1, AC2), and the
//! Skill tool's listing, loads and refusals, apart from the Workflow call's own rules (AC3).
//!
//! The comparator's prose is compared by the facts it carries, Ryuzi's words being its own
//! (ADR 0025, ADR 0079): for a workflow's prompt its name, its description, when it applies,
//! its phases' titles and details in order and the Workflow call's `name` and `args`; for a
//! refusal the first sentence, `Execute skill: <name>`. Its `.claude` is `.ryuzi` and its
//! `CLAUDE_CODE_` variables `RYUZI_` here (ADR 0004, 0005). Its `workflow-authoring` skill is one
//! Ryuzi lacks, and so is left out of the listing.

use std::fs;
use std::path::PathBuf;

use super::monitor::{bodies, provider};
use super::{feed, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::FreshDirs;
use serde_json::{json, Value};

const MODEL: &str = "claude-opus-5-5";

/// Recorded cases that this replay leaves out, for the reason the ledger's row names: the Skill
/// tool takes no leading slash.
const LEFT_OUT: [&str; 2] = ["p-skill-slash", "p-skill-allow-slash"];

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-commands-print.json"
    ))
    .unwrap()
}

/// One replay: the init record, the result record and the bodies of the requests.
struct Replayed {
    init: Value,
    result: Value,
    requests: Vec<Value>,
}

fn replay(recorded: &Value, case: &Value) -> Replayed {
    let dirs = FreshDirs::new();
    let ws = dirs.workspace.clone();
    let profile = dirs.dir("config").to_path_buf();
    let files = &recorded["files"][case["files"].as_str().unwrap()];
    for file in files.as_array().unwrap() {
        let path = file["path"].as_str().unwrap().replace(".claude", ".ryuzi");
        let path: PathBuf = match path.split_once('/').unwrap() {
            ("{ws}", rest) => ws.join(rest),
            ("{profile}", rest) => profile.join(rest),
            (other, _) => panic!("no folder {other}"),
        };
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file["text"].as_str().unwrap()).unwrap();
    }
    let trusted = json!({"projects": {
        ws.to_string_lossy().replace('\\', "/"): {"hasTrustDialogAccepted": true}
    }});
    fs::write(profile.join(".ryuzi.json"), trusted.to_string()).unwrap();
    if let Some(local) = case.get("localSettings") {
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        fs::write(ws.join(".ryuzi/settings.local.json"), local.to_string()).unwrap();
    }
    let queue: Vec<String> = (case["queue"].as_array().unwrap().iter().enumerate())
        .map(|(n, reply)| match reply.get("tool") {
            Some(tool) => tool_use_script(
                &format!("msg_wf58_{n}"),
                reply["id"].as_str().unwrap(),
                tool.as_str().unwrap(),
                &reply["input"].to_string(),
            ),
            None => text_script(&format!("msg_wf58_{n}"), reply["text"].as_str().unwrap()),
        })
        .collect();
    let mock = provider(&dirs, &[], &queue);
    let argv: Vec<&str> = (case["argv"].as_array().unwrap().iter())
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", &profile)
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    for (name, value) in case["environment"].as_object().into_iter().flatten() {
        let name = name.replacen("CLAUDE_CODE_", "RYUZI_", 1);
        command.env(name, value.as_str().unwrap());
    }
    let output = feed(&mut command, "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "",
        "{}",
        case["case"]
    );
    assert_eq!(output.status.code(), Some(0), "{}", case["case"]);
    let records: Vec<Value> = (std::str::from_utf8(&output.stdout).unwrap().lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let of = |wanted: &dyn Fn(&Value) -> bool| {
        let found = records.iter().find(|record| wanted(record));
        found.cloned().unwrap_or_default()
    };
    Replayed {
        init: of(&|record| record["subtype"] == "init"),
        result: of(&|record| record["type"] == "result"),
        requests: bodies(mock)
            .into_iter()
            .filter(|body| body["model"] == MODEL)
            .collect(),
    }
}

/// What request `n` adds to the one before it: its user messages' texts and its tool results,
/// as the recording lists them.
fn said(requests: &[Value], n: usize) -> Vec<Value> {
    let seen = match n {
        0 => 0,
        n => requests[n - 1]["messages"].as_array().unwrap().len(),
    };
    let mut added = Vec::new();
    for message in &requests[n]["messages"].as_array().unwrap()[seen..] {
        let blocks = match &message["content"] {
            Value::Array(blocks) => blocks.clone(),
            text => vec![json!({"type": "text", "text": text})],
        };
        for block in blocks {
            if block["type"] == "tool_result" {
                let content = match &block["content"] {
                    Value::Array(parts) => (parts.iter())
                        .filter_map(|part| part["text"].as_str())
                        .collect::<String>(),
                    text => text.as_str().unwrap_or_default().to_owned(),
                };
                added.push(json!({
                    "toolResult": block["tool_use_id"],
                    "isError": block["is_error"].as_bool().unwrap_or(false),
                    "content": content,
                }));
            } else if block["type"] == "text" && message["role"] == "user" {
                let text = block["text"].as_str().unwrap();
                if !text.starts_with("<system-reminder>") {
                    added.push(json!({"text": text}));
                }
            }
        }
    }
    added
}

/// The `name` and `args` of the call a workflow's prompt asks for: the comparator writes the
/// input as an object literal, Ryuzi as JSON.
fn asked(prompt: &str) -> (String, Option<String>) {
    let call = prompt.split_once("Workflow(").expect("a Workflow call").1;
    let call = call
        .replacen("{ name: ", "{\"name\": ", 1)
        .replacen(", args: ", ", \"args\": ", 1);
    let input: Value = serde_json::Deserializer::from_str(&call)
        .into_iter()
        .next()
        .unwrap()
        .unwrap();
    let args = input.get("args").map(|args| args.as_str().unwrap().into());
    (input["name"].as_str().unwrap().to_owned(), args)
}

/// Asserts that `ours`, a workflow's prompt, carries the facts of `theirs`.
fn assert_same_facts(case: &Value, ours: &str, theirs: &str) {
    let (name, args) = asked(theirs);
    assert_eq!(asked(ours), (name.clone(), args), "{case}: {ours}");
    assert!(ours.contains(&format!("\"{name}\"")), "{case}: {ours}");
    // The recording's paragraphs: what it runs, the description, when it applies, the phases.
    let parts: Vec<&str> = theirs.split("\n\n").collect();
    let invoke = (parts.iter())
        .position(|part| part.starts_with("Invoke: "))
        .unwrap();
    let mut from = 0;
    for part in &parts[1..invoke] {
        let facts: Vec<&str> = match part.strip_prefix("Phases:\n") {
            Some(phases) => phases.lines().collect(),
            None => vec![part],
        };
        for fact in facts {
            let at = ours[from..].find(fact);
            let at = at.unwrap_or_else(|| panic!("{case}: {fact} not in order in {ours}"));
            from += at + fact.len();
        }
    }
    let phased = parts.iter().any(|part| part.starts_with("Phases:"));
    assert_eq!(
        ours.lines().any(|line| line.starts_with("- ")),
        phased,
        "{case}: {ours}"
    );
    // Without `whenToUse` or phases the prompt says nothing of them.
    for (absent, told) in [(invoke == 2, "When it applies"), (!phased, "phases")] {
        assert!(!absent || !ours.contains(told), "{case}: {ours}");
    }
    // The comparator's hint: what to do before the workflow is changed or a script written.
    assert!(ours.contains("new script"), "{case}: {ours}");
}

/// The rows of the Skill tool's listing in the first request that name a case's workflows or
/// commands.
fn listing(requests: &[Value]) -> Vec<String> {
    let Some(first) = requests.first() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for message in first["messages"].as_array().unwrap() {
        let texts = match &message["content"] {
            Value::Array(blocks) => (blocks.iter())
                .filter_map(|block| block["text"].as_str())
                .collect(),
            text => vec![text.as_str().unwrap_or_default()],
        };
        for text in texts {
            if let Some((_, listed)) = text.split_once("The Skill tool can load these skills:") {
                rows.extend(
                    (listed.lines().skip(1))
                        .skip_while(|row| row.is_empty())
                        .take_while(|row| row.starts_with("- "))
                        .map(str::to_owned),
                );
            }
        }
    }
    rows
}

fn strings(list: &Value) -> Vec<String> {
    (list.as_array().unwrap().iter())
        .map(|value| value.as_str().unwrap().to_owned())
        .collect()
}

/// The names of `list`, those of `wanted` only, in its order.
fn only(list: &Value, wanted: &[String]) -> Vec<String> {
    strings(list)
        .into_iter()
        .filter(|name| wanted.contains(name))
        .collect()
}

/// Every recorded case: the requests Ryuzi sends carry what the comparator's carry.
#[test]
fn workflow_commands_replay_the_recording() {
    let recorded = recorded();
    // Every name a case lists: one that this case does not list must be missing here too, as all
    // of them are while workflows are off, the bundled one among them.
    let named = |list: &str| -> Vec<String> {
        (recorded["cases"].as_array().unwrap().iter())
            .filter(|case| !case["case"].as_str().unwrap().starts_with("p-names"))
            .flat_map(|case| strings(&case["expect"][list]))
            .collect()
    };
    let known = [named("slashCommands"), named("skills")];
    for case in recorded["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        if LEFT_OUT.contains(&name) {
            continue;
        }
        let expect = &case["expect"];
        let replayed = replay(&recorded, case);
        // The comparator answers /help itself; Ryuzi's print mode sends it as typed.
        let count = match name {
            "p-help" => 1,
            _ => expect["providerRequests"].as_u64().unwrap() as usize,
        };
        assert_eq!(replayed.requests.len(), count, "{name}");

        // Init: the workflows' names among the commands and the skills. The comparator's own
        // bundled commands of the colliding names are no workflow's.
        let colliding = ["context", "debug", "loop", "status"].map(str::to_owned);
        let lists = [("slash_commands", "slashCommands"), ("skills", "skills")];
        for ((member, list), known) in lists.into_iter().zip(&known) {
            let workflows = match name.starts_with("p-names") {
                true => &colliding[..],
                false => known,
            };
            let want = only(&expect[list], workflows);
            let got = only(&replayed.init[member], workflows);
            assert_eq!(got, want, "{name} {member}");
        }

        if count == 0 || name == "p-help" {
            continue;
        }
        // The listing: the files' rows and then the workflows', as recorded, in order.
        let rows = |all: Vec<String>| -> Vec<String> {
            all.into_iter()
                .filter(|row| !row.starts_with("- workflow-authoring:"))
                .collect()
        };
        assert_eq!(
            rows(listing(&replayed.requests)),
            rows(strings(&expect["listing"])),
            "{name}"
        );

        for n in 0..count {
            let mut got = said(&replayed.requests, n);
            let mut want = expect["requests"][n]["carries"].as_array().unwrap().clone();
            // The comparator adds its own reminder to a slash line that names no command.
            want.retain(|block| !block["text"].as_str().unwrap_or("").starts_with('{'));
            // The command that stands for the workflow is a file's, which Ryuzi's print mode
            // does not expand: the line goes as typed, and no workflow is asked for.
            if name == "p-clash" {
                want = vec![json!({"text": "/clash58 x"})];
            }
            assert_eq!(got.len(), want.len(), "{name} request {n}: {got:?}");
            for (got, want) in got.iter_mut().zip(&want) {
                if let Some(theirs) = want["text"].as_str() {
                    let ours = got["text"].as_str().unwrap();
                    match theirs.starts_with("Run the \"") {
                        true => assert_same_facts(case, ours, theirs),
                        false => assert_eq!(ours, theirs, "{name} request {n}"),
                    }
                    continue;
                }
                assert_eq!(got["toolResult"], want["toolResult"], "{name}");
                assert_eq!(got["isError"], want["isError"], "{name}: {got}");
                let theirs = want["content"].as_str().unwrap();
                let ours = got["content"].as_str().unwrap();
                let sentence = |text: &str| {
                    let text = text.split_once(". ").map_or(text, |(head, _)| head);
                    text.to_owned()
                };
                if name == "p-skill-deep" {
                    // The bundled workflow's own refusal, after the first sentence in Ryuzi's
                    // words: the user can type the command.
                    assert_eq!(sentence(ours), sentence(theirs), "{name}");
                    assert!(ours.contains("/deep-research"), "{ours}");
                } else if theirs.starts_with("Execute skill: ") {
                    assert_eq!(sentence(ours), sentence(theirs), "{name}");
                    // The rule that would let it load, where the recording offers one.
                    let rule = |text: &str| {
                        let rest = text.split_once("Skill(")?.1;
                        Some(rest.split_once(')')?.0.to_owned())
                    };
                    assert_eq!(rule(ours), rule(theirs), "{name}: {ours}");
                } else if name == "p-skill-deny" {
                    // Ryuzi's words for a Skill deny rule are those of every skill.
                    assert!(ours.contains("denied"), "{ours}");
                } else {
                    assert_eq!(ours, theirs, "{name} request {n}");
                }
            }
        }
        let denied = |list: &Value| -> Vec<Value> {
            (list.as_array().unwrap().iter())
                .map(|denial| json!([denial["tool_name"], denial["tool_input"]]))
                .collect()
        };
        assert_eq!(
            denied(&replayed.result["permission_denials"]),
            denied(&expect["permissionDenials"]),
            "{name}"
        );
    }
}

/// The replay of a launch whose Model loads the workflow `name`, `argv` following the print
/// options, with `more` files beside the workflow's.
fn load(name: &str, argv: &[&str], more: &[(&str, &str)]) -> Replayed {
    let script = format!(
        "export const meta = {{ name: '{name}', description: 'Marker' }};
return 1;
"
    );
    let mut files = vec![json!({"path": "{ws}/.claude/workflows/own.js", "text": script})];
    files.extend((more.iter()).map(|(path, text)| json!({"path": path, "text": text})));
    let mut args = vec!["-p", "Load it.", "--model", MODEL];
    args.extend(["--output-format", "stream-json", "--verbose"]);
    args.extend(argv);
    let case = json!({
        "case": name,
        "files": "own",
        "argv": args,
        "queue": [
            {"tool": "Skill", "id": "toolu_own58", "input": {"skill": name}},
            {"text": "done"},
        ],
    });
    replay(&json!({"files": {"own": files}}), &case)
}

/// The rule that lets a workflow load is offered only for a name such a rule can hold
/// (chunk-zd8df33b.js, `checkPermissions`).
#[test]
fn no_rule_is_offered_for_a_name_a_rule_cannot_hold() {
    for (name, offered) in [
        ("par(en)58", false),
        ("a::b58", false),
        ("ns:own.58-x_", true),
    ] {
        let replayed = load(name, &[], &[]);
        let told = said(&replayed.requests, 1)[0]["content"].clone();
        let told = told.as_str().unwrap();
        assert!(
            told.starts_with(&format!("Execute skill: {name}.")),
            "{told}"
        );
        assert_eq!(told.contains(&format!("Skill({name})")), offered, "{told}");
    }
}

/// The init record's skills name the folders', the workflows and then the plugins'
/// (chunk-apeq4vjx.js `ZTs`).
#[test]
fn the_init_record_names_workflows_before_the_plugins_skills() {
    let skill = "---
description: A skill
---
Body
";
    let more = [
        ("{ws}/.claude/skills/own58/SKILL.md", skill),
        (
            "{ws}/plug58/.ryuzi-plugin/plugin.json",
            r#"{"name":"plug58"}"#,
        ),
        ("{ws}/plug58/skills/more58/SKILL.md", skill),
    ];
    let replayed = load("flow58", &["--plugin-dir", "./plug58"], &more);
    // The bundled workflow comes first among the workflows.
    assert_eq!(
        strings(&replayed.init["skills"]),
        ["own58", "deep-research", "flow58", "plug58:more58"]
    );
}
