//! /loop and ScheduleWakeup in the interactive shell on a Windows pseudo console, driven through
//! `tools/conpty-capture` against the mock Provider (seam AS2, with the requests of AS3): the
//! replay of fixtures/background/loop-120x40.json (F12 R74). A wake-up that comes while the shell
//! is idle shows '∷ Ryuzi resuming /loop wakeup (…)' and runs its prompt as a Turn; a tick the
//! Model marked as unchanged is folded away under the next tick's row, which counts such ticks;
//! the detailed transcript still shows them all; Esc cancels a pending wake-up. After
//! loop-lifetime-120x40.json, Ctrl+C at the idle prompt cancels it too, a process that takes over a
//! background Session has its pending wake-up again, and a plain shell that resumes a Session has
//! none.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`. A wake-up waits 60 s at the
//! least and runs at a whole minute, so each tick of these cases takes up to two minutes.

#![cfg(windows)]

mod common;

use std::collections::BTreeMap;
use std::fs;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    acting, exit_after_first_ctrl_c, exit_by_ctrl_c_twice, keys, quick, row, sleep, terminate,
    text, wait_for, wait_for_within, wait_gone, Probe, Step, PRODUCT, VERSION,
};
use ryuzi_engine::adapters::output::process;
use ryuzi_engine::domain::cron;
use serde_json::{json, Value};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
const ROW: &str = "∷ Ryuzi resuming /loop wakeup (";
/// The longest wait for one tick: the 60 s minimum, up to the next whole minute, and a margin.
const TICK: u64 = 180_000;

/// The recorded case `name`.
fn recorded(name: &str) -> Json {
    case_of("background/loop-120x40.json", name)
}

/// The recorded case `name` of a Session another process takes over.
fn resumed(name: &str) -> Json {
    case_of("background/loop-lifetime-120x40.json", name)
}

fn case_of(file: &str, name: &str) -> Json {
    let fixture = common::fixture(file);
    let cases = fixture["cases"].array();
    cases
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap()
        .clone()
}

/// The case's scripted replies as the mock's queue.
fn queue(case: &Json) -> Vec<String> {
    let replies = case["scriptedReplies"].array();
    let scripts = replies.iter().enumerate();
    scripts
        .map(|(n, reply)| {
            let message = format!("msg_loop_{n}");
            match reply.get("toolUse") {
                Some(call) => tool_use_script(
                    &message,
                    call["id"].str(),
                    call["name"].str(),
                    &call["input"].to_text(),
                ),
                None => text_script(&message, reply["text"].str()),
            }
        })
        .collect()
}

/// A shell launch of a recorded case: its probe, workspace and mock.
struct Shell {
    probe: Probe,
    ws: std::path::PathBuf,
    mock: MockProvider,
}

impl Shell {
    /// The workspace trusted, manual mode as recorded (`disableAutoMode`), and the mock
    /// answering the Model from `queue`.
    fn new(queue: &[String]) -> Shell {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings("{\"theme\": \"auto\", \"disableAutoMode\": \"disable\"}\n");
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        for (index, script) in queue.iter().enumerate() {
            let path = root.join(format!("queue-{}.sse", index + 1));
            fs::write(&path, script).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &args);
        Shell { probe, ws, mock }
    }

    fn run(&self, steps: &[Step]) -> common::shell::Capture {
        self.run_with(&["--model", MODEL], &[], steps)
    }

