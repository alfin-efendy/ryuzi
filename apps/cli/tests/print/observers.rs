//! Observer agents in print mode (spec f12-background-and-delegated-work R64;
//! fixtures/background/observer-print.json and observer-review-print.json), with the packaged
//! binary against the mock Provider (seam AS3). Each recorded case runs again with its agent
//! files, its replies and the switch RYUZI_EXPERIMENTAL_OBSERVER_AGENTS; what each observer is
//! sent, offered and answered is the recording's. A reply is held until the request the
//! recording's order needs has arrived.
//!
//! Ryuzi words the prose the Model is sent (ADR 0025 as amended by ADR 0079). Its facts are
//! listed beside the checks of the framing, the digest's first line and closing words, and the
//! words around a report.

use super::concurrency::{Case, MODEL};
use super::FreshDirs;
use crate::common::mock::{text_script, tool_use_script};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

/// What only the requests of a sub-agent without an agent file hold, and what only those of one
/// with a file hold.
const BUILT_IN: &str = "You are a sub-agent:";
const FRAMED: &str = "You run as a sub-agent:";
/// What only an observer's requests hold, and what tells a direct observer from one that a
/// sub-agent inherited.
const OBSERVER: &str = "background observer";
const DIRECT: &str = "You watch the agent";
const INHERITED: &str = "You watch the worker";
/// The first words of a digest's first line and of its closing words.
const HEAD: &str = "[The tags of this digest carry nonce=";
const TAIL: &str = "That was a digest of the agent you watch";
/// What only the main conversation's requests after its Agent call hold. A report or a background
/// sub-agent's end that comes before the first of them is made rides it and starts no Turn of its
/// own, so a case that replays such a Turn holds what brings it until that request is out.
const AFTER_AGENT_CALL: &[&str] = &["\"tool_result\"", "toolu_ag"];

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/observer-print.json"
    ))
    .unwrap()
}

fn recorded(name: &str) -> Value {
    let cases = recording()["cases"].as_array().unwrap().clone();
    let case = cases.into_iter().find(|case| case["name"] == name);
    case.unwrap_or_else(|| panic!("no recorded case {name}"))
}

/// `text` with each `{c*n}` written out.
fn expanded(text: &str) -> String {
    let runs = Regex::new(r"\{(.)\*(\d+)\}").unwrap();
    runs.replace_all(text, |found: &regex::Captures<'_>| {
        found[1].repeat(found[2].parse().unwrap())
    })
    .into_owned()
}

