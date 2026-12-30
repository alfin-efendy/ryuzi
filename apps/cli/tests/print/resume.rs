//! A message sent with SendMessage resumes an ended sub-agent
//! (fixtures/background/agent-resume-print.json, f12-background-and-delegated-work/57), with the
//! packaged binary against the mock Provider (seam AS3). The mock routes each recorded reply to
//! the main conversation or to the sub-agent that reads its prompt, and holds the replies its
//! recording case held until the order that case measured is reached.

use super::concurrency::{Case, Ran, CHILD, MODEL};
use super::FreshDirs;
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Map, Value};
use std::fs;

const PROMPT: &str = "Start a worker and message it.";
const ALPHA: &str = "CHILD_ALPHA";
const BETA: &str = "CHILD_BETA";

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/agent-resume-print.json"
    ))
    .unwrap()
}

fn recorded(name: &str) -> Value {
    let cases = recording()["cases"].as_array().unwrap().clone();
    let case = cases.into_iter().find(|case| case["name"] == name);
    case.unwrap_or_else(|| panic!("no recorded case {name}"))
}

/// What a held reply waits for before the test releases it.
enum Until {
    /// The main conversation's request of this number, from 0, was answered.
    MainAnswered(usize),
    /// A main request carries the result of this call.
    Sent(&'static str),
    /// The sub-agent of this key sent its request of this number, from 0.
    Asked(&'static str, usize),
    /// The sub-agent of this key had its request of this number, from 0, answered.
    Answered(&'static str, usize),
}

/// The order a case's held replies are released in: the conversation and the number of the reply
/// in its queue, and what it waits for. A reply not named here is not held.
fn schedule(name: &str) -> Vec<(&'static str, usize, Until)> {
    use Until::{Asked, MainAnswered, Sent};
    let sm = "toolu_f1257_sm";
    let sm2 = "toolu_f1257_sm2";
    match name {
        "p-done" => vec![
            (ALPHA, 1, MainAnswered(2)),
            (ALPHA, 2, MainAnswered(4)),
            (ALPHA, 3, MainAnswered(6)),
        ],
        "p-byid" | "p-unnamed" | "p-nopersist" => {
            vec![(ALPHA, 1, MainAnswered(2)), (ALPHA, 2, MainAnswered(4))]
        }
        "p-two" => vec![
            (ALPHA, 1, MainAnswered(2)),
            (ALPHA, 2, Sent(sm2)),
            (ALPHA, 3, MainAnswered(6)),
        ],
        "p-race" => vec![
            ("main", 2, Asked(ALPHA, 1)),
            (ALPHA, 1, Sent(sm)),
            (ALPHA, 2, Asked(ALPHA, 2)),
        ],
        "p-race-two" => vec![
            ("main", 2, Asked(ALPHA, 1)),
            (ALPHA, 1, Sent(sm2)),
            (ALPHA, 2, Asked(ALPHA, 2)),
            (ALPHA, 3, Asked(ALPHA, 3)),
        ],
        "p-stopped" => vec![("main", 2, Asked(ALPHA, 0)), (ALPHA, 0, Sent(sm))],
        "p-failed" => vec![(ALPHA, 1, MainAnswered(2)), (ALPHA, 2, MainAnswered(4))],
        "p-limit" => vec![
            (ALPHA, 1, MainAnswered(2)),
            (ALPHA, 2, Sent(sm)),
            (BETA, 0, MainAnswered(6)),
        ],
        "p-fg" => vec![(ALPHA, 2, MainAnswered(3))],
        _ => Vec::new(),
    }
}

/// The recorded reply `entry` of the queue `conversation` as the mock's events, for the requests
/// `rules` accept.
fn scripted(entry: &Value, id: String, rules: &mut Vec<String>) -> String {
    let script = if let Some(tool) = entry.get("toolUse") {
        let (call, name) = (tool["id"].as_str().unwrap(), tool["name"].as_str().unwrap());
        // The mock puts in the ID the launch result gave.
        let input = (tool["input"].to_string()).replace("{agentId}", "{{agent_id}}");
        tool_use_script(&id, call, name, &input)
    } else if let Some(status) = entry.get("status") {
        rules.push(format!("@status {status}"));
        text_script(&id, "unused")
    } else {
        text_script(&id, entry["text"].as_str().unwrap())
    };
    format!("{}\n\n{script}", rules.join("\n"))
}

/// What a case's run left: the recorded case, the run's records and the bodies of the requests
/// for the Model, in arrival order.
struct Replayed {
    name: String,
    recorded: Value,
    ran: Ran,
    requests: Vec<Value>,
}

/// The sequence numbers of the main conversation's requests, in arrival order.
fn main_requests(case: &Case) -> Vec<u64> {
    let children = case.requests(&[CHILD]);
    let all = case.requests(&[]);
    all.into_iter()
        .filter(|seq| !children.contains(seq))
        .collect()
}

fn reached(case: &Case, until: &Until) -> bool {
    match until {
        Until::MainAnswered(n) => {
            (main_requests(case).get(*n)).is_some_and(|seq| case.at("response", *seq).is_some())
        }
        Until::Sent(call) => {
            let result = format!("\"tool_use_id\":\"{call}\"");
            let sent = case.requests(&[&result]);
            sent.iter()
                .any(|seq| !case.requests(&[CHILD]).contains(seq))
        }
        Until::Asked(key, n) => case.requests(&[CHILD, key]).len() > *n,
        Until::Answered(key, n) => (case.requests(&[CHILD, key]).get(*n))
            .is_some_and(|seq| case.at("response", *seq).is_some()),
    }
}

/// Runs the recorded case `name`, releasing its held replies in the order its schedule gives.
fn replay(name: &str) -> Replayed {
    replay_with(name, &[])
}

/// [`replay`] with `more` arguments.
fn replay_with(name: &str, more: &[&str]) -> Replayed {
    replay_scheduled(name, schedule(name), more)
}

/// [`replay_with`], releasing the held replies in the order `schedule` gives.
fn replay_scheduled(
    name: &str,
    schedule: Vec<(&'static str, usize, Until)>,
    more: &[&str],
) -> Replayed {
    let recorded = recorded(name);
    let dirs = FreshDirs::new();
    fs::write(dirs.workspace.join("note.txt"), "NOTE_CONTENT_57\n").unwrap();
    fs::write(dirs.workspace.join("other.txt"), "OTHER_CONTENT_57\n").unwrap();
    let gate = |conversation: &str, n: usize| Case::gate(&dirs, &format!("{conversation}-{n}"));
    let mut queue = Vec::new();
    for (conversation, entries) in recorded["queue"].as_object().unwrap() {
        for (n, entry) in entries.as_array().unwrap().iter().enumerate() {
            let id = format!("msg_f1257_{conversation}_{n}");
            let mut rules = match conversation.as_str() {
                "main" => vec![format!("@unless {CHILD}")],
                key => vec![format!("@match {CHILD}"), format!("@match {key}")],
            };
            let held = (schedule.iter()).any(|(c, at, _)| c == conversation && *at == n);
            if held {
                rules.push(format!("@hold {}", gate(conversation, n).display()));
            }
            queue.push(scripted(entry, id, &mut rules));
        }
    }
    let gates: Vec<_> = (schedule.iter())
        .map(|(conversation, n, _)| gate(conversation, *n))
        .collect();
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
    argv.extend(more);
    let env = recorded["env"].as_object().unwrap().clone();
    let running = case.run_with(&argv, "", true, None, |command| {
        for (name, value) in &env {
            // The comparator's variables are read under Ryuzi's names (ADR 0004).
            let name = name.replace("CLAUDE_CODE_", "RYUZI_");
            command.env(name, value.as_str().unwrap());
        }
    });
    for ((conversation, n, until), gate) in schedule.iter().zip(gates) {
        case.until(&format!("the release of {conversation} {n}"), |case| {
            reached(case, until)
        });
        fs::write(gate, "").unwrap();
    }
    let ran = running.finish();
    let bodies = (case.log().into_iter())
        .filter(|record| record["type"] == "request")
        .map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].as_str().unwrap()).unwrap())
        .filter(|body| body["model"] == MODEL)
        .collect();
    Replayed {
        name: name.to_owned(),
        recorded,
        ran,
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
            .join(""),
    }
}

/// The message a framed delivery carries, the words around it left out: Ryuzi's, or the
/// recording's.
fn sent(text: &str) -> Option<String> {
    let between = |start: &str, end: &str| {
        let (_, rest) = text.split_once(start)?;
        let (message, _) = rest.rsplit_once(end)?;
        Some(format!("sent: {message}"))
    };
    between(
        "sent you a message while you worked:\n",
        "\n\nDeal with it before you finish your current task.",
    )
    .or_else(|| {
        between(
            "The coordinator sent a message while you were working:\n",
            "\n\nAddress this before completing your current task.",
        )
    })
}

/// A sub-agent's conversation without the reminders and system messages, the prose each side
/// words itself: every block with its role.
fn outline(messages: &[Value]) -> Vec<Value> {
    let mut blocks = Vec::new();
    for message in messages {
        let role = message["role"].as_str().unwrap();
        if role == "system" {
            continue;
        }
        let content = match &message["content"] {
            Value::String(text) => vec![json!({"type": "text", "text": text})],
            content => content.as_array().cloned().unwrap_or_default(),
        };
        // The recording's outline names a block by what it holds.
        let recorded = message.get("blocks").and_then(Value::as_array);
        for block in recorded.cloned().unwrap_or(content) {
            let entry = if let Some(text) = block.get("text").and_then(Value::as_str) {
                if text.starts_with("<system-reminder>") {
                    continue;
                }
                let text = sent(text).unwrap_or_else(|| text.trim_end().to_owned());
                json!([role, "text", text])
            } else if block["type"] == "tool_use" {
                json!([role, "use", block["id"], block["name"], block["input"]])
            } else if block.get("toolUse").is_some() {
                json!([role, "use", block["toolUse"], block["name"], block["input"]])
            } else if block["type"] == "tool_result" {
                json!([
                    role,
                    "result",
                    block["tool_use_id"],
                    text_of(&block["content"])
                ])
            } else if block.get("toolResult").is_some() {
                json!([
                    role,
                    "result",
                    block["toolResult"],
                    text_of(&block["content"])
                ])
            } else if block.get("reminder").is_some() {
                continue;
            } else {
                json!([role, block])
            };
            blocks.push(entry);
        }
    }
    blocks
}

/// The tags of each task notification in `messages`.
fn notifications(messages: &Value) -> Vec<Map<String, Value>> {
    let texts: Vec<String> = (messages.as_array().unwrap().iter())
        .map(|message| text_of(&message["content"]))
        .collect();
    let mut found = Vec::new();
    for text in texts {
        let mut rest = text.as_str();
        while let Some((_, after)) = rest.split_once("<task-notification>") {
            let (note, after) = after.split_once("</task-notification>").unwrap();
            let mut tags = Map::new();
            for tag in ["tool-use-id", "status", "summary", "result", "usage"] {
                let value = note
                    .split_once(&format!("<{tag}>"))
                    .and_then(|(_, rest)| rest.split_once(&format!("</{tag}>")))
                    .map(|(value, _)| value.to_owned());
                if let Some(value) = value {
                    tags.insert(tag.to_owned(), value.into());
                }
            }
            found.push(tags);
            rest = after;
        }
    }
    found
}

/// A record's or a notification's summary without the Provider's error, which names the
/// mock's request.
fn unnamed_error(mut members: Map<String, Value>) -> Map<String, Value> {
    if let Some(summary) = members.get("summary").and_then(Value::as_str) {
        if let Some((head, _)) = summary.split_once(" due to an API error: ") {
            let head = head.to_owned();
            members.insert("summary".to_owned(), head.into());
        }
    }
    members
}

/// A notification's facts that do not depend on the run's time: its usage as its tool uses.
fn told(mut tags: Map<String, Value>) -> Map<String, Value> {
    if let Some(usage) = tags.remove("usage") {
        let usage = usage.as_str().unwrap();
        let uses = usage.split_once("<tool_uses>").unwrap().1;
        let uses = uses.split_once('<').unwrap().0;
        tags.insert("tool_uses".to_owned(), uses.into());
    }
    let summary = tags["summary"].as_str().unwrap().replace("&quot;", "\"");
    tags.insert("summary".to_owned(), summary.into());
    unnamed_error(tags)
}

impl Replayed {
    fn expect(&self) -> &Value {
        &self.recorded["expect"]
    }

