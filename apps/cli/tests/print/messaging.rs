//! A message sent with SendMessage to a running background sub-agent reaches its next tool round
//! (fixtures/background/send-message-delivery-print.json,
//! f12-background-and-delegated-work/56), with the packaged binary against the mock Provider
//! (seam AS3). The mock routes each recorded reply to the main conversation or to the sub-agent
//! that reads its prompt, and holds a reply until the order its recording case measured is
//! reached.

use super::concurrency::{Case, Ran, CHILD, MODEL};
use super::monitor::journaled;
use super::FreshDirs;
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::fs;

const PROMPT: &str = "Start a worker and message it.";
/// The gates of a case: the main conversation's, alpha's and beta's (the names a dropped run
/// opens).
const MAIN: &str = "main";
const ALPHA: &str = "alpha";
const BETA: &str = "child";

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/send-message-delivery-print.json"
    ))
    .unwrap()
}

fn recorded(name: &str) -> Value {
    let cases = recording()["cases"].as_array().unwrap().clone();
    let case = cases.into_iter().find(|case| case["name"] == name);
    case.unwrap_or_else(|| panic!("no recorded case {name}"))
}

/// The recorded entry `n` of the queue `conversation` as the mock's events, for the requests
/// `rules` accept.
fn scripted(entry: &Value, id: String, rules: &[String]) -> String {
    let script = match entry.get("toolUse") {
        Some(tool) => tool_use_script(
            &id,
            tool["id"].as_str().unwrap(),
            tool["name"].as_str().unwrap(),
            &tool["input"].to_string(),
        ),
        None => text_script(&id, entry["text"].as_str().unwrap()),
    };
    format!("{}\n\n{script}", rules.join("\n"))
}

/// What a case's run left: the recorded case, the run's records, what its journal keeps of each
/// send's result, and the bodies of the requests for the Model, in arrival order.
struct Replayed {
    recorded: Value,
    ran: Ran,
    journaled: Vec<Value>,
    requests: Vec<Value>,
}

/// Runs the recorded case `name`. The send arrives while the first reply of each sub-agent is
/// held; in p-order while alpha's second is, its first reply having come; in p-ping once
/// alpha's command is asked for.
fn replay(name: &str) -> Replayed {
    let recorded = recorded(name);
    let (order, busy) = (name == "p-order", name == "p-ping");
    let dirs = FreshDirs::new();
    fs::write(dirs.workspace.join("note.txt"), "NOTE_CONTENT_56\n").unwrap();
    fs::write(dirs.workspace.join("other.txt"), "OTHER_CONTENT_56\n").unwrap();
    let gate = |name: &str| format!("@hold {}", Case::gate(&dirs, name).display());
    let mut queue = Vec::new();
    let mut sends = Vec::new();
    let children = [("CHILD_ALPHA", ALPHA), ("CHILD_BETA", BETA)];
    for (conversation, entries) in recorded["queue"].as_object().unwrap() {
        let mut held = false;
        for (n, entry) in entries.as_array().unwrap().iter().enumerate() {
            let id = format!("msg_f1256_{conversation}_{n}");
            let child = children.iter().find(|(key, _)| key == conversation);
            let mut rules = match child {
                Some((key, _)) => vec![format!("@match {CHILD}"), format!("@match {key}")],
                None => vec![format!("@unless {CHILD}")],
            };
            match child {
                Some((_, name)) if !busy && n == usize::from(order) => rules.push(gate(name)),
                None if entry["toolUse"]["name"] == "SendMessage" => {
                    sends.push(entry["toolUse"]["id"].as_str().unwrap().to_owned());
                    if !held {
                        held = true;
                        rules.push(gate(MAIN));
                    }
                }
                _ => {}
            }
            queue.push(scripted(entry, id, &rules));
        }
    }
    let case = Case::new(dirs, &queue);
    let mut argv = vec![
        "-p",
        PROMPT,
        "--output-format",
        "stream-json",
        "--verbose",
        "--model",
        MODEL,
    ];
    argv.extend(["--allowedTools", "Bash(ping:*)"]);
    let env = recorded["env"].as_object().unwrap().clone();
    let running = case.run_with(&argv, "", true, None, |command| {
        // The sub-agent's ping is the system's.
        let system = std::env::var("SystemRoot").unwrap();
        command.env("PATH", format!(r"{system}\System32;{system}"));
        for (name, value) in &env {
            // The comparator's variables are read under Ryuzi's names (ADR 0004).
            let name = name.replace("CLAUDE_CODE_", "RYUZI_");
            command.env(name, value.as_str().unwrap());
        }
    });
    let held = |case: &Case, marks: &[&str], nth: usize| {
        let log = case.log();
        let seq = case.requests(marks).get(nth).copied();
        seq.is_some_and(|seq| log.iter().any(|r| r["type"] == "held" && r["seq"] == seq))
    };
    if busy {
        case.until("alpha's command asked for", |case| {
            let seq = case.requests(&[CHILD, "CHILD_ALPHA"]).first().copied();
            seq.is_some_and(|seq| case.at("response", seq).is_some())
        });
    } else {
        case.until("alpha's held reply", |case| {
            held(case, &[CHILD, "CHILD_ALPHA"], usize::from(order))
        });
    }
    case.open(MAIN);
    let last = format!("\"tool_use_id\":\"{}\"", sends.last().unwrap());
    case.until("the send's result sent back", |case| {
        !case.requests(&[&last]).is_empty()
    });
    case.open(ALPHA);
    case.open(BETA);
    let ran = running.finish();
    let bodies = (case.log().into_iter())
        .filter(|record| record["type"] == "request")
        .map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].as_str().unwrap()).unwrap())
        .filter(|body| body["model"] == MODEL)
        .collect();
    Replayed {
        recorded,
        ran,
        journaled: sends.iter().map(|id| journaled(&case.dirs, id)).collect(),
        requests: bodies,
    }
}

