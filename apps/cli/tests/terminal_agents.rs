//! The agent view, `agents` on a terminal, on a Windows pseudo console driven through
//! `tools/conpty-capture` (seam AS2), its Sessions checked at AS4 in a temporary profile and
//! Workspace against the mock Provider: the replay of fixtures/background/agents-filters-120x40.json
//! over seeded jobs (their names stand for the label's), and of agent-view-dispatch-120x40.json, one prompt
//! dispatched from the view in a profile of its own; of agent-view-options-120x40.json, the
//! view's options at the Session it dispatches and the Session it opens; and of
//! agent-view-open-120x40.json, a Session that ends while the view has it open.
//!
//! A dispatch test stops its one Session with `stop` while the view shows it (removal from the
//! view is ticket 23's) and waits for the profile's service to exit by itself before the view
//! exits: the harness's kill-on-close job, which holds the view, would also end a service the view
//! started. The service and its workers are ended by the profile's records when a test fails.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;
#[path = "common/mcp_peer.rs"]
mod mcp_peer;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::json::Json;
use common::mock::{text_script, MockProvider};
use common::shell::{
    assert_restored, assert_shell_modes, checkpoint, exit_after_first_ctrl_c, keys, paste, quick,
    resize, row, sleep, text, wait_exit, wait_for, wait_for_within, wait_gone, Capture, Probe,
    Step, CONSENT_QUIET_MS, LOGO, PRODUCT, VERSION,
};
use ryuzi_engine::adapters::output::process;
use serde_json::{json, Value};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
const DISPATCH: &str =
    include_str!("../../../tests/fixtures/background/agent-view-dispatch-120x40.json");
const FILTERS: &str = include_str!("../../../tests/fixtures/background/agents-filters-120x40.json");
const OPEN: &str = include_str!("../../../tests/fixtures/background/agent-view-open-120x40.json");
const OPTIONS: &str =
    include_str!("../../../tests/fixtures/background/agent-view-options-120x40.json");
const SUBAGENT: &str =
    include_str!("../../../tests/fixtures/background/subagent-background-120x40.json");
const ACTIONS: &str =
    include_str!("../../../tests/fixtures/background/agent-view-actions-120x40.json");
const OTHER: &str = "claude-sonnet-4-6";
/// Row 2 with the tests' Model id (ADR 0001), its effort and the Workspace in the home folder, in
/// place of the recording's `New sessions: Opus 5.5 · medium effort · ~\ws`.
const NEW_SESSIONS: &str = r"New sessions: claude-opus-5-5 · medium effort · ~\ws";

/// A recorded row with Ryuzi's identity (ADR 0001, ADR 0003): Ryuzi's logo, name and version in
/// rows 1 to 3, the Model's id in row 2 and Ryuzi's name in the introduction.
fn ryuzi(index: usize, text: &str) -> String {
    if let Some(width) = text.strip_prefix("{rule").and_then(|w| w.strip_suffix('}')) {
        return "─".repeat(width.parse().unwrap());
    }
    let text = match index {
        1 => format!("{} {PRODUCT} v{VERSION}", LOGO[0]),
        2 => format!("{} {NEW_SESSIONS}", LOGO[1]),
        3 => format!("{} {}", LOGO[2], text.chars().skip(11).collect::<String>()),
        _ => text.replace("Claude", PRODUCT),
    };
    text.trim_end().to_owned()
}

/// The recorded screens of `launch`, named by their steps: each step's rows over the one before.
fn recorded(launch: &Value) -> Vec<(String, Vec<String>)> {
    let mut rows = vec![String::new(); SIZE.1];
    let mut screens = Vec::new();
    for step in launch["steps"].as_array().unwrap() {
        for (index, text) in step["rows"].as_object().into_iter().flatten() {
            let index: usize = index.parse().unwrap();
            rows[index] = ryuzi(index, text.as_str().unwrap());
        }
        screens.push((step["label"].as_str().unwrap().to_owned(), rows.clone()));
    }
    screens
}

/// The recorded screens of the launch `label` of agent-view-actions-120x40.json.
fn actions(label: &str) -> Vec<(String, Vec<String>)> {
    let fixture: Value = serde_json::from_str(ACTIONS).unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    recorded(launches.iter().find(|of| of["label"] == label).unwrap())
}

fn screen_of(screens: &[(String, Vec<String>)], label: &str) -> Vec<String> {
    let (_, rows) = screens.iter().find(|(name, _)| name == label).unwrap();
    rows.clone()
}

/// A row without the age at its right edge, and that age in seconds when it ends with one.
fn aged(text: &str) -> (String, Option<u64>) {
    let (rest, last) = text.rsplit_once(' ').unwrap_or(("", text));
    match last.strip_suffix('s').and_then(|n| n.parse().ok()) {
        Some(seconds) if rest.ends_with("  ") => (rest.trim_end().to_owned(), Some(seconds)),
        _ => (text.to_owned(), None),
    }
}

/// Compares every row of the screen after step `label` with `want`, each row without its age.
fn assert_rows(capture: &Capture, label: &str, want: &[String]) {
    let screen = capture.screen(label);
    for (index, want) in want.iter().enumerate() {
        assert_eq!(
            aged(&row(screen, index)).0,
            aged(want).0,
            "{label}: row {index}"
        );
    }
}

/// A temporary profile and Workspace `~\ws` for one launch series, the Workspace trusted, and the
/// mock Provider answering the first request for the main Model with `reply`.
struct Case {
    probe: Probe,
    ws: PathBuf,
    mock: MockProvider,
}

impl Case {
    fn new(reply: &str) -> Case {
        let probe = Probe::new();
        let ws = probe.home.join("ws");
        fs::create_dir_all(&ws).unwrap();
        probe.seed_profile(&[&ws]);
        probe.write_settings("{\"theme\": \"auto\"}\n");
        let root = probe.dir("mock");
        let queue = root.join("queue-1.sse");
        fs::write(&queue, text_script("msg_avd_1", reply)).unwrap();
        let queue = queue.display().to_string();
        let args = [
            "--target-model",
            MODEL,
            "--reply",
            "ok",
            "--queue-events",
            &queue,
        ];
        let mock = MockProvider::start_with(&root, &args);
        Case { probe, ws, mock }
    }

    fn extra(&self) -> [(&'static str, String); 2] {
        [
            ("ANTHROPIC_BASE_URL", self.mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ]
    }

    /// Launches `ryuzi agents` with `args` in the Workspace; `observe` sees each step's record.
    fn launch(&self, args: &[&str], steps: &[Step], observe: impl FnMut(&Json)) -> Capture {
        let mut argv = vec!["agents"];
        argv.extend(args);
        let extra = self.extra();
        let capture = self
            .probe
            .launch_observed(&argv, &self.ws, SIZE, steps, &extra, observe);
        let first = capture.screen(&steps[0].label());
        assert_shell_modes(first, true, "agent view");
        assert_eq!(first["title"].str(), "ryuzi agents");
        let exit = capture.screen("exit");
        assert_restored(exit, "agent view exit");
        assert!(exit["rows"]
            .strings()
            .iter()
            .all(|line| line.trim().is_empty()));
        capture
    }

    /// Runs `ryuzi` with `args` piped in the Workspace: its status and stdout.
    fn piped(&self, args: &[&str]) -> (i32, String) {
        let output = self.probe.run_piped_with(args, &self.ws, &self.extra());
        let stdout = String::from_utf8(output.stdout).unwrap();
        (output.status.code().unwrap_or(-1), stdout)
    }

    fn read(&self, path: &str) -> Option<Value> {
        serde_json::from_str(&fs::read_to_string(self.probe.profile.join(path)).ok()?).ok()
    }

    /// The bodies of the mock's requests for the main Model.
    fn main_requests(&self) -> Vec<Value> {
        (self.mock.log().iter())
            .filter(|record| record["type"].str() == "request")
            .filter_map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).ok())
            .filter(|body| body["model"] == MODEL)
            .collect()
    }

    /// At the checkpoint after a dispatch of `prompt` (AS4): `agents --json` lists the one
    /// Session in the view's Workspace under the prompt, its job's Workspace is the view's, its
    /// first request carries the prompt and the Workspace and its journal the prompt. The
    /// Session's short id.
    fn check(&self, prompt: &str) -> String {
        // The idle star is also a spinner frame. Wait for the registration itself.
        let deadline = Instant::now() + Duration::from_secs(60);
        let listed = loop {
            let (status, listed) = self.piped(&["agents", "--json"]);
            assert_eq!(status, 0, "{listed}");
            let listed: Value = serde_json::from_str(&listed).unwrap();
            if listed[0]["status"] == "idle" {
                break listed;
            }
            assert!(Instant::now() < deadline, "waiting for idle: {listed}");
            std::thread::sleep(Duration::from_millis(100));
        };
        let [entry] = listed.as_array().unwrap().as_slice() else {
            panic!("one Session is listed: {listed}");
        };
        let short = entry["id"].as_str().unwrap().to_owned();
        let ws = self.ws.to_string_lossy().into_owned();
        assert_eq!(entry["cwd"], ws.as_str());
        assert_eq!(entry["name"], prompt);
        assert_eq!(entry["state"], "working");
        let job = self.read(&format!("jobs/{short}/state.json")).unwrap();
        assert_eq!(job["cwd"], ws.as_str());
        assert_eq!(job["sessionId"], entry["sessionId"]);
        assert_eq!(job["detail"], prompt);
        let session = job["sessionId"].as_str().unwrap().to_owned();
        let requests = self.main_requests();
        let first = requests.first().expect("the Session's first request");
        assert_eq!(first["stream"], true);
        assert_eq!(last_user_text(first), prompt);
        assert!(
            first.to_string().contains(&ws.replace('\\', "\\\\")),
            "{first}"
        );
        let journal = journal(&self.probe.profile, &session).expect("the Session's journal");
        assert!(journal.contains(prompt));
        short
    }

