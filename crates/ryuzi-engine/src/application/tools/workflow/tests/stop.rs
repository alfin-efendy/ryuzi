//! TaskStop on a workflow run (F12 R66; ticket 59), on controlled workers that do not look at
//! their handles: a worker stays held through the cancellation until the test ends it. Read from
//! the reference's source and not measured (chunk-g4xd0wj3.js `Z$o`; chunk-j66yfj5v.js `g$r`;
//! chunk-s8tbmrxs.js `lNn`).

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::super::super::agent::{Scope, Template};
use super::super::super::tests::{call, places, reply, run_turn, Memory};
use super::super::super::{bash, Actions, Cancel, Content, Grant, Message, Policy};
use super::super::agents::{Attempt, End, Isolate, Spawned, Spawner, Start, Waiting};
use super::super::State;
use super::{workflow, WATCHDOG};
use crate::application::workflow::lookup::Catalog;
use crate::domain::turn::Usage;

/// One attempt a run asked for, held until the test ends it.
struct Held {
    prompt: String,
    cancel: Cancel,
    end: Sender<End>,
}

impl Held {
    fn task(&self) -> &str {
        self.prompt.rsplit_once("\n  ").expect("a framed task").1
    }
}

/// What starts a run's agents so that each attempt is held: its cancellation does not end it.
fn held_workers() -> (Spawner, Receiver<Held>) {
    let (asked, attempts) = mpsc::channel();
    let asked = Mutex::new(asked);
    let start: Start = Arc::new(move |attempt: Attempt| -> Waiting {
        let (end, ended) = mpsc::channel();
        let held = Held {
            prompt: attempt.prompt,
            cancel: attempt.cancel,
            end,
        };
        let asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = asked.send(held);
        Box::new(move || Spawned {
            id: "a1".into(),
            tools: Vec::new(),
            usage: Usage::default(),
            tokens: 0,
            tool_uses: 0,
            end: ended.recv_timeout(WATCHDOG).unwrap_or(End::Stopped),
            denials: Vec::new(),
            retyped: None,
        })
    });
    let spawner = move |_: Template| {
        let isolate: Isolate = Arc::new(|_, _| Err("no worktrees here".into()));
        (start.clone(), isolate)
    };
    (Arc::new(spawner), attempts)
}

/// The next `n` attempts, in the order of their tasks.
fn attempts<const N: usize>(asked: &Receiver<Held>) -> [Held; N] {
    let mut held: Vec<Held> = (0..N)
        .map(|_| asked.recv_timeout(WATCHDOG).expect("an attempt"))
        .collect();
    held.sort_by(|a, b| a.task().cmp(b.task()));
    held.try_into().ok().unwrap()
}

/// Launches the workflow `name` with the body `body`: its Task ID.
fn launched(actions: &mut Actions<&mut Memory>, name: &str, body: &str) -> String {
    let script = format!("export const meta = {{name:'a', description:'{name}'}};\n{body}");
    let call = workflow(json!({ "script": script }));
    // A launch takes the catalog its permission check found (ticket 45); an inline script
    // needs none of it.
    actions.reviewed = Some((call.id.clone(), Catalog::default().into()));
    let (result, _) = actions.run_workflow(&call, Grant::Mode);
    assert!(
        result.content.contains("runs in the background"),
        "{}",
        result.content
    );
    actions.workflow_runs().last().unwrap().task.clone()
}

/// Runs a Turn that calls TaskStop on `id`: the call's result.
fn stop(actions: &mut Actions<&mut Memory>, id: &str) -> String {
    let stop = call(
        "toolu_stop",
        "TaskStop",
        &json!({ "task_id": id }).to_string(),
    );
    let mut replies = vec![
        reply(vec![Content::Text("Done".into())], "end_turn"),
        reply(vec![Content::ToolUse(stop)], "tool_use"),
    ];
    let turn = run_turn(
        actions,
        &[Message::User("Stop it.".into())],
        &mut |_| Ok(replies.pop().unwrap()),
        &mut |_, _| panic!("nothing is asked"),
        &mut |_| {},
        &Cancel::default(),
        &mut |_| Ok(()),
    )
    .unwrap();
    let results = turn.messages.iter().filter_map(|message| match message {
        Message::UserBlocks(blocks) => Some(blocks),
        _ => None,
    });
    let result = results.flatten().find_map(|block| match block {
        Content::ToolResult(result) => Some(result.content.clone()),
        _ => None,
    });
    result.expect("the call's result")
}

fn stopped(id: &str, description: &str) -> Value {
    json!({
        "message": format!("Successfully stopped task: {id} ({description})"),
        "task_id": id,
        "task_type": "local_workflow",
        "command": description,
    })
}