/// The text of a message's or a result's content: a string, or its text blocks.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        blocks => (blocks.as_array().into_iter().flatten())
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

impl Replayed {
    /// The requests of the sub-agent whose prompt holds `key`.
    fn of(&self, key: &str) -> Vec<&Value> {
        (self.requests.iter())
            .filter(|body| {
                let body = body.to_string();
                body.contains(CHILD) && body.contains(key)
            })
            .collect()
    }

    /// The result block of the call `id` in the last request that holds one.
    fn result(&self, id: &str) -> Value {
        let blocks = (self.requests.iter().rev()).flat_map(|body| {
            let messages = body["messages"].as_array().unwrap().iter();
            messages.filter_map(|m| m["content"].as_array()).flatten()
        });
        let mut found = blocks.filter(|b| b["type"] == "tool_result" && b["tool_use_id"] == id);
        found
            .next()
            .unwrap_or_else(|| panic!("no result of {id}"))
            .clone()
    }

    /// The agent ID the launch result of the Agent call `call` gave.
    fn agent_id(&self, call: &str) -> String {
        let launch = text_of(&self.result(call)["content"]);
        let id = launch.lines().nth(1).unwrap().strip_prefix("agentId: ");
        id.unwrap().to_owned()
    }

    /// The content members `member` of the run's records' blocks of type `kind`.
    fn blocks(&self, kind: &str) -> Vec<(&Value, &Value)> {
        let records = self.ran.records.iter();
        records
            .flat_map(|record| {
                let content = record["message"]["content"].as_array().into_iter();
                content.flatten().map(move |block| (record, block))
            })
            .filter(|(_, block)| block["type"] == kind)
            .collect()
    }