    /// The Session `short` the view dispatched is listed; `stop` ends it, and the profile's
    /// service, which the view started, exits by itself.
    fn stop(&self, short: &str) {
        let (status, listed) = self.piped(&["agents", "--json"]);
        assert_eq!(status, 0, "{listed}");
        assert!(listed.contains(&format!("\"id\": \"{short}\"")), "{listed}");
        let lock = self.read("daemon.lock").expect("the service's lock");
        let roster = self
            .read("daemon/roster.json")
            .expect("the service's roster");
        let worker = &roster["workers"][short];
        let pid = worker["pid"].as_u64().unwrap() as u32;
        let start = worker["procStart"].as_u64().unwrap();
        assert_eq!(process::started(pid), Some(start));
        let service = (
            lock["pid"].as_u64().unwrap() as u32,
            lock["procStartFt"].as_u64(),
        );
        let alive = process::started(service.0) == service.1;
        let output = self
            .probe
            .run_piped_with(&["stop", short], &self.ws, &self.extra());
        let stopped = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(
            (output.status.code(), stopped),
            (Some(0), format!("stopped {short}\n")),
            "service alive before stop: {alive}; stderr: {stderr}"
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        while process::started(service.0) == service.1 && service.1.is_some() {
            assert!(
                Instant::now() < deadline,
                "the service outlived its Session"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(!self.probe.profile.join("daemon.lock").exists());
        assert_ne!(
            process::started(pid),
            Some(start),
            "worker survived the service"
        );
    }
}

/// Ends what the profile's service and workers left running, as a failed test can: each process
/// the lock and the roster name, when it still runs since the time they recorded, with the
/// processes beneath it. This test's own process, which the listing test names as a worker, is
/// passed over. A test that passed has left nothing.
impl Drop for Case {
    fn drop(&mut self) {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut owned = Vec::new();
        if let Some(lock) = self.read("daemon.lock") {
            owned.extend(lock["pid"].as_u64().zip(lock["procStartFt"].as_u64()));
        }
        if let Some(roster) = self.read("daemon/roster.json") {
            let workers = roster["workers"].as_object().cloned().unwrap_or_default();
            for worker in workers.values() {
                owned.extend(worker["pid"].as_u64().zip(worker["procStart"].as_u64()));
            }
        }
        for (pid, started) in owned {
            let Ok(pid) = u32::try_from(pid) else {
                continue;
            };
            if pid != std::process::id() && process::started(pid) == Some(started) {
                let _ = std::process::Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
            }
        }
    }
}

/// The text of the last user message of a Messages request.
fn last_user_text(request: &Value) -> String {
    let message = (request["messages"].as_array().unwrap().iter())
        .rfind(|message| message["role"] == "user")
        .unwrap();
    match &message["content"] {
        Value::String(text) => text.clone(),
        content => (content.as_array().unwrap().iter())
            .rev()
            .find_map(|block| block["text"].as_str())
            .unwrap_or_default()
            .to_owned(),
    }
}

/// The journal of `session` in `profile`.
fn journal(profile: &Path, session: &str) -> Option<String> {
    let projects = fs::read_dir(profile.join("projects")).ok()?;
    (projects.flatten())
        .map(|project| project.path().join(format!("{session}.jsonl")))
        .find_map(|path| fs::read_to_string(path).ok())
}

/// AC2 against agent-view-dispatch-120x40.json `dispatch-ctrlc`: the empty view; the typed
/// prompt hides the empty sections; Enter dispatches it as a Session in the view's Workspace whose
/// row is selected under Working with the prompt as its name and detail (AS4 at the checkpoint);
/// stopped with `stop` (removal from the view is ticket 23's, so the recorded `stop-choice`,
/// `remove-choice` and `after-remove` steps are not compared), it waits under Completed as the
/// recorded `stopped` step shows; the first Ctrl+C names no Session that keeps running, and the
/// second exits with status 0. The row keeps the prompt as its name (without a helper Model no
/// label is asked for).
#[test]
#[ignore = "needs the pseudo-console harness"]
fn a_prompt_typed_in_the_view_runs_as_a_session_in_its_workspace() {
    let fixture: Value = serde_json::from_str(DISPATCH).unwrap();
    let screens = recorded(&fixture["launches"][0]);
    let prompt = "AVD_CTRLC_PROMPT";
    let case = Case::new("AVD_CTRLC_DONE");
    let mut steps = vec![
        wait_for("empty-view", "describe a task for a new session"),
        text("type", prompt),
        wait_for("composer", "enter to create"),
        keys("submit", &["Enter"]),
        checkpoint(quick(wait_for_within(
            "dispatched",
            &format!("✻ {prompt}"),
            60_000,
        ))),
        wait_for("stopped", "1 completed"),
        keys("exit-1", &["Ctrl+C"]),
    ];
    steps.extend(exit_after_first_ctrl_c("exit-1"));
    let mut checked = false;
    let capture = case.launch(&[], &steps, |record| {
        if record["label"].str() == "dispatched" {
            case.stop(&case.check(prompt));
            checked = true;
        }
    });
    assert!(checked, "the checkpoint's checks ran");
    assert_eq!(capture.exit_code(), 0);
    assert_rows(&capture, "empty-view", &screen_of(&screens, "empty-view"));
    assert_rows(&capture, "composer", &screen_of(&screens, "composer"));
    let dispatched = capture.screen("dispatched");
    assert_rows(&capture, "dispatched", &screen_of(&screens, "dispatched"));
    assert!(aged(&row(dispatched, 6)).1.is_some_and(|age| age < 60));
    let mut stopped = screen_of(&screens, "stopped");
    stopped[6] = stopped[6].replacen(&format!(" {:<12}  ", "ok"), &format!(" {prompt}  "), 1);
    assert_rows(&capture, "stopped", &stopped);
    let exit = screen_of(&screens, "exit-1");
    assert_eq!(row(capture.screen("exit-1"), 39), exit[39]);
    assert_eq!(case.main_requests().len(), 1);
}

/// AC2 against agent-view-dispatch-120x40.json `dispatch-escape`: Escape on a draft names the
/// second, which clears it and brings the empty view back; the typed prompt is dispatched as above
/// (AS4 at the checkpoint) and stopped as above; Escape with an empty composer exits with status
/// 0.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn escape_clears_a_draft_and_exits_from_an_empty_composer() {
    let fixture: Value = serde_json::from_str(DISPATCH).unwrap();
    let screens = recorded(&fixture["launches"][1]);
    let prompt = "AVD_ESC_PROMPT";
    let case = Case::new("AVD_ESC_DONE");
    let steps = [
        wait_for("empty-view", "describe a task for a new session"),
        text("type-draft", "AVD_ESC_DRAFT"),
        wait_for("draft", "enter to create"),
        quick(keys("draft-esc", &["Esc"])),
        quick(wait_for("draft-esc-1", "esc again to clear")),
        keys("draft-esc-2", &["Esc"]),
        wait_for("cleared", "Cleared · ctrl+y to restore"),
        text("type", prompt),
        wait_for("composer", "enter to create"),
        keys("submit", &["Enter"]),
        checkpoint(quick(wait_for_within(
            "dispatched",
            &format!("✻ {prompt}"),
            60_000,
        ))),
        wait_for("stopped", "1 completed"),
        keys("esc-exit", &["Esc"]),
        wait_exit("exit"),
    ];
    let mut checked = false;
    let capture = case.launch(&[], &steps, |record| {
        if record["label"].str() == "dispatched" {
            case.stop(&case.check(prompt));
            checked = true;
        }
    });
    assert!(checked, "the checkpoint's checks ran");
    assert_eq!(capture.exit_code(), 0);
    assert_rows(&capture, "empty-view", &screen_of(&screens, "empty-view"));
    assert_rows(&capture, "draft", &screen_of(&screens, "draft"));
    assert_rows(&capture, "draft-esc-1", &screen_of(&screens, "draft-esc-1"));
    assert_rows(&capture, "cleared", &screen_of(&screens, "draft-esc-2"));
    assert_rows(&capture, "composer", &screen_of(&screens, "composer"));
    assert_rows(&capture, "dispatched", &screen_of(&screens, "dispatched"));
    assert_eq!(case.main_requests().len(), 1);
}

/// The stages of agents-filters-120x40.json's run 2 its launches see.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// `{short}` in `{ws}` idle after its Turn, named by its label (ticket 21), and `{short2}` in
    /// `{ws2}`, eight seconds younger, starting.
    Before,
    /// `{short}` stopped 24 s after it started.
    Stopped,
    /// And `{short2}` done with its Turn under its label.
    Labelled,
}

/// Seeds the jobs of `stage` as the service writes them, the working ones held by a worker the
/// roster names, this test's own process; their short ids.
fn seed_filters(case: &Case, ws2: &Path, stage: Stage) -> [String; 2] {
    let shorts = ["0c12c12c".to_owned(), "1d23d23d".to_owned()];
    let now = process::now_ms();
    let job = |short: &str, cwd: &Path, intent: &str, age: u64| {
        let session = format!("{short}-1111-4222-8333-c12c12c00001");
        json!({"short": short, "sessionId": session, "resumeSessionId": session,
            "daemonShort": short, "cwd": cwd.to_string_lossy(), "template": "bg",
            "backend": "daemon", "intent": intent, "name": null, "state": "working",
            "detail": "starting…", "tempo": "active", "createdAt": now - age, "updatedAt": now})
    };
    let mut first = job(&shorts[0], &case.ws, "BG_FILTER_DONE_PROMPT", 14_000);
    let mut second = job(&shorts[1], ws2, "BG_FILTER_ACTIVE", 6_000);
    first["name"] = "ok".into();
    first["detail"] = "BG_FILTER_DONE".into();
    first["tempo"] = "idle".into();
    if stage != Stage::Before {
        let created = now - 32_000;
        first["createdAt"] = created.into();
        first["state"] = "stopped".into();
        first["detail"] = "stopped".into();
        first["firstTerminalAt"] = (created + 24_000).into();
        first["lastTerminalAt"] = (created + 24_000).into();
        second["createdAt"] = (now - 19_000).into();
    }
    if stage == Stage::Labelled {
        second["name"] = "ok".into();
        second["detail"] = "BG_FILTER_ACTIVE_DONE".into();
        second["tempo"] = "idle".into();
    }
    let pid = std::process::id();
    let started = process::started(pid).unwrap();
    // The two registrations need distinct live pids. Both belong to this test.
    let sessions = case.probe.profile.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let mut workers = serde_json::Map::new();
    for ((short, record), client) in shorts
        .iter()
        .zip([first, second])
        .zip([pid, case.mock.pid()])
    {
        let folder = case.probe.profile.join("jobs").join(short);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("state.json"), record.to_string()).unwrap();
        let path = sessions.join(format!("{client}.json"));
        if record["state"] == "working" {
            workers.insert(short.clone(), json!({"pid": pid, "procStart": started}));
            let busy = record["tempo"] == "active";
            let registration = json!({
                "kind": "bg", "jobId": short, "sessionId": record["sessionId"],
                "pid": client, "procStart": process::started(client).unwrap(),
                "cwd": record["cwd"], "startedAt": record["createdAt"],
                "name": if busy { "BG_FILTER_ACTIVE" } else { "ok" },
                "status": if busy { "busy" } else { "idle" },
            });
            fs::write(path, registration.to_string()).unwrap();
        } else if stage == Stage::Stopped {
            fs::remove_file(path).unwrap();
        }
    }
    let daemon = case.probe.profile.join("daemon");
    fs::create_dir_all(&daemon).unwrap();
    let roster = json!({"workers": workers});
    fs::write(daemon.join("roster.json"), roster.to_string()).unwrap();
    shorts
}

