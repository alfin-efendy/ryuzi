//! In-process teammates in the interactive shell (F12 R62; ADR 0093) on a Windows pseudo console
//! driven through `tools/conpty-capture` (seam AS2), with their requests checked at AS3 against
//! the mock Provider: the replay of fixtures/background/team-in-process-120x40.json and, for
//! shutting a teammate down, team-shutdown-120x40.json, for its interrupted Turn and its summarized
//! history, team-interrupt-120x40.json. The mock routes each queued reply to the
//! lead, to a teammate or to a teammate's sub-agent by the request's instructions and task.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, sleep, text, wait_for, wait_for_within, wait_gone, Capture, Probe,
    Step,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

const MODEL: &str = "claude-opus-5-5";
const VARIABLE: &str = "RYUZI_EXPERIMENTAL_AGENT_TEAMS";
/// What only a teammate's requests hold: Ryuzi's instructions of a teammate.
const MATE: &str = "You are a teammate in a team of agents";
/// What only a sub-agent's requests hold.
const CHILD: &str = "You are a sub-agent:";
const WAIT: u64 = 30_000;

/// The recorded interactive case `name`.
fn recorded(name: &str) -> Json {
    let fixture = common::fixture("background/team-in-process-120x40.json");
    let cases = fixture["cases"].array();
    let found = cases.iter().find(|case| case["name"].str() == name);
    found.unwrap().clone()
}

/// The recorded screen after step `label` of `case`, each row over the ones before.
fn recorded_screen(case: &Json, label: &str) -> Vec<String> {
    let mut rows = vec![String::new(); 40];
    for step in case["steps"].array() {
        let changed = match &step["rows"] {
            Json::Object(changed) => changed,
            _ => unreachable!("rows"),
        };
        for (index, row) in changed {
            rows[index.parse::<usize>().unwrap()] = row.str().to_owned();
        }
        if step["label"].str() == label {
            return rows;
        }
    }
    panic!("no step {label}");
}

/// A reply for the lead's request that comes next.
fn lead(script: String) -> String {
    format!("@unless {MATE}\n@unless {CHILD}\n\n{script}")
}

/// A reply for the next request of the teammate whose task holds `marker`, sent `ms` after it.
fn mate(marker: &str, ms: u64, script: String) -> String {
    format!("@match {MATE}\n@match {marker}: report ready.\n@delay {ms}\n\n{script}")
}

/// As [`mate`], sent once the step labelled `after` has passed ([`Team::run_with`]).
fn mate_after(marker: &str, after: &str, script: String) -> String {
    format!("@match {MATE}\n@match {marker}: report ready.\n@hold {{passed}}/{after}\n\n{script}")
}

/// A reply for the sub-agent whose task holds `marker`.
fn child(marker: &str, script: String) -> String {
    format!("@match {CHILD}\n@match {marker}: report ready.\n\n{script}")
}

fn say(text: &str) -> String {
    text_script("msg_27", text)
}

fn call(id: &str, tool: &str, input: Value) -> String {
    tool_use_script("msg_27", id, tool, &input.to_string())
}

fn spawn(id: &str, marker: &str, name: &str) -> String {
    let worker = marker.split('_').nth(1).unwrap().to_lowercase();
    let worker = format!("Worker {}{}", worker[..1].to_uppercase(), &worker[1..]);
    let input = json!({"description": worker, "prompt": format!("{marker}: report ready."),
        "subagent_type": "general-purpose", "name": name});
    call(id, "Agent", input)
}

fn load() -> String {
    let input = json!({"query": "select:SendMessage,TaskStop"});
    call("toolu_ts", "ToolSearch", input)
}

fn send(id: &str, to: &str, summary: &str, message: &str) -> String {
    let input = json!({"to": to, "summary": summary, "message": message});
    call(id, "SendMessage", input)
}

/// A shell with teams on, its Workspace `ws` and the mock answering `queue`.
struct Team {
    probe: Probe,
    ws: PathBuf,
    mock: MockProvider,
}

impl Team {
    fn new(queue: &[String]) -> Team {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        fs::write(ws.join("note.txt"), "NOTE_CONTENT_27\n").unwrap();
        let dir = probe.dir("mock");
        let mut args = vec!["--target-tools".to_owned()];
        for (n, script) in queue.iter().enumerate() {
            let file = dir.join(format!("queue-{}.sse", n + 1));
            let passed = probe.dir("passed").to_string_lossy().into_owned();
            fs::write(&file, script.replace("{passed}", &passed)).unwrap();
            args.push("--queue-events".into());
            args.push(file.to_string_lossy().into_owned());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&dir, &args);
        Team { probe, ws, mock }
    }

    /// Launches the shell, runs `steps` after the composer is up, exits, and gives the capture
    /// with the body of every request that offered tools, and the probe whose folders last as
    /// long as it does.
    fn run(self, steps: Vec<Step>) -> (Capture, Vec<Value>, Probe) {
        self.run_with(&[], steps)
    }

    /// [`Team::run`] with the `options` after the Model.
    fn run_with(self, options: &[&str], steps: Vec<Step>) -> (Capture, Vec<Value>, Probe) {
        self.run_in(options, &[], steps)
    }

    /// [`Team::run_with`] and the `variables` in the environment.
    fn run_in(
        self,
        options: &[&str],
        variables: &[(&'static str, String)],
        steps: Vec<Step>,
    ) -> (Capture, Vec<Value>, Probe) {
        let mut all = vec![wait_for("composer", MODEL)];
        all.extend(steps);
        all.extend(exit_by_ctrl_c_twice());
        let mut env = vec![
            ("ANTHROPIC_BASE_URL", self.mock.base_url()),
            (VARIABLE, "1".into()),
        ];
        env.extend_from_slice(variables);
        let args: Vec<&str> = ["--model", MODEL].iter().chain(options).copied().collect();
        // Each step that passed leaves a file of its name, for the replies that wait for it.
        let passed = self.probe.dir("passed");
        let capture =
            (self.probe).launch_observed(&args, &self.ws, (120, 40), &all, &env, |record| {
                fs::write(passed.join(record["label"].str()), "").unwrap()
            });
        let requests = self.mock.finish();
        // Each body with the mock's time of its arrival.
        let bodies = requests
            .iter()
            .map(|r| {
                let mut body = serde_json::from_str::<Value>(r["bodyUtf8"].str()).unwrap();
                body["tMs"] = r["tMs"].integer().into();
                body
            })
            .filter(|body| body["tools"].is_array())
            .collect();
        assert_eq!(capture.exit_code(), 0);
        (capture, bodies, self.probe)
    }
}

/// The steps that leave a teammate's open view for the main conversation, by its row.
fn back() -> [Step; 2] {
    [keys("point-main", &["Down"]), keys("back", &["Enter"])]
}

/// The step that types `prompt` and submits it.
fn submit(label: &str, prompt: &str) -> [Step; 2] {
    [
        text(&format!("type-{label}"), prompt),
        keys(&format!("submit-{label}"), &["Enter"]),
    ]
}

/// The screen's rows after step `label`, trailing spaces cut.
fn screen(capture: &Capture, label: &str) -> Vec<String> {
    let rows = capture.screen(label)["rows"].array();
    rows.iter()
        .map(|row| row.str().trim_end().to_owned())
        .collect()
}

/// The screen after `label` holds the rows `block` one after another.
fn shows(capture: &Capture, label: &str, block: &[&str]) {
    let rows = screen(capture, label);
    let found = rows.windows(block.len()).any(|window| window == block);
    assert!(found, "{label}: {block:?} not in {rows:#?}");
}

fn lacks(capture: &Capture, label: &str, part: &str) {
    let rows = screen(capture, label);
    let found = rows.iter().any(|row| row.contains(part));
    assert!(!found, "{label}: {part:?} in {rows:#?}");
}

/// Row `n` of the recording's screen after `label`, checked to hold `part`: the rows the tests
/// compare come from it.
fn row_of(case: &Json, label: &str, part: &str) -> String {
    let rows = recorded_screen(case, label);
    let found = rows.iter().find(|row| row.contains(part));
    found
        .unwrap_or_else(|| panic!("{label}: no recorded row holds {part:?}: {rows:#?}"))
        .trim_end()
        .to_owned()
}

fn is_mate(body: &Value) -> bool {
    body["system"].to_string().contains(MATE)
}

fn is_child(body: &Value) -> bool {
    body["system"].to_string().contains(CHILD)
}

fn lead_requests(bodies: &[Value]) -> Vec<&Value> {
    bodies
        .iter()
        .filter(|b| !is_mate(b) && !is_child(b))
        .collect()
}

fn mate_requests<'a>(bodies: &'a [Value], marker: &str) -> Vec<&'a Value> {
    let marker = format!("{marker}: report ready.");
    let held = |b: &Value| b["messages"][0].to_string().contains(&marker);
    bodies.iter().filter(|b| is_mate(b) && held(b)).collect()
}

