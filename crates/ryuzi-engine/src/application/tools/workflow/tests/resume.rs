//! Resume on controlled workers over the machine's file system (F12 R66; ticket 54): what the
//! print-mode replay of fixtures/background/workflow-resume-print.json cannot reach. Its agents'
//! IDs are random, and the replay key of a call after one that ran again holds such an ID: here
//! each agent takes the recorded ID, so the journal's keys are the recorded ones. A run that was
//! stopped and has not exited, or ended without its end taken up, is a state no mock reply can
//! hold (read from the source, chunk-8d7sd4x9.js `X`; not measured).

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Instant;

use serde_json::{json, Value};

use super::super::super::agent::Template;
use super::super::super::tests::call;
use super::super::super::{Actions, Cancel, Check, Notification};
use super::super::agents::{Attempt, Began, End, Isolate, Spawned, Spawner, Start, Waiting, NAME};
use super::super::records::{self, conversation, Keeping};
use super::super::{is_resume_prompt, new_run, validation, Catalog, Globals, Offline};
use super::super::{Origin, Runs, State, Wall};
use super::{end_of, runner, WATCHDOG};
use crate::adapters::output::profile::tests::Scratch;
use crate::adapters::output::tools::Local;
use crate::adapters::output::workflow::records::Disk;
use crate::application::chat::CredentialMask;
use crate::domain::model::ModelRef;
use crate::domain::permission::{Places, Policy, Rule, Source};
use crate::domain::session::Entrypoint;
use crate::domain::turn::Usage;

mod restart;

const MODEL: &str = "claude-opus-5-5";

fn recorded(name: &str) -> Value {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/workflow-resume-print.json"
    ))
    .unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// A Session in `scratch` whose Workflow calls run without a question, whose runs keep their
/// records on disk and whose agents `spawner` starts.
struct Session {
    scratch: Scratch,
    actions: Actions<Local>,
}

impl Session {
    fn new(name: &str, spawner: Spawner) -> Session {
        let scratch = Scratch::new(name);
        fs::create_dir_all(scratch.0.join("ws")).unwrap();
        let places = Places {
            working: vec![plain(scratch.0.join("ws"))],
            home: None,
        };
        let mut policy = Policy::default();
        let whole = Rule {
            tool: "Workflow".into(),
            content: None,
        };
        policy.allow(whole, Source::Session);
        let mut actions = Actions::new(policy, places, Local::new(|_| None, false))
            .for_client(Default::default(), Entrypoint::Print);
        let results = plain(scratch.0.clone()).join("project").join("sid");
        actions.set_session("sid", results.join("tool-results"));
        actions.start_workflow_agents_with(spawner, 16);
        actions.keep_workflow_records(Keeping {
            records: Arc::new(Disk),
            mask: CredentialMask::default(),
            model: Arc::new(|| Some(MODEL.into())),
        });
        Session { scratch, actions }
    }

    fn folder(&self) -> PathBuf {
        plain(self.scratch.0.clone()).join("project").join("sid")
    }

    /// Makes the Workflow call of `input`: its result, and whether it launched.
    fn workflow(&mut self, input: &Value) -> (String, bool) {
        let call = call("toolu_wf54", "Workflow", &input.to_string());
        let (result, launched) = match self.actions.check(&call) {
            Check::Run(grant) => {
                let (result, _) = self.actions.run_workflow(&call, grant);
                let launched = result.content.contains("runs in the background");
                (result, launched)
            }
            Check::Refuse(result, _) => (result, false),
            other => panic!("{other:?}"),
        };
        (result.content, launched)
    }

    /// The next notification.
    fn told(&mut self) -> Notification {
        let mut told = None;
        until("a run's end", || {
            told = self.actions.notification();
            told.is_some()
        });
        told.unwrap()
    }

    fn id(&self) -> String {
        self.actions.workflow_runs().last().unwrap().id.clone()
    }

