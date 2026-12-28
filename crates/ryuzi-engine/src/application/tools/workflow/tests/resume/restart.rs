//! An agent the person restarts or stops alone in a run's view (F12 R71; ticket 89), against
//! fixtures/background/workflow-panel-agents-120x40.json: what is asked for again, what its call
//! gives the script, and what the run's records and its end tell of it.

use super::*;
use crate::application::tools::workflow::{SeenAgent, Standing, Watch};

const PANEL: &str = include_str!(
    "../../../../../../../../tests/fixtures/background/workflow-panel-agents-120x40.json"
);

/// What the recorded case `name` tells of its run, and how often it asked for the agent `agent`.
fn of(name: &str, agent: &str) -> (Value, usize) {
    let fixture: Value = serde_json::from_str(PANEL).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["case"] == name).unwrap();
    let requests = case["requests"].as_array().unwrap().iter();
    let asked = requests.filter(|request| request["agent"] == agent).count();
    (case["records"][0].clone(), asked)
}

/// The kinds of the lines of a journal.
fn kinds(journal: &[Value]) -> Vec<&str> {
    let kinds = journal.iter().map(|line| line["type"].as_str().unwrap());
    kinds.collect()
}

/// The log of a run's record, the seconds of its lines left out.
fn log(record: &Value) -> Vec<String> {
    let seconds = regex::Regex::new(r"after \d+s").unwrap();
    let lines = record["logs"].as_array().unwrap().iter();
    lines
        .map(|line| {
            seconds
                .replace(line.as_str().unwrap(), "after")
                .into_owned()
        })
        .collect()
}

/// Asserts that the agents of the run's record are the recorded ones, but for `left_out`.
fn assert_agents(snapshot: &Value, recorded: &Value, left_out: &[&str]) {
    let agents = snapshot["workflowProgress"].as_array().unwrap().iter();
    let agents: Vec<&Value> = agents.filter(|e| e["type"] == "workflow_agent").collect();
    let recorded = recorded["agents"].as_array().unwrap();
    assert_eq!(agents.len(), recorded.len());
    for (agent, recorded) in agents.iter().zip(recorded) {
        for (name, value) in recorded.as_object().unwrap() {
            if !left_out.contains(&name.as_str()) {
                assert_eq!(agent[name], *value, "{name}: {agent}");
            }
        }
        for name in ["skipped", "lastAttemptReason", "error"] {
            assert_eq!(agent.get(name).is_some(), recorded.get(name).is_some());
        }
    }
}

/// Launches the script of the recorded case `name` and gives the watch of its run.
fn launched(session: &mut Session, name: &str) -> Watch {
    let fixture: Value = serde_json::from_str(PANEL).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["case"] == name).unwrap();
    let (result, launched) = session.workflow(&case["queue"][0]["input"]);
    assert!(launched, "{result}");
    let runs = session.actions.launched_workflows();
    let watch = runs.lock().unwrap()[0].clone();
    watch
}

/// The run's agent numbered `at`, from 0, once it runs.
fn running(watch: &Watch, at: usize) -> SeenAgent {
    let runs = |agent: &SeenAgent| agent.standing == Standing::Running;
    until("a running agent", || {
        watch.seen().agents.get(at).is_some_and(runs)
    });
    watch.seen().agents.swap_remove(at)
}

/// wp-restart: r on the running agent stops its attempt and asks for the same call again; the
/// script gets the one result of the second attempt, and the journal one result line. Until the
/// stopped attempt has ended another r does nothing.
#[test]
fn a_restarted_agent_is_asked_for_again_and_its_call_gives_one_result() {
    let (recorded, requests) = of("wp-restart", "WF89-CHILD-HOLD");
    let (spawner, asked) = held_workers();
    let mut session = Session::new("restart", spawner);
    let watch = launched(&mut session, "wp-restart");
    let first = asked.recv_timeout(WATCHDOG).unwrap();
    let agent = running(&watch, 0);
    let id = agent.id.as_deref().expect("an agent that runs has an ID");
    assert!(!watch.restart_agent("a0000000000000009"), "no such agent");

    assert!(watch.restart_agent(id));
    assert!(first.cancel.is_cancelled());
    assert!(!watch.restart_agent(id) && !watch.skip_agent(id));
    assert_eq!(watch.state(), State::Running);
    first.end.send(End::Stopped).unwrap();

    let second = asked.recv_timeout(WATCHDOG).expect("the call again");
    let again = running(&watch, 0);
    assert_eq!(again.label, "held-agent (retry 1)");
    assert!(again.time >= agent.time, "its time goes on");
    second
        .end
        .send(End::Completed("SECOND-ANSWER".into()))
        .unwrap();
    let notice = session.told().notice;
    let result = format!("<result>{}</result>", recorded["result"]);
    assert!(notice.contains(&result), "{notice}");
    assert!(asked.try_recv().is_err());
    assert_eq!(requests, 2);

    let journal = session.lines();
    let lines = recorded["journal"].as_array().unwrap();
    assert_eq!(kinds(&journal), kinds(lines));
    assert_eq!(journal[1]["key"], journal[2]["key"]);
    let snapshot = session.snapshot();
    assert_eq!(log(&snapshot), log(&recorded));
    // The held workers count no tokens.
    assert_agents(&snapshot, &recorded, &["tokens"]);
    assert!(!watch.restart_agent(id), "it is done");
}