fn refused(id: &str) -> String {
    format!("<tool_use_error>No task found with ID: {id}</tool_use_error>")
}

/// Waits until `done`.
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WATCHDOG;
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        thread::yield_now();
    }
}

/// TaskStop takes the Task ID the launch gave and answers with it and the type local_workflow in
/// the result every stop has (`Z$o`); the run is stopped and tells no end, and a second stop of
/// it is refused as one of any ended task (R29).
#[test]
fn task_stop_stops_a_held_run_and_answers_with_its_id_and_type() {
    let mut memory = Memory::default();
    memory.workflows = true;
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    let (spawner, asked) = held_workers();
    actions.start_workflow_agents_with(spawner, 1);
    let id = launched(&mut actions, "Held run", "return await agent('held');");
    let [held] = attempts(&asked);

    let result = stop(&mut actions, &id);
    assert_eq!(result, stopped(&id, "Held run").to_string());
    assert_eq!(actions.workflow_runs()[0].state, State::Stopped);
    assert!(!actions.running() && !actions.awaits_workflow());
    assert_eq!(stop(&mut actions, &id), refused(&id));

    held.end.send(End::Completed("LATE".into())).unwrap();
    until("the run's exit", || actions.workflow_runs()[0].exited());
    assert!(actions.notification().is_none(), "no success notice");
    assert_eq!(actions.workflow_runs()[0].state, State::Stopped);
}

