//! The worktree of an agent() call with isolation, with controlled workers and a controlled
//! worktree port (F12 R66, ticket 50): made for the call once it has its slot, worked in by
//! every attempt and settled once before the call answers (chunk-dy1shxyf.js, `ie?.isolation`;
//! fixtures/background/workflow-isolation-print.json). What the recording cannot hold back or
//! interrupt at will is checked here.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::{json, Value};

use super::*;

/// What the worktree port was asked, in order: `made <name>` and `settled <name>`.
type Log = Arc<Mutex<Vec<String>>>;

struct Made {
    name: String,
    folder: PathBuf,
    log: Log,
}

impl Isolation for Made {
    fn folder(&self) -> &Path {
        &self.folder
    }

    fn origin(&self) -> &Path {
        Path::new(r"D:\p\ws")
    }

    fn settle(self: Box<Self>) {
        lock(&self.log).push(format!("settled {}", self.name));
    }
}

fn folder(name: &str) -> PathBuf {
    Path::new(r"D:\p\ws\.ryuzi\worktrees").join(name)
}

/// A port that makes every worktree asked for, after `before` ran with its name.
fn worktrees(before: impl Fn(&str) + Send + Sync + 'static) -> (Isolate, Log) {
    let log = Log::default();
    let asked = log.clone();
    let isolate: Isolate = Arc::new(move |name: &str, _: &Cancel| {
        lock(&asked).push(format!("made {name}"));
        before(name);
        Ok(Box::new(Made {
            name: name.to_owned(),
            folder: folder(name),
            log: asked.clone(),
        }) as Box<dyn Isolation>)
    });
    (isolate, log)
}

/// An attempt as the runner was asked for it: its folder, its prompt and where its end goes.
type Ran = (Option<PathBuf>, String, Sender<Spawned>);

/// A start whose attempts the test ends; a stopped attempt ends as stopped.
fn runner() -> (Start, Receiver<Ran>) {
    let (asked, attempts) = mpsc::channel();
    let asked = Mutex::new(asked);
    let start: Start = Arc::new(move |attempt: Attempt| {
        let (end, ends) = mpsc::channel();
        let cancel = attempt.cancel;
        lock(&asked)
            .send((attempt.folder, attempt.prompt, end))
            .unwrap();
        Box::new(move || loop {
            match ends.recv_timeout(Duration::from_millis(20)) {
                Ok(spawned) => return spawned,
                Err(RecvTimeoutError::Timeout) if !cancel.is_cancelled() => {}
                Err(_) => return ended(End::Stopped, 0, 0),
            }
        })
    });
    (start, attempts)
}

/// The agents of run `wf_0123abcd-456`, at most `limit` at once, isolated by `isolate`.
fn isolating(limit: usize, isolate: Isolate) -> (Agents, Receiver<Ran>) {
    let (start, attempts) = runner();
    let agents = Agents::new(start, limit, None, None);
    agents.set_run("wf_0123abcd-456");
    agents.isolate_with(isolate);
    (agents, attempts)
}

fn isolated() -> Option<Value> {
    Some(json!({"isolation": "worktree"}))
}

/// The call's worktree is named by the run and the call's number, is made before the attempt,
/// which works in it and is told of it after its framed task, and is settled by the time the
/// call answers.
#[test]
fn an_isolated_calls_attempt_works_in_the_runs_numbered_worktree() {
    let (isolate, log) = worktrees(|_| {});
    let (agents, attempts) = isolating(2, isolate);
    let pending = call(&agents, "Do it.", isolated(), None);
    let (given, prompt, end) = attempts.recv_timeout(WAIT).unwrap();
    let made = folder("wf_0123abcd-456-1");
    assert_eq!(given.as_deref(), Some(made.as_path()));
    let note = prompt
        .strip_prefix(&format!("{}\n\n---\n", framed("Do it.")))
        .unwrap_or_else(|| panic!("no note after the task: {prompt}"));
    for named in [made.as_path(), Path::new(r"D:\p\ws")] {
        assert!(note.contains(&format!("`{}`", named.display())), "{note}");
    }
    assert_eq!(unframed(&prompt), "Do it.");
    assert_eq!(*lock(&log), ["made wf_0123abcd-456-1"]);
    end.send(completed("DONE", 13, 0)).unwrap();
    assert_eq!(pending.answer(), Settlement::Value(Some(json!("DONE"))));
    let settled = ["made wf_0123abcd-456-1", "settled wf_0123abcd-456-1"];
    assert_eq!(*lock(&log), settled);
    agents.stop();
}