    /// The requests of the sub-agent whose prompt holds `key`.
    fn of(&self, key: &str) -> Vec<&Value> {
        (self.requests.iter())
            .filter(|body| {
                let body = body.to_string();
                body.contains(CHILD) && body.contains(key)
            })
            .collect()
    }

    fn last_main(&self) -> &Value {
        let mut main = (self.requests.iter()).filter(|body| !body.to_string().contains(CHILD));
        main.next_back().expect("a main request")
    }

    /// The result block of the call `id` in the last main request.
    fn result(&self, id: &str) -> Value {
        let messages = self.last_main()["messages"].as_array().unwrap().iter();
        let blocks = messages.filter_map(|m| m["content"].as_array()).flatten();
        let mut found = blocks.filter(|b| b["type"] == "tool_result" && b["tool_use_id"] == id);
        found
            .next()
            .unwrap_or_else(|| panic!("{}: no result of {id}", self.name))
            .clone()
    }

    /// The agent ID the launch result of alpha's Agent call gave.
    fn agent_id(&self) -> String {
        let launch = text_of(&self.result("toolu_f1257_ag")["content"]);
        let id = launch.split("agentId: ").nth(1).expect("an agent ID");
        id.chars().take_while(char::is_ascii_alphanumeric).collect()
    }