/// An attempt that completed as r was pressed gives its result: its call has only the one.
#[test]
fn an_agent_that_completed_before_its_restart_is_not_asked_for_again() {
    let (spawner, asked) = held_workers();
    let mut session = Session::new("restart-late", spawner);
    let watch = launched(&mut session, "wp-restart");
    let first = asked.recv_timeout(WATCHDOG).unwrap();
    let agent = running(&watch, 0);
    assert!(watch.restart_agent(&agent.id.unwrap()));
    first.end.send(End::Completed("FIRST".into())).unwrap();
    let notice = session.told().notice;
    assert!(notice.contains(r#"{"answer":"FIRST"}"#), "{notice}");
    assert!(asked.try_recv().is_err());
    assert_eq!(session.snapshot()["logs"], json!([]));
}

/// wp-restart-six: the call starts again five times, and the sixth r ends it with an error, which
/// is no stall's.
#[test]
fn the_sixth_restart_ends_the_call_with_an_error() {
    let (recorded, requests) = of("wp-restart-six", "WF89-CHILD-HOLD");
    let (spawner, asked) = held_workers();
    let mut session = Session::new("restart-six", spawner);
    let watch = launched(&mut session, "wp-restart-six");
    for _ in 0..requests {
        let held = asked.recv_timeout(WATCHDOG).expect("an attempt");
        let id = running(&watch, 0).id.unwrap();
        assert!(watch.restart_agent(&id));
        held.end.send(End::Stopped).unwrap();
    }
    let notice = session.told().notice;
    assert!(asked.try_recv().is_err());
    assert!(notice.contains("<status>failed</status>"), "{notice}");
    // The comparator's fact in Ryuzi's own words (ADR 0079).
    assert!(
        notice.contains("the user restarted it on all 6 attempts"),
        "{notice}"
    );
    let lines = recorded["journal"].as_array().unwrap();
    assert_eq!(kinds(&session.lines()), kinds(lines));
    let snapshot = session.snapshot();
    assert_eq!(log(&snapshot), log(&recorded));
    assert_agents(&snapshot, &recorded, &[]);
}

/// Restarts and stalls count together (chunk-dy1shxyf.js; not recorded): after five restarts a
/// stall is the last attempt, and the call's error tells both.
#[test]
fn a_stall_after_five_restarts_ends_the_call() {
    let (spawner, asked) = held_workers();
    let mut session = Session::new("restart-stall", spawner);
    let watch = launched(&mut session, "wp-restart");
    for _ in 0..5 {
        let held = asked.recv_timeout(WATCHDOG).expect("an attempt");
        assert!(watch.restart_agent(&running(&watch, 0).id.unwrap()));
        held.end.send(End::Stopped).unwrap();
    }
    let last = asked.recv_timeout(WATCHDOG).expect("the sixth attempt");
    last.end.send(End::Stalled).unwrap();
    let notice = session.told().notice;
    assert!(asked.try_recv().is_err());
    let why = "in 6 attempts: 1 showed no progress and the user restarted it on the others";
    assert!(notice.contains(why), "{notice}");
}

/// wp-stop-agent: x among the agents stops the chosen one alone. Its call gives null, the run asks
/// for its next agent, and its end counts the stopped one as skipped and not as failed. It is
/// neither restarted nor stopped again.
#[test]
fn a_skipped_agents_call_gives_null_and_the_run_goes_on() {
    let (recorded, _) = of("wp-stop-agent", "WF89-CHILD-HOLD");
    let (spawner, asked) = held_workers();
    let mut session = Session::new("skip", spawner);
    let watch = launched(&mut session, "wp-stop-agent");
    let first = asked.recv_timeout(WATCHDOG).unwrap();
    let id = running(&watch, 0).id.unwrap();
    assert!(watch.skip_agent(&id));
    assert!(first.cancel.is_cancelled());
    first.end.send(End::Stopped).unwrap();

    let second = asked.recv_timeout(WATCHDOG).expect("the next agent");
    let seen = &watch.seen().agents[0];
    assert_eq!((seen.standing, seen.tokens), (Standing::Skipped, Some(0)));
    assert_eq!(watch.state(), State::Running);
    second
        .end
        .send(End::Completed("LAST-ANSWER".into()))
        .unwrap();
    let notice = session.told().notice;
    for fact in [
        &*format!("<result>{}</result>", recorded["result"]),
        "<agents_done>1</agents_done><agents_error>0</agents_error><agents_skipped>1</agents_skipped>",
    ] {
        assert!(notice.contains(fact), "{fact}: {notice}");
    }
    assert!(!notice.contains("<failures>"), "{notice}");
    let lines = recorded["journal"].as_array().unwrap();
    assert_eq!(kinds(&session.lines()), kinds(lines));
    let snapshot = session.snapshot();
    assert_eq!(snapshot["logs"], recorded["logs"]);
    assert_agents(&snapshot, &recorded, &["tokens"]);
    let kept = records::recorded(&snapshot.to_string()).unwrap();
    assert_eq!(kept.agents[0].standing, Standing::Skipped);
}
