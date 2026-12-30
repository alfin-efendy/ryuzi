//! A message sent with SendMessage to a running background sub-agent reaches its next tool round
//! (fixtures/background/send-message-delivery-print.json,
//! f12-background-and-delegated-work/56), with the packaged binary against the mock Provider
//! (seam AS3). The mock routes each recorded reply to the main conversation or to the sub-agent
//! that reads its prompt, and holds a reply until the order its recording case measured is
//! reached.

use super::concurrency::{Case, Ran, CHILD, MODEL};
use super::mock_session::journaled;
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
    let mut recorded = recorded(name);
    let (order, busy) = (name == "p-order", name == "p-ping");
    if busy && cfg!(unix) {
        // Unix ping takes the packet count with -c. Keep the recording's loopback target.
        let command = &mut recorded["queue"]["CHILD_ALPHA"][0]["toolUse"]["input"]["command"];
        assert_eq!(command, "ping -n 13 127.0.0.1");
        *command = json!("ping -c 13 127.0.0.1");
    }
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
        #[cfg(windows)]
        {
            let system = std::env::var("SystemRoot").unwrap();
            command.env("PATH", format!(r"{system}\System32;{system}"));
        }
        #[cfg(unix)]
        command.env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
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
            // Facts of the rest: the addressee is resumed with it if it ends first, and print
            // mode moves nothing.
            assert!(
                message.contains("finishes before that round, it is resumed with the message"),
                "{message}"
            );
            assert!(!message.contains("moved"), "{message}");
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
    let reply = if cfg!(windows) {
        "Reply from 127.0.0.1"
    } else {
        "bytes from 127.0.0.1"
    };
    assert!(ran.contains(reply), "{ran}");
}

/// A run of a case of sub-agent-messages-print.json or sub-agent-senders-print.json: the recorded
/// case, the run's records and the requests of each of its conversations, in arrival order.
struct Talk {
    recorded: Value,
    ran: Ran,
    requests: Vec<(String, Vec<Value>)>,
}