fn blocks(message: &Value) -> Vec<Value> {
    match &message["content"] {
        Value::String(text) => vec![json!({"type": "text", "text": text})],
        Value::Array(blocks) => blocks.clone(),
        _ => Vec::new(),
    }
}

/// The text of the conversation's messages of `role`, in order, one string a message.
fn said(body: &Value, role: &str) -> Vec<String> {
    let messages = body["messages"].as_array().unwrap();
    let text = |message: &Value| {
        let blocks = blocks(message);
        let texts: Vec<&str> = blocks.iter().filter_map(|b| b["text"].as_str()).collect();
        texts.join("\u{1f}")
    };
    messages
        .iter()
        .filter(|m| m["role"] == role)
        .map(text)
        .collect()
}

/// The content and error flag of the result of call `id` among the requests.
fn result(bodies: &[Value], id: &str) -> (String, bool) {
    let found = bodies
        .iter()
        .flat_map(|b| b["messages"].as_array().unwrap())
        .flat_map(blocks)
        .find(|b| b["type"] == "tool_result" && b["tool_use_id"] == id)
        .unwrap_or_else(|| panic!("no result of {id}"));
    let content = match &found["content"] {
        Value::String(text) => text.clone(),
        other => other[0]["text"].as_str().unwrap().to_owned(),
    };
    (content, found["is_error"] == true)
}

fn tool_names(body: &Value) -> Vec<&str> {
    let tools = body["tools"].as_array().unwrap();
    tools.iter().map(|t| t["name"].as_str().unwrap()).collect()
}

/// The idle notices the last message of the lead's request `body` carries.
fn notices(body: &Value) -> Vec<Value> {
    let said = said(body, "user");
    let last = said.last().unwrap();
    last.split("<teammate-message ")
        .skip(1)
        .filter_map(|message| {
            let body = message.split_once(">\n")?.1;
            serde_json::from_str(body.split_once("\n</teammate-message>")?.0).ok()
        })
        .collect()
}

/// t-life: a named call starts a teammate, listed under the footer; idle, it tells the lead,
/// which gets one Turn for it; a message wakes it with its history; /list-agents lists it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_teammate_tells_the_lead_it_is_idle_and_wakes_on_a_message() {
    let case = recorded("t-life");
    let shell = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 2_500, say("ALPHA-ONE")),
        lead(say("NOTED-ONE")),
        lead(load()),
        lead(send("toolu_send", "alpha", "next task", "SECOND_TASK_27")),
        lead(say("SENT-DONE")),
        mate("MATE_ALPHA", 2_500, say("ALPHA-TWO")),
        lead(say("NOTED-TWO")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for("running", "SPAWNED"));
    steps.push(wait_for_within("noted", "NOTED-ONE", WAIT));
    steps.push(wait_for_within("notice", "teammate started", WAIT));
    steps.extend(submit("again", "Send it again."));
    steps.push(wait_for_within("noted2", "NOTED-TWO", WAIT));
    steps.extend(submit("list", "/list-agents"));
    steps.push(wait_for("listed", "Teammates (1):"));
    // The first Ctrl+C stops the teammate, as it stops the sub-agents; the exit pair comes
    // once its window is over.
    steps.push(keys("ctrl-c", &["Ctrl+C"]));
    steps.push(wait_for("interrupted", "Background agents stopped"));
    steps.push(sleep("window", 2_000));
    let (capture, bodies, _probe) = shell.run(steps);

    // The row of a teammate that waits for mail goes with its stop
    // (teammate-view-tools-120x40.json, mate-idle-x-run-1).
    lacks(&capture, "interrupted", "◯ alpha");

    // The launch is its call alone, and the roster lists the teammate under the lead.
    shows(
        &capture,
        "running",
        &["● Agent(Worker Alpha)", "", "● SPAWNED"],
    );
    let main = row_of(&case, "running", "● main");
    let running = screen(&capture, "running");
    assert!(running.contains(&main), "{running:#?}");
    let listed = row_of(&case, "running", "◯ alpha");
    let name = listed
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == 's')
        .trim_end();
    assert!(
        running.iter().any(|row| row.starts_with(name)),
        "{running:#?}"
    );
    // Its end of Turn draws its notice, starts the lead's Turn and shows it idle.
    let finished = row_of(&case, "noted", "Teammate @alpha");
    let answer = row_of(&case, "noted", "ALPHA-ONE");
    shows(&capture, "noted", &[&finished, &answer, "", "● NOTED-ONE"]);
    let idle = row_of(&case, "noted", "◯ alpha");
    assert!(screen(&capture, "noted").contains(&idle), "{idle:?}");
    // The notice of the start waits behind the effort notice.
    let notice = row_of(&case, "noted", "teammate started");
    assert!(screen(&capture, "notice").contains(&notice), "{notice:?}");
    // With a teammate on the roster no completion row is drawn.
    lacks(&capture, "noted", "Worked for");
    lacks(&capture, "noted2", "Worked for");
    let second = row_of(&case, "noted2", "ALPHA-TWO");
    shows(&capture, "noted2", &[&finished, &second, "", "● NOTED-TWO"]);
    let heading = row_of(&case, "list", "Teammates (1):");
    let listed = row_of(&case, "list", "[idle]");
    let member = listed.split("started").next().unwrap();
    let rows = screen(&capture, "listed");
    let at = rows
        .iter()
        .position(|row| *row == heading)
        .expect("heading");
    assert!(rows[at + 1].starts_with(member), "{rows:#?}");

    // The launch's result and the teammate's first request.
    let (launched, error) = result(&bodies, "toolu_a");
    assert!(
        !error && launched.starts_with("Spawned successfully."),
        "{launched}"
    );
    let id = launched
        .lines()
        .find_map(|l| l.strip_prefix("agent_id: "))
        .unwrap();
    assert_eq!(id.len(), "aalpha-".len() + 16, "{id}");
    assert!(id.starts_with("aalpha-") && launched.contains("\nname: alpha\n"));
    let alpha = mate_requests(&bodies, "MATE_ALPHA");
    assert_eq!(alpha.len(), 2);
    let task = "<teammate-message teammate_id=\"team-lead\" summary=\"Worker Alpha\">\nMATE_ALPHA: report ready.\n</teammate-message>";
    assert!(
        said(alpha[0], "user")[0].ends_with(task),
        "{:?}",
        said(alpha[0], "user")
    );
    let tools = tool_names(alpha[0]);
    assert!(
        tools.contains(&"SendMessage") && tools.contains(&"Agent"),
        "{tools:?}"
    );
    assert!(!tools.contains(&"ListAgents") && !tools.contains(&"AskUserQuestion"));
    // The lead is not offered SendMessage until it loads it.
    let first = lead_requests(&bodies)[0];
    assert!(!tool_names(first).contains(&"SendMessage"));
    // The second Turn has the first one's history, then the message.
    assert_eq!(said(alpha[1], "assistant"), ["ALPHA-ONE"]);
    let next = "<teammate-message teammate_id=\"team-lead\" summary=\"next task\">\nSECOND_TASK_27\n</teammate-message>";
    assert_eq!(said(alpha[1], "user").last().unwrap(), next);
    // The lead hears of each idle turn once, with its reason and reply.
    let told: Vec<Vec<Value>> = lead_requests(&bodies).iter().map(|b| notices(b)).collect();
    let results: Vec<&str> = told
        .iter()
        .flatten()
        .filter_map(|n| n["result"].as_str())
        .collect();
    assert_eq!(results, ["ALPHA-ONE", "ALPHA-TWO"], "{told:?}");
    assert!(told
        .iter()
        .flatten()
        .all(|n| n["idleReason"] == "available" && n["from"] == "alpha"));
    let noted = lead_requests(&bodies)[2];
    let prompt = said(noted, "user").last().unwrap().clone();
    assert!(
        prompt.contains("<teammate-message teammate_id=\"alpha\" color=\"blue\">"),
        "{prompt}"
    );
    // The note after it is Ryuzi's own words (ADR 0025); its facts: not the user's, the
    // session's own permission settings, never the user's approval, refuse what was denied.
    for fact in [
        "not your user",
        "permission settings",
        "approval",
        "denied permission",
        "refuse",
    ] {
        assert!(prompt.contains(fact), "{fact}: {prompt}");
    }
    let (sent, _) = result(&bodies, "toolu_send");
    let sent: Value = serde_json::from_str(&sent).unwrap();
    assert_eq!(sent["success"], true);
    assert!(sent["message"]
        .as_str()
        .unwrap()
        .starts_with("Message sent to alpha's inbox."));
    assert_eq!(
        sent["routing"],
        json!({"sender": "team-lead", "target": "@alpha", "targetColor": "blue",
            "summary": "next task", "content": "SECOND_TASK_27"})
    );
}