/// The selected members of `agents --json --all` in `case`'s profile.
fn members(case: &Case) -> Vec<Value> {
    let (status, listed) = case.piped(&["agents", "--json", "--all"]);
    assert_eq!(status, 0, "{listed}");
    let listed: Value = serde_json::from_str(&listed).unwrap();
    (listed.as_array().unwrap().iter())
        .map(|entry| {
            json!({"id": entry["id"], "cwd": entry["cwd"], "name": entry["name"],
            "state": entry["state"], "status": entry["status"]})
        })
        .collect()
}

/// `expected.agentsJsonAll` `part`'s members with the seeded ids and folders.
fn recorded_members(
    fixture: &Value,
    part: &str,
    shorts: &[String],
    folders: &[&Path],
) -> Vec<Value> {
    let fill = |text: &str| {
        text.replace("{short2}", &shorts[1])
            .replace("{short}", &shorts[0])
            .replace("{ws2}", &folders[1].to_string_lossy())
            .replace("{ws}", &folders[0].to_string_lossy())
    };
    (fixture["expected"]["agentsJsonAll"][part]
        .as_array()
        .unwrap()
        .iter())
    .map(|entry| {
        json!({"id": fill(entry["id"].as_str().unwrap()),
            "cwd": fill(entry["cwd"].as_str().unwrap()), "name": entry["name"],
            "state": entry["state"], "status": entry["status"]})
    })
    .collect()
}

/// The steps of one listing launch: its rows once listed, the first Ctrl+C's hint and the exit.
fn listing_steps(label: &str) -> Vec<Step> {
    let mut steps = if label == "agents-all" {
        vec![
            quick(wait_for("turn", "✢ BG_FILTER_ACTIVE")),
            quick(wait_for(label, "✶ BG_FILTER_ACTIVE")),
        ]
    } else {
        vec![wait_for(label, "for shortcuts")]
    };
    steps.push(quick(keys("interrupt", &["Ctrl+C"])));
    steps.push(quick(wait_for("exit-1", "Press Ctrl-C again to exit")));
    steps.extend(exit_after_first_ctrl_c("interrupt"));
    steps
}

/// The recorded rows `indexes` of launch `n`'s first step, `{short}` named `name` where given.
fn listed_rows(fixture: &Value, n: usize, indexes: &[usize]) -> Vec<(usize, String)> {
    let rows = &fixture["launches"][n]["steps"][0]["rows"];
    (indexes.iter())
        .map(|index| {
            (
                *index,
                ryuzi(*index, rows[index.to_string()].as_str().unwrap_or("")),
            )
        })
        .collect()
}

/// Checks `capture`'s step `label` against `rows`, each without its age; a row recorded with an
/// age has one, under five minutes.
fn assert_listed(capture: &Capture, label: &str, rows: &[(usize, String)]) {
    let screen = capture.screen(label);
    for (index, want) in rows {
        let (got, age) = aged(&row(screen, *index));
        let (want_text, want_age) = aged(want);
        assert_eq!(got, want_text, "{label}: row {index}");
        if want_age.is_some() {
            assert!(age.is_some_and(|age| age < 300), "{label}: row {index}");
        }
    }
}

/// AC1 against agents-filters-120x40.json `agents-all`, `agents-cwd` and `agents-stopped` over
/// seeded jobs: `agents --json --all` lists the recorded members in their order; the view selects
/// the Working heading and lists the newer Session first; `--cwd` keeps the one Session of the
/// first Workspace, selected; after the stop the stopped Session waits under Completed with the
/// age it stopped at; the first Ctrl+C counts every Session that keeps running, those the filter
/// leaves out included. Each launch exits with two Ctrl+C. A working Session's age depends on when
/// the launch starts, so only the stopped one's is compared.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn the_view_lists_the_sessions_by_section_and_filters_by_folder() {
    let fixture: Value = serde_json::from_str(FILTERS).unwrap();
    let case = Case::new("unused");
    let ws2 = case.probe.home.join("ws2");
    fs::create_dir_all(&ws2).unwrap();
    let folders = [case.ws.as_path(), ws2.as_path()];
    let shorts = seed_filters(&case, &ws2, Stage::Before);
    assert_eq!(
        members(&case),
        recorded_members(&fixture, "before", &shorts, &folders)
    );
    let ws = case.ws.to_string_lossy().into_owned();
    let launches: [(&[&str], &str, &[usize]); 2] = [
        (&[], "agents-all", &[1, 2, 3, 5, 6, 7, 39]),
        (&["--cwd", &ws], "agents-cwd", &[1, 2, 3, 6]),
    ];
    for (n, (args, label, indexes)) in launches.into_iter().enumerate() {
        let capture = case.launch(args, &listing_steps(label), |_| {});
        assert_eq!(capture.exit_code(), 0);
        assert_listed(&capture, label, &listed_rows(&fixture, n, indexes));
        let hint = fixture["launches"][n]["steps"][1]["rows"]["39"]
            .as_str()
            .unwrap();
        assert_eq!(row(capture.screen("exit-1"), 39), hint);
        if n == 1 {
            let screen = capture.screen(label);
            assert_eq!(row(screen, 5), "  Working");
            assert_eq!(row(screen, 7), "");
            let open = "  enter to open · space to reply · ctrl+x to remove · ? for shortcuts";
            assert_eq!(row(screen, 39), open);
        }
    }
    seed_filters(&case, &ws2, Stage::Stopped);
    assert_eq!(
        members(&case),
        recorded_members(&fixture, "afterStop", &shorts, &folders)
    );
    seed_filters(&case, &ws2, Stage::Labelled);
    let capture = case.launch(&["--all"], &listing_steps("agents-stopped"), |_| {});
    assert_eq!(capture.exit_code(), 0);
    let mut rows = listed_rows(&fixture, 2, &[3, 5, 6, 9, 39]);
    rows.extend([(7, String::new()), (8, "  Completed".to_owned())]);
    assert_listed(&capture, "agents-stopped", &rows);
    let (_, age) = aged(&row(capture.screen("agents-stopped"), 9));
    assert_eq!(age, Some(24), "the stopped Session's age stops with it");
    let hint = fixture["launches"][2]["steps"][1]["rows"]["39"]
        .as_str()
        .unwrap();
    assert_eq!(row(capture.screen("exit-1"), 39), hint);
    case.probe.assert_no_provider_request();
    assert!(case.main_requests().is_empty());
}

