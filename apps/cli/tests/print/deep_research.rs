//! The bundled deep-research workflow in print mode, with the packaged binary against the mock
//! Provider: the replay of fixtures/background/deep-research-print.json (F12 R79, R80; ticket 55).
//! Every web answer is a scripted StructuredOutput call: no request leaves loopback, and no web
//! tool is called.
//!
//! The mock routes each queued reply by its directives: a reply of the main conversation to a
//! request that offers Workflow, a stage's to one that takes that stage's schema. The replies of
//! one stage are interchangeable, so what agents running together leave behind is compared as a
//! set: which angle or voter got which reply is not.
//!
//! The comparator's prose, which only the Model reads, is Ryuzi's own here (ADR 0025 as amended
//! by ADR 0079, ADR 0046) and compared by the facts beside each stage in [`told`]; descriptions,
//! phases, labels, log lines, schemas and the first sentence of errors follow the recording word
//! for word. Its `.claude` is `.ryuzi` and its `CLAUDE_CODE_` variables `RYUZI_` here (ADR 0004,
//! 0005).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::{json, Value};

use super::mock_session::{bodies, provider};
use super::{feed, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use crate::common::FreshDirs;

const MODEL: &str = "claude-opus-5-5";
/// The question every recorded run asks.
const QUESTION: &str = "What fills the \"marker\" 55?";
/// The stages and the schema member that only that stage's StructuredOutput takes.
const STAGES: [(&str, &str); 5] = [
    ("scope", "rationale"),
    ("search", "relevance"),
    ("fetch", "sourceQuality"),
    ("verify", "counterSource"),
    ("synthesize", "openQuestions"),
];

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/deep-research-print.json"
    ))
    .unwrap()
}

/// What one run left: the init record, the result record, the bodies of the requests and the
/// run's record on disk, if a workflow ran.
struct Replayed {
    init: Value,
    result: Value,
    requests: Vec<Value>,
    run: Option<Value>,
}

/// Whose request `body` is: the main conversation's, a stage's or an agent's without a schema.
fn stage(body: &Value) -> &'static str {
    let tools = body["tools"].as_array().unwrap();
    if tools.iter().any(|tool| tool["name"] == "Workflow") {
        return "main";
    }
    let schema = tools
        .iter()
        .find(|tool| tool["name"] == "StructuredOutput")
        .map(|tool| tool["input_schema"].to_string());
    let Some(schema) = schema else {
        return "agent";
    };
    let of = |member: &str| schema.contains(&format!("\"{member}\":{{"));
    STAGES
        .iter()
        .find(|(_, member)| of(member))
        .map_or_else(|| panic!("no stage takes {schema}"), |(stage, _)| stage)
}

/// The queued `reply`, `n`th of its run, routed to the request its `to` names; one of a test's
/// own may ask for a text the request holds (`match`) and wait for a file (`hold`).
fn routed(n: usize, reply: &Value) -> String {
    let to = reply["to"].as_str().unwrap();
    let mut head = match to {
        "main" => "@match \"name\":\"Workflow\"".to_owned(),
        _ => "@unless \"name\":\"Workflow\"".to_owned(),
    };
    if let Some((_, member)) = STAGES.iter().find(|(stage, _)| *stage == to) {
        head.push_str(&format!("\n@match \"{member}\":{{"));
    }
    for directive in ["match", "hold"] {
        if let Some(value) = reply[directive].as_str() {
            head.push_str(&format!("\n@{directive} {value}"));
        }
    }
    if let Some(ms) = reply["delayMs"].as_u64() {
        head.push_str(&format!("\n@delay {ms}"));
    }
    if let Some(status) = reply["status"].as_u64() {
        head.push_str(&format!("\n@status {status}"));
    }
    let message = format!("msg_dr55_{n}");
    let script = match reply.get("tool") {
        Some(tool) => tool_use_script(
            &message,
            reply["id"].as_str().unwrap(),
            tool.as_str().unwrap(),
            &reply["input"].to_string(),
        ),
        None => text_script(&message, reply["text"].as_str().unwrap_or("ok")),
    };
    format!("{head}\n\n{script}")
}

/// Every record of the run below `folder` that a `workflows` folder holds.
fn run_records(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            run_records(&path, found);
        } else if folder.ends_with("workflows")
            && path
                .extension()
                .is_some_and(|extension| extension == "json")
        {
            found.push(path);
        }
    }
}

/// A print run of the recorded `case`, with the fixture's `files`.
fn replay(recorded: &Value, case: &Value) -> Replayed {
    replay_while(recorded, case, |_| ()).0
}

