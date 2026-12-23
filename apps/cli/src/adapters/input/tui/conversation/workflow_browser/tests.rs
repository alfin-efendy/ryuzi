//! Rows no replay reaches, against fixtures/background/workflow-browser-120x40.json: a stopped
//! run needs the panel's unbuilt `x`, and how many agents wait depends on the machine's cores.

use super::*;

const FIXTURE: &str =
    include_str!("../../../../../../../../tests/fixtures/background/workflow-browser-120x40.json");

fn recorded(case: &str, label: &str, row: usize) -> String {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|c| c["case"] == case).unwrap();
    let screens = case["screens"].as_array().unwrap();
    let screen = screens.iter().find(|s| s["label"] == label).unwrap();
    screen["rows"][row.to_string()].as_str().unwrap().to_owned()
}

fn agent(label: &str, standing: Standing) -> SeenAgent {
    SeenAgent {
        label: label.into(),
        phase: Some("Fan".into()),
        standing,
        model: None,
        tokens: 0,
        time: Duration::from_secs(5),
    }
}

fn run(name: &str, state: State, seconds: u64, agents: Vec<SeenAgent>) -> Seen {
    Seen {
        id: name.into(),
        name: name.into(),
        description: "Runs".into(),
        state,
        took: Duration::from_secs(seconds),
        done: 0,
        total: agents.len(),
        tokens: 0,
        phases: vec!["Fan".into()],
        agents,
    }
}

#[test]
fn stopped_runs_are_listed_as_completed_with_a_cross() {
    let one = || vec![agent("a", Standing::Stopped)];
    let live = [
        run("slow-two", State::Stopped, 7, one()),
        run("slow-one", State::Stopped, 15, one()),
    ];
    let mut panel = Browser::open(&live, None);
    panel.key(Key::Down, &live);
    let rows = panel.rows(&live, "claude-opus-5-5", 120, 40);
    assert_eq!(rows[2], recorded("wb-g-two", "x-2", 34));
    assert_eq!(rows[4], recorded("wb-g-two", "x-2", 36));
    assert_eq!(rows[5], recorded("wb-g-two", "x-2", 37));
}

#[test]
fn a_queued_and_a_stopped_agent_tell_no_time() {
    let queued = [run(
        "queued",
        State::Running,
        5,
        vec![agent("worker-14", Standing::Queued)],
    )];
    let rows = Browser::open(&queued, None).rows(&queued, "claude-opus-5-5", 120, 40);
    let want = recorded("wb-g-queued", "running", 22);
    let pane = |row: &str| row.rsplit_once("│  ◌").unwrap().1.to_owned();
    assert_eq!(pane(&rows[5]), pane(&want));

    let stopped = [run(
        "stopped",
        State::Stopped,
        6,
        vec![agent("held-agent", Standing::Stopped)],
    )];
    let rows = Browser::open(&stopped, None).rows(&stopped, "claude-opus-5-5", 120, 40);
    assert_eq!(pane(&rows[5]), pane(&recorded("wb-w-stop", "x", 8)));
    assert!(rows[2].ends_with("0/1 agent · 6s · stopped"), "{}", rows[2]);
}