    fn lines(&self) -> Vec<Value> {
        let file = (self.folder().join("subagents").join("workflows"))
            .join(self.id())
            .join("journal.jsonl");
        (fs::read_to_string(file).unwrap().lines())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn snapshot(&self) -> Value {
        let file = self.folder().join("workflows");
        let file = file.join(format!("{}.json", self.id()));
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }
}

/// `path` without the verbatim prefix a canonical path carries on Windows.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\")
        .map_or_else(|| path.clone(), PathBuf::from)
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WATCHDOG;
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        thread::yield_now();
    }
}

fn spawned(id: String, end: End, tokens: u64) -> Spawned {
    Spawned {
        id,
        tools: Vec::new(),
        usage: Usage::default(),
        tokens,
        tool_uses: 0,
        end,
        denials: Vec::new(),
        retyped: None,
    }
}

/// The agent `id` of the default type, on the Turn's Model.
fn began(id: &str) -> Began<'_> {
    Began {
        id,
        kind: NAME,
        built_in: true,
        sent: Box::leak(Box::new(ModelRef {
            provider: "anthropic".into(),
            id: MODEL.into(),
        })),
        model: MODEL,
        turn: MODEL,
        effort: None,
    }
}

/// Agents that answer as the recorded journal says: each attempt of a task takes the ID, and the
/// result or the failure, of the recording's next agent of that label. The tasks asked for.
fn as_recorded(journal: &[Value]) -> (Spawner, Arc<Mutex<Vec<String>>>) {
    let mut answers: HashMap<String, VecDeque<(String, End)>> = HashMap::new();
    for entry in journal.iter().filter(|entry| entry["type"] == "started") {
        let id = entry["agentId"].as_str().unwrap();
        let result = (journal.iter())
            .find(|e| e["type"] == "result" && e["agentId"] == id)
            .map(|e| End::Completed(e["result"].as_str().unwrap().to_owned()));
        let label = entry["label"].as_str().unwrap().to_owned();
        let end = result.unwrap_or_else(|| End::Failed("refused".into()));
        answers
            .entry(label)
            .or_default()
            .push_back((id.to_owned(), end));
    }
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let (answers, told) = (Mutex::new(answers), asked.clone());
    let start: Start = Arc::new(move |attempt: Attempt| -> Waiting {
        let task = attempt.prompt.rsplit_once("\n  ").expect("a framed task").1;
        told.lock().unwrap().push(task.to_owned());
        let mut answers = answers.lock().unwrap_or_else(PoisonError::into_inner);
        let next = answers.get_mut(task).and_then(VecDeque::pop_front);
        let (id, end) = next.unwrap_or_else(|| panic!("no recorded agent left for {task}"));
        let _ = (attempt.begin)(began(&id));
        let tokens = if matches!(end, End::Completed(_)) {
            13
        } else {
            0
        };
        Box::new(move || spawned(id, end, tokens))
    });
    (spawner(start), asked)
}

fn spawner(start: Start) -> Spawner {
    Arc::new(move |_: Template| {
        let isolate: Isolate = Arc::new(|_, _| Err("no worktrees here".into()));
        (start.clone(), isolate)
    })
}

