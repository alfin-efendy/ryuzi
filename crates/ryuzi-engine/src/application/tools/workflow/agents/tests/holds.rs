//! A run's agents and the hold on a sibling's first reply, with controlled workers that enter it
//! as the Session's runner does: what a call is held by, a stop, a retry after a stall, and what
//! the run records of a held agent and of a shared head
//! (fixtures/background/workflow-stagger-print.json; chunk-dy1shxyf.js `mi`, `Un`).

use std::time::Instant;

use super::super::super::stagger::{Entered, Warmth};
use super::records::{default_agent, kept, recording};
use super::*;

/// One attempt that may start: its task, its part in the prefix, and where the test sends its
/// end.
struct Started {
    prompt: String,
    entered: Entered,
    end: Sender<Spawned>,
}

/// A start that enters each attempt's hold as the Session's runner does, with the Model the
/// task's first word names and the agent type after a slash in it; it tells the test once the
/// attempt may start. Its agent's ID is the task after `a-`.
fn runner() -> (Start, Receiver<Started>) {
    let (asked, attempts) = mpsc::channel();
    let asked = Mutex::new(asked);
    let start: Start = Arc::new(move |attempt: Attempt| {
        let (end, ended) = mpsc::channel();
        let cancel = attempt.cancel.clone();
        let task = attempt.prompt.rsplit_once(":\n  ").unwrap().1.to_owned();
        let word = task.split_whitespace().next().unwrap();
        let (model, kind) = word.split_once('/').unwrap_or((word, NAME));
        let entered = (attempt.hold)(&Resolved {
            model: model.into(),
            effort: "medium".into(),
            agent_type: kind.into(),
            tools: vec!["Bash".into()],
            cwd: "D:/ws".into(),
        });
        if cancel.is_cancelled() {
            return Box::new(|| super::ended(End::Stopped, 0, 0));
        }
        let id = format!("a-{task}");
        let _ = (attempt.begin)(default_agent(&id));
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
                Err(_) => {
                    return Spawned {
                        id,
                        ..super::ended(End::Stopped, 0, 0)
                    }
                }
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

/// Waits until one attempt waits for a sibling's reply.
fn until_one_waits(warmth: &Warmth) {
    let started = Instant::now();
    while warmth.waiting() == 0 {
        assert!(started.elapsed() < WAIT, "the second call did not wait");
        std::thread::sleep(Duration::from_millis(5));
    }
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
    let schema =
        |member: &str| Some(json!({ "schema": { "type": "object", "required": [member] } }));
    let (start, attempts) = runner();
    let run = agents(start, &patient());
    let _differ = [
        call(&run, "one a", schema("answer"), None),
        call(&run, "one b", schema("word"), None),
    ];
    let both = [next(&attempts), next(&attempts)];
    drop(both);
    run.stop();
    let (start, attempts) = runner();
    let run = agents(start, &patient());
    let _same = [
        call(&run, "one a", schema("answer"), None),
        call(&run, "one b", schema("answer"), None),
    ];
    let first = next(&attempts);
    none(&attempts);
    first.entered.replied();
    drop(next(&attempts));
    drop(first.end);
    run.stop();
}

/// A `schema` a script reads as false is none, for the key as for the answer (chunk-dy1shxyf.js
/// `mi`, `ie?.schema?...:""`): such a call waits for one that names no schema.
#[test]
fn a_false_zero_or_empty_schema_shares_the_prefix_of_a_call_without_one() {
    for unset in [json!(false), json!(0), json!(""), Value::Null] {
        let (start, attempts) = runner();
        let run = agents(start, &patient());
        let _calls = [
            call(&run, "one a", None, None),
            call(&run, "one b", Some(json!({ "schema": unset })), None),
        ];
        let first = next(&attempts);
        let early = attempts.recv_timeout(Duration::from_millis(150));
        assert!(
            early.is_err(),
            "schema {unset}: the second call did not wait"
        );
        first.entered.replied();
        drop(next(&attempts));
        drop(first.end);
        run.stop();
    }
}

/// The agent type is the one the Session resolved for the agent (workflow-stagger-print.json,
/// agent-type).
#[test]
fn agents_the_session_resolved_to_two_types_do_not_wait_for_each_other() {
    let (start, attempts) = runner();
    let agents = agents(start, &patient());
    let _calls = [
        call(&agents, "one/workflow-subagent a", None, None),
        call(&agents, "one/general-purpose b", None, None),
    ];
    let both = [next(&attempts), next(&attempts)];
    drop(both);
    agents.stop();
}

/// The entry of the call labelled `label` in the run's snapshot.
fn entry<'a>(snapshot: &'a Value, label: &str) -> &'a Value {
    let entries = snapshot["workflowProgress"].as_array().unwrap();
    let found = entries.iter().find(|entry| entry["label"] == label);
    found.unwrap_or_else(|| panic!("no entry {label}: {snapshot}"))
}

/// A held agent's entry starts before its wait, and its duration counts from the wait's end
/// (workflow-stagger-print.json, default, agents: the second one's request came 5020 ms after the
/// first's; its entry starts 9 ms after its call and lasts 157 ms).
#[test]
fn a_held_agents_entry_starts_before_its_wait_and_its_duration_leaves_it_out() {
    let (start, attempts) = runner();
    let warmth = patient();
    let agents = agents(start, &warmth);
    let memory = kept(&agents, Header::default());
    let calls = [
        call(&agents, "one a", None, None),
        call(&agents, "one b", None, None),
    ];
    let first = next(&attempts);
    until_one_waits(&warmth);
    std::thread::sleep(Duration::from_millis(400));
    let replied = super::super::records::now();
    first.entered.replied();
    let held = next(&attempts);
    for started in [&first, &held] {
        started.end.send(completed("DONE", 1, 0)).unwrap();
    }
    for call in &calls {
        call.answer();
    }
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);
    let snapshot = memory.snapshot();
    let entry = entry(&snapshot, &held.prompt);
    let ms = |name: &str| entry[name].as_u64().unwrap();
    assert!(ms("startedAt") + 200 <= replied, "{replied}: {entry}");
    assert!(
        ms("startedAt") + ms("durationMs") + 200 <= ms("lastProgressAt"),
        "the wait is no part of the duration: {entry}"
    );
}

