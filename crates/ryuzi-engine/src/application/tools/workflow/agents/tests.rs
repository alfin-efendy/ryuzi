//! The agents of a workflow run with controlled workers: the limit formula and its override
//! (chunk-8srvyna2.js `pjo`, chunk-8f81z438.js `k$r`, chunk-gw03y702.js `GO`), the run's gate,
//! the call cap, a hard token target and the stall retries (chunk-8srvyna2.js `$oa`, `joa`;
//! chunk-dy1shxyf.js `ro`, `Bs`), with the recorded label of a call
//! (fixtures/background/workflow-agents-print.json, task_progress records).

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use super::*;
use crate::application::workflow::{Call, Settlement};

const WAIT: Duration = Duration::from_secs(10);
const QUIET: Duration = Duration::from_millis(150);

#[test]
fn without_an_override_the_limit_is_the_processors_less_two_from_2_to_16() {
    assert_eq!(limit(1, None), 2);
    assert_eq!(limit(2, None), 2);
    assert_eq!(limit(4, None), 2);
    assert_eq!(limit(5, None), 3);
    assert_eq!(limit(12, None), 10);
    assert_eq!(limit(18, None), 16);
    assert_eq!(limit(19, None), 16);
    assert_eq!(limit(128, None), 16);
}

#[test]
fn an_override_of_digits_from_1_to_256_sets_the_limit() {
    assert_eq!(limit(12, Some("1")), 1);
    assert_eq!(limit(12, Some("2")), 2);
    assert_eq!(limit(12, Some("256")), 256);
    assert_eq!(limit(12, Some(" 7 ")), 7);
    assert_eq!(limit(12, Some("+3")), 3);
    assert_eq!(limit(4, Some("40")), 40);
}

#[test]
fn an_invalid_override_leaves_the_formula() {
    for value in [
        "0",
        "257",
        "-1",
        "2.5",
        "1e2",
        "two",
        "",
        " ",
        "99999999999999999999999",
    ] {
        assert_eq!(limit(12, Some(value)), 10, "{value:?}");
        assert_eq!(limit(1, Some(value)), 2, "{value:?}");
    }
}

/// A job that tells when it started and returns when the test lets it.
fn held(started: &Sender<usize>, n: usize) -> (Job, Sender<()>) {
    let (release, released) = mpsc::channel::<()>();
    let started = started.clone();
    let job: Job = Box::new(move || {
        let _ = started.send(n);
        let _ = released.recv_timeout(WAIT);
    });
    (job, release)
}

#[test]
fn a_gate_runs_its_limit_at_once_and_starts_the_next_waiting_job_when_one_returns() {
    let gate = Gate::new(2);
    let (started, starts) = mpsc::channel();
    let jobs: Vec<_> = (0..3).map(|n| held(&started, n)).collect();
    let mut releases = Vec::new();
    for (job, release) in jobs {
        assert!(gate.submit(job));
        releases.push(release);
    }
    let mut first: Vec<_> = (0..2).map(|_| starts.recv_timeout(WAIT).unwrap()).collect();
    first.sort_unstable();
    assert_eq!(first, [0, 1]);
    assert_eq!(starts.recv_timeout(QUIET), Err(RecvTimeoutError::Timeout));
    assert_eq!(gate.load(), (2, 1));
    // The second job returns first: the third starts in its slot.
    releases[1].send(()).unwrap();
    assert_eq!(starts.recv_timeout(WAIT), Ok(2));
    releases[0].send(()).unwrap();
    releases[2].send(()).unwrap();
    gate.close();
    assert_eq!(gate.load(), (0, 0));
}

#[test]
fn a_gate_of_one_runs_its_jobs_one_at_a_time_in_order() {
    let gate = Gate::new(1);
    let (started, starts) = mpsc::channel();
    let mut releases = Vec::new();
    for n in 0..4 {
        let (job, release) = held(&started, n);
        assert!(gate.submit(job));
        releases.push(release);
    }
    for (n, release) in releases.iter().enumerate() {
        assert_eq!(starts.recv_timeout(WAIT), Ok(n));
        assert_eq!(starts.recv_timeout(QUIET), Err(RecvTimeoutError::Timeout));
        release.send(()).unwrap();
    }
    gate.close();
}