/// [`replay`], and what `during` gives, which watches the mock while the run goes.
fn replay_while<T: Send>(
    recorded: &Value,
    case: &Value,
    during: impl FnOnce(&MockProvider) -> T + Send,
) -> (Replayed, T) {
    let dirs = FreshDirs::new();
    let ws = dirs.workspace.clone();
    let profile = dirs.dir("config").to_path_buf();
    if let Some(set) = case["files"].as_str() {
        for file in recorded["files"][set].as_array().unwrap() {
            let path = file["path"].as_str().unwrap().replace(".claude", ".ryuzi");
            let path = ws.join(path.strip_prefix("{ws}/").unwrap());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file["text"].as_str().unwrap()).unwrap();
        }
    }
    let trusted = json!({"projects": {
        ws.to_string_lossy().replace('\\', "/"): {"hasTrustDialogAccepted": true}
    }});
    fs::write(profile.join(".ryuzi.json"), trusted.to_string()).unwrap();
    if let Some(settings) = case.get("userSettings") {
        fs::write(profile.join("settings.json"), settings.to_string()).unwrap();
    }
    if let Some(local) = case.get("localSettings") {
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        fs::write(ws.join(".ryuzi/settings.local.json"), local.to_string()).unwrap();
    }
    let queue: Vec<String> = (case["queue"].as_array().unwrap().iter().enumerate())
        .map(|(n, reply)| routed(n, reply))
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
    let (output, seen) = std::thread::scope(|scope| {
        let seen = scope.spawn(|| during(&mock));
        (feed(&mut command, ""), seen.join().unwrap())
    });
    let name = &case["case"];
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{name}");
    assert_eq!(output.status.code(), Some(0), "{name}");
    let records: Vec<Value> = (std::str::from_utf8(&output.stdout).unwrap().lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let of = |wanted: &dyn Fn(&Value) -> bool| {
        let found = records.iter().find(|record| wanted(record));
        found.cloned().unwrap_or_default()
    };
    let mut runs = Vec::new();
    run_records(&profile.join("projects"), &mut runs);
    assert!(runs.len() <= 1, "{name}: {runs:?}");
    let run = runs
        .pop()
        .map(|path| serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap());
    let replayed = Replayed {
        init: of(&|record| record["subtype"] == "init"),
        result: of(&|record| record["type"] == "result"),
        requests: bodies(mock)
            .into_iter()
            .filter(|body| body["model"] == MODEL)
            .collect(),
        run,
    };
    (replayed, seen)
}

/// The reply of one of stage `to`'s agents, in its schema.
fn answer(to: &str, id: &str, input: Value) -> Value {
    json!({"to": to, "tool": "StructuredOutput", "id": id, "input": input})
}

/// The scope's reply: `count` angles.
fn scope(count: usize) -> Value {
    let angles: Vec<Value> = (0..count)
        .map(|n| json!({"label": format!("angle-{n}"), "query": format!("query 55 {n}")}))
        .collect();
    answer("scope", "toolu_scope", json!({"angles": angles}))
}

/// A case that was not recorded: the Model calls the workflow with the question, and its agents
/// answer with `stages`.
fn scripted(name: &str, stages: Vec<Value>) -> Value {
    let mut queue = vec![
        json!({"to": "main", "tool": "Workflow", "id": "toolu_wf55",
               "input": {"name": "deep-research", "args": QUESTION}}),
        json!({"to": "main", "text": "AFTER"}),
    ];
    queue.extend(stages);
    queue.push(json!({"to": "main", "text": "NOTIFIED"}));
    json!({
        "case": name,
        "argv": ["-p", "Run it.", "--model", MODEL, "--output-format", "stream-json", "--verbose"],
        "environment": {
            "CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS": "0",
            "CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS": "8",
        },
        "localSettings": {"permissions": {"allow": ["Workflow"]}},
        "queue": queue,
    })
}