    /// The answers, the records and the deliveries of a case are the recording's, the
    /// comparator's words after the answer's first sentence and around a delivered message
    /// replaced by Ryuzi's (ADR 0025).
    fn check(&self) {
        let expect = &self.recorded["expect"];
        assert_eq!(self.ran.code, Some(0), "{}", self.ran.stderr);
        assert_eq!(self.ran.stderr, "");
        let id = self.agent_id("toolu_f1256_ag");
        let fill = |value: &Value| -> Value {
            serde_json::from_str(&value.to_string().replace("{agentId}", &id)).unwrap()
        };

        let inputs: Vec<Value> = (self.blocks("tool_use").iter())
            .filter(|(_, block)| block["name"] == "SendMessage")
            .map(|(_, block)| block["input"].clone())
            .collect();
        // The members and their order, which the comparator adds for its observers.
        assert_eq!(
            json!(inputs).to_string(),
            fill(&expect["streamInput"]).to_string()
        );

        let recorded = expect["toolResult"].as_array().unwrap();
        for (n, recorded) in recorded.iter().enumerate() {
            let call = recorded["tool_use_id"].as_str().unwrap();
            let result = self.result(call);
            assert_eq!(
                result["content"].as_array().map(Vec::len),
                Some(1),
                "{call}"
            );
            assert_eq!(result["content"][0]["type"], "text");
            assert_eq!(result.get("is_error"), None);
            let answer: Value =
                serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
            let theirs: Value =
                serde_json::from_str(recorded["content"][0]["text"].as_str().unwrap()).unwrap();
            let theirs = fill(&theirs);
            let message = answer["message"].as_str().unwrap();
            // The functional first sentence, word for word.
            let words = theirs["message"].as_str().unwrap();
            let first = &words[..words.find(" tool round.").unwrap() + " tool round.".len()];
            assert!(message.starts_with(first), "{message}");
            // Facts of the rest: the addressee does not get it if it ends first. No resumption
            // is promised, and print mode moves nothing.
            assert!(message.contains("ends before that round"), "{message}");
            assert!(
                !message.contains("resum") && !message.contains("moved"),
                "{message}"
            );
            let pin = &theirs["pin"];
            let reference = answer["pin"]["ref"].as_str().unwrap();
            assert!(reference.len() == 6 && reference.bytes().all(|b| b.is_ascii_hexdigit()));
            let mine = json!({"id": pin["id"], "name": pin["name"], "ref": reference});
            assert_eq!(
                answer.to_string(),
                json!({"success": true, "message": message, "pin": mine}).to_string()
            );

            let records = self.blocks("tool_result");
            let (record, _) = (records.iter())
                .find(|(_, block)| block["tool_use_id"] == call)
                .unwrap();
            assert_eq!(expect["toolUseResult"][n]["queuedForAgent"], true);
            assert_eq!(
                record["tool_use_result"].to_string(),
                json!({"success": true, "message": message, "queuedForAgent": true, "pin": mine})
                    .to_string()
            );
            assert_eq!(self.journaled[n], record["tool_use_result"]);
        }

        for (key, delivery) in expect["delivery"].as_object().unwrap() {
            let requests = self.of(key);
            let marks: Vec<u64> = (requests.iter())
                .map(|body| body["messages"].to_string().matches("MARKER_56").count() as u64)
                .collect();
            assert_eq!(json!(marks), delivery["markersByRequest"], "{key}");
            let Some(delivered) = delivery.get("delivered") else {
                continue;
            };
            let at = delivered["request"].as_u64().unwrap() as usize - 1;
            let messages = requests[at]["messages"].as_array().unwrap();
            let results = (messages.iter())
                .rposition(|m| m["content"].to_string().contains("\"tool_result\""))
                .unwrap();
            let after: Vec<String> = (messages[results + 1..].iter())
                .map(|m| {
                    assert_eq!(m["role"], delivered["role"]);
                    text_of(&m["content"])
                })
                .collect();
            let after = after.join("\n\n");
            let mut from = 0;
            for input in &inputs {
                // Each message as written, on lines of its own, in the order sent. Facts of the
                // words around it: from the conversation that started the sub-agent, while it
                // worked, to be dealt with before the task is done.
                let written = format!("\n{}\n", input["message"].as_str().unwrap());
                let found = after[from..].find(&written).unwrap_or_else(|| {
                    panic!("{written:?} not delivered in order: {after}");
                });
                from += found + written.len();
            }
            for fact in ["started you", "while you worked", "before you finish"] {
                assert_eq!(after.matches(fact).count(), inputs.len(), "{fact}: {after}");
            }
        }
    }
}

/// AC1 and AC2: the send by name while alpha's first reply is held, with names switched off too,
/// with a message of two lines, and two sends before one round.
#[test]
fn a_message_reaches_the_named_sub_agents_next_tool_round() {
    for name in ["p-send", "p-nonames", "p-long", "p-twice"] {
        let replayed = replay(name);
        replayed.check();
        assert_eq!(
            json!(replayed.requests.len()),
            replayed.recorded["expect"]["providerRequests"],
            "{name}"
        );
    }
}

/// AC2, the other order: alpha's Read reply first, the send while its second request is held.
#[test]
fn a_message_sent_after_a_tool_round_waits_for_the_next_one() {
    replay("p-order").check();
}

/// AC1: of two running sub-agents the addressee alone gets the message.
#[test]
fn a_message_reaches_the_addressee_alone() {
    let replayed = replay("p-two");
    replayed.check();
    assert_eq!(replayed.of("CHILD_BETA").len(), 2);
}

/// AC2: print mode moves no running command for a message (p-ping): the command runs to its end,
/// and the message is delivered with its result.
#[test]
fn print_mode_moves_no_running_command_for_a_message() {
    let replayed = replay("p-ping");
    replayed.check();
    let ran = text_of(&replayed.result("toolu_alpha_bash")["content"]);
    assert!(ran.contains("Reply from 127.0.0.1"), "{ran}");
}