#[test]
fn two_gates_do_not_share_their_slots() {
    let (one, two) = (Gate::new(1), Gate::new(1));
    let (started, starts) = mpsc::channel();
    let (a, release_a) = held(&started, 1);
    let (b, release_b) = held(&started, 2);
    assert!(one.submit(a));
    assert!(two.submit(b));
    let mut both = [
        starts.recv_timeout(WAIT).unwrap(),
        starts.recv_timeout(WAIT).unwrap(),
    ];
    both.sort_unstable();
    assert_eq!(both, [1, 2]);
    release_a.send(()).unwrap();
    release_b.send(()).unwrap();
    one.close();
    two.close();
}

#[test]
fn closing_a_gate_drops_the_waiting_jobs_and_waits_for_the_running_ones() {
    let gate = Gate::new(1);
    let (started, starts) = mpsc::channel();
    let (first, release) = held(&started, 0);
    let (second, _never) = held(&started, 1);
    assert!(gate.submit(first));
    assert!(gate.submit(second));
    assert_eq!(starts.recv_timeout(WAIT), Ok(0));
    let closing = {
        let gate = gate.clone();
        std::thread::spawn(move || gate.close())
    };
    std::thread::sleep(QUIET);
    assert!(!closing.is_finished(), "close waits for the running job");
    release.send(()).unwrap();
    closing.join().unwrap();
    assert_eq!(starts.recv_timeout(QUIET), Err(RecvTimeoutError::Timeout));
    let (late, _) = held(&started, 2);
    assert!(!gate.submit(late));
    assert_eq!(gate.load(), (0, 0));
}

/// One attempt a test's runner was asked for: its prompt, label and stall time, where the test
/// sends its end, and its handle.
type Asked = (String, String, Option<Duration>, Sender<Spawned>, Cancel);

/// The attempts a test's runner was asked for, and how each one ends: the test sends the end.
struct Workers {
    attempts: Receiver<Asked>,
}

/// A start whose attempts the test ends through [`Workers`]; a stopped attempt ends as stopped.
fn workers() -> (Start, Workers) {
    let (asked, attempts) = mpsc::channel();
    let asked = Mutex::new(asked);
    let start: Start = Arc::new(move |attempt: Attempt| {
        let (end, ended) = mpsc::channel();
        let cancel = attempt.cancel.clone();
        let sent = (
            attempt.prompt,
            attempt.label,
            attempt.stall,
            end,
            attempt.cancel,
        );
        lock(&asked).send(sent).unwrap();
        Box::new(move || loop {
            match ended.recv_timeout(Duration::from_millis(20)) {
                Ok(spawned) => return spawned,
                Err(RecvTimeoutError::Timeout) if !cancel.is_cancelled() => {}
                Err(_) => {
                    return Spawned {
                        usage: Usage::default(),
                        end: End::Stopped,
                        denials: Vec::new(),
                    }
                }
            }
        })
    });
    (start, Workers { attempts })
}

fn usage(input: u64, output: u64) -> Usage {
    Usage {
        input_tokens: input,
        output_tokens: output,
        ..Usage::default()
    }
}

fn completed(text: &str, tokens: u64, tool_uses: usize) -> Spawned {
    Spawned {
        usage: usage(12, 5),
        end: End::Completed(Final {
            text: text.into(),
            tokens,
            tool_uses,
            duration_ms: 1,
        }),
        denials: Vec::new(),
    }
}

/// An agent() call and where its answer arrives.
fn call(agents: &Agents, prompt: &str, options: Option<Value>, phase: Option<&str>) -> Pending {
    let (sender, settled) = mpsc::channel();
    let (slot, answer) = Call::new(1);
    let _ = slot.returned(Some(&sender));
    agents.agent(
        AgentCall {
            prompt: prompt.into(),
            options,
            phase: phase.map(str::to_owned),
        },
        answer,
    );
    Pending {
        settled,
        _sender: sender,
    }
}