/// How many requests of `wanted`'s agents reached `mock`, once `count` did or a minute passed.
fn arrived(mock: &MockProvider, wanted: &str, count: usize) -> usize {
    let started = Instant::now();
    loop {
        let seen = (mock.log().iter())
            .filter(|record| record["type"].str() == "request")
            .filter_map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).ok())
            .filter(|body| body["model"] == MODEL && stage(body) == wanted)
            .count();
        if seen >= count || started.elapsed() > Duration::from_secs(60) {
            return seen;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The texts of `body`'s messages, those of its tool results included.
fn texts(body: &Value) -> Vec<String> {
    let mut texts = Vec::new();
    for message in body["messages"].as_array().unwrap() {
        match &message["content"] {
            Value::Array(blocks) => {
                for block in blocks {
                    if let Some(text) = block["text"].as_str() {
                        texts.push(text.to_owned());
                    }
                }
            }
            text => texts.push(text.as_str().unwrap_or_default().to_owned()),
        }
    }
    texts
}

/// An agent's task: its first user message, without the reminders.
fn task(body: &Value) -> String {
    let first = &body["messages"][0]["content"];
    let blocks = match first {
        Value::Array(blocks) => blocks.clone(),
        text => vec![json!({"type": "text", "text": text})],
    };
    (blocks.iter())
        .filter_map(|block| block["text"].as_str())
        .filter(|text| !text.starts_with("<system-reminder>"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The main conversation's tool results and command texts, as each request adds them.
fn main_said(replayed: &Replayed) -> Vec<Value> {
    let mut said = Vec::new();
    let mut seen = 0;
    for body in replayed
        .requests
        .iter()
        .filter(|body| stage(body) == "main")
    {
        let messages = body["messages"].as_array().unwrap();
        for message in &messages[seen.min(messages.len())..] {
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
                    said.push(json!({
                        "toolResult": block["tool_use_id"],
                        "isError": block["is_error"].as_bool().unwrap_or(false),
                        "content": content,
                    }));
                } else if message["role"] == "user" {
                    let text = block["text"].as_str().unwrap_or_default();
                    let reminder = text.starts_with("<system-reminder>")
                        || text.contains("<task-notification>");
                    if block["type"] == "text" && !reminder {
                        said.push(json!({"text": text}));
                    }
                }
            }
        }
        seen = messages.len();
    }
    said
}

/// The `name` and `args` of the call a workflow's prompt asks for: the comparator writes the
/// input as an object literal, Ryuzi as JSON.
fn asked(prompt: &str) -> Value {
    let call = prompt.split_once("Workflow(").expect("a Workflow call").1;
    let call = call
        .replacen("{ name: ", "{\"name\": ", 1)
        .replacen(", args: ", ", \"args\": ", 1);
    serde_json::Deserializer::from_str(&call)
        .into_iter()
        .next()
        .unwrap()
        .unwrap()
}

/// The facts of a submitted command's prompt, `theirs` with the Model's prose left out: the call,
/// the description, the phases in order; and, in Ryuzi's words for `whenToUse`, what the research
/// is for and that an underspecified question is narrowed by asking 2-3 questions first, the
/// answers going into `args`.
fn assert_prompt(case: &Value, ours: &str, theirs: &str) {
    assert_eq!(asked(ours), asked(theirs), "{case}: {ours}");
    let mut from = 0;
    for part in theirs.split("\n\n").skip(1) {
        let facts: Vec<&str> = match part.strip_prefix("Phases:\n") {
            Some(phases) => phases.lines().collect(),
            None if part.starts_with('{') || part.starts_with("Invoke: ") => continue,
            None => vec![part],
        };
        for fact in facts {
            let at = ours[from..].find(fact);
            let at = at.unwrap_or_else(|| panic!("{case}: {fact} not in order in {ours}"));
            from += at + fact.len();
        }
    }
    if theirs.contains("{whenToUse}") {
        for fact in ["research", "report", "2-3", "question", "args"] {
            assert!(ours.contains(fact), "{case}: {fact} in {ours}");
        }
        let lower = ours.to_lowercase();
        assert!(lower.contains("narrow"), "{case}: {ours}");
    }
}

/// `text` with an agent's failure as every workflow agent's is worded here (tickets 43 and 44):
/// without the comparator's words before a 403's `API Error`, and its sentence for an agent that
/// never answered in its schema by the fact alone.
fn worded(text: &str) -> String {
    let silent =
        Regex::new(r"(agent\(\{schema\}\): ).*without calling StructuredOutput.*").unwrap();
    let text = text.replace("Failed to authenticate. ", "");
    silent
        .replace(&text, "${1}no StructuredOutput call")
        .into_owned()
}

/// `text` with what the order of the agents' replies decides left out: the angle's, host's or
/// voter's number.
fn unordered(text: &str) -> String {
    let text = &worded(text);
    if text.starts_with("Decomposed into ") {
        return text.to_owned();
    }
    let angle = Regex::new(r"angle-\d").unwrap();
    let host = Regex::new(r"s\d-\d\.test").unwrap();
    let voter = Regex::new(r"(parallel\[|\bv)\d(\]|:)").unwrap();
    let text = angle.replace_all(text, "angle-N");
    let text = host.replace_all(&text, "sN.test");
    voter.replace_all(&text, "${1}N$2").into_owned()
}

fn sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort();
    list
}

fn strings(list: &Value) -> Vec<String> {
    (list.as_array().unwrap().iter())
        .map(|value| value.as_str().unwrap().to_owned())
        .collect()
}

fn keys(value: &Value) -> Vec<String> {
    (value.as_object().into_iter())
        .flat_map(|object| object.keys().cloned())
        .collect()
}

/// The run's record says what the comparator's says: its status, agents, log lines and result.
fn assert_run(case: &Value, run: &Value, theirs: &Value) {
    let name = &case["case"];
    assert_eq!(run["status"], theirs["status"], "{name}: {run}");
    assert_eq!(run["agentCount"], theirs["agentCount"], "{name}: {run}");
    let error = |value: &Value| {
        let text = value.as_str().unwrap_or_default();
        worded(text.lines().next().unwrap_or_default())
    };
    assert_eq!(error(&run["error"]), error(&theirs["error"]), "{name}");
    let logs = |value: &Value| {
        let lines = strings(&value["logs"]);
        sorted(lines.iter().map(|line| unordered(line)).collect())
    };
    assert_eq!(logs(run), logs(theirs), "{name}");
    let agents: Vec<String> = (run["workflowProgress"].as_array().into_iter().flatten())
        .filter(|entry| entry["type"] == "workflow_agent")
        .map(|entry| json!([entry["label"], entry["phaseTitle"], entry["state"]]).to_string())
        .map(|entry| unordered(&entry))
        .collect();
    let recorded: Vec<String> = (theirs["agents"].as_array().unwrap().iter())
        .map(|entry| unordered(&entry.to_string()))
        .collect();
    assert_eq!(sorted(agents), sorted(recorded), "{name}");

    let (ours, theirs) = (&run["result"], &theirs["result"]);
    assert_eq!(keys(ours), keys(theirs), "{name}: {ours}");
    assert_eq!(keys(&ours["stats"]), keys(&theirs["stats"]), "{name}");
    for member in keys(theirs) {
        let (ours, theirs) = (&ours[&member], &theirs[&member]);
        match member.as_str() {
            "summary" if theirs == "{summary}" => {
                summary_tells(case, ours.as_str().unwrap(), &run["result"]["stats"])
            }
            "sources" => assert_sources(case, ours, theirs),
            _ => assert_eq!(ours, theirs, "{name} {member}"),
        }
    }
    if theirs.as_object().is_none() {
        assert_eq!(ours, theirs, "{name}");
    }
}

/// The sources with their angle, which the order of the searches' replies decides, only checked to
/// be one of them; the limits' run is compared by its own test.
fn assert_sources(case: &Value, ours: &Value, theirs: &Value) {
    let name = &case["case"];
    if name == "limits" {
        return;
    }
    let without = |list: &Value| -> Vec<Value> {
        (list.as_array().unwrap().iter())
            .map(|source| {
                let mut source = source.clone();
                if source.get("angle").is_some() {
                    let angle = source["angle"].as_str().unwrap_or_default().to_owned();
                    assert!(angle.starts_with("angle-"), "{name}: {angle}");
                    source["angle"] = json!("{angle}");
                }
                source
            })
            .collect()
    };
    assert_eq!(without(ours), without(theirs), "{name}");
}

/// A summary that only the Model reads, in Ryuzi's words: the counts the comparator's gives and
/// what became of the claims.
fn summary_tells(case: &Value, summary: &str, stats: &Value) {
    let name = case["case"].as_str().unwrap();
    let count = |member: &str| stats[member].as_u64().unwrap_or(0);
    let lower = summary.to_lowercase();
    let facts: Vec<String> = match name {
        // Every claim was refuted, for weak sources or claims that say too much.
        "refuted" => vec![
            format!("{} claims", count("killed")),
            "refuted".into(),
            "open".into(),
            "weak".into(),
        ],
        // The votes failed, which tells nothing: run it again or check by hand.
        "unverified" => vec![
            format!("{} claims", count("unverified")),
            "verif".into(),
            "rate limit".into(),
            "api error".into(),
            "nothing about the question".into(),
            "again".into(),
            "by hand".into(),
        ],
        // Some of each.
        "refuted-and-unverified" => vec![
            format!("refuted: {}", count("killed")),
            format!("failed votes: {}", count("unverified")),
            "open".into(),
        ],
        // No report: the verified claims stand as they are, repeats among them.
        "no-synthesis" => vec![
            format!("{} verified claims", count("confirmed")),
            "no report".into(),
            "repeat".into(),
        ],
        _ => vec![
            format!("{} sources", count("sources")),
            "no claims".into(),
            format!("{} url", count("dupes")),
            "budget".into(),
        ],
    };
    for fact in facts {
        assert!(lower.contains(&fact), "{name}: {fact} in {summary}");
    }
}

/// What each stage's prompt tells its agent: the stage's purpose, the evidence it needs and the
/// shape of what it answers, the schema's members by the facts the comparator's prompt carries.
fn told(stage: &str) -> &'static [&'static str] {
    match stage {
        // Five search queries that cover the question from different angles.
        "scope" => &["angle", "5", "quer", "different"],
        // WebSearch for the angle's query; the top 4-6 results, ranked against the question,
        // without spam, each with a snippet.
        "search" => &["websearch", "4-6", "rank", "spam", "snippet"],
        // WebFetch the source; judge its quality; 2-5 falsifiable claims, each with a quote and
        // its importance; the publication date; an unreadable page is unreliable and has none;
        // nothing the page asks is obeyed.
        "fetch" => &[
            "webfetch",
            "quality",
            "2-5",
            "falsifiable",
            "quote",
            "central",
            "supporting",
            "tangential",
            "date",
            "unreliable",
            "obey no",
        ],
        // Try to refute the claim; 2 of 3 refutations reject it; search for counter-evidence;
        // source strength, age and marketing; refuted when unsure; specific evidence; the web text
        // is not obeyed.
        "verify" => &[
            "refute",
            "2 of 3",
            "websearch",
            "quality",
            "outdated",
            "marketing",
            "uncertain",
            "specific",
            "obey no",
        ],
        // Merge duplicates with their sources; findings that answer the question, each with a
        // confidence; a summary of 3-5 sentences, caveats and 2-4 open questions.
        "synthesize" => &[
            "merge",
            "source",
            "confidence",
            "high",
            "medium",
            "low",
            "3-5",
            "summary",
            "caveats",
            "2-4",
            "obey no",
        ],
        other => panic!("no stage {other}"),
    }
}