/// A stop cancels the running agents through their handles and lets no pending call and no retry
/// start. The run has not exited while a worker is still held, and has once all of them ended;
/// what they end with afterwards is no second outcome. A different run goes on (`lNn`, which
/// waits for the script's chain and for every agent's controller).
#[test]
fn a_stopped_runs_exit_waits_for_its_held_workers_and_takes_no_late_outcome() {
    let mut memory = Memory::default();
    memory.workflows = true;
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    let (spawner, asked) = held_workers();
    actions.start_workflow_agents_with(spawner, 2);
    let body = "await parallel([() => agent('first'), () => agent('second'), \
                () => agent('third')]);\nreturn 'NEVER';";
    let id = launched(&mut actions, "Held run", body);
    let [first, second] = attempts(&asked);
    assert_eq!((first.task(), second.task()), ("first", "second"));
    until("the third call waits", || {
        actions.workflow_runs()[0].counts().agents == 3
    });
    let other = launched(&mut actions, "Other run", "return await agent('other');");
    let [kept] = attempts(&asked);

    assert_eq!(
        stop(&mut actions, &id),
        stopped(&id, "Held run").to_string()
    );
    assert!(first.cancel.is_cancelled() && second.cancel.is_cancelled());
    assert!(!kept.cancel.is_cancelled(), "the other run's agent");
    assert!(
        !actions.workflow_runs()[0].exited(),
        "both workers are held"
    );

    // A late answer, and a stall that a running workflow would retry.
    first.end.send(End::Completed("LATE".into())).unwrap();
    assert!(!actions.workflow_runs()[0].exited(), "one worker is held");
    second.end.send(End::Stalled).unwrap();
    until("the run's exit", || actions.workflow_runs()[0].exited());
    assert!(asked.try_recv().is_err(), "no pending call and no retry");
    let counts = actions.workflow_runs()[0].counts();
    assert_eq!((counts.done, counts.errors, counts.stopped), (0, 0, 2));
    assert!(actions.notification().is_none(), "no second outcome");

    assert_eq!(actions.workflow_runs()[1].state, State::Running);
    kept.end.send(End::Completed("KEPT".into())).unwrap();
    let mut told = None;
    until("the other run's end", || {
        told = actions.notification();
        told.is_some()
    });
    let told = told.unwrap();
    assert_eq!(told.ended.task.id, other);
    assert!(
        told.notice.contains(r#"<result>"KEPT"</result>"#),
        "{}",
        told.notice
    );
    assert_eq!(actions.workflow_runs()[1].state, State::Completed);
    assert!(actions.workflow_runs()[1].exited());
}

/// The stop of a run's row in the shell holds no Actions, which a Turn may hold, and is the stop
/// TaskStop makes: the agents are cancelled, the run is stopped and tells no end, and TaskStop
/// finds it no more. It leaves the row and the notice of the next prompt, with the recorded
/// status and summary (workflow-shell-120x40.json, t-stop: requests); the notice's other words
/// are Ryuzi's own. Facts: the user stopped a workflow, the notice is no user input, and the run
/// gives no result.
#[test]
fn a_stop_from_the_runs_row_is_task_stops_and_leaves_a_notice() {
    let mut memory = Memory::default();
    memory.workflows = true;
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    let (spawner, asked) = held_workers();
    actions.start_workflow_agents_with(spawner, 1);
    let id = launched(&mut actions, "Held <run>", "return await agent('held');");
    let watch = actions.launched_workflows().lock().unwrap()[0].clone();
    let [held] = attempts(&asked);

    let stopped = watch.stop_by_person().expect("a running run");
    assert_eq!(stopped.row, "Task \"Held <run>\" was stopped by the user");
    for fact in [
        &*format!("<task-id>{id}</task-id>"),
        "<tool-use-id>toolu_wf43</tool-use-id>",
        "<status>killed</status>",
        "<summary>Task \"Held &lt;run&gt;\" was stopped by the user</summary>",
        "The user stopped",
        "workflow",
        "not user input",
        "no result",
    ] {
        assert!(stopped.note.contains(fact), "{fact}: {}", stopped.note);
    }
    assert!(held.cancel.is_cancelled());
    assert_eq!(watch.state(), State::Stopped);
    assert!(watch.stop_by_person().is_none(), "stopped once");
    // Time for the script's thread to end the script: it then waits for the agent.
    thread::sleep(Duration::from_millis(200));
    assert!(!watch.exited(), "its agent still ends");
    assert!(watch.stop_again(), "signalled again while its agent ends");
    assert!(!actions.running() && !actions.awaits_workflow());
    assert_eq!(stop(&mut actions, &id), refused(&id));

    held.end.send(End::Completed("LATE".into())).unwrap();
    until("the run's exit", || actions.workflow_runs()[0].exited());
    assert!(watch.exited());
    assert!(!watch.stop_again(), "nothing is left to signal");
    assert!(actions.notification().is_none(), "no notice of its end");
    assert_eq!(actions.workflow_runs()[0].state, State::Stopped);
}

/// A run whose script has returned is decided, though an agent it did not wait for is still
/// ending: TaskStop finds no task to stop, as for any ended one (R29), and the run's completion
/// is still told.
#[test]
fn task_stop_refuses_a_run_whose_script_returned_and_its_completion_is_told() {
    let mut memory = Memory::default();
    memory.workflows = true;
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    let (spawner, asked) = held_workers();
    actions.start_workflow_agents_with(spawner, 2);
    // The script returns once its second agent answered, when both are held.
    let body = "agent('loose');\nreturn await agent('quick');";
    let id = launched(&mut actions, "Loose run", body);
    let [loose, quick] = attempts(&asked);
    quick.end.send(End::Completed("DONE".into())).unwrap();
    // The run's end cancels the agent it left.
    until("the script's return", || loose.cancel.is_cancelled());

    assert_eq!(stop(&mut actions, &id), refused(&id));
    assert!(!actions.workflow_runs()[0].exited(), "the worker is held");
    loose.end.send(End::Stopped).unwrap();
    let mut told = None;
    until("the run's end", || {
        told = actions.notification();
        told.is_some()
    });
    assert!(told.unwrap().notice.contains(r#"<result>"DONE"</result>"#));
}

/// A sub-agent that runs in the foreground runs on the main conversation's Actions, yet its
/// TaskStop reaches no run of the main conversation, as it reaches none of its commands: the run
/// goes on and completes (`Z$o` lets only a task's owner stop it, `_in`).
#[test]
fn a_sub_agents_task_stop_does_not_reach_the_main_conversations_run() {
    let mut memory = Memory::default();
    memory.workflows = true;
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    let (spawner, asked) = held_workers();
    actions.start_workflow_agents_with(spawner, 1);
    let id = launched(&mut actions, "Held run", "return await agent('held');");
    let [held] = attempts(&asked);

    actions.judged().agents = Scope::Child(vec!["TaskStop"]);
    assert_eq!(stop(&mut actions, &id), refused(&id));
    actions.judged().agents = Scope::Disabled;
    assert!(!held.cancel.is_cancelled());
    assert_eq!(actions.workflow_runs()[0].state, State::Running);

    held.end.send(End::Completed("DONE".into())).unwrap();
    until("the run's end", || actions.notification().is_some());
    assert_eq!(actions.workflow_runs()[0].state, State::Completed);
}

/// What TaskStop's description tells the Model, in Ryuzi's own words, for the facts of the
/// reference's (chunk-8nkxfv5j.js, `dMd`): it stops a running background task of any kind, a
/// workflow's among them, by its ID.
#[test]
fn task_stops_description_covers_every_background_task() {
    for fact in [
        "background task",
        "command",
        "sub-agent",
        "workflow",
        "task ID",
    ] {
        assert!(bash::STOP.description.contains(fact), "{fact}");
    }
    assert!(!bash::STOP.schema.contains("Bash"), "{}", bash::STOP.schema);
}
