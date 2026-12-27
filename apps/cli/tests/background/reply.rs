//! Space in the agent view at seams AS2 and AS4 (ticket f12-background-and-delegated-work/91)
//! against tests/fixtures/background/agent-view-actions-120x40.json, `reply` and `reply-stopped`,
//! and agent-view-leaving-120x40.json, `commands-idle`: a real view on a pseudo console takes a
//! reply in its box and gives it to the selected Session, once, as its person's next line.

use super::attach::{Bench, ACTIONS};
use super::slash::scripted;
use super::*;
use common::json::Json;
use common::shell::{
    self, checkpoint, keys, row, text, wait_exit, wait_for as wait, wait_for_rows, wait_gone,
    Capture,
};

const LEAVING: &str =
    include_str!("../../../../tests/fixtures/background/agent-view-leaving-120x40.json");

/// The rows of the reply's box and of the footer below it.
const BOX: std::ops::Range<usize> = 34..40;

/// The recorded rows of the box at the step `label` of `launch`, each step's rows applied over
/// those before it.
fn recorded_box(launch: &str, label: &str) -> Vec<String> {
    let fixtures = [ACTIONS, LEAVING].map(|text| recorded(text)["launches"].take());
    let mut launches = fixtures.iter().flat_map(|of| of.as_array().unwrap());
    let launch = launches.find(|of| of["label"] == launch).unwrap();
    let mut rows = vec![String::new(); 40];
    for step in launch["steps"].as_array().unwrap() {
        for (index, row) in step["rows"].as_object().unwrap() {
            rows[index.parse::<usize>().unwrap()] = row.as_str().unwrap().to_owned();
        }
        if step["label"] == label {
            return rows[BOX].to_vec();
        }
    }
    panic!("no step {label}");
}

/// Requires the box of `capture` at the step `label` to be the one `launch` records there.
fn assert_box(capture: &Capture, label: &str, launch: &str) {
    let screen = capture.screen(label);
    let shown: Vec<String> = BOX.map(|index| row(screen, index)).collect();
    assert_eq!(shown, recorded_box(launch, label), "{label}");
}

/// Waits until the box is whole as `launch` records it at the step `label`: its footer changes with
/// the first letter typed, before the text is all there.
fn boxed(label: &str, launch: &str) -> shell::Step {
    let rows: Vec<(usize, String)> = BOX.zip(recorded_box(launch, label)).collect();
    checkpoint(wait_for_rows(label, &rows, 40))
}

/// The bench's variables and a helper Model, as the recording's, whose answers leave a job the last
/// line of each reply.
fn helped(bench: &Bench) -> Vec<(&'static str, String)> {
    let mut extra = bench.extra();
    extra.push(("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".to_owned()));
    extra
}

/// `--bg <prompt>` with [`helped`]: the short id of the Session.
fn bg(bench: &mut Bench, prompt: &str) -> String {
    let (cwd, extra) = (&bench.workspace, helped(bench));
    let run = (bench.term).run_piped_with(&["--bg", prompt], cwd, &extra);
    bench.owned.record();
    assert_eq!(run.status.code(), Some(0));
    short_of(&String::from_utf8(run.stdout).unwrap())
}

/// Lets the mock finish the reply it holds, then the one to the request that follows it.
fn next_turn(bench: &Bench) {
    wait_for(Duration::from_secs(60), "the reply's Turn", || {
        bench.mock.tick(3);
        (main_requests(&bench.mock).len() == 2).then_some(())
    });
    bench.mock.tick(100);
}

/// Shows the view through `steps` and leaves it with Ctrl+C twice.
fn view(bench: &Bench, mut steps: Vec<shell::Step>, observe: impl FnMut(&Json)) -> Capture {
    steps.extend(shell::exit_by_ctrl_c_twice());
    let (cwd, extra) = (&bench.workspace, helped(bench));
    let capture =
        (bench.term).launch_observed(&["agents"], cwd, (120, 40), &steps, &extra, observe);
    assert_eq!(capture.exit_code(), 0);
    capture
}

/// Requires the Session's second request to be the only one that carries `reply`, once, as the
/// person's own prompt after `before`.
fn replied_once(bench: &Bench, reply: &str, before: &[&str]) {
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert!(!requests[0].to_string().contains(reply));
    assert_eq!(last_user_text(&requests[1]), reply);
    let request = requests[1].to_string();
    assert_eq!(request.matches(reply).count(), 1, "{request}");
    for earlier in before {
        assert!(request.contains(earlier), "{earlier}: {request}");
    }
}