/// The recorded case `name`, call by call, on the recorded agents: each call asks the recorded
/// tasks and ends with the recorded result and counts, and the run's journal, log and progress
/// are the recorded ones, keys and agent IDs included.
fn replayed(name: &str) {
    let case = recorded(name);
    let journal = case["expect"]["journal"].as_array().unwrap();
    let (spawner, asked) = as_recorded(journal);
    let mut session = Session::new(&format!("resume-{name}"), spawner);
    let calls = case["expect"]["calls"].as_array().unwrap();
    let queued = (case["queue"].as_array().unwrap().iter())
        .filter_map(|entry| entry.get("toolUse"))
        .filter(|call| call["name"] == "Workflow");
    for (queued, expected) in queued.zip(calls) {
        let mut input = queued["input"].clone();
        let mode = input["description"].as_str().map(str::to_owned);
        if mode.is_some() {
            input["resumeFromRunId"] = json!(session.id());
        }
        if mode.as_deref() == Some("resume-path") {
            let run = &session.actions.workflow_runs()[0];
            let saved = run.script_file.clone().unwrap();
            let text = fs::read_to_string(&saved).unwrap();
            fs::write(&saved, text.replace("'THREE'", "'THREE-EDITED'")).unwrap();
            input.as_object_mut().unwrap().remove("script");
            input["scriptPath"] = json!(saved);
        }
        asked.lock().unwrap().clear();
        let (result, launched) = session.workflow(&input);
        assert!(launched, "{result}");
        let notice = session.told().notice;
        let mut tasks = asked.lock().unwrap().clone();
        let mut recorded: Vec<String> = (expected["agentTasks"].as_array().unwrap().iter())
            .map(|task| task.as_str().unwrap().to_owned())
            .collect();
        // A failed agent's request was retried by the recording's client, not by a call.
        recorded.dedup();
        tasks.sort();
        recorded.sort();
        assert_eq!(tasks, recorded, "{}", expected["id"]);
        let told = &expected["notification"];
        let tag = |text: &str, tag: &str| {
            let (_, rest) = text.split_once(&format!("<{tag}>"))?;
            Some(rest.split_once(&format!("</{tag}>"))?.0.to_owned())
        };
        assert_eq!(tag(&notice, "result").as_deref(), told["result"].as_str());
        let usage = told["usage"].as_str().unwrap();
        for count in [
            "agent_count",
            "agents_done",
            "agents_error",
            "subagent_tokens",
        ] {
            assert_eq!(tag(&notice, count), tag(usage, count), "{count}: {notice}");
        }
        assert_eq!(session.actions.workflow_runs().len(), 1, "one entry");
    }
    let sorted = |lines: &[Value]| {
        let mut lines: Vec<String> = (lines.iter())
            .map(|line| {
                let mut line = line.clone();
                line.as_object_mut().unwrap().shift_remove("sessionId");
                line.to_string()
            })
            .collect();
        lines.sort();
        lines
    };
    assert_eq!(sorted(&session.lines()), sorted(journal));
    let snapshot = session.snapshot();
    let expected = &case["expect"]["snapshot"];
    assert_eq!(snapshot["logs"], expected["logs"]);
    let mut progress = snapshot["workflowProgress"].clone();
    for entry in progress.as_array_mut().unwrap() {
        for time in ["startedAt", "queuedAt", "lastProgressAt"] {
            if let Some(value) = entry.get_mut(time) {
                *value = json!("{epochMs}");
            }
        }
        if let Some(value) = entry.get_mut("durationMs") {
            *value = json!("{durationMs}");
        }
    }
    assert_eq!(
        progress.to_string(),
        expected["workflowProgress"].to_string()
    );
}

#[test]
fn unchanged_and_edited_prompts_replay_the_recorded_keys() {
    replayed("replay");
}

/// The call after a failed one that ran again gets a new key, which the next resume finds.
#[test]
fn the_calls_after_a_failed_one_replay_the_recorded_keys() {
    replayed("failed");
    replayed("failed-once");
}

#[test]
fn changed_slots_replay_the_recorded_keys() {
    replayed("slots");
    replayed("slots-direct");
}

#[test]
fn an_edited_saved_script_replays_the_recorded_keys() {
    replayed("by-path");
}

/// One attempt held until the test ends it.
struct Held {
    end: Sender<End>,
    cancel: Cancel,
}

fn held_workers() -> (Spawner, Receiver<Held>) {
    let (asked, attempts) = mpsc::channel();
    let asked = Mutex::new(asked);
    let start: Start = Arc::new(move |attempt: Attempt| -> Waiting {
        let (end, ended) = mpsc::channel();
        let _ = (attempt.begin)(began("a0000000000000001"));
        let asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = asked.send(Held {
            end,
            cancel: attempt.cancel.clone(),
        });
        Box::new(move || {
            let end = ended.recv_timeout(WATCHDOG).unwrap_or(End::Stopped);
            spawned("a0000000000000001".into(), end, 0)
        })
    });
    (spawner(start), attempts)
}