    /// A launch with the arguments `args` and the environment `extra`.
    fn run_with(
        &self,
        args: &[&str],
        extra: &[(&'static str, String)],
        steps: &[Step],
    ) -> common::shell::Capture {
        let mut extra = extra.to_vec();
        extra.push(("ANTHROPIC_BASE_URL", self.mock.base_url()));
        self.probe.launch_with(args, &self.ws, SIZE, steps, &extra)
    }

    /// The folder of the background Session [`SESSION`]'s job, whose processes the launches are
    /// that [`job`] is given to. The settings name their Model.
    fn seed_job(&self) -> std::path::PathBuf {
        let folder = self.probe.profile.join("jobs").join(&SESSION[..8]);
        fs::create_dir_all(&folder).unwrap();
        let record = json!({
            "short": &SESSION[..8], "sessionId": SESSION, "cwd": self.ws, "state": "working",
            "detail": "", "template": "bg", "intent": "", "createdAt": 1, "updatedAt": 1
        });
        fs::write(folder.join("state.json"), record.to_string()).unwrap();
        self.probe.write_settings(&format!(
            "{{\"theme\": \"auto\", \"disableAutoMode\": \"disable\", \"model\": \"{MODEL}\"}}\n"
        ));
        folder
    }

    /// The Session of the profile's one journal.
    fn session(&self) -> String {
        let projects = fs::read_dir(self.probe.profile.join("projects")).unwrap();
        let mut journals = projects
            .flat_map(|project| fs::read_dir(project.unwrap().path()).unwrap())
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "jsonl"));
        let journal = journals.next().unwrap();
        assert_eq!(journals.next(), None);
        journal.file_stem().unwrap().to_string_lossy().into_owned()
    }
}

/// The waits for `reply` and, under the step `label`, for the end of its Turn: the reply is drawn
/// before that, over a spinner.
fn answered(label: &str, reply: &str, within: u64) -> [Step; 2] {
    let drawn = format!("{label} reply");
    [
        quick(wait_for_within(&drawn, reply, within)),
        wait_gone(label, "esc to interrupt"),
    ]
}

/// The steps that start `/loop check the build` and wait for the scheduling reply.
fn start_loop() -> Vec<Step> {
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("start-idle", 1000),
        text("type-loop", "/loop check the build"),
        keys("submit-loop", &["Enter"]),
    ];
    steps.extend(answered("schedule", "SCHEDULED-LOOP", 20_000));
    steps
}

/// The background Session of the launches that take one over, and its job's environment.
const SESSION: &str = "85000085-1111-4222-8333-000000000085";

fn job() -> [(&'static str, String); 1] {
    [("RYUZI_BACKGROUND_JOB", SESSION[..8].to_owned())]
}

/// The reply that schedules the next run of `/loop check the build`, in at most two minutes.
fn schedule(call: &str) -> String {
    let input = r#"{"delaySeconds":60,"reason":"Wait.","prompt":"/loop check the build"}"#;
    tool_use_script("msg_schedule", call, "ScheduleWakeup", input)
}

/// The reply that ends the loop.
fn stop(call: &str) -> String {
    tool_use_script("msg_stop", call, "ScheduleWakeup", r#"{"stop":true}"#)
}

/// [`start_loop`], and the process ended from outside once the wake-up is set.
fn start_loop_and_die() -> Vec<Step> {
    let mut steps = start_loop();
    steps.push(sleep("scheduled", 1000));
    steps.push(terminate("die"));
    steps
}

/// The rows of the recorded step `label`, by their place.
fn recorded_rows(case: &Json, label: &str) -> BTreeMap<usize, String> {
    let steps = case["observed"]["steps"].array();
    let step = steps
        .iter()
        .find(|step| step["label"].str() == label)
        .unwrap();
    let Json::Object(rows) = &step["rows"] else {
        panic!("no rows in {label}")
    };
    rows.iter()
        .map(|(at, text)| (at.parse().unwrap(), text.str().to_owned()))
        .collect()
}

/// The rows of `screen` between the header and the composer as the recording has them in step
/// `label`, the comparator's name read as Ryuzi's and `{fireTime}` filled from `fires` in order.
/// Completion rows, whose verbs and times are observations, are left out.
fn assert_rows(screen: &Json, case: &Json, label: &str, fires: &[&str]) {
    let mut fires = fires.iter();
    let expected: BTreeMap<usize, String> = recorded_rows(case, label)
        .into_iter()
        .filter(|(at, text)| (6..36).contains(at) && !text.starts_with("✻ "))
        .map(|(at, text)| {
            let mut text = text.replace("Claude resuming", "Ryuzi resuming");
            while text.contains("{fireTime}") {
                text = text.replacen("{fireTime}", fires.next().unwrap(), 1);
            }
            (at, text)
        })
        .collect();
    for at in 6..36 {
        let shown = row(screen, at);
        match expected.get(&at) {
            Some(text) => assert_eq!(&shown, text, "{label} row {at}"),
            None => assert!(
                shown.is_empty() || shown.starts_with("✻ "),
                "{label} row {at}: {shown}"
            ),
        }
    }
}

/// The time the newest wake-up row of `screen` names.
fn newest_fire(screen: &Json) -> String {
    let rows = screen["rows"].strings();
    let line = rows
        .iter()
        .rev()
        .find_map(|line| line.strip_prefix(ROW))
        .unwrap_or_else(|| panic!("no wake-up row: {rows:#?}"));
    line.split_once(')').unwrap().0.to_owned()
}

/// The bodies of the requests the Model got.
fn model_requests(mock: MockProvider) -> Vec<Value> {
    mock.finish()
        .iter()
        .map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).unwrap())
        .filter(|body| body["model"] == MODEL && body.get("tools").is_some())
        .collect()
}