/// `reply`, `idle-peek` to `idle-closed`: the box shows the Session's last reply, keeps what was
/// typed when it closes, and gives it to the idle Session with Enter; it then stays open and shows
/// what the Session answers.
#[test]
fn a_reply_from_the_view_is_the_idle_sessions_next_prompt() {
    let mut bench = scripted(&["IDLE_REPLY", "IDLE_AGAIN"], &[]);
    let short = bg(&mut bench, "IDLE_PROMPT");
    let before = bench.status(&short, "idle");
    let capture = view(
        &bench,
        vec![
            wait("start", "IDLE_REPLY"),
            text("open", " "),
            boxed("idle-peek", "reply"),
            text("type", "IDLE_ANSWER"),
            boxed("idle-typed", "reply"),
            keys("esc", &["Esc"]),
            wait_gone("idle-esc", "esc to close"),
            text("open-2", " "),
            boxed("idle-kept", "reply"),
            keys("send", &["Enter"]),
            boxed("idle-answered", "reply"),
            text("close", " "),
            wait_gone("idle-closed", "space to close"),
        ],
        |_| {},
    );
    for label in ["idle-peek", "idle-typed", "idle-kept", "idle-answered"] {
        assert_box(&capture, label, "reply");
    }
    let closed = capture.screen("idle-closed");
    let footer = "  enter to open · space to reply · ctrl+x to remove · ? for shortcuts";
    assert_eq!(row(closed, 39), footer);
    replied_once(&bench, "IDLE_ANSWER", &["IDLE_PROMPT", "IDLE_REPLY"]);
    let after = bench.status(&short, "idle");
    assert_eq!(after["pid"], before["pid"]);
    bench.owned.end();
}

/// `reply`, `busy-peek` to `busy-sent`: a reply to a Session whose Turn runs is shown at once and
/// is a Turn of its own after that one.
#[test]
fn a_reply_to_a_busy_session_is_its_next_turn() {
    let mut bench = scripted(&["BUSY_REPLY", "MORE_1"], &["--manual-ticks"]);
    let short = bg(&mut bench, "BUSY_PROMPT");
    bench.status(&short, "busy");
    let mut during = 0;
    let capture = view(
        &bench,
        vec![
            wait("start", "space to reply"),
            text("open", " "),
            boxed("busy-peek", "reply"),
            text("type", "BUSY_ANSWER"),
            boxed("busy-typed", "reply"),
            keys("send", &["Enter"]),
            boxed("busy-sent", "reply"),
            wait("answered", "MORE_1"),
        ],
        |record| {
            if record["label"].str() == "busy-sent" {
                during = main_requests(&bench.mock).len();
                next_turn(&bench);
            }
        },
    );
    for label in ["busy-peek", "busy-typed", "busy-sent"] {
        assert_box(&capture, label, "reply");
    }
    assert_eq!(during, 1);
    replied_once(&bench, "BUSY_ANSWER", &["BUSY_PROMPT", "BUSY_REPLY"]);
    bench.owned.end();
}

/// `reply-stopped`: a reply wakes the stopped Session, whose conversation goes on with it.
#[test]
fn a_reply_wakes_a_stopped_session() {
    let mut bench = scripted(&["STOPPED_REPLY", "DONE_AGAIN"], &["--manual-ticks"]);
    let short = bg(&mut bench, "DONE_PROMPT");
    bench.status(&short, "busy");
    // The six events of its reply, so that the next one is held.
    bench.mock.tick(6);
    bench.status(&short, "idle");
    let stop = bench.piped(&["stop", &short]);
    assert_eq!(stop.status.code(), Some(0));
    let capture = view(
        &bench,
        vec![
            wait("start", "enter to resume"),
            text("open", " "),
            boxed("done-peek", "reply-stopped"),
            text("type", "DONE_ANSWER"),
            boxed("done-typed", "reply-stopped"),
            keys("send", &["Enter"]),
            boxed("sending-1", "reply-stopped"),
            boxed("done-answered", "reply-stopped"),
        ],
        |record| {
            if record["label"].str() == "sending-1" {
                next_turn(&bench);
            }
        },
    );
    for label in ["done-peek", "done-typed", "sending-1", "done-answered"] {
        assert_box(&capture, label, "reply-stopped");
    }
    let sent = capture.screen("sending-1");
    assert_eq!(row(sent, 5), "  Working");
    assert!(row(sent, 6).contains("DONE_ANSWER"), "{}", row(sent, 6));
    replied_once(&bench, "DONE_ANSWER", &["DONE_PROMPT", "STOPPED_REPLY"]);
    let answered = bench.status(&short, "idle");
    assert_eq!(answered["jobId"], short.as_str());
    bench.owned.end();
}