/// An agent that waits as its run ends never started, like a call that waits for a slot: it is
/// not counted among the agents the end stopped, which a completed run tells as failed, its
/// entry has no start and no agent, and the journal does not name it (source only,
/// chunk-0e2z8v2d.js `ijo`, chunk-j66yfj5v.js `G`).
#[test]
fn an_agent_that_waits_as_its_run_ends_never_started() {
    let (start, attempts) = runner();
    let warmth = patient();
    let agents = agents(start, &warmth);
    let memory = kept(&agents, Header::default());
    let _calls = [
        call(&agents, "one a", None, None),
        call(&agents, "one b", None, None),
    ];
    let first = next(&attempts);
    until_one_waits(&warmth);
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);
    let journal = memory.journal();
    let told: Vec<_> = (journal.iter())
        .map(|line| (line["type"].as_str().unwrap(), line["label"].as_str()))
        .collect();
    assert_eq!(
        told,
        [("launched", None), ("started", Some(&*first.prompt))]
    );
    let snapshot = memory.snapshot();
    let held = match &*first.prompt {
        "one a" => "one b",
        _ => "one a",
    };
    assert!(entry(&snapshot, &first.prompt)["startedAt"].is_u64());
    for member in ["startedAt", "agentId", "promptFramed"] {
        assert_eq!(entry(&snapshot, held)[member], Value::Null, "{member}");
    }
    assert_eq!(agents.counts().stopped, 1);
}

/// A call with a shared head is told by what comes after it: its default label where that is more
/// than white space, also where the head does not split the task, and its prompt's preview where
/// it does (workflow-stagger-print.json, v-edges, agents). The third label starts with half a
/// character, which a text here cannot hold: U+FFFD stands for it.
#[test]
fn a_shared_head_is_left_out_of_a_calls_default_label_and_preview() {
    let (agents, memory) = recording(None, Header::default(), |_| completed("DONE", 1, 0));
    let pair = "AB\u{1F600} cut pair: answer.";
    let lines = "First line\nsecond line: answer.";
    let recorded = [
        ("Head zero: answer.", 0, "Head zero: answer.", None),
        ("Past the end: answer.", 500, "Past the end: answer.", None),
        (pair, 3, "\u{FFFD} cut pair: answer.", Some(pair)),
        ("   blank head: answer.", 3, "blank head: answer.", None),
        ("Blank tail.   ", 11, "Blank tail.", None),
        (
            lines,
            5,
            "line second line: answer.",
            Some("line\nsecond line: answer."),
        ),
        ("Head line\nTail line.", 10, "Tail line.", None),
    ];
    for (prompt, length, ..) in recorded {
        let options = json!({ "sharedHeadLength": length });
        call(&agents, prompt, Some(options), None).answer();
    }
    let labelled = json!({ "sharedHeadLength": 5, "label": "Own label" });
    call(&agents, lines, Some(labelled), None).answer();
    agents.stop();
    agents.ended("completed", None, None, Duration::ZERO);
    let snapshot = memory.snapshot();
    let entries = snapshot["workflowProgress"].as_array().unwrap();
    for (entry, (prompt, _, label, preview)) in entries.iter().zip(recorded) {
        assert_eq!(entry["label"], label, "{prompt}");
        assert_eq!(entry["promptPreview"], preview.unwrap_or(label), "{prompt}");
    }
    assert_eq!(entries[7]["label"], "Own label");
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
    until_one_waits(&warmth);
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