/// A resize keeps the list and composer. Jobs disappearing between refreshes leave the heading
/// the view started on selected while its section lists a Session (agent-view-open-120x40.json,
/// `changes`) and finally bring back the empty view.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn resizing_and_losing_the_listed_sessions_with_reduced_motion() {
    let case = Case::new("unused");
    case.probe
        .write_settings(r#"{"theme":"auto","prefersReducedMotion":true}"#);
    let ws2 = case.probe.home.join("ws2");
    fs::create_dir_all(&ws2).unwrap();
    let shorts = seed_filters(&case, &ws2, Stage::Before);
    let steps = [
        wait_for("listed", "2 working"),
        resize("smaller", 48, 18),
        checkpoint(wait_for("small", "BG_FILTER_ACTIVE")),
        checkpoint(wait_for("one", "1 working")),
        wait_for("empty", "nothing running"),
        resize("larger", 120, 40),
        wait_for("back", "A different way to work"),
        keys("leave", &["Esc"]),
        wait_exit("exit"),
    ];
    let capture = case.launch(&[], &steps, |record| {
        let (short, pid) = match record["label"].str() {
            "small" => (&shorts[1], case.mock.pid()),
            "one" => (&shorts[0], std::process::id()),
            _ => return,
        };
        fs::remove_file(case.probe.profile.join(format!("sessions/{pid}.json"))).unwrap();
        fs::remove_file(
            case.probe
                .profile
                .join("jobs")
                .join(short)
                .join("state.json"),
        )
        .unwrap();
    });
    assert_eq!(capture.exit_code(), 0);
    let small = capture.screen("small");
    assert!(row(small, 6).starts_with("  ● BG_FILTER_ACTIVE"));
    assert_eq!(row(small, 14), "─".repeat(48));
    assert!(row(small, 15).contains("describe a task"));
    assert_eq!(row(capture.screen("one"), 5), "❯ Working");
    assert!(row(capture.screen("one"), 6).starts_with("  ✻ ok"));
    assert_eq!(row(capture.screen("empty"), 5), "  Needs input");
    let fixture: Value = serde_json::from_str(DISPATCH).unwrap();
    let screens = recorded(&fixture["launches"][0]);
    assert_rows(&capture, "back", &screen_of(&screens, "empty-view"));
}

/// Starts a Session with `--bg <prompt>` and waits until `count` Sessions are listed as idle; its
/// short id.
fn started(case: &Case, prompt: &str, count: usize) -> String {
    let (status, said) = case.piped(&["--bg", prompt]);
    assert_eq!(status, 0, "{said}");
    idle(case, prompt, count)
}

/// Waits until `count` Sessions are listed as idle; the short id of the one started with `prompt`.
fn idle(case: &Case, prompt: &str, count: usize) -> String {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let (_, listed) = case.piped(&["agents", "--json"]);
        let listed: Value = serde_json::from_str(&listed).unwrap();
        let entries = listed.as_array().unwrap();
        let idle = entries.iter().filter(|entry| entry["status"] == "idle");
        if idle.count() == count && case.main_requests().len() >= count {
            let new = entries.iter().find(|entry| entry["name"] == prompt);
            return new.unwrap()["id"].as_str().unwrap().to_owned();
        }
        assert!(Instant::now() < deadline, "waiting for idle: {listed}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The footer row after step `step` of launch `open` of agent-view-open-120x40.json.
fn opened_footer(step: &str) -> String {
    let fixture: Value = serde_json::from_str(OPEN).unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    let open = launches.iter().find(|of| of["label"] == "open").unwrap();
    screen_of(&recorded(open), step)[39].clone()
}

/// The view shows on `label`'s screen in its own terminal modes and with its title.
fn assert_view_modes(capture: &Capture, label: &str) {
    let screen = capture.screen(label);
    assert_shell_modes(screen, true, label);
    assert_eq!(screen["title"].str(), "ryuzi agents", "{label}");
}

/// AC3 and AC4 against `session` and `back-view` of agent-view-options-120x40.json `control`:
/// Enter opens the selected Session at the size of the view, and Ctrl+Z brings the view back with
/// it selected among the described sections, `enter to return` in the footer and the view's
/// terminal modes; so does a second opening, after a resize. Neither sends a request.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn enter_opens_the_selected_session_and_leaving_it_brings_the_view_back() {
    let options: Value = serde_json::from_str(OPTIONS).unwrap();
    let launches = options["launches"].as_array().unwrap();
    let control = launches.iter().find(|of| of["label"] == "control");
    let screens = recorded(control.unwrap());
    let case = Case::new("AVO_DONE");
    let short = started(&case, "AVO_PROMPT", 1);
    let steps = [
        wait_for("view", "enter to open"),
        keys("open", &["Enter"]),
        wait_for("session", "● AVO_DONE"),
        keys("leave", &["Ctrl+Z"]),
        wait_for("back-view", "enter to return"),
        resize("smaller", 100, 30),
        keys("open-again", &["Enter"]),
        wait_for("session-again", "● AVO_DONE"),
        keys("leave-again", &["Ctrl+Z"]),
        wait_for("back-again", "enter to return"),
        keys("exit-view", &["Esc"]),
        wait_exit("exit"),
    ];
    let capture = case.launch(&[], &steps, |_| {});
    assert_eq!(capture.exit_code(), 0);
    // Without a helper Model the prompt stays the name and the launch's detail stays.
    let listed = |label: &str, index: usize| {
        let row = row(capture.screen(label), index);
        assert!(
            row.starts_with("❯ ✻ AVO_PROMPT    starting…  "),
            "{label}: {row}"
        );
    };
    listed("view", 6);
    listed("back-view", 10);
    listed("back-again", 10);
    for (label, step) in [("session", "session"), ("back-view", "back-view")] {
        let want = screen_of(&screens, step);
        let screen = capture.screen(label);
        let indexes: &[usize] = match label {
            "session" => &[6, 8, 37],
            _ => &[1, 2, 3, 5, 6, 8, 9, 12, 13, 33, 34, 36, 37, 38, 39],
        };
        for index in indexes {
            let got = row(screen, *index);
            assert_eq!(got.trim_end(), want[*index], "{label}: row {index}");
        }
    }
    // The Session draws its composer across the view's screen, at either size.
    for (label, width, height) in [("session", 120, 40), ("session-again", 100, 30)] {
        let screen = capture.screen(label);
        assert_shell_modes(screen, true, label);
        for index in [height - 4, height - 2] {
            assert_eq!(row(screen, index), "─".repeat(width), "{label}");
        }
    }
    let again = capture.screen("back-again");
    assert_eq!(row(again, 29), screen_of(&screens, "back-view")[39]);
    for label in ["back-view", "back-again"] {
        assert_view_modes(&capture, label);
    }
    assert_eq!(case.main_requests().len(), 1);
    case.stop(&short);
}

/// AC3 and AC4 against agent-view-open-120x40.json `open`: Down moves to the second of two
/// Sessions and Enter opens it. After its /stop the view shows it stopped and selected and says
/// so; Enter wakes it with its conversation, and it comes back above the other. A prompt typed in
/// it is a Turn of that conversation. After its /exit, which ends a Session in Ryuzi, the view
/// says how to go on with it.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn a_session_stopped_or_ended_from_within_is_selected_and_woken_again() {
    let case = Case::new("AVO_DONE");
    let first = started(&case, "AVO_PROMPT", 1);
    let second = started(&case, "AVO_OTHER", 2);
    let line = |label: &str, line: &str| {
        [
            text(&format!("{label}-type"), line),
            keys(&format!("{label}-enter"), &["Enter"]),
        ]
    };
    let mut steps = vec![
        wait_for("view", "2 working"),
        keys("down", &["Down"]),
        wait_for("chosen", "❯ ✻ AVO_PROMPT"),
        keys("open", &["Enter"]),
        wait_for("session", "● AVO_DONE"),
    ];
    steps.extend(line("stop", "/stop"));
    steps.extend([
        wait_for("stopped", "That session was stopped"),
        keys("wake", &["Enter"]),
        wait_for("woken", "● AVO_DONE"),
        keys("leave", &["Ctrl+Z"]),
        wait_for("back", "enter to return"),
        keys("open-again", &["Enter"]),
        wait_for("again", "● AVO_DONE"),
    ]);
    steps.extend(line("prompt", "AVO_AGAIN"));
    steps.push(wait_for("answered", "● ok"));
    steps.extend(line("exit", "/exit"));
    steps.extend([
        wait_for("ended", "That session exited. Press Enter to resume it"),
        // A job without a worker is listed as working for its first five seconds.
        wait_for("exited", "1 working · 1 completed"),
        keys("exit-view", &["Esc"]),
        wait_exit("exit"),
    ]);
    let extra = case.extra();
    let capture = (case.probe).launch_with(&["agents"], &case.ws, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    // The shell's own words at its /exit are all that is left below the view.
    let exit = capture.screen("exit");
    assert_restored(exit, "agent view exit");
    let mut left = exit["rows"].strings();
    left.retain(|line| !line.trim().is_empty());
    let job = case.read(&format!("jobs/{first}/state.json")).unwrap();
    let resume = format!("ryuzi --resume {}", job["sessionId"].as_str().unwrap());
    assert_eq!(left, ["Resume this session with:", &resume]);
    let listed = |label: &str, index: usize| row(capture.screen(label), index);
    assert!(listed("view", 6).starts_with("❯ ✻ AVO_OTHER"));
    assert_eq!(listed("view", 39), opened_footer("to-idle"));
    assert_eq!(listed("chosen", 39), opened_footer("to-idle"));
    assert_eq!(listed("stopped", 5), "  Working");
    assert!(listed("stopped", 6).starts_with("  ✻ AVO_OTHER"));
    assert_eq!(listed("stopped", 8), "  Completed");
    assert!(listed("stopped", 9).starts_with("❯ ∙ AVO_PROMPT    stopped from session  "));
    assert_eq!(listed("stopped", 39), opened_footer("done-stopped"));
    assert!(listed("back", 6).starts_with("❯ ✻ AVO_PROMPT"));
    assert!(listed("back", 7).starts_with("  ✻ AVO_OTHER"));
    assert_eq!(listed("back", 39), opened_footer("woken-left"));
    assert!(listed("exited", 9).starts_with("❯ ∙ AVO_PROMPT"));
    for label in ["stopped", "back", "ended"] {
        assert_view_modes(&capture, label);
    }
    let requests = case.main_requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(last_user_text(&requests[2]), "AVO_AGAIN");
    assert!(requests[2].to_string().contains("AVO_DONE"));
    let (_, left) = case.piped(&["agents", "--json"]);
    assert!(left.contains(&second) && !left.contains(&first), "{left}");
    case.stop(&second);
}

/// AC3 against agent-view-open-120x40.json `crashed`: Enter starts a Session the service gave up
/// again, with its conversation. One that is refused, here because its job names another
/// conversation, stays in the view, which says why until the next key.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn enter_starts_a_given_up_session_again_or_says_why_it_cannot() {
    let case = Case::new("AVO_DONE");
    let short = started(&case, "AVO_PROMPT", 1);
    let running = started(&case, "AVO_OTHER", 2);
    assert_eq!(case.piped(&["stop", &short]).0, 0);
    let path = format!("jobs/{short}/state.json");
    let mut job = case.read(&path).unwrap();
    job["state"] = "failed".into();
    job["detail"] = "exit 1 within 5s of spawn ×3".into();
    let write = |job: &Value| fs::write(case.probe.profile.join(&path), job.to_string()).unwrap();
    let given_up = job.clone();
    job["resumeSessionId"] = "0c12c12c-1111-4222-8333-c12c12c00001".into();
    write(&job);
    let steps = [
        wait_for("view", "1 working · 1 completed"),
        keys("down", &["Down", "Down"]),
        wait_for("chosen", "❯ ∙ AVO_PROMPT    exit 1 within 5s of spawn ×3"),
        keys("open", &["Enter"]),
        checkpoint(wait_for("refused", "Couldn't wake")),
        keys("open-again", &["Enter"]),
        wait_for("woken", "● AVO_DONE"),
        keys("leave", &["Ctrl+Z"]),
        wait_for("back", "enter to return"),
        keys("exit-view", &["Esc"]),
        wait_exit("exit"),
    ];
    let capture = case.launch(&[], &steps, |record| {
        if record["label"].str() == "refused" {
            write(&given_up);
        }
    });
    assert_eq!(capture.exit_code(), 0);
    let refused = capture.screen("refused");
    assert_eq!(
        row(refused, 39),
        format!("  Couldn't wake {short} — the job and its conversation name different Sessions")
    );
    assert!(row(refused, 9).starts_with("❯ ∙ AVO_PROMPT    exit 1 within 5s"));
    let back = capture.screen("back");
    assert!(row(back, 3).ends_with(" 2 working"));
    assert!(row(back, 6).starts_with("❯ ✻ AVO_PROMPT"));
    for label in ["refused", "back"] {
        assert_view_modes(&capture, label);
    }
    assert_eq!(case.main_requests().len(), 2);
    assert_eq!(case.piped(&["stop", &short]).0, 0);
    case.stop(&running);
}