fn expanded_value(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(expanded(text)),
        Value::Array(items) => Value::Array(items.iter().map(expanded_value).collect()),
        Value::Object(members) => Value::Object(
            (members.iter())
                .map(|(key, value)| (key.clone(), expanded_value(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// One reply with a tool use for each of `calls`.
fn tool_uses(message: &str, calls: &[Value]) -> String {
    let mut events = vec![
        json!({"type":"message_start","message":{"id":message,"type":"message",
        "role":"assistant","model":"{{model}}","content":[],"stop_reason":null,
        "stop_sequence":null,"usage":{"input_tokens":12,"output_tokens":1}}}),
    ];
    for (index, call) in calls.iter().enumerate() {
        events.extend([
            json!({"type":"content_block_start","index":index,"content_block":{"type":"tool_use",
                "id":call["id"],"name":call["name"],"input":{}}}),
            json!({"type":"content_block_delta","index":index,"delta":{"type":"input_json_delta",
                "partial_json":call["input"].to_string()}}),
            json!({"type":"content_block_stop","index":index}),
        ]);
    }
    events.extend([
        json!({"type":"message_delta","delta":{"stop_reason":"tool_use","stop_sequence":null},
            "usage":{"output_tokens":5}}),
        json!({"type":"message_stop"}),
    ]);
    let sse = |event: &Value| {
        let kind = event["type"].as_str().unwrap();
        format!("event: {kind}\ndata: {event}\n\n")
    };
    events.iter().map(sse).collect()
}

/// The directives of the replies of route `route` of a case, whose main conversation runs as
/// the agent `lead` when `led`.
fn rules(route: &str, led: bool) -> Vec<String> {
    let has = |mark: &str| format!("@match {mark}");
    let lacks = |mark: &str| format!("@unless {mark}");
    match route {
        "main" if led => vec![has("BODY_LEAD"), lacks(FRAMED)],
        "main" => vec![lacks(BUILT_IN), lacks(FRAMED)],
        "CHILD_ONE" => vec![has(BUILT_IN), has(route), lacks(OBSERVER)],
        "CHILD_TWO" => vec![has(BUILT_IN), has(route), lacks("CHILD_ONE")],
        "CHILD_THREE" => vec![has(BUILT_IN), has(route), lacks("CHILD_TWO")],
        "of the worker" => vec![has(INHERITED)],
        "paired with the agent" => vec![has(DIRECT)],
        "[observer" => vec![has(OBSERVER)],
        body if body.starts_with("BODY_") => vec![has(body), has(FRAMED)],
        observer => vec![has(observer)],
    }
}

/// The reply `entry` of route `route`, held until something happened.
#[derive(Clone, Copy)]
struct Hold {
    route: &'static str,
    entry: usize,
    until: Until,
}

/// What a held reply waits for.
#[derive(Clone, Copy, Debug)]
enum Until {
    /// This many requests whose bodies hold each of these marks arrived.
    Asked(&'static [&'static str], usize),
    /// A request whose body holds each of these marks got its whole reply.
    Answered(&'static [&'static str]),
    /// Print mode waits after its last Turn, as its log says.
    Waits,
    /// Nothing: the run ends without the reply.
    Never,
}

const fn hold(
    route: &'static str,
    entry: usize,
    marks: &'static [&'static str],
    count: usize,
) -> Hold {
    held(route, entry, Until::Asked(marks, count))
}

const fn held(route: &'static str, entry: usize, until: Until) -> Hold {
    Hold {
        route,
        entry,
        until,
    }
}

impl Until {
    fn happened(self, case: &Case) -> bool {
        match self {
            Until::Asked(marks, count) => case.requests(marks).len() >= count,
            Until::Answered(marks) => (case.requests(marks).first())
                .is_some_and(|seq| case.at("response", *seq).is_some()),
            Until::Waits => {
                let log = case.dirs.harness().join("engine.log");
                fs::read_to_string(log)
                    .is_ok_and(|log| log.contains("[engine] waiting for background tasks"))
            }
            Until::Never => true,
        }
    }
}

/// One conversation's requests: the tools the first offers, and the blocks each request added to
/// the one before it.
#[derive(Debug, Default)]
struct Conversation {
    tools: Vec<String>,
    requests: Vec<Vec<Value>>,
    seen: usize,
}

/// What a case's run left.
struct Replayed {
    recorded: Value,
    records: Vec<Value>,
    conversations: BTreeMap<String, Conversation>,
    requests: usize,
    stderr: String,
    /// How long the run went on once the last thing a reply is held for had happened.
    after: Duration,
}

/// The first request's texts of `body`.
fn opening(body: &Value) -> Vec<String> {
    match &body["messages"][0]["content"] {
        Value::String(text) => vec![text.clone()],
        blocks => (blocks.as_array().into_iter().flatten())
            .filter_map(|block| block["text"].as_str().map(str::to_owned))
            .collect(),
    }
}

/// The conversation `body` belongs to, named as the recording names it.
fn key(body: &Value) -> String {
    let system = body["system"].to_string();
    let marker = Regex::new(r"(?:OBS|BODY)_[A-Z0-9_]+").unwrap();
    let marker = marker.find(&system).map(|found| found.as_str().to_owned());
    let texts = opening(body);
    if let Some(framing) =
        (texts.iter()).find(|t| t.starts_with(DIRECT) || t.starts_with(INHERITED))
    {
        let who = Regex::new(r#"^You watch the (?:agent|worker) "([^"]*)""#).unwrap();
        let who = who.captures(framing).unwrap()[1].to_owned();
        let task = Regex::new("<user-message [^>]*>\n([^\n]{0,40})").unwrap();
        let task = (texts.iter()).find_map(|text| task.captures(text));
        let task = task.map_or(String::new(), |found| found[1].to_owned());
        let marker = marker.unwrap_or_else(|| "(built-in)".to_owned());
        return format!("observer {marker} of {who}: {task}");
    }
    match marker {
        Some(marker) if marker == "BODY_LEAD" => "main".to_owned(),
        Some(marker) => marker,
        None if system.contains(BUILT_IN) => {
            let task = Regex::new("CHILD_[A-Z]+").unwrap();
            let task = texts.iter().find_map(|text| task.find(text));
            task.expect("a child's prompt").as_str().to_owned()
        }
        None => "main".to_owned(),
    }
}

/// `text` with the run-dependent values of the recording's normalizations.
fn normal(text: &str, ws: &str) -> String {
    let text = text.replace(ws, "{ws}");
    let ids = Regex::new(r"\ba[0-9a-f]{16}\b|\{agentId\d+\}").unwrap();
    let text = ids.replace_all(&text, "{agentId}");
    let nonces = Regex::new(r#"nonce="(?:[A-Za-z0-9_-]{8}|\{nonce\d+\})""#).unwrap();
    let text = nonces.replace_all(&text, r#"nonce="{nonce}""#);
    let times = Regex::new(r"duration_ms: (?:\d+|\{ms\})").unwrap();
    let text = times.replace_all(&text, "duration_ms: {ms}");
    let ages = Regex::new(r"started (?:\d+s|\{age\}) ago").unwrap();
    ages.replace_all(&text, "started {age} ago").into_owned()
}

/// A digest as compared: without its first line, closing words and the words around a report,
/// which are Ryuzi's own, the Agent tool's own results (ticket 02's) and what Read says of a file
/// it cannot find (its own ticket's) replaced, and an item that comes several times in a row
/// written once.
fn digest(text: &str, ws: &str) -> String {
    let text = normal(text, ws);
    let head = Regex::new(&format!(
        r"^(?:\{{deliveryHeader:nonce\d+\}}|{}[^\n]*\])",
        regex::escape(HEAD)
    ))
    .unwrap();
    assert!(head.is_match(&text), "no first line: {text:.200}");
    let text = head.replace(&text, "{deliveryHeader}").into_owned();
    let closing = text.find(&format!("\n\n{TAIL}"));
    let text = match closing {
        Some(at) => {
            let after = "without an answer.";
            let end = at + text[at..].find(after).expect("the closing words") + after.len();
            format!("{}\n\n{{postamble}}{}", &text[..at], &text[end..])
        }
        None => text,
    };
    let report = Regex::new(
        r#"(?s)(<non-user-message [^>]*source="observer">\n).*?(<agent-message from=.*?</agent-message>).*?(\n</non-user-message>)"#,
    )
    .unwrap();
    let text = report.replace_all(&text, "$1$2$3");
    let block = Regex::new(r"(?s)<tool-result [^>]*>\n.*?\n</tool-result>").unwrap();
    let text = block.replace_all(&text, |found: &regex::Captures<'_>| {
        let (open, rest) = found[0].split_once('\n').unwrap();
        let content = &rest[..rest.len() - "\n</tool-result>".len()];
        let content = match content {
            content if content.contains("<usage>subagent_tokens:") => "{handBack}",
            content if content.contains("\noutput_file: ") => "{launchText}",
            // A name too long for the file system is a different error here.
            content if content.starts_with("File does not exist.") => "{noFile}",
            content if content.contains("(os error ") => "{noFile}",
            content => content,
        };
        format!("{open}\n{content}\n</tool-result>")
    });
    let mut kept = String::new();
    let mut rest = &text[..];
    while let Some(found) = block.find(rest) {
        kept.push_str(&rest[..found.end()]);
        rest = &rest[found.end()..];
        let again = format!("\n\n{}", found.as_str());
        let mut times = 1;
        while let Some(after) = rest.strip_prefix(&again) {
            (rest, times) = (after, times + 1);
        }
        if times > 1 {
            kept.push_str(&format!("\n{{times {times}}}"));
        }
    }
    kept.push_str(rest);
    kept
}

/// The case `name` run again with its replies held as `holds` say; it writes nothing on stderr.
fn replay(name: &str, holds: &[Hold]) -> Replayed {
    let replayed = replay_with(name, holds, &[]);
    assert_eq!(replayed.stderr, "", "{name}");
    replayed
}

/// As [`replay`], with the variables `more` set too, whatever the run writes on stderr.
fn replay_with(name: &str, holds: &[Hold], more: &[(&str, &str)]) -> Replayed {
    let recorded = recorded(name);
    let shared = recording()["files"].clone();
    let dirs = FreshDirs::new();
    let write = |path: &str, text: &str| {
        let path = path.replace(".claude/", ".ryuzi/");
        let path = dirs.workspace.join(path.replace("CLAUDE.md", "AGENTS.md"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    for (path, text) in shared["agents"].as_object().unwrap() {
        // Ryuzi leaves a declared `Agent` unresolved (ADR 0066), so the recorded parents, which
        // declare it, stand here without a list to launch their sub-agents.
        write(
            path,
            &text.as_str().unwrap().replace("tools: Agent, Read\n", ""),
        );
    }
    write("note.txt", "NOTE_CONTENT_28\n");
    write("tags.txt", shared["shared"]["tags.txt"].as_str().unwrap());
    let line = |n: usize| format!("L{n:03} {}\n", "x".repeat(94));
    write("big.txt", &(0..30).map(line).collect::<String>());
    for (path, text) in recorded["files"].as_object().unwrap() {
        write(path, text.as_str().unwrap());
    }
    write(
        ".ryuzi/settings.local.json",
        &recorded["settingsLocal"].to_string(),
    );

    let args: Vec<String> = (recorded["args"].as_array().unwrap().iter())
        .map(|arg| arg.as_str().unwrap().to_owned())
        .collect();
    let led = args.iter().any(|arg| arg == "lead");
    let gate = |route: &str, entry: usize| {
        let route = route.replace(|c: char| !c.is_ascii_alphanumeric(), "_");
        Case::gate(&dirs, &format!("{route}-{entry}"))
    };
    let mut queue = Vec::new();
    let mut routes: Vec<_> = recorded["queue"].as_object().unwrap().iter().collect();
    // The observers' replies first: their requests quote the other conversations' prompts.
    routes.sort_by_key(|(route, _)| route.as_str() == "main" || route.starts_with("BODY_"));
    for (route, entries) in routes {
        let mut entries = entries.as_array().unwrap().clone();
        // The mock's own reply cannot be held: a reply held past the recorded ones is one more.
        let held = holds.iter().filter(|h| h.route == route).map(|h| h.entry);
        let count = entries.len().max(held.max().map_or(0, |last| last + 1));
        entries.resize(count, json!({"text": "ok"}));
        for (n, entry) in entries.iter().enumerate() {
            let entry = expanded_value(entry);
            let id = format!("msg_f28_{n}");
            let mut lines = rules(route, led);
            if holds.iter().any(|h| h.route == route && h.entry == n) {
                lines.push(format!("@hold {}", gate(route, n).display()));
            }
            let script = if let Some(call) = entry.get("toolUse") {
                // The recording's mock fills in the observer's ID. A replay takes it from a
                // listing where the case has one; else it names an ID no agent has, and the
                // cases send-id and send-id-ended check sending by ID.
                let input = (call["input"].to_string())
                    .replace("__LISTED__", "{{listed_agent}}")
                    .replace("__AGENTID_OBS_WATCHER__", "a0000000000000000");
                let (call, name) = (call["id"].as_str(), call["name"].as_str());
                tool_use_script(&id, call.unwrap(), name.unwrap(), &input)
            } else if let Some(calls) = entry.get("toolUses") {
                tool_uses(&id, calls.as_array().unwrap())
            } else {
                text_script(&id, entry["text"].as_str().unwrap())
            };
            queue.push(format!("{}\n\n{script}", lines.join("\n")));
        }
    }
    let gates: Vec<_> = holds.iter().map(|h| (*h, gate(h.route, h.entry))).collect();
    let case = Case::new(dirs, &queue);
    let prompt = recorded["prompt"].as_str().unwrap();
    let mut argv = vec!["-p"];
    if !prompt.is_empty() {
        argv.push(prompt);
    }
    argv.extend([
        "--output-format",
        "stream-json",
        "--verbose",
        "--model",
        MODEL,
    ]);
    argv.extend(args.iter().map(String::as_str).filter(|arg| {
        // The recording's --model stands before these.
        *arg != MODEL
    }));
    let stdin = recorded["stdin"].as_str().unwrap_or_default();
    let env = recorded["env"].as_object().unwrap().clone();
    let running = case.run_with(&argv, stdin, true, None, |command| {
        for (name, value) in &env {
            // The comparator's variables are read under Ryuzi's names (ADR 0004).
            let name = name.replace("CLAUDE_CODE_", "RYUZI_");
            command.env(name, value.as_str().unwrap());
        }
        command.envs(more.iter().copied());
    });
    for (at, (hold, gate)) in gates.iter().enumerate() {
        let what = format!("{:?} before {} {}", hold.until, hold.route, hold.entry);
        case.until(&what, |case| hold.until.happened(case));
        // A reply held for two things has one gate, opened once both are there.
        let later = gates[at + 1..].iter().any(|(_, later)| later == gate);
        if !later && !matches!(hold.until, Until::Never) {
            fs::write(gate, "").unwrap();
        }
    }
    let happened = Instant::now();
    let ran = running.finish();
    let after = happened.elapsed();
    assert_eq!(json!(ran.code), recorded["expect"]["exitCode"], "{name}");

    let bodies: Vec<Value> = (case.log().into_iter())
        .filter(|record| record["type"] == "request")
        .map(|record| serde_json::from_str(record["bodyUtf8"].as_str().unwrap()).unwrap())
        .collect();
    let requests = bodies.len();
    let mut conversations = BTreeMap::<String, Conversation>::new();
    for body in &bodies {
        let conversation = conversations.entry(key(body)).or_default();
        if conversation.requests.is_empty() {
            conversation.tools = (body["tools"].as_array().into_iter().flatten())
                .map(|tool| tool["name"].as_str().unwrap().to_owned())
                .collect();
        }
        let messages = body["messages"].as_array().unwrap();
        let added = (messages[conversation.seen..].iter())
            .filter(|message| message["role"] != "assistant")
            .flat_map(|message| match &message["content"] {
                Value::String(text) => vec![json!({"type": "text", "text": text})],
                blocks => blocks.as_array().cloned().unwrap_or_default(),
            })
            .collect();
        conversation.seen = messages.len();
        conversation.requests.push(added);
    }
    let ws = case.dirs.workspace.display().to_string();
    // Normalize the workspace path here, once, for every comparison.
    for conversation in conversations.values_mut() {
        for block in conversation.requests.iter_mut().flatten() {
            for member in ["text", "content"] {
                if let Some(text) = block[member].as_str() {
                    block[member] = json!(text.replace(&ws, "{ws}"));
                }
            }
        }
    }
    Replayed {
        recorded,
        records: ran.records,
        conversations,
        requests,
        stderr: ran.stderr,
        after,
    }
}

/// The text of a result's content: a string, or its text blocks.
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
    /// The recorded conversations' observers: each one's name, tools, digests and tool results.
    fn expected_observers(&self) -> BTreeMap<String, &Value> {
        (self.recorded["expect"]["conversations"]
            .as_array()
            .unwrap()
            .iter())
        .map(|c| (c["conversation"].as_str().unwrap().to_owned(), c))
        .filter(|(key, _)| key.starts_with("observer"))
        .collect()
    }

    fn observers(&self) -> Vec<&String> {
        (self.conversations.keys())
            .filter(|key| key.starts_with("observer"))
            .collect()
    }

    /// The digests of observer `key`, one for each request that carries one, as compared.
    fn digests(&self, key: &str) -> Vec<String> {
        (self.conversations[key].requests.iter().flatten())
            .filter_map(|block| block["text"].as_str())
            .filter(|text| text.starts_with(HEAD))
            .map(|text| digest(text, "{ws}"))
            .collect()
    }

    /// The results of the calls of conversation `key`, in order: each call's ID, its text and
    /// whether it failed.
    fn results(&self, key: &str) -> Vec<(String, String, bool)> {
        let Some(conversation) = self.conversations.get(key) else {
            return Vec::new();
        };
        (conversation.requests.iter().flatten())
            .filter(|block| block["type"] == "tool_result")
            .map(|block| {
                let id = block["tool_use_id"].as_str().unwrap().to_owned();
                let text = normal(&text_of(&block["content"]), "{ws}");
                (id, text, block["is_error"] == true)
            })
            .collect()
    }

    /// The recorded results of the calls of conversation `key`.
    fn recorded_results(&self, key: &str) -> Vec<(String, String, bool)> {
        (self.recorded["expect"]["conversations"]
            .as_array()
            .unwrap()
            .iter())
        .filter(|c| c["conversation"] == key)
        .flat_map(|c| c["requests"].as_array().unwrap())
        .flat_map(|request| request.as_array().unwrap())
        .filter_map(|block| {
            let id = block["toolResult"].as_str()?.to_owned();
            let text = normal(&expanded(block["content"].as_str().unwrap()), "{ws}");
            Some((id, text, block["isError"] == true))
        })
        .collect()
    }

    /// The result of call `id` of conversation `key`.
    fn result(&self, key: &str, id: &str) -> (String, bool) {
        let found = self.results(key).into_iter().find(|(call, ..)| call == id);
        let (_, text, failed) = found.unwrap_or_else(|| panic!("no result of {id} in {key}"));
        (text, failed)
    }

    /// The same observers, each with the recorded digests, in the recorded number of requests.
    fn check_digests(&self, name: &str) {
        let expected = self.expected_observers();
        assert_eq!(
            self.observers(),
            expected.keys().collect::<Vec<_>>(),
            "{name}: {:?}",
            self.conversations.keys()
        );
        for (key, conversation) in &expected {
            let recorded: Vec<String> = (conversation["requests"].as_array().unwrap().iter())
                .flat_map(|request| request.as_array().unwrap())
                .filter_map(Value::as_str)
                .filter(|text| text.starts_with("{deliveryHeader:"))
                .map(|text| digest(&expanded(text), "{ws}"))
                // Ryuzi's instruction file and folder (ADR 0004, ADR 0005).
                .map(|text| {
                    text.replace("CLAUDE.md", "AGENTS.md")
                        .replace(".claude", ".ryuzi")
                })
                .collect();
            assert_eq!(self.digests(key), recorded, "{name} {key}");
        }
        assert_eq!(
            json!(self.requests),
            self.recorded["expect"]["providerRequests"],
            "{name}: {:?}",
            self.conversations.keys()
        );
    }

    /// Each observer is offered the recorded tools that Ryuzi has, ObserverReport last.
    fn check_tools(&self, name: &str) {
        for (key, conversation) in self.expected_observers() {
            let recorded: Vec<&str> = (conversation["tools"].as_array().unwrap().iter())
                .filter_map(Value::as_str)
                // The comparator's placeholder of its deferred tools.
                .filter(|tool| *tool != "DeferredToolPlaceholder")
                .collect();
            assert_eq!(self.conversations[&key].tools, recorded, "{name} {key}");
        }
    }

    /// The `<agent-message>` elements the conversation `key` was sent, and the words around the
    /// first.
    fn reports(&self, key: &str) -> Vec<(String, String)> {
        let element = Regex::new("(?s)<agent-message from=.*?</agent-message>").unwrap();
        (self.conversations.get(key).into_iter())
            .flat_map(|conversation| conversation.requests.iter().flatten())
            .filter_map(|block| block["text"].as_str())
            .filter(|text| !text.starts_with(HEAD))
            .filter_map(|text| {
                let found = element.find(text)?;
                Some((normal(found.as_str(), "{ws}"), text.to_owned()))
            })
            .collect()
    }

    fn recorded_reports(&self, key: &str) -> Vec<String> {
        let element = Regex::new("(?s)<agent-message from=.*?</agent-message>").unwrap();
        (self.recorded["expect"]["conversations"]
            .as_array()
            .unwrap()
            .iter())
        .filter(|c| c["conversation"] == key)
        .flat_map(|c| c["requests"].as_array().unwrap())
        .flat_map(|request| request.as_array().unwrap())
        .filter_map(Value::as_str)
        .filter(|text| !text.starts_with("{deliveryHeader:"))
        .filter_map(|text| element.find(text).map(|m| normal(m.as_str(), "{ws}")))
        .collect()
    }
}

/// The observer's replies come in the order of the recording's: its first delivery while the
/// worker's second reply is held, and its second, of the worker's end, before the run's last
/// reply.
const AFTER_FIRST_DELIVERY: Hold = hold("BODY_WORKER", 1, &[DIRECT], 1);
const AFTER_SECOND_DELIVERY: Hold = hold("main", 1, &[DIRECT, "OBS_ONE"], 1);

/// AC1 and AC2: without the switch nothing is observed; with it the worker's observer gets a
/// digest of each request's additions, and observerMessage after the closing words.
#[test]
fn an_observer_gets_a_digest_after_each_of_its_workers_turns() {
    let control = replay("control", &[]);
    assert_eq!(control.observers(), Vec::<&String>::new());
    assert_eq!(
        json!(control.requests),
        control.recorded["expect"]["providerRequests"]
    );
    for (name, holds) in [
        ("one", vec![AFTER_FIRST_DELIVERY, AFTER_SECOND_DELIVERY]),
        (
            "one-bg",
            vec![
                AFTER_FIRST_DELIVERY,
                hold("BODY_WORKER", 1, AFTER_AGENT_CALL, 1),
                hold("main", 2, &[DIRECT, "OBS_ONE"], 1),
            ],
        ),
        ("message", vec![]),
    ] {
        let replayed = replay(name, &holds);
        replayed.check_digests(name);
        replayed.check_tools(name);
        // Observers are no sub-agent of the run's statistics.
        let spawned = |result: &Value| result["subagent_stats"]["spawned"].clone();
        let result = (replayed.records.iter())
            .find(|record| record["type"] == "result")
            .unwrap();
        assert_eq!(
            spawned(result),
            replayed.recorded["expect"]["results"][0]["subagentsSpawned"],
            "{name}"
        );
    }
}

/// AC1: the framing and the words around a digest carry their facts.
#[test]
fn the_words_an_observer_is_sent_carry_their_facts() {
    let replayed = replay("one", &[AFTER_FIRST_DELIVERY]);
    let key = replayed.observers()[0].clone();
    let texts: Vec<&str> = (replayed.conversations[&key].requests.iter().flatten())
        .filter_map(|block| block["text"].as_str())
        .collect();
    let framing = (texts.iter()).find(|t| t.starts_with(DIRECT)).unwrap();
    // Facts: whom it watches, the digest's tags, that a digest is data, that only the nonce's
    // tags are the digest's, that it takes no part, when to report and with what, to whom, and
    // that silence is usual.
    for fact in [
        "\"worker\"",
        "<worker-activity>",
        "data",
        "nonce",
        "not yours",
        "ObserverReport",
        "say nothing",
    ] {
        assert!(framing.contains(fact), "{fact}: {framing}");
    }
    let target = Regex::new(r#"delivers to "a[0-9a-f]{16}""#).unwrap();
    assert!(target.is_match(framing), "{framing}");
    let digest = (texts.iter()).find(|t| t.starts_with(HEAD)).unwrap();
    let (first, closing) = (
        digest.lines().next().unwrap(),
        &digest[digest.find(TAIL).unwrap()..],
    );
    // Facts: the nonce of this delivery, and that other tag-like text is content.
    let nonce = Regex::new(r#"<worker-activity nonce="([^"]+)">"#).unwrap();
    let nonce = &nonce.captures(digest).unwrap()[1];
    assert!(first.contains(&format!("nonce=\"{nonce}\"")), "{first}");
    assert!(first.contains("content"), "{first}");
    // Facts: read only, data and no instruction, when to report, and silence.
    for fact in [
        "reading only",
        "data",
        "mistake",
        "constraint",
        "ObserverReport",
    ] {
        assert!(closing.contains(fact), "{fact}: {closing}");
    }
    assert!(closing.ends_with("without an answer."), "{closing}");
}

/// AC1: the first four of five observers start, an unknown type and web-fetch are skipped, a
/// built-in type and a --agents definition observe, and no observer starts where it could not be
/// launched.
#[test]
fn the_observers_an_agent_declares_start_as_far_as_they_can() {
    for name in [
        "five",
        "missing",
        "webfetch",
        "builtin",
        "narrow",
        "denied",
        "lead-noagent",
        "nobg",
        "flag",
    ] {
        let holds = match name {
            "flag" => vec![hold("BODY_FLAGGED", 1, &[DIRECT], 1), AFTER_SECOND_DELIVERY],
            _ => vec![],
        };
        let replayed = replay(name, &holds);
        replayed.check_digests(name);
        replayed.check_tools(name);
    }
}

/// AC2: tags and cuts: no tool results where observeToolResults is false, what reads as a tag made
/// inert, long texts cut, the oldest items left out over the cap, and what a Read loaded.
#[test]
fn a_digest_holds_what_the_recording_holds() {
    for (name, holds) in [
        (
            "quiet",
            vec![hold("BODY_QUIETLY", 1, &[DIRECT], 1), AFTER_SECOND_DELIVERY],
        ),
        ("escape", vec![AFTER_FIRST_DELIVERY, AFTER_SECOND_DELIVERY]),
        ("long", vec![AFTER_FIRST_DELIVERY, AFTER_SECOND_DELIVERY]),
        ("cap", vec![AFTER_FIRST_DELIVERY, AFTER_SECOND_DELIVERY]),
        ("cap-text", vec![]),
        (
            "guidance",
            vec![AFTER_FIRST_DELIVERY, AFTER_SECOND_DELIVERY],
        ),
    ] {
        replay(name, &holds).check_digests(name);
    }
}

/// The replies that end an observed conversation of `name` wait for its observer's first
/// delivery, innermost first: else a slow start puts the end into that delivery too. Each
/// observer answers it once the run waits after its last Turn: in the recording no second
/// delivery was out by then.
fn first_deliveries(name: &str) -> Vec<Hold> {
    match name {
        "nested" => vec![
            hold("CHILD_TWO", 1, &[INHERITED, "CHILD_TWO: delegate."], 1),
            hold("CHILD_ONE", 1, &[INHERITED, "CHILD_ONE: delegate."], 1),
            hold("BODY_PARENT", 1, &[DIRECT], 1),
            held("OBS_WATCHER", 0, Until::Waits),
            held("OBS_WATCHER", 1, Until::Waits),
            held("OBS_WATCHER", 2, Until::Waits),
        ],
        "off-parent" => vec![
            hold("BODY_PARENT_OFF", 1, &[DIRECT], 1),
            held("OBS_WATCHER", 0, Until::Waits),
        ],
        "off-observer" => vec![
            hold("BODY_PARENT_SHY", 1, &[DIRECT], 1),
            held("OBS_SHY", 0, Until::Waits),
        ],
        _ => vec![],
    }
}

/// AC2: inherited observation stops at depth two, observeSubagents false on either definition
/// stops it, and an observer's own observer is not started.
#[test]
fn inherited_observation_stops_where_the_recording_stops_it() {
    for name in ["nested", "off-parent", "off-observer", "chain"] {
        replay(name, &first_deliveries(name)).check_digests(name);
    }
}

/// AC2: once the last Turn has ended and nothing but observers runs, print mode waits for what an
/// observer is answering, and what waited behind its first digest is not sent.
#[test]
fn the_run_ends_without_the_digest_behind_an_observers_first() {
    let name = "slow-observer";
    let holds = [AFTER_FIRST_DELIVERY, held("OBS_WATCHER", 0, Until::Waits)];
    let replayed = replay(name, &holds);
    replayed.check_digests(name);
    assert_eq!(replayed.records.last().unwrap()["result"], "MAIN_DONE");
}

/// An observer that never answers holds the end of the run for five seconds (chunk-jweyq8hm.js,
/// `hc`, `vD` and `bD`; read from source, not measured). A wait ceiling below that leaves it the
/// five seconds (`vD` keeps the deadline it set), and one that has passed by then has the warning
/// name the observer as a running sub-agent (`Nv`).
#[test]
fn an_observer_that_never_answers_is_stopped() {
    let name = "slow-observer";
    let holds = [
        AFTER_FIRST_DELIVERY,
        held("OBS_WATCHER", 0, Until::Waits),
        held("OBS_WATCHER", 0, Until::Never),
    ];
    let replayed = replay(name, &holds);
    replayed.check_digests(name);
    // The log is read some time after the wait began.
    let bound = Duration::from_secs(3)..Duration::from_secs(30);
    assert!(bound.contains(&replayed.after), "{:?}", replayed.after);

    for (ms, shown) in [("1000", "1s"), ("5000", "5s")] {
        let ceiling = [("RYUZI_PRINT_BG_WAIT_CEILING_MS", ms)];
        let replayed = replay_with(name, &holds, &ceiling);
        assert_eq!(
            replayed.stderr,
            format!(
                "Background tasks still running {shown} after the last turn (subagent \
                 \"watcher@worker\"); stopping them. Set RYUZI_PRINT_BG_WAIT_CEILING_MS=0 to wait \
                 indefinitely.\n"
            )
        );
        assert!(bound.contains(&replayed.after), "{:?}", replayed.after);
        replayed.check_digests(name);
    }
}

/// The recorded call results of conversation `key`, their run-dependent parts normalized, are
/// what Ryuzi answers.
fn check_results(replayed: &Replayed, name: &str, key: &str, calls: &[&str]) {
    for call in calls {
        let recorded = replayed.recorded_results(key);
        let (_, text, failed) = (recorded.iter())
            .find(|(id, ..)| id == call)
            .unwrap_or_else(|| panic!("{name}: no recorded result of {call}"));
        assert_eq!(
            replayed.result(key, call),
            (text.clone(), *failed),
            "{name} {call}"
        );
    }
}

/// The observer key of `replayed` that starts with `prefix`.
fn observer(replayed: &Replayed, prefix: &str) -> String {
    let found = replayed
        .observers()
        .into_iter()
        .find(|k| k.starts_with(prefix));
    found
        .unwrap_or_else(|| panic!("no observer {prefix}: {:?}", replayed.conversations.keys()))
        .clone()
}

/// The words around a report: its sender, that it came during work when `during`, that it takes
/// no answer, approves nothing and never changes permissions or instruction files.
fn check_advice(text: &str, during: bool) {
    for fact in [
        "observer:watcher",
        "no reply",
        "did not write it",
        "no approval",
        "permission settings",
        "AGENTS.md",
    ] {
        assert!(text.contains(fact), "{fact}: {text}");
    }
    let during_work = text.to_lowercase().contains("while you worked");
    assert_eq!(during_work, during, "{text}");
}

/// AC3: a report reaches the running worker at its next tool round, the main conversation at its
/// next tool round or as a Turn of its own, and a sub-agent that inherited the observer reports
/// to the parent with the worker's name; a report to an ended worker and a refused call answer
/// with the recorded words.
#[test]
fn a_report_reaches_the_recorded_recipient() {
    // A reply is held until the report is queued, and the last one until the observer's second
    // delivery is out, so that the observed's end is a delivery of its own, as recorded.
    let reported: &[&str] = &[DIRECT, "Report queued"];
    let second: &[&str] = &[DIRECT, "OBS_ONE"];
    let name = "report";
    let replayed = replay(
        name,
        &[
            hold("BODY_WORKER", 1, reported, 1),
            hold("BODY_WORKER", 2, second, 1),
            hold("main", 1, &[DIRECT, "OBS_TWO"], 1),
        ],
    );
    replayed.check_digests(name);
    let key = observer(&replayed, "observer OBS_WATCHER of worker");
    check_results(&replayed, name, &key, &["toolu_ob_report"]);
    let reports = replayed.reports("BODY_WORKER");
    assert_eq!(
        reports
            .iter()
            .map(|(element, _)| element.clone())
            .collect::<Vec<_>>(),
        replayed.recorded_reports("BODY_WORKER")
    );
    check_advice(&reports[0].1, true);
    // The observer is not told of its own report.
    assert!(
        replayed
            .digests(&key)
            .iter()
            .all(|d| !d.contains("REPORT_MARKER")),
        "{:?}",
        replayed.digests(&key)
    );

    let name = "report-late";
    let replayed = replay(name, &[hold("OBS_WATCHER", 0, AFTER_AGENT_CALL, 1)]);
    replayed.check_digests(name);
    let key = observer(&replayed, "observer OBS_WATCHER of worker");
    check_results(&replayed, name, &key, &["toolu_ob_report"]);
    assert_eq!(replayed.reports("main"), []);

    let name = "report-bad";
    let replayed = replay(
        name,
        &[
            hold("BODY_WORKER", 1, &[DIRECT, "toolu_ob_agent"], 1),
            AFTER_SECOND_DELIVERY,
        ],
    );
    replayed.check_digests(name);
    let key = observer(&replayed, "observer OBS_WATCHER of worker");
    check_results(&replayed, name, &key, &["toolu_ob_empty", "toolu_ob_extra"]);
    for (call, tool) in [
        ("toolu_ob_send", "SendMessage"),
        ("toolu_ob_agent", "Agent"),
    ] {
        let (text, failed) = replayed.result(&key, call);
        // The comparator's first sentences; its guidance after them is its own.
        let first = format!(
            "<tool_use_error>Error: No such tool available: {tool}. {tool} is not among the tools \
             available here."
        );
        assert!(failed && text.starts_with(&first), "{call}: {text}");
    }

    let name = "fanout-report";
    let replayed = replay(
        name,
        &[
            hold("CHILD_ONE", 1, &[INHERITED, "Report queued"], 1),
            hold("CHILD_ONE", 2, &[INHERITED, "OBS_CHILD"], 1),
            hold("BODY_PARENT", 1, &[DIRECT], 1),
            hold("main", 1, &[INHERITED, "OBS_CHILD2"], 1),
            held("paired with the agent", 0, Until::Waits),
        ],
    );
    replayed.check_digests(name);
    let key = observer(&replayed, "observer OBS_WATCHER of general-purpose");
    check_results(&replayed, name, &key, &["toolu_ob_report"]);
    let reports = replayed.reports("BODY_PARENT");
    assert_eq!(
        reports
            .iter()
            .map(|(element, _)| element.clone())
            .collect::<Vec<_>>(),
        replayed.recorded_reports("BODY_PARENT")
    );
    // The parent's own observer is told of it, as of any message the parent got.
    let parent = observer(&replayed, "observer OBS_WATCHER of parent");
    let told = replayed.digests(&parent).join("\n");
    assert!(told.contains("source=\"observer\">"), "{told}");

    let name = "agent-report";
    let replayed = replay(
        name,
        &[
            hold("main", 1, reported, 1),
            hold("main", 2, second, 1),
            // Its second delivery still runs as the last Turn ends: the third follows it.
            held("OBS_WATCHER", 2, Until::Waits),
        ],
    );
    let key = observer(&replayed, "observer OBS_WATCHER of lead");
    check_results(&replayed, name, &key, &["toolu_ob_report"]);
    let reports = replayed.reports("main");
    assert_eq!(
        reports
            .iter()
            .map(|(element, _)| element.clone())
            .collect::<Vec<_>>(),
        replayed.recorded_reports("main")
    );
    check_advice(&reports[0].1, true);
    replayed.check_digests(name);
}

/// AC3 and AC4: a report that comes after the Turn starts a Turn of its own, whose result names
/// its origin, and the observer that sent it is not told of that Turn. A sub-agent of the observed
/// main conversation inherits its observer, which reports to the main conversation.
#[test]
fn a_report_after_the_turn_starts_a_turn_of_its_own() {
    let name = "agent-report-late";
    let replayed = replay(name, &[]);
    let reports = replayed.reports("main");
    assert_eq!(
        reports
            .iter()
            .map(|(element, _)| element.clone())
            .collect::<Vec<_>>(),
        replayed.recorded_reports("main")
    );
    check_advice(&reports[0].1, false);
    replayed.check_digests(name);
    let results: Vec<&Value> = (replayed.records.iter())
        .filter(|record| record["type"] == "result")
        .collect();
    let recorded = replayed.recorded["expect"]["results"].as_array().unwrap();
    assert_eq!(results.len(), recorded.len());
    for (result, recorded) in results.iter().zip(recorded) {
        assert_eq!(result["result"], recorded["result"]);
        let origin = |value: &Value| {
            normal(
                &value.get("origin").cloned().unwrap_or_default().to_string(),
                "{ws}",
            )
        };
        assert_eq!(origin(result), origin(recorded));
    }

    let name = "lead-child";
    // The report's Turn is held until the observed Turn before it went out on its own.
    let replayed = replay(
        name,
        &[
            hold("of the worker", 0, AFTER_AGENT_CALL, 1),
            hold("main", 1, &[INHERITED, "Report queued"], 1),
            hold("main", 1, &[DIRECT], 1),
            hold("main", 2, &[DIRECT, "OBS_LEAD"], 1),
            // Its second delivery still runs as the last Turn ends: the third follows it.
            held("paired with the agent", 1, Until::Waits),
        ],
    );
    let key = observer(&replayed, "observer OBS_WATCHER of general-purpose");
    check_results(&replayed, name, &key, &["toolu_ob_report"]);
    let reports = replayed.reports("main");
    assert_eq!(
        reports
            .iter()
            .map(|(element, _)| element.clone())
            .collect::<Vec<_>>(),
        replayed.recorded_reports("main")
    );
    replayed.check_digests(name);
}

/// AC3: SendMessage reaches no observer, ListAgents lists a running one, and no other
/// conversation is offered ObserverReport.
#[test]
fn an_observer_takes_no_message() {
    let name = "send";
    let replayed = replay(name, &[hold("OBS_WATCHER", 0, &["toolu_la"], 1)]);
    let (listed, _) = replayed.result("main", "toolu_la");
    let row = "  {agentId}  ·  watcher  ·  running  ·  started {age} ago";
    assert!(
        listed.ends_with(&format!("Subagents (1):\n{row}")),
        "{listed}"
    );
    let (answer, _) = replayed.result("main", "toolu_sm2");
    assert!(
        answer.contains("No agent named 'watcher' is reachable."),
        "{answer}"
    );

    // By its ID, while it runs and once it has ended.
    let by_id = [
        (
            "send-id",
            vec![hold("OBS_WATCHER", 0, &["toolu_sm", "success"], 1)],
        ),
        ("send-id-ended", vec![]),
    ];
    for (name, holds) in by_id {
        let replayed = replay(name, &holds);
        check_results(&replayed, name, "main", &["toolu_sm"]);
    }

    let name = "unoffered";
    let replayed = replay(name, &[]);
    check_results(&replayed, name, "main", &["toolu_main_report"]);
    let (found, _) = replayed.result("main", "toolu_ts");
    assert_eq!(found, "No matching deferred tools found");
}

/// AC4: the turns of the main conversation run as an agent with an observer are observed as a
/// sub-agent's are, its background sub-agent and each of two prompts included. The end of the
/// last Turn is not sent to an observer whose earlier delivery has ended.
#[test]
fn the_main_conversations_turns_are_observed() {
    for (name, holds) in [
        ("agent", vec![hold("main", 1, &[DIRECT], 1)]),
        (
            "lead-bg",
            vec![
                hold("main", 1, &[DIRECT], 1),
                hold("CHILD_ONE", 0, &[DIRECT, "LAUNCHED"], 1),
                held("main", 2, Until::Answered(&[DIRECT, "LAUNCHED"])),
            ],
        ),
        ("lead-two", vec![hold("main", 1, &[DIRECT], 1)]),
    ] {
        let replayed = replay(name, &holds);
        replayed.check_digests(name);
        replayed.check_tools(name);
    }
}

/// A case that is not recorded: the main conversation runs as `lead`, watched by the observers
/// `observer` names, and is answered by `replies`, each with the route it answers, the gate that
/// holds it, if any, and its script.
fn led(observer: &str, replies: &[(&str, &str, String)]) -> Case {
    let dirs = FreshDirs::new();
    let agents = dirs.workspace.join(".ryuzi/agents");
    fs::create_dir_all(&agents).unwrap();
    let files = recording()["files"]["agents"].clone();
    let file = |name: &str| files[format!(".claude/agents/{name}.md")].as_str().unwrap();
    let lead = file("lead").replace("observer: watcher", &format!("observer: {observer}"));
    let second = file("watcher").replace("watcher", "second");
    let second = second.replace("OBS_WATCHER", "OBS_SECOND");
    for (name, text) in [
        ("lead", lead.as_str()),
        ("watcher", file("watcher")),
        ("second", &second),
    ] {
        fs::write(agents.join(format!("{name}.md")), text).unwrap();
    }
    fs::write(dirs.workspace.join("note.txt"), "NOTE\n").unwrap();
    let queue: Vec<String> = (replies.iter())
        .map(|(route, gate, script)| {
            let mut lines = rules(route, true);
            if !gate.is_empty() {
                lines.push(format!("@hold {}", Case::gate(&dirs, gate).display()));
            }
            // A script of directives alone goes on with the rules.
            let gap = if script.starts_with('@') {
                "\n"
            } else {
                "\n\n"
            };
            format!("{}{gap}{script}", lines.join("\n"))
        })
        .collect();
    Case::new(dirs, &queue)
}

/// The arguments of a run of [`led`], a prompt or an input format aside.
const LED: [&str; 8] = [
    "-p",
    "--agent",
    "lead",
    "--output-format",
    "stream-json",
    "--verbose",
    "--model",
    MODEL,
];

fn observed(command: &mut Command) {
    command.env("RYUZI_EXPERIMENTAL_OBSERVER_AGENTS", "1");
}

/// While stdin is open the run goes on after a Turn, so an idle observer is sent the Turn's end
/// (observer-review-print.json, print-two).
#[test]
fn the_end_of_a_turn_is_sent_while_stdin_is_open() {
    let read = json!({"file_path": "note.txt"}).to_string();
    let read = tool_use_script("msg_1", "toolu_1", "Read", &read);
    let case = led(
        "watcher",
        &[
            ("main", "", read),
            ("main", "main", text_script("msg_2", "LEAD_DONE")),
            ("OBS_WATCHER", "", text_script("msg_3", "OBS_ONE")),
        ],
    );
    let argv = [&LED[..], &["--input-format", "stream-json"]].concat();
    let prompt = json!({"type": "user", "message": {"role": "user", "content": "Read it."}});
    let mut running = case.run_with(&argv, &format!("{prompt}\n"), false, None, observed);
    let first = Until::Answered(&[DIRECT]);
    case.until("the first digest", |case| first.happened(case));
    case.open("main");
    case.until("the digest of the Turn's end", |case| {
        case.requests(&[DIRECT, "OBS_ONE", "LEAD_DONE"]).len() == 1
    });
    running.end_input();
    let ran = running.finish();
    assert_eq!((ran.stderr.as_str(), ran.code), ("", Some(0)));
}

/// An observer whose type has a hook is not started as long as Ryuzi runs no hook of a definition,
/// as a call of such a type is refused (ruling 05). Nobody calls an observer, so the launch says
/// it, once, in the words of that refusal; the other observers and the Turn go on.
#[test]
fn an_observer_whose_type_has_a_hook_is_not_started_and_the_launch_says_so() {
    let hook = json!({"PostToolUse": [{"hooks": [{"type": "command", "command": "exit 0"}]}]});
    let types = json!({"hooked": {"description": "D", "prompt": "OBS_HOOKED: watch.",
        "hooks": hook}});
    let types = types.to_string();
    let said = "Agent type 'hooked' was not started: its definition sets hooks, which is not \
                supported yet for a sub-agent. Take hooks out of the definition in --agents to \
                run this type.\n";
    for on in [true, false] {
        let mut replies = vec![("main", "", text_script("msg_1", "LEAD_DONE"))];
        if on {
            replies.push(("OBS_WATCHER", "", text_script("msg_2", "OBS_ONE")));
        }
        let case = led("hooked, watcher", &replies);
        let argv = [&LED[..], &["--agents", &types, "Say done."]].concat();
        let switch = |command: &mut Command| {
            if on {
                observed(command);
            }
        };
        let ran = case.run_with(&argv, "", true, None, switch).finish();
        let stderr = ran.stderr.replace("\r\n", "\n");
        assert_eq!(
            (stderr.as_str(), ran.code),
            (if on { said } else { "" }, Some(0))
        );
        assert!(case.requests(&["OBS_HOOKED"]).is_empty());
        assert_eq!(case.requests(&["OBS_WATCHER"]).len(), usize::from(on));
    }
}

/// An observer runs in the mode of the conversation it watches, whatever its type names: one that
/// names acceptEdits writes nothing while the Session asks, and one that names plan writes where
/// the Session accepts edits. The engine starts each delivery with that conversation's mode, over
/// which a type's does not count (chunk-6mffxqnw.js, `spawnFirstRun`; chunk-r8434nwf.js, `W_`;
/// chunk-4zpg8dzx.js, `es`; read from source, not measured).
#[test]
fn an_observer_runs_in_the_sessions_mode_whatever_its_type_names() {
    for (session, named, writes) in [
        ("default", "acceptEdits", false),
        ("default", "bypassPermissions", false),
        ("acceptEdits", "plan", true),
        ("plan", "acceptEdits", false),
    ] {
        let write = json!({"file_path": "observed.txt", "content": "TEXT\n"}).to_string();
        let case = led(
            "moded",
            &[
                ("main", "", text_script("msg_1", "LEAD_DONE")),
                (
                    "OBS_MODED",
                    "",
                    tool_use_script("msg_2", "toolu_w", "Write", &write),
                ),
                ("OBS_MODED", "", text_script("msg_3", "OBS_ONE")),
            ],
        );
        let types = json!({"moded": {"description": "D", "prompt": "OBS_MODED: watch.",
            "tools": ["Write"], "permissionMode": named}});
        let types = types.to_string();
        let more = [
            "--permission-mode",
            session,
            "--agents",
            &types,
            "Say done.",
        ];
        let argv = [&LED[..], &more].concat();
        let ran = case.run_with(&argv, "", true, None, observed).finish();
        let what = format!("{named} in {session}");
        assert_eq!((ran.stderr.as_str(), ran.code), ("", Some(0)), "{what}");
        let answered = case.requests(&["OBS_MODED", "toolu_w", "tool_result"]);
        assert_eq!(answered.len(), 1, "{what}");
        assert_eq!(
            case.dirs.workspace.join("observed.txt").exists(),
            writes,
            "{what}"
        );
    }
}

/// While another observer is at work the run goes on, so an idle one is sent the end of the last
/// Turn too (chunk-1rt1r4f8.js, `Ae`: each observer has a loop of its own; not measured).
#[test]
fn the_end_of_the_last_turn_is_sent_while_another_observer_works() {
    let read = json!({"file_path": "note.txt"}).to_string();
    let read = tool_use_script("msg_1", "toolu_1", "Read", &read);
    let case = led(
        "watcher, second",
        &[
            ("main", "", read),
            ("main", "main", text_script("msg_2", "LEAD_DONE")),
            ("OBS_WATCHER", "", text_script("msg_3", "OBS_ONE")),
            ("OBS_SECOND", "second", text_script("msg_4", "OBS_OTHER")),
        ],
    );
    let argv = [&LED[..], &["Read it."]].concat();
    let running = case.run_with(&argv, "", true, None, observed);
    let first = Until::Answered(&["OBS_WATCHER", DIRECT]);
    case.until("the first digest", |case| first.happened(case));
    case.until("the other's first digest", |case| {
        case.requests(&["OBS_SECOND", DIRECT]).len() == 1
    });
    case.open("main");
    case.until("the run's wait", |case| Until::Waits.happened(case));
    let waits = Instant::now();
    while case
        .requests(&["OBS_WATCHER", "OBS_ONE", "LEAD_DONE"])
        .is_empty()
    {
        let waited = waits.elapsed();
        assert!(waited < Duration::from_secs(15), "the last digest was kept");
        std::thread::sleep(Duration::from_millis(20));
    }
    case.open("second");
    let ran = running.finish();
    assert_eq!((ran.stderr.as_str(), ran.code), ("", Some(0)));
}

/// The five seconds an observer at work gets run on through the Turn a report starts
/// (chunk-jweyq8hm.js, `windDownDeadline`: only other work or an open stdin clears it; not
/// measured).
#[test]
fn the_turn_of_a_report_gives_an_observer_no_more_time() {
    let report = json!({"report": "REPORT_MARKER_28"}).to_string();
    let report = tool_use_script("msg_3", "toolu_1", "ObserverReport", &report);
    let case = led(
        "watcher",
        &[
            ("main", "", text_script("msg_1", "LEAD_DONE")),
            ("main", "main", text_script("msg_2", "LEAD_MORE")),
            ("OBS_WATCHER", "report", report),
            ("OBS_WATCHER", "never", text_script("msg_4", "OBS_ONE")),
        ],
    );
    let argv = [&LED[..], &["Say done."]].concat();
    let running = case.run_with(&argv, "", true, None, observed);
    case.until("the run's wait", |case| Until::Waits.happened(case));
    case.open("report");
    case.until("the report's Turn", |case| {
        case.requests(&["BODY_LEAD", "REPORT_MARKER_28"]).len() == 1
    });
    std::thread::sleep(Duration::from_millis(5_500));
    case.open("main");
    let ended = Instant::now();
    let ran = running.finish();
    let after = ended.elapsed();
    assert!(after < Duration::from_secs(4), "{after:?}");
    assert_eq!((ran.stderr.as_str(), ran.code), ("", Some(0)));
    assert_eq!(ran.records.last().unwrap()["result"], "LEAD_MORE");
}

/// A pending wake-up holds the run, but gives an observer at work no more time than its five
/// seconds: it is stopped then without a word, also under a wait ceiling that comes later, and the
/// run ends with the wake-up's Turn (chunk-jweyq8hm.js `vD` and `bD`: the same deadline as a moved
/// call's; not recorded).
#[test]
fn a_pending_wake_up_gives_an_observer_no_more_time() {
    let pace = json!({"delaySeconds": 60, "reason": "Watching.", "prompt": "check the build"});
    let pace = tool_use_script("msg_1", "toolu_1", "ScheduleWakeup", &pace.to_string());
    let case = led(
        "watcher",
        &[
            ("main", "", pace),
            ("main", "", text_script("msg_2", "LEAD_DONE")),
            ("main", "", text_script("msg_3", "LEAD_WOKEN")),
            ("OBS_WATCHER", "never", text_script("msg_4", "OBS_ONE")),
        ],
    );
    let clock = case.dirs.harness().join("clock");
    let argv = [&LED[..], &["Say done."]].concat();
    let running = case.run_with(&argv, "", true, None, |command| {
        observed(command);
        command.env("RYUZI_PRINT_BG_WAIT_CEILING_MS", "6000");
        command.env("RYUZI_TEST_CLOCK", &clock);
    });
    case.until("the run's wait", |case| Until::Waits.happened(case));
    assert_eq!(case.requests(&["OBS_WATCHER", DIRECT]).len(), 1);
    // Past the observer's five seconds and the ceiling. A minute's wait ends with a minute of
    // the clock.
    std::thread::sleep(Duration::from_secs(7));
    fs::write(&clock, "120").unwrap();
    case.until("the wake-up's Turn", |case| {
        case.requests(&["BODY_LEAD", "check the build", "LEAD_DONE"])
            .len()
            == 1
    });
    let woken = Instant::now();
    let ran = running.finish();
    let after = woken.elapsed();
    assert!(after < Duration::from_secs(4), "{after:?}");
    assert_eq!((ran.stderr.as_str(), ran.code), ("", Some(0)));
    assert_eq!(ran.records.last().unwrap()["result"], "LEAD_WOKEN");
}

/// The case `name` of the review's recording.
fn reviewed(name: &str) -> Value {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/observer-review-print.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["case"] == name);
    case.unwrap_or_else(|| panic!("no recorded case {name}"))
        .clone()
}

/// The texts of the last message of each request that holds `marks`.
fn sent_with(case: &Case, marks: &[&str]) -> Vec<Vec<String>> {
    let log = case.log();
    (case.requests(marks).iter())
        .map(|seq| {
            let holds = |r: &&Value| r["type"] == "request" && r["seq"] == *seq;
            let body = log.iter().find(holds).unwrap()["bodyUtf8"].as_str();
            let body: Value = serde_json::from_str(body.unwrap()).unwrap();
            match &body["messages"].as_array().unwrap().last().unwrap()["content"] {
                Value::String(text) => vec![text.clone()],
                blocks => (blocks.as_array().unwrap().iter())
                    .filter_map(|block| block["text"].as_str().map(str::to_owned))
                    .collect(),
            }
        })
        .collect()
}

/// The input lines of `prompts`.
fn prompts(prompts: &[&str]) -> String {
    let line = |prompt: &&str| {
        let message = json!({"role": "user", "content": prompt});
        format!("{}\n", json!({"type": "user", "message": message}))
    };
    prompts.iter().map(line).collect()
}

/// Reports that wait together start one Turn, as one text that names the first one's observer
/// and holds an element of each, and neither observer is sent anything of that Turn, so nothing
/// follows it however long the input stays open (observer-review-print.json, print-two).
#[test]
fn reports_that_wait_together_start_one_turn() {
    let recorded = reviewed("print-two");
    let report = |route: &str, n: usize| {
        let call = &recorded["routes"][route][n]["queuedToolUse"];
        let (id, name) = (call["id"].as_str().unwrap(), call["name"].as_str().unwrap());
        tool_use_script("msg_r", id, name, &call["input"].to_string())
    };
    let done = |id: &str| text_script(id, "OBS_DONE");
    let case = led(
        "watcher, second",
        &[
            ("main", "", text_script("msg_1", "LEAD_M1")),
            // Both report while the second Turn runs, and it has no further request.
            ("main", "main", text_script("msg_2", "LEAD_M2")),
            ("main", "", text_script("msg_3", "LEAD_M3")),
            ("OBS_WATCHER", "watcher", report("OBS_WATCHER", 0)),
            ("OBS_WATCHER", "", done("msg_4")),
            ("OBS_WATCHER", "", done("msg_5")),
            ("OBS_SECOND", "second", report("OBS_SECOND", 0)),
            ("OBS_SECOND", "", done("msg_6")),
            ("OBS_SECOND", "", done("msg_7")),
        ],
    );
    let argv = [&LED[..], &["--input-format", "stream-json"]].concat();
    let input = prompts(&["Say one.", "Say two."]);
    let mut running = case.run_with(&argv, &input, false, None, observed);
    case.until("the second Turn", |case| {
        case.requests(&["BODY_LEAD", "Say two."]).len() == 1
    });
    for (gate, observer) in [("watcher", "OBS_WATCHER"), ("second", "OBS_SECOND")] {
        case.open(gate);
        case.until("its report", |case| {
            case.requests(&[observer, "Report queued for the main conversation."])
                .len()
                == 1
        });
    }
    case.open("main");
    case.until("the reports' Turn", |case| {
        Until::Answered(&["BODY_LEAD", "REPORT_S1"]).happened(case)
    });
    // Each is sent the second prompt's Turn, and nothing of the reports'.
    case.until("the observers' last digests", |case| {
        ["OBS_WATCHER", "OBS_SECOND"].iter().all(|observer| {
            let digests = case.requests(&[observer, "OBS_DONE", "LEAD_M2"]);
            digests.len() == 1 && case.at("response", digests[0]).is_some()
        })
    });
    std::thread::sleep(Duration::from_millis(500));
    running.end_input();
    let ran = running.finish();
    assert_eq!((ran.stderr.as_str(), ran.code), ("", Some(0)));
    let told = sent_with(&case, &["BODY_LEAD", "REPORT_S1"]);
    let [told] = &told[..] else {
        panic!("{told:#?}");
    };
    let requests = recorded["requests"].as_array().unwrap();
    let element = requests
        .iter()
        .find_map(|r| r["lastUser"][0]["report"].as_str());
    assert!(
        told.len() == 1 && told[0].contains(element.unwrap()),
        "{told:#?}"
    );
    check_advice(&told[0], false);
    assert_eq!(case.requests(&[]).len(), 9);
    let results = ran.records.iter().filter(|r| r["type"] == "result");
    let results: Vec<_> = results
        .map(|r| (&r["result"], &r["origin"]["from"]))
        .collect();
    let origin = &recorded["results"][1]["origin"]["from"];
    assert_eq!(
        results,
        [
            (&json!("LEAD_M1"), &Value::Null),
            (&json!("LEAD_M2"), &Value::Null),
            (&json!("LEAD_M3"), origin),
        ]
    );
}

/// The digest of a delivery the Provider refused is sent again with the next, once
/// (observer-review-print.json, print-refused).
#[test]
fn a_refused_digest_goes_with_the_next() {
    let recorded = reviewed("print-refused");
    let status = &recorded["routes"]["OBS_WATCHER"][0]["status"];
    let case = led(
        "watcher",
        &[
            ("main", "", text_script("msg_1", "LEAD_ONE")),
            ("main", "main", text_script("msg_2", "LEAD_TWO")),
            ("OBS_WATCHER", "", format!("@status {status}\n")),
            ("OBS_WATCHER", "", text_script("msg_3", "OBS_ONE")),
        ],
    );
    let argv = [&LED[..], &["--input-format", "stream-json"]].concat();
    let input = prompts(&["Say one.", "Say two."]);
    let mut running = case.run_with(&argv, &input, false, None, observed);
    case.until("the refusal", |case| {
        Until::Answered(&["OBS_WATCHER"]).happened(case)
    });
    case.open("main");
    case.until("the next digest", |case| {
        case.requests(&["OBS_WATCHER", "LEAD_TWO"]).len() == 1
    });
    running.end_input();
    let ran = running.finish();
    assert_eq!((ran.stderr.as_str(), ran.code), ("", Some(0)));
    let digests = |texts: &[String]| -> Vec<String> {
        let block = Regex::new("(?s)<lead-activity .*</lead-activity>").unwrap();
        (texts.iter())
            .filter(|text| text.starts_with(HEAD))
            .map(|text| normal(block.find(text).unwrap().as_str(), "{ws}"))
            .collect()
    };
    let sent = sent_with(&case, &["OBS_WATCHER"]);
    let requests = recorded["requests"].as_array().unwrap().iter();
    let requests: Vec<Vec<String>> = requests
        .filter(|request| request["conversation"] == "OBS_WATCHER")
        .map(|request| {
            let blocks = request["lastUser"].as_array().unwrap().iter();
            blocks
                .filter_map(|block| block["digest"].as_str().map(str::to_owned))
                .collect()
        })
        .collect();
    assert_eq!(
        sent.iter().map(|texts| digests(texts)).collect::<Vec<_>>(),
        requests
    );
    // The framing stands before the first alone.
    assert!(sent.iter().all(|texts| texts[0].starts_with(DIRECT)));
}