    /// `value` of the recording with alpha's ID and ref in place of their names.
    fn fill(&self, value: &Value) -> Value {
        let id = self.agent_id();
        let digest =
            ring::digest::digest(&ring::digest::SHA256, format!("subagent:{id}").as_bytes());
        let reference: String = digest.as_ref()[..3]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let text = value
            .to_string()
            .replace("{agentId:7}", &id[..7])
            .replace("{agentId}", &id)
            .replace("{agentId1}", &id)
            .replace("{ref}", &reference);
        serde_json::from_str(&text).unwrap()
    }

    /// The task records of the run, in the recording's form.
    fn task_records(&self) -> Vec<Value> {
        let kinds = [
            "task_started",
            "task_notification",
            "background_tasks_changed",
        ];
        (self.ran.records.iter())
            .filter(|record| {
                record["type"] == "system" && kinds.iter().any(|kind| record["subtype"] == *kind)
            })
            .map(|record| {
                let mut entry = Map::new();
                for key in [
                    "subtype",
                    "tool_use_id",
                    "status",
                    "summary",
                    "prompt",
                    "is_backgrounded",
                ] {
                    if let Some(value) = record.get(key) {
                        entry.insert(key.to_owned(), value.clone());
                    }
                }
                if let Some(tasks) = record["tasks"].as_array() {
                    entry.insert("tasks".to_owned(), tasks.len().into());
                }
                unnamed_error(entry).into()
            })
            .collect()
    }