/// `opening` of agent-view-open-120x40.json: while the service is found and wakes the Session, its
/// row says that it opens and the view still takes its keys. Escape gives the opening up and
/// stays. Here the service is exiting and holds its lock until `release` is there, so that the
/// wake waits for the next service.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn a_session_that_opens_slowly_leaves_the_view_its_keys() {
    let case = Case::new("AVO_DONE");
    let mut extra = case.extra().to_vec();
    extra.push(("RYUZI_TEST_DAEMON_FAULT", "exiting".into()));
    let launch = (case.probe).run_piped_with(&["--bg", "AVO_PROMPT"], &case.ws, &extra);
    assert!(launch.status.success());
    let short = idle(&case, "AVO_PROMPT", 1);
    assert_eq!(case.piped(&["stop", &short]).0, 0);
    let deadline = Instant::now() + Duration::from_secs(30);
    let exiting = || {
        let log = fs::read_to_string(case.probe.profile.join("daemon.log"));
        log.is_ok_and(|log| log.contains("idle 5s with no clients"))
    };
    while !exiting() {
        assert!(Instant::now() < deadline, "the service began to exit");
        std::thread::sleep(Duration::from_millis(50));
    }
    let steps = [
        wait_for("view", "enter to resume"),
        quick(keys("open", &["Enter"])),
        quick(wait_for("opening", "opening… · esc to cancel")),
        quick(keys("give-up", &["Esc"])),
        wait_gone("given-up", "opening…"),
        quick(keys("open-again", &["Enter"])),
        checkpoint(quick(wait_for("opening-again", "opening…"))),
        wait_for_within("session", "● AVO_DONE", 60_000),
        keys("leave", &["Ctrl+Z"]),
        checkpoint(wait_for("back", "enter to return")),
        wait_for("stopped", "1 completed"),
        keys("exit-view", &["Esc"]),
        wait_exit("exit"),
    ];
    let capture = case.launch(&[], &steps, |record| match record["label"].str() {
        "opening-again" => fs::write(case.probe.profile.join("release"), "").unwrap(),
        "back" => case.stop(&short),
        _ => {}
    });
    assert_eq!(capture.exit_code(), 0);
    let opening = row(capture.screen("opening"), 6);
    assert!(opening.starts_with('❯'), "{opening}");
    assert!(
        opening.contains(" AVO_PROMPT    opening… · esc to cancel  "),
        "{opening}"
    );
    let given_up = capture.screen("given-up");
    assert!(row(given_up, 6).starts_with("❯ ∙ AVO_PROMPT    stopped  "));
    assert_eq!(row(given_up, 39), row(capture.screen("view"), 39));
    assert_view_modes(&capture, "given-up");
}

/// AC4 against agent-view-open-120x40.json `removed`: once another command removed the opened
/// Session, the view selects the row that took its place and says what came of the Session.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn a_session_removed_while_it_is_open_leaves_its_place_to_the_next() {
    let case = Case::new("AVO_DONE");
    let first = started(&case, "AVO_PROMPT", 1);
    let second = started(&case, "AVO_OTHER", 2);
    let steps = [
        wait_for("view", "❯ ✻ AVO_OTHER"),
        keys("open", &["Enter"]),
        checkpoint(wait_for("session", "● ok")),
        wait_for("removed", "That session was removed"),
        keys("exit-view", &["Esc"]),
        wait_exit("exit"),
    ];
    let capture = case.launch(&[], &steps, |record| {
        if record["label"].str() == "session" {
            assert_eq!(case.piped(&["rm", &second]).0, 0);
        }
    });
    assert_eq!(capture.exit_code(), 0);
    let fixture: Value = serde_json::from_str(OPEN).unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    let removed = launches.iter().find(|of| of["label"] == "removed").unwrap();
    let screen = capture.screen("removed");
    assert_eq!(
        row(screen, 39),
        screen_of(&recorded(removed), "removed")[39]
    );
    assert!(row(screen, 6).starts_with("❯ ✻ AVO_PROMPT"));
    assert_view_modes(&capture, "removed");
    case.stop(&first);
}

