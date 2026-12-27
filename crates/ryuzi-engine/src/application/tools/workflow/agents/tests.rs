//! The agents of a workflow run with controlled workers: the limit formula and its override
//! (chunk-8srvyna2.js `pjo`, chunk-8f81z438.js `k$r`, chunk-gw03y702.js `GO`), the run's gate,
//! the call cap, a hard token target and the stall retries (chunk-8srvyna2.js `$oa`, `joa`;
//! chunk-dy1shxyf.js `ro`, `Bs`), with the recorded label of a call
//! (fixtures/background/workflow-agents-print.json, task_progress records).

mod holds;
mod records;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use super::*;
use crate::application::chat::NO_EFFORT;
use crate::application::tools::structured_output::Outcome;
use crate::application::workflow::lookup::{Definition, Found, Source};
use crate::application::workflow::{Call, Settlement};

const WAIT: Duration = Duration::from_secs(10);

mod isolation;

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

/// How many of a test's jobs run now, and the most that ever ran at once.
#[derive(Default)]
struct Flight {
    now: AtomicUsize,
    most: AtomicUsize,
}

/// A job that tells when it started and returns when the test lets it, counted in `flight`
/// while it runs.
fn held(flight: &Arc<Flight>, started: &Sender<usize>, n: usize) -> (Job, Sender<()>) {
    let (release, released) = mpsc::channel::<()>();
    let (flight, started) = (flight.clone(), started.clone());
    let job: Job = Box::new(move || {
        let now = flight.now.fetch_add(1, Ordering::SeqCst) + 1;
        flight.most.fetch_max(now, Ordering::SeqCst);
        let _ = started.send(n);
        let _ = released.recv_timeout(WAIT);
        flight.now.fetch_sub(1, Ordering::SeqCst);
    });
    (job, release)
}

#[test]
fn a_gate_runs_its_limit_at_once_and_starts_the_next_waiting_job_when_one_returns() {
    let gate = Gate::new(2);
    let flight = Arc::new(Flight::default());
    let (started, starts) = mpsc::channel();
    let jobs: Vec<_> = (0..3).map(|n| held(&flight, &started, n)).collect();
    let mut releases = Vec::new();
    for (job, release) in jobs {
        assert!(gate.submit(job));
        releases.push(release);
    }
    // Two run and the third waits in line, before any of them returned.
    assert_eq!(gate.load(), (2, 1));
    let mut first: Vec<_> = (0..2).map(|_| starts.recv_timeout(WAIT).unwrap()).collect();
    first.sort_unstable();
    assert_eq!(first, [0, 1]);
    assert_eq!(gate.load(), (2, 1));
    // The second job returns first: the third starts in its slot.
    releases[1].send(()).unwrap();
    assert_eq!(starts.recv_timeout(WAIT), Ok(2));
    releases[0].send(()).unwrap();
    releases[2].send(()).unwrap();
    gate.close();
    assert_eq!(gate.load(), (0, 0));
    assert_eq!(
        flight.most.load(Ordering::SeqCst),
        2,
        "never more than the limit"
    );
}

#[test]
fn a_gate_of_one_runs_its_jobs_one_at_a_time_in_order() {
    let gate = Gate::new(1);
    let flight = Arc::new(Flight::default());
    let (started, starts) = mpsc::channel();
    let mut releases = Vec::new();
    for n in 0..4 {
        let (job, release) = held(&flight, &started, n);
        assert!(gate.submit(job));
        releases.push(release);
    }
    for (n, release) in releases.iter().enumerate() {
        assert_eq!(starts.recv_timeout(WAIT), Ok(n));
        // The job runs and the later ones wait in line.
        assert_eq!(gate.load(), (1, 3 - n));
        release.send(()).unwrap();
    }
    gate.close();
    assert_eq!(flight.most.load(Ordering::SeqCst), 1, "one at a time");
}