    /// The records' user record of the call `id`'s result.
    fn used(&self, id: &str) -> &Value {
        let found = self.ran.records.iter().find(|record| {
            record["type"] == "user" && record["message"]["content"][0]["tool_use_id"] == id
        });
        &found.unwrap_or_else(|| panic!("{}: no record of {id}", self.name))["tool_use_result"]
    }

    /// The answers of the sends: a resume's is the recording's, member for member; a queued
    /// send's has the recorded first sentence and Ryuzi's words that finishing first resumes the
    /// recipient, which the sender waits for (ADR 0025).
    fn check_answers(&self) {
        let recorded = self.expect()["toolResult"].as_array().unwrap();
        for (n, recorded) in recorded.iter().enumerate() {
            let call = recorded["tool_use_id"].as_str().unwrap();
            let result = self.result(call);
            assert_eq!(result.get("is_error"), None, "{}", self.name);
            let content = result["content"].as_array().expect("a text block");
            assert_eq!(content.len(), 1, "{}", self.name);
            let mine = content[0]["text"].as_str().unwrap();
            let theirs = self.fill(&recorded["text"]);
            let theirs = theirs.as_str().unwrap();
            let used = self.fill(&self.expect()["toolUseResult"][n]);
            if theirs.contains("resumedAgentId") {
                assert_eq!(mine, theirs, "{}", self.name);
                assert_eq!(
                    self.used(call).to_string(),
                    used.to_string(),
                    "{}",
                    self.name
                );
            } else {
                let theirs: Value = serde_json::from_str(theirs).unwrap();
                let answer: Value = serde_json::from_str(mine).unwrap();
                let message = answer["message"].as_str().unwrap();
                let words = theirs["message"].as_str().unwrap();
                let first = &words[..words.find(" tool round.").unwrap() + " tool round.".len()];
                assert!(message.starts_with(first), "{message}");
                for fact in [
                    "finishes before that round, it is resumed with the message",
                    "another notification",
                    "wait for that notification before you send it again",
                ] {
                    assert!(message.contains(fact), "{fact}: {message}");
                }
                let pin = &theirs["pin"];
                assert_eq!(
                    mine,
                    json!({"success": true, "message": message, "pin": pin}).to_string()
                );
                assert_eq!(
                    self.used(call).to_string(),
                    json!({"success": true, "message": message, "queuedForAgent": true,
                        "pin": pin})
                    .to_string()
                );
            }
        }
    }