#[test]
#[ignore = "needs the pseudo-console harness"]
fn a_cleared_draft_can_be_restored_and_an_untrusted_dispatch_refused() {
    let case = Case::new("unused");
    case.probe.seed_profile(&[]);
    let steps = [
        wait_for("empty", "describe a task"),
        paste("paste", "restore this!"),
        keys("erase", &["Backspace"]),
        quick(keys("first", &["Esc"])),
        quick(wait_for("clear", "esc again to clear")),
        keys("second", &["Esc"]),
        wait_for("cleared", "Cleared · ctrl+y to restore"),
        keys("restore", &["Ctrl+Y"]),
        wait_for("restored", "restore this"),
        keys("submit", &["Enter"]),
        wait_for("refused", "Workspace not trusted."),
        text("more", " too"),
        wait_for("typed", "restore this too"),
        quick(keys("clear-1", &["Esc"])),
        quick(wait_for("clear-again", "esc again to clear")),
        keys("clear-2", &["Esc"]),
        wait_for("cleared-again", "Cleared · ctrl+y to restore"),
        keys("leave", &["Esc"]),
        wait_exit("exit"),
    ];
    let capture = case.launch(&[], &steps, |_| {});
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(row(capture.screen("restored"), 37), "❯ restore this");
    // The refused prompt is in the composer again, the cursor behind it.
    assert_eq!(row(capture.screen("refused"), 37), "❯ restore this");
    assert_eq!(row(capture.screen("typed"), 37), "❯ restore this too");
    assert!(row(capture.screen("refused"), 3).ends_with("nothing running"));
    assert!(!case.probe.profile.join("daemon.lock").exists());
    assert!(case.main_requests().is_empty());
}

/// Leaving the view with a dispatch on its way: the view says that it waits and why, ends once the
/// service has the prompt, which runs, and a second Escape leaves at once and says which prompt may
/// not have started. The service gives that one up.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn leaving_waits_for_a_dispatch_unless_a_second_escape_leaves_at_once() {
    const WAITS: &str = "The background service is still starting your session";
    let case = Case::new("unused");
    // The service holds each answer until `release` is there; the first Session starts it.
    let mut held = case.extra().to_vec();
    held.push(("RYUZI_TEST_DAEMON_FAULT", "before-ack".into()));
    let release = case.probe.profile.join("release");
    fs::write(&release, "").unwrap();
    let first = (case.probe).run_piped_with(&["--bg", "FIRST"], &case.ws, &held);
    assert!(first.status.success(), "{first:?}");
    let jobs = || {
        let jobs = fs::read_dir(case.probe.profile.join("jobs")).unwrap();
        jobs.count()
    };
    assert_eq!(jobs(), 1);
    let leave = |prompt: &str, last: Vec<Step>, released: bool| {
        fs::remove_file(&release).unwrap();
        let mut steps = vec![
            wait_for("start", "FIRST"),
            text("type", prompt),
            wait_for("typed", "enter to create"),
            quick(keys("submit", &["Enter"])),
            quick(keys("leave", &["Esc"])),
            checkpoint(quick(wait_for("waits", WAITS))),
        ];
        steps.extend(last);
        let capture = case.probe.launch_observed(
            &["agents"],
            &case.ws,
            SIZE,
            &steps,
            &case.extra(),
            |record| {
                if released && record["label"].str() == "waits" {
                    fs::write(&release, "").unwrap();
                }
            },
        );
        assert_eq!(capture.exit_code(), 0);
        capture.screen("exit")["rows"].strings().join(" ")
    };

    assert_eq!(leave("SECOND", vec![wait_exit("exit")], true).trim(), "");
    assert_eq!(jobs(), 2);

    let now = vec![keys("now", &["Esc"]), wait_exit("exit")];
    let told = leave("THIRD", now, false);
    assert!(told.contains("may not have started (“THIRD”)"), "{told}");
    fs::write(&release, "").unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while jobs() != 2 {
        assert!(Instant::now() < deadline, "the launch was not given up");
        std::thread::sleep(Duration::from_millis(50));
    }
    let (status, listed) = case.piped(&["agents", "--json", "--all"]);
    assert_eq!(status, 0, "{listed}");
    assert!(
        listed.contains("SECOND") && !listed.contains("THIRD"),
        "{listed}"
    );
}

/// The footer row after step `step` of the options recording's launch `label`.
fn options_footer(label: &str, step: &str) -> String {
    let fixture: Value = serde_json::from_str(OPTIONS).unwrap();
    let launches = fixture["launches"].as_array().unwrap();
    let launch = (launches.iter())
        .find(|launch| launch["label"] == label)
        .unwrap();
    screen_of(&recorded(launch), step)[39].clone()
}

/// The one Session `agents --json` lists, once it has sent `model` a request and is idle: its
/// short id, its job and that request. A Session also reads idle before its first Turn starts.
fn answered_session(case: &Case, model: &str) -> (String, Value, Value) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let (status, listed) = case.piped(&["agents", "--json"]);
        assert_eq!(status, 0, "{listed}");
        let listed: Value = serde_json::from_str(&listed).unwrap();
        let request = (case.mock.log().iter())
            .filter(|record| record["type"].str() == "request")
            .filter_map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).ok())
            .find(|body| body["model"] == model && body["tools"].is_array());
        match request {
            Some(request) if listed[0]["status"] == "idle" => {
                assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
                let short = listed[0]["id"].as_str().unwrap().to_owned();
                let job = case.read(&format!("jobs/{short}/state.json")).unwrap();
                return (short, job, request);
            }
            _ => {}
        }
        assert!(Instant::now() < deadline, "waiting for a Turn: {listed}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn tool_names(request: &Value) -> Vec<&str> {
    (request["tools"].as_array().unwrap().iter())
        .filter_map(|tool| tool["name"].as_str())
        .collect()
}

/// The steps that type `AVO_PROMPT`, dispatch it, check it at a checkpoint and leave the view.
fn dispatched() -> Vec<Step> {
    let mut steps = vec![
        text("type", "AVO_PROMPT"),
        wait_for("composer", "enter to create"),
        keys("submit", &["Enter"]),
        checkpoint(quick(wait_for_within("dispatched", "✻ AVO_PROMPT", 60_000))),
        wait_for("stopped", "1 completed"),
        keys("exit-1", &["Ctrl+C"]),
    ];
    steps.extend(exit_after_first_ctrl_c("exit-1"));
    steps
}

/// agent-view-options-120x40.json `combined`: the view names the Model, the effort, the agent and
/// the mode it was given, and the Session it dispatches starts with each (AS4): its request's
/// Model and effort, the agent's instruction and tools, and plan mode, which the attached Session
/// shows.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn the_views_model_effort_agent_and_mode_reach_its_session() {
    let case = Case::new("unused");
    let agents = case.ws.join(".ryuzi").join("agents");
    fs::create_dir_all(&agents).unwrap();
    fs::write(
        agents.join("avo-reviewer.md"),
        "---\nname: avo-reviewer\ndescription: AVO review agent.\ntools: Read, Grep\n---\n\
         AVO_AGENT_INSTRUCTION: answer every task in one word.\n",
    )
    .unwrap();
    let args = [
        "--model",
        OTHER,
        "--effort",
        "low",
        "--agent",
        "avo-reviewer",
        "--permission-mode",
        "plan",
    ];
    let mut steps = vec![wait_for("view", "describe a task for a new session")];
    steps.extend(dispatched());
    let mut checked = false;
    let capture = case.launch(&args, &steps, |record| {
        if record["label"].str() != "dispatched" {
            return;
        }
        let (short, job, request) = answered_session(&case, OTHER);
        assert_eq!(
            job["respawnFlags"],
            json!([
                "--dispatched",
                "--agent",
                "avo-reviewer",
                "--model",
                OTHER,
                "--effort",
                "low",
                "--permission-mode",
                "plan"
            ])
        );
        assert_eq!(request["output_config"]["effort"], "low", "{request}");
        let system = request["system"].to_string();
        assert!(system.contains("AVO_AGENT_INSTRUCTION"), "{system}");
        let tools = tool_names(&request);
        assert!(
            tools.contains(&"Read") && tools.contains(&"Grep"),
            "{tools:?}"
        );
        assert!(
            !tools.contains(&"Bash") && !tools.contains(&"Write"),
            "{tools:?}"
        );
        case.probe.launch_with(
            &["attach", &short],
            &case.ws,
            SIZE,
            &[
                wait_for("attached", "plan mode on"),
                keys("detach", &["Ctrl+Z"]),
                wait_exit("detached"),
            ],
            &case.extra(),
        );
        case.stop(&short);
        checked = true;
    });
    assert!(checked, "the checkpoint's checks ran");
    assert_eq!(capture.exit_code(), 0);
    let view = capture.screen("view");
    assert!(
        row(view, 2).ends_with(r"New sessions: claude-sonnet-4-6 · low effort · ~\ws"),
        "{}",
        row(view, 2)
    );
    for (label, step) in [
        ("view", "start"),
        ("composer", "composer"),
        ("dispatched", "new-row"),
    ] {
        let want = options_footer("combined", step);
        assert_eq!(row(capture.screen(label), 39), want, "{label}");
    }
}

