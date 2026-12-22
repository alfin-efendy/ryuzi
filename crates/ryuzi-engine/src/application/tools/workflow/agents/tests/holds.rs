//! A run's agents and the hold on a sibling's first reply, with controlled workers that enter it
//! as the Session's runner does: what a call is held by, a stop, and a retry after a stall
//! (fixtures/background/workflow-stagger-print.json; chunk-dy1shxyf.js `mi`, `Un`).

use std::time::Instant;

use super::super::super::stagger::{Entered, Warmth};
use super::*;

/// One attempt that may start: its task, its part in the prefix, and where the test sends its
/// end.
struct Started {
    prompt: String,
    entered: Entered,
    end: Sender<Spawned>,
}

/// A start that enters each attempt's hold as the Session's runner does, with the Model the
/// task's first word names; it tells the test once the attempt may start.
fn runner() -> (Start, Receiver<Started>) {
    let (asked, attempts) = mpsc::channel();
    let asked = Mutex::new(asked);
    let start: Start = Arc::new(move |attempt: Attempt| {
        let (end, ended) = mpsc::channel();
        let cancel = attempt.cancel.clone();
        let task = attempt.prompt.rsplit_once(":\n  ").unwrap().1.to_owned();
        let model = task.split_whitespace().next().unwrap().to_owned();
        let entered = (attempt.hold)(&Resolved {
            model,
            effort: "medium".into(),
            tools: vec!["Bash".into()],
            cwd: "D:/ws".into(),
        });
        let started = Started {
            prompt: task,
            entered,
            end,
        };
        let _ = lock(&asked).send(started);
        Box::new(move || loop {
            match ended.recv_timeout(Duration::from_millis(20)) {
                Ok(spawned) => return spawned,
                Err(RecvTimeoutError::Timeout) if !cancel.is_cancelled() => {}
                Err(_) => return super::ended(End::Stopped, 0, 0),
            }
        })
    });
    (start, attempts)
}

fn next(attempts: &Receiver<Started>) -> Started {
    attempts.recv_timeout(WAIT).expect("an attempt may start")
}

/// No attempt may start for a while.
fn none(attempts: &Receiver<Started>) {
    let early = attempts.recv_timeout(Duration::from_millis(150));
    assert!(early.is_err(), "{} did not wait", early.unwrap().prompt);
}

/// A run of two slots whose table is `warmth`.
fn agents(start: Start, warmth: &Arc<Warmth>) -> Agents {
    let agents = Agents::new(start, 2, None, None);
    agents.warm_with(warmth.clone());
    agents
}

/// A table that only a reply, an end or a stop releases.
fn patient() -> Arc<Warmth> {
    Arc::new(Warmth::new(Duration::from_secs(600)))
}

#[test]
fn a_call_of_the_same_prefix_waits_for_the_first_reply() {
    let (start, attempts) = runner();
    let agents = agents(start, &patient());
    let _calls = [
        call(&agents, "one a", None, None),
        call(&agents, "one b", None, None),
    ];
    let first = next(&attempts);
    none(&attempts);
    first.entered.replied();
    let second = next(&attempts);
    drop((first.end, second.end));
    agents.stop();
}

#[test]
fn calls_the_session_resolved_otherwise_or_with_another_shared_head_do_not_wait() {
    let (start, attempts) = runner();
    let warmth = patient();
    let split = |length: u64| Some(json!({ "sharedHeadLength": length }));
    let run = agents(start.clone(), &warmth);
    let _models = [
        call(&run, "one a", None, None),
        call(&run, "two b", None, None),
    ];
    let held = [next(&attempts), next(&attempts)];
    // The same Model and no reply yet, but a head of their own: each goes first. The second
    // run shares the first's table.
    let heads = agents(start, &warmth);
    let _heads = [
        call(&heads, "one a shares this", split(5), None),
        call(&heads, "one b shares that", split(5), None),
    ];
    let split_heads = [next(&attempts), next(&attempts)];
    drop((held, split_heads));
    run.stop();
    heads.stop();
}

/// The schema a call names is part of its prefix (workflow-stagger-print.json, schema-same and
/// schema-differ).
#[test]
fn a_call_waits_only_for_one_that_names_the_same_schema() {
    let schema = |kind: &str| Some(json!({ "schema": { "type": kind } }));
    let (start, attempts) = runner();
    let run = agents(start, &patient());
    let _differ = [
        call(&run, "one a", schema("object"), None),
        call(&run, "one b", schema("array"), None),
    ];
    let both = [next(&attempts), next(&attempts)];
    drop(both);
    run.stop();
    let (start, attempts) = runner();
    let run = agents(start, &patient());
    let _same = [
        call(&run, "one a", schema("object"), None),
        call(&run, "one b", schema("object"), None),
    ];
    let first = next(&attempts);
    none(&attempts);
    first.entered.replied();
    drop(next(&attempts));
    drop(first.end);
    run.stop();
}

#[test]
fn stopping_the_agents_releases_an_attempt_that_waits() {
    let (start, attempts) = runner();
    let agents = agents(start, &patient());
    let _calls = [
        call(&agents, "one a", None, None),
        call(&agents, "one b", None, None),
    ];
    let first = next(&attempts);
    none(&attempts);
    let (stopped, done) = mpsc::channel();
    let stopping = agents.clone();
    std::thread::spawn(move || {
        stopping.stop();
        let _ = stopped.send(());
    });
    done.recv_timeout(WAIT)
        .expect("the stop waits for no reply");
    drop(first);
}

#[test]
fn a_stalled_attempt_starts_again_without_a_wait() {
    let (start, attempts) = runner();
    let base = Instant::now();
    let passed = Arc::new(Mutex::new(Duration::ZERO));
    let read = passed.clone();
    let now = move || base + *lock(&read);
    let warmth = Arc::new(Warmth::timed(Duration::from_secs(5), now));
    let agents = agents(start, &warmth);
    let _leader = call(&agents, "one leads", None, None);
    let leader = next(&attempts);
    let follower = call(&agents, "one stalls", Some(json!({"stallMs": 1})), None);
    let started = Instant::now();
    while warmth.waiting() == 0 {
        assert!(started.elapsed() < WAIT, "the second call did not wait");
        std::thread::sleep(Duration::from_millis(5));
    }
    *lock(&passed) += Duration::from_secs(5);
    warmth.wake();
    let stalled = next(&attempts);
    drop(stalled.entered);
    stalled.end.send(ended(End::Stalled, 0, 0)).unwrap();
    // The leader still has no reply, and the retry goes on all the same.
    let retry = next(&attempts);
    retry.end.send(completed("DONE", 1, 0)).unwrap();
    assert_eq!(follower.answer(), Settlement::Value(Some(json!("DONE"))));
    drop(leader);
    agents.stop();
}
