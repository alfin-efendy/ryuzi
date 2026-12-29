//! Interactive plan mode on the Windows pseudo console.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    acting, assert_drawn_cursor, exit_by_ctrl_c_twice, fixture_rows, inverse_cells, keys, post,
    quick, row, text, tree, wait_for, wait_gone, Probe, Step, PRODUCT, VERSION,
};
use serde_json::Value;
use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

const PLAN: &str = "  ⏸ plan mode on (shift+tab to cycle)";
/// What the footer adds while a Turn runs. The reply is drawn before the Turn ends.
const TURN_RUNS: &str = "esc to interrupt";

fn footer(text: &str) -> &str {
    text.trim_end_matches("{agentsSuffix}")
}

// The dialog stays open until we answer. A key is for it only once its first frame is published,
// which can take a loaded machine longer than a settle. The tool's mark blinks: gone and back, it
// is on a later frame. Capture that frame immediately, before another settle can hide the mark.
fn wait_for_decision(label: &str, dialog: &str, marked_tool: &str) -> [Step; 3] {
    [
        wait_for(&format!("{label}-dialog"), dialog),
        quick(wait_gone(&format!("{label}-blink"), marked_tool)),
        quick(wait_for(label, marked_tool)),
    ]
}

/// plan-mode-120x40.expected.planFile and plan-ctrlg-and-names-120x40, w9-e2-names.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_file_is_named_once_without_creating_the_directory() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &["--respond", "reply:Named.", "--reply", "Again."],
    );
    let mut steps = vec![
        wait_for("composer", "plan mode on"),
        text("first", "Plan the marker."),
        keys("submit", &["Enter"]),
        wait_for("answer", "Named."),
        text("second", "Second prompt."),
        keys("again", &["Enter"]),
        wait_for("next", "Again."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    assert!(row(cap.screen("answer"), 39).starts_with(PLAN));
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let plans = probe.profile.join("plans");
    assert!(!plans.exists());
    let prefix = plans.join("plan-the-marker-").display().to_string();
    let path = regex::Regex::new(&format!(
        r"{}[a-z]+-[a-z]+\.md",
        regex::escape(&prefix.replace('\\', "\\\\"))
    ))
    .unwrap();
    let first = requests[0]["bodyUtf8"].str();
    assert!(first.contains("Plan mode is active"));
    let name = path.find(first).expect("Session plan file").as_str();
    assert!(requests[1]["bodyUtf8"].str().contains(name));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_questions() {
    let fixture = common::fixture("authorization/plan-mode-questions-120x40.json");
    let provider = &fixture["provider"];
    let cases = fixture["cases"].array();
    // Replay choice 2 via Shift+Tab as in authorization/prompt-digits-and-mode-cycle-120x40.
    let shortcuts = cases
        .iter()
        .filter(|case| matches!(case["name"].str(), "start-edit-yes" | "start-write-yes"));
    for (case, shortcut) in cases
        .iter()
        .map(|c| (c, false))
        .chain(shortcuts.map(|c| (c, true)))
    {
        let name = case["name"].str();
        let entry = &fixture["entries"][case["entry"].str()];
        let probe = Probe::new();
        let ws = probe.dir_of_length(if name.ends_with("bash-yes") { 66 } else { 62 });
        let folder = ws.display().to_string();
        probe.seed_profile(&[&ws]);
        let notes = ws.join("notes.txt");
        let original = "one\ntwo\nthree\n";
        fs::write(&notes, original).unwrap();
        let root = probe.dir("mock");
        let mut args = vec!["--reply".to_owned(), provider["reply"].str().to_owned()];
        for call in fixture["queues"][case["queue"].str()].array() {
            let id = call["id"].str();
            let script = root.join(format!("{id}.sse"));
            let input = call["input"]
                .to_text()
                .replace("{ws}", &folder.replace('\\', "\\\\"));
            fs::write(
                &script,
                tool_use_script(&format!("msg_{id}"), id, call["tool"].str(), &input),
            )
            .unwrap();
            args.extend(["--queue-events".into(), script.display().to_string()]);
        }
        let mock =
            MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
        let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
        for (i, key) in entry["keys"].array().iter().enumerate() {
            let label = format!("cycle-{i}");
            let shown = footer(entry["footers"].array()[i + 1].str());
            steps.push(acting(keys(&label, &[key.str()])));
            steps.push(wait_for(&label, shown));
        }
        steps.extend([
            wait_for("plan", "plan mode on"),
            text("prompt", provider["prompt"].str()),
            keys("submit", &["Enter"]),
        ]);
        let mut question = case
            .get("question")
            .map(|q| fixture_rows(&fixture["questions"][q.str()], 120, &folder))
            .unwrap_or_default();
        for (_, expected) in &mut question {
            *expected = expected
                .replace("{blink}", "● ")
                .replace("{ws}", &folder)
                .replace("{dashedRuleFullWidth}", &"╌".repeat(120));
        }
        if let Some(key) = case.get("key") {
            let (_, tool) = question
                .iter()
                .find(|(_, text)| text.starts_with("● "))
                .expect("marked tool row in question");
            steps.extend(wait_for_decision("ask", "Esc to cancel", tool));
            steps.push(keys(
                "answer",
                &[if shortcut { "Shift+Tab" } else { key.str() }],
            ));
        }
        let done = if case.get("key").map(Json::str) == Some("Esc") {
            "plan mode on"
        } else {
            "DONE"
        };
        // The footer is back, or the reply is drawn, before the Turn ends: until then the call's
        // row is that of a running one.
        steps.extend([wait_for("answered", done), wait_gone("done", TURN_RUNS)]);
        steps.extend(exit_by_ctrl_c_twice());
        let argv = entry["argv"].strings();
        let cap = probe.launch_with(
            &argv.iter().map(String::as_str).collect::<Vec<_>>(),
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", provider["model"].str().into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "{name}");
        for (i, expected) in entry["footers"].array().iter().enumerate() {
            let label = if i == 0 {
                "composer".to_owned()
            } else {
                format!("cycle-{}", i - 1)
            };
            assert_eq!(
                row(cap.screen(&label), 39),
                footer(expected.str()),
                "{name} {label}"
            );
        }
        for (i, expected) in question {
            let actual = row(cap.screen("ask"), i).replace('\u{a0}', " ");
            assert_eq!(actual, expected, "{name} row {i}");
        }
        let outcome = &fixture["outcomes"][case["outcome"].str()];
        for (i, expected) in fixture_rows(outcome, 120, &folder) {
            let actual = row(cap.screen("done"), i).replace('\u{a0}', " ");
            let expected = if shortcut && i == 39 {
                footer(fixture["entries"]["cycle"]["footers"][1].str())
            } else {
                footer(&expected)
            };
            assert_eq!(actual, expected, "{name} outcome row {i}");
        }
        let requests = mock.finish();
        assert_eq!(requests.len() as i64, case["requests"].integer(), "{name}");
        // plan-mode-questions-120x40.json, firstRequest, and
        // ask-user-question-invalid-and-modes-120x40.json, s6-plan:
        // the initial instructions stay at index 1 across tool results.
        let requests: Vec<Value> = requests
            .iter()
            .map(|r| serde_json::from_str(r["bodyUtf8"].str()).unwrap())
            .collect();
        assert_reminder(&requests);
        assert_eq!(requests[0]["messages"].as_array().unwrap().len(), 2);
        for (i, (id, request)) in case["results"]
            .strings()
            .iter()
            .zip(&requests[1..])
            .enumerate()
        {
            let messages = request["messages"].as_array().unwrap();
            let tail = &messages.last().unwrap()["content"][0];
            assert_eq!(tail["cache_control"]["type"], "ephemeral");
            // Only the shortcut leaves Plan on the last result. The fixture's
            // Enter cases in plan-mode-questions-120x40.json stay in Plan.
            let messages = if shortcut && i + 1 == case["results"].array().len() {
                let (exit, before) = messages.split_last().unwrap();
                assert_eq!(exit["role"], "system");
                assert_eq!(tail["text"], exited_plan_mode_text(None));
                before
            } else {
                messages.as_slice()
            };
            assert_eq!(messages.len(), 4 + 2 * i, "{name} {id}");
            let last = messages.last().unwrap();
            assert_eq!(last["role"], "user");
            let result = &last["content"][0];
            assert_eq!(result["type"], "tool_result");
            assert_eq!(result["tool_use_id"], id.as_str());
            assert_eq!(
                result["content"],
                fixture["toolResults"][id.as_str()]
                    .str()
                    .replace("{ws}", &folder)
            );
        }
        assert_eq!(tree(&ws), case["files"].strings(), "{name}");
        let expected = if name.ends_with("edit-yes") {
            "one\n2\nthree\n"
        } else {
            original
        };
        assert_eq!(fs::read_to_string(notes).unwrap(), expected, "{name}");
        if name.ends_with("write-yes") {
            assert_eq!(fs::read_to_string(ws.join("new.txt")).unwrap(), "hello\n");
        }
    }
}

const PLAN_TEXT: &str = "## Plan\n\n1. Create the marker directory.\n2. Report back.\n";
const PLAN_TEXT_2: &str =
    "## Plan\n\n1. Create the marker directory.\n2. Add a test step.\n3. Report back.\n";

enum Script {
    WritePlan {
        id: &'static str,
        content: String,
    },
    WriteFile {
        id: &'static str,
        path: String,
        content: &'static str,
    },
    ExitPlanMode {
        id: &'static str,
        plan: String,
        hold: bool,
    },
    Text(&'static str),
}

/// Probe-owned loopback server matching plan-dialog-no-auto-120x40.json's mock:
/// reads the Session's plan file path from the plan-mode reminder in each request
/// and substitutes it into queued Write calls.
struct PlanMock {
    port: u16,
    requests: Arc<Mutex<Vec<Value>>>,
    gate: Arc<(Mutex<bool>, Condvar)>,
    shutdown: Arc<Mutex<bool>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl PlanMock {
    fn start(scripts: Vec<Script>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let shutdown = Arc::new(Mutex::new(false));
        let queue = Arc::new(Mutex::new(VecDeque::from(scripts)));
        let reqs = requests.clone();
        let g = gate.clone();
        let stop = shutdown.clone();
        let thread = thread::spawn(move || {
            let mut plan_path: Option<String> = None;
            let mut seq = 0usize;
            for stream in listener.incoming().flatten() {
                let Some((method, target, body)) = read_http(&stream) else {
                    continue;
                };
                if method == "POST" && target == "/__mock/shutdown" {
                    *stop.lock().unwrap() = true;
                    write_empty(stream);
                    break;
                }
                if method == "POST" && target == "/__mock/release" {
                    let (lock, cvar) = &*g;
                    *lock.lock().unwrap() = true;
                    cvar.notify_all();
                    write_empty(stream);
                    continue;
                }
                if let Some(found) = extract_plan_path(&body) {
                    plan_path = Some(found);
                }
                let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                reqs.lock().unwrap().push(parsed);
                let next = queue.lock().unwrap().pop_front();
                seq += 1;
                let msg = format!("msg_plan_{seq}");
                let sse = match next {
                    Some(Script::WritePlan { id, content }) => {
                        let path = plan_path.clone().expect("plan file path in request");
                        let input = serde_json::json!({ "file_path": path, "content": content });
                        tool_use_script(&msg, id, "Write", &input.to_string())
                    }
                    Some(Script::WriteFile { id, path, content }) => {
                        let input = serde_json::json!({ "file_path": path, "content": content });
                        tool_use_script(&msg, id, "Write", &input.to_string())
                    }
                    Some(Script::ExitPlanMode { id, plan, hold }) => {
                        let input = serde_json::json!({ "plan": plan });
                        let sse = tool_use_script(&msg, id, "ExitPlanMode", &input.to_string());
                        if hold {
                            let gate = g.clone();
                            thread::spawn(move || {
                                let (lock, cvar) = &*gate;
                                let mut open = lock.lock().unwrap();
                                while !*open {
                                    open = cvar.wait(open).unwrap();
                                }
                                write_sse(stream, &sse);
                            });
                            continue;
                        }
                        sse
                    }
                    Some(Script::Text(reply)) => text_script(&msg, reply),
                    None => text_script(&msg, "ok"),
                };
                write_sse(stream, &sse);
            }
        });
        Self {
            port,
            requests,
            gate,
            shutdown,
            thread: Some(thread),
        }
    }

    fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    fn release_url(&self) -> String {
        format!("http://127.0.0.1:{}/__mock/release", self.port)
    }

    fn finish(mut self) -> Vec<Value> {
        {
            let (lock, cvar) = &*self.gate;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
        *self.shutdown.lock().unwrap() = true;
        if let Ok(mut conn) = TcpStream::connect(("127.0.0.1", self.port)) {
            let _ = conn.write_all(
                b"POST /__mock/shutdown HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            let _ = conn.read_to_end(&mut Vec::new());
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for PlanMock {
    fn drop(&mut self) {
        if self.thread.is_some() {
            let (lock, cvar) = &*self.gate;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
            if let Ok(mut conn) = TcpStream::connect(("127.0.0.1", self.port)) {
                let _ = conn.write_all(
                    b"POST /__mock/shutdown HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
        }
    }
}

fn read_http(mut stream: &TcpStream) -> Option<(String, String, String)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
    };
    let head = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = head.lines();
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    let content_len = lines
        .find_map(|line| {
            let (name, val) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| val.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0);
    let body_start = header_end + 4;
    while buf.len() < body_start + content_len {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = String::from_utf8_lossy(&buf[body_start..body_start + content_len]).into_owned();
    Some((method, target, body))
}

fn write_empty(mut stream: TcpStream) {
    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
}

fn write_sse(mut stream: TcpStream, body: &str) {
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

fn extract_plan_path(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let messages = value["messages"].as_array()?;
    let re =
        regex::Regex::new(r"(?:Create the plan at |Read the existing plan at )([^\r\n]+?\.md)")
            .unwrap();
    for msg in messages {
        let text = msg["content"]
            .as_str()
            .or_else(|| msg["content"][0]["text"].as_str())
            .unwrap_or_default();
        if let Some(cap) = re.captures(text) {
            return Some(cap[1].to_owned());
        }
    }
    None
}

fn plan_probe() -> (Probe, std::path::PathBuf) {
    let mut probe = Probe::new();
    probe.home = probe.profile.parent().unwrap().to_path_buf();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    (probe, ws)
}

const SWITCH_ID: &str = "11111111-1111-4111-8111-111111111111";
const ACCEPT: &str = "  ⏵⏵ accept edits on (shift+tab to cycle)";

/// MEASURED-5.md, r5-question-switch.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_mode_after_permission_switch() {
    permission_switch(&["--resume", SWITCH_ID], false, ACCEPT);
}

/// MEASURED-6.md, r6-q-dontask.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_mode_after_permission_switch_dontask() {
    permission_switch(&["--resume", SWITCH_ID], true, ACCEPT);
}

/// MEASURED-6.md, r6-q-continue.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_mode_after_permission_switch_continue() {
    permission_switch(&["--continue"], false, ACCEPT);
}

/// MEASURED-6.md, r6-q-picker.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_mode_after_permission_switch_picker() {
    permission_switch(&[], false, common::shell::DEFAULT_FOOTER);
}

fn permission_switch(second: &[&str], dont_ask: bool, expected: &str) {
    let (probe, ws) = plan_probe();
    let mut first = vec!["--session-id", SWITCH_ID];
    if dont_ask {
        probe.write_settings(r#"{"permissions":{"defaultMode":"dontAsk"}}"#);
        first.extend(["--permission-mode", "default"]);
    }
    let note = ws.join("note.txt");
    let mock = PlanMock::start(vec![
        Script::WriteFile {
            id: "toolu_note",
            path: note.display().to_string(),
            content: "note",
        },
        Script::Text("Saved reply."),
        Script::Text("Second reply."),
    ]);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
    ];
    if dont_ask {
        // permission-default-mode-first-prompt-120x40.json, user-dontAsk.
        let mut steps = vec![wait_for("composer", "claude-opus-5-5")];
        steps.extend(exit_by_ctrl_c_twice());
        let fresh = probe.launch_with(&[], &ws, (120, 40), &steps, &env);
        assert_eq!(fresh.exit_code(), 0);
        assert_eq!(
            row(fresh.screen("composer"), 39).trim_end_matches("  ← for agents"),
            "  ⏵⏵ don't ask on (shift+tab to cycle)"
        );
    }
    let mut steps = vec![
        wait_for("composer", "claude-opus-5-5"),
        text("prompt", "Write a note."),
        keys("submit", &["Enter"]),
        wait_for("asks", "Do you want to create note.txt?"),
        keys("accept", &["Down", "Enter"]),
        wait_for("saved", "Saved reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let first = probe.launch_with(&first, &ws, (120, 40), &steps, &env);
    assert_eq!(first.exit_code(), 0);
    assert!(row(first.screen("saved"), 39).contains("accept edits on"));
    assert!(note.exists());
    let mut steps = Vec::new();
    if second.is_empty() {
        steps.extend([
            wait_for("composer", "claude-opus-5-5"),
            text("list", "/resume"),
            keys("open", &["Enter"]),
            keys("choose", &["Enter"]),
        ]);
    }
    steps.extend([
        wait_for("resume", "Saved reply."),
        text("next", "Next."),
        keys("submit", &["Enter"]),
        wait_for("done", "Second reply."),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let second = probe.launch_with(second, &ws, (120, 40), &steps, &env);
    assert_eq!(second.exit_code(), 0);
    for label in ["resume", "done"] {
        assert_eq!(
            row(second.screen(label), 39).trim_end_matches("  ← for agents"),
            expected,
            "{label}"
        );
    }
    mock.finish();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_mode_plan_file_grant() {
    resume_plan(false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_mode_after_plan_approval() {
    resume_plan(true);
}

fn resume_plan(approve: bool) {
    let (probe, ws) = plan_probe();
    let id = "11111111-1111-4111-8111-111111111111";
    let note = ws.join("note.txt");
    let mut scripts = vec![Script::WritePlan {
        id: "toolu_initial",
        content: PLAN_TEXT.into(),
    }];
    let mut first = vec![
        wait_for("composer", "plan mode on"),
        text("prompt", "Plan the marker."),
        keys("submit", &["Enter"]),
    ];
    if approve {
        scripts.push(Script::ExitPlanMode {
            id: "toolu_exit",
            plan: PLAN_TEXT.into(),
            hold: false,
        });
        first.extend([
            wait_for("dialog", "Would you like to proceed?"),
            keys("approve", &["Enter"]),
        ]);
    }
    scripts.push(Script::Text("Saved reply."));
    first.push(wait_for("saved", "Saved reply."));
    first.extend(exit_by_ctrl_c_twice());
    let mut second = vec![
        wait_for("resume", "Saved reply."),
        text("next", "Revise the plan and write a note."),
        keys("submit", &["Enter"]),
    ];
    if approve {
        scripts.push(Script::Text("Second reply."));
        second.push(wait_for("done", "Second reply."));
    } else {
        scripts.extend([
            Script::WritePlan {
                id: "toolu_revise",
                content: PLAN_TEXT_2.into(),
            },
            Script::WriteFile {
                id: "toolu_note",
                path: note.display().to_string(),
                content: "note",
            },
        ]);
        second.extend([
            wait_for("asks", "Do you want to create note.txt?"),
            keys("cancel", &["Esc"]),
            wait_for("done", "Rejected write to note.txt"),
        ]);
    }
    second.extend(exit_by_ctrl_c_twice());
    let mock = PlanMock::start(scripts);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
    ];
    let saved = probe.launch_with(
        &["--session-id", id, "--permission-mode", "plan"],
        &ws,
        (120, 40),
        &first,
        &env,
    );
    assert_eq!(saved.exit_code(), 0);
    let file = plan_file_in(&probe.profile);
    assert_eq!(fs::read_to_string(&file).unwrap(), PLAN_TEXT);
    if approve {
        assert!(row(saved.screen("saved"), 39).contains("accept edits on"));
    }
    let resumed = probe.launch_with(&["--resume", id], &ws, (120, 40), &second, &env);
    assert_eq!(resumed.exit_code(), 0);
    for label in ["resume", "done"] {
        assert_eq!(
            row(resumed.screen(label), 39).trim_end_matches("  ← for agents"),
            if approve {
                common::shell::DEFAULT_FOOTER
            } else {
                PLAN
            }
        );
    }
    if !approve {
        assert_eq!(fs::read_to_string(file).unwrap(), PLAN_TEXT_2);
        assert!(!note.exists());
    }
    mock.finish();
}

fn plan_file_in(profile: &std::path::Path) -> std::path::PathBuf {
    let plans = profile.join("plans");
    let entries: Vec<_> = fs::read_dir(&plans)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1, "expected one plan file in {plans:?}");
    entries[0].clone()
}

fn plan_shown(home: &std::path::Path, file: &std::path::Path) -> String {
    let rel = file.strip_prefix(home).unwrap();
    format!("~\\{}", rel.display())
}

fn plan_substitute(raw: &str, shown_path: &str, columns: usize) -> String {
    let mut s = raw
        .replace("Claude", PRODUCT)
        .replace("{productName}", PRODUCT)
        .replace("{version}", VERSION)
        .replace("{upperRuleFullWidth}", &"▔".repeat(columns))
        .replace("{upperRule75}", &"▔".repeat(75))
        .replace("{ruleFullWidth}", &"─".repeat(columns))
        .replace("{rule116}", &"─".repeat(columns - 4))
        .replace("{dashedRule116}", &"╌".repeat(columns - 4))
        .replace("{agentsSuffix}", "")
        .replace(
            r"~\profile\plans\plan-the-marker-{adj}-{noun}.md",
            shown_path,
        );
    if let Some((prefix, suffix)) = s.split_once("{padTo119}") {
        let pad = (columns - 1).saturating_sub(prefix.chars().count());
        s = format!("{prefix}{}{suffix}", " ".repeat(pad));
    }
    s
}

fn assert_plan_rows(screen: &Json, rows: &Json, shown_path: &str, context: &str) {
    for (i, raw) in fixture_rows(rows, 120, "") {
        if raw.contains("{pastVerb}")
            || raw.contains("{logo}")
            || raw.contains("{activeModelLabel}")
            || raw.contains("{workspace}")
        {
            continue;
        }
        // ADR 0041 deliberate difference: Ryuzi draws nothing on row 35 for auto mode disabled.
        if raw == "{autoModeDisabledNotice}" {
            assert_eq!(row(screen, i), "", "{context} row {i}");
            continue;
        }
        let expected = plan_substitute(&raw, shown_path, 120);
        let actual = row(screen, i).replace('\u{a0}', " ");
        assert_eq!(actual, expected, "{context} row {i}");
    }
}

fn approved_tool_result(plan_file: &std::path::Path, plan: &str) -> String {
    format!(
        "User has approved your plan. You can now start coding. Start with updating your todo list if applicable\n\n\
         Your plan has been saved to: {}\n\
         You can refer back to it if needed during implementation.\n\n\
         ## Approved Plan:\n{plan}",
        plan_file.display()
    )
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_ctrl_g_saves() {
    plan_ctrl_g(false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_ctrl_g_failure() {
    plan_ctrl_g(true);
}

fn plan_ctrl_g(fail: bool) {
    use common::shell::sleep;
    let fixture = common::fixture("authorization/plan-ctrlg-and-names-120x40.json");
    let (probe, ws) = plan_probe();
    let (name, action, pings, returned, duration) = if fail {
        ("edfail.cmd", "exit /b 3", 2, "quit unexpectedly", 8000)
    } else {
        (
            "edstub.cmd",
            ">>\"%~1\" echo 3. Step added by the editor stub.\r\nexit /b 0",
            3,
            "plan saved",
            5000,
        )
    };
    let stub = probe.home.join(name);
    fs::write(
        &stub,
        format!(
            "@echo off\r\n>\"%~dp0edit.log\" echo %*\r\nping -n {pings} 127.0.0.1 >nul\r\n{action}\r\n"
        ),
    )
    .unwrap();
    let mock = PlanMock::start(vec![
        Script::WritePlan {
            id: "toolu_c08_090251",
            content: PLAN_TEXT.into(),
        },
        Script::ExitPlanMode {
            id: "toolu_c08_090252",
            plan: PLAN_TEXT.into(),
            hold: false,
        },
    ]);
    let mut steps = vec![
        wait_for("composer", "plan mode on"),
        text("prompt", "Plan the marker."),
        keys("submit", &["Enter"]),
        wait_for("dialog", "Would you like to proceed?"),
        quick(keys("edit", &["Ctrl+G"])),
        sleep("blank", 300),
        quick(wait_for("returned", returned)),
        quick(sleep("still", duration - 500)),
        sleep("expired", 1000),
        keys("reject", &["Esc"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("VISUAL", stub.display().to_string()),
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    let file = plan_file_in(&probe.profile);
    let shown = plan_shown(&probe.home, &file);
    let steps = fixture["steps"].array();
    let errors = &fixture["cases"].array()[0]["rows"];
    let (returned, expired, bytes) = if fail {
        (
            &errors["after the editor"],
            &errors["8 s after the editor"],
            PLAN_TEXT,
        )
    } else {
        assert_plan_rows(cap.screen("dialog"), &steps[0]["rows"], &shown, "dialog");
        (
            &steps[1]["rows"],
            &steps[2]["rows"],
            fixture["expected"]["planFileBytesUtf8"].str(),
        )
    };
    for label in ["returned", "still"] {
        assert_plan_rows(cap.screen(label), returned, &shown, label);
    }
    assert_plan_rows(cap.screen("expired"), expired, &shown, "expired");
    for i in 0..40 {
        assert_eq!(row(cap.screen("blank"), i), "");
    }
    assert_eq!(
        fs::read_to_string(probe.home.join("edit.log"))
            .unwrap()
            .trim(),
        format!("\"{}\"", file.display())
    );
    assert_eq!(fs::read_to_string(file).unwrap(), bytes);
    assert_eq!(mock.finish().len(), 2);
    assert_eq!(cap.exit_code(), 0);
}

fn exited_plan_mode_text(plan_file: Option<&std::path::Path>) -> String {
    match plan_file {
        Some(path) => format!(
            "## Exited Plan Mode\n\nYou have exited plan mode. You can now make edits, run tools, and take actions. The plan file is located at {} if you need to reference it.",
            path.display()
        ),
        None => "## Exited Plan Mode\n\nYou have exited plan mode. You can now make edits, run tools, and take actions.".into(),
    }
}

/// Replays fixtures/authorization/plan-dialog-no-auto-120x40.json:
/// steps (w9-e1-accept), w9-e1-shifttab, w9-e1-shifttab2, w9-e1-feedback and w9-e1-tall.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_dialog_no_auto() {
    let fixture = common::fixture("authorization/plan-dialog-no-auto-120x40.json");
    let steps_spec = fixture["steps"].array();

    // 1. Main steps (w9-e1-accept) + verify acceptEdits applies to a later Write.
    {
        let (probe, ws) = plan_probe();
        let marker = ws.join("after.txt");
        let mock = PlanMock::start(vec![
            Script::WritePlan {
                id: "toolu_c08_090151",
                content: PLAN_TEXT.into(),
            },
            Script::ExitPlanMode {
                id: "toolu_c08_090152",
                plan: PLAN_TEXT.into(),
                hold: false,
            },
            Script::Text("Coding done."),
            Script::WriteFile {
                id: "toolu_c08_after",
                path: marker.display().to_string(),
                content: "auto-accepted\n",
            },
            Script::Text("Wrote after."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog", "Would you like to proceed?"),
            acting(keys("focus3", &["Down", "Down", "Down"])),
            wait_for("focus3", "❯ 3. Tell Ryuzi what to change"),
            acting(keys("arrows", &["Up", "Up", "Up"])),
            wait_for("arrows", "❯ 1. Yes, auto-accept edits"),
            keys("approve", &["Enter"]),
            wait_for("reply", "Coding done."),
            wait_gone("done", TURN_RUNS),
            text("followup", "Write after."),
            keys("submit2", &["Enter"]),
            wait_for("after", "Wrote after."),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "w9-e1-accept");
        let plan_file = plan_file_in(&probe.profile);
        let shown = plan_shown(&probe.home, &plan_file);
        assert_plan_rows(
            cap.screen("dialog"),
            &steps_spec[0]["rows"],
            &shown,
            "w9-e1-accept dialog",
        );
        assert!(
            inverse_cells(cap.screen("dialog")).is_empty(),
            "w9-e1-accept drawnCursor should be null"
        );
        assert_plan_rows(
            cap.screen("arrows"),
            &steps_spec[1]["rows"],
            &shown,
            "w9-e1-accept arrows",
        );
        assert_plan_rows(
            cap.screen("done"),
            &steps_spec[2]["rows"],
            &shown,
            "w9-e1-accept done",
        );
        // The draft spacer is NBSP. row() removes ASCII padding only.
        assert_eq!(row(cap.screen("done"), 37), "❯\u{a0}");
        assert_eq!(fs::read_to_string(&marker).unwrap(), "auto-accepted\n");
        let requests = mock.finish();
        assert_eq!(requests.len(), 5, "w9-e1-accept requests");
        assert_reminder(&requests);
        let msgs = requests[2]["messages"].as_array().unwrap();
        let sys = msgs.last().unwrap();
        assert_eq!(sys["role"], "system");
        assert_eq!(
            sys["content"][0]["text"],
            exited_plan_mode_text(Some(&plan_file))
        );
        let user = &msgs[msgs.len() - 2];
        assert_eq!(user["role"], "user");
        let result = &user["content"][0];
        assert_eq!(result["type"], "tool_result");
        assert_eq!(result["tool_use_id"], "toolu_c08_090152");
        assert_eq!(
            result["content"],
            approved_tool_result(&plan_file, PLAN_TEXT)
        );
        assert!(result.get("is_error").is_none());
    }

    // 2. w9-e1-shifttab and w9-e1-shifttab2.
    for (case_idx, id_write, id_exit, nav) in [
        (0usize, "toolu_c08_090153", "toolu_c08_090154", &[][..]),
        (
            1usize,
            "toolu_c08_090157",
            "toolu_c08_090158",
            &["Down"][..],
        ),
    ] {
        let case = &fixture["cases"].array()[case_idx];
        let name = case["name"].str();
        let (probe, ws) = plan_probe();
        let mock = PlanMock::start(vec![
            Script::WritePlan {
                id: id_write,
                content: PLAN_TEXT.into(),
            },
            Script::ExitPlanMode {
                id: id_exit,
                plan: PLAN_TEXT.into(),
                hold: false,
            },
            Script::Text("Coding done."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog", "Would you like to proceed?"),
        ];
        if !nav.is_empty() {
            steps.push(acting(keys("nav", nav)));
            steps.push(wait_for("nav", "❯ 2. Yes, manually approve edits"));
        }
        steps.push(keys("shifttab", &["Shift+Tab"]));
        steps.push(wait_for("reply", "Coding done."));
        steps.push(wait_gone("done", TURN_RUNS));
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "{name}");
        let plan_file = plan_file_in(&probe.profile);
        let shown = plan_shown(&probe.home, &plan_file);
        if !nav.is_empty() {
            assert_plan_rows(cap.screen("nav"), &case["rows"]["after Down"], &shown, name);
        }
        assert_plan_rows(
            cap.screen("done"),
            &case["rows"]["after Shift+Tab"],
            &shown,
            name,
        );
        let requests = mock.finish();
        assert_eq!(requests.len(), 3, "{name}");
        let msgs = requests[2]["messages"].as_array().unwrap();
        assert_eq!(
            msgs.last().unwrap()["content"][0]["text"],
            exited_plan_mode_text(Some(&plan_file))
        );
        let content = msgs[msgs.len() - 2]["content"].as_array().unwrap();
        assert_eq!(content.len(), 1, "{name}");
        assert_eq!(content[0]["tool_use_id"], id_exit);
        assert_eq!(
            content[0]["content"],
            approved_tool_result(&plan_file, PLAN_TEXT)
        );
    }

    // 3. w9-e1-feedback: Down, Down, type 'Add a test step.', Shift+Tab.
    {
        let case = &fixture["cases"].array()[2];
        let (probe, ws) = plan_probe();
        let mock = PlanMock::start(vec![
            Script::WritePlan {
                id: "toolu_c08_090159",
                content: PLAN_TEXT.into(),
            },
            Script::ExitPlanMode {
                id: "toolu_c08_090160",
                plan: PLAN_TEXT.into(),
                hold: false,
            },
            Script::Text("Coding done."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog", "Would you like to proceed?"),
            keys("down", &["Down", "Down"]),
            acting(text("typed", "Add a test step.")),
            wait_for("typed", "❯ 3. Add a test step."),
            keys("shifttab", &["Shift+Tab"]),
            wait_for("reply", "Coding done."),
            wait_gone("done", TURN_RUNS),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "w9-e1-feedback");
        let plan_file = plan_file_in(&probe.profile);
        let shown = plan_shown(&probe.home, &plan_file);
        assert_plan_rows(
            cap.screen("typed"),
            &case["rows"]["after typing"],
            &shown,
            "w9-e1-feedback typed",
        );
        assert_plan_rows(
            cap.screen("done"),
            &case["rows"]["after Shift+Tab"],
            &shown,
            "w9-e1-feedback done",
        );
        let requests = mock.finish();
        assert_eq!(requests.len(), 3, "w9-e1-feedback");
        let msgs = requests[2]["messages"].as_array().unwrap();
        assert_eq!(
            msgs.last().unwrap()["content"][0]["text"],
            exited_plan_mode_text(Some(&plan_file))
        );
        let content = msgs[msgs.len() - 2]["content"].as_array().unwrap();
        assert_eq!(content.len(), 2, "w9-e1-feedback blocks");
        assert_eq!(content[0]["tool_use_id"], "toolu_c08_090160");
        assert_eq!(
            content[0]["content"],
            approved_tool_result(&plan_file, PLAN_TEXT)
        );
        assert_eq!(content[1]["type"], "text");
        assert_eq!(content[1]["text"], "Add a test step.");
    }

    // 4. w9-e1-tall: 60-line tall plan, PageDown, PageDown, PageUp, Down, Enter -> default mode.
    {
        let case = &fixture["cases"].array()[3];
        let mut tall = String::from("## Tall plan\n\n");
        for i in 1..=60 {
            tall.push_str(&format!("{i}. Step {i} of the tall plan.\n"));
        }
        let (probe, ws) = plan_probe();
        let mock = PlanMock::start(vec![
            Script::WritePlan {
                id: "toolu_c08_090155",
                content: tall.clone(),
            },
            Script::ExitPlanMode {
                id: "toolu_c08_090156",
                plan: tall.clone(),
                hold: false,
            },
            Script::Text("Coding done."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog", "Would you like to proceed?"),
            // Each row is one that the screen before it does not show.
            acting(keys("pd1", &["PageDown"])),
            wait_for("pd1", " 34. Step 34 of"),
            acting(keys("pd2", &["PageDown"])),
            wait_for("pd2", " 48. Step 48 of"),
            acting(keys("pu1", &["PageUp"])),
            wait_for("pu1", " 7. Step 7 of"),
            acting(keys("down", &["Down"])),
            wait_for("down", "❯ 2. Yes, manually approve edits"),
            keys("approve", &["Enter"]),
            wait_for("reply", "Coding done."),
            wait_gone("done", TURN_RUNS),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "w9-e1-tall");
        let plan_file = plan_file_in(&probe.profile);
        let shown = plan_shown(&probe.home, &plan_file);
        for (label, key) in [
            ("dialog", "dialog"),
            ("pd1", "after PageDown"),
            ("pd2", "after the second PageDown"),
            ("pu1", "after PageUp"),
            ("down", "after Down"),
            ("done", "after Enter"),
        ] {
            assert_plan_rows(
                cap.screen(label),
                &case["rows"][key],
                &shown,
                &format!("w9-e1-tall {label}"),
            );
        }
        let requests = mock.finish();
        assert_eq!(requests.len(), 3, "w9-e1-tall");
        let msgs = requests[2]["messages"].as_array().unwrap();
        assert_eq!(
            msgs.last().unwrap()["content"][0]["text"],
            exited_plan_mode_text(Some(&plan_file))
        );
        assert_eq!(
            msgs[msgs.len() - 2]["content"][0]["content"],
            approved_tool_result(&plan_file, &tall)
        );
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_dialog_empty_shift_tab() {
    let fixture = common::fixture("authorization/plan-dialog-no-auto-outcomes-120x40.json");
    let case = &fixture["cases"].array()[0];
    let (probe, ws) = plan_probe();
    let mock = PlanMock::start(vec![
        Script::WritePlan {
            id: "toolu_c08_100421",
            content: PLAN_TEXT.into(),
        },
        Script::ExitPlanMode {
            id: "toolu_c08_100422",
            plan: PLAN_TEXT.into(),
            hold: false,
        },
        Script::Text("Coding done."),
    ]);
    let mut steps = vec![
        wait_for("composer", "plan mode on"),
        text("prompt", "Plan the marker."),
        keys("submit", &["Enter"]),
        wait_for("dialog", "Would you like to proceed?"),
        acting(keys("focus3", &["Down", "Down"])),
        wait_for("focus3", "❯ 3. Tell Ryuzi what to change"),
        keys("answer", &["Shift+Tab"]),
        wait_for("reply", "Coding done."),
        wait_gone("done", TURN_RUNS),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(cap.exit_code(), 0, "w10-e4-shifttab3");
    assert_eq!(
        row(cap.screen("focus3"), 36),
        "   ❯ 3. Tell Ryuzi what to change"
    );
    assert_drawn_cursor(cap.screen("focus3"), 36, 8, "w10-e4-shifttab3");
    let plan_file = plan_file_in(&probe.profile);
    let shown = plan_shown(&probe.home, &plan_file);
    assert_plan_rows(
        cap.screen("done"),
        &case["rows"]["after Shift+Tab"],
        &shown,
        "w10-e4-shifttab3",
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 3, "w10-e4-shifttab3");
    let msgs = requests[2]["messages"].as_array().unwrap();
    assert_eq!(
        &msgs[msgs.len() - 2..],
        &[
            serde_json::json!({
                "role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_c08_100422",
                "content":approved_tool_result(&plan_file, PLAN_TEXT)}]
            }),
            serde_json::json!({
                "role":"system","content":[{"type":"text","text":exited_plan_mode_text(Some(&plan_file)),
                "cache_control":{"type":"ephemeral"}}]
            }),
        ]
    );
}

/// Replays fixtures/authorization/plan-dialog-no-auto-outcomes-120x40.json:
/// steps (w10-e4-enter3), w10-e4-enter3-empty, w10-e4-choice2 and Esc.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_dialog_no_auto_outcomes() {
    let fixture = common::fixture("authorization/plan-dialog-no-auto-outcomes-120x40.json");
    let steps_spec = fixture["steps"].array();

    // 1. Main steps (w10-e4-enter3): feedback rejection -> revised plan -> approval.
    {
        let (probe, ws) = plan_probe();
        let mock = PlanMock::start(vec![
            Script::WritePlan {
                id: "toolu_c08_100411",
                content: PLAN_TEXT.into(),
            },
            Script::ExitPlanMode {
                id: "toolu_c08_100412",
                plan: PLAN_TEXT.into(),
                hold: false,
            },
            Script::WritePlan {
                id: "toolu_c08_100413",
                content: PLAN_TEXT_2.into(),
            },
            Script::ExitPlanMode {
                id: "toolu_c08_100414",
                plan: PLAN_TEXT_2.into(),
                hold: false,
            },
            Script::Text("Coding done."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog1", "Would you like to proceed?"),
            keys("down", &["Down", "Down"]),
            wait_for("focus3", "❯ 3. Tell Ryuzi what to change"),
            text("feedback", "Add a test step."),
            wait_for("typed", "❯ 3. Add a test step."),
            keys("reject", &["Enter"]),
            wait_for("dialog2", "2. Add a test step."),
            keys("approve", &["Enter"]),
            wait_for("reply", "Coding done."),
            wait_gone("done", TURN_RUNS),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "w10-e4-enter3");
        let plan_file = plan_file_in(&probe.profile);
        let shown = plan_shown(&probe.home, &plan_file);
        assert_plan_rows(
            cap.screen("dialog1"),
            &steps_spec[0]["rows"],
            &shown,
            "w10-e4-enter3 dialog1",
        );
        assert_plan_rows(
            cap.screen("focus3"),
            &steps_spec[1]["rows"],
            &shown,
            "w10-e4-enter3 focus3",
        );
        assert_drawn_cursor(cap.screen("focus3"), 36, 8, "w10-e4-enter3 focus3 cursor");
        assert_plan_rows(
            cap.screen("typed"),
            &steps_spec[2]["rows"],
            &shown,
            "w10-e4-enter3 typed",
        );
        assert_drawn_cursor(cap.screen("typed"), 36, 24, "w10-e4-enter3 typed cursor");
        assert_plan_rows(
            cap.screen("dialog2"),
            &steps_spec[3]["rows"],
            &shown,
            "w10-e4-enter3 dialog2",
        );
        assert_plan_rows(
            cap.screen("done"),
            &steps_spec[4]["rows"],
            &shown,
            "w10-e4-enter3 done",
        );
        let requests = mock.finish();
        assert_eq!(requests.len(), 5, "w10-e4-enter3 requests");
        // Request 2 carries the feedback rejection and echoes planFilePath on ExitPlanMode.
        let req2 = requests[2]["messages"].as_array().unwrap();
        let echoed = req2
            .iter()
            .find_map(|m| {
                m["content"]
                    .as_array()?
                    .iter()
                    .find(|b| b["type"] == "tool_use" && b["id"] == "toolu_c08_100412")
            })
            .expect("echoed ExitPlanMode");
        assert_eq!(echoed["input"]["plan"], PLAN_TEXT);
        assert_eq!(
            echoed["input"]["planFilePath"],
            plan_file.display().to_string()
        );
        let rejected: Value =
            serde_json::from_str(fixture["expected"]["wire"]["rejectedWithFeedback"].str())
                .unwrap();
        assert_eq!(req2.last(), Some(&rejected));
        assert_reminder(&requests);
        assert!(!requests[2].to_string().contains("## Exited Plan Mode"));
        // Request 4 carries the approval of the revised plan + Exited Plan Mode.
        let req4 = requests[4]["messages"].as_array().unwrap();
        assert_eq!(
            req4.last().unwrap()["content"][0]["text"],
            exited_plan_mode_text(Some(&plan_file))
        );
        assert_eq!(
            req4[req4.len() - 2]["content"][0]["content"],
            approved_tool_result(&plan_file, PLAN_TEXT_2)
        );
        assert_eq!(fs::read_to_string(&plan_file).unwrap(), PLAN_TEXT_2);
    }

    // 3. w10-e4-enter3-empty (and Esc): stops Turn in plan mode; next prompt sends STOP denial.
    for (label, answer_keys) in [
        ("w10-e4-enter3-empty", &["Down", "Down", "Enter"][..]),
        ("esc", &["Esc"][..]),
    ] {
        let case = &fixture["cases"].array()[1];
        let (probe, ws) = plan_probe();
        let mock = PlanMock::start(vec![
            Script::WritePlan {
                id: "toolu_c08_100461",
                content: PLAN_TEXT.into(),
            },
            Script::ExitPlanMode {
                id: "toolu_c08_100462",
                plan: PLAN_TEXT.into(),
                hold: false,
            },
            Script::Text("After stop."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog", "Would you like to proceed?"),
            keys("reject", answer_keys),
            wait_for("closed", "plan mode on"),
            wait_gone("stopped", TURN_RUNS),
            text("next", "Second."),
            keys("submit2", &["Enter"]),
            wait_for("after", "After stop."),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "{label}");
        let plan_file = plan_file_in(&probe.profile);
        let shown = plan_shown(&probe.home, &plan_file);
        assert_plan_rows(
            cap.screen("stopped"),
            &case["rows"]["after Enter"],
            &shown,
            label,
        );
        let requests = mock.finish();
        assert_eq!(requests.len(), 3, "{label}");
        let msgs = requests[2]["messages"].as_array().unwrap();
        assert_reminder(&requests);
        let user = msgs.last().unwrap();
        assert_eq!(user["role"], "user");
        let blocks = user["content"].as_array().unwrap();
        assert_eq!(blocks[0]["type"], "tool_result");
        assert_eq!(blocks[0]["tool_use_id"], "toolu_c08_100462");
        assert_eq!(blocks[0]["is_error"], true);
        assert_eq!(
            blocks[0]["content"],
            "The user doesn't want to proceed with this tool use. The tool use was rejected (eg. if it was a file edit, the new_string was NOT written to the file). STOP what you are doing and wait for the user to tell you how to proceed."
        );
        assert_eq!(
            blocks[1]["text"],
            "[Request interrupted by user for tool use]\n"
        );
        assert_eq!(blocks[2]["text"], "Second.");
    }

    // 4. w10-e4-choice2: approves into default mode (a follow-up Write asks).
    {
        let case = &fixture["cases"].array()[2];
        let (probe, ws) = plan_probe();
        let note = ws.join("note.txt");
        let mock = PlanMock::start(vec![
            Script::WritePlan {
                id: "toolu_c08_100401",
                content: PLAN_TEXT.into(),
            },
            Script::ExitPlanMode {
                id: "toolu_c08_100402",
                plan: PLAN_TEXT.into(),
                hold: false,
            },
            Script::Text("Coding done."),
            Script::WriteFile {
                id: "toolu_c08_manual",
                path: note.display().to_string(),
                content: "manual\n",
            },
            Script::Text("Wrote."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog", "Would you like to proceed?"),
            keys("choose2", &["Down", "Enter"]),
            wait_for("reply", "Coding done."),
            wait_gone("done", TURN_RUNS),
            text("followup", "Write note."),
            keys("submit2", &["Enter"]),
            wait_for("asks", "Do you want to create note.txt?"),
            keys("cancel", &["Esc"]),
            wait_for("rejected", "Rejected write to note.txt"),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "w10-e4-choice2");
        let plan_file = plan_file_in(&probe.profile);
        let shown = plan_shown(&probe.home, &plan_file);
        assert_plan_rows(
            cap.screen("done"),
            &case["rows"]["after Enter"],
            &shown,
            "w10-e4-choice2",
        );
        assert!(!note.exists(), "default mode must ask before Write");
        let requests = mock.finish();
        assert_eq!(requests.len(), 4);
        assert_reminder(&requests);
        let messages = requests[2]["messages"].as_array().unwrap();
        assert_eq!(
            messages[messages.len() - 3]["content"][0]["input"],
            serde_json::json!({
                "plan": PLAN_TEXT, "planFilePath": plan_file
            })
        );
        assert_eq!(
            messages[messages.len() - 2],
            serde_json::json!({
                "role":"user", "content":[{"type":"tool_result", "tool_use_id":"toolu_c08_100402",
                "content":approved_tool_result(&plan_file, PLAN_TEXT)}]
            })
        );
        assert_eq!(
            messages.last().unwrap(),
            &serde_json::json!({
                "role":"system","content":[{"type":"text","text":exited_plan_mode_text(Some(&plan_file)),
                "cache_control":{"type":"ephemeral"}}]
            })
        );
        let next = requests[3]["messages"].as_array().unwrap();
        assert_eq!(next.last().unwrap()["content"][0]["text"], "Write note.");
    }
}

// plan-dialog-no-auto-outcomes-120x40.json, expected.requests
fn assert_reminder(requests: &[Value]) {
    for request in requests {
        let messages = &request["messages"];
        assert_eq!(
            messages.to_string().matches("Plan mode is active").count(),
            1
        );
        assert_eq!(messages[1]["role"], "system");
        let reminder = &messages[1]["content"];
        assert!(
            reminder
                .as_str()
                .or_else(|| reminder[0]["text"].as_str())
                .unwrap()
                .contains("Plan mode is active"),
            "{messages}"
        );
    }
}

/// Rows of terminal/plan-table-120x40.json from the screen's row `first` on.
fn assert_table_rows(screen: &Json, recorded: &Json, first: usize, shown_path: &str, what: &str) {
    let rows = recorded["rows"].array();
    assert!(!rows.is_empty(), "{what}");
    for (at, raw) in rows.iter().enumerate() {
        let expected = raw
            .str()
            .replace("Claude", PRODUCT)
            .replace(r"~\profile\plans\plan-it-{adj}-{noun}.md", shown_path);
        let actual = row(screen, first + at);
        assert_eq!(actual.trim_end(), expected, "{what} row {}", first + at);
    }
}

/// Replays terminal/plan-table-120x40.json: a plan whose tables wrap, paged to its last row and
/// rejected, then a plan with one wide table, approved.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_tables_fit_the_dialog_and_the_transcript() {
    let fixture = common::fixture("terminal/plan-table-120x40.json");
    let plan = |name: &str| {
        let plans = fixture["plans"].array().iter();
        let mut named = plans.filter(|plan| plan["name"].str() == name);
        named.next().unwrap()
    };
    let (tall, wide) = (plan("tall"), plan("wide"));
    let (probe, ws) = plan_probe();
    let mock = PlanMock::start(vec![
        Script::WritePlan {
            id: "toolu_f02132_tall_w",
            content: tall["plan"].str().into(),
        },
        Script::ExitPlanMode {
            id: "toolu_f02132_tall_x",
            plan: tall["plan"].str().into(),
            hold: false,
        },
        Script::WritePlan {
            id: "toolu_f02132_wide_w",
            content: wide["plan"].str().into(),
        },
        Script::ExitPlanMode {
            id: "toolu_f02132_wide_x",
            plan: wide["plan"].str().into(),
            hold: false,
        },
        Script::Text("PLAN-DONE"),
    ]);
    let mut steps = vec![
        wait_for("composer", "plan mode on"),
        text("prompt", "Plan it."),
        keys("submit", &["Enter"]),
        wait_for("tall", "Would you like to proceed?"),
        // Each wait names a table that only the page after the key shows.
        keys("page-down", &["PageDown"]),
        wait_for("down", "│ s4   │"),
        keys("page-end", &["PageDown"]),
        wait_for("end", "│ s6   │"),
        keys("reject", &["Escape"]),
        wait_for("dialog-closed", "plan mode on"),
        wait_gone("rejected", TURN_RUNS),
        text("again", "Plan it again."),
        keys("submit-again", &["Enter"]),
        wait_for("wide", "Would you like to proceed?"),
        keys("approve", &["1"]),
        wait_for("approved", "PLAN-DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    mock.finish();
    let shown = plan_shown(&probe.home, &plan_file_in(&probe.profile));
    for (label, recorded) in [
        ("tall", &tall["dialog"]),
        ("down", &tall["pageDown"].array()[0]),
        ("end", &tall["pageDown"].array()[1]),
        ("wide", &wide["dialog"]),
    ] {
        assert_table_rows(cap.screen(label), recorded, 2, &shown, label);
    }
    assert_table_rows(
        cap.screen("rejected"),
        &tall["rejected"],
        0,
        &shown,
        "rejected",
    );
    let approved = cap.screen("approved");
    let title = format!("● Approved {PRODUCT}'s plan");
    let first = (0..40).find(|&at| row(approved, at) == title).unwrap();
    assert_table_rows(approved, &wide["approved"], first, &shown, "approved");
}

/// Replays fixtures/authorization/plan-mode-120x40.json's e12-empty-yes and e12-empty-esc
/// (Exit plan mode? when no plan file exists on disk).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_dialog_without_plan_file() {
    let fixture = common::fixture("authorization/plan-mode-120x40.json");
    let empty_yes = &fixture["cases"].array()[3];

    // Choice 1: exits to default mode.
    {
        let (probe, ws) = plan_probe();
        let mock = PlanMock::start(vec![
            Script::ExitPlanMode {
                id: "toolu_c08_081202",
                plan: PLAN_TEXT.into(),
                hold: false,
            },
            Script::Text("Coding done."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog", "Exit plan mode?"),
            keys("yes", &["Enter"]),
            wait_for("reply", "Coding done."),
            wait_gone("done", TURN_RUNS),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "e12-empty-yes");
        assert_plan_rows(
            cap.screen("dialog"),
            &empty_yes["rows"]["dialog"],
            "",
            "e12-empty-yes dialog",
        );
        assert_eq!(row(cap.screen("done"), 8), "● Exited plan mode");
        assert_eq!(row(cap.screen("done"), 10), "● Coding done.");
        assert_eq!(row(cap.screen("done"), 39), common::shell::DEFAULT_FOOTER);
        let requests = mock.finish();
        assert_eq!(requests.len(), 2);
        let msgs = requests[1]["messages"].as_array().unwrap();
        assert_eq!(
            msgs.last().unwrap()["content"][0]["text"],
            exited_plan_mode_text(None)
        );
        assert_eq!(
            msgs[msgs.len() - 2]["content"][0]["content"],
            "User has approved exiting plan mode. You can now proceed."
        );
    }

    // Esc: stays in plan mode and stops the Turn.
    {
        let (probe, ws) = plan_probe();
        let mock = PlanMock::start(vec![
            Script::ExitPlanMode {
                id: "toolu_c08_081202",
                plan: PLAN_TEXT.into(),
                hold: false,
            },
            Script::Text("Second answer."),
        ]);
        let mut steps = vec![
            wait_for("composer", "plan mode on"),
            text("prompt", "Plan the marker."),
            keys("submit", &["Enter"]),
            wait_for("dialog", "Exit plan mode?"),
            keys("esc", &["Esc"]),
            wait_for("rejected", "Rejected Ryuzi's plan:"),
            wait_for("stopped", PLAN),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(
            &["--permission-mode", "plan"],
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "e12-empty-esc");
        assert!(row(cap.screen("stopped"), 39).starts_with(PLAN));
        let requests = mock.finish();
        assert_eq!(requests.len(), 1);
    }
}

// Exercise the console reader, publication and both renderers through Shell::run.
fn run_plan_keys(classic: bool, clipped: bool) {
    use common::shell::{pause, raw, resize};
    let (probe, ws) = plan_probe();
    if classic {
        probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
    }
    let plan = PLAN_TEXT.repeat(30);
    let mock = PlanMock::start(vec![
        Script::WritePlan {
            id: "write",
            content: plan.clone(),
        },
        Script::ExitPlanMode {
            id: "exit",
            plan,
            hold: false,
        },
        Script::Text("Coding done."),
    ]);
    let mut steps = vec![
        wait_for("composer", "plan mode on"),
        text("prompt", "Plan the marker."),
        keys("submit", &["Enter"]),
        wait_for("dialog", "Would you like to proceed?"),
    ];
    if clipped {
        steps.extend([
            resize("short", 120, 6),
            keys("answer", &["Enter"]),
            resize("restore", 120, 40),
            // The question stands on the short screen too, the plan does not.
            wait_for("again", "marker directory"),
            pause("pause"),
            keys("approve", &["Enter"]),
            wait_for("reply", "Coding done."),
            wait_gone("done", TURN_RUNS),
        ]);
    } else {
        // The Left sequence ends the parser's hold on Esc in this same read.
        steps.push(acting(raw("answer", "\x1b[6~\x1b\x1b[D")));
        steps.push(wait_for("answer", "plan mode on"));
        steps.push(keys("cleanup", &["Esc"]));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    let screen = |label| cap.screen(label)["rows"].strings().join("\n");
    if clipped {
        let short = screen("short");
        assert!(short.contains("manually approve edits"), "{short}");
        assert!(!short.contains("marker directory"), "{short}");
        assert_eq!(short.contains("auto-accept edits"), !classic, "{short}");
        assert!(
            screen("answer").contains("manually approve edits"),
            "{}",
            screen("answer")
        );
        assert!(screen("again").contains("marker directory"));
        assert!(screen("done").contains("accept edits on"));
    } else {
        assert!(
            screen("answer").contains("plan mode on"),
            "{}",
            screen("answer")
        );
    }
    let requests = mock.finish();
    if clipped {
        assert_eq!(requests.len(), 3);
        let messages = requests[2]["messages"].as_array().unwrap();
        let result = &messages[messages.len() - 2]["content"][0];
        assert_eq!(result["tool_use_id"], "exit");
        assert_eq!(
            result["content"],
            approved_tool_result(&plan_file_in(&probe.profile), &PLAN_TEXT.repeat(30))
        );
    } else {
        assert_eq!(requests.len(), 2);
    }
    assert_eq!(cap.exit_code(), 0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_run_clipped_fullscreen() {
    run_plan_keys(false, true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_run_clipped_classic() {
    run_plan_keys(true, true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_run_escape_during_redraw() {
    run_plan_keys(false, false);
}

/// A plan rejected in the classic renderer stands right under the change that wrote it, as
/// fixtures/background/classic-launches-120x40.json, classic-plan has it, also when the terminal
/// was narrowed after the change was printed.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_plan_rejected_on_a_narrowed_classic_screen_stands_under_its_change() {
    use common::shell::resize;
    let (probe, ws) = plan_probe();
    probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
    let mock = PlanMock::start(vec![
        Script::WritePlan {
            id: "write",
            content: "Write the marker.".into(),
        },
        Script::ExitPlanMode {
            id: "exit",
            plan: "Write the marker.".into(),
            hold: false,
        },
        Script::Text("AFTER-DONE"),
    ]);
    let mut steps = vec![
        wait_for("composer", "plan mode on"),
        text("prompt", "Plan the marker."),
        keys("submit", &["Enter"]),
        wait_for("dialog", "Would you like to proceed?"),
        resize("narrow", 80, 40),
        keys("reject", &["Esc"]),
        wait_for("rejected", "Rejected Ryuzi's plan:"),
        text("more", "Say after."),
        keys("send", &["Enter"]),
        wait_for("after", "AFTER-DONE"),
        wait_gone("done", TURN_RUNS),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    let rows = cap.transcript();
    let rows: Vec<_> = rows.iter().map(|row| row.trim_end()).collect();
    let at = |of: &str| {
        let found: Vec<_> = (0..rows.len()).filter(|n| rows[*n].contains(of)).collect();
        assert_eq!(found.len(), 1, "{of}: {rows:#?}");
        found[0]
    };
    let change = at("● Updated plan");
    assert_eq!(rows[change - 1], "", "{rows:#?}");
    assert_eq!(rows[change + 1], "  ⎿ \u{a0}/plan to preview", "{rows:#?}");
    assert_eq!(
        rows[change + 2],
        "  ⎿ \u{a0}Rejected Ryuzi's plan:",
        "{rows:#?}"
    );
    let prompt = at("❯ Say after.");
    assert!(at("Write the marker.") < prompt, "{rows:#?}");
    // The box of the plan ends the entry, with one blank row before the next prompt.
    assert_eq!(rows[prompt - 1], "", "{rows:#?}");
    assert!(rows[prompt - 2].contains('╯'), "{rows:#?}");
    assert!(prompt < at("● AFTER-DONE"), "{rows:#?}");
    mock.finish();
    assert_eq!(cap.exit_code(), 0);
}

/// A digit sent before the plan dialog's first frame is written stays in the composer
/// and never chooses a row (same drawn boundary as Console::draw_prompt).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_dialog_ignores_digit_sent_before_frame() {
    use common::shell::{pause, raw, sleep};
    let (probe, ws) = plan_probe();
    let mock = PlanMock::start(vec![
        Script::WritePlan {
            id: "toolu_c08_early1",
            content: PLAN_TEXT.into(),
        },
        Script::ExitPlanMode {
            id: "toolu_c08_early2",
            plan: PLAN_TEXT.into(),
            hold: true,
        },
        Script::Text("Coding done."),
    ]);
    let release = mock.release_url();
    let mut steps = vec![
        wait_for("composer", "plan mode on"),
        text("prompt", "Plan the marker."),
        keys("submit", &["Enter"]),
        wait_for("wrote", "Updated plan"),
        // Hold the initial paint on an incomplete paste. Complete it during
        // draw_prompt's 50 ms drain. The digit follows the terminator in
        // that read, so it is delivered after publication with the old frame.
        quick(raw("begin", "\x1b[200~")),
        quick(post("release", &release)),
        quick(sleep("drain", 15)),
        quick(raw("early", "\x1b[201~1")),
        wait_for("dialog", "Would you like to proceed?"),
        pause("pause"),
        keys("approve", &["Enter"]),
        wait_for("reply", "Coding done."),
        wait_gone("done", TURN_RUNS),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    assert_eq!(row(cap.screen("dialog"), 5), "   Ready to code?");
    assert_eq!(
        row(cap.screen("dialog"), 34),
        "   ❯ 1. Yes, auto-accept edits"
    );
    assert_eq!(
        row(cap.screen("done"), 39),
        "  ⏵⏵ accept edits on (shift+tab to cycle)"
    );
    let requests = mock.finish();
    assert_eq!(requests.len(), 3);
}

/// fixtures/authorization/new-write-answers-120x40.json: choice 1 grants one Write, choice 2
/// switches to acceptEdits and runs the next Write without a question, and No and Escape stop
/// the Turn; each denial reaches the next prompt with the shared rejection, marker and text.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn new_write_answers() {
    use common::shell::sleep;
    let fixture = common::fixture("authorization/new-write-answers-120x40.json");
    let grep = common::fixture("authorization/grep-glob-default-mode-120x40.json");
    let plan_questions = common::fixture("authorization/plan-mode-questions-120x40.json");
    let model = fixture["argv"][3].str();
    let settings = "{\"theme\":\"auto\",\"disableAutoMode\":\"disable\"}\n";
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings(settings);
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), model.to_owned()];
        for script in case["provider"]["scripts"].array() {
            let message = script["messageId"].str();
            let path = root.join(format!("{message}.sse"));
            let text = if let Some(tool) = script.get("tool") {
                let input = script["input"]
                    .to_text()
                    .replace("{ws}", &ws.display().to_string().replace('\\', "\\\\"));
                tool_use_script(message, script["id"].str(), tool.str(), &input)
            } else {
                text_script(message, script["text"].str())
            };
            fs::write(&path, text).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let mock =
            MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            sleep("idle", 1500),
            text("prompt", "CREATE_PROMPT"),
            keys("ask-enter", &["Enter"]),
        ];
        steps.extend(wait_for_decision(
            "CREATE_ASK",
            "Do you want to create create.txt?",
            "● Write(create.txt)",
        ));
        for step in case["steps"].array() {
            let label = step["label"].str();
            let input = &step["input"];
            if let Some(typed) = input.get("text") {
                steps.push(text(&format!("{label}-type"), typed.str()));
            }
            if let Some(keys_list) = input.get("keys") {
                let pressed = keys_list.strings();
                let pressed: Vec<&str> = pressed.iter().map(String::as_str).collect();
                steps.push(keys(&format!("{label}-keys"), &pressed));
            }
            match label {
                "CREATE_ANSWER" if name == "nwa-no" || name == "nwa-esc" => {
                    steps.push(wait_for(label, "Rejected write to create.txt"));
                }
                "CREATE_ANSWER" if name == "nwa-choice1" => {
                    // The reply can arrive before the running Turn gives up the footer.
                    steps.push(wait_for("create-reply", "CREATE_DONE"));
                    steps.push(wait_for(label, common::shell::DEFAULT_FOOTER));
                }
                "CREATE_ANSWER" => {
                    steps.push(wait_for(label, "CREATE_DONE"));
                }
                "FOLLOW_DECISION" if name == "nwa-choice1" => {
                    steps.extend(wait_for_decision(
                        label,
                        "Do you want to create follow.txt?",
                        "● Write(follow.txt)",
                    ));
                }
                "FOLLOW_DECISION" => {
                    steps.push(wait_for(&format!("{label}-write"), "● Write(follow.txt)"));
                    steps.push(wait_for(label, "FOLLOW_DONE"));
                }
                "FOLLOW_AFTER_ESC" if name == "nwa-choice1" => {
                    steps.push(wait_for(label, "Rejected write to follow.txt"));
                }
                "FOLLOW_AFTER_ESC" => {
                    steps.push(sleep(label, 300));
                }
                "create-next" => {
                    steps.push(wait_for(label, "CREATE_DONE"));
                }
                other => panic!("{name}: unexpected step {other}"),
            }
        }
        steps.extend(exit_by_ctrl_c_twice());
        let argv = fixture["argv"].strings();
        let capture = probe.launch_with(
            &argv.iter().map(String::as_str).collect::<Vec<_>>(),
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", model.to_owned()),
            ],
        );
        assert_eq!(capture.exit_code(), 0, "{name}");
        // The recorded rows compared here carry no trailing spaces, so row()'s trim cannot hide a difference.
        for step in fixture["steps"].array().iter().chain(case["steps"].array()) {
            let label = step["label"].str();
            if let Some(rows) = step.get("rows") {
                let screen = capture.screen(label);
                for (at, expected) in fixture_rows(rows, 120, "") {
                    assert_eq!(row(screen, at), expected, "{name} {label} row {at}");
                }
            }
        }
        let expected = &case["expect"];
        assert_eq!(
            tree(&ws),
            expected["workspaceAfterExit"].strings(),
            "{name}"
        );
        for (file, key) in [
            ("create.txt", "createTxtBytesUtf8"),
            ("follow.txt", "followTxtBytesUtf8"),
        ] {
            if let Some(bytes) = expected.get(key) {
                assert_eq!(fs::read_to_string(ws.join(file)).unwrap(), bytes.str());
            }
            if let Some(size) = expected["fileBytes"].get(file) {
                assert_eq!(
                    fs::metadata(ws.join(file)).unwrap().len() as i64,
                    size.integer(),
                    "{name} {file}"
                );
            }
        }
        assert_eq!(
            fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
            settings
        );
        assert!(
            !ws.join(".ryuzi").exists(),
            "{name}: local settings created"
        );

        let bodies: Vec<Json> = mock
            .finish()
            .iter()
            .map(|record| Json::parse(record["bodyUtf8"].str()))
            .filter(|body| body["model"].str() == model)
            .collect();
        assert_eq!(
            bodies.len(),
            expected["requests"].integer() as usize,
            "{name}"
        );
        for result in expected["results"].array() {
            let body = &bodies[result["request"].integer() as usize - 1];
            let messages = body["messages"].array();
            let block = &messages[result["message"].integer() as usize]["content"]
                [result["block"].integer() as usize];
            assert_eq!(block["type"], result["type"], "{name}");
            assert_eq!(block["tool_use_id"], result["tool_use_id"], "{name}");
            let reference = result["content"].str();
            let want = if let Some(rest) =
                reference.strip_prefix("authorization/plan-mode-questions-120x40.json toolResults.")
            {
                let (key, file) = rest.split_once(" for ").unwrap();
                let file = file.replace("{ws}", &ws.display().to_string());
                plan_questions["toolResults"][key]
                    .str()
                    .replace("{ws}\\new.txt", &file)
            } else {
                assert_eq!(
                    reference,
                    "authorization/grep-glob-default-mode-120x40.json expected.rejection"
                );
                grep["expected"]["rejection"].str().to_owned()
            };
            assert_eq!(block["content"].str(), want.as_str(), "{name}");
            if let Some(is_error) = result.get("is_error") {
                assert_eq!(&block["is_error"], is_error, "{name}");
            } else {
                assert!(block.get("is_error").is_none(), "{name}");
            }
        }
    }
}