/// Writes `mcp.json`, holding the server `avocfg`, beside the Workspace and adds the server
/// `avouser` at the user scope. A server writes its log once it is started.
fn two_servers(case: &Case) {
    let home = &case.probe.home;
    let log = |name: &str| home.join(format!("{name}.jsonl"));
    let given = json!({"command": mcp_peer::peer(), "args": ["--log", log("avocfg")]});
    fs::write(
        home.join("mcp.json"),
        json!({"mcpServers": {"avocfg": given}}).to_string(),
    )
    .unwrap();
    let peer = mcp_peer::peer().to_string_lossy().into_owned();
    let user = log("avouser").to_string_lossy().into_owned();
    let (status, added) = case.piped(&[
        "mcp", "add", "--scope", "user", "avouser", "--", &peer, "--log", &user,
    ]);
    assert_eq!(status, 0, "{added}");
}

/// agent-view-options-120x40.json `mcp`: without --strict-mcp-config the server the view was
/// given joins the user's own in the Session it dispatches.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn the_views_servers_join_the_users_without_strict() {
    let case = Case::new("AVO_DONE");
    two_servers(&case);
    let args = ["--mcp-config", r"..\mcp.json"];
    let mut steps = vec![wait_for("view", "describe a task for a new session")];
    steps.extend(dispatched());
    let mut checked = false;
    let capture = case.launch(&args, &steps, |record| {
        if record["label"].str() != "dispatched" {
            return;
        }
        let (short, job, request) = answered_session(&case, MODEL);
        let config = case.probe.home.join("mcp.json");
        assert_eq!(
            job["respawnFlags"],
            json!(["--dispatched", "--mcp-config", config.to_string_lossy()])
        );
        let request = request.to_string();
        assert!(request.contains("mcp__avocfg__echo"), "{request}");
        assert!(request.contains("mcp__avouser__echo"), "{request}");
        case.stop(&short);
        checked = true;
    });
    assert!(checked, "the checkpoint's checks ran");
    assert_eq!(capture.exit_code(), 0);
}

/// agent-view-options-120x40.json `add-dir-relative`, `mcp-strict`, `allow-bypass`, `inherit` and
/// `bad-agent`: the view asks for bypass consent before it opens; its Session takes the folder
/// without a question, starts only the server given, starts in the inherited mode with bypass in
/// its cycle, and runs as the default agent for one that does not exist.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn the_views_folder_servers_and_modes_reach_its_session() {
    let case = Case::new("AVO_DONE");
    let home = case.probe.home.clone();
    let extra = home.join("extra");
    fs::create_dir_all(&extra).unwrap();
    fs::write(extra.join("avo-extra.txt"), "AVO_EXTRA_FILE\n").unwrap();
    // The strict launch leaves the user's server out.
    two_servers(&case);
    let log = |name: &str| home.join(format!("{name}.jsonl"));
    let args = [
        "agents",
        "--add-dir",
        r"..\extra",
        "--mcp-config",
        r"..\mcp.json",
        "--strict-mcp-config",
        "--inherit-permission-mode",
        "acceptEdits",
        "--allow-dangerously-skip-permissions",
        "--agent",
        "avo-missing",
    ];
    let mut steps = vec![
        wait_for("warning", "Yes, I accept"),
        sleep("consent ready", CONSENT_QUIET_MS),
        keys("down", &["Down"]),
        wait_for("focus", "❯ Yes, I accept"),
        keys("accept", &["Enter"]),
        wait_for("view", "describe a task for a new session"),
    ];
    steps.extend(dispatched());
    let mut checked = false;
    let observe = |record: &Json| {
        if record["label"].str() != "dispatched" {
            return;
        }
        let (short, job, request) = answered_session(&case, MODEL);
        let folder = extra.to_string_lossy().into_owned();
        let config = home.join("mcp.json").to_string_lossy().into_owned();
        assert_eq!(
            job["respawnFlags"],
            json!([
                "--dispatched",
                "--add-dir",
                folder,
                "--mcp-config",
                config,
                "--strict-mcp-config",
                "--agent",
                "avo-missing",
                "--inherit-permission-mode",
                "acceptEdits",
                "--allow-dangerously-skip-permissions"
            ])
        );
        let request = request.to_string();
        assert!(request.contains(&folder.replace('\\', "\\\\")), "{request}");
        assert!(request.contains("mcp__avocfg__echo"), "{request}");
        assert!(!request.contains("mcp__avouser__"), "{request}");
        assert!(log("avocfg").exists());
        case.probe.launch_with(
            &["attach", &short],
            &case.ws,
            SIZE,
            &[
                wait_for("attached", "accept edits on"),
                keys("to-plan", &["Shift+Tab"]),
                wait_for("plan", "plan mode on"),
                keys("to-bypass", &["Shift+Tab"]),
                wait_for("bypass", "bypass permissions on"),
                keys("detach", &["Ctrl+Z"]),
                wait_exit("detached"),
            ],
            &case.extra(),
        );
        case.stop(&short);
        checked = true;
    };
    let extra_environment = case.extra();
    let capture =
        case.probe
            .launch_observed(&args, &case.ws, SIZE, &steps, &extra_environment, observe);
    assert!(checked, "the checkpoint's checks ran");
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(
        row(capture.screen("view"), 39),
        "  ⏵⏵ accept edits · @avo-missing · ? for shortcuts"
    );
    // The strict launch never started the user's server.
    assert!(!log("avouser").exists());
}

/// agent-view-options-120x40.json `bypass`: once the warning is accepted the view names bypass,
/// and the Session it dispatches starts in it without asking again.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn skipping_permissions_in_the_view_starts_its_session_in_bypass() {
    let case = Case::new("AVO_DONE");
    let args = ["agents", "--dangerously-skip-permissions"];
    let mut steps = vec![
        wait_for("warning", "Yes, I accept"),
        sleep("consent ready", CONSENT_QUIET_MS),
        keys("down", &["Down"]),
        wait_for("focus", "❯ Yes, I accept"),
        keys("accept", &["Enter"]),
        wait_for("view", "describe a task for a new session"),
    ];
    steps.extend(dispatched());
    let mut checked = false;
    let observe = |record: &Json| {
        if record["label"].str() != "dispatched" {
            return;
        }
        let (short, job, _) = answered_session(&case, MODEL);
        assert_eq!(
            job["respawnFlags"],
            json!(["--dispatched", "--permission-mode", "bypassPermissions"])
        );
        case.probe.launch_with(
            &["attach", &short],
            &case.ws,
            SIZE,
            &[
                wait_for("attached", "bypass permissions on"),
                keys("detach", &["Ctrl+Z"]),
                wait_exit("detached"),
            ],
            &case.extra(),
        );
        case.stop(&short);
        checked = true;
    };
    let extra = case.extra();
    let capture = case
        .probe
        .launch_observed(&args, &case.ws, SIZE, &steps, &extra, observe);
    assert!(checked, "the checkpoint's checks ran");
    assert_eq!(capture.exit_code(), 0);
    let want = options_footer("bypass", "after-consent");
    assert_eq!(row(capture.screen("view"), 39), want);
}

/// agent-view-options-120x40.json `bypass`: the warning comes before the view, and declining it
/// ends the launch with no view and no service.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn declining_the_bypass_warning_ends_the_launch_without_a_view() {
    let case = Case::new("unused");
    let steps = [
        wait_for("warning", "Yes, I accept"),
        sleep("consent ready", CONSENT_QUIET_MS),
        keys("decline", &["Enter"]),
        wait_exit("exit"),
    ];
    let args = ["agents", "--dangerously-skip-permissions"];
    let extra = case.extra();
    let capture = case
        .probe
        .launch_with(&args, &case.ws, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 1);
    assert!(!case.probe.profile.join("daemon.lock").exists());
    assert!(case.main_requests().is_empty());
}

/// chunk-6g6dmv9p.js `applyBypassPolicyGate`: where a setting disables bypass, the launch says so
/// on stderr, asks for no consent and opens a view that names no bypass.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn bypass_disabled_by_a_setting_is_dropped_without_a_warning() {
    let case = Case::new("unused");
    case.probe.write_settings(
        r#"{"theme":"auto","permissions":{"disableBypassPermissionsMode":"disable"}}"#,
    );
    let steps = [
        wait_for("view", "describe a task for a new session"),
        keys("leave", &["Esc"]),
        wait_exit("exit"),
    ];
    let args = [
        "agents",
        "--dangerously-skip-permissions",
        "--allow-dangerously-skip-permissions",
    ];
    let extra = case.extra();
    let capture = case
        .probe
        .launch_with(&args, &case.ws, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(row(capture.screen("view"), 39), "  ? for shortcuts");
    let left = capture.transcript();
    let said = "Bypass permissions mode was disabled by settings";
    assert_eq!(
        left.iter().filter(|line| line.contains(said)).count(),
        1,
        "{left:?}"
    );
}