/// Only "worktree" and "remote" change where an agent works; another text, a number or null
/// runs it where the run is (chunk-dy1shxyf.js, `ie?.isolation==="worktree"`).
#[test]
fn another_isolation_value_runs_the_agent_without_a_worktree() {
    let (isolate, log) = worktrees(|_| {});
    let (agents, attempts) = isolating(1, isolate);
    for value in [json!("none"), json!(""), json!(1), json!(null)] {
        let pending = call(&agents, "p", Some(json!({"isolation": value})), None);
        let (given, prompt, end) = attempts.recv_timeout(WAIT).unwrap();
        assert_eq!((given, prompt), (None, framed("p")), "{value}");
        end.send(completed("x", 1, 0)).unwrap();
        pending.answer();
    }
    assert!(lock(&log).is_empty());
    agents.stop();
}

/// A stalled attempt and its retry work in the one worktree of their call, settled once.
#[test]
fn a_retry_works_in_the_calls_one_worktree() {
    let (isolate, log) = worktrees(|_| {});
    let (agents, attempts) = isolating(1, isolate);
    let options = json!({"isolation": "worktree", "stallMs": 2000});
    let pending = call(&agents, "p", Some(options), None);
    let (first, prompt, end) = attempts.recv_timeout(WAIT).unwrap();
    end.send(ended(End::Stalled, 0, 0)).unwrap();
    let (second, again, end) = attempts.recv_timeout(WAIT).unwrap();
    assert_eq!((second, again), (first, prompt));
    assert_eq!(lock(&log).len(), 1, "one worktree, not yet settled");
    end.send(completed("x", 1, 0)).unwrap();
    pending.answer();
    let settled = ["made wf_0123abcd-456-1", "settled wf_0123abcd-456-1"];
    assert_eq!(*lock(&log), settled);
    agents.stop();
}

/// A call that waits for a slot has no worktree yet: it is made once the call starts, and one
/// call's worktree does not wait for another's to be settled.
#[test]
fn a_waiting_call_makes_its_worktree_once_it_has_a_slot() {
    let (isolate, log) = worktrees(|_| {});
    let (agents, attempts) = isolating(1, isolate);
    let first = call(&agents, "a", isolated(), None);
    let second = call(&agents, "b", isolated(), None);
    let (.., end) = attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(*lock(&log), ["made wf_0123abcd-456-1"]);
    end.send(completed("A", 1, 0)).unwrap();
    first.answer();
    let (given, _, end) = attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(given, Some(folder("wf_0123abcd-456-2")));
    end.send(completed("B", 1, 0)).unwrap();
    second.answer();
    assert_eq!(lock(&log).len(), 4);
    agents.stop();
}

/// A run makes one worktree at a time (chunk-dy1shxyf.js, `$a(1,UBe)`).
#[test]
fn a_run_makes_one_worktree_at_a_time() {
    let flight = Arc::new(Flight::default());
    let counted = flight.clone();
    let (isolate, _log) = worktrees(move |_| {
        let now = counted.now.fetch_add(1, Ordering::SeqCst) + 1;
        counted.most.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        counted.now.fetch_sub(1, Ordering::SeqCst);
    });
    let (agents, attempts) = isolating(3, isolate);
    let calls: Vec<_> = (0..3)
        .map(|_| call(&agents, "p", isolated(), None))
        .collect();
    for _ in 0..3 {
        let (.., end) = attempts.recv_timeout(WAIT).unwrap();
        end.send(completed("x", 1, 0)).unwrap();
    }
    calls.iter().for_each(|pending| drop(pending.answer()));
    assert_eq!(flight.most.load(Ordering::SeqCst), 1);
    agents.stop();
}