#[test]
fn two_gates_do_not_share_their_slots() {
    let (one, two) = (Gate::new(1), Gate::new(1));
    let flight = Arc::new(Flight::default());
    let (started, starts) = mpsc::channel();
    let (a, release_a) = held(&flight, &started, 1);
    let (b, release_b) = held(&flight, &started, 2);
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
    let flight = Arc::new(Flight::default());
    let (started, starts) = mpsc::channel();
    let (first, release) = held(&flight, &started, 0);
    // The waiting job holds the only sender of `dropped`: it is gone once the job is dropped.
    let (kept, dropped) = mpsc::channel::<()>();
    let second: Job = Box::new(move || kept.send(()).unwrap());
    assert!(gate.submit(first));
    assert!(gate.submit(second));
    assert_eq!(starts.recv_timeout(WAIT), Ok(0));
    let closing = {
        let gate = gate.clone();
        std::thread::spawn(move || gate.close())
    };
    assert_eq!(
        dropped.recv_timeout(WAIT),
        Err(RecvTimeoutError::Disconnected),
        "close dropped the waiting job without running it"
    );
    assert!(!closing.is_finished(), "close waits for the running job");
    release.send(()).unwrap();
    closing.join().unwrap();
    let (late, _) = held(&flight, &started, 2);
    assert!(!gate.submit(late));
    assert_eq!(gate.load(), (0, 0));
    assert!(starts.try_recv().is_err(), "no job started after the first");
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
                        id: "a1".into(),
                        tools: Vec::new(),
                        usage: Usage::default(),
                        tokens: 0,
                        tool_uses: 0,
                        end: End::Stopped,
                        denials: Vec::new(),
                        retyped: None,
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
        id: String::new(),
        tools: Vec::new(),
        usage: usage(12, 5),
        tokens,
        tool_uses,
        end: End::Completed(text.into()),
        denials: Vec::new(),
        retyped: None,
    }
}

/// An attempt that ended as `end` after its replies counted `tokens` and `tool_uses`.
fn ended(end: End, tokens: u64, tool_uses: usize) -> Spawned {
    Spawned {
        id: String::new(),
        tools: Vec::new(),
        usage: Usage::default(),
        tokens,
        tool_uses,
        end,
        denials: Vec::new(),
        retyped: None,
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
            key: String::new(),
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

    /// No answer has come so far.
    fn unanswered(&self) -> bool {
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
    assert_eq!(agents.usage_by_model(), [(None, usage(12, 5))]);
    assert_eq!(agents.spent(), 5);
    agents.stop();
}

#[test]
fn the_task_is_framed_with_every_line_indented_by_two_spaces() {
    let prompt = "first line\nsecond\n\nfourth";
    let framed = framed(prompt);
    let (frame, task) = framed.rsplit_once(":\n").unwrap();
    assert!(!frame.is_empty());
    assert_eq!(task, "  first line\n  second\n  \n  fourth");
    assert_eq!(unframed(&framed), prompt);
    assert_eq!(unframed("  no frame"), "  no frame");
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
    // The third waits in line for a slot.
    assert_eq!(agents.0.gate.load(), (2, 1));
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
        id: String::new(),
        tools: Vec::new(),
        usage: usage(12, 5),
        ..ended(
            End::Failed("Agent terminated early due to an API error: boom".into()),
            13,
            2,
        )
    })
    .unwrap();
    // The reference's agent() gives null for an agent that failed (chunk-dy1shxyf.js,
    // `if(A.apiError){...return null}`), as the Callbacks contract says: not undefined.
    assert_eq!(failing.answer(), Settlement::Value(Some(Value::Null)));
    let (prompt, _, _, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(prompt, framed("next"));
    end.send(completed("", 13, 0)).unwrap();
    assert_eq!(next.answer(), Settlement::Value(Some(json!(""))));
    let counts = agents.counts();
    assert_eq!(
        (counts.agents, counts.done, counts.errors, counts.empty),
        (2, 1, 1, 1)
    );
    // The failed agent's tokens and tool uses count as well (chunk-j66yfj5v.js `R6l` sums
    // every agent row; chunk-dy1shxyf.js `dn` reports them with the error).
    assert_eq!((counts.tokens, counts.tool_uses), (26, 2));
    assert_eq!(agents.rows()[0].state, State::Failed);
    agents.stop();
}

/// An attempt that ends stopped while the run goes on (its runner's thread ended without a
/// completion) fails its call with null and frees its slot: the script does not wait forever.
#[test]
fn an_attempt_stopped_while_the_run_goes_on_answers_null_and_frees_its_slot() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, None);
    let lost = call(&agents, "lost", None, None);
    let next = call(&agents, "next", None, None);
    let (.., end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    end.send(ended(End::Stopped, 0, 0)).unwrap();
    assert_eq!(lost.answer(), Settlement::Value(Some(Value::Null)));
    let (prompt, .., end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(prompt, framed("next"));
    end.send(completed("done", 13, 0)).unwrap();
    assert_eq!(next.answer(), Settlement::Value(Some(json!("done"))));
    assert_eq!((agents.counts().errors, agents.counts().stopped), (1, 0));
    agents.stop();
}

/// A result of white space alone counts as empty, as the reference trims a result's preview
/// before it tests it (chunk-dy1shxyf.js `Gt`; chunk-j66yfj5v.js `ge`).
#[test]
fn a_result_of_white_space_alone_counts_as_empty() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, None);
    let pending = call(&agents, "blank", None, None);
    let (.., end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    end.send(completed(" \n\t", 13, 0)).unwrap();
    assert_eq!(pending.answer(), Settlement::Value(Some(json!(" \n\t"))));
    assert_eq!(agents.counts().empty, 1);
    agents.stop();
}

