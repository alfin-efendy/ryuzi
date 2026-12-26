//! Rows no replay reaches, against fixtures/background/workflow-browser-120x40.json: a stopped
//! run needs the panel's unbuilt `x`, and how many agents wait depends on the machine's cores.

use super::*;
use crate::application::tools::workflow::SeenPhase;
use regex::Regex;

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
        effort: None,
        isolated: false,
        tokens: matches!(standing, Standing::Done | Standing::Failed).then_some(0),
        time: (!matches!(standing, Standing::Queued | Standing::Stopped))
            .then_some(Duration::from_secs(5)),
        idle: Duration::ZERO,
        id: (standing != Standing::Queued).then(|| format!("a-{label}")),
        kind: None,
        task: Some(format!("Do {label}.")),
        result: None,
        error: None,
        cached: false,
    }
}

fn declared(title: &str) -> SeenPhase {
    SeenPhase {
        title: title.into(),
        declared: true,
    }
}

/// The rows of the view of `run`, the only one there is.
fn viewed(run: Seen) -> Vec<String> {
    let runs = [run];
    Browser::open(&runs, None).rows(&runs, "claude-opus-5-5", 120, 40)
}

fn run(name: &str, state: State, seconds: u64, agents: Vec<SeenAgent>) -> Seen {
    Seen {
        id: name.into(),
        name: name.into(),
        description: "Runs".into(),
        state,
        took: Duration::from_secs(seconds),
        total: agents.len(),
        tokens: 0,
        folder: None,
        phases: vec![declared("Fan")],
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

/// The reference opens the only run there is whenever there is one, and goes back to the list
/// from any view once there are more (chunk-4w3v5y8w.js `Y`).
#[test]
fn a_run_launched_under_the_open_panel_is_viewed_and_a_second_brings_the_list() {
    let first = run(
        "first",
        State::Running,
        1,
        vec![agent("a", Standing::Running)],
    );
    let second = run(
        "second",
        State::Running,
        1,
        vec![agent("b", Standing::Running)],
    );
    let mut panel = Browser::open(&[], None);
    let one = [first.clone()];
    panel.follow(&one, 0);
    let rows = panel.rows(&one, "claude-opus-5-5", 120, 40);
    assert_eq!(rows[1], "  first");
    assert!(rows.last().unwrap().ends_with("Esc to close"));

    let two = [second, first];
    panel.follow(&two, 0);
    let rows = panel.rows(&two, "claude-opus-5-5", 120, 40);
    assert_eq!(rows[1], "  first", "the view stays");
    assert!(rows.last().unwrap().ends_with("Esc to go back"));
    assert!(!panel.key(Key::Esc, &two));
    assert_eq!(
        panel.rows(&two, "claude-opus-5-5", 120, 40)[1],
        "  Dynamic workflows"
    );
    assert!(panel.key(Key::Esc, &two));
}

/// The list tells a time as the end of a run does, and a run's view as the rows under the
/// composer do (chunk-4w3v5y8w.js `gt`, chunk-fj0nb138.js `xVi`).
#[test]
fn the_list_and_a_view_tell_minutes_apart() {
    let one = || vec![agent("a", Standing::Done)];
    let runs = [
        run("later", State::Completed, 65, one()),
        run("early", State::Completed, 3_723, one()),
    ];
    let mut panel = Browser::open(&runs, None);
    let rows = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    assert_eq!(rows[4], "  ❯ ✔ later   1m 5s · 1 agent");
    assert_eq!(rows[5], "    ✔ early   1h 2m 3s · 1 agent");
    panel.key(Key::Enter, &runs);
    let rows = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    assert!(rows[2].ends_with("1/1 agent · 1m05s · done"), "{}", rows[2]);
}

/// Up and Down keep the chosen phase in sight: the phases scroll around it, and the lower
/// border says which are shown (chunk-s7w16ns0.js `Nt` and `At`).
#[test]
fn phases_past_the_screen_scroll_with_the_chosen_one() {
    let mut many = run("many", State::Running, 5, Vec::new());
    many.phases = (1..=35).map(|n| declared(&format!("Phase-{n}"))).collect();
    let runs = [many];
    let mut panel = Browser::open(&runs, None);
    let rows = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    assert!(rows[34].contains("   1–29 of 35 ↓ ┴"), "{}", rows[34]);
    for _ in 0..20 {
        panel.key(Key::Down, &runs);
    }
    let rows = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    assert!(rows[5].starts_with("  │   7 Phase-7 "), "{}", rows[5]);
    assert!(rows[19].starts_with("  │ ❯ 21 Phase-21 "), "{}", rows[19]);
    assert!(rows[34].contains(" ↑ 7–35 of 35   ┴"), "{}", rows[34]);
}

/// The column of the phases is as wide as the longest needs, its count and number included, and
/// at most 34 cells; a longer title is cut to it (chunk-s7w16ns0.js `Ps`).
#[test]
fn a_long_phase_title_is_cut_beside_a_wide_count() {
    let agents = (0..12)
        .map(|n| SeenAgent {
            phase: Some("A phase with a long title that goes on".into()),
            ..agent(&format!("w{n}"), Standing::Done)
        })
        .collect();
    let mut wide = run("wide", State::Completed, 5, agents);
    wide.phases = vec![declared("A phase with a long title that goes on")];
    let rows = viewed(wide);
    assert!(
        rows[5].starts_with("  │ ❯ ✔ A phase with a long tit… 12/12 │"),
        "{}",
        rows[5]
    );
}

/// The phases of meta stand first, each with the agents of the first phase that ran under its
/// title or under one that begins as it does; then the agents outside every phase and the other
/// phases that ran an agent (chunk-fj0nb138.js `ae` and `yo`).
#[test]
fn phases_follow_meta_and_then_the_run() {
    let ran = |title: Option<&str>, label: &str| SeenAgent {
        phase: title.map(str::to_owned),
        ..agent(label, Standing::Done)
    };
    let phase = |title: &str| SeenPhase {
        title: title.into(),
        declared: false,
    };
    let mut mixed = run(
        "mixed",
        State::Completed,
        5,
        vec![
            ran(None, "early"),
            ran(Some("Late"), "late"),
            ran(Some("Check: files"), "checker"),
        ],
    );
    mixed.phases = vec![
        declared("Plan"),
        declared("Check"),
        phase("Named only"),
        phase("Late"),
        phase("Check: files"),
    ];
    let rows = viewed(mixed);
    let left: Vec<&str> = (rows[5..10].iter())
        .map(|row| row.split('│').nth(1).unwrap().trim())
        .collect();
    assert_eq!(
        left,
        [
            "❯ 1 Plan",
            "✔ Check: files 1/1",
            "✔ Phase 0      1/1",
            "✔ Late         1/1",
            "",
        ]
    );

    // Without an agent in a phase, only the phases of meta are shown.
    let mut loose = run("loose", State::Running, 5, vec![ran(None, "early")]);
    loose.phases = vec![declared("Plan")];
    let rows = viewed(loose);
    assert!(
        rows[5].starts_with("  │ ❯ 1 Plan       │ Not started yet"),
        "{}",
        rows[5]
    );
    assert!(rows[6].starts_with("  │                │"), "{}", rows[6]);
}

/// An agent's row tells its worktree and a silence of 30 seconds or more, and no tokens or time
/// it does not have (chunk-s7w16ns0.js `ua`).
#[test]
fn an_agents_row_tells_what_there_is_of_it() {
    let silent = |seconds| SeenAgent {
        isolated: true,
        idle: Duration::from_secs(seconds),
        ..agent("held-agent", Standing::Running)
    };
    let bare = |standing| SeenAgent {
        tokens: None,
        time: None,
        ..agent("bare", standing)
    };
    let told = |agent: SeenAgent| {
        let rows = viewed(run("one", State::Running, 5, vec![agent]));
        let row = rows[5].split('│').nth(2).unwrap().trim_end().to_owned();
        Regex::new(" {2,}5s$")
            .unwrap()
            .replace(&row, " [5s]")
            .into_owned()
    };
    assert_eq!(
        told(silent(29)),
        "  ● held-agent   Opus 5.5 · worktree [5s]"
    );
    assert_eq!(
        told(silent(65)),
        "  ● held-agent   Opus 5.5 · worktree · idle 1m 5s [5s]"
    );
    // Whole seconds, not rounded.
    let mut cut = silent(65);
    cut.idle = Duration::from_millis(65_600);
    assert!(told(cut).contains(" · idle 1m 5s "));
    assert_eq!(told(bare(Standing::Done)), "  ✔ bare         Opus 5.5");
    assert_eq!(
        told(bare(Standing::Failed)),
        "  ✘ bare         Opus 5.5 · failed"
    );
}

/// What waits for the panel to close stands over its rule, one or more (chunk-7efwbsvy.js `jF`).
#[test]
fn updates_that_wait_are_counted_over_the_panel() {
    let mut panel = Browser::open(&[], None);
    let empty = panel.rows(&[], "claude-opus-5-5", 120, 40);
    assert!(!panel.follow(&[], 0));
    for (count, row) in [
        (1, "Background update waiting while this panel is open"),
        (2, "2 background updates waiting while this panel is open"),
    ] {
        assert!(panel.follow(&[], count));
        let rows = panel.rows(&[], "claude-opus-5-5", 120, 40);
        assert_eq!(rows[0], row);
        assert_eq!(rows[1..], empty);
    }
}

/// A view counts the agents of the phases it shows as they stand (chunk-fj0nb138.js `RVi`): a call
/// that threw did not complete, and one outside the only phases, those of meta, is not among them.
#[test]
fn a_view_counts_the_completed_agents_it_shows() {
    let status = |standing, phase: Option<&str>| {
        let shown = SeenAgent {
            phase: phase.map(str::to_owned),
            ..agent("a", standing)
        };
        let one = run("one", State::Completed, 5, vec![shown]);
        viewed(one)[2].rsplit("  ").next().unwrap().to_owned()
    };
    assert_eq!(status(Standing::Done, Some("Fan")), "1/1 agent · 5s · done");
    assert_eq!(
        status(Standing::Failed, Some("Fan")),
        "0/1 agent · 5s · done"
    );
    assert_eq!(status(Standing::Done, None), "0/1 agent · 5s · done");
}