/// Stopping the run stops the isolated agent and settles its worktree before the stop returns,
/// and answers nothing.
#[test]
fn stopping_the_run_settles_an_interrupted_agents_worktree_once() {
    let (isolate, log) = worktrees(|_| {});
    let (agents, attempts) = isolating(1, isolate);
    let pending = call(&agents, "held", isolated(), None);
    let waiting = call(&agents, "waits", isolated(), None);
    let (.., _end) = attempts.recv_timeout(WAIT).unwrap();
    agents.stop();
    let settled = ["made wf_0123abcd-456-1", "settled wf_0123abcd-456-1"];
    assert_eq!(*lock(&log), settled);
    assert!(pending.unanswered() && waiting.unanswered());
    assert!(attempts.try_recv().is_err());
}

/// Told to leave its worktrees, as the print wait ceiling tells a run, a stop leaves the
/// stopped agent's worktree as it is, and an agent that completed before still settles its own
/// (workflow-isolation-print.json, iso-ceiling and iso-ceiling-write).
#[test]
fn a_run_told_to_leave_its_worktrees_keeps_a_stopped_agents_worktree() {
    let (isolate, log) = worktrees(|_| {});
    let (agents, attempts) = isolating(1, isolate);
    let done = call(&agents, "a", isolated(), None);
    let held = call(&agents, "b", isolated(), None);
    let (.., end) = attempts.recv_timeout(WAIT).unwrap();
    end.send(completed("A", 1, 0)).unwrap();
    done.answer();
    let (.., _end) = attempts.recv_timeout(WAIT).unwrap();
    agents.leave_worktrees();
    agents.stop();
    let left = [
        "made wf_0123abcd-456-1",
        "settled wf_0123abcd-456-1",
        "made wf_0123abcd-456-2",
    ];
    assert_eq!(*lock(&log), left);
    assert!(held.unanswered());
}

/// A run stopped while a worktree is made settles it and starts no agent in it: the agent never
/// started, so it is not counted among the agents the stop ended, as one that waits for a
/// sibling's reply (source only, chunk-0e2z8v2d.js `ijo`, chunk-j66yfj5v.js `G`: its entry has
/// no start yet).
#[test]
fn a_run_stopped_while_a_worktree_is_made_starts_no_agent() {
    let (making, made) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let (making, released) = (Mutex::new(making), Mutex::new(released));
    let (isolate, log) = worktrees(move |_| {
        lock(&making).send(()).unwrap();
        let _ = lock(&released).recv_timeout(WAIT);
    });
    let (agents, attempts) = isolating(1, isolate);
    let pending = call(&agents, "p", isolated(), None);
    made.recv_timeout(WAIT).unwrap();
    agents.cancel();
    release.send(()).unwrap();
    agents.stop();
    let settled = ["made wf_0123abcd-456-1", "settled wf_0123abcd-456-1"];
    assert_eq!(*lock(&log), settled);
    assert!(attempts.try_recv().is_err(), "no agent started");
    assert!(pending.unanswered());
    let counts = agents.counts();
    assert_eq!((counts.agents, counts.errors, counts.stopped), (1, 0, 0));
}

/// A stop of the run reaches the worktree that is being made: git's fetch ends and none is made.
/// The call ends as a stopped one's, not as one whose worktree could not be made.
#[test]
fn stopping_the_run_ends_the_making_of_a_worktree() {
    let (making, made) = mpsc::channel();
    let making = Mutex::new(making);
    let isolate: Isolate = Arc::new(move |_, cancel: &Cancel| {
        lock(&making).send(cancel.clone()).unwrap();
        let since = Instant::now();
        while !cancel.is_cancelled() && since.elapsed() < WAIT {
            std::thread::sleep(Duration::from_millis(5));
        }
        Err("stopped".into())
    });
    let (agents, attempts) = isolating(1, isolate);
    let pending = call(&agents, "p", isolated(), None);
    let making = made.recv_timeout(WAIT).unwrap();
    agents.stop();
    assert!(making.is_cancelled(), "the stop did not reach the making");
    assert!(attempts.try_recv().is_err(), "no agent started");
    assert!(pending.unanswered());
    let counts = agents.counts();
    assert_eq!((counts.agents, counts.errors, counts.stopped), (1, 0, 0));
}