/// A stallMs too long for a clock to hold sets no stall time: the call runs, and the script's
/// thread does not panic.
#[test]
fn a_stall_option_beyond_any_clock_sets_no_stall_time() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 1, None, Some(Duration::from_secs(9)));
    let pending = call(&agents, "long", Some(json!({"stallMs": 1e300})), None);
    let (_, _, stall, end, _) = workers.attempts.recv_timeout(WAIT).unwrap();
    assert_eq!(stall, None);
    end.send(completed("ok", 13, 0)).unwrap();
    assert_eq!(pending.answer(), Settlement::Value(Some(json!("ok"))));
    agents.stop();
}

/// When the script returns while an agent it did not wait for still runs, the run stops that
/// agent before its end is sent, not once the main conversation takes the end up (chunk-j66yfj5v.js
/// `O`: the task's abort as it settles), and a completed run counts it as failed (`G`).
#[test]
fn a_run_that_returns_stops_its_running_agents_before_its_end_is_sent() {
    let (start, workers) = workers();
    let agents = Agents::new(start, 2, None, None);
    let mut runs = super::super::Runs::default();
    let script = "export const meta = { name: 'loose', description: 'Leave one agent running' };\n\
                  agent('held');\n\
                  return await agent('quick');";
    let tool = super::super::super::tests::call(
        "toolu_wf44",
        "Workflow",
        &json!({ "script": script }).to_string(),
    );
    let runner: Arc<dyn crate::application::workflow::Runner + Send + Sync> =
        Arc::new(crate::adapters::output::workflow::QuickJs::default());
    let output = |task: &str| Ok(std::path::PathBuf::from(format!(r"D:\t\{task}.output")));
    let catalog = crate::application::workflow::lookup::Catalog::default();
    super::super::launch(
        &tool,
        runner,
        &mut runs,
        None,
        Some(agents),
        output,
        catalog,
    )
    .unwrap();
    let mut started = [
        workers.attempts.recv_timeout(WAIT).unwrap(),
        workers.attempts.recv_timeout(WAIT).unwrap(),
    ];
    started.sort_by_key(|attempt| attempt.0 != framed("held"));
    let [held, quick] = started;
    quick.3.send(completed("QUICK", 13, 1)).unwrap();
    let end = runs.ends.recv_timeout(WAIT).expect("the run ended");
    assert!(held.4.is_cancelled(), "the held agent was stopped");
    runs.sender.send(end).unwrap();
    let told = runs.next_end().expect("the end is told");
    assert!(told.completed);
    assert!(
        told.notice.contains(
            "<agent_count>2</agent_count><agents_done>1</agents_done><agents_error>1\
             </agents_error>"
        ),
        "{}",
        told.notice
    );
}