/// The text blocks of the last message of `body`, system reminders left out.
fn last_texts(body: &Value) -> Vec<String> {
    let last = body["messages"].as_array().unwrap().last().unwrap();
    match last["content"].as_str() {
        Some(text) => vec![text.to_owned()],
        None => last["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|block| block["text"].as_str())
            .filter(|text| !text.starts_with("<system-reminder>"))
            .map(str::to_owned)
            .collect(),
    }
}

/// The content of the last tool result of `body`.
fn last_result(body: &Value) -> String {
    let last = body["messages"].as_array().unwrap().last().unwrap();
    last["content"][0]["content"].as_str().unwrap().to_owned()
}

/// loop-120x40.json, tty-noop: each wake-up of an idle shell shows its row with its time and runs
/// the prompt as a Turn; two ticks in a row marked unchanged are folded under the next row, which
/// counts them; the tick after a changed one stands on its own; the detailed transcript shows all.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wake_up_runs_its_prompt_and_unchanged_ticks_fold() {
    let case = recorded("tty-noop");
    let shell = Shell::new(&queue(&case));
    let mut steps = start_loop();
    for (label, reply) in [
        ("tick1", "TICK-ONE-QUIET"),
        ("tick2", "TICK-TWO-QUIET"),
        ("tick3", "TICK-THREE-WORK"),
        ("tick4", "LOOP-STOPPED"),
    ] {
        steps.extend(answered(label, reply, TICK));
    }
    const DETAILED: &str = "Showing detailed transcript";
    steps.push(acting(keys("detailed", &["Ctrl+O"])));
    steps.push(wait_for("detailed", DETAILED));
    steps.push(acting(keys("back", &["Ctrl+O"])));
    steps.push(quick(wait_gone("back again", DETAILED)));
    steps.push(wait_for("back", "manual mode on"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run(&steps);

    let [first, second, third, fourth] =
        ["tick1", "tick2", "tick3", "tick4"].map(|label| newest_fire(capture.screen(label)));
    assert!(first != second && second != third && third != fourth);
    assert_rows(capture.screen("schedule"), &case, "schedule", &[]);
    assert_rows(capture.screen("tick1"), &case, "tick1", &[&first]);
    assert_rows(capture.screen("tick2"), &case, "tick2", &[&second, &first]);
    assert_rows(capture.screen("tick3"), &case, "tick3", &[&third, &first]);
    assert_rows(
        capture.screen("tick4"),
        &case,
        "tick4",
        &[&third, &first, &fourth],
    );
    assert_rows(
        capture.screen("back"),
        &case,
        "back-idle",
        &[&third, &first, &fourth],
    );
    let detailed = capture.screen("detailed")["rows"].strings();
    let shown: Vec<&str> = detailed
        .iter()
        .filter_map(|line| line.strip_prefix(ROW))
        .collect();
    assert_eq!(shown.len(), 4, "{detailed:#?}");
    assert!(shown[0].starts_with(&first), "{shown:?}");
    assert!(shown[3].starts_with(&fourth), "{shown:?}");
    for reply in ["TICK-ONE-QUIET", "TICK-TWO-QUIET", "TICK-THREE-WORK"] {
        assert!(detailed.iter().any(|line| line.contains(reply)), "{reply}");
    }

    // The requests of the ticks: the prompt as the user's text, after unchanged ticks behind a
    // note that counts them; the last stop finds nothing pending.
    let requests = model_requests(shell.mock);
    let ticks: Vec<Vec<String>> = requests
        .iter()
        .map(last_texts)
        .filter(|texts| texts.last().is_some_and(|text| text == "check the build"))
        .collect();
    assert_eq!(ticks.len(), 4, "{ticks:#?}");
    assert_eq!(ticks[0].len(), 1);
    assert_eq!(ticks[1].len(), 2);
    assert!(
        ticks[1][0].starts_with("[1 earlier /loop wakeup "),
        "{ticks:?}"
    );
    assert_eq!(ticks[2].len(), 2);
    assert!(
        ticks[2][0].starts_with("[2 earlier /loop wakeups "),
        "{ticks:?}"
    );
    assert_eq!(ticks[3].len(), 1);
    let stopped = last_result(requests.last().unwrap());
    assert!(
        stopped.starts_with("Loop stopped \u{2014} any dynamic loop in this session is ended; there was no pending wakeup to cancel."),
        "{stopped}"
    );
}

/// loop-120x40.json, tty-esc: Esc on an empty composer cancels the pending wake-up and says so;
/// a later stop finds none.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn escape_cancels_the_pending_wake_up() {
    let case = recorded("tty-esc");
    let shell = Shell::new(&queue(&case));
    // The recording's waits: the notice stands for 8 s after the key, and the last screen is
    // taken after that.
    let mut steps = start_loop();
    steps.push(sleep("schedule-idle", 1000));
    steps.push(keys("key-escape", &["Escape"]));
    steps.push(sleep("escape", 1500));
    steps.push(keys("key-escape-again", &["Escape"]));
    steps.push(sleep("escape-again", 1500));
    steps.push(text("type-stop", "Stop it."));
    steps.push(keys("submit-stop", &["Enter"]));
    steps.push(wait_for("wait-stop", "LOOP-STOPPED"));
    steps.push(sleep("stop", 6000));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run(&steps);
    for label in ["escape", "escape-again", "stop"] {
        assert_rows(capture.screen(label), &case, label, &[]);
    }
    let requests = model_requests(shell.mock);
    let stopped = last_result(requests.last().unwrap());
    assert!(
        stopped.contains("there was no pending wakeup to cancel."),
        "{stopped}"
    );
}

/// loop-lifetime-120x40.json, ctrl-c-draft: Ctrl+C at the idle prompt cancels the pending wake-up
/// and says so, and keeps the draft; the press after it clears the draft and arms the exit.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_cancels_the_pending_wake_up_and_keeps_the_draft() {
    let case = resumed("ctrl-c-draft");
    let shell = Shell::new(&queue(&case));
    let mut steps = start_loop();
    steps.push(text("type-draft", "A draft."));
    steps.push(wait_for("draft", "A draft."));
    steps.push(keys("cancel", &["Ctrl+C"]));
    steps.push(wait_for("press-1", "Pending wakeup cancelled"));
    steps.push(keys("arm", &["Ctrl+C"]));
    steps.push(wait_for("press-2", "Press Ctrl-C again to exit"));
    steps.extend(exit_after_first_ctrl_c("arm"));
    let capture = shell.run(&steps);
    let recorded = case["observed"]["launches"].array()[0]["steps"].array();
    for label in ["press-1", "press-2"] {
        let step = recorded.iter().find(|step| step["label"].str() == label);
        let rows = &step.unwrap()["rows"];
        let screen = capture.screen(label);
        for at in [6, 8, 35, 37, 39] {
            let expected = rows[at.to_string().as_str()].str().trim();
            assert_eq!(row(screen, at).trim(), expected, "{label} row {at}");
        }
    }
    assert_eq!(model_requests(shell.mock).len(), 2);
}