struct Pending {
    settled: Receiver<(u64, Settlement)>,
    _sender: Sender<(u64, Settlement)>,
}

impl Pending {
    fn answer(&self) -> Settlement {
        self.settled.recv_timeout(WAIT).expect("an answer").1
    }

    fn unanswered(&self) -> bool {
        self.settled.recv_timeout(QUIET).is_err()
    }

    /// No answer has come so far.
    fn unanswered_now(&self) -> bool {
        self.settled.try_recv().is_err()
    }
}

#[test]
fn a_call_starts_one_attempt_with_its_framed_prompt_and_answers_with_the_final_message() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 2, None, None);
    let pending = call(&agents, "Answer with the word ALPHA.", None, Some("Ask"));
    let (prompt, label, stall, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(prompt, framed("Answer with the word ALPHA."));
    assert_eq!(label, "Answer with the word ALPHA.");
    assert_eq!(stall, None);
    end.send(completed("ALPHA-FORTY-FOUR", 13, 0)).unwrap();
    assert_eq!(
        pending.answer(),
        Settlement::Value(Some(json!("ALPHA-FORTY-FOUR")))
    );
    let rows = agents.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].label, "Answer with the word ALPHA.");
    assert_eq!(rows[0].phase.as_deref(), Some("Ask"));
    assert_eq!(rows[0].state, State::Done);
    let counts = agents.counts();
    assert_eq!(
        (counts.agents, counts.done, counts.errors, counts.empty),
        (1, 1, 0, 0)
    );
    assert_eq!((counts.tokens, counts.tool_uses), (13, 0));
    assert_eq!(agents.usage(), usage(12, 5));
    assert_eq!(agents.spent(), 5);
    agents.stop();
}

#[test]
fn the_task_is_framed_with_every_line_indented_by_two_spaces() {
    let framed = framed("first line\nsecond\n\nfourth");
    let (frame, task) = framed.rsplit_once(":\n").unwrap();
    assert!(!frame.is_empty());
    assert_eq!(task, "  first line\n  second\n  \n  fourth");
}

#[test]
fn a_label_option_names_the_call_and_a_phase_option_its_phase() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, None);
    let options = json!({"label": "My label", "phase": "Own phase"});
    let pending = call(&agents, "Prompt", Some(options), Some("Script phase"));
    let (_, label, _, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(label, "My label");
    end.send(completed("x", 1, 0)).unwrap();
    pending.answer();
    assert_eq!(agents.rows()[0].phase.as_deref(), Some("Own phase"));
    agents.stop();
}

#[test]
fn the_default_label_is_the_prompt_cut_at_60_code_units_with_white_space_folded() {
    let long = format!("  Look\tat   this:\n{}", "x".repeat(80));
    let cut: String = long
        .encode_utf16()
        .take(60)
        .map(|u| u as u8 as char)
        .collect();
    let folded = cut.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(label(&long, None), folded);
    // A cut in the middle of a surrogate pair drops its first half.
    let emoji = format!("{}\u{1F600}", "a".repeat(59));
    assert_eq!(label(&emoji, None), "a".repeat(59));
    assert_eq!(label("Short", Some(&json!({"label": null}))), "Short");
}