/// A script run by name where agents run finds its child workflows in the launch's catalog, as
/// one without agents does: the named child runs, and its agent() call is one of the run's
/// agents (workflow-names-print.json, c-child).
#[test]
fn a_script_run_by_name_with_agents_launches_a_named_child() {
    let start: Start = Arc::new(|_| Box::new(|| completed("CHILD-AGENT", 13, 0)));
    let agents = Agents::new(start, 1, None, None);
    let runner: Arc<dyn crate::application::workflow::Runner + Send + Sync> =
        Arc::new(crate::adapters::output::workflow::QuickJs::default());
    let definition = |name: &str, body: &str| Definition {
        source: Source::Project,
        name: name.to_owned(),
        description: format!("Marker {name}"),
        script: format!(
            "export const meta = {{ name: '{name}', description: 'Marker {name}' }};\n{body}"
        ),
        file: None,
    };
    let found = Found {
        user: Vec::new(),
        projects: vec![vec![
            definition("flow", "return { got: await workflow('child') };"),
            definition("child", "return await agent('Answer with the word ECHO.');"),
        ]],
    };
    let catalog = super::super::catalog(found, Vec::new(), runner.as_ref());
    let tool = super::super::super::tests::call("toolu_wf45", "Workflow", r#"{"name":"flow"}"#);
    let mut runs = super::super::Runs::default();
    let output = |task: &str| Ok(std::path::PathBuf::from(format!(r"D:\t\{task}.output")));
    super::super::launch(
        &tool,
        runner,
        &mut runs,
        None,
        Some(agents),
        output,
        catalog,
    )
    .unwrap();
    let end = runs.ends.recv_timeout(WAIT).expect("the run ended");
    runs.sender.send(end).unwrap();
    let told = runs.next_end().expect("the end is told");
    assert!(told.completed, "{}", told.notice);
    for fact in [
        r#"<result>{"got":"CHILD-AGENT"}</result>"#,
        "<agent_count>1</agent_count><agents_done>1</agents_done>",
    ] {
        assert!(told.notice.contains(fact), "{fact}: {}", told.notice);
    }
}

/// A named child's agent() call is one of the run's own, so its Model and effort are chosen as
/// the run's are (chunk-dy1shxyf.js: the child's `agent` calls the run's `agent` hook with the
/// call's options).
#[test]
fn a_named_childs_agents_choose_their_model_as_the_runs_own_do() {
    let (start, chosen) = choosing_start(Vec::new());
    let agents = choosing(start, Defaults::default());
    let runner: Arc<dyn crate::application::workflow::Runner + Send + Sync> =
        Arc::new(crate::adapters::output::workflow::QuickJs::default());
    let definition = |name: &str, body: &str| Definition {
        source: Source::Project,
        name: name.to_owned(),
        description: format!("Marker {name}"),
        script: format!(
            "export const meta = {{ name: '{name}', description: 'Marker {name}' }};\n{body}"
        ),
        file: None,
    };
    let found = Found {
        user: Vec::new(),
        projects: vec![vec![
            definition("flow", "return await workflow('child');"),
            definition(
                "child",
                "return await agent('task', { model: 'sonnet', effort: 'high' });",
            ),
        ]],
    };
    let catalog = super::super::catalog(found, Vec::new(), runner.as_ref());
    let tool = super::super::super::tests::call("toolu_wf48", "Workflow", r#"{"name":"flow"}"#);
    let mut runs = super::super::Runs::default();
    let output = |task: &str| Ok(std::path::PathBuf::from(format!(r"D:\t\{task}.output")));
    super::super::launch(
        &tool,
        runner,
        &mut runs,
        None,
        Some(agents),
        output,
        catalog,
    )
    .unwrap();
    let end = runs.ends.recv_timeout(WAIT).expect("the run ended");
    runs.sender.send(end).unwrap();
    let told = runs.next_end().expect("the end is told");
    assert!(told.completed, "{}", told.notice);
    assert_eq!(
        *lock(&chosen),
        [(Some("id-of-sonnet".to_owned()), Some("high".to_owned()))]
    );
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
    // The stalled attempt had made one tool call on a reply of 7 tokens.
    end.send(ended(End::Stalled, 7, 1)).unwrap();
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
    // The agent's count adds its attempts' (chunk-dy1shxyf.js: `gt+=A.tokens,at+=A.toolCalls`
    // before each retry).
    let counts = agents.counts();
    assert_eq!((counts.tokens, counts.tool_uses), (20, 1));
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
        end.send(ended(End::Stalled, 0, 0)).unwrap();
    }
    let Settlement::Error(message) = pending.answer() else {
        panic!("the call fails");
    };
    assert!(
        message.contains("6") && message.contains("700"),
        "{message}"
    );
    // The stop joins the call's thread: a seventh attempt would have been asked for already.
    agents.stop();
    assert!(workers.attempts.try_recv().is_err(), "no seventh attempt");
    assert_eq!(agents.counts().errors, 1);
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
        calls.iter().all(Pending::unanswered),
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
    agents.stop();
    assert!(workers.attempts.try_recv().is_err());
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
    // The attempt runs as long as the test holds its end.
    let (_, _, _, _end, cancel) = workers.attempts.recv_timeout(WAIT).unwrap();
    agents.stop();
    // The stop joined every attempt and dropped the waiting call: nothing comes after it.
    assert!(cancel.is_cancelled(), "the running attempt was stopped");
    assert!(running.unanswered() && waiting.unanswered());
    assert!(
        workers.attempts.try_recv().is_err(),
        "the waiting call never starts"
    );
    let late = call(&agents, "late", None, None);
    assert!(late.unanswered());
    assert!(workers.attempts.try_recv().is_err());
    assert_eq!(agents.counts().stopped, 1);
}

/// The workflow model variable gives no Model when empty or inherit, and under FORCE only when a
/// managed setting holds the same value. The managed cases are not recorded: source only
/// (chunk-fm7v07zc.js `vAt`).
#[test]
fn the_workflow_model_applies_unless_empty_or_inherit_and_under_force_only_when_managed() {
    for unset in [None, Some(""), Some("  "), Some("inherit"), Some("Inherit")] {
        assert_eq!(override_model(unset, false, None), None, "{unset:?}");
    }
    let probe = Some("probe".to_owned());
    assert_eq!(override_model(Some(" probe "), false, None), probe);
    assert_eq!(override_model(Some("probe"), true, None), None);
    assert_eq!(override_model(Some("probe"), true, Some("other")), None);
    assert_eq!(override_model(Some("probe"), true, Some(" probe ")), probe);
    assert_eq!(override_model(Some("inherit"), true, Some("inherit")), None);
}

/// The Model and effort each attempt was started with.
type Chosen = Arc<Mutex<Vec<(Option<String>, Option<String>)>>>;

/// A start that keeps each attempt's Model and effort and ends the attempts as `ends` says, in
/// order, and then with a text.
fn choosing_start(ends: Vec<End>) -> (Start, Chosen) {
    let chosen = Chosen::default();
    let kept = chosen.clone();
    let ends = Mutex::new(ends.into_iter());
    let start: Start = Arc::new(move |attempt: Attempt| {
        lock(&kept).push((attempt.model.map(|model| model.id), attempt.effort));
        let end = lock(&ends)
            .next()
            .unwrap_or_else(|| End::Completed("ok".into()));
        Box::new(move || ended(end, 0, 0))
    });
    (start, chosen)
}

/// A resolver that knows `sonnet` and `probe` and refuses every other name.
fn resolver() -> Models {
    Arc::new(|name| match name {
        "sonnet" => Ok("id-of-sonnet".to_owned().into()),
        "probe" => Ok("probe".to_owned().into()),
        other => Err(format!("No provider offers the model {other}")),
    })
}

/// A run that chooses from `defaults`, on attempts `start` starts.
fn choosing(start: Start, defaults: Defaults) -> Agents {
    Agents::new(start, 1, None, None).choosing(Choice {
        defaults,
        models: Some(resolver()),
        ignored: None,
    })
}

/// One agent of a run that chooses from `defaults`, called with `options`: what its attempt was
/// started with.
fn attempt_of(defaults: Defaults, options: Value) -> (Option<String>, Option<String>) {
    let (start, chosen) = choosing_start(Vec::new());
    let agents = choosing(start, defaults);
    let pending = call(&agents, "task", Some(options), None);
    assert_eq!(pending.answer(), Settlement::Value(Some(json!("ok"))));
    agents.stop();
    let chosen = lock(&chosen).clone();
    assert_eq!(chosen.len(), 1);
    chosen[0].clone()
}

/// The call's model goes through the resolver; its effort names a level in any case, `med` for
/// medium; an integer asks for no effort; anything else leaves RYUZI_SUBAGENT_EFFORT, else the
/// level in force (workflow-model-print.json, base and sub-effort).
#[test]
fn a_call_chooses_its_attempts_model_and_effort() {
    let none = Defaults::default;
    let effort = |value: Value| attempt_of(none(), json!({ "effort": value })).1;
    let named = |level: &str| Some(level.to_owned());
    assert_eq!(
        attempt_of(none(), json!({"model": "sonnet", "effort": "HIGH"})),
        (named("id-of-sonnet"), named("high"))
    );
    assert_eq!(effort(json!("med")), named("medium"));
    assert_eq!(effort(json!(3)), named(NO_EFFORT));
    assert_eq!(effort(json!("3")), named(NO_EFFORT));
    for value in [
        json!("bogus"),
        json!("ultra"),
        json!(2.5),
        json!({}),
        json!(""),
    ] {
        assert_eq!(effort(value.clone()), None, "{value}");
    }
    let low = Defaults {
        effort: Some("LOW".into()),
        ..none()
    };
    assert_eq!(
        attempt_of(low.clone(), json!({"effort": "bogus"})).1,
        named("low")
    );
    assert_eq!(attempt_of(low, json!({"effort": "max"})).1, named("max"));
    for value in [json!(""), json!(null), json!(false), json!(0)] {
        assert_eq!(attempt_of(none(), json!({ "model": value })).0, None);
    }
}

/// A Model the resolver refuses fails the call with that refusal (ADR 0036): no attempt starts,
/// and the call counts as a failed agent, as one whose model is no name does.
#[test]
fn a_model_that_cannot_be_sent_fails_the_call_without_an_attempt() {
    let unknown = "No provider offers the model nosuch";
    for (options, workflow, expected) in [
        (json!({"model": "nosuch"}), None, unknown),
        (json!({}), Some("nosuch"), unknown),
        (json!({"model": 5}), None, "model"),
    ] {
        let (start, chosen) = choosing_start(Vec::new());
        let defaults = Defaults {
            workflow: workflow.map(str::to_owned),
            ..Defaults::default()
        };
        let agents = choosing(start, defaults);
        let pending = call(&agents, "task", Some(options), None);
        let Settlement::Error(message) = pending.answer() else {
            panic!("the call did not throw");
        };
        assert!(message.contains(expected), "{message}");
        let counts = agents.counts();
        assert_eq!((counts.agents, counts.done, counts.errors), (1, 0, 1));
        assert_eq!(agents.rows()[0].state, State::Failed);
        assert!(lock(&chosen).is_empty(), "no attempt started");
        agents.stop();
    }
}

/// A stalled agent starts again on the Model and effort its call chose.
#[test]
fn a_retried_agent_keeps_its_model_and_effort() {
    let (start, chosen) = choosing_start(vec![End::Stalled]);
    let agents = choosing(start, Defaults::default());
    let options = json!({"model": "probe", "effort": "low"});
    let pending = call(&agents, "task", Some(options), None);
    assert_eq!(pending.answer(), Settlement::Value(Some(json!("ok"))));
    let one = (Some("probe".to_owned()), Some("low".to_owned()));
    assert_eq!(*lock(&chosen), [one.clone(), one]);
    agents.stop();
}

// A call with `schema` (ticket 51; fixtures/background/workflow-schema-print.json).

/// A start whose attempts call StructuredOutput with `inputs`, in their order, until the calls
/// ran out or the tool takes no more, and then end as `end`. It keeps, for each attempt that
/// started, whether it was offered the tool.
fn calling(inputs: Vec<Value>, end: End) -> (Start, Arc<Mutex<Vec<bool>>>) {
    let offered = Arc::new(Mutex::new(Vec::new()));
    let seen = offered.clone();
    let start: Start = Arc::new(move |attempt: Attempt| {
        lock(&seen).push(attempt.structured.is_some());
        if let Some(tool) = &attempt.structured {
            let turn = tool.begin();
            for input in &inputs {
                if matches!(turn.outcome(), Some(Outcome::Exhausted { .. })) {
                    break;
                }
                tool.run(&ToolUse {
                    id: "toolu_so".into(),
                    name: "StructuredOutput".into(),
                    input: input.as_object().unwrap().clone(),
                });
            }
        }
        let spawned = ended(end.clone(), 13, 0);
        Box::new(move || spawned)
    });
    (start, offered)
}

fn schema() -> Value {
    json!({"schema": {
        "type": "object",
        "properties": {"count": {"type": "integer"}, "list": {"type": "array"}},
    }})
}

fn done() -> End {
    End::Completed(String::new())
}

fn thrown(settlement: Settlement) -> String {
    match settlement {
        Settlement::Error(message) => message,
        other => panic!("{other:?}"),
    }
}

/// What the run counts: agents, done, errors and empty results.
fn counted(agents: &Agents) -> (usize, usize, usize, usize) {
    let counts = agents.counts();
    (counts.agents, counts.done, counts.errors, counts.empty)
}

#[test]
fn a_schema_call_answers_with_the_last_accepted_input() {
    let inputs = vec![
        json!({"count": "one"}),
        json!({"count": 1}),
        json!({"count": "2"}),
    ];
    let (start, offered) = calling(inputs, done());
    let agents = Agents::new(start, 1, None, None);
    let pending = call(&agents, "Count.", Some(schema()), None);
    // A numeral string is the number its member asks for.
    assert_eq!(
        pending.answer(),
        Settlement::Value(Some(json!({"count": 2})))
    );
    assert_eq!(*lock(&offered), [true]);
    agents.stop();
    assert_eq!(counted(&agents), (1, 1, 0, 0));
}

#[test]
fn an_accepted_input_of_one_empty_list_counts_as_an_empty_result() {
    let (start, _) = calling(vec![json!({"list": []})], done());
    let agents = Agents::new(start, 1, None, None);
    let pending = call(&agents, "List.", Some(schema()), None);
    assert_eq!(
        pending.answer(),
        Settlement::Value(Some(json!({"list": []})))
    );
    agents.stop();
    assert_eq!(counted(&agents), (1, 1, 0, 1));
}

#[test]
fn a_schema_call_without_an_accepted_input_throws_and_counts_as_done_and_empty() {
    let (start, _) = calling(Vec::new(), End::Completed("PLAIN".into()));
    let agents = Agents::new(start, 1, None, None);
    let message = thrown(call(&agents, "Count.", Some(schema()), None).answer());
    for fact in [
        "agent({schema})",
        "without calling StructuredOutput",
        "reminder",
    ] {
        assert!(message.contains(fact), "{fact}: {message}");
    }
    agents.stop();
    assert_eq!(counted(&agents), (1, 1, 0, 1));
}

#[test]
fn a_schema_call_whose_calls_all_failed_throws_the_retry_cap_and_counts_as_an_error() {
    let (start, _) = calling(vec![json!({"count": "x"}); 7], done());
    let agents = Agents::new(start, 1, None, None);
    let message = thrown(call(&agents, "Count.", Some(schema()), None).answer());
    for fact in [
        "agent({schema})",
        "retry cap (5)",
        "5 failed calls",
        "Output does not match required schema: /count: must be integer",
    ] {
        assert!(message.contains(fact), "{fact}: {message}");
    }
    agents.stop();
    assert_eq!(counted(&agents), (1, 0, 1, 0));
}

/// The last failure a thrown error repeats is cut at 600 UTF-16 code units
/// (workflow-schema-print.json, wide-error).
#[test]
fn a_long_last_failure_is_cut_in_the_thrown_error() {
    let long = json!({"schema": {"type": "object", "additionalProperties": false}});
    let extra: serde_json::Map<String, Value> =
        (0..40).map(|n| (format!("extra-{n}"), json!(1))).collect();
    let (start, _) = calling(vec![Value::Object(extra); 5], done());
    let agents = Agents::new(start, 1, None, None);
    let message = thrown(call(&agents, "Pick.", Some(long), None).answer());
    let (_, last) = message.split_once("The last error: ").unwrap();
    assert!(last.starts_with("Output does not match required schema: root: must NOT have"));
    assert_eq!(last.chars().count(), 601, "{last}");
    assert!(last.ends_with("\u{2026}"), "{last}");
    agents.stop();
}

/// An agent that stalled on every attempt after calls that failed its schema throws with the
/// number of those calls on the last attempt (workflow-schema-print.json, stalled).
#[test]
fn a_stalled_schema_agent_names_its_failed_calls() {
    let wrong = json!({"count": "x"});
    for (inputs, failed) in [
        (
            vec![wrong.clone()],
            Some("1 failed StructuredOutput call on the last one"),
        ),
        (vec![wrong; 2], Some("2 failed StructuredOutput calls on")),
        (Vec::new(), None),
    ] {
        let (start, offered) = calling(inputs, End::Stalled);
        let agents = Agents::new(start, 1, None, Some(Duration::from_millis(50)));
        let message = thrown(call(&agents, "Count.", Some(schema()), None).answer());
        assert!(message.contains("stalled on all 6 attempts"), "{message}");
        match failed {
            Some(failed) => assert!(message.contains(failed), "{message}"),
            None => assert!(!message.contains("StructuredOutput"), "{message}"),
        }
        assert_eq!(lock(&offered).len(), 6);
        agents.stop();
    }
}

/// A failed agent gives its call null, with a schema too (chunk-dy1shxyf.js,
/// `if(A.apiError){...return null}`).
#[test]
fn a_failed_schema_agent_answers_null() {
    let (start, _) = calling(Vec::new(), End::Failed("the Provider refused".into()));
    let agents = Agents::new(start, 1, None, None);
    let pending = call(&agents, "Count.", Some(schema()), None);
    assert_eq!(pending.answer(), Settlement::Value(Some(Value::Null)));
    agents.stop();
    assert_eq!(counted(&agents), (1, 0, 1, 0));
}

#[test]
fn a_refused_schema_starts_no_attempt_and_counts_as_an_agent_and_an_error() {
    for (refused, fact) in [
        (json!("text"), "is not a valid JSON Schema"),
        (json!({"type": "string"}), "unusable JSON Schema"),
    ] {
        let (start, offered) = calling(Vec::new(), done());
        let agents = Agents::new(start, 1, None, None);
        let options = json!({ "schema": refused });
        let message = thrown(call(&agents, "Count.", Some(options), None).answer());
        assert!(message.contains("agent({schema})"), "{message}");
        assert!(message.contains(fact), "{message}");
        assert!(lock(&offered).is_empty());
        agents.stop();
        assert_eq!(counted(&agents), (1, 0, 1, 0));
    }
}

/// A schema that is false in a script's eyes is none: the text path.
#[test]
fn a_false_null_zero_or_empty_schema_is_none() {
    for none in [json!(null), json!(false), json!(0), json!("")] {
        let (start, offered) = calling(Vec::new(), End::Completed("plain".into()));
        let agents = Agents::new(start, 1, None, None);
        let options = json!({ "schema": none });
        let pending = call(&agents, "Say.", Some(options), None);
        assert_eq!(pending.answer(), Settlement::Value(Some(json!("plain"))));
        assert_eq!(*lock(&offered), [false]);
        agents.stop();
    }
}