/// The pending wake-up a background Session's job folder keeps.
fn kept(folder: &std::path::Path) -> Option<Value> {
    let text = fs::read_to_string(folder.join(".pending-wakeup")).ok()?;
    Some(serde_json::from_str(&text).unwrap())
}

/// loop-lifetime-120x40.json, job-pending: the process of a background Session ends with a
/// wake-up pending, which its job folder keeps; the process that takes the Session over runs it
/// at its time, as the shell that set it would have.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_background_session_taken_over_runs_its_pending_wake_up() {
    let shell = Shell::new(&[
        schedule("toolu_p_1"),
        text_script("msg_p_1", "SCHEDULED-LOOP"),
        stop("toolu_p_2"),
        text_script("msg_p_2", "TICK-REPLY"),
    ]);
    let folder = shell.seed_job();
    let before = process::now_ms() as i64;
    shell.run_with(&["--session-id", SESSION], &job(), &start_loop_and_die());
    let pending = kept(&folder).expect("no pending wake-up kept");
    assert_eq!(pending["toolUseId"], "toolu_p_1");
    let due = pending["scheduledFor"].as_i64().unwrap();
    let began = pending["chainStartedAt"].as_i64().unwrap();
    assert!(before <= began && began < due, "{pending}");

    let mut steps = vec![
        wait_for("resumed", "SCHEDULED-LOOP"),
        wait_for_within("tick", "TICK-REPLY", TICK),
        sleep("tick-idle", 1000),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run_with(&["--resume", SESSION], &job(), &steps);
    let ran = cron::fire_time(due, &process::local_offset_ms);
    assert_eq!(newest_fire(capture.screen("tick")), ran);
    assert_eq!(kept(&folder), None);
    let requests = model_requests(shell.mock);
    assert_eq!(requests.len(), 4);
    let tick = last_texts(&requests[2]);
    assert!(
        tick.last()
            .unwrap()
            .ends_with("## Input\n\ncheck the build"),
        "{tick:?}"
    );
}