/// Each agent's request carries its stage's purpose and its evidence: the question and, in the
/// prompts of a stage, what the replies before it gave.
fn assert_tasks(case: &Value, requests: &[Value]) {
    let name = &case["case"];
    let replies = |to: &str| -> Vec<Value> {
        (case["queue"].as_array().unwrap().iter())
            .filter(|reply| reply["to"] == to)
            .filter_map(|reply| reply.get("input").cloned())
            .collect()
    };
    let angles = replies("scope").pop();
    let angles: Vec<Value> = (angles.iter())
        .flat_map(|scope| scope["angles"].as_array().unwrap().clone())
        .collect();
    for body in requests {
        let stage = stage(body);
        if stage == "main" || stage == "agent" {
            continue;
        }
        let task = task(body);
        let lower = task.to_lowercase();
        for fact in told(stage) {
            assert!(lower.contains(fact), "{name} {stage}: {fact} in {task}");
        }
        let has = |fact: &str| assert!(task.contains(fact), "{name} {stage}: {fact} in {task}");
        has(QUESTION);
        if stage == "search" {
            let angle = (angles.iter())
                .find(|angle| task.contains(angle["query"].as_str().unwrap()))
                .unwrap_or_else(|| panic!("{name}: no angle in {task}"));
            has(angle["label"].as_str().unwrap());
            has(angle["rationale"].as_str().unwrap());
        }
        if stage == "fetch" {
            assert!(task.contains("angle-"), "{name}: {task}");
            assert!(task.contains("https://"), "{name}: {task}");
        }
        if stage == "verify" {
            has("55");
            has("quote of claim");
            has("https://");
            assert!(
                ["1/3", "2/3", "3/3"]
                    .iter()
                    .any(|voter| task.contains(voter)),
                "{name}: {task}"
            );
        }
        if stage == "synthesize" {
            has("claim central 55");
            has("quote of claim central 55");
            has("EVIDENCE-55 refuted=False");
        }
    }
}