/// t-busy: a busy teammate finishes its Turn before it reads its inbox, then takes both
/// messages in the order sent; the notice of the first Turn gives no reason.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_busy_teammate_reads_its_inbox_after_its_turn() {
    let read = call("toolu_read", "Read", json!({"file_path": "note.txt"}));
    let shell = Team::new(&[
        lead(load()),
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        mate_after("MATE_ALPHA", "sent", read),
        lead(send("toolu_s1", "alpha", "first note", "BUSY_ONE_27")),
        lead(send("toolu_s2", "alpha", "second note", "BUSY_TWO_27")),
        lead(call("toolu_list", "ListAgents", json!({}))),
        lead(say("SENT-DONE")),
        mate("MATE_ALPHA", 1_000, say("ALPHA-ONE")),
        lead(say("NOTED-ONE")),
        // The first notice has had its own Turn by then.
        mate_after("MATE_ALPHA", "noted-one", say("ALPHA-TWO")),
        lead(say("NOTED-TWO")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for("sent", "SENT-DONE"));
    steps.push(wait_for_within("noted-one", "NOTED-ONE", WAIT));
    steps.push(wait_for_within("noted", "NOTED-TWO", WAIT));
    let (capture, bodies, _) = shell.run(steps);
    // A send that reached its inbox leaves no row.
    lacks(&capture, "sent", "inbox");

    let alpha = mate_requests(&bodies, "MATE_ALPHA");
    assert_eq!(alpha.len(), 3);
    // The lead went on while the teammate's first reply was held: its whole Turn was sent
    // before the teammate's next request.
    let last = lead_requests(&bodies)
        .into_iter()
        .find(|b| b.to_string().contains("Teammates (1):"))
        .expect("the listing's request");
    assert!(last["tMs"].as_i64() < alpha[1]["tMs"].as_i64());
    assert!(
        !alpha[1].to_string().contains("BUSY_ONE_27"),
        "read while busy"
    );
    let both = "<teammate-message teammate_id=\"team-lead\" summary=\"first note\">\nBUSY_ONE_27\n</teammate-message>\n\n<teammate-message teammate_id=\"team-lead\" summary=\"second note\">\nBUSY_TWO_27\n</teammate-message>";
    assert_eq!(said(alpha[2], "user").last().unwrap(), both);
    assert!(said(alpha[2], "assistant").contains(&"ALPHA-ONE".to_owned()));
    let told: Vec<Value> = lead_requests(&bodies)
        .iter()
        .flat_map(|b| notices(b))
        .collect();
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[0]["result"], "ALPHA-ONE");
    assert_eq!(told[0].get("idleReason"), None);
    assert_eq!(told[1]["idleReason"], "available");
    let (listing, _) = result(&bodies, "toolu_list");
    assert!(listing.contains("Teammates (1):\n  alpha ["), "{listing}");
    assert!(
        listing.contains("\u{b7}  general-purpose  \u{b7}  running"),
        "{listing}"
    );
}

/// t-nofork and t-names: the roster is flat and a teammate's sub-agents run within their calls;
/// a second teammate of a name is numbered; a reserved name is refused.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_teammate_starts_no_teammate_and_nothing_in_the_background() {
    let agent = |id: &str, marker: &str, more: Value| {
        let mut input = json!({"description": "Worker", "prompt": format!("{marker}: report ready."),
            "subagent_type": "general-purpose"});
        input
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        call(id, "Agent", input)
    };
    let shell = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(spawn("toolu_b", "MATE_BETA", "alpha")),
        lead(spawn("toolu_c", "MATE_GAMMA", "team-lead")),
        lead(say("SPAWNED")),
        mate(
            "MATE_ALPHA",
            1_000,
            agent("toolu_named", "MATE_EPSILON", json!({"name": "beta"})),
        ),
        mate(
            "MATE_ALPHA",
            0,
            agent("toolu_bg", "MATE_GAMMA", json!({"run_in_background": true})),
        ),
        mate(
            "MATE_ALPHA",
            0,
            agent(
                "toolu_sync",
                "MATE_DELTA",
                json!({"run_in_background": false}),
            ),
        ),
        child("MATE_DELTA", say("DELTA-ONE")),
        mate("MATE_ALPHA", 0, say("ALPHA-ONE")),
        mate("MATE_BETA", 8_000, say("BETA-ONE")),
        lead(say("NOTED-ONE")),
        lead(say("NOTED-TWO")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for("running", "SPAWNED"));
    steps.push(wait_for_within("two", "teammates started", WAIT));
    steps.push(wait_for_within("noted", "NOTED-TWO", WAIT));
    let (capture, bodies, _) = shell.run(steps);

    let case = recorded("t-names");
    let running = screen(&capture, "running");
    for name in ["◯ alpha ", "◯ alpha-2 "] {
        let recorded = row_of(&case, "running", name);
        let start = &recorded[..recorded.find("Worker").unwrap()];
        assert!(
            running.iter().any(|row| row.starts_with(start)),
            "{start:?}: {running:#?}"
        );
    }
    let two = row_of(&case, "running", "teammates started");
    assert!(screen(&capture, "two").contains(&two), "{two:?}");
    // The refused name leaves its row under the calls before it.
    let invalid = row_of(&case, "running", "Invalid tool parameters");
    assert!(running.contains(&invalid), "{invalid:?}: {running:#?}");
    // Nothing but the two teammates is on the roster.
    let noted = screen(&capture, "noted");
    let roster = noted.iter().filter(|row| row.contains('◯')).count();
    assert_eq!(roster, 2, "{noted:#?}");

    assert!(result(&bodies, "toolu_b").0.contains("\nname: alpha-2\n"));
    let (refused, error) = result(&bodies, "toolu_c");
    assert!(
        error && refused.starts_with("<tool_use_error>InputValidationError:"),
        "{refused}"
    );
    // The comparator's first sentences; the guidance after them is Ryuzi's own.
    let (nested, error) = result(&bodies, "toolu_named");
    assert!(error, "{nested}");
    assert!(nested
        .starts_with("Teammates cannot spawn other teammates \u{2014} the team roster is flat."));
    let (background, error) = result(&bodies, "toolu_bg");
    assert!(error, "{background}");
    assert!(background.starts_with("In-process teammates cannot spawn background agents."));
    // The unnamed call runs within the call and hands its reply back.
    let (sync, error) = result(&bodies, "toolu_sync");
    assert!(!error && sync.contains("DELTA-ONE"), "{sync}");
    let children = bodies.iter().filter(|b| is_child(b)).count();
    assert_eq!(children, 1, "the refused calls started nothing");
    assert!(mate_requests(&bodies, "MATE_EPSILON").is_empty());
}