    /// Each sub-agent's requests carry the recording's conversations: the history, then the
    /// message once as the next prompt, framed, with no prior call run again.
    fn check_children(&self) {
        for (key, requests) in self.expect()["children"].as_object().unwrap() {
            let mine = self.of(key);
            let requests = requests.as_array().unwrap();
            assert_eq!(mine.len(), requests.len(), "{}: {key}", self.name);
            for (n, (mine, theirs)) in mine.iter().zip(requests).enumerate() {
                let theirs = self.fill(theirs);
                assert_eq!(
                    outline(mine["messages"].as_array().unwrap()),
                    outline(theirs.as_array().unwrap()),
                    "{}: {key} request {n}",
                    self.name
                );
            }
        }
    }

    /// The notifications the main conversation was told are the recording's: the call each names,
    /// its status, summary, result and tool uses. The comparator also tells the Model of a
    /// TaskStop, which Ryuzi does not (p-stopped).
    fn check_notifications(&self) {
        let theirs: Vec<Map<String, Value>> = (self.expect()["notifications"].as_array().unwrap())
            .iter()
            .filter(|note| note["status"] != "killed")
            .map(|note| {
                let mut tags = self.fill(note).as_object().unwrap().clone();
                tags.retain(|_, value| !value.is_null());
                told(tags)
            })
            .collect();
        let mine: Vec<Map<String, Value>> = notifications(&self.last_main()["messages"])
            .into_iter()
            .map(told)
            .collect();
        assert_eq!(mine, theirs, "{}", self.name);
    }

    /// The task records are the recording's: a resumed task starts anew under the send's call,
    /// or the launching call where it went on by itself, and ends again.
    fn check_task_records(&self) {
        let theirs: Vec<Value> = (self.expect()["taskRecords"].as_array().unwrap().iter())
            .filter(|entry| entry.get("subtype").is_some())
            .map(|entry| unnamed_error(self.fill(entry).as_object().unwrap().clone()).into())
            .collect();
        assert_eq!(self.task_records(), theirs, "{}", self.name);
    }

    fn check_counts(&self) {
        let result = (self.ran.records.iter().rev())
            .find(|record| record["type"] == "result")
            .expect("a result");
        let theirs = &self.expect()["subagentStats"];
        for member in ["spawned", "started_in_background", "completed", "failed"] {
            assert_eq!(
                result["subagent_stats"][member], theirs[member],
                "{}: {member}",
                self.name
            );
        }
    }

    fn check_run(&self) {
        assert_eq!(self.ran.code, Some(0), "{}", self.ran.stderr);
        assert_eq!(self.ran.stderr, "", "{}", self.name);
        let inputs: Vec<Value> = (self.ran.records.iter())
            .filter_map(|record| record["message"]["content"].as_array())
            .flatten()
            .filter(|block| block["type"] == "tool_use" && block["name"] == "SendMessage")
            .map(|block| block["input"].clone())
            .collect();
        assert_eq!(
            json!(inputs),
            self.fill(&self.expect()["streamInput"]),
            "{}",
            self.name
        );
    }