/// `commands-idle`: a reply may be a command. The Session runs `/rename`, and after a '!' one for
/// its shell, whose output goes to the Model. `/stop` stops the Session, which the view keeps.
#[test]
fn a_command_from_the_view_runs_in_its_session() {
    let mut bench = scripted(&["IDLE_REPLY", "REPLY_1"], &[]);
    let short = bg(&mut bench, "IDLE_PROMPT");
    let session = bench.status(&short, "idle")["sessionId"].clone();
    let session = session.as_str().unwrap();
    let capture = view(
        &bench,
        vec![
            wait("start", "IDLE_REPLY"),
            text("open", " "),
            boxed("peek", "commands-idle"),
            text("rename-type", "/rename NEW_NAME"),
            boxed("rename-typed", "commands-idle"),
            keys("rename-send", &["Enter"]),
            boxed("rename", "commands-idle"),
            text("bang-type", "!echo BANG_RAN"),
            boxed("bang-typed", "commands-idle"),
            keys("bang-send", &["Enter"]),
            boxed("bang", "commands-idle"),
            text("stop-type", "/stop"),
            checkpoint(wait("stop-typed", "enter to send")),
            keys("stop-send", &["Enter"]),
            checkpoint(wait("stop", "enter to resume · space to reply")),
        ],
        |record| {
            if record["label"].str() == "rename" {
                wait_for(Duration::from_secs(60), "the new name", || {
                    let (_, journal) = bench.journal(session)?;
                    journal
                        .contains("Session renamed to: NEW_NAME")
                        .then_some(())
                });
            }
        },
    );
    for label in ["peek", "rename-typed", "rename", "bang-typed", "bang"] {
        assert_box(&capture, label, "commands-idle");
    }
    let stopped = row(capture.screen("stop"), 6);
    assert!(
        stopped.starts_with("❯ ∙ ") && stopped.contains(" stopped "),
        "{stopped}"
    );
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    let request = requests[1].to_string();
    for line in ["<bash-input>echo BANG_RAN", "<bash-stdout>BANG_RAN"] {
        assert_eq!(request.matches(line).count(), 1, "{line}: {request}");
    }
    assert_eq!(bench.job(&short)["state"], "stopped");
    bench.owned.end();
}

/// A reply is its Session's only once that took it. One with a panel open does not, so after ten
/// seconds the box has the reply again, with why, and the Session never sends it.
#[test]
fn a_reply_that_its_session_does_not_take_is_typed_again() {
    let mut bench = scripted(&["IDLE_REPLY", "LATE_REPLY"], &[]);
    let short = bg(&mut bench, "IDLE_PROMPT");
    bench.status(&short, "idle");
    let extra = helped(&bench);
    let attach = |steps: &[shell::Step]| {
        let attach = ["attach", &*short];
        (bench.term).launch_with(&attach, &bench.workspace, (120, 40), steps, &extra)
    };
    attach(&[
        wait("attached", "IDLE_REPLY"),
        text("panel-type", "/help"),
        keys("panel-enter", &["Enter"]),
        wait("panel", "Esc to close"),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("detached"),
    ]);
    let capture = view(
        &bench,
        vec![
            wait("start", "IDLE_REPLY"),
            text("open", " "),
            wait("peek", "space to close"),
            text("type", "LATE_ANSWER"),
            keys("send", &["Enter"]),
            wait("untaken", "The session didn't take it"),
        ],
        |_| {},
    );
    let untaken = row(capture.screen("untaken"), 36);
    assert!(untaken.starts_with("│ ❯ LATE_ANSWER "), "{untaken}");
    let opened = attach(&[
        wait("attached", "Esc to close"),
        keys("panel-close", &["Esc"]),
        wait_gone("closed", "Esc to close"),
        text("next-type", "NEXT_PROMPT"),
        keys("next-enter", &["Enter"]),
        wait("answered", "LATE_REPLY"),
        keys("detach", &["Ctrl+Z"]),
        wait_exit("detached"),
    ]);
    let answered = opened.screen("answered");
    assert!((0..40).all(|index| !row(answered, index).contains("LATE_ANSWER")));
    let requests = main_requests(&bench.mock);
    assert_eq!(requests.len(), 2);
    assert!(!requests[1].to_string().contains("LATE_ANSWER"));
    bench.owned.end();
}