/// t-kill: x on a running teammate stops it with no notice to the lead, and the completion row
/// that waited for it comes.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn x_stops_a_running_teammate_without_a_notice() {
    let case = recorded("t-kill");
    let shell = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 25_000, say("ALPHA-ONE")),
        lead(say("UNEXPECTED")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for("running", "SPAWNED"));
    steps.push(keys("down-1", &["Down"]));
    steps.push(keys("down-2", &["Down"]));
    steps.push(keys("x", &["x"]));
    steps.push(wait_gone("gone", "◯ alpha"));
    let (capture, bodies, _) = shell.run(steps);

    lacks(&capture, "running", "Worked for");
    let selected = screen(&capture, "down-2");
    assert!(
        selected.iter().any(|row| row.starts_with("❯ ◯ alpha")),
        "{selected:#?}"
    );
    let stopped = screen(&capture, "x");
    let hint = row_of(&case, "x", "x to clear");
    assert!(stopped.contains(&hint), "{hint:?}: {stopped:#?}");
    let row = row_of(&case, "x", "stopped");
    let start = row.split("stopped").next().unwrap().trim_end();
    assert!(
        stopped
            .iter()
            .any(|r| r.starts_with(start) && r.contains("stopped · ")),
        "{stopped:#?}"
    );
    assert!(
        stopped.iter().any(|r| r.starts_with("✻ Worked for ")),
        "{stopped:#?}"
    );
    lacks(&capture, "gone", "UNEXPECTED");
    assert_eq!(
        lead_requests(&bodies).len(),
        2,
        "no notice reached the lead"
    );
}

/// t-stop: TaskStop stops an idle teammate by name. A message to it afterwards starts it again
/// from its history, under the same agent ID, name and colour, with the message as its next prompt.
/// The count of prior messages is Ryuzi's own: the comparator counts the entries of its records.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_stopped_teammate_resumes_on_a_message() {
    let shell = Team::new(&[
        lead(load()),
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 1_000, say("ALPHA-ONE")),
        lead(say("NOTED-ONE")),
        lead(call("toolu_stop", "TaskStop", json!({"task_id": "alpha"}))),
        // Time for the shell to show the emptied roster before the teammate is back on it.
        format!(
            "@delay 3000\n{}",
            lead(send("toolu_send", "alpha", "next task", "AFTER_STOP_27"))
        ),
        lead(call("toolu_list", "ListAgents", json!({}))),
        lead(say("STOPPED-DONE")),
        mate("MATE_ALPHA", 3_000, say("ALPHA-TWO")),
        lead(say("EXTRA-1")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("noted", "NOTED-ONE", WAIT));
    steps.extend(submit("stop", "Stop it."));
    steps.push(wait_gone("gone", "◯ alpha"));
    steps.push(wait_for_within("stopped", "STOPPED-DONE", WAIT));
    steps.push(wait_for_within("extra", "EXTRA-1", WAIT));
    steps.push(wait_for_within("notice", "2 teammates started", WAIT));
    steps.extend(submit("list", "/list-agents"));
    steps.push(wait_for("listed", "Teammates (1):"));
    steps.push(keys("ctrl-c", &["Ctrl+C"]));
    steps.push(wait_for("interrupted", "Background agents stopped"));
    steps.push(sleep("window", 2_000));
    let (capture, bodies, _probe) = shell.run(steps);

    let case = recorded("t-stop");
    let rows = screen(&capture, "extra");
    let at = |what: &str| {
        let found = rows.iter().position(|row| row.contains(what));
        found.unwrap_or_else(|| panic!("{what:?} not in {rows:#?}"))
    };
    let called = at("Worker Alpha · stopped");
    assert_eq!(rows[called - 1], row_of(&case, "stopped", "● Stop Task"));
    assert_eq!(rows[called], row_of(&case, "stopped", "· stopped"));
    // The completion row that waited for the teammate comes under the call's rows, and the
    // answer of the send under it.
    let waited = called + 2;
    assert!(rows[waited].starts_with("✻ Worked for "), "{rows:#?}");
    // The words of the answer with Ryuzi's count in the place of the recorded one, which may
    // break the row at another word.
    let joined = |first: &str, second: &str| format!("{} {}", first.trim_end(), second.trim());
    let first = row_of(&case, "stopped", "was not running; resumed it");
    let second = row_of(&case, "stopped", "as its next prompt.");
    let answer = joined(&first, &second).replacen(" 11 prior ", " 2 prior ", 1);
    assert_eq!(joined(&rows[waited + 1], &rows[waited + 2]), answer);
    // One blank row over the team's mail, where the recording has two (R62's gap).
    let mate = |what: &str| row_of(&case, "stopped", what);
    let below = [
        String::new(),
        "● STOPPED-DONE".into(),
        String::new(),
        mate("Teammate @alpha"),
        mate("ALPHA-TWO"),
        String::new(),
        "● EXTRA-1".into(),
    ];
    assert_eq!(rows[waited + 3..][..below.len()], below, "{rows:#?}");
    // Its row is back, and both of its starts are counted.
    assert!(
        rows.contains(&row_of(&case, "stopped", "◯ alpha")),
        "{rows:#?}"
    );
    let notice = row_of(&case, "stop", "teammates started");
    assert!(screen(&capture, "notice").contains(&notice), "{notice:?}");
    let listed = row_of(&case, "list", "[idle]");
    // The whole row but its age: a teammate started again is listed without its type.
    let member = listed.split_inclusive("started").next().unwrap();
    let list = screen(&capture, "listed");
    assert!(list.iter().any(|row| row.starts_with(member)), "{list:#?}");

    let (stopped, error) = result(&bodies, "toolu_stop");
    assert!(!error, "{stopped}");
    let stopped: Value = serde_json::from_str(&stopped).unwrap();
    let task = stopped["task_id"].as_str().unwrap();
    assert!(task.len() == 9 && task.starts_with('t'), "{task}");
    assert_eq!(
        stopped,
        json!({"message": format!("Successfully stopped task: {task} (Worker Alpha)"),
            "task_id": task, "task_type": "in_process_teammate", "command": "Worker Alpha"})
    );
    let (launched, _) = result(&bodies, "toolu_a");
    let mut lines = launched.lines();
    let id = lines.find_map(|l| l.strip_prefix("agent_id: ")).unwrap();
    let (sent, error) = result(&bodies, "toolu_send");
    assert!(!error, "{sent}");
    let sent: Value = serde_json::from_str(&sent).unwrap();
    let reference = sent["pin"]["ref"].as_str().expect("a short ref").to_owned();
    assert_eq!(
        sent,
        json!({"success": true,
            "message": "Teammate \"alpha\" was not running; resumed it as an in-process teammate \
                        with 2 prior messages and your message as its next prompt.",
            "pin": {"id": id, "name": "alpha", "ref": reference}})
    );
    let (list, _) = result(&bodies, "toolu_list");
    assert!(
        list.contains(&format!("alpha [{reference}]  ·  running  ·  started ")),
        "{list}"
    );
    // Its next request holds its history and then the message, under its own description.
    let alpha = mate_requests(&bodies, "MATE_ALPHA");
    assert_eq!(alpha.len(), 2);
    assert_eq!(said(alpha[1], "assistant"), ["ALPHA-ONE"]);
    assert_eq!(
        said(alpha[1], "user").last().unwrap(),
        "<teammate-message teammate_id=\"team-lead\" summary=\"Worker Alpha\">\nAFTER_STOP_27\n\
         </teammate-message>"
    );
    // The lead hears of no stop, and of the end of the resumed Turn as of any other.
    let told: Vec<Value> = (lead_requests(&bodies).iter())
        .flat_map(|body| notices(body))
        .collect();
    let results: Vec<&str> = told.iter().filter_map(|n| n["result"].as_str()).collect();
    assert_eq!(results, ["ALPHA-ONE", "ALPHA-TWO"], "{told:?}");
}