    /// Everything a case of a completed or failed sub-agent is compared by.
    fn check(&self) {
        self.check_run();
        self.check_answers();
        self.check_children();
        self.check_notifications();
        self.check_task_records();
        self.check_counts();
        assert_eq!(
            json!(self.requests.len()),
            self.expect()["providerRequests"],
            "{}",
            self.name
        );
    }
}

/// AC1 and AC3 (p-done): by name after a normal completion, twice. Each run restores the whole
/// history, the first run's Read and its result included, and appends the message once; each end
/// notifies under the send that resumed it. Each run has a run ID of its own, which the origin of
/// the result of the Turn its end started names.
#[test]
fn a_message_resumes_a_completed_sub_agent_by_name() {
    let replayed = replay("p-done");
    replayed.check();
    let records = replayed.ran.records.iter();
    let ends: Vec<&Value> = (records.clone())
        .filter(|record| record["subtype"] == "task_notification")
        .map(|record| &record["run_id"])
        .collect();
    let origins: Vec<&Value> = records
        .filter(|record| record["type"] == "result" && !record["origin"].is_null())
        .map(|record| &record["origin"]["runId"])
        .collect();
    assert_eq!(origins, ends);
    assert!(
        ends[0] != ends[1] && ends[1] != ends[2] && ends[0] != ends[2],
        "{ends:?}"
    );
}

/// AC3 (p-nopersist): with --no-session-persistence the history is restored from memory.
#[test]
fn a_resume_needs_no_persistence() {
    replay_with("p-nopersist", &["--no-session-persistence"]).check();
}

/// p-limit: a resume is not held to the limit on sub-agents running at once.
#[test]
fn a_resume_takes_no_free_place() {
    replay("p-limit").check();
}

/// AC2 (p-race, p-race-two): a message that waits when alpha finishes resumes it once after that
/// run's notification, which is followed by one new notification; two messages, two runs. p-two:
/// a second send after a resume is queued for the resumed run.
#[test]
fn a_message_left_when_a_sub_agent_ends_resumes_it_once() {
    for name in ["p-race", "p-race-two", "p-two"] {
        replay(name).check();
    }
}

/// p-two with alpha's end taken up before the main Turn ends: SENT_DONE waits until alpha's
/// reply has gone out, so the Turn writes the end and the run the queued message goes on with,
/// and the notification Turn then tells the same end. Each is written once, as the recording
/// has them, whichever comes first (fix-check of compact-window, 2026-12-23).
#[test]
fn an_end_taken_up_within_the_turn_is_written_once() {
    let mut order = schedule("p-two");
    order.insert(2, ("main", 5, Until::Answered(ALPHA, 2)));
    replay_scheduled("p-two", order, &[]).check();
}

/// AC1 (p-byid, p-unnamed): by agent ID, which the result's message cuts to seven characters.
#[test]
fn a_message_resumes_a_sub_agent_by_its_id() {
    for name in ["p-byid", "p-unnamed"] {
        replay(name).check();
    }
}

/// p-failed: a sub-agent a failed request ended is resumed from its last result on.
#[test]
fn a_message_resumes_a_failed_sub_agent() {
    replay("p-failed").check();
}

/// p-stopped: a sub-agent TaskStop stopped is resumed, an interruption before the message.
#[test]
fn a_message_resumes_a_sub_agent_task_stop_stopped() {
    let replayed = replay("p-stopped");
    replayed.check_run();
    replayed.check_answers();
    replayed.check_children();
    replayed.check_notifications();
    replayed.check_task_records();
    replayed.check_counts();
}

/// p-fg: a sub-agent that ran in the foreground is resumed in the background, its counts anew.
#[test]
fn a_message_resumes_a_foreground_sub_agent_in_the_background() {
    replay("p-fg").check();
}

/// p-nobg: with background tasks off the resumed sub-agent runs within the send, whose result
/// hands its report back (Ryuzi's words for the facts the comparator's carry: resumed, the report
/// follows).
#[test]
fn with_background_tasks_off_a_resumed_sub_agent_runs_within_the_send() {
    let replayed = replay("p-nobg");
    replayed.check_run();
    replayed.check_children();
    replayed.check_task_records();
    replayed.check_counts();
    let result = replayed.result("toolu_f1257_sm");
    assert_eq!(result.get("is_error"), None);
    let text = text_of(&result["content"]);
    let (first, report) = text.split_once('\n').expect("a hand-back");
    let first: Value = serde_json::from_str(first).unwrap();
    assert_eq!(first["success"], true);
    let message = first["message"].as_str().unwrap();
    assert!(message.starts_with("Resumed agent."), "{message}");
    assert!(message.contains("report follows"), "{message}");
    assert!(report.starts_with("[Subagent hand-back]"), "{report}");
    assert!(report.ends_with("\n  ALPHA_REPORT_2"), "{report}");
    // The records keep the report apart from the answer, in the comparator's object.
    assert_eq!(
        replayed.used("toolu_f1257_sm").to_string(),
        replayed
            .fill(&replayed.expect()["toolUseResult"][0])
            .to_string()
    );
    assert_eq!(
        json!(replayed.requests.len()),
        replayed.expect()["providerRequests"]
    );
}