/// The calls that wait to make their worktree when the run stops make none.
#[test]
fn a_stopped_run_makes_no_further_worktree() {
    let (making, made) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let (making, released) = (Mutex::new(making), Mutex::new(released));
    let (isolate, log) = worktrees(move |_| {
        lock(&making).send(()).unwrap();
        let _ = lock(&released).recv_timeout(WAIT);
    });
    let (agents, attempts) = isolating(3, isolate);
    let calls: Vec<_> = (0..3)
        .map(|_| call(&agents, "p", isolated(), None))
        .collect();
    made.recv_timeout(WAIT).unwrap();
    // The two other calls have their slots and wait for the first worktree to be made.
    while agents.rows().iter().any(|row| row.state != State::Running) {
        std::thread::sleep(Duration::from_millis(10));
    }
    agents.cancel();
    drop(release);
    agents.stop();
    let log = lock(&log).clone();
    assert_eq!(log.len(), 2, "one made and settled: {log:?}");
    assert!(calls.iter().all(Pending::unanswered) && attempts.try_recv().is_err());
    assert_eq!(agents.counts().stopped, 0);
}

/// A worktree that cannot be made fails the call with an Error named WorktreeIsolationError
/// that says why, counted as a failed agent; no agent starts.
#[test]
fn a_worktree_that_cannot_be_made_fails_the_call_before_any_attempt() {
    let isolate: Isolate = Arc::new(|_, _| Err("the folder is taken".into()));
    let (agents, attempts) = isolating(1, isolate);
    let pending = call(&agents, "p", isolated(), None);
    let Settlement::Named(name, message) = pending.answer() else {
        panic!("a named error");
    };
    assert_eq!(name, "WorktreeIsolationError");
    assert!(message.contains("the folder is taken"), "{message}");
    agents.stop();
    let counts = agents.counts();
    assert_eq!((counts.agents, counts.done, counts.errors), (1, 0, 1));
    assert_eq!(agents.rows()[0].state, State::Failed);
    assert!(attempts.try_recv().is_err());
}

/// isolation "remote" is refused before a worktree or an agent: the call takes its number and
/// is counted among the run's agents, neither done nor failed (workflow-isolation-print.json,
/// remote).
#[test]
fn remote_isolation_is_refused_without_a_worktree_or_an_attempt() {
    let (isolate, log) = worktrees(|_| {});
    let (agents, attempts) = isolating(1, isolate);
    let refused = call(&agents, "p", Some(json!({"isolation": "remote"})), None);
    let Settlement::Error(message) = refused.answer() else {
        panic!("the call fails");
    };
    assert!(message.contains("remote"), "{message}");
    assert!(lock(&log).is_empty() && attempts.try_recv().is_err());
    let counts = agents.counts();
    assert_eq!((counts.agents, counts.done, counts.errors), (1, 0, 0));
    // The next call is the run's second.
    let next = call(&agents, "q", isolated(), None);
    let (given, _, end) = attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(given, Some(folder("wf_0123abcd-456-2")));
    end.send(completed("x", 1, 0)).unwrap();
    next.answer();
    let rows = agents.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].index, rows[0].state), (2, State::Done));
    agents.stop();
}

/// An isolation that is a list or an object is refused, so that a script that asked for
/// isolation never gets an agent without it; such a call starts and counts nothing
/// (chunk-dy1shxyf.js `bs`).
#[test]
fn an_isolation_that_is_not_a_plain_value_is_refused() {
    let (isolate, log) = worktrees(|_| {});
    let (agents, attempts) = isolating(1, isolate);
    for value in [json!(["worktree"]), json!({"type": "worktree"})] {
        let refused = call(&agents, "p", Some(json!({"isolation": value})), None);
        let Settlement::Error(message) = refused.answer() else {
            panic!("the call fails");
        };
        assert!(message.contains("isolation"), "{message}");
    }
    assert_eq!(agents.counts().agents, 0);
    assert!(lock(&log).is_empty() && attempts.try_recv().is_err());
    agents.stop();
}