/// t-perms: a teammate's calls follow the session's rules and it asks in the lead's dialog; a
/// refusal ends that call alone.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_teammates_calls_follow_the_sessions_permissions() {
    let case = recorded("t-perms");
    let write = |id: &str, file: &str| {
        call(
            id,
            "Write",
            json!({"file_path": file, "content": "MADE_27\n"}),
        )
    };
    let shell = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate(
            "MATE_ALPHA",
            500,
            call("toolu_deny", "Read", json!({"file_path": "secret.txt"})),
        ),
        mate("MATE_ALPHA", 0, write("toolu_write", "made.txt")),
        mate("MATE_ALPHA", 0, write("toolu_write2", "made2.txt")),
        mate("MATE_ALPHA", 0, say("ALPHA-ONE")),
        lead(say("NOTED-ONE")),
    ]);
    fs::write(shell.ws.join("secret.txt"), "SECRET_27\n").unwrap();
    let settings = shell.ws.join(".ryuzi");
    fs::create_dir_all(&settings).unwrap();
    fs::write(
        settings.join("settings.local.json"),
        r#"{"permissions":{"deny":["Read(secret.txt)"]}}"#,
    )
    .unwrap();
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("asked", "create made.txt?", WAIT));
    steps.push(keys("yes", &["Enter"]));
    steps.push(wait_for_within("asked-2", "create made2.txt?", WAIT));
    steps.push(keys("no", &["Escape"]));
    steps.push(wait_for_within("noted", "NOTED-ONE", WAIT));
    let ws = shell.ws.clone();
    let (capture, bodies, _probe) = shell.run(steps);

    let title = row_of(&case, "asked", "from the alpha agent");
    assert!(screen(&capture, "asked").contains(&title), "{title:?}");
    let (written, _) = result(&bodies, "toolu_write");
    assert!(ws.join("made.txt").is_file(), "{written}");
    assert!(!ws.join("made2.txt").exists());
    let (denied, error) = result(&bodies, "toolu_deny");
    assert!(error && !denied.contains("SECRET_27"), "{denied}");
    let (refused, error) = result(&bodies, "toolu_write2");
    assert!(
        error && refused.starts_with("Permission for this tool use was denied."),
        "{refused}"
    );
    // The teammate went on after the refusal.
    assert_eq!(mate_requests(&bodies, "MATE_ALPHA").len(), 4);
}

/// A type that names a mode starts a teammate, which runs in the Session's mode all the same: one
/// that names acceptEdits asks before it writes in the default mode, and one that names plan writes
/// without a question where the Session accepts edits. Neither gets the skill its type names
/// (chunk-azkw7jhh.js, `dt`, read from source, not measured).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_teammate_runs_in_the_sessions_mode_whatever_its_type_names() {
    for (session, named) in [("default", "acceptEdits"), ("acceptEdits", "plan")] {
        let input = json!({"description": "Worker Alpha", "prompt": "MATE_ALPHA: report ready.",
            "subagent_type": "moded", "name": "alpha"});
        let write = json!({"file_path": "made.txt", "content": "MADE_27\n"});
        let shell = Team::new(&[
            lead(call("toolu_a", "Agent", input)),
            lead(say("SPAWNED")),
            mate("MATE_ALPHA", 500, call("toolu_write", "Write", write)),
            mate("MATE_ALPHA", 0, say("ALPHA-ONE")),
            lead(say("NOTED-ONE")),
        ]);
        let skill = shell.ws.join(".ryuzi/skills/mate-skill");
        fs::create_dir_all(&skill).unwrap();
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: mate-skill\ndescription: D\n---\nMATE_SKILL_BODY\n",
        )
        .unwrap();
        let types = json!({"moded": {"description": "D", "prompt": "MODED_PROMPT",
            "permissionMode": named, "skills": ["mate-skill"]}});
        let mut steps = Vec::new();
        steps.extend(submit("go", "Run the team probe."));
        if session == "default" {
            steps.push(wait_for_within("asked", "create made.txt?", WAIT));
            steps.push(keys("yes", &["Enter"]));
        }
        steps.push(wait_for_within("noted", "NOTED-ONE", WAIT));
        let ws = shell.ws.clone();
        let types = types.to_string();
        let options = ["--permission-mode", session, "--agents", &types];
        let (_, bodies, _probe) = shell.run_with(&options, steps);
        let (written, error) = result(&bodies, "toolu_write");
        assert!(
            !error && ws.join("made.txt").is_file(),
            "{session}: {written}"
        );
        let mate = mate_requests(&bodies, "MATE_ALPHA");
        assert_eq!(mate.len(), 2, "{session}");
        let first = mate[0].to_string();
        assert!(first.contains("MODED_PROMPT"), "{session}: {first}");
        assert!(!first.contains("MATE_SKILL_BODY"), "{session}: {first}");
    }
}

