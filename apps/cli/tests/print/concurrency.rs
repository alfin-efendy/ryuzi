//! Print mode runs a background sub-agent beside the main conversation from its Agent call on
//! (fixtures/background/print-concurrency-print.json), with the packaged binary against the mock
//! Provider (seam AS3). The mock routes each queued reply to the main conversation or to a
//! sub-agent by the sub-agent's instructions, and holds a reply until the test releases it
//! (`@match`, `@unless` and `@hold`, tools/mock-provider/README.md), so that each case forces the
//! order its recording case measured.

use super::{forward, state_file, trust_record, FreshDirs, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use crate::common::stdin_for;
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub(super) const MODEL: &str = "claude-opus-5-5";
/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent.
pub(super) const CHILD: &str = "You are a sub-agent:";
/// The longest a case waits for what it holds a reply for: a request, a response, a marker.
const BOUND: Duration = Duration::from_secs(60);
/// The recording this file replays.
fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/print-concurrency-print.json"
    ))
    .unwrap()
}

/// `script` for the request its `rules` accept (`@match TEXT`, `@unless TEXT`, `@hold PATH`).
fn routed(rules: &[String], script: String) -> String {
    format!("{}\n\n{script}", rules.join("\n"))
}

fn main_only() -> String {
    format!("@unless {CHILD}")
}

fn child_only(word: &str) -> Vec<String> {
    vec![
        format!("@match {CHILD}"),
        format!("@match Say the word {word}."),
    ]
}

fn hold(gate: &Path) -> String {
    format!("@hold {}", gate.display())
}

/// The Agent call that launches the sub-agent saying `word`, without run_in_background.
fn agent_input(word: &str) -> Value {
    json!({"description": format!("Say {word}"), "prompt": format!("Say the word {word}.")})
}

fn agent(id: &str, word: &str) -> String {
    tool_use_script("msg_f39_agent", id, "Agent", &agent_input(word).to_string())
}

/// One reply with an Agent call for each word, in order.
fn agents(words: &[(&str, &str)]) -> String {
    agents_with(words, agent_input)
}

fn agents_with(words: &[(&str, &str)], input: impl Fn(&str) -> Value) -> String {
    let words = words.iter();
    let uses = words.map(|(id, word)| json!({"id": id, "name": "Agent", "input": input(word)}));
    calls("msg_f39_two", &uses.collect::<Vec<_>>())
}