#[test]
fn calls_over_the_limit_wait_in_order_and_start_as_slots_free() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 2, None, None);
    let calls: Vec<_> = ["ZERO", "ONE", "TWO"]
        .iter()
        .map(|word| call(&agents, word, None, None))
        .collect();
    // The first two start together, in either order.
    let mut started = [
        workers.attempts.recv_timeout(WAIT).unwrap(),
        workers.attempts.recv_timeout(WAIT).unwrap(),
    ];
    started.sort_by_key(|attempt| attempt.0 != framed("ZERO"));
    let [zero, one] = started;
    assert_eq!(
        (zero.0.as_str(), one.0.as_str()),
        (&*framed("ZERO"), &*framed("ONE"))
    );
    assert!(
        workers.attempts.recv_timeout(QUIET).is_err(),
        "the third waits"
    );
    let states: Vec<_> = agents.rows().iter().map(|row| row.state).collect();
    assert_eq!(states, [State::Running, State::Running, State::Queued]);
    one.3.send(completed("B", 13, 0)).unwrap();
    let two = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(two.0, framed("TWO"));
    two.3.send(completed("C", 13, 0)).unwrap();
    zero.3.send(completed("A", 13, 0)).unwrap();
    let answers: Vec<_> = calls.iter().map(Pending::answer).collect();
    let texts = ["A", "B", "C"].map(|text| Settlement::Value(Some(json!(text))));
    assert_eq!(answers, texts, "each call gets its own agent's answer");
    assert_eq!(agents.counts().agents, 3);
    assert_eq!(agents.counts().done, 3);
    assert_eq!(agents.counts().tokens, 39);
    agents.stop();
}

#[test]
fn a_failed_attempt_answers_null_counts_an_error_and_frees_its_slot() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, None);
    let failing = call(&agents, "fails", None, None);
    let next = call(&agents, "next", None, None);
    let (_, _, _, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    end.send(Spawned {
        usage: usage(12, 5),
        end: End::Failed("Agent terminated early due to an API error: boom".into()),
        denials: Vec::new(),
    })
    .unwrap();
    assert_eq!(failing.answer(), Settlement::Value(None));
    let (prompt, _, _, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(prompt, framed("next"));
    end.send(completed("", 13, 0)).unwrap();
    assert_eq!(next.answer(), Settlement::Value(Some(json!(""))));
    let counts = agents.counts();
    assert_eq!(
        (counts.agents, counts.done, counts.errors, counts.empty),
        (2, 1, 1, 1)
    );
    assert_eq!(agents.rows()[0].state, State::Failed);
    agents.stop();
}

#[test]
fn a_stalled_attempt_starts_again_as_a_retry_and_its_success_answers() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, None);
    let options = json!({"stallMs": 2000});
    let pending = call(&agents, "Answer with the word ECHO.", Some(options), None);
    let (_, label, stall, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(label, "Answer with the word ECHO.");
    assert_eq!(stall, Some(Duration::from_millis(2000)));
    end.send(Spawned {
        usage: Usage::default(),
        end: End::Stalled,
        denials: Vec::new(),
    })
    .unwrap();
    let (prompt, label, _, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(prompt, framed("Answer with the word ECHO."));
    assert_eq!(label, "Answer with the word ECHO. (retry 1)");
    end.send(completed("ECHO-ON-TIME", 13, 0)).unwrap();
    assert_eq!(
        pending.answer(),
        Settlement::Value(Some(json!("ECHO-ON-TIME")))
    );
    let row = &agents.rows()[0];
    assert_eq!((row.state, row.attempt), (State::Done, 2));
    assert_eq!(agents.counts().agents, 1);
    agents.stop();
}

#[test]
fn an_agent_stalled_on_six_attempts_fails_its_call() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, Some(Duration::from_millis(700)));
    let pending = call(&agents, "stalls", None, None);
    for attempt in 1..=RETRIES + 1 {
        let (_, label, stall, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
        assert_eq!(stall, Some(Duration::from_millis(700)), "the default stall");
        if attempt > 1 {
            assert_eq!(label, format!("stalls (retry {})", attempt - 1));
        }
        end.send(Spawned {
            usage: Usage::default(),
            end: End::Stalled,
            denials: Vec::new(),
        })
        .unwrap();
    }
    let Settlement::Error(message) = pending.answer() else {
        panic!("the call fails");
    };
    assert!(
        message.contains("6") && message.contains("700"),
        "{message}"
    );
    assert!(
        workers.attempts.recv_timeout(QUIET).is_err(),
        "no seventh attempt"
    );
    assert_eq!(agents.counts().errors, 1);
    agents.stop();
}