/// t-view: a teammate's view shows its task and what was said; a line typed there is its next
/// prompt, as written.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_line_typed_in_a_teammates_view_reaches_it() {
    let case = recorded("t-view");
    let shell = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 500, say("ALPHA-ONE")),
        lead(say("NOTED-ONE")),
        mate("MATE_ALPHA", 1_000, say("ALPHA-TWO")),
        lead(say("NOTED-TWO")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("noted", "NOTED-ONE", WAIT));
    steps.push(keys("down-1", &["Down"]));
    steps.push(keys("down-2", &["Down"]));
    steps.push(keys("enter", &["Enter"]));
    steps.push(wait_for("view", "Message @alpha…"));
    steps.extend(submit("sent", "USER_NOTE_27"));
    steps.push(wait_for_within("answered", "ALPHA-TWO", WAIT));
    steps.extend(back());
    steps.push(wait_for_within("noted2", "NOTED-TWO", WAIT));
    let (capture, bodies, _) = shell.run(steps);

    let view = screen(&capture, "view");
    for part in [
        "Viewing @alpha",
        "Message from @team-lead",
        "● ALPHA-ONE",
        "Message @alpha…",
    ] {
        let row = row_of(&case, "view", part);
        assert!(view.contains(&row), "{row:?}: {view:#?}");
    }
    let rule = row_of(&case, "view", "@alpha ─");
    assert!(view.contains(&rule), "{rule:?}: {view:#?}");
    let answered = row_of(&case, "answered", "USER_NOTE_27");
    shows(&capture, "answered", &[&answered, "", "● ALPHA-TWO"]);
    lacks(&capture, "noted2", "Viewing @alpha");
    let alpha = mate_requests(&bodies, "MATE_ALPHA");
    assert_eq!(said(alpha[1], "user").last().unwrap(), "USER_NOTE_27");
    // The line is the teammate's alone.
    assert!(lead_requests(&bodies)
        .iter()
        .all(|b| !b.to_string().contains("USER_NOTE_27")));
}

/// The mode the shell runs a teammate in (ticket 70;
/// fixtures/background/teammate-mode-120x40.json), each recorded launch with its setting and
/// option: the option goes before the setting, and the default is in-process. Ryuzi has no pane
/// host, so `tmux` and `iterm2` fail the named call as the comparator fails it without theirs,
/// and nothing starts. The recorded `t-bogus` opens the comparator's settings warning first,
/// which is F09's; its teammate runs in the process, as here.
#[test]
#[ignore = "builds the capture harness and needs the inbox Windows console host"]
fn the_teammate_mode_option_and_setting_choose_how_a_named_call_runs() {
    let fixture = common::fixture("background/teammate-mode-120x40.json");
    let mut offered = None;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let started = matches!(case["expect"]["teammateStarted"], Json::Bool(true));
        let mut queue = vec![
            lead(spawn("toolu_f70_a", "MATE_ALPHA", "alpha")),
            mate("MATE_ALPHA", 1500, say("ALPHA-ONE")),
            lead(say("LEAD-DONE")),
        ];
        if started {
            queue.push(lead(say("NOTED-ONE")));
        }
        let team = Team::new(&queue);
        if let Some(mode) = case.get("userSettings") {
            let mode = mode["teammateMode"].str();
            team.probe
                .write_settings(&json!({"teammateMode": mode}).to_string());
        }
        let options: Vec<&str> = case["args"].array().iter().skip(2).map(Json::str).collect();
        let mut steps = submit("go", "Run the team probe.").to_vec();
        steps.push(wait_for(
            "done",
            if started { "NOTED-ONE" } else { "LEAD-DONE" },
        ));
        steps.push(sleep("settled", 500));
        let (capture, bodies, _probe) = team.run_with(&options, steps);

        let (answer, error) = result(&bodies, "toolu_f70_a");
        let recorded = case["expect"]["agentResult"]["content"].str();
        let first = recorded.split_inclusive('.').next().unwrap();
        assert!(answer.starts_with(first), "{name}: {answer}");
        assert_eq!(error, !started, "{name}: {answer}");
        assert_eq!(
            !mate_requests(&bodies, "MATE_ALPHA").is_empty(),
            started,
            "{name}"
        );
        let lead_count = case["expect"]["leadRequests"].array().len();
        assert_eq!(lead_requests(&bodies).len(), lead_count, "{name}");
        // The mode changes neither the offer nor the call: only its result.
        let tools: Vec<String> = tool_names(lead_requests(&bodies)[0])
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert_eq!(offered.get_or_insert(tools.clone()), &tools, "{name}");
        if started {
            lacks(&capture, "settled", "Error:");
        } else {
            // The row under the call holds the refusal, as wide as the screen lets it.
            let rows = screen(&capture, "settled");
            let at = rows
                .iter()
                .position(|row| row.ends_with("Agent(Worker Alpha)"))
                .unwrap_or_else(|| panic!("{name}: {rows:#?}"));
            let shown = rows[at + 1..at + 4].join(" ");
            let shown = shown.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                shown.contains(&format!("Error: {first}")),
                "{name}: {rows:#?}"
            );
        }
    }
}

/// The recorded case `name` of interrupted Turns and summarized histories.
fn interrupted(name: &str) -> Json {
    let fixture = common::fixture("background/team-interrupt-120x40.json");
    let cases = fixture["cases"].array();
    let found = cases.iter().find(|case| case["name"].str() == name);
    found.unwrap().clone()
}

/// Opens the view of the first teammate and waits until it shows `seen`.
fn view(seen: &str) -> [Step; 4] {
    [
        keys("down-1", &["Down"]),
        keys("down-2", &["Down"]),
        keys("enter", &["Enter"]),
        wait_for_within("view", seen, WAIT),
    ]
}

/// t-escape: in the view of a teammate at work the first Escape drops the pointer and the next one
/// interrupts its Turn alone. It stays on the team, idle, a further Escape does nothing, the lead is
/// told that it was interrupted, and the line typed then starts a Turn with its history.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn escape_in_a_teammates_view_interrupts_its_turn() {
    let read = call("toolu_read", "Read", json!({"file_path": "note.txt"}));
    let case = interrupted("t-escape");
    let shell = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 0, read),
        mate("MATE_ALPHA", 60_000, say("NEVER_97")),
        lead(say("NOTED-ONE")),
        mate("MATE_ALPHA", 500, say("ALPHA-TWO")),
        lead(say("NOTED-TWO")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("started", "◯ alpha", WAIT));
    steps.extend(view("Read 1 file"));
    steps.push(keys("drop", &["Escape"]));
    steps.push(wait_for("dropped", "? for shortcuts"));
    steps.push(keys("escape", &["Escape"]));
    steps.push(wait_for("interrupted", "Interrupted ·"));
    steps.push(wait_for("idle", "  idle"));
    steps.push(keys("again", &["Escape"]));
    steps.extend(submit("typed", "TYPED_97"));
    steps.push(wait_for_within("answered", "● ALPHA-TWO", WAIT));
    steps.extend(back());
    steps.push(wait_for_within("noted2", "NOTED-TWO", WAIT));
    let (capture, bodies, _probe) = shell.run(steps);

    // The recorded rows under the message that started the Turn, on the same rows.
    let ours = |row: &String| row.replace("Claude", "Ryuzi");
    let recording = recorded_screen(&case, "typed");
    let expected: Vec<String> = recording[10..20].iter().map(ours).collect();
    let shown = screen(&capture, "answered");
    assert_eq!(shown[10..20], expected, "{shown:#?}");
    let viewed = recorded_screen(&case, "idle");
    let idle = screen(&capture, "idle");
    for part in ["Viewing @alpha", "? for shortcuts", "● alpha"] {
        let row = viewed.iter().find(|row| row.contains(part)).unwrap();
        assert!(idle.contains(row), "{row:?} not in {idle:#?}");
    }
    shows(&capture, "noted2", &["● Teammate @alpha was interrupted"]);
    shows(
        &capture,
        "noted2",
        &["● Teammate @alpha finished", "  ALPHA-TWO"],
    );

    let alpha = mate_requests(&bodies, "MATE_ALPHA");
    assert_eq!(alpha.len(), 3);
    let texts = said(alpha[2], "user").join("\u{1f}");
    let after = "\u{1f}[Request interrupted by user]\n\u{1f}TYPED_97";
    assert!(texts.ends_with(after), "{texts:?}");
    assert!(result(&bodies, "toolu_read").0.contains("NOTE_CONTENT_27"));
    let told: Vec<Value> = (lead_requests(&bodies).iter())
        .flat_map(|body| notices(body))
        .collect();
    let reasons: Vec<&str> = (told.iter())
        .filter_map(|notice| notice["idleReason"].as_str())
        .collect();
    assert_eq!(reasons, ["interrupted", "available"], "{told:?}");
    assert_eq!(told[0].get("result"), None, "{told:?}");
}