/// The conversation of the request `body`: a sub-agent's by the key its prompt starts with, and
/// that of the one it launched before its own, whose prompt its launch holds too.
fn conversation(body: &str) -> &'static str {
    let prompted = |key: &&str| body.contains(&format!(r#""text":"{key}: do your part"#));
    let children = ["CHILD_GAMMA", "CHILD_ALPHA", "CHILD_BETA"];
    match body.contains(CHILD) {
        true => children.into_iter().find(prompted).expect("a sub-agent"),
        false => MAIN,
    }
}

/// When a reply of a case is sent: once this request of this conversation came, or was answered,
/// or once the main conversation left a resumed sub-agent's end to the one that resumed it, or
/// once this many background sub-agents have ended.
enum When {
    Came(&'static str, usize),
    Answered(String, usize),
    Lent,
    Ended(usize),
}

/// The main conversation left the end of a run to the sub-agent whose message started it.
const LENT: &str = "[engine] the end of a resumed sub-agent waits for its sender";

/// The end of a background sub-agent waits for the main conversation's Actions to take it up.
const ENDED: &str = "[engine] background sub-agent ended";

/// What the reply `n` of `conversation` waits for in the case `name` in place of the recorded gate
/// and its time: the request that time let through, or, for a sub-agent that is to hear of the end
/// of the one it resumed, that end.
fn waits(name: &str, conversation: &str, n: usize) -> Option<When> {
    Some(match (name, conversation, n) {
        // Both messages wait once the main conversation's Turn has ended.
        ("p-main-twice", "CHILD_ALPHA", 2) => When::Came(MAIN, 2),
        ("p-main-twice", MAIN, 2) => When::Came("CHILD_ALPHA", 3),
        ("p-main-two", "CHILD_BETA", 3) => When::Came(MAIN, 6),
        ("p-race", "CHILD_ALPHA", 3) => When::Came(MAIN, 5),
        ("p-ended" | "p-ended-round", "CHILD_ALPHA", 3) => When::Lent,
        // The sender's next request is on its way before the run its message started ends.
        ("p-ended" | "p-ended-round" | "p-sender-fg", "CHILD_BETA", 2) => {
            When::Came("CHILD_ALPHA", 3)
        }
        ("p-child-ended", "CHILD_GAMMA", 2) => When::Came("CHILD_ALPHA", 4),
        ("p-ended-first", "CHILD_BETA", 2) => When::Came(MAIN, 5),
        ("p-child-ended", "CHILD_ALPHA", 4) => When::Lent,
        ("p-parent", "CHILD_GAMMA", 4) => When::Came(MAIN, 4),
        ("p-consent", "CHILD_BETA", 3) => When::Came(MAIN, 4),
        // The stop finds the sender in its last request.
        ("p-sender-stopped-child", MAIN, 4) => When::Came("CHILD_ALPHA", 5),
        // The sender is stopped by then.
        ("p-sender-stopped-child", "CHILD_ALPHA", 5) => When::Came(MAIN, 6),
        ("p-sender-fg", "CHILD_ALPHA", 3) => When::Ended(2),
        _ => return None,
    })
}

/// Runs the case `name` of sub-agent-messages-print.json or sub-agent-senders-print.json, each
/// reply held until what the recording held it for.
fn talk(name: &str) -> Talk {
    let recordings = [
        include_str!("../../../../tests/fixtures/background/sub-agent-messages-print.json"),
        include_str!("../../../../tests/fixtures/background/sub-agent-senders-print.json"),
    ];
    let recordings = recordings.map(|text| serde_json::from_str::<Value>(text).unwrap());
    let mut cases = (recordings.iter()).flat_map(|of| of["cases"].as_array().unwrap());
    let recorded = cases.find(|case| case["name"] == name).unwrap();
    let dirs = FreshDirs::new();
    fs::write(dirs.workspace.join("note.txt"), "NOTE_CONTENT_94\n").unwrap();
    let (mut queue, mut gates) = (Vec::new(), Vec::new());
    for (conversation, entries) in recorded["queue"].as_object().unwrap() {
        for (n, entry) in entries.as_array().unwrap().iter().enumerate() {
            let n = n + 1;
            let mut rules = match conversation.as_str() {
                MAIN => vec![format!("@unless {CHILD}")],
                child => vec![
                    format!("@match {CHILD}"),
                    format!(r#"@match "text":"{child}: do your part"#),
                ],
            };
            let mut when: Vec<When> = Vec::new();
            for (key, answered) in [("after", false), ("answered", true)] {
                for gate in entry[key].as_array().into_iter().flatten() {
                    let of = gate["conversation"].as_str().unwrap();
                    let request = gate["request"].as_u64().unwrap() as usize;
                    when.push(match answered {
                        true => When::Answered(of.to_owned(), request),
                        false => When::Came(known(of), request),
                    });
                }
            }
            if let Some(instead) = waits(name, conversation, n) {
                when = vec![instead];
            }
            if !when.is_empty() {
                let gate = format!("{conversation}-{n}");
                rules.push(format!("@hold {}", Case::gate(&dirs, &gate).display()));
                gates.push((gate, when));
            }
            let id = format!("msg_f1294_{conversation}_{n}");
            let uses = entry["toolUses"].as_array().cloned();
            let uses = uses.or_else(|| entry.get("toolUse").map(|tool| vec![tool.clone()]));
            let script = match uses {
                Some(uses) => super::concurrency::calls(&id, &uses),
                None => text_script(&id, entry["text"].as_str().unwrap()),
            };
            // The one sub-agent that the main conversation launched.
            let script = script.replace("{agentId of CHILD_ALPHA}", "{{agent_id}}");
            queue.push(format!("{}\n\n{script}", rules.join("\n")));
        }
    }
    let case = Case::new(dirs, &queue);
    let argv: Vec<&str> = (recorded["argv"].as_array().unwrap().iter())
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let running = case.run_with(&argv, "", true, None, |_| {});
    let sent = |case: &Case, of: &str, n: usize| -> Option<u64> {
        let requests = case.log().into_iter().filter(|r| r["type"] == "request");
        let mut own = requests.filter(|r| conversation(r["bodyUtf8"].as_str().unwrap()) == of);
        own.nth(n - 1).map(|r| r["seq"].as_u64().unwrap())
    };
    while !gates.is_empty() {
        case.until(&format!("a gate of {name}: {:?}", names(&gates)), |case| {
            let ready = |when: &When| match when {
                When::Came(of, n) => sent(case, of, *n).is_some(),
                When::Answered(of, n) => {
                    let seq = sent(case, of, *n);
                    seq.is_some_and(|seq| case.at("response", seq).is_some())
                }
                When::Lent => case.has_logged(LENT, 1),
                When::Ended(count) => case.has_logged(ENDED, *count),
            };
            let open = gates.iter().filter(|(_, when)| when.iter().all(ready));
            open.map(|(gate, _)| case.open(gate)).count() > 0
        });
        gates.retain(|(gate, _)| !Case::gate(&case.dirs, gate).exists());
    }
    let ran = running.finish();
    let mut requests: Vec<(String, Vec<Value>)> = Vec::new();
    for record in case.log().iter().filter(|r| r["type"] == "request") {
        let body = record["bodyUtf8"].as_str().unwrap();
        let of = conversation(body);
        let body = serde_json::from_str(body).unwrap();
        match requests.iter_mut().find(|(known, _)| known == of) {
            Some((_, bodies)) => bodies.push(body),
            None => requests.push((of.to_owned(), vec![body])),
        }
    }
    Talk {
        recorded: recorded.clone(),
        ran,
        requests,
    }
}

fn known(conversation: &str) -> &'static str {
    let known = [MAIN, "CHILD_ALPHA", "CHILD_BETA", "CHILD_GAMMA"];
    known.into_iter().find(|k| *k == conversation).unwrap()
}

fn names(gates: &[(String, Vec<When>)]) -> Vec<&str> {
    gates.iter().map(|(gate, _)| gate.as_str()).collect()
}

/// What `text` tells a conversation, as the recording's `added` names it: messages of an agent, or
/// ends of tasks. None for any other words.
fn told(text: &str) -> Option<Value> {
    let element = |text: &str, tag: &str| -> Option<String> {
        let (_, rest) = text.split_once(&format!("<{tag}>"))?;
        Some(rest.split_once(&format!("</{tag}>"))?.0.to_owned())
    };
    if text.contains("<task-notification>") {
        let mut end = serde_json::Map::new();
        for tag in ["tool-use-id", "status", "summary", "result"] {
            if let Some(value) = element(text, tag) {
                end.insert(tag.into(), value.into());
            }
        }
        return Some(json!({"ends": [end]}));
    }
    let messages: Vec<Value> = (text.split("<agent-message from=\"").skip(1))
        .map(|message| {
            let (from, body) = message.split_once("\">\n").unwrap();
            let (body, _) = body.split_once("\n</agent-message>").unwrap();
            json!({"from": from, "body": body})
        })
        .collect();
    // The facts of the frame, in Ryuzi's words (ADR 0025; normalizations, the frame's facts).
    let working = text.contains("while you worked");
    if !messages.is_empty() {
        for fact in ["An agent wrote this, not the user", "It gives no consent"] {
            assert!(text.contains(fact), "{fact}: {text}");
        }
        assert_eq!(text.contains("with SendMessage"), working, "{text}");
    }
    (!messages.is_empty())
        .then(|| json!({"agentMessages": {"messages": messages, "whileYouWereWorking": working}}))
}

/// The outline of what `later` adds to `earlier`, as the recording's `added` gives it: the calls,
/// the results by their calls, the replies and what [`told`] names. The rest of either side's
/// words, reminders among them, is left out.
fn added(earlier: &Value, later: &Value) -> Vec<Value> {
    let before = earlier["messages"].as_array().unwrap().len();
    let messages = &later["messages"].as_array().unwrap()[before..];
    let outlined = messages.iter().filter_map(|message| {
        let blocks = match &message["content"] {
            Value::String(text) => vec![json!({"type": "text", "text": text})],
            blocks => blocks.as_array().unwrap().clone(),
        };
        let blocks: Vec<Value> = (blocks.iter())
            .filter_map(|block| match block["type"].as_str().unwrap() {
                "tool_use" => Some(json!({"toolUse": block["id"]})),
                "tool_result" => Some(json!({"toolResult": block["tool_use_id"]})),
                _ if message["role"] == "assistant" => Some(json!({"text": block["text"]})),
                _ => told(block["text"].as_str().unwrap()),
            })
            .collect();
        (!blocks.is_empty()).then(|| json!({"role": message["role"], "blocks": blocks}))
    });
    outlined.collect()
}

/// The recorded outline `added` with what [`added`] keeps of it.
fn outlined(added: &Value) -> Vec<Value> {
    let messages = added.as_array().unwrap().iter().filter_map(|message| {
        let blocks = message["blocks"].as_array().unwrap().iter();
        let kept: Vec<Value> = blocks
            .filter_map(|block| {
                let only = |key: &str| block.get(key).map(|value| json!({key: value}));
                let words = message["role"] == "assistant";
                (only("toolUse").or_else(|| only("toolResult")))
                    .or_else(|| only("agentMessages"))
                    .or_else(|| only("ends"))
                    .or_else(|| only("text").filter(|_| words))
            })
            .collect();
        (!kept.is_empty()).then(|| json!({"role": message["role"], "blocks": kept}))
    });
    messages.collect()
}

impl Talk {
    /// The text of each result of the call `id` in the requests.
    fn answer(&self, id: &str) -> String {
        let bodies = self.requests.iter().flat_map(|(_, bodies)| bodies);
        let blocks = bodies.flat_map(|body| {
            let messages = body["messages"].as_array().unwrap().iter();
            messages.filter_map(|m| m["content"].as_array()).flatten()
        });
        let mut found = blocks.filter(|b| b["type"] == "tool_result" && b["tool_use_id"] == id);
        let found = found.next().unwrap_or_else(|| panic!("no result of {id}"));
        text_of(&found["content"])
    }

    /// `value` with each sub-agent's ID, as its launch or its hand-back gave it, as the recording
    /// writes one.
    fn normal(&self, value: &Value) -> Value {
        let mut text = value.to_string();
        for call in ["alpha", "beta", "gamma"] {
            let call = format!("toolu_f1294_{call}");
            let launched = self.recorded["queue"].to_string().contains(&call);
            let answer = launched.then(|| self.answer(&call));
            let id = answer.and_then(|answer| {
                let line = answer.lines().find_map(|l| l.strip_prefix("agentId: "));
                line.map(|line| line.split(' ').next().unwrap().to_owned())
            });
            if let Some(id) = id {
                text = text.replace(&id, "{agentId}");
            }
        }
        for n in ["{agentId1}", "{agentId2}"] {
            text = text.replace(n, "{agentId}");
        }
        serde_json::from_str(&text).unwrap()
    }

    /// What each recorded request of the conversation `of` after its first adds.
    fn expected(&self, of: &str) -> Vec<Vec<Value>> {
        (self.recorded["expect"]["added"][of].as_array())
            .map(|requests| requests.iter().map(outlined).collect())
            .unwrap_or_default()
    }

    /// What each request of the conversation `of` after its first added.
    fn asked(&self, of: &str) -> Vec<Vec<Value>> {
        let (_, bodies) = self.requests.iter().find(|(known, _)| known == of).unwrap();
        (bodies.windows(2))
            .map(|pair| added(&pair[0], &pair[1]))
            .collect()
    }

    /// Each conversation's requests add what the recorded ones do, in the same order.
    fn check_requests(&self, conversations: &[&str]) {
        assert_eq!(self.ran.code, Some(0), "{}", self.ran.stderr);
        assert_eq!(self.ran.stderr, "");
        for of in conversations {
            let mine = self.normal(&json!(self.asked(of)));
            let recorded = self.normal(&json!(self.expected(of)));
            assert_eq!(mine, recorded, "{of} of {}", self.recorded["name"]);
        }
    }

    /// Each send is answered with the recorded members and first sentence.
    fn check_answers(&self) {
        for (call, theirs) in self.recorded["expect"]["toolResult"].as_object().unwrap() {
            let theirs: Value = serde_json::from_str(theirs.as_str().unwrap()).unwrap();
            let theirs = self.normal(&theirs);
            let mine: Value = serde_json::from_str(&self.answer(call)).unwrap();
            let mine = self.normal(&mine);
            let keys = |answer: &Value| -> Vec<String> {
                answer.as_object().unwrap().keys().cloned().collect()
            };
            assert_eq!(keys(&mine), keys(&theirs), "{mine}");
            let words = theirs["message"].as_str().unwrap();
            let end = words.find(". ").or_else(|| words.find(".\n"));
            let first = end.map_or(words, |end| &words[..=end]);
            let message = mine["message"].as_str().unwrap();
            assert!(message.starts_with(first), "{message}");
            assert_eq!(mine["success"], theirs["success"]);
            for key in ["id", "name"] {
                assert_eq!(mine["pin"][key], theirs["pin"][key], "{mine}");
            }
            assert_eq!(mine["resumedAgentId"], theirs["resumedAgentId"], "{mine}");
        }
    }

    /// The Turns end with the recorded results and origins. The comparator writes a result without
    /// a Turn for each end but the last of several one Turn tells, which Ryuzi does not.
    fn check_results(&self) {
        let outline = |record: &Value| {
            let mut origin = record.get("origin").cloned().unwrap_or(Value::Null);
            if let Some(run) = origin.get_mut("runId") {
                *run = json!("{runId}");
            }
            json!({"result": record["result"], "num_turns": record["num_turns"],
                "origin": origin})
        };
        let results = self.ran.records.iter().filter(|r| r["type"] == "result");
        let mine: Vec<Value> = results.map(outline).collect();
        let theirs = self.recorded["expect"]["results"].as_array().unwrap();
        let theirs: Vec<Value> = (theirs.iter())
            .filter(|result| result["num_turns"] != 0)
            .cloned()
            .collect();
        // In the recorded order of members too.
        assert_eq!(
            self.normal(&json!(mine)).to_string(),
            self.normal(&json!(theirs)).to_string()
        );
    }

    /// The tasks start and end in the stream as recorded. The start of a sub-agent's own
    /// background sub-agent is not told yet (R6).
    fn check_tasks(&self) {
        let outline = |record: &Value| {
            let members: &[&str] = match record["subtype"].as_str()? {
                "background_tasks_changed" => &[],
                "task_started" => &["tool_use_id", "prompt"],
                "task_notification" => &["tool_use_id", "status", "summary"],
                _ => return None,
            };
            let mut outline = json!({"subtype": record["subtype"]});
            for member in members {
                outline[*member] = record[*member].clone();
            }
            if let Some(tasks) = record["tasks"].as_array() {
                outline["tasks"] = json!(tasks.len());
            }
            Some(outline)
        };
        let mine: Vec<Value> = self.ran.records.iter().filter_map(outline).collect();
        let theirs = self.recorded["expect"]["taskRecords"].as_array().unwrap();
        let theirs: Vec<Value> = (theirs.iter())
            .filter(|record| record.get("subtype").is_some())
            .cloned()
            .collect();
        assert_eq!(json!(mine), json!(theirs), "{}", self.recorded["name"]);
    }

    fn check(&self) {
        let conversations: Vec<&str> = (self.requests.iter()).map(|(of, _)| of.as_str()).collect();
        self.check_requests(&conversations);
        self.check_answers();
        self.check_results();
    }
}

/// f12-background-and-delegated-work/94 AC2: a sub-agent's message to `main` is in the main
/// conversation's next request after a tool round of its running Turn, and otherwise starts a Turn,
/// each once, with its sender's name in the request and in the result's origin. The messages one
/// sender sent in a row share a Turn, another's start the next, and each comes before its sender's
/// end.
#[test]
fn a_sub_agents_message_to_main_joins_its_turn_or_starts_one() {
    for name in [
        "p-main-round",
        "p-main-final",
        "p-main-idle",
        "p-main-twice",
        "p-main-two",
        "p-main-unnamed",
        "p-main-fg",
    ] {
        let talk = talk(name);
        talk.check();
        talk.check_tasks();
    }
}

/// f12-background-and-delegated-work/94 AC3: a message to a running sibling is in its next request
/// once, framed as an agent's, and one that comes as the sibling ends starts its next run.
#[test]
fn a_sub_agents_message_reaches_its_running_sibling_once() {
    for name in ["p-running", "p-race"] {
        let talk = talk(name);
        talk.check();
        talk.check_tasks();
    }
}

/// f12-background-and-delegated-work/94 AC3: a message to an ended sibling resumes it on its
/// history. That run's end goes to the sender's next request while the sender runs, and to the main
/// conversation once it has ended.
#[test]
fn a_sub_agents_message_resumes_its_ended_sibling() {
    for name in ["p-ended", "p-ended-round", "p-ended-first"] {
        let talk = talk(name);
        talk.check();
        talk.check_tasks();
    }
}

/// f12-background-and-delegated-work/94 AC3: a sub-agent that the message of the one that launched
/// it resumed runs on when TaskStop stops the sender, and its end starts a Turn of the main
/// conversation. The comparator starts one for the stop too, before that (R6), so that the main
/// conversation's last request alone is compared.
#[test]
fn a_resumed_sub_agent_outlives_the_sender_of_its_message() {
    let talk = talk("p-sender-stopped-child");
    talk.check_requests(&["CHILD_ALPHA", "CHILD_GAMMA"]);
    talk.check_answers();
    let last = |requests: Vec<Vec<Value>>| -> Value {
        let last = requests.last().unwrap().last().unwrap();
        talk.normal(&last["blocks"])
    };
    let recorded = last(talk.expected(MAIN));
    assert_eq!(recorded[0]["ends"][0]["tool-use-id"], "toolu_alpha_sm1");
    assert_eq!(last(talk.asked(MAIN)), recorded);
}

/// f12-background-and-delegated-work/94 AC3: the end of a run that a foreground sub-agent's message
/// started is in that sub-agent's next request after a tool round, and the main conversation hears
/// nothing of it.
#[test]
fn a_foreground_sub_agent_hears_of_the_end_of_the_run_it_resumed() {
    let talk = talk("p-sender-fg");
    talk.check();
    talk.check_tasks();
}

/// The wait ceiling ends a run that waits for a sub-agent alone and for what its message started:
/// a resumed run that goes on, or one whose end waits for the sender (not recorded).
#[test]
fn the_wait_ceiling_stops_a_sender_and_the_run_it_started() {
    for goes_on in [true, false] {
        let dirs = FreshDirs::new();
        let agent = |name: &str| {
            let input = json!({"name": name, "description": format!("Work of {name}"),
                "prompt": format!("CHILD_{}: do your part.", name.to_uppercase()),
                "run_in_background": true});
            json!({"id": format!("call_{name}"), "name": "Agent", "input": input})
        };
        let search = json!({"id": "find", "name": "ToolSearch",
            "input": {"query": "select:SendMessage"}});
        let send = json!({"id": "send", "name": "SendMessage",
            "input": {"to": "beta", "message": "MARKER."}});
        let text = |words: &str| json!({ "text": words });
        let launch = super::concurrency::calls("msg_launch", &[agent("alpha"), agent("beta")]);
        let mut queue = vec![format!("@unless {CHILD}\n\n{launch}")];
        for (of, entry, held) in [
            (MAIN, text("LAUNCHED"), Some("launched")),
            (MAIN, text("NOTED"), Some("noted")),
            ("CHILD_ALPHA", json!({ "toolUse": search }), Some("alpha")),
            ("CHILD_ALPHA", json!({ "toolUse": send }), None),
            ("CHILD_ALPHA", text("never sent"), Some("never")),
            ("CHILD_BETA", text("BETA-DONE"), Some("beta")),
            ("CHILD_BETA", text("AGAIN"), goes_on.then_some("never")),
        ] {
            let mut rules = match of {
                MAIN => vec![format!("@unless {CHILD}")],
                of => vec![
                    format!("@match {CHILD}"),
                    format!(r#"@match "text":"{of}: do your part"#),
                ],
            };
            rules.extend(held.map(|gate| format!("@hold {}", Case::gate(&dirs, gate).display())));
            queue.push(scripted(&entry, format!("msg_{}", queue.len()), &rules));
        }
        let case = Case::new(dirs, &queue);
        let mut argv = vec!["-p", PROMPT, "--output-format", "stream-json", "--verbose"];
        argv.extend(["--model", MODEL]);
        let running = case.run_with(&argv, "", true, None, |command| {
            command.env("RYUZI_PRINT_BG_WAIT_CEILING_MS", "500");
        });
        let came = |case: &Case, of: &str, n: usize| {
            let log = case.log();
            let bodies = log.iter().filter(|r| r["type"] == "request");
            let own = bodies.filter(|r| conversation(r["bodyUtf8"].as_str().unwrap()) == of);
            own.count() >= n
        };
        // No Turn ends, and so no wait starts, before what it is to find has happened.
        case.until("the launches answered", |case| came(case, MAIN, 2));
        case.open("beta");
        case.until("beta's end", |case| case.has_logged(ENDED, 1));
        case.open("launched");
        case.until("the Turn of beta's end", |case| came(case, MAIN, 3));
        case.open("alpha");
        case.until("the send and what it started", |case| {
            let started = came(case, "CHILD_ALPHA", 3) && came(case, "CHILD_BETA", 2);
            started && (goes_on || case.has_logged(ENDED, 2))
        });
        case.open("noted");
        let ran = running.finish();
        assert_eq!(ran.code, Some(0), "{}", ran.stderr);
        let (listed, last) = match goes_on {
            true => (
                r#"(subagent "Work of alpha", subagent "Work of beta"); stopping them."#,
                json!([["call_alpha", "stopped"], ["send", "stopped"]]),
            ),
            false => (
                r#"(subagent "Work of alpha"); stopping them."#,
                json!([["send", "completed"], ["call_alpha", "stopped"]]),
            ),
        };
        assert!(ran.stderr.contains(listed), "{}", ran.stderr);
        let of = |key: &str, value: &str| -> Vec<&Value> {
            let records = ran.records.iter();
            records.filter(|record| record[key] == value).collect()
        };
        let ends: Vec<Value> = (of("subtype", "task_notification").iter())
            .map(|end| json!([end["tool_use_id"], end["status"]]))
            .collect();
        assert_eq!(ends[0], json!(["call_beta", "completed"]));
        assert_eq!(json!(ends[1..]), last);
        let results = of("type", "result");
        let results: Vec<&Value> = results.iter().map(|record| &record["result"]).collect();
        assert_eq!(results, ["LAUNCHED", "NOTED"]);
    }
}

/// A sub-agent's messages to the one it started, running or ended, to the one that started it, to
/// itself and to a name nobody has. The end of a sub-agent's own background sub-agent goes to the
/// main conversation at once, where the comparator holds it for the parent (R6), so that the main
/// conversation of p-child is not compared.
#[test]
fn a_sub_agent_messages_its_child_its_parent_and_itself() {
    for name in ["p-child-ended", "p-parent", "p-self", "p-unknown"] {
        talk(name).check();
    }
    let child = talk("p-child");
    child.check_requests(&["CHILD_ALPHA", "CHILD_GAMMA"]);
    child.check_answers();
}

/// f12-background-and-delegated-work/94 AC4: a message that says the user approved a command
/// consents to nothing. The recipient's call of it, which the permission mode asks about, is denied
/// as any that nobody can answer, and the result of the Turn that tells its end lists the denial.
#[test]
fn a_message_that_claims_the_users_approval_gives_no_consent() {
    let talk = talk("p-consent");
    talk.check();
    assert_eq!(
        talk.answer("toolu_beta_ping"),
        "Ryuzi requested permissions to use Bash, but you haven't granted it yet."
    );
    let denials = talk.ran.records.iter().filter(|r| r["type"] == "result");
    let denied: Vec<&Value> = denials
        .flat_map(|record| record["permission_denials"].as_array().unwrap())
        .map(|denial| &denial["tool_use_id"])
        .collect();
    assert_eq!(denied, ["toolu_beta_ping"]);
}