/// loop-lifetime-120x40.json, job-due: a wake-up whose time passed before another process took
/// the Session over does not run, and nothing is sent for it; a row says so, and the next prompt
/// tells the Model once that the loop stopped.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wake_up_due_before_the_takeover_is_told_with_the_next_prompt() {
    let shell = Shell::new(&[
        schedule("toolu_d_1"),
        text_script("msg_d_1", "SCHEDULED-LOOP"),
        text_script("msg_d_2", "NEXT-REPLY"),
        text_script("msg_d_3", "SECOND-REPLY"),
    ]);
    let folder = shell.seed_job();
    shell.run_with(&["--session-id", SESSION], &job(), &start_loop_and_die());
    // The takeover comes two minutes after the wake-up's time.
    let mut pending = kept(&folder).expect("no pending wake-up kept");
    pending["scheduledFor"] = json!(process::now_ms() as i64 - 120_000);
    fs::write(folder.join(".pending-wakeup"), pending.to_string()).unwrap();

    let mut steps = vec![wait_for("resumed", "SCHEDULED-LOOP"), sleep("quiet", 3000)];
    for (prompt, reply) in [
        ("Say the next word.", "NEXT-REPLY"),
        ("And one more.", "SECOND-REPLY"),
    ] {
        steps.push(text(&format!("type-{reply}"), prompt));
        steps.push(keys(&format!("enter-{reply}"), &["Enter"]));
        steps.push(wait_for(reply, reply));
        steps.push(sleep(&format!("idle-{reply}"), 1000));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run_with(&["--resume", SESSION], &job(), &steps);
    let case = resumed("job-due");
    let launches = case["observed"]["launches"].array();
    let quiet = launches[1]["steps"].array();
    let quiet = quiet.iter().find(|step| step["label"].str() == "quiet");
    let quiet = &quiet.unwrap()["rows"];
    let shown = capture.screen("quiet")["rows"].strings();
    let at = shown
        .iter()
        .position(|row| row.starts_with("● This session"));
    let at = at.unwrap_or_else(|| panic!("{shown:#?}"));
    let said = [0, 1].map(|n| shown[at + n].trim().to_owned()).join(" ");
    let recorded = [12, 13].map(|n| quiet[n.to_string().as_str()].str().trim().to_owned());
    assert_eq!(said, recorded.join(" ").replace("Claude", "Ryuzi"));
    let rows = capture.screen("SECOND-REPLY")["rows"].strings();
    assert!(!rows.iter().any(|row| row.starts_with(ROW)), "{rows:#?}");
    assert_eq!(kept(&folder), Some(pending));

    // Another process is not told again.
    let mut steps = vec![wait_for("resumed", "SECOND-REPLY"), sleep("quiet", 1000)];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = shell.run_with(&["--resume", SESSION], &job(), &steps);
    let shown = capture.screen("quiet")["rows"].strings();
    assert!(
        !shown.iter().any(|row| row.starts_with("● This session")),
        "{shown:#?}"
    );

    let requests = model_requests(shell.mock);
    assert_eq!(requests.len(), 4);
    let next = requests[2]["messages"].as_array().unwrap().last().unwrap();
    let [notice, prompt] = next["content"].as_array().unwrap().as_slice() else {
        panic!("{next}")
    };
    assert_eq!(prompt["text"], "Say the next word.");
    for fact in [
        "<system-reminder>",
        "<task-id>toolu_d_1</task-id>",
        "<tool-use-id>toolu_d_1</tool-use-id>",
        "<status>stopped</status>",
        "<summary>This session restarted 2m after its next /loop wakeup was due,",
    ] {
        assert!(
            notice["text"].as_str().unwrap().contains(fact),
            "{fact}: {notice}"
        );
    }
    for request in &requests[2..] {
        let sent = request["messages"].to_string();
        assert_eq!(
            sent.matches("<task-id>toolu_d_1</task-id>").count(),
            1,
            "{sent}"
        );
    }
}

/// loop-lifetime-120x40.json, closed-pending: a plain shell keeps no wake-up. The Session it
/// left has none pending when another shell resumes it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_plain_shell_that_resumes_a_session_has_no_wake_up() {
    let shell = Shell::new(&[
        schedule("toolu_c_1"),
        text_script("msg_c_1", "SCHEDULED-LOOP"),
        stop("toolu_c_2"),
        text_script("msg_c_2", "LOOP-STOPPED"),
    ]);
    shell.run(&start_loop_and_die());
    let session = shell.session();
    let mut steps = vec![
        wait_for("resumed", "SCHEDULED-LOOP"),
        text("type-stop", "Stop it."),
        keys("submit-stop", &["Enter"]),
        wait_for("stopped", "LOOP-STOPPED"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    shell.run_with(&["--resume", &session], &[], &steps);
    let requests = model_requests(shell.mock);
    let stopped = last_result(requests.last().unwrap());
    assert!(
        stopped.contains("there was no pending wakeup to cancel."),
        "{stopped}"
    );
}