#[test]
fn a_zero_stall_option_sets_no_stall_time() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, Some(Duration::from_secs(9)));
    let pending = call(&agents, "p", Some(json!({"stallMs": 0})), None);
    let (_, _, stall, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(stall, None);
    end.send(completed("x", 1, 0)).unwrap();
    pending.answer();
    agents.stop();
}

#[test]
fn the_thousandth_call_starts_and_the_next_is_refused_without_a_start() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 256, None, None);
    let mut calls = Vec::new();
    for n in 0..CAP {
        calls.push(call(&agents, &format!("p{n}"), None, None));
    }
    let refused = call(&agents, "one too many", None, None);
    let Settlement::Error(message) = refused.answer() else {
        panic!("the call over the cap fails");
    };
    assert!(message.contains("1000"), "{message}");
    assert_eq!(agents.counts().agents, CAP);
    agents.stop();
    let started = workers.attempts.try_iter().count();
    assert!(started <= 256, "no more than the limit started: {started}");
    // The stop joined every attempt: an answer would have come already.
    assert!(
        calls.iter().all(Pending::unanswered_now),
        "stopped calls get no answer"
    );
}

#[test]
fn without_a_token_target_spending_refuses_nothing() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, None);
    let first = call(&agents, "first", None, None);
    let (.., end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    end.send(completed("a", 13, 0)).unwrap();
    first.answer();
    let second = call(&agents, "second", None, None);
    let (.., end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    end.send(completed("b", 13, 0)).unwrap();
    assert_eq!(second.answer(), Settlement::Value(Some(json!("b"))));
    agents.stop();
}

#[test]
fn a_spent_token_target_refuses_new_calls_and_keeps_the_results_in_flight() {
    let (start, workers) = workers();
    // Each completed agent spends 5 output tokens.
    let agents = Agents::new(start, 2, Some(10), None);
    let a = call(&agents, "a", None, None);
    let b = call(&agents, "b", None, None);
    let mut started = [
        workers.attempts.recv_timeout(WAIT).unwrap(),
        workers.attempts.recv_timeout(WAIT).unwrap(),
    ];
    started.sort_by_key(|attempt| attempt.0 != framed("a"));
    let [first, second] = started;
    first.3.send(completed("A", 13, 0)).unwrap();
    a.answer();
    // 5 of 10 spent: a call still starts.
    let c = call(&agents, "c", None, None);
    let third = workers.attempts.recv_timeout(WAIT).unwrap();
    third.3.send(completed("C", 13, 0)).unwrap();
    c.answer();
    // 10 of 10 spent: the next call is refused, the one in flight keeps its result.
    let refused = call(&agents, "d", None, None);
    let Settlement::Error(message) = refused.answer() else {
        panic!("a call over the target fails");
    };
    assert!(message.contains("10"), "{message}");
    second.3.send(completed("B", 13, 0)).unwrap();
    assert_eq!(b.answer(), Settlement::Value(Some(json!("B"))));
    assert_eq!(agents.counts().agents, 3);
    assert!(workers.attempts.recv_timeout(QUIET).is_err());
    agents.stop();
}

#[test]
fn a_zero_token_target_refuses_nothing() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, Some(0), None);
    let pending = call(&agents, "a", None, None);
    let (.., end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    end.send(completed("A", 13, 0)).unwrap();
    assert_eq!(pending.answer(), Settlement::Value(Some(json!("A"))));
    agents.stop();
}

#[test]
fn stopping_the_agents_stops_the_running_attempts_and_drops_the_waiting_calls() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, None);
    let running = call(&agents, "runs", None, None);
    let waiting = call(&agents, "waits", None, None);
    let (.., cancel) = workers.attempts.recv_timeout(WAIT).unwrap();
    agents.stop();
    assert!(cancel.is_cancelled(), "the running attempt was stopped");
    assert!(running.unanswered() && waiting.unanswered());
    assert!(
        workers.attempts.recv_timeout(QUIET).is_err(),
        "the waiting call never starts"
    );
    let late = call(&agents, "late", None, None);
    assert!(late.unanswered());
    assert!(workers.attempts.recv_timeout(QUIET).is_err());
}