/// AC2 against subagent-background-120x40.json `bg-panel` and agent-view-actions-120x40.json
/// `idle`: Left in a shell with an empty composer opens the agent view with the Session in it,
/// selected under Needs input below the row that says where it went; Enter returns to it, Left
/// there comes back to the view, and two Ctrl+C leave the Session running.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn left_in_a_shell_opens_the_view_with_its_session_and_enter_returns() {
    let fixture: Value = serde_json::from_str(SUBAGENT).unwrap();
    // Each step of this recording holds its whole screen.
    let steps = fixture["launches"][0]["steps"].as_array().unwrap();
    let step = steps.iter().find(|step| step["label"] == "bg-panel");
    let want = screen_of(&recorded(&json!({"steps": [step]})), "bg-panel");
    let case = Case::new("BG_LAUNCHED");
    let mut steps = vec![
        wait_for("composer", "? for shortcuts"),
        text("type", "Run background agent."),
        keys("submit", &["Enter"]),
        wait_for("reply", "BG_LAUNCHED"),
        wait_for("idle", "? for shortcuts"),
        keys("left-key", &["Left"]),
        wait_for("left", "enter to return"),
        keys("enter-key", &["Enter"]),
        wait_for("returned", "● BG_LAUNCHED"),
        keys("left-key-2", &["Left"]),
        checkpoint(wait_for("left-2", "enter to return")),
        keys("exit-1", &["Ctrl+C"]),
    ];
    steps.extend(exit_after_first_ctrl_c("exit-1"));
    let mut sessions = Vec::new();
    let extra = case.extra();
    let capture = case
        .probe
        .launch_observed(&[], &case.ws, SIZE, &steps, &extra, |record| {
            if record["label"].str() == "left-2" {
                let (status, listed) = case.piped(&["agents", "--json", "--all"]);
                assert_eq!(status, 0, "{listed}");
                sessions = serde_json::from_str::<Vec<Value>>(&listed).unwrap();
            }
        });
    assert_eq!(capture.exit_code(), 0);
    assert_rows(&capture, "left", &want);
    let left = capture.screen("left");
    assert_eq!(left["buffer"].str(), "alternate");
    assert_eq!(left["title"].str(), "1 awaiting input · ryuzi agents");
    let returned = capture.screen("returned");
    let rows: Vec<String> = (0..SIZE.1).map(|index| row(returned, index)).collect();
    for said in ["❯ Run background agent.", "● BG_LAUNCHED"] {
        assert_eq!(
            rows.iter().filter(|row| *row == said).count(),
            1,
            "{rows:#?}"
        );
    }
    assert!(rows[39].starts_with("  ⏸ manual mode on"), "{rows:#?}");
    assert_eq!(row(capture.screen("left-2"), 5), want[5]);
    let [session] = &sessions[..] else {
        panic!("one Session: {sessions:?}");
    };
    assert_eq!(session["kind"], "background");
    assert_eq!(session["name"], "Run background agent.");
    assert_eq!(case.main_requests().len(), 1);
}

/// agent-view-actions-120x40.json, `shell-ends`: Left before any prompt opens the view with a
/// Session that waits for its first one; two Ctrl+C there end that Session with the view, as its
/// banner says, and leave no job.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn a_session_left_before_any_prompt_ends_with_the_view() {
    let recorded = actions("shell-ends");
    let case = Case::new("NOT_ASKED");
    let mut steps = vec![
        wait_for("composer", "? for shortcuts"),
        keys("left-key", &["Left"]),
        wait_for("left", "enter to return"),
        keys("exit-1", &["Ctrl+C"]),
        quick(wait_for("exit-1-shown", "again to exit")),
    ];
    steps.extend(exit_after_first_ctrl_c("exit-1"));
    let capture = case
        .probe
        .launch_with(&[], &case.ws, SIZE, &steps, &case.extra());
    assert_eq!(capture.exit_code(), 0);
    for label in ["left", "exit-1-shown"] {
        assert_rows(&capture, label, &screen_of(&recorded, label));
    }
    let (status, listed) = case.piped(&["agents", "--json", "--all"]);
    assert_eq!((status, listed.trim()), (0, "[]"));
    let jobs = fs::read_dir(case.probe.profile.join("jobs")).unwrap();
    let jobs: Vec<_> = (jobs.flatten()).filter(|job| job.path().is_dir()).collect();
    assert!(jobs.is_empty(), "{jobs:?}");
    assert_eq!(case.main_requests(), Vec::<Value>::new());
}

/// The first prompt of a Session that was left before any can be a reply from the view: the banner
/// then says that it keeps running, and it does.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn a_session_left_before_any_prompt_stays_once_it_was_replied_to() {
    let case = Case::new("FIRST_REPLY");
    let mut steps = vec![
        wait_for("composer", "? for shortcuts"),
        keys("left-key", &["Left"]),
        wait_for("left", "ctrl+c twice exits and ends it"),
        text("open", " "),
        wait_for("opened", "space to close"),
        text("type", "FIRST_PROMPT"),
        keys("send", &["Enter"]),
        wait_for("sent", "ctrl+c twice exits and it keeps running"),
        checkpoint(wait_for("answered", "FIRST_REPLY")),
        keys("exit-1", &["Ctrl+C"]),
    ];
    steps.extend(exit_after_first_ctrl_c("exit-1"));
    let mut jobs = Vec::new();
    let extra = case.extra();
    let capture = case
        .probe
        .launch_observed(&[], &case.ws, SIZE, &steps, &extra, |record| {
            if record["label"].str() == "exit-1" {
                let (_, listed) = case.piped(&["agents", "--json", "--all"]);
                jobs = serde_json::from_str::<Vec<Value>>(&listed).unwrap();
            }
        });
    assert_eq!(capture.exit_code(), 0);
    let hint = "  Press Ctrl-C again to exit · 1 agent will keep running";
    assert_eq!(row(capture.screen("exit-1"), 39), hint);
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    let left = fs::read_dir(case.probe.profile.join("jobs")).unwrap();
    assert_eq!(left.flatten().filter(|job| job.path().is_dir()).count(), 1);
    let [request] = &case.main_requests()[..] else {
        panic!("one request");
    };
    assert_eq!(last_user_text(request), "FIRST_PROMPT");
}

/// agent-view-actions-120x40.json, `shell-empty`: once its Session was opened again the banner
/// says that it keeps running, and it does; Escape opens it as Enter does. Its first prompt runs
/// in it.
#[test]
#[ignore = "needs the pseudo-console harness"]
fn a_session_left_before_any_prompt_stays_once_it_was_opened_again() {
    let recorded = actions("shell-empty");
    let case = Case::new("FIRST_REPLY");
    let idle = "manual mode on · ? for shortcuts";
    let mut steps = vec![
        wait_for("composer", "? for shortcuts"),
        keys("left-key", &["Left"]),
        wait_for("left", "enter to return"),
        keys("enter-key", &["Enter"]),
        wait_for("returned", idle),
        keys("left-key-2", &["Left"]),
        wait_for("left-2", "enter to return"),
        keys("escape-key", &["Esc"]),
        wait_for("escaped", idle),
        text("type", "FIRST_PROMPT"),
        keys("submit", &["Enter"]),
        wait_for("first", "● FIRST_REPLY"),
        wait_for("idle", idle),
        keys("left-key-3", &["Left"]),
        checkpoint(wait_for("after", "enter to return")),
        keys("exit-1", &["Ctrl+C"]),
    ];
    steps.extend(exit_after_first_ctrl_c("exit-1"));
    let mut sessions = Vec::new();
    let extra = case.extra();
    let capture = case
        .probe
        .launch_observed(&[], &case.ws, SIZE, &steps, &extra, |record| {
            if record["label"].str() == "after" {
                let (status, listed) = case.piped(&["agents", "--json", "--all"]);
                assert_eq!(status, 0, "{listed}");
                sessions = serde_json::from_str::<Vec<Value>>(&listed).unwrap();
            }
        });
    assert_eq!(capture.exit_code(), 0);
    for label in ["left", "left-2"] {
        assert_rows(&capture, label, &screen_of(&recorded, label));
    }
    let after = screen_of(&recorded, "after");
    assert_eq!(row(capture.screen("after"), 5), after[5]);
    let shown = row(capture.screen("after"), 12);
    assert!(
        shown.starts_with("❯ ✻ current session  FIRST_REPLY"),
        "{:?}",
        (3..16)
            .map(|i| row(capture.screen("after"), i))
            .collect::<Vec<_>>()
    );
    assert_eq!(sessions.len(), 1, "{sessions:?}");
    let [request] = &case.main_requests()[..] else {
        panic!("one request");
    };
    assert_eq!(last_user_text(request), "FIRST_PROMPT");
}