const HELD: &str = "export const meta = { name: 'held', description: 'Held run' };\n\
                    return await agent('held');";

/// A running run is refused, naming TaskStop and its Task; a stopped one whose agent is still
/// ending is refused too; once it exited it is resumed under its ID, in its one entry of the run
/// list.
#[test]
fn a_run_is_resumed_only_once_it_has_exited() {
    let (spawner, asked) = held_workers();
    let mut session = Session::new("resume-busy", spawner);
    assert!(session.workflow(&json!({"script": HELD})).1);
    let held = asked.recv_timeout(WATCHDOG).unwrap();
    let id = session.id();
    let task = session.actions.workflow_runs()[0].task.clone();
    let again = json!({"script": HELD, "resumeFromRunId": id});

    let (running, launched) = session.workflow(&again);
    assert!(!launched);
    for fact in [&*id, &task, "running", "TaskStop", "task_id"] {
        assert!(running.contains(fact), "{fact}: {running}");
    }

    assert!(session.actions.workflows.kill(&task).is_some());
    let (ending, launched) = session.workflow(&again);
    assert!(!launched);
    // Facts: the run, its Task, that it has not exited, what a resume now would do, and the
    // wait. TaskStop reaches no run that was stopped, so none is named.
    for fact in [&*id, &task, "not exited", "two copies", "journal", "wait"] {
        assert!(ending.to_lowercase().contains(fact), "{fact}: {ending}");
    }
    assert!(!ending.contains("TaskStop"), "{ending}");

    held.end.send(End::Stopped).unwrap();
    until("the run's exit", || {
        session.actions.workflow_runs()[0].exited()
    });
    let (result, launched) = session.workflow(&again);
    assert!(launched, "{result}");
    let runs = session.actions.workflow_runs();
    assert_eq!(runs.len(), 1);
    assert_eq!((&runs[0].id, runs[0].state), (&id, State::Running));
    assert_ne!(runs[0].task, task);
    let held = asked.recv_timeout(WATCHDOG).expect("the call runs again");
    held.end.send(End::Completed("DONE".into())).unwrap();
    let told = session.told();
    assert!(told.notice.contains(r#"<result>"DONE"</result>"#));
}

/// A run stopped from its row keeps what its finished agents returned: the notice of the stop
/// names the call that resumes it, as the comparator's does (chunk-qadq19dm.js `b$r`; read from
/// the source, not recorded), in Ryuzi's own words around it.
#[test]
fn a_run_stopped_from_its_row_names_the_call_that_resumes_it() {
    let (spawner, asked) = held_workers();
    let mut session = Session::new("resume-row-stop", spawner);
    assert!(session.workflow(&json!({"script": HELD, "args": "a b"})).1);
    let held = asked.recv_timeout(WATCHDOG).unwrap();
    let id = session.id();
    let watch = session.actions.launched_workflows().lock().unwrap()[0].clone();

    let note = watch.stop_by_person().expect("a running run").note;
    let recovery = note.split_once("<recovery>").expect(&note).1;
    for fact in [
        "scriptPath: '",
        &format!("resumeFromRunId: '{id}', args: \"a b\""),
        "</recovery>",
    ] {
        assert!(recovery.contains(fact), "{fact}: {note}");
    }
    held.end.send(End::Stopped).unwrap();
    until("the run's exit", || {
        session.actions.workflow_runs()[0].exited()
    });
    let (result, launched) = session.workflow(&json!({"script": HELD, "resumeFromRunId": id}));
    assert!(launched, "{result}");
    let held = asked.recv_timeout(WATCHDOG).expect("the call runs again");
    held.end.send(End::Completed("DONE".into())).unwrap();
    assert!(session.told().notice.contains(r#"<result>"DONE"</result>"#));
}

const TWO: &str =
    "export const meta = { name: 'two-steps', description: 'Two <agents> in a row' };\n\
                   const a = await agent('one');\nconst b = await agent('two');\nreturn { a, b };";

/// A run paused between two agents, as fixtures/background/workflow-panel-actions-120x40.json,
/// wa-view-pause, records it: the first agent has answered and the second is cut. Nothing is asked
/// for it while it is paused, x and p find no run to stop, and its resume asks only for the second
/// agent. The notice names no call and no status, and its other words are Ryuzi's own.
#[test]
fn a_paused_run_asks_for_no_agent_and_its_resume_only_for_the_one_it_cut() {
    let (spawner, asked) = held_workers();
    let mut session = Session::new("pause", spawner);
    let launch = json!({"script": TWO, "args": ["one", "two"]});
    assert!(session.workflow(&launch).1);
    let watch = session.actions.launched_workflows().lock().unwrap()[0].clone();
    let (id, task) = (session.id(), watch.task.clone());
    assert!(!watch.seen().resumable);
    let first = asked.recv_timeout(WATCHDOG).unwrap();
    first.end.send(End::Completed("FIRST".into())).unwrap();
    let second = asked.recv_timeout(WATCHDOG).unwrap();

    let paused = watch.pause_by_person().expect("a running run");
    assert_eq!(
        paused.row,
        "Task \"Two <agents> in a row\" was paused by the user"
    );
    let call = |text: &str| {
        text.contains("scriptPath: '")
            && text.contains(&format!("resumeFromRunId: '{id}', args: [\"one\",\"two\"]"))
    };
    for fact in [
        &*format!("<task-id>{task}</task-id>"),
        "<summary>Task \"Two &lt;agents&gt; in a row\" was paused by the user</summary>",
        "The user paused",
        "not user input",
        "no result",
        "/workflows",
        "only when the user asks",
    ] {
        assert!(paused.note.contains(fact), "{fact}: {}", paused.note);
    }
    assert!(call(&paused.note), "{}", paused.note);
    for absent in ["<status>", "<tool-use-id>"] {
        assert!(!paused.note.contains(absent), "{}", paused.note);
    }
    let took = watch.took();
    assert!(second.cancel.is_cancelled());
    assert_eq!(watch.state(), State::Paused);
    assert!(watch.stop_by_person().is_none() && watch.pause_by_person().is_none());
    assert!(!session.actions.running() && !session.actions.awaits_workflow());

    second.end.send(End::Completed("LATE".into())).unwrap();
    until("the run's exit", || {
        session.actions.workflow_runs()[0].exited()
    });
    assert!(asked.try_recv().is_err(), "nothing is asked for it");
    assert!(session.actions.notification().is_none(), "no end is told");
    assert_eq!((watch.state(), watch.took()), (State::Paused, took));
    assert_eq!(session.snapshot()["status"], "killed");

    let seen = watch.seen();
    assert_eq!((&*seen.script, seen.resumable), (TWO, true));
    let resume = watch.resume_by_person().expect("a paused run");
    assert!(call(&resume.call) && call(&resume.prompt), "{resume:?}");
    assert!(is_resume_prompt(&resume.prompt) && !is_resume_prompt(&paused.note));
    let kept = records::recorded(&session.snapshot().to_string()).unwrap();
    assert_eq!((&*kept.script, kept.resumable), (TWO, false));
    // Facts: who asks, for which tool, what is given again, and whose words the args are.
    for fact in ["The user", "Workflow", "saved results", "not the user's"] {
        assert!(resume.prompt.contains(fact), "{fact}: {}", resume.prompt);
    }
    let file = session.folder().join("workflows").join("scripts");
    let file = file.join(format!("two-steps-{id}.js"));
    let again = json!({"scriptPath": file, "resumeFromRunId": id, "args": ["one", "two"]});
    let (result, launched) = session.workflow(&again);
    assert!(launched, "{result}");
    let second = asked.recv_timeout(WATCHDOG).expect("the cut agent");
    second.end.send(End::Completed("SECOND".into())).unwrap();
    let told = session.told();
    let result = r#"<result>{"a":"FIRST","b":"SECOND"}</result>"#;
    assert!(told.notice.contains(result), "{}", told.notice);
    assert!(asked.try_recv().is_err(), "the first one is not asked for");
}

/// Only a paused run is resumed for the person, and only a run whose journal is kept can go on:
/// without one p does not resume it (chunk-s7w16ns0.js, `Fn`; not recorded).
#[test]
fn a_run_that_runs_or_ended_is_not_resumed_for_the_person() {
    let (spawner, asked) = held_workers();
    let mut session = Session::new("pause-ended", spawner);
    assert!(session.workflow(&json!({"script": HELD})).1);
    let watch = session.actions.launched_workflows().lock().unwrap()[0].clone();
    let held = asked.recv_timeout(WATCHDOG).unwrap();
    assert_eq!(watch.resume_by_person(), None);
    held.end.send(End::Completed("DONE".into())).unwrap();
    session.told();
    assert!(watch.pause_by_person().is_none());
    assert_eq!(watch.resume_by_person(), None);
    assert!(!watch.seen().resumable);
}

/// A run that ended while nothing took up its end is resumed, and its end is still told, before
/// the resumed run's own.
#[test]
fn an_end_not_taken_up_yet_is_still_told_once_the_run_is_resumed() {
    let (spawner, asked) = held_workers();
    let mut session = Session::new("resume-untold", spawner);
    assert!(session.workflow(&json!({"script": HELD})).1);
    let held = asked.recv_timeout(WATCHDOG).unwrap();
    held.end.send(End::Completed("FIRST".into())).unwrap();
    until("the run's exit", || {
        session.actions.workflow_runs()[0].exited()
    });
    let first = session.actions.workflow_runs()[0].task.clone();
    let again = json!({"script": HELD, "resumeFromRunId": session.id()});

    let (result, launched) = session.workflow(&again);
    assert!(launched, "{result}");
    let second = session.actions.workflow_runs()[0].task.clone();
    let told = session.told();
    assert_eq!(told.ended.task.id, first);
    assert!(told.notice.contains(r#"<result>"FIRST"</result>"#));
    // The call comes from the journal: no agent is asked.
    let told = session.told();
    assert_eq!(told.ended.task.id, second);
    assert!(told.notice.contains(r#"<result>"FIRST"</result>"#));
    assert!(asked.try_recv().is_err());
    assert!(session.actions.notification().is_none());
}

/// A run may exit just after the ends were taken up for its resume. Its end is then still in the
/// channel when the resumed run takes its place in the list: it is told all the same, first.
#[test]
fn an_end_in_the_channel_is_told_after_its_run_was_replaced() {
    let mut runs = Runs::default();
    let mut tasks = Vec::new();
    for value in [1, 2] {
        let script =
            format!("export const meta = {{ name: 'a', description: 'A' }};\nreturn {value};");
        let runner = runner();
        let validated = validation::validate(&script, Origin::Inline, runner.as_ref()).unwrap();
        let callbacks = Offline {
            catalog: Arc::new(Catalog::default()),
            runner: runner.clone(),
            reader: None,
        };
        let clock = Arc::new(Wall::default());
        let host = Globals::new(Arc::new(callbacks), runner.clone(), clock, None);
        let run = new_run(
            &validated,
            "c",
            PathBuf::new(),
            None,
            Some("wf_00000000-000"),
        );
        tasks.push(run.task.clone());
        runs.launch(runner, host, &validated, None, run).unwrap();
        until("the run's exit", || runs.list()[0].exited());
    }
    assert_eq!(runs.list().len(), 1);
    for (task, value) in tasks.iter().zip(["1", "2"]) {
        let end = end_of(&mut runs);
        assert_eq!(end.task, *task);
        let result = format!("<result>{value}</result>");
        assert!(end.notice.contains(&result), "{}", end.notice);
    }
}

/// A call with isolation "remote" is refused before an agent starts, so the earlier run holds
/// nothing of it: it ends the reuse as any call that never started, and the call after it runs
/// anew (chunk-dy1shxyf.js: the refusal comes after the look into the journal; not measured).
#[test]
fn a_refused_remote_call_ends_the_reuse() {
    let script = "export const meta = { name: 'far', description: 'Far' };\n\
                  try { await agent('FAR', { isolation: 'remote' }); } catch {}\n\
                  return await agent('NEAR');";
    let (spawner, asked) = held_workers();
    let mut session = Session::new("resume-remote", spawner);
    assert!(session.workflow(&json!({"script": script})).1);
    let held = asked.recv_timeout(WATCHDOG).unwrap();
    held.end.send(End::Completed("FIRST".into())).unwrap();
    session.told();

    let again = json!({"script": script, "resumeFromRunId": session.id()});
    assert!(session.workflow(&again).1);
    let held = asked.recv_timeout(WATCHDOG).expect("the call runs again");
    held.end.send(End::Completed("SECOND".into())).unwrap();
    let told = session.told();
    assert!(told.notice.contains(r#"<result>"SECOND"</result>"#));
    let logs = session.snapshot()["logs"].to_string();
    let line = "Resume matched nothing: 0 of the journal's 1 saved result served from cache. \
                Call 1 and every call after it run fresh";
    assert!(logs.contains(line), "{logs}");
}

/// The agent of a call given a saved result bears the ID the journal has for it, which leads to no
/// conversation outside the run's folder.
#[test]
fn an_agents_id_in_a_journal_leads_nowhere_else() {
    let start: Start = Arc::new(|attempt: Attempt| -> Waiting {
        let _ = (attempt.begin)(began("a1"));
        Box::new(move || spawned("a1".into(), End::Completed("ONE".into()), 13))
    });
    let mut session = Session::new("resume-journal-id", spawner(start));
    let script = "export const meta = { name: 'quick', description: 'Quick' };\n\
                  return await agent('ONE');";
    assert!(session.workflow(&json!({"script": script})).1);
    session.told();
    let id = session.id();
    let runs = session.folder().join("subagents").join("workflows");
    let file = runs.join(&id).join("journal.jsonl");
    let kept = fs::read_to_string(&file).unwrap();
    let outside = "x/../../../../../agent-other";
    fs::write(&file, kept.replace("\"a1\"", &format!("\"{outside}\""))).unwrap();
    let again = json!({"script": script, "resumeFromRunId": id});
    assert!(session.workflow(&again).1);
    session.told();
    let runs = session.actions.workflow_runs();
    let seen = runs.last().unwrap().watch().seen();
    let agent = &seen.agents[0];
    assert_eq!((agent.cached, agent.id.as_deref()), (true, Some(outside)));
    assert_eq!(conversation(&seen.folder.unwrap(), outside), None);
}

/// A run whose journal is gone has nothing to resume, though the run list holds it; a run with a
/// journal and no entry in the list, as after the Session was reopened, is resumed.
#[test]
fn the_journal_alone_decides_whether_a_settled_run_is_resumed() {
    let (spawner, _asked) = held_workers();
    let mut session = Session::new("resume-journal", spawner);
    let script = "export const meta = { name: 'quick', description: 'Quick' };\nreturn 1;";
    assert!(session.workflow(&json!({"script": script})).1);
    session.told();
    let id = session.id();
    let folder = session.folder().join("subagents").join("workflows");
    let file = folder.join(&id).join("journal.jsonl");

    let unlisted = "wf_00000000-000";
    fs::create_dir_all(folder.join(unlisted)).unwrap();
    fs::write(folder.join(unlisted).join("journal.jsonl"), "").unwrap();
    let (result, launched) =
        session.workflow(&json!({"script": script, "resumeFromRunId": unlisted}));
    assert!(launched, "{result}");
    session.told();
    assert_eq!(session.actions.workflow_runs().len(), 2);

    fs::remove_file(file).unwrap();
    let (refusal, launched) = session.workflow(&json!({"script": script, "resumeFromRunId": id}));
    assert!(!launched);
    for fact in [&*id, "journal", "nothing to resume"] {
        assert!(refusal.contains(fact), "{fact}: {refusal}");
    }
}