/// t-escape-tool: Escape while a command of a teammate's runs ends the command with the Turn. Its
/// result says that it was stopped, no text of an interrupt follows, and the view says once that
/// the Turn was interrupted: in the rows of the call, whose seconds the comparator counts on.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn escape_in_a_teammates_view_stops_its_command() {
    let command = "ping -n 60 127.0.0.1 > /dev/null; echo NEVER_97";
    let input = json!({"command": command, "description": "Wait"});
    let shell = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 0, call("toolu_cmd", "Bash", input)),
        lead(say("NOTED-ONE")),
        mate("MATE_ALPHA", 500, say("ALPHA-TWO")),
        lead(say("NOTED-TWO")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("started", "◯ alpha", WAIT));
    steps.extend(view("Running 1 shell command"));
    steps.push(keys("drop", &["Escape"]));
    steps.push(wait_for("dropped", "? for shortcuts"));
    steps.push(keys("escape", &["Escape"]));
    steps.push(wait_for("interrupted", "Interrupted ·"));
    steps.push(wait_for("idle", "  idle"));
    steps.extend(submit("typed", "TYPED_97"));
    steps.push(wait_for_within("answered", "● ALPHA-TWO", WAIT));
    steps.extend(back());
    steps.push(wait_for_within("noted2", "NOTED-TWO", WAIT));
    let (capture, bodies, _probe) = shell.run_with(&["--allowedTools", "Bash"], steps);

    let idle = screen(&capture, "idle");
    let row = "Interrupted · What should Ryuzi do instead?";
    let told = idle.iter().filter(|shown| shown.ends_with(row)).count();
    assert_eq!(told, 1, "{idle:#?}");
    lacks(&capture, "idle", "Running 1 shell command");
    let alpha = mate_requests(&bodies, "MATE_ALPHA");
    assert_eq!(alpha.len(), 2);
    let (result, failed) = result(&bodies, "toolu_cmd");
    let refused = "The user doesn't want to proceed with this tool use.";
    assert!(failed && result.starts_with(refused), "{result}");
    let texts = said(alpha[1], "user").join("\u{1f}");
    assert!(texts.ends_with("TYPED_97"), "{texts:?}");
    assert!(
        !texts.contains("[Request interrupted by user]"),
        "{texts:?}"
    );
}

/// t-compact-view: a line typed to a teammate whose last reply reported a history past the limit
/// waits for the summary of that history, under it and with no spinner row; then the view starts
/// at the summary, and the request holds the summary and the line alone.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_teammates_long_history_is_summarized_between_its_turns() {
    let case = interrupted("t-compact-view");
    let long = say("HISTORY_97").replace("\"input_tokens\":12", "\"input_tokens\":100000");
    assert_ne!(long, say("HISTORY_97"));
    let read = call("toolu_read", "Read", json!({"file_path": "note.txt"}));
    let summary = say("<summary>\nSUMMARY_97 of MATE_ALPHA: report ready.\n</summary>");
    let shell = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 0, read),
        mate("MATE_ALPHA", 0, long),
        lead(say("NOTED-ONE")),
        mate("MATE_ALPHA", 6_000, summary),
        mate("MATE_ALPHA", 500, say("ALPHA-TWO")),
        lead(say("NOTED-TWO")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("noted", "NOTED-ONE", WAIT));
    steps.extend(view("● HISTORY_97"));
    steps.extend(submit("typed", "TYPED_97"));
    steps.push(wait_for("compacting", "❯ TYPED_97"));
    steps.push(wait_for_within(
        "compacted",
        "∷ Conversation compacted",
        WAIT,
    ));
    steps.push(wait_for_within("answered", "● ALPHA-TWO", WAIT));
    steps.push(wait_for("idle", "  idle"));
    // In the view the first Ctrl+C would stop the teammate.
    steps.extend(back());
    let window = [("RYUZI_AUTO_COMPACT_WINDOW", "100000".to_owned())];
    let (capture, bodies, _probe) = shell.run_in(&[], &window, steps);

    let compacting = recorded_screen(&case, "compacting");
    let shown = screen(&capture, "compacting");
    assert_eq!(shown[10..18], compacting[10..18], "{shown:#?}");
    assert!(
        shown.iter().any(|row| row.ends_with("  idle")),
        "{shown:#?}"
    );
    let done = recorded_screen(&case, "done");
    let shown = screen(&capture, "idle");
    assert_eq!(shown[8..18], done[8..18], "{shown:#?}");

    let alpha = mate_requests(&bodies, "MATE_ALPHA");
    // Its summary names its task, by which the mock and this test know it.
    let [_, _, asked, after] = &alpha[..] else {
        panic!("{} requests", alpha.len());
    };
    assert_eq!(said(asked, "assistant").last().unwrap(), "HISTORY_97");
    assert!(!asked["messages"].to_string().contains("TYPED_97"));
    let texts = said(after, "user").join("\u{1f}");
    assert!(texts.contains("SUMMARY_97"), "{texts:?}");
    assert!(texts.ends_with("\u{1f}TYPED_97"), "{texts:?}");
    assert!(said(after, "assistant").is_empty(), "{after}");
}

/// The recorded shutdown case `name`.
fn shutdown(name: &str) -> Json {
    let fixture = common::fixture("background/team-shutdown-120x40.json");
    let cases = fixture["cases"].array();
    let found = cases.iter().find(|case| case["name"].str() == name);
    found.unwrap().clone()
}

/// The rows of the one frame on the recorded screen after `label` of the shutdown case `name`.
fn recorded_frame(name: &str, label: &str) -> Vec<String> {
    let rows = recorded_screen(&shutdown(name), label);
    let top = rows.iter().position(|row| row.starts_with('╭')).unwrap();
    let height = rows[top..].iter().position(|row| row.starts_with('╰'));
    let frame = rows[top..=top + height.unwrap()].iter();
    frame.map(|row| row.trim_end().to_owned()).collect()
}

/// The lead's request that the teammate `to` shut down.
fn ask(id: &str, to: &str) -> String {
    let message = json!({"type": "shutdown_request", "reason": "DONE_69"});
    call(id, "SendMessage", json!({"to": to, "message": message}))
}

/// A teammate's answer to the request it was sent, which the mock names.
fn answer(id: &str, approve: bool, reason: Option<&str>) -> String {
    let mut message = json!({"type": "shutdown_response", "request_id": "{{shutdown_id}}",
        "approve": approve});
    if let Some(reason) = reason {
        message["reason"] = reason.into();
    }
    call(
        id,
        "SendMessage",
        json!({"to": "team-lead", "message": message}),
    )
}