/// One reply `id` with the tool calls `uses` (`id`, `name` and `input` of each), in order.
pub(super) fn calls(id: &str, uses: &[Value]) -> String {
    let mut events = vec![json!({"type":"message_start","message":{"id":id,
        "type":"message","role":"assistant","model":"{{model}}","content":[],"stop_reason":null,
        "stop_sequence":null,"usage":{"input_tokens":12,"output_tokens":1}}})];
    for (index, tool) in uses.iter().enumerate() {
        events.extend([
            json!({"type":"content_block_start","index":index,"content_block":{"type":"tool_use",
                "id":tool["id"],"name":tool["name"],"input":{}}}),
            json!({"type":"content_block_delta","index":index,"delta":{"type":"input_json_delta",
                "partial_json":tool["input"].to_string()}}),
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

fn text(id: &str, words: &str) -> String {
    text_script(id, words)
}

/// A case's folders, mock and gates: the replies of `queue`, in order, each for the first
/// request its rules accept.
pub(super) struct Case {
    pub(super) dirs: FreshDirs,
    mock: MockProvider,
}

impl Case {
    pub(super) fn new(dirs: FreshDirs, queue: &[String]) -> Case {
        let mut args = Vec::new();
        for (n, script) in queue.iter().enumerate() {
            let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
            fs::write(&file, script).unwrap();
            args.push("--queue-events".to_owned());
            args.push(file.to_string_lossy().into_owned());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &args);
        Case { dirs, mock }
    }

    pub(super) fn gate(dirs: &FreshDirs, name: &str) -> PathBuf {
        dirs.harness().join(format!("{name}.gate"))
    }

    pub(super) fn open(&self, name: &str) {
        fs::write(Case::gate(&self.dirs, name), "").unwrap();
    }

    /// The mock's log records so far.
    pub(super) fn log(&self) -> Vec<Value> {
        let log = fs::read_to_string(self.dirs.harness().join("mock.jsonl")).unwrap_or_default();
        log.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    /// The sequence number of each request whose body holds every one of `marks`, in arrival
    /// order.
    pub(super) fn requests(&self, marks: &[&str]) -> Vec<u64> {
        let log = self.log();
        let holds = |record: &&Value| {
            let body = record["bodyUtf8"].as_str().unwrap_or_default();
            record["type"] == "request" && marks.iter().all(|mark| body.contains(mark))
        };
        log.iter()
            .filter(holds)
            .map(|r| r["seq"].as_u64().unwrap())
            .collect()
    }

    /// The time in ms of the mock's record of `kind` for request `seq`.
    pub(super) fn at(&self, kind: &str, seq: u64) -> Option<u64> {
        let log = self.log();
        let found = log.iter().find(|r| r["type"] == kind && r["seq"] == seq);
        found.map(|record| record["tMs"].as_u64().unwrap())
    }

    /// Waits until `ready` holds, at most [`BOUND`]; `what` names it when it never does.
    pub(super) fn until(&self, what: &str, ready: impl Fn(&Case) -> bool) {
        let started = Instant::now();
        while !ready(self) {
            assert!(started.elapsed() < BOUND, "never: {what}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits until a request of the main conversation is held, then opens the gate `child`: the
    /// sub-agent's reply comes once the follow-up of its launch is out.
    fn release_child_after_follow_up(&self) {
        self.until("the follow-up held", |case| {
            let log = case.log();
            let main = case.requests(&[]);
            let children = case.requests(&[CHILD]);
            let held = |seq: &u64| log.iter().any(|r| r["type"] == "held" && r["seq"] == *seq);
            main.iter().any(|seq| !children.contains(seq) && held(seq))
        });
        self.open("child");
    }

    /// Waits until a sub-agent saying `word` has sent a request and the mock wrote its reply.
    fn child_answered(&self, word: &str) -> u64 {
        let mark = format!("Say the word {word}.");
        self.until(&format!("the {word} sub-agent's reply"), |case| {
            let seq = case.requests(&[CHILD, &mark]).first().copied();
            seq.is_some_and(|seq| case.at("response", seq).is_some())
        });
        self.requests(&[CHILD, &mark])[0]
    }

    /// The run of `argv` with `stdin`, under the user settings `settings`.
    fn run(&self, argv: &[&str], stdin: &str, settings: Option<Value>) -> Running {
        self.run_with(argv, stdin, true, settings, |_| {})
    }

    pub(super) fn run_with(
        &self,
        argv: &[&str],
        stdin: &str,
        close: bool,
        settings: Option<Value>,
        configure: impl FnOnce(&mut Command),
    ) -> Running {
        fs::write(state_file(&self.dirs), trust_record(&self.dirs)).unwrap();
        if let Some(settings) = settings {
            let file = self.dirs.dir("config").join("settings.json");
            fs::write(file, settings.to_string()).unwrap();
        }
        let mut command = self.dirs.command(argv);
        command
            .arg("--debug-file")
            .arg(self.dirs.harness().join("engine.log"));
        configure(&mut command);
        command
            .env("RYUZI_CONFIG_DIR", self.dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", self.mock.base_url())
            .envs(self.dirs.git_guard());
        Running::start(command, stdin, close, self.dirs.harness())
    }

    fn logged(&self, marker: &str, count: usize) {
        self.until(marker, |case| case.has_logged(marker, count));
    }

    /// Whether the run wrote `marker` to its debug log `count` times or more.
    pub(super) fn has_logged(&self, marker: &str, count: usize) -> bool {
        fs::read_to_string(self.dirs.harness().join("engine.log"))
            .is_ok_and(|log| log.matches(marker).count() >= count)
    }
}

/// The packaged binary running: its process and the readers of its streams. Dropped before it
/// ended, it opens every gate of its case and ends the process.
pub(super) struct Running {
    child: Option<Child>,
    out: Option<JoinHandle<Vec<u8>>>,
    err: Option<JoinHandle<Vec<u8>>>,
    harness: PathBuf,
}

/// What a run wrote and how it ended.
pub(super) struct Ran {
    pub(super) records: Vec<Value>,
    pub(super) stderr: String,
    pub(super) code: Option<i32>,
}

impl Running {
    fn start(mut command: Command, stdin: &str, close: bool, harness: &Path) -> Running {
        let mut child = command
            .stdin(match close {
                true => stdin_for(stdin.as_bytes()),
                false => Stdio::piped(),
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("launch the packaged binary");
        if let Some(mut pipe) = child.stdin.take() {
            pipe.write_all(stdin.as_bytes()).unwrap();
            child.stdin = Some(pipe).filter(|_| !close);
        }
        let read = |mut stream: Box<dyn Read + Send>| {
            thread::spawn(move || {
                let mut bytes = Vec::new();
                let _ = stream.read_to_end(&mut bytes);
                bytes
            })
        };
        let out = read(Box::new(child.stdout.take().unwrap()));
        let err = read(Box::new(child.stderr.take().unwrap()));
        Running {
            child: Some(child),
            out: Some(out),
            err: Some(err),
            harness: harness.to_owned(),
        }
    }

    /// Ends the stdin of a run that was started with it left open.
    #[cfg(windows)]
    pub(super) fn end_input(&mut self) {
        drop(self.child.as_mut().unwrap().stdin.take());
    }

    /// Waits for the run's end, at most [`BOUND`].
    pub(super) fn finish(mut self) -> Ran {
        let mut child = self.child.take().unwrap();
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() > BOUND {
                let _ = child.kill();
                let _ = child.wait();
                panic!("the run did not end");
            }
            thread::sleep(Duration::from_millis(20));
        };
        let stdout = self.out.take().unwrap().join().unwrap();
        let stderr = self.err.take().unwrap().join().unwrap();
        let stdout = String::from_utf8(stdout).unwrap();
        let records = stdout
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        Ran {
            records,
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
            code: status.code(),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            for script in fs::read_dir(&self.harness).into_iter().flatten().flatten() {
                let script = fs::read_to_string(script.path()).unwrap_or_default();
                let holds = script.lines().filter_map(|l| l.strip_prefix("@hold "));
                holds.for_each(|gate| drop(fs::write(gate, "")));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Ran {
    fn succeeded(&self) {
        assert_eq!(self.stderr, "");
        assert_eq!(self.code, Some(0));
    }

    /// Each record's type and subtype.
    fn kinds(&self) -> Vec<String> {
        let kind = |record: &Value| {
            let kind = record["type"].as_str().unwrap();
            match record["subtype"].as_str() {
                Some(subtype) => format!("{kind}/{subtype}"),
                None => kind.to_owned(),
            }
        };
        self.records.iter().map(kind).collect()
    }

    fn results(&self) -> Vec<&Value> {
        let results = self.records.iter().filter(|r| r["type"] == "result");
        results.collect()
    }

    /// The text of each assistant record, in order.
    fn said(&self) -> Vec<String> {
        let assistant = self.records.iter().filter(|r| r["type"] == "assistant");
        assistant
            .map(|r| {
                r["message"]["content"][0]["text"]
                    .as_str()
                    .unwrap_or("")
                    .to_owned()
            })
            .collect()
    }
}

/// The bodies of the requests a case's mock logged, in arrival order.
fn bodies(case: Case) -> Vec<Value> {
    let requests = case.mock.finish();
    let bodies = requests.iter();
    bodies
        .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
        .collect()
}

/// Whether request `body` is a sub-agent's.
fn is_child(body: &Value) -> bool {
    body.to_string().contains(CHILD)
}

/// The text of `message`, its blocks joined.
fn text_of(message: &Value) -> String {
    match &message["content"] {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .map(|block| {
                (block["text"].as_str())
                    .or(block["content"].as_str())
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// The text of the last message of request `body`, its blocks joined.
fn last_text(body: &Value) -> String {
    text_of(body["messages"].as_array().unwrap().last().unwrap())
}

/// The text of what request `body` adds after the last reply it carries: the prompt, or the
/// call results and the notices that follow them, each a message of its own.
fn added_text(body: &Value) -> String {
    let messages = body["messages"].as_array().unwrap();
    let replied = messages.iter().rposition(|m| m["role"] == "assistant");
    let added = &messages[replied.map_or(0, |at| at + 1)..];
    added.iter().map(text_of).collect::<Vec<_>>().join("\n")
}

/// How many requests carry the notification of the task of tool call `call`, and the index of
/// the first.
fn notified(bodies: &[Value], call: &str) -> (usize, Option<usize>) {
    let mark = format!("<tool-use-id>{call}</tool-use-id>");
    let carrying: Vec<usize> = (bodies.iter().enumerate())
        .filter(|(_, body)| !is_child(body) && added_text(body).contains(&mark))
        .map(|(n, _)| n)
        .collect();
    (carrying.len(), carrying.first().copied())
}

const PROMPT: [&str; 7] = [
    "-p",
    "Run the sub-agent.",
    "--model",
    MODEL,
    "--output-format",
    "stream-json",
    "--verbose",
];

/// Print mode must relay Ctrl+C to a shell in its own process group.
#[cfg(unix)]
#[test]
fn interrupt_ends_the_foreground_shell() {
    let input = json!({"command": r#"echo $$ > shell.pid; exec sleep 12"#});
    let reply = tool_use_script(
        "msg_interrupt",
        "toolu_interrupt",
        "Bash",
        &input.to_string(),
    );
    let case = Case::new(FreshDirs::new(), &[reply]);
    let mut argv = PROMPT.to_vec();
    argv.extend(["--allowedTools", "Bash"]);
    let running = case.run(&argv, "", None);
    let pid = case.dirs.workspace.join("shell.pid");
    let shell = || {
        fs::read_to_string(&pid)
            .ok()?
            .trim()
            .parse::<libc::pid_t>()
            .ok()
    };
    case.until("the foreground shell", |_| shell().is_some());
    let shell = shell().unwrap();
    let cli = libc::pid_t::try_from(running.child.as_ref().unwrap().id()).unwrap();
    // SAFETY: the process is our own child, which has not been reaped.
    assert_eq!(unsafe { libc::kill(cli, libc::SIGINT) }, 0);
    let ran = running.finish();
    // SAFETY: signal zero only checks whether the shell still exists.
    assert_eq!(unsafe { libc::kill(shell, 0) }, -1, "shell survived Ctrl+C");
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
    assert_eq!(ran.code, Some(0), "{}", ran.stderr);
    assert_eq!(
        ran.records.last().unwrap()["subtype"],
        "error_during_execution"
    );
}

/// The records a recording case lists for stdout, without the sub-agent's own records, which
/// Ryuzi does not write (f01's) and the hook records (f10's).
fn recorded_kinds(case: &str) -> Vec<String> {
    let recorded = recording();
    let case = (recorded["cases"].as_array().unwrap())
        .iter()
        .find(|c| c["name"] == case)
        .unwrap_or_else(|| panic!("case {case}"))
        .clone();
    let kinds = case["expect"]["stdoutRecords"].as_array().unwrap();
    kinds
        .iter()
        .map(|kind| kind.as_str().unwrap().to_owned())
        .filter(|kind| !kind.ends_with("(sub-agent)") && !kind.starts_with("system/hook_"))
        .collect()
}

/// AC1, the sub-agent ending while the main conversation's follow-up is out
/// (print-concurrency-print.json, in-turn-text): its requests go out beside the follow-up, its
/// end is told while the Turn runs, before the follow-up's reply, and starts a Turn of its own
/// once the Turn ended; the Turn's result is written at once, counting the sub-agent's usage.
#[test]
fn a_sub_agent_ending_within_its_turn_is_told_there_and_in_a_turn_of_its_own() {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let child_gate = Case::gate(&dirs, "child");
    let queue = [
        agent("toolu_f39_a", "ALPHA"),
        routed(
            &[main_only(), hold(&main_gate)],
            text("msg_f39_main", "MAIN-DONE"),
        ),
        held_child("ALPHA", &child_gate, "msg_f39_child", "CHILD-DONE"),
        routed(&[main_only()], text("msg_f39_note", "NOTIFIED")),
    ];
    let case = Case::new(dirs, &queue);
    let running = case.run(&PROMPT, "", None);
    case.release_child_after_follow_up();
    case.child_answered("ALPHA");
    case.logged("[engine] background sub-agent ended", 1);
    case.open("main");
    let ran = running.finish();
    ran.succeeded();
    assert_eq!(ran.kinds(), recorded_kinds("in-turn-text"));
    assert_eq!(ran.said(), ["", "MAIN-DONE", "NOTIFIED"]);
    let [first, second] = ran.results()[..] else {
        panic!("two results");
    };
    assert_eq!(
        (&first["result"], &first["num_turns"]),
        (&json!("MAIN-DONE"), &json!(2))
    );
    assert_eq!(
        first["usage"]["input_tokens"], 24,
        "the Turn's own requests"
    );
    assert_eq!(
        first["modelUsage"][MODEL]["inputTokens"], 36,
        "with the sub-agent's"
    );
    let stats = &first["subagent_stats"];
    assert_eq!(stats["started_in_background"], 1);
    assert_eq!(
        (&stats["completed"], &stats["failed"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(second["result"], "NOTIFIED");
    assert_eq!(second["origin"]["kind"], "task-notification");
    let bodies = bodies(case);
    assert_eq!(bodies.len(), 4);
    let kinds: Vec<bool> = bodies.iter().map(is_child).collect();
    assert_eq!(kinds.iter().filter(|child| **child).count(), 1);
    assert!(!kinds[0] && !kinds[3]);
    assert_eq!(
        notified(&bodies, "toolu_f39_a"),
        (1, Some(3)),
        "told once, in its own Turn"
    );
}

/// AC1, the sub-agent's end taken up within its Turn while a request of that Turn is still to
/// go (print-concurrency-print.json, in-turn-tool): that request carries its notification after
/// the call's result, it is told only there, and no Turn of its own follows.
#[test]
fn a_sub_agent_ending_before_a_later_request_of_its_turn_is_told_by_that_request() {
    let dirs = FreshDirs::new();
    fs::write(dirs.workspace.join("note.txt"), "NOTE-THIRTY-NINE\n").unwrap();
    let main_gate = Case::gate(&dirs, "main");
    let child_gate = Case::gate(&dirs, "child");
    let read = json!({"file_path": "note.txt"}).to_string();
    let queue = [
        agent("toolu_f39_a", "ALPHA"),
        routed(
            &[main_only(), hold(&main_gate)],
            tool_use_script("msg_f39_read", "toolu_f39_read", "Read", &read),
        ),
        held_child("ALPHA", &child_gate, "msg_f39_child", "CHILD-DONE"),
        routed(&[main_only()], text("msg_f39_main", "MAIN-DONE")),
    ];
    let case = Case::new(dirs, &queue);
    let running = case.run(&PROMPT, "", None);
    case.release_child_after_follow_up();
    case.child_answered("ALPHA");
    case.logged("[engine] background sub-agent ended", 1);
    case.open("main");
    let ran = running.finish();
    ran.succeeded();
    assert_eq!(ran.kinds(), recorded_kinds("in-turn-tool"));
    let [result] = ran.results()[..] else {
        panic!("one result");
    };
    assert_eq!(
        (&result["result"], &result["num_turns"]),
        (&json!("MAIN-DONE"), &json!(3))
    );
    let bodies = bodies(case);
    assert_eq!(bodies.len(), 4);
    assert_eq!(notified(&bodies, "toolu_f39_a"), (1, Some(3)));
    let messages = bodies[3]["messages"].as_array().unwrap();
    let [.., result, notice] = &messages[..] else {
        panic!("{messages:?}");
    };
    assert_eq!(result["content"][0]["tool_use_id"], "toolu_f39_read");
    // Ryuzi sends a system notice as a system message, as the recording's request 4 does.
    assert!(
        notice.to_string().contains("<task-notification>"),
        "{notice}"
    );
}

/// User settings with a Stop hook that appends a line to `marker` each time it runs; with
/// `block`, its first run blocks with KEEP-GOING (exit 2) and writes the line only later.
fn stop_hook(case: &Case, marker: &Path, block: bool) -> Value {
    let flag = forward(&case.dirs.harness().join("stop-once.flag"));
    let blocks = format!(
        "if [ ! -f '{flag}' ]; then echo seen > '{flag}'; echo KEEP-GOING >&2; exit 2; fi\n"
    );
    let first = if block { blocks.as_str() } else { "" };
    let body = format!("{first}echo stopped >> '{}'\n", forward(marker));
    let script = case.dirs.harness().join("stop.sh");
    fs::write(&script, body).unwrap();
    let command = format!("bash '{}'", forward(&script));
    json!({"hooks":{"Stop":[{"hooks":[{"type":"command","command":command}]}]}})
}

/// How many times the Stop hook of [`stop_hook`] wrote its line.
fn stops(marker: &Path) -> usize {
    fs::read_to_string(marker).map_or(0, |text| text.lines().count())
}

/// The kinds of `ran`'s records without the hooks' records, which print mode does not write
/// (f10's).
fn kinds_but_hooks(ran: &Ran) -> Vec<String> {
    let kinds = ran.kinds();
    kinds
        .into_iter()
        .filter(|kind| !kind.starts_with("system/hook_") && kind != "system/notification")
        .collect()
}

/// The reply `words` of the sub-agent saying `word`, held until the gate `gate` opens.
fn held_child(word: &str, gate: &Path, id: &str, words: &str) -> String {
    let mut rules = child_only(word);
    rules.push(hold(gate));
    routed(&rules, text(id, words))
}

/// AC1 and AC3, the sub-agent ending after its Turn (print-concurrency-print.json, after-short
/// and after-long, stop-mark): the Turn's Stop hook runs while the sub-agent's reply is still
/// held, the Turn's result is held until the notification Turn's reply, and its duration_ms is
/// the Turn's own time, whatever the hold.
#[test]
fn a_sub_agent_running_when_its_turn_ends_holds_the_result_but_not_its_time() {
    for hold_ms in [500, 3000] {
        let dirs = FreshDirs::new();
        let child_gate = Case::gate(&dirs, "child");
        let queue = [
            agent("toolu_f39_a", "ALPHA"),
            routed(&[main_only()], text("msg_f39_main", "MAIN-DONE")),
            held_child("ALPHA", &child_gate, "msg_f39_child", "CHILD-DONE"),
            routed(&[main_only()], text("msg_f39_note", "NOTIFIED")),
        ];
        let case = Case::new(dirs, &queue);
        let marker = case.dirs.harness().join("stops.txt");
        let started = Instant::now();
        let running = case.run(&PROMPT, "", Some(stop_hook(&case, &marker, false)));
        case.until("the launching Turn's Stop hook", |_| stops(&marker) == 1);
        case.until("the held sub-agent", |case| {
            !case.requests(&[CHILD]).is_empty()
        });
        let child = case.requests(&[CHILD]);
        assert_eq!(child.len(), 1);
        assert!(case.at("response", child[0]).is_none(), "held at Stop");
        case.logged("[engine] waiting for background tasks", 1);
        let until_wait = started.elapsed().as_millis() as u64;
        // Hold only after the launching result has been built. Make even the
        // longer hold distinguishable from a slow startup under load.
        let hold_ms = if hold_ms == 3000 {
            hold_ms.max(until_wait + 1)
        } else {
            hold_ms
        };
        thread::sleep(Duration::from_millis(hold_ms));
        case.open("child");
        let ran = running.finish();
        ran.succeeded();
        assert_eq!(kinds_but_hooks(&ran), recorded_kinds("after-short"));
        assert_eq!(
            stops(&marker),
            1,
            "a notification Turn runs no Stop hook here (f10's)"
        );
        let [first, second] = ran.results()[..] else {
            panic!("two results");
        };
        let at = |result: &Value| (result["result"].clone(), result["result_index"].clone());
        assert_eq!(at(first), (json!("MAIN-DONE"), json!(0)));
        assert_eq!(at(second), (json!("NOTIFIED"), json!(1)));
        assert_eq!(first["subagent_stats"]["started_in_background"], 1);
        assert_eq!(first["modelUsage"][MODEL]["inputTokens"], 48);
        // The recording: 269 ms with a 2 s hold, 213 ms with an 8 s hold.
        let duration = first["duration_ms"].as_u64().unwrap();
        assert!(duration <= until_wait, "{duration} ms, held {hold_ms} ms");
        let bodies = bodies(case);
        assert_eq!(bodies.len(), 4);
        assert_eq!(notified(&bodies, "toolu_f39_a"), (1, Some(3)));
    }
}

/// AC3, a Stop hook that blocks once (print-concurrency-print.json, stop-block): the request the
/// block asks for goes out while the sub-agent's reply is held, before its end; the Turn ends
/// with the second Stop run, and the sub-agent's end starts the Turn after it.
#[test]
fn a_blocking_stop_hook_sends_its_request_before_a_held_sub_agent_ends() {
    let dirs = FreshDirs::new();
    let child_gate = Case::gate(&dirs, "child");
    let queue = [
        agent("toolu_f39_a", "ALPHA"),
        routed(&[main_only()], text("msg_f39_main", "MAIN-DONE")),
        routed(&[main_only()], text("msg_f39_again", "AFTER-BLOCK")),
        held_child("ALPHA", &child_gate, "msg_f39_child", "CHILD-DONE"),
        routed(&[main_only()], text("msg_f39_note", "NOTIFIED")),
    ];
    let case = Case::new(dirs, &queue);
    let marker = case.dirs.harness().join("stops.txt");
    let running = case.run(&PROMPT, "", Some(stop_hook(&case, &marker, true)));
    case.until("the second Stop run", |_| stops(&marker) == 1);
    let blocked = case.requests(&["KEEP-GOING"]);
    assert_eq!(blocked.len(), 1, "the block's request went out");
    assert!(case.at("response", blocked[0]).is_some());
    case.until("the held sub-agent", |case| {
        !case.requests(&[CHILD]).is_empty()
    });
    let child = case.requests(&[CHILD]);
    assert!(
        case.at("response", child[0]).is_none(),
        "the sub-agent still held"
    );
    case.logged("[engine] waiting for background tasks", 1);
    case.open("child");
    let ran = running.finish();
    ran.succeeded();
    let results: Vec<_> = ran.results().iter().map(|r| r["result"].clone()).collect();
    assert_eq!(results, [json!("AFTER-BLOCK"), json!("NOTIFIED")]);
    assert_eq!(ran.results()[0]["num_turns"], 3);
    let bodies = bodies(case);
    assert_eq!(bodies.len(), 5);
    assert_eq!(notified(&bodies, "toolu_f39_a"), (1, Some(4)));
}

/// AC2, two sub-agents launched by one reply (print-concurrency-print.json, two-held): the
/// second's request goes out while the first's reply is held, the arrival of the second
/// releases the first, and each end is told once. Requests are compared as a set: the order in
/// which concurrent requests arrive is not fixed.
#[test]
fn two_sub_agents_of_one_reply_run_at_the_same_time() {
    let dirs = FreshDirs::new();
    let alpha_gate = Case::gate(&dirs, "alpha");
    let queue = [
        agents(&[("toolu_f39_a", "ALPHA"), ("toolu_f39_b", "BRAVO")]),
        routed(&[main_only()], text("msg_f39_main", "MAIN-DONE")),
        held_child("ALPHA", &alpha_gate, "msg_f39_alpha", "ALPHA-DONE"),
        held_child("BRAVO", &alpha_gate, "msg_f39_bravo", "BRAVO-DONE"),
        routed(&[main_only()], text("msg_f39_note1", "NOTIFIED-1")),
        routed(&[main_only()], text("msg_f39_note2", "NOTIFIED-2")),
    ];
    let case = Case::new(dirs, &queue);
    let running = case.run(&PROMPT, "", None);
    // A run that serialized the sub-agents never sends BRAVO's request while ALPHA's is held.
    case.until("BRAVO's request while ALPHA's reply is held", |case| {
        let alpha = case.requests(&[CHILD, "Say the word ALPHA."]);
        let bravo = case.requests(&[CHILD, "Say the word BRAVO."]);
        !alpha.is_empty()
            && !bravo.is_empty()
            && case.at("held", alpha[0]).is_some()
            && case.at("held", bravo[0]).is_some()
    });
    case.open("alpha");
    let ran = running.finish();
    ran.succeeded();
    let alpha = case.requests(&[CHILD, "Say the word ALPHA."])[0];
    let bravo = case.requests(&[CHILD, "Say the word BRAVO."])[0];
    // Log order also distinguishes events within one millisecond.
    let log = case.log();
    let at = |kind: &str, seq: u64| {
        log.iter()
            .position(|r| r["type"] == kind && r["seq"] == seq)
            .unwrap()
    };
    assert!(at("request", bravo) < at("released", alpha));
    assert!(at("request", alpha) < at("released", bravo));
    let kinds = ran.kinds();
    let told = kinds.iter().filter(|k| *k == "system/task_notification");
    assert_eq!(told.count(), 2);
    let results = ran.results();
    let stats = &results.last().unwrap()["subagent_stats"];
    assert_eq!(stats["started_in_background"], 2);
    assert_eq!(stats["completed"], 2);
    let bodies = bodies(case);
    assert!(!is_child(&bodies[0]));
    assert_eq!(bodies.iter().filter(|body| is_child(body)).count(), 2);
    // Both ends can be taken up before the follow-up goes, each a notice of its own after the
    // call results.
    for call in ["toolu_f39_a", "toolu_f39_b"] {
        assert_eq!(notified(&bodies, call).0, 1, "{call} told once");
    }
}

/// AC2, two sub-agents ending while the follow-up is out (print-concurrency-print.json,
/// two-children): both ends wait together when the Turn ends, and one request carries both
/// notifications, each a block of one message; the Turn's result is written at once.
#[test]
fn two_ends_waiting_together_start_one_turn() {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let child_gate = Case::gate(&dirs, "child");
    let queue = [
        agents(&[("toolu_f39_a", "ALPHA"), ("toolu_f39_b", "BRAVO")]),
        routed(
            &[main_only(), hold(&main_gate)],
            text("msg_f39_main", "MAIN-DONE"),
        ),
        held_child("ALPHA", &child_gate, "msg_f39_alpha", "ALPHA-DONE"),
        held_child("BRAVO", &child_gate, "msg_f39_bravo", "BRAVO-DONE"),
        routed(&[main_only()], text("msg_f39_note", "NOTIFIED")),
    ];
    let case = Case::new(dirs, &queue);
    let running = case.run(&PROMPT, "", None);
    case.release_child_after_follow_up();
    case.child_answered("ALPHA");
    case.child_answered("BRAVO");
    case.logged("[engine] background sub-agent ended", 2);
    case.open("main");
    let ran = running.finish();
    ran.succeeded();
    let results: Vec<_> = ran.results().iter().map(|r| r["result"].clone()).collect();
    assert_eq!(results, [json!("MAIN-DONE"), json!("NOTIFIED")]);
    let kinds = ran.kinds();
    let first = kinds.iter().position(|k| k == "result/success").unwrap();
    let second_init = kinds.iter().rposition(|k| k == "system/init").unwrap();
    assert!(
        first < second_init,
        "the Turn's result is not held: {kinds:?}"
    );
    // After each end, the tasks still running: the other sub-agent, then none.
    let changed = (ran.records.iter()).filter(|r| r["subtype"] == "background_tasks_changed");
    let left: Vec<usize> = changed
        .map(|r| r["tasks"].as_array().unwrap().len())
        .collect();
    assert_eq!(left, [1, 2, 1, 0], "launches, then ends");
    let bodies = bodies(case);
    assert_eq!(bodies.len(), 5);
    let messages = bodies[4]["messages"].as_array().unwrap();
    let blocks = messages.last().unwrap()["content"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    // The two ends came together, in an order the release does not fix: compared as a set.
    let mut told: Vec<&str> = (blocks.iter())
        .map(|block| {
            let text = block["text"].as_str().unwrap();
            let (_, call) = text.split_once("<tool-use-id>").unwrap();
            call.split('<').next().unwrap()
        })
        .collect();
    told.sort_unstable();
    assert_eq!(told, ["toolu_f39_a", "toolu_f39_b"]);
}

/// Two user records piped together on stream-json input.
fn piped() -> String {
    let record = |prompt: &str| {
        let record = json!({"type": "user", "message": {"role": "user", "content": prompt}});
        format!("{record}\n")
    };
    record("Run the sub-agent.") + &record("Then this.")
}

const PIPED: [&str; 8] = [
    "-p",
    "--model",
    MODEL,
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
];

/// AC4, two records piped together and the sub-agent held past the launching Turn
/// (print-concurrency-print.json, input-held): the queued record is answered before the
/// notification, the run waits for the sub-agent once stdin has ended, and the results held
/// while it ran are written before the notification Turn's. The recording joins the queued
/// record into the launching Turn's next request (f01's mid-turn input, which Ryuzi's print mode
/// does not have): Ryuzi answers it in the Turn after, which keeps the order of the queued work
/// and the notification.
#[test]
fn a_queued_record_comes_before_a_held_sub_agents_notification() {
    let dirs = FreshDirs::new();
    let child_gate = Case::gate(&dirs, "child");
    let queue = [
        agent("toolu_f39_a", "ALPHA"),
        routed(&[main_only()], text("msg_f39_main", "MAIN-DONE")),
        held_child("ALPHA", &child_gate, "msg_f39_child", "CHILD-DONE"),
        routed(&[main_only()], text("msg_f39_queued", "QUEUED-DONE")),
        routed(&[main_only()], text("msg_f39_note", "NOTIFIED")),
    ];
    let case = Case::new(dirs, &queue);
    let running = case.run(&PIPED, &piped(), None);
    case.until("the queued record's reply", |case| {
        let queued = case.requests(&["Then this."]);
        let answered = queued
            .iter()
            .filter(|seq| case.at("response", **seq).is_some());
        answered.count() > 0
    });
    case.logged("[engine] waiting for background tasks", 1);
    case.open("child");
    let ran = running.finish();
    ran.succeeded();
    let results: Vec<_> = ran.results().iter().map(|r| r["result"].clone()).collect();
    assert_eq!(
        results,
        [json!("MAIN-DONE"), json!("QUEUED-DONE"), json!("NOTIFIED")]
    );
    let kinds = ran.kinds();
    let at: Vec<_> = (kinds.iter().enumerate())
        .filter(|(_, kind)| *kind == "result/success")
        .map(|(n, _)| n)
        .collect();
    let end = kinds.len();
    assert_eq!(
        at,
        [end - 3, end - 2, end - 1],
        "held to the end: {kinds:?}"
    );
    let bodies = bodies(case);
    assert_eq!(bodies.len(), 5);
    assert_eq!(notified(&bodies, "toolu_f39_a"), (1, Some(4)));
    assert!(
        last_text(bodies.iter().filter(|b| !is_child(b)).nth(2).unwrap()).contains("Then this.")
    );
}

/// AC4, the sub-agent ending within the launching Turn while a record waits
/// (print-concurrency-print.json, input-early): the Turn's result is written at once, the queued
/// record is answered first and the notification Turn follows.
#[test]
fn a_queued_record_comes_before_a_notification_waiting_with_it() {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let child_gate = Case::gate(&dirs, "child");
    let queue = [
        agent("toolu_f39_a", "ALPHA"),
        routed(
            &[main_only(), hold(&main_gate)],
            text("msg_f39_main", "MAIN-DONE"),
        ),
        held_child("ALPHA", &child_gate, "msg_f39_child", "CHILD-DONE"),
        routed(&[main_only()], text("msg_f39_queued", "QUEUED-DONE")),
        routed(&[main_only()], text("msg_f39_note", "NOTIFIED")),
    ];
    let case = Case::new(dirs, &queue);
    let running = case.run(&PIPED, &piped(), None);
    case.release_child_after_follow_up();
    case.child_answered("ALPHA");
    case.logged("[engine] background sub-agent ended", 1);
    case.open("main");
    let ran = running.finish();
    ran.succeeded();
    let kinds = ran.kinds();
    let first = kinds.iter().position(|k| k == "result/success").unwrap();
    assert_eq!(kinds[first - 1], "assistant", "written at once: {kinds:?}");
    let results: Vec<_> = ran.results().iter().map(|r| r["result"].clone()).collect();
    assert_eq!(
        results,
        [json!("MAIN-DONE"), json!("QUEUED-DONE"), json!("NOTIFIED")]
    );
    let bodies = bodies(case);
    assert_eq!(bodies.len(), 5);
    assert!(
        last_text(bodies.iter().filter(|b| !is_child(b)).nth(2).unwrap()).contains("Then this.")
    );
    assert_eq!(notified(&bodies, "toolu_f39_a"), (1, Some(4)));
}

/// A sub-agent's spending counts against --max-budget-usd: a follow-up whose reply reaches the
/// budget while the sub-agent runs stops it, with the reference's line on stderr and its stop's
/// task records before the Turn's error result (print-concurrency-print.json, budget-within).
#[test]
fn a_turn_reaching_the_budget_stops_the_sub_agents_still_running() {
    let dirs = FreshDirs::new();
    let child_gate = Case::gate(&dirs, "child");
    let queue = [
        agent("toolu_f39_a", "ALPHA"),
        routed(&[main_only()], text("msg_f39_main", "MAIN-DONE")),
        held_child("ALPHA", &child_gate, "msg_f39_child", "CHILD-DONE"),
    ];
    let case = Case::new(dirs, &queue);
    let pricing = json!({"modelPricing":{"anthropic::claude-opus-5-5":
        {"inputUsdPerMillion":4,"outputUsdPerMillion":20}}});
    let mut argv = PROMPT.to_vec();
    argv.extend(["--max-budget-usd", "0.0002"]);
    let ran = case.run(&argv, "", Some(pricing)).finish();
    let recorded = recording();
    let cases = recorded["cases"].as_array().unwrap();
    let within = cases.iter().find(|c| c["name"] == "budget-within").unwrap();
    assert_eq!(ran.stderr, within["expect"]["stderrUtf8"].as_str().unwrap());
    assert_eq!(ran.code, Some(1));
    assert_eq!(ran.kinds(), recorded_kinds("budget-within"));
    let record = |subtype: &str| {
        ran.records
            .iter()
            .find(|r| r["subtype"] == subtype)
            .unwrap()
    };
    assert_eq!(record("task_updated")["patch"]["status"], "killed");
    let stopped = record("task_notification");
    assert_eq!(stopped["status"], "stopped");
    assert_eq!(stopped["summary"], "Say ALPHA");
    let [result] = ran.results()[..] else {
        panic!("one result");
    };
    assert_eq!(result["subtype"], "error_max_budget_usd");
    assert_eq!(result["subagent_stats"]["killed"]["system"], 1);
    let bodies = bodies(case);
    assert_eq!(bodies.iter().filter(|body| !is_child(body)).count(), 2);
}

/// Hold both isolated requests beside the launching Turn. ALPHA has pending work,
/// BRAVO is clean. End both together or cancel both at print mode's wait ceiling.
#[cfg(windows)]
fn isolated_pair(cancel: bool) {
    use super::worktree::{git_environment, path_with_git};
    use super::worktree_tools::repository;
    let dirs = FreshDirs::new();
    repository(&dirs, &[]);
    let child = Case::gate(&dirs, "child");
    let main = Case::gate(&dirs, "main");
    let launch = agents_with(&[("call_a", "ALPHA"), ("call_b", "BRAVO")], |word| {
        let mut input = agent_input(word);
        input["isolation"] = json!("worktree");
        input
    });
    let queue = [
        launch,
        routed(&[main_only(), hold(&main)], text("msg_main", "MAIN-DONE")),
        held_child("ALPHA", &child, "msg_alpha", "ALPHA-DONE"),
        held_child("BRAVO", &child, "msg_bravo", "BRAVO-DONE"),
        routed(&[main_only()], text("msg_note1", "NOTIFIED-1")),
        routed(&[main_only()], text("msg_note2", "NOTIFIED-2")),
    ];
    let case = Case::new(dirs, &queue);
    let model = "claude-sonnet-5-5";
    let running = case.run_with(&PROMPT, "", true, None, |command| {
        command
            .env("PATH", path_with_git())
            .envs(git_environment(&case.dirs))
            .env("RYUZI_SUBAGENT_MODEL", model)
            .env("RYUZI_SUBAGENT_EFFORT", "high");
        if cancel {
            command.env("RYUZI_PRINT_BG_WAIT_CEILING_MS", "500");
        }
    });
    case.until("both workers and the main follow-up held", |case| {
        case.log().iter().filter(|r| r["type"] == "held").count() == 3
    });
    let root = &case.dirs.workspace;
    let path = |name: &str| root.join(".ryuzi").join("worktrees").join(name);
    let admin = |name: &str| root.join(".git/worktrees").join(name);
    let branch = |name: &str| root.join(format!(".git/refs/heads/worktree-{name}"));
    let agent = regex::Regex::new("agent-a[0-9a-f]{16}").unwrap();
    let [a, b] = ["ALPHA", "BRAVO"].map(|word| {
        let seq = case.requests(&[CHILD, &format!("Say the word {word}.")])[0];
        let log = case.log();
        let request = log
            .iter()
            .find(|r| r["type"] == "request" && r["seq"] == seq)
            .unwrap();
        let body: Value = serde_json::from_str(request["bodyUtf8"].as_str().unwrap()).unwrap();
        assert_eq!(body["model"], model);
        assert_eq!(body["output_config"]["effort"], "high");
        let prompt = body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(text_of)
            .collect::<String>();
        let name = agent.find(&prompt).unwrap().as_str();
        let primary = prompt
            .lines()
            .find_map(|line| line.split_once("Primary working directory: "));
        assert_eq!(
            primary.map(|(_, dir)| Path::new(dir)),
            Some(path(name).as_path())
        );
        assert!(admin(name).join("locked").is_file() && branch(name).is_file());
        name.to_owned()
    });
    assert_ne!(a, b);
    fs::write(path(&a).join("pending"), "ALPHA").unwrap();
    case.open("main");
    if !cancel {
        case.open("child");
    }
    let ran = running.finish();
    assert_eq!(ran.code, Some(0), "{}", ran.stderr);
    assert_eq!(case.dirs.ssh_log(), "");
    assert!(!path(&b).exists() && !admin(&b).exists() && !branch(&b).exists());
    assert!(path(&a).join(".git").is_file() && branch(&a).is_file());
    assert!(!admin(&a).join("locked").exists());
    assert_eq!(
        fs::read_to_string(path(&a).join("pending")).unwrap(),
        "ALPHA"
    );
    let status = if cancel { "stopped" } else { "completed" };
    let notices: Vec<_> = ran
        .records
        .iter()
        .filter(|r| r["subtype"] == "task_notification")
        .collect();
    assert_eq!(notices.len(), 2);
    for name in [&a, &b] {
        let id = name.strip_prefix("agent-").unwrap();
        assert!(notices
            .iter()
            .any(|r| r["task_id"] == id && r["status"] == status));
    }
    if !cancel {
        let requests = bodies(case);
        for call in ["call_a", "call_b"] {
            assert_eq!(notified(&requests, call).0, 1);
        }
        let added = requests.iter().map(added_text).collect::<String>();
        assert_eq!(added.matches("<worktreePath>").count(), 1);
        assert!(added.contains(&format!("<worktreeBranch>worktree-{a}</worktreeBranch>")));
    }
}

#[cfg(windows)]
#[test]
fn subagent_worktree_workers_finish_together() {
    isolated_pair(false);
}

#[cfg(windows)]
#[test]
fn subagent_worktree_shutdown_joins_cancelled_workers() {
    isolated_pair(true);
}

fn held_launch() -> Case {
    let dirs = FreshDirs::new();
    let child = Case::gate(&dirs, "child");
    Case::new(
        dirs,
        &[
            agent("toolu_f39_a", "ALPHA"),
            routed(&[main_only()], text("msg_f39_main", "MAIN-DONE")),
            held_child("ALPHA", &child, "msg_f39_child", "CHILD-DONE"),
            routed(&[main_only()], text("msg_f39_note", "NOTIFIED")),
        ],
    )
}

/// budget-after. The two main replies cost $0.000296. The child brings the total
/// to $0.000444 before the notification Turn can send a request.
#[test]
fn a_notification_over_budget_sends_no_request() {
    let case = held_launch();
    let mut argv = PROMPT.to_vec();
    argv.extend(["--max-budget-usd", "0.0004"]);
    let pricing = json!({"modelPricing":{"anthropic::claude-opus-5-5":
        {"inputUsdPerMillion":4,"outputUsdPerMillion":20}}});
    let running = case.run(&argv, "", Some(pricing));
    case.logged("[engine] waiting for background tasks", 1);
    case.open("child");
    let ran = running.finish();
    assert_eq!(case.requests(&[]).len(), 3);
    assert_eq!(ran.kinds(), recorded_kinds("budget-after"));
    assert_eq!(ran.code, Some(1));
    assert_eq!(ran.stderr, "");
    let results = ran.results();
    assert_eq!(results[0]["modelUsage"][MODEL]["inputTokens"], 36);
    assert_eq!(results[1]["usage"]["input_tokens"], 0);
    assert_eq!(results[1]["num_turns"], 1);
    assert_eq!(results[1]["origin"]["kind"], "task-notification");
    assert_eq!(results[1]["total_cost_usd"], json!(0.000444));
}

/// D22. A local agent is subject to the wait ceiling (Hv.park, bD), unlike Bash.
#[test]
fn the_print_wait_ceiling_stops_a_held_sub_agent() {
    let case = held_launch();
    let running = case.run_with(&PROMPT, "", true, None, |command| {
        command.env("RYUZI_PRINT_BG_WAIT_CEILING_MS", "500");
    });
    let ran = running.finish();
    assert_eq!(ran.code, Some(0));
    assert!(
        ran.stderr
            .contains(r#"(subagent "Say ALPHA"); stopping them."#),
        "{}",
        ran.stderr
    );
    assert_eq!(ran.results().len(), 1);
    assert_eq!(ran.results()[0]["result"], "MAIN-DONE");
    let notices: Vec<_> = ran
        .records
        .iter()
        .filter(|r| r["subtype"] == "task_notification")
        .collect();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0]["status"], "stopped");
}

#[test]
fn an_open_input_pipe_does_not_strand_an_arrived_notification() {
    let case = held_launch();
    let line = format!("{}\n", piped().lines().next().unwrap());
    let mut running = case.run_with(&PIPED, &line, false, None, |_| {});
    case.logged("[engine] turn 1 end", 1);
    case.open("child");
    case.until("notification before stdin closes", |case| {
        !case.requests(&["<task-notification>"]).is_empty()
    });
    drop(running.child.as_mut().unwrap().stdin.take());
    let ran = running.finish();
    ran.succeeded();
    assert_eq!(ran.results().len(), 2);
    assert_eq!(notified(&bodies(case), "toolu_f39_a"), (1, Some(3)));
}

/// One reply with the Agent call `agent` saying `word`, then the Workflow call `workflow` of a
/// script that returns at once (fixtures/background/workflow-inline-print.json, wf-quick).
fn agent_and_workflow(agent: &str, word: &str, workflow: &str) -> String {
    let script =
        "export const meta = { name: 'quick', description: 'Return at once' };\nreturn 7;\n";
    let calls = [
        (agent, "Agent", agent_input(word)),
        (workflow, "Workflow", json!({ "script": script })),
    ];
    let mut events = vec![json!({"type":"message_start","message":{"id":"msg_f43_two",
        "type":"message","role":"assistant","model":"{{model}}","content":[],"stop_reason":null,
        "stop_sequence":null,"usage":{"input_tokens":12,"output_tokens":1}}})];
    for (index, (id, name, input)) in calls.iter().enumerate() {
        events.extend([
            json!({"type":"content_block_start","index":index,"content_block":{"type":"tool_use",
                "id":id,"name":name,"input":{}}}),
            json!({"type":"content_block_delta","index":index,"delta":{"type":"input_json_delta",
                "partial_json":input.to_string()}}),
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

/// Ticket 43: a workflow's end and a sub-agent's end that wait together when the Turn ends are
/// each told once in one request, in either order. Both are ordinary completions of the same
/// Turn (chunk-7pst6nva.js, p1l and Yp, source only). Hold the main reply until both have ended.
#[test]
fn a_workflow_end_and_a_sub_agent_end_waiting_together_are_each_told_once() {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let child_gate = Case::gate(&dirs, "child");
    let queue = [
        agent_and_workflow("toolu_f43_agent", "ALPHA", "toolu_f43_wf"),
        routed(
            &[main_only(), hold(&main_gate)],
            text("msg_f43_main", "MAIN-DONE"),
        ),
        held_child("ALPHA", &child_gate, "msg_f43_alpha", "ALPHA-DONE"),
        routed(&[main_only()], text("msg_f43_note", "NOTIFIED")),
        routed(&[main_only()], text("msg_f43_extra", "EXTRA")),
    ];
    let case = Case::new(dirs, &queue);
    let allowed = json!({"permissions": {"allow": ["Workflow"]}});
    let running = case.run(&PROMPT, "", Some(allowed));
    case.release_child_after_follow_up();
    case.child_answered("ALPHA");
    case.logged("[engine] background sub-agent ended", 1);
    case.logged("[engine] workflow ended", 1);
    case.open("main");
    let ran = running.finish();
    ran.succeeded();
    let results: Vec<_> = ran.results().iter().map(|r| r["result"].clone()).collect();
    assert_eq!(results, [json!("MAIN-DONE"), json!("NOTIFIED")]);
    let kinds = ran.kinds();
    let first = kinds.iter().position(|k| k == "result/success").unwrap();
    let last_init = kinds.iter().rposition(|k| k == "system/init").unwrap();
    assert!(first > last_init, "held for the workflow: {kinds:?}");
    let bodies = bodies(case);
    assert_eq!(
        bodies.len(),
        4,
        "the launch, the follow-up, the sub-agent, one notification request"
    );
    assert_eq!(bodies.iter().filter(|body| is_child(body)).count(), 1);
    let (agent, agent_at) = notified(&bodies, "toolu_f43_agent");
    let (workflow, workflow_at) = notified(&bodies, "toolu_f43_wf");
    assert_eq!((agent, workflow), (1, 1), "each told once");
    assert_eq!((agent_at, workflow_at), (Some(3), Some(3)));
    let messages = bodies[3]["messages"].as_array().unwrap();
    let blocks = messages.last().unwrap()["content"].as_array().unwrap();
    assert_eq!(blocks.len(), 2);
    for block in blocks {
        let text = block["text"].as_str().unwrap();
        assert_eq!(text.matches("<task-notification>").count(), 1, "{text}");
    }
}

/// Ticket 45: the end of a workflow that comes while the Turn still calls tools is told in that
/// Turn, after the next tool result, as a message of role system; it starts no Turn of its own
/// and holds no result (workflow-names-print.json, n-repo-trusted, requests 6, 7, 9 and 10). The
/// follow-up with the launch's result is held until the run ended.
#[test]
fn a_workflow_end_that_comes_within_a_turn_is_told_after_the_next_tool_result() {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let script =
        "export const meta = { name: 'quick', description: 'Return at once' };\nreturn 7;\n";
    let call =
        |id: &str, input: Value| tool_use_script("msg_f45", id, "Workflow", &input.to_string());
    let queue = [
        call("toolu_f45_wf", json!({ "script": script })),
        routed(
            &[hold(&main_gate)],
            call("toolu_f45_none", json!({"name": "nope"})),
        ),
        text("msg_f45_main", "MAIN-DONE"),
        text("msg_f45_extra", "EXTRA"),
    ];
    let case = Case::new(dirs, &queue);
    let allowed = json!({"permissions": {"allow": ["Workflow"]}});
    let running = case.run(&PROMPT, "", Some(allowed));
    case.logged("[engine] workflow ended", 1);
    case.open("main");
    let ran = running.finish();
    ran.succeeded();
    let results: Vec<_> = ran.results().iter().map(|r| r["result"].clone()).collect();
    assert_eq!(results, [json!("MAIN-DONE")]);
    let bodies = bodies(case);
    assert_eq!(bodies.len(), 3, "no notification request");
    assert_eq!(notified(&bodies, "toolu_f45_wf"), (1, Some(2)));
    let messages = bodies[2]["messages"].as_array().unwrap();
    let [.., results, notice] = messages.as_slice() else {
        panic!("{messages:?}");
    };
    assert_eq!(results["content"][0]["tool_use_id"], "toolu_f45_none");
    assert_eq!(notice["role"], "system");
}

/// A workflow whose end is told within a Turn counts as one told in a Turn of its own does: the
/// result's Model usage holds its agent's replies, and the call its agent was denied is listed
/// (workflow-agents-print.json, one and perm-ask).
#[test]
fn a_workflow_told_within_a_turn_counts_its_agents_usage_and_denials() {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let file = dirs.workspace.join("agent.txt");
    let script = "export const meta = { name: 'writer', description: 'Write a file' };\nreturn await agent('Write the file.');\n";
    let call =
        |id: &str, input: Value| tool_use_script("msg_f45", id, "Workflow", &input.to_string());
    let main = r#"@match "name":"Workflow""#.to_owned();
    let agent = r#"@unless "name":"Workflow""#.to_owned();
    let write = json!({"file_path": file, "content": "AGENT-WROTE"}).to_string();
    let queue = [
        routed(
            std::slice::from_ref(&main),
            call("toolu_f45_wf", json!({ "script": script })),
        ),
        routed(
            &[agent.clone(), "@unless tool_result".to_owned()],
            tool_use_script("msg_f45_write", "toolu_f45_write", "Write", &write),
        ),
        routed(
            &[agent, "@match tool_result".to_owned()],
            text("msg_f45_agent", "AGENT-DONE"),
        ),
        routed(
            &[main.clone(), hold(&main_gate)],
            call("toolu_f45_none", json!({"name": "nope"})),
        ),
        routed(
            std::slice::from_ref(&main),
            text("msg_f45_main", "MAIN-DONE"),
        ),
        routed(&[main], text("msg_f45_extra", "EXTRA")),
    ];
    let case = Case::new(dirs, &queue);
    let rules = json!({"permissions": {"allow": ["Workflow"], "ask": ["Write"]}});
    let running = case.run(&PROMPT, "", Some(rules));
    case.logged("[engine] workflow ended", 1);
    case.open("main");
    let ran = running.finish();
    ran.succeeded();
    let results = ran.results();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["result"], "MAIN-DONE");
    // Three requests of the main conversation and two of the agent, of 12 and 5 tokens each.
    let usage = &results[0]["modelUsage"][MODEL];
    assert_eq!(
        (&usage["inputTokens"], &usage["outputTokens"]),
        (&json!(60), &json!(25))
    );
    let denied: Vec<_> = (results[0]["permission_denials"].as_array().unwrap().iter())
        .map(|denial| denial["tool_use_id"].clone())
        .collect();
    assert_eq!(denied, [json!("toolu_f45_write")]);
    let bodies = bodies(case);
    assert_eq!(bodies.len(), 5, "no notification request");
}

/// The result of a run in `output` whose workflow's agent call chose another Model: the script's
/// end is told within the launching Turn when `within`, else in a Turn of its own. Each request
/// is of 12 and 5 tokens, the main Model costs 4 and 20 dollars a million and the other 1 and 5.
fn other_model(output: &str, within: bool) -> (Value, usize) {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let script = "export const meta = { name: 'other', description: 'Ask another Model' };
return await agent('Answer.', { model: 'claude-probe-wf' });
";
    let launch = json!({ "script": script }).to_string();
    let none = json!({"name": "nope"}).to_string();
    let main = r#"@match "name":"Workflow""#.to_owned();
    let mut queue = vec![
        routed(
            std::slice::from_ref(&main),
            tool_use_script("msg_f48", "toolu_f48_wf", "Workflow", &launch),
        ),
        routed(
            &[r#"@unless "name":"Workflow""#.to_owned()],
            text("msg_f48_agent", "AGENT-DONE"),
        ),
    ];
    if within {
        queue.push(routed(
            &[main.clone(), hold(&main_gate)],
            tool_use_script("msg_f48_none", "toolu_f48_none", "Workflow", &none),
        ));
    }
    queue.extend(
        ["MAIN-DONE", "EXTRA"]
            .map(|reply| routed(std::slice::from_ref(&main), text("msg_f48_main", reply))),
    );
    let case = Case::new(dirs, &queue);
    let settings = json!({"permissions": {"allow": ["Workflow"]}, "modelPricing": {
        "anthropic::claude-opus-5-5": {"inputUsdPerMillion": 4, "outputUsdPerMillion": 20},
        "anthropic::claude-probe-wf": {"inputUsdPerMillion": 1, "outputUsdPerMillion": 5}}});
    let mut argv = PROMPT.to_vec();
    if output == "json" {
        argv.truncate(5);
        argv.push(output);
    }
    let running = case.run(&argv, "", Some(settings));
    if within {
        case.logged("[engine] workflow ended", 1);
        case.open("main");
    }
    let ran = running.finish();
    ran.succeeded();
    let result = ran.results().last().copied().unwrap().clone();
    (result, bodies(case).len())
}

/// Checks that `result` counts three requests of the main conversation and then one of the
/// agent, each under its Model and at its price.
fn counts_each_model(result: &Value, what: &str) {
    let models = result["modelUsage"].as_object().unwrap();
    let counted: Vec<_> = (models.iter())
        .map(|(model, used)| {
            let counts = ["inputTokens", "outputTokens"].map(|name| used[name].as_u64().unwrap());
            (model.as_str(), counts, used["costUSD"].as_f64().unwrap())
        })
        .collect();
    let expected = [
        (MODEL, [36, 15], 0.000444),
        ("claude-probe-wf", [12, 5], 0.000037),
    ];
    assert_eq!(counted, expected, "{what}");
    assert_eq!(result["total_cost_usd"].as_f64(), Some(0.000481), "{what}");
}

/// An agent of a run told within a Turn counts under the Model its call chose, after the main
/// conversation's, which answered first, as one told in a Turn of its own does
/// (workflow-model-print.json, modelUsage).
#[test]
fn a_workflow_told_within_a_turn_counts_its_agent_under_the_model_it_ran_on() {
    let (result, requests) = other_model("stream-json", true);
    assert_eq!(requests, 4, "no notification request");
    counts_each_model(&result, "within the Turn");
}

/// The result of json output counts a workflow's agent under the Model its call chose too, told
/// within the Turn or in one of its own: it is stream-json's last result (chunk-jweyq8hm.js,
/// `modelUsage:o.modelUsage`).
#[test]
fn json_output_counts_a_workflows_agent_under_the_model_it_ran_on() {
    for within in [true, false] {
        let (result, requests) = other_model("json", within);
        assert_eq!(requests, 4);
        counts_each_model(&result, if within { "within" } else { "of its own" });
    }
}

/// A held result written because a later Turn failed counts the agent of a run that Turn told,
/// under the Model its call chose.
#[test]
fn a_held_result_counts_a_workflows_agent_told_in_a_turn_that_failed() {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let agent_gate = Case::gate(&dirs, "agent");
    let script = "export const meta = { name: 'other', description: 'Ask another Model' };
return await agent('Answer.', { model: 'claude-probe-wf' });
";
    let launch = json!({ "script": script }).to_string();
    let none = json!({"name": "nope"}).to_string();
    let main = r#"@match "name":"Workflow""#.to_owned();
    let queue = [
        routed(
            std::slice::from_ref(&main),
            tool_use_script("msg_f48", "toolu_f48_wf", "Workflow", &launch),
        ),
        routed(
            &[r#"@unless "name":"Workflow""#.to_owned(), hold(&agent_gate)],
            text("msg_f48_agent", "AGENT-DONE"),
        ),
        routed(
            std::slice::from_ref(&main),
            text("msg_f48_main", "MAIN-DONE"),
        ),
        routed(
            &[main.clone(), hold(&main_gate)],
            tool_use_script("msg_f48_none", "toolu_f48_none", "Workflow", &none),
        ),
        routed(&[main, "@status 400".to_owned()], text("msg_f48_no", "NO")),
    ];
    let case = Case::new(dirs, &queue);
    let allowed = json!({"permissions": {"allow": ["Workflow"]}});
    let running = case.run(&PIPED, &piped(), Some(allowed));
    case.until("the queued record's request", |case| {
        !case.requests(&["Then this."]).is_empty()
    });
    case.open("agent");
    case.logged("[engine] workflow ended", 1);
    case.open("main");
    let ran = running.finish();
    assert_eq!(ran.code, Some(1));
    let results = ran.results();
    assert_eq!(results[0]["result"], "MAIN-DONE");
    assert_eq!(results[1]["is_error"], true);
    let tokens = |model: &str| {
        let usage = &results[0]["modelUsage"][model];
        (usage["inputTokens"].clone(), usage["outputTokens"].clone())
    };
    assert_eq!(tokens(MODEL), (json!(24), json!(10)));
    assert_eq!(tokens("claude-probe-wf"), (json!(12), json!(5)));
}

/// A run that a later Turn launched and was told of lists its agent's denied call with that
/// Turn's result, not with the result of an earlier Turn that another run still holds.
#[test]
fn a_denial_of_a_workflow_told_within_its_turn_stays_out_of_an_earlier_held_result() {
    let dirs = FreshDirs::new();
    let main_gate = Case::gate(&dirs, "main");
    let agent_gate = Case::gate(&dirs, "agent");
    let file = dirs.workspace.join("agent.txt");
    let script = |name: &str, task: &str| {
        let meta = format!("export const meta = {{ name: '{name}', description: '{name}' }};");
        json!({ "script": format!("{meta} return await agent('{task}');") })
    };
    let call =
        |id: &str, input: Value| tool_use_script("msg_f45", id, "Workflow", &input.to_string());
    let main = r#"@match "name":"Workflow""#.to_owned();
    let agent = r#"@unless "name":"Workflow""#.to_owned();
    let write = json!({"file_path": file, "content": "AGENT-WROTE"}).to_string();
    let queue = [
        routed(
            std::slice::from_ref(&main),
            call("toolu_f45_held", script("held", "Wait here.")),
        ),
        routed(
            &[
                agent.clone(),
                "@match Wait here.".to_owned(),
                hold(&agent_gate),
            ],
            text("msg_f45_waited", "WAITED"),
        ),
        routed(
            std::slice::from_ref(&main),
            text("msg_f45_main", "MAIN-DONE"),
        ),
        routed(
            std::slice::from_ref(&main),
            call("toolu_f45_wf", script("writer", "Write the file.")),
        ),
        routed(
            &[agent.clone(), "@unless tool_result".to_owned()],
            tool_use_script("msg_f45_write", "toolu_f45_write", "Write", &write),
        ),
        routed(
            &[agent, "@match tool_result".to_owned()],
            text("msg_f45_agent", "AGENT-DONE"),
        ),
        routed(
            &[main.clone(), hold(&main_gate)],
            call("toolu_f45_none", json!({"name": "nope"})),
        ),
        routed(
            std::slice::from_ref(&main),
            text("msg_f45_queued", "QUEUED-DONE"),
        ),
        routed(&[main], text("msg_f45_note", "NOTIFIED")),
    ];
    let case = Case::new(dirs, &queue);
    let rules = json!({"permissions": {"allow": ["Workflow"], "ask": ["Write"]}});
    let running = case.run(&PIPED, &piped(), Some(rules));
    case.logged("[engine] workflow ended", 1);
    case.open("main");
    case.until("the queued record's last reply", |case| {
        let seq = case.requests(&["toolu_f45_none"]).first().copied();
        seq.is_some_and(|seq| case.at("response", seq).is_some())
    });
    case.open("agent");
    let ran = running.finish();
    ran.succeeded();
    let results = ran.results();
    let listed: Vec<_> = (results.iter())
        .map(|result| {
            let denials = result["permission_denials"].as_array().unwrap();
            let calls: Vec<_> = denials.iter().map(|d| d["tool_use_id"].clone()).collect();
            (result["result"].clone(), calls)
        })
        .collect();
    assert_eq!(
        listed,
        [
            (json!("MAIN-DONE"), vec![]),
            (json!("QUEUED-DONE"), vec![json!("toolu_f45_write")]),
            (json!("NOTIFIED"), vec![]),
        ]
    );
}

/// A case whose first Turn launches the workflow `toolu_f45_wf`, whose agent is denied its Write
/// once the gate `agent` opens; the main conversation answers with `replies`, a Turn each.
fn held_writer(replies: &[&str]) -> Case {
    let dirs = FreshDirs::new();
    let gate = Case::gate(&dirs, "agent");
    let file = dirs.workspace.join("agent.txt");
    let script = "export const meta = { name: 'writer', description: 'Write a file' };\nreturn await agent('Write the file.');\n";
    let launch = json!({ "script": script }).to_string();
    let write = json!({"file_path": file, "content": "AGENT-WROTE"}).to_string();
    let main = [r#"@match "name":"Workflow""#.to_owned()];
    let agent = |rule: &str| vec![r#"@unless "name":"Workflow""#.to_owned(), rule.to_owned()];
    let mut denied = agent("@unless tool_result");
    denied.push(hold(&gate));
    let mut queue = vec![
        routed(
            &main,
            tool_use_script("msg_f45", "toolu_f45_wf", "Workflow", &launch),
        ),
        routed(
            &denied,
            tool_use_script("msg_f45_write", "toolu_f45_write", "Write", &write),
        ),
        routed(
            &agent("@match tool_result"),
            text("msg_f45_agent", "AGENT-DONE"),
        ),
    ];
    queue.extend((replies.iter()).map(|reply| routed(&main, text("msg_f45_main", reply))));
    Case::new(dirs, &queue)
}

/// Each result's text, the calls it lists as denied and its Model's input and output tokens.
fn counted(ran: &Ran) -> Vec<(Value, Vec<Value>, (Value, Value))> {
    (ran.results().iter())
        .map(|result| {
            let denials = result["permission_denials"].as_array().unwrap();
            let calls = denials.iter().map(|d| d["tool_use_id"].clone()).collect();
            let usage = &result["modelUsage"][MODEL];
            let tokens = (usage["inputTokens"].clone(), usage["outputTokens"].clone());
            (result["result"].clone(), calls, tokens)
        })
        .collect()
}

/// With stdin still open, a workflow's end that comes after its Turn is taken up before the Turn
/// it starts: the results then count its agent's two requests and list its denied call once. Each
/// request is of 12 and 5 tokens.
#[test]
fn a_workflow_told_while_the_input_is_open_is_counted_once() {
    let case = held_writer(&["MAIN-DONE", "NOTIFIED", "EXTRA"]);
    let rules = json!({"permissions": {"allow": ["Workflow"], "ask": ["Write"]}});
    let line = format!("{}\n", piped().lines().next().unwrap());
    let mut running = case.run_with(&PIPED, &line, false, Some(rules), |_| {});
    case.logged("[engine] turn 1 end", 1);
    case.open("agent");
    case.until("notification before stdin closes", |case| {
        !case.requests(&["<task-notification>"]).is_empty()
    });
    drop(running.child.as_mut().unwrap().stdin.take());
    let ran = running.finish();
    ran.succeeded();
    let write = json!("toolu_f45_write");
    assert_eq!(
        counted(&ran),
        [
            (json!("MAIN-DONE"), vec![], (json!(24), json!(10))),
            (json!("NOTIFIED"), vec![write], (json!(60), json!(25))),
        ]
    );
}

/// With several results held, a workflow's denied call is listed with the result of the Turn that
/// launched it (workflow-agents-print.json, perm-ask; the comparator keeps a list for each Turn,
/// which the calls that Turn launched add to: chunk-nnhbb6n2.js, `Ot`).
#[test]
fn a_workflows_denial_joins_the_held_result_of_the_turn_that_launched_it() {
    let case = held_writer(&["MAIN-DONE", "QUEUED-DONE", "NOTIFIED", "EXTRA"]);
    let rules = json!({"permissions": {"allow": ["Workflow"], "ask": ["Write"]}});
    let running = case.run(&PIPED, &piped(), Some(rules));
    case.logged("[engine] turn 2 end", 1);
    case.open("agent");
    let ran = running.finish();
    ran.succeeded();
    let tokens = (json!(72), json!(30));
    let write = json!("toolu_f45_write");
    assert_eq!(
        counted(&ran),
        [
            (json!("MAIN-DONE"), vec![write], tokens.clone()),
            (json!("QUEUED-DONE"), vec![], tokens.clone()),
            (json!("NOTIFIED"), vec![], tokens),
        ]
    );
}