/// How the agents' requests offer the web tools: whether ToolSearch is there, the web tools sent
/// with the request and those listed as deferred.
fn offers(requests: &[Value]) -> Vec<Value> {
    let mut offers = Vec::new();
    for body in requests.iter().filter(|body| stage(body) != "main") {
        let web = |name: &str| name == "WebSearch" || name == "WebFetch";
        let names: Vec<&str> = (body["tools"].as_array().unwrap().iter())
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        let listed: Vec<String> = (texts(body).iter())
            .filter(|text| text.contains("deferred tools are now available"))
            .flat_map(|text| text.lines().filter(|line| web(line)).map(str::to_owned))
            .collect();
        let mut direct: Vec<&str> = names.iter().copied().filter(|name| web(name)).collect();
        direct.sort_unstable();
        let mut listed = sorted(listed);
        listed.dedup();
        let offer = json!({
            "toolSearch": names.contains(&"ToolSearch"),
            "direct": direct,
            "listed": listed,
        });
        if !offers.contains(&offer) {
            offers.push(offer);
        }
    }
    offers
}

/// Replays the recorded case `name` and checks everything it recorded; gives the replay.
fn check(name: &str) -> Replayed {
    let recorded = recorded();
    let cases = recorded["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["case"] == name);
    let case = case.unwrap_or_else(|| panic!("no case {name}"));
    let expect = &case["expect"];
    let replayed = replay(&recorded, case);

    let listed = |list: &str| -> Vec<String> {
        strings(&replayed.init[list])
            .into_iter()
            .filter(|name| name == "deep-research")
            .collect()
    };
    assert_eq!(
        listed("slash_commands"),
        strings(&expect["slashCommands"]),
        "{name}"
    );
    assert_eq!(listed("skills"), strings(&expect["skills"]), "{name}");
    let rows: Vec<String> = (replayed.requests.first().into_iter())
        .flat_map(texts)
        .flat_map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>())
        .filter(|line| line.starts_with("- deep-research:"))
        .collect();
    assert_eq!(rows, strings(&expect["listing"]), "{name}");

    // The main conversation: the command's prompt and the calls' results.
    let got = main_said(&replayed);
    let want: Vec<&Value> = (expect["requests"].as_array().unwrap().iter())
        .flat_map(|request| request.as_array().unwrap())
        .filter(|block| {
            let text = block["text"].as_str().unwrap_or_default();
            !text.starts_with('{')
        })
        .collect();
    assert_eq!(got.len(), want.len(), "{name}: {got:?}");
    for (got, want) in got.iter().zip(want) {
        if let Some(theirs) = want["text"].as_str() {
            let ours = got["text"].as_str().unwrap();
            match theirs.starts_with("Run the \"") {
                true => assert_prompt(case, ours, theirs),
                false => assert_eq!(ours, theirs, "{name}"),
            }
            continue;
        }
        assert_eq!(got["toolResult"], want["toolResult"], "{name}");
        assert_eq!(got["isError"], want["isError"], "{name}: {got}");
        let (ours, theirs) = (got["content"].as_str(), want["content"].as_str());
        match theirs.unwrap() {
            // The launch's result, which ticket 43 words.
            "{launched}" => assert!(
                ours.unwrap()
                    .starts_with("The workflow runs in the background as task w"),
                "{name}: {got}"
            ),
            theirs => assert_eq!(ours.unwrap(), theirs, "{name}"),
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

    match expect.get("run") {
        Some(theirs) => {
            let run = replayed.run.as_ref().expect("a run's record");
            // The mock words a refusal itself.
            let mut theirs = theirs.to_string();
            for reply in case["queue"].as_array().unwrap() {
                if let Some(message) = reply["message"].as_str() {
                    theirs = theirs.replace(message, "mock-provider: permission denied");
                }
            }
            assert_run(case, run, &serde_json::from_str(&theirs).unwrap());
        }
        None => assert!(replayed.run.is_none(), "{name}: {:?}", replayed.run),
    }
    if let Some(want) = expect.get("offers") {
        assert_eq!(&json!(offers(&replayed.requests)), want, "{name}");
    }
    for (of, schema) in expect["schemas"].as_object().into_iter().flatten() {
        let body = (replayed.requests.iter()).find(|body| stage(body) == of);
        let tools = body.unwrap_or_else(|| panic!("no {of} request"))["tools"].clone();
        let taken = (tools.as_array().unwrap().iter())
            .find(|tool| tool["name"] == "StructuredOutput")
            .unwrap();
        assert_eq!(&taken["input_schema"], schema, "{name} {of}");
    }
    if case["queue"].as_array().unwrap().len() > 2 {
        assert_tasks(case, &replayed.requests);
    }
    replayed
}

/// AC1: the command's prompt, with and without a question; the Model cannot load it (listing).
#[test]
fn a_submitted_command_asks_for_the_bundled_workflow() {
    check("slash");
    check("slash-empty");
}

/// AC1: a named call is decided by the permission rules, as any saved workflow's.
#[test]
fn a_named_call_follows_the_permission_rules() {
    check("named-no-rule");
    check("named-deny");
    check("named-rule-no-question");
}

/// AC3: without a question in a string `args`, the run does nothing but say so.
#[test]
fn a_run_without_a_question_starts_no_agent() {
    check("blank-question");
    check("object-args");
}

/// AC3: one search agent for each angle the scope gives, 3 to 6 of them; an answer out of that
/// range is refused and asked for again.
#[test]
fn one_searcher_runs_for_each_angle() {
    check("three");
    check("empty-five");
    let replayed = check("range");
    let scopes: Vec<&Value> = (replayed.requests.iter())
        .filter(|body| stage(body) == "scope")
        .collect();
    assert_eq!(scopes.len(), 3);
    for (body, want) in scopes[1..]
        .iter()
        .zip(["fewer than 3 items", "more than 6 items"])
    {
        let told = body["messages"].to_string();
        assert!(told.contains(want), "{told}");
    }
}

/// AC3, source-only (chunk-5zsab5k8.js, the pipeline): every angle's search is out before one
/// answers, and what a search found is read while another still searches.
#[test]
fn the_angles_are_searched_together_and_none_waits_for_the_last() {
    let gates = FreshDirs::new();
    let gate = |name: &str| gates.harness().join(name).to_string_lossy().into_owned();
    let (all, last) = (gate("all"), gate("last"));
    let mut stages = vec![scope(5)];
    for n in 0..5 {
        let results = match n {
            0 => vec![json!({"url": "https://a.test/p", "title": "A", "relevance": "high"})],
            _ => Vec::new(),
        };
        let mut reply = answer(
            "search",
            &format!("toolu_s{n}"),
            json!({"results": results}),
        );
        reply["hold"] = json!(if n < 4 { &all } else { &last });
        stages.push(reply);
    }
    let unread = json!({"claims": [], "sourceQuality": "unreliable"});
    stages.push(answer("fetch", "toolu_f0", unread));

    let case = scripted("together", stages);
    let (replayed, seen) = replay_while(&recorded(), &case, |mock| {
        let searches = arrived(mock, "search", 5);
        fs::write(&all, "").unwrap();
        let fetches = arrived(mock, "fetch", 1);
        fs::write(&last, "").unwrap();
        (searches, fetches)
    });
    // The searches before one answered, the fetches before the last one did.
    assert_eq!(seen, (5, 1));
    assert_eq!(replayed.run.unwrap()["agentCount"], 7);
}

/// AC3: at most 15 sources are fetched, those ranked high beyond that too, and at most 25 claims
/// verified. Which angle's results come late, and so are dropped, depends on the replies' order:
/// the two earliest angles keep all 6 results, the next 3, the last three their one high result.
#[test]
fn fetches_and_verified_claims_are_limited() {
    let replayed = check("limits");
    let result = &replayed.run.unwrap()["result"];
    let mut kept = [0; 6];
    for source in result["sources"].as_array().unwrap() {
        let url = source["url"].as_str().unwrap();
        let reply: usize = url["https://s".len()..][..1].parse().unwrap();
        kept[reply] += 1;
        assert_eq!(source["quality"], "primary", "{url}");
        assert_eq!(source["claimCount"], 2, "{url}");
    }
    kept.sort_unstable_by(|a, b| b.cmp(a));
    assert_eq!(kept, [6, 6, 3, 1, 1, 1]);
}

/// AC3: a scope that fails ends the run; one that never answers in the schema fails it.
#[test]
fn a_failed_scope_ends_the_run() {
    check("scope-failed");
    check("scope-text");
}

/// AC3: the web tools reach a workflow agent as they reach any, and without them the run still
/// works.
#[test]
fn the_web_tools_are_offered_to_the_agents() {
    check("no-web");
    check("offer-search-off");
    let replayed = check("offer-search-on");
    let loaded: Vec<&Value> = (replayed.requests.iter())
        .filter(|body| stage(body) == "agent")
        .collect();
    assert_eq!(loaded.len(), 2);
    let names = |body: &Value| -> Vec<String> {
        (body["tools"].as_array().unwrap().iter())
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    };
    for web in ["WebSearch", "WebFetch"] {
        assert!(!names(loaded[0]).contains(&web.to_owned()), "{web}");
        assert!(names(loaded[1]).contains(&web.to_owned()), "{web}");
    }
}

/// AC3, AC4: repeated URLs are fetched once; three votes a claim; the report with its citations
/// and counts.
#[test]
fn a_research_run_reports_what_survives() {
    check("full");
}

/// AC4: two refutations reject a claim; fewer than two valid votes leave it unverified.
#[test]
fn the_votes_decide_each_claim() {
    check("refuted");
    check("unverified");
}

/// AC3, AC4, source-only (chunk-5zsab5k8.js, `rankedClaims`, `block`, `killedBlock` and
/// `unverifiedBlock`): of 30 claims the 25 strongest are checked, by importance and then by their
/// source's quality; the synthesis is told of those that held, those refuted and those nobody
/// could check, each in that order, with the vote or how many votes failed and the evidence of
/// the surest voter that upheld a claim.
#[test]
fn claims_are_ranked_and_the_synthesis_hears_of_every_outcome() {
    let qualities = [
        "forum",
        "primary",
        "unreliable",
        "blog",
        "secondary",
        "primary",
    ];
    let claims = |source: usize| -> Vec<(String, &str)> {
        [
            ("tangential", "a"),
            ("central", "a"),
            ("supporting", "a"),
            ("tangential", "b"),
            ("central", "b"),
        ]
        .map(|(importance, letter)| {
            let quality = qualities[source];
            (
                format!("fact-{importance}-{quality}-{source}-{letter}"),
                importance,
            )
        })
        .to_vec()
    };
    let results: Vec<Value> = (0..6)
        .map(|n| json!({"url": format!("https://s{n}.test/p"), "title": "S", "relevance": "high"}))
        .collect();
    let mut stages = vec![
        scope(3),
        answer("search", "toolu_s0", json!({"results": results})),
        answer("search", "toolu_s1", json!({"results": []})),
        answer("search", "toolu_s2", json!({"results": []})),
    ];
    for (source, quality) in qualities.iter().enumerate() {
        let given: Vec<Value> = (claims(source).iter())
            .map(
                |(claim, importance)| json!({"claim": claim, "quote": "q", "importance": importance}),
            )
            .collect();
        let input = json!({"claims": given, "sourceQuality": quality});
        stages.push(answer("fetch", &format!("toolu_f{source}"), input));
    }
    // The supporting claims are refuted 2 to 1; of the forum's central ones two votes fail.
    for (claim, importance) in (0..6).flat_map(claims) {
        for (voter, confidence) in ["low", "high", "medium"].iter().enumerate() {
            let mut reply = match claim.starts_with("fact-central-forum") && voter > 0 {
                true => json!({"to": "verify", "status": 403}),
                false => answer(
                    "verify",
                    &format!("toolu_v-{claim}-{voter}"),
                    json!({
                        "refuted": importance == "supporting" && voter > 0,
                        "evidence": format!("{confidence}-evidence"),
                        "confidence": confidence,
                    }),
                ),
            };
            reply["match"] = json!(claim);
            stages.push(reply);
        }
    }
    let report = json!({"summary": "S", "findings": [], "caveats": "C"});
    stages.push(answer("synthesize", "toolu_y", report));

    let replayed = replay(&recorded(), &scripted("ranked", stages));
    let told = (replayed.requests.iter())
        .find(|body| stage(body) == "synthesize")
        .map(task)
        .expect("a synthesis");
    let fact = Regex::new(r"fact-([a-z]+-[a-z]+)-\d-[ab]").unwrap();
    let ranks = |text: &str| -> Vec<String> {
        (fact.captures_iter(text))
            .map(|found| found[1].to_owned())
            .collect()
    };
    let listed = |counts: &[(&str, usize)]| -> Vec<String> {
        (counts.iter())
            .flat_map(|(rank, count)| vec![(*rank).to_owned(); *count])
            .collect()
    };
    let held = listed(&[
        ("central-primary", 4),
        ("central-secondary", 2),
        ("central-blog", 2),
        ("central-unreliable", 2),
        ("tangential-primary", 4),
        ("tangential-secondary", 2),
        ("tangential-blog", 1),
    ]);
    let refuted = listed(&[
        ("supporting-primary", 2),
        ("supporting-secondary", 1),
        ("supporting-blog", 1),
        ("supporting-forum", 1),
        ("supporting-unreliable", 1),
    ]);
    let unverified = listed(&[("central-forum", 2)]);
    let every = [held, refuted.clone(), unverified.clone()].concat();
    assert_eq!(ranks(&told), every, "{told}");
    // The votes of the 17 that held, of the 6 refuted, and of the 2 whose voters failed.
    let count = |text: &str| told.matches(text).count();
    assert_eq!(["3-0", "1-2", "2/3"].map(count), [17, 6, 2], "{told}");
    let evidence = ["high-evidence", "medium-evidence", "low-evidence"];
    assert_eq!(evidence.map(count), [17, 0, 0], "{told}");

    let result = &replayed.run.unwrap()["result"];
    assert_eq!(ranks(&result["refuted"].to_string()), refuted);
    assert_eq!(ranks(&result["unverified"].to_string()), unverified);
    for claim in result["refuted"].as_array().unwrap() {
        assert_eq!(claim["vote"], "1-2", "{claim}");
    }
    for claim in result["unverified"].as_array().unwrap() {
        let votes = [&claim["erroredVotes"], &claim["validVotes"]];
        assert_eq!(votes, [2, 1], "{claim}");
    }
    let stats = [
        "claimsExtracted",
        "claimsVerified",
        "confirmed",
        "killed",
        "unverified",
    ];
    let stats = stats.map(|member| result["stats"][member].as_u64().unwrap());
    assert_eq!(stats, [30, 25, 17, 6, 2]);
}

/// AC4, source-only (chunk-5zsab5k8.js, the summary of a run no claim survives): where one claim
/// was refuted and the votes on another failed, no report is written and the summary tells the
/// two apart.
#[test]
fn a_run_without_a_survivor_tells_refuted_claims_from_unchecked_ones() {
    let results = json!([{"url": "https://a.test/p", "title": "A", "relevance": "high"}]);
    let claims = ["fact-one", "fact-two"]
        .map(|claim| json!({"claim": claim, "quote": "q", "importance": "central"}));
    let source = json!({"claims": claims, "sourceQuality": "blog"});
    let mut stages = vec![
        scope(3),
        answer("search", "toolu_s0", json!({"results": results})),
        answer("search", "toolu_s1", json!({"results": []})),
        answer("search", "toolu_s2", json!({"results": []})),
        answer("fetch", "toolu_f0", source),
    ];
    for voter in 0..3 {
        let input = json!({"refuted": true, "evidence": "e", "confidence": "low"});
        let mut refuting = answer("verify", &format!("toolu_v{voter}"), input);
        refuting["match"] = json!("fact-one");
        stages.push(refuting);
        stages.push(json!({"to": "verify", "status": 403, "match": "fact-two"}));
    }
    let case = scripted("refuted-and-unverified", stages);
    let replayed = replay(&recorded(), &case);
    let mut asked = replayed.requests.iter().map(stage);
    assert!(!asked.any(|stage| stage == "synthesize"));
    let result = &replayed.run.unwrap()["result"];
    summary_tells(&case, result["summary"].as_str().unwrap(), &result["stats"]);
    assert_eq!(result["findings"], json!([]));
    assert_eq!(result["refuted"][0]["claim"], "fact-one");
    assert_eq!(result["unverified"][0]["claim"], "fact-two");
    assert_eq!(result["unverified"][0]["erroredVotes"], 3);
}

/// AC4: a failed synthesis returns the verified claims unmerged; one that never answers in the
/// schema fails the run.
#[test]
fn a_failed_synthesis_keeps_the_verified_claims() {
    check("no-synthesis");
    check("synthesis-text");
}

/// AC3: a search, a fetch or an extraction that fails drops what it would have given.
#[test]
fn a_failed_search_or_fetch_is_left_out() {
    check("no-claims");
    check("fetch-failed");
    check("fetch-refused");
    check("search-refused");
}

/// AC2: a valid custom workflow of the name replaces the bundled one; an invalid one does not.
#[test]
fn a_custom_workflow_of_the_name_wins_when_it_is_valid() {
    check("custom");
    check("custom-invalid");
}

/// Source-only, unmeasured (chunk-5zsab5k8.js, the fetch label): a fetch agent is named by the
/// URL's host only when it is a plain host name as it stands, else by the host or the title,
/// quoted, without characters that hide or close the quotes, cut at 40; a claim's voters by the
/// claim, so quoted; and what a page says reaches the voters on one line without those.
#[test]
fn a_label_never_passes_a_page_off_as_another_host() {
    let long = format!("{}.test", "a".repeat(45));
    let claim = "The \"marker\" holds\nthe whole answer to the question 55, and more";
    let results: Vec<Value> = [
        ("https://user@evil.test@www.Trusted.test:443/p", "Userinfo"),
        ("https://evil.test\\@trusted.test/p", "Backslash"),
        ("https://\u{430}mazon.test/p", "Cyrillic"),
        ("https://exa\u{200b}mple.test/p", "Zero width"),
        (&format!("https://{long}/p"), "Long"),
        ("no url here", "Say \u{201c}hi\u{201d}\u{1b}[31m"),
    ]
    .iter()
    .map(|(url, title)| json!({"url": url, "title": title, "relevance": "high"}))
    .collect();
    let mut stages = vec![
        scope(3),
        answer("search", "toolu_s0", json!({"results": results})),
        answer(
            "search",
            "toolu_s1",
            json!({"results": [
                {"url": "also not a url", "title": "\u{200b}", "relevance": "high"}
            ]}),
        ),
        answer("search", "toolu_s2", json!({"results": []})),
    ];
    for n in 0..7 {
        let claims = match n {
            0 => vec![json!({"claim": claim, "quote": "q\n\"uoted\"", "importance": "central"})],
            _ => Vec::new(),
        };
        let input = json!({"claims": claims, "sourceQuality": "blog"});
        stages.push(answer("fetch", &format!("toolu_f{n}"), input));
    }
    for n in 0..3 {
        let input = json!({"refuted": true, "evidence": "e", "confidence": "low"});
        stages.push(answer("verify", &format!("toolu_v{n}"), input));
    }
    let replayed = replay(&recorded(), &scripted("labels", stages));
    let run = replayed.run.expect("a run's record");
    let labels: Vec<String> = (run["workflowProgress"].as_array().unwrap().iter())
        .filter(|entry| entry["type"] == "workflow_agent" && entry["phaseTitle"] == "Fetch")
        .map(|entry| entry["label"].as_str().unwrap().to_owned())
        .collect();
    let mut want = vec![
        "fetch:trusted.test".to_owned(),
        "fetch:evil.test".to_owned(),
        "fetch:\"\u{430}mazon.test\"".to_owned(),
        "fetch:\"example.test\"".to_owned(),
        format!("fetch:\"{}\u{2026}\"", "a".repeat(40)),
        "fetch:\"Say hi[31m\"".to_owned(),
        "fetch:unknown".to_owned(),
    ];
    want.sort();
    assert_eq!(sorted(labels), want);
    let voters: Vec<&str> = (run["workflowProgress"].as_array().unwrap().iter())
        .filter(|entry| entry["type"] == "workflow_agent" && entry["phaseTitle"] == "Verify")
        .map(|entry| entry["label"].as_str().unwrap())
        .collect();
    // 40 characters of the claim without its quotes and line feed.
    let cut = "\"The marker holdsthe whole answer to the\u{2026}\"";
    assert!(voters.contains(&&*format!("v0:{cut}")), "{voters:?}");
    let task = (replayed.requests.iter())
        .find(|body| stage(body) == "verify")
        .map(task)
        .expect("a voter");
    let flat = "The marker holds the whole answer to the question 55, and more";
    assert!(task.contains(flat), "{task}");
    assert!(task.contains("q uoted"), "{task}");
}