/// t-approve and t-peer: an approved teammate makes no further request and leaves the roster. Its
/// approval draws no row; while another teammate remains, a later Turn draws that it stopped.
/// Once none is left, the completion row that waited is drawn.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_approved_shutdown_removes_the_teammate() {
    let frame = recorded_frame("t-peer", "end");
    let team = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED-A")),
        mate("MATE_ALPHA", 500, say("ALPHA-ONE")),
        lead(say("NOTED-A")),
        lead(spawn("toolu_b", "MATE_BETA", "beta")),
        lead(say("SPAWNED-B")),
        mate("MATE_BETA", 500, say("BETA-ONE")),
        lead(say("NOTED-B")),
        lead(load()),
        lead(ask("toolu_ask_a", "alpha")),
        lead(say("ASKED-A")),
        mate("MATE_ALPHA", 1_500, answer("toolu_yes_a", true, None)),
        lead(say("HEARD-A")),
        lead(say("HEARD-GONE")),
        lead(ask("toolu_ask_b", "beta")),
        lead(say("ASKED-B")),
        mate("MATE_BETA", 1_500, answer("toolu_yes_b", true, None)),
        lead(say("HEARD-B")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("noted-a", "NOTED-A", WAIT));
    steps.extend(submit("beta", "Start beta."));
    steps.push(wait_for_within("noted-b", "NOTED-B", WAIT));
    steps.extend(submit("shut-a", "Shut alpha down."));
    steps.push(wait_for_within("gone-a", "HEARD-GONE", WAIT));
    steps.push(sleep("settle-a", 1_500));
    steps.extend(submit("shut-b", "Shut beta down."));
    steps.push(wait_for_within("gone-b", "HEARD-B", WAIT));
    steps.push(sleep("settle-b", 1_500));
    steps.extend(submit("list", "/list-agents"));
    steps.push(wait_for("listed", "This session"));
    let (capture, bodies, _probe) = team.run(steps);

    let frame: Vec<&str> = frame.iter().map(String::as_str).collect();
    shows(&capture, "settle-a", &frame);
    lacks(&capture, "settle-a", "Message from @");
    lacks(&capture, "settle-a", "Shutdown request sent");
    lacks(&capture, "settle-a", "◯ alpha");
    lacks(&capture, "settle-a", "Worked for");
    let rows = screen(&capture, "settle-a");
    assert!(rows.iter().any(|row| row.contains("◯ beta")), "{rows:#?}");

    let rows = screen(&capture, "settle-b");
    lacks(&capture, "settle-b", "Message from @");
    lacks(&capture, "settle-b", "◯ beta");
    let at = |part: &str| rows.iter().position(|row| row.contains(part));
    let (asked, worked, heard) = (at("● ASKED-B"), at("Worked for"), at("● HEARD-B"));
    assert!(asked < worked && worked < heard, "{rows:#?}");
    lacks(&capture, "listed", "Teammates (");

    // The request is read by itself, and nothing follows the approval.
    for (marker, name) in [("MATE_ALPHA", "alpha"), ("MATE_BETA", "beta")] {
        let requests = mate_requests(&bodies, marker);
        assert_eq!(requests.len(), 2, "{name}");
        let prompt = said(requests[1], "user").last().unwrap().clone();
        let head = "<teammate-message teammate_id=\"team-lead\">\n{\"type\":\"shutdown_request\"";
        assert!(prompt.starts_with(head), "{prompt}");
    }
    // Each notice stands in the last message of the lead's request that brought it.
    let told: Vec<Value> = lead_requests(&bodies)
        .into_iter()
        .flat_map(notices)
        .collect();
    let count = |kind: &str| told.iter().filter(|notice| notice["type"] == kind).count();
    assert_eq!(count("shutdown_approved"), 2, "{told:?}");
    assert_eq!(count("teammate_terminated"), 1, "{told:?}");
}

/// t-reject: a rejection is drawn in the recorded frame, before the teammate's notice that it is
/// idle, and the teammate stays.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_rejected_shutdown_is_told_in_a_frame() {
    let frame = recorded_frame("t-reject", "answered");
    let team = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 500, say("ALPHA-ONE")),
        lead(say("NOTED-ONE")),
        lead(load()),
        lead(ask("toolu_ask", "alpha")),
        lead(say("ASKED-DONE")),
        mate(
            "MATE_ALPHA",
            1_500,
            answer("toolu_no", false, Some("BUSY_REASON_69")),
        ),
        mate("MATE_ALPHA", 0, say("ALPHA-STAYS")),
        lead(say("EXTRA-1")),
        lead(say("EXTRA-2")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("noted", "NOTED-ONE", WAIT));
    steps.extend(submit("shut", "Shut it down."));
    steps.push(wait_for_within("stays", "ALPHA-STAYS", WAIT));
    steps.push(sleep("settle", 2_000));
    steps.push(keys("ctrl-c", &["Ctrl+C"]));
    steps.push(wait_for("interrupted", "Background agents stopped"));
    steps.push(sleep("window", 2_000));
    let (capture, bodies, _probe) = team.run(steps);

    let block: Vec<&str> = frame.iter().map(String::as_str).collect();
    shows(&capture, "settle", &block);
    let rows = screen(&capture, "settle");
    let at = |part: &str| rows.iter().position(|row| row.contains(part));
    assert!(at(block[0]) < at("  ALPHA-STAYS"), "{rows:#?}");
    assert!(rows.iter().any(|row| row.contains("◯ alpha")), "{rows:#?}");
    lacks(&capture, "settle", "Message from @");

    let (answered, error) = result(&bodies, "toolu_no");
    assert!(!error, "{answered}");
    let case = shutdown("t-reject");
    let recorded = case["results"]["toolu_f69_no"]["content"].str();
    let message = |text: &str| serde_json::from_str::<Value>(text).unwrap()["message"].clone();
    assert_eq!(message(&answered), message(recorded));
}

/// t-forms: what the lead's own protocol messages draw under their calls.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_leads_refused_protocol_messages_show_why() {
    let case = shutdown("t-forms");
    let approval = |id: &str, to: &str| {
        let message = json!({"type": "shutdown_response", "request_id": "shutdown-1@alpha",
            "approve": true});
        call(id, "SendMessage", json!({"to": to, "message": message}))
    };
    let team = Team::new(&[
        lead(spawn("toolu_a", "MATE_ALPHA", "alpha")),
        lead(say("SPAWNED")),
        mate("MATE_ALPHA", 500, say("ALPHA-ONE")),
        lead(say("NOTED-ONE")),
        lead(load()),
        lead(approval("toolu_lead", "team-lead")),
        lead(approval("toolu_wrong", "alpha")),
        lead(ask("toolu_ghost", "ghost")),
        lead(say("FORMS-DONE")),
    ]);
    let mut steps = Vec::new();
    steps.extend(submit("go", "Run the team probe."));
    steps.push(wait_for_within("noted", "NOTED-ONE", WAIT));
    steps.extend(submit("try", "Try the forms."));
    steps.push(wait_for_within("done", "FORMS-DONE", WAIT));
    steps.push(sleep("settle", 1_000));
    steps.push(keys("ctrl-c", &["Ctrl+C"]));
    steps.push(wait_for("interrupted", "Background agents stopped"));
    steps.push(sleep("window", 2_000));
    let (capture, _bodies, _probe) = team.run(steps);

    let wrong = row_of(&case, "settled", "must be sent to");
    let ghost = row_of(&case, "settled", "no agent named 'ghost'");
    shows(&capture, "settle", &[wrong.trim_end()]);
    shows(&capture, "settle", &[ghost.trim_end()]);
    let theirs = row_of(&case, "settled", "Only a teammate can approve");
    let first = theirs.split(" To").next().unwrap();
    let rows = screen(&capture, "settle");
    assert!(rows.iter().any(|row| row.starts_with(first)), "{rows:#?}");
}
