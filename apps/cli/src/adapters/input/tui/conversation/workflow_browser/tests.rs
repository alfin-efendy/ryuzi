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

/// An agent's row tells its effort after its Model, once that is known, and stays on one line where
/// the pane is too narrow for all of it.
#[test]
fn an_agents_row_tells_its_effort_after_its_model() {
    let worked = SeenAgent {
        model: Some("claude-sonnet-5-5".into()),
        effort: Some("high".into()),
        isolated: true,
        ..agent("worker", Standing::Running)
    };
    let runs = [run(
        "one",
        State::Running,
        5,
        vec![worked, agent("unknown", Standing::Running)],
    )];
    let panel = Browser::open(&runs, None);
    let rows = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    let told = |row: &str| row.split('│').nth(2).unwrap().trim_end().to_owned();
    let gap = " ".repeat(35);
    assert_eq!(
        told(&rows[5]),
        format!("  ● worker       claude-sonnet-5-5 · high effort · worktree{gap}5s")
    );
    assert!(told(&rows[6]).starts_with("  ● unknown      Opus 5.5     "));

    let narrow = panel.rows(&runs, "claude-opus-5-5", 60, 40);
    assert_eq!(narrow.len(), rows.len());
    assert_eq!(told(&narrow[5]), "  ● worker       claude-sonnet-5… 5s");
}

/// wb-d-phases, right and right-left, and wb-w-detail, enter and enter-escape: Right or Enter
/// moves from a phase to its first agent, whose row takes the pointer from the phase's, and Esc or
/// Left goes back to the phase. Esc and Left go back one level at a time: the agent's view, its
/// phase's agents, the phases, the list and out of the panel.
#[test]
fn the_keys_go_to_an_agent_and_back_one_level_at_a_time() {
    let ran = |label: &str, phase: &str| SeenAgent {
        phase: Some(phase.into()),
        ..agent(label, Standing::Running)
    };
    let mut two = run(
        "two",
        State::Running,
        5,
        vec![ran("a", "Fan"), ran("b", "Check"), ran("c", "Check")],
    );
    two.phases = vec![declared("Fan"), declared("Check"), declared("Later")];
    let runs = [two, run("other", State::Completed, 5, Vec::new())];
    let mut panel = Browser::open(&runs, None);
    let rows = |panel: &Browser| panel.rows(&runs, "claude-opus-5-5", 120, 40);
    // The pointed row of each pane.
    let pointed = |panel: &Browser| -> Vec<String> {
        let rows = rows(panel).into_iter().filter(|row| row.contains('❯'));
        rows.map(|row| {
            let cells = row.split('│').find(|cells| cells.contains('❯')).unwrap();
            cells
                .split_whitespace()
                .take(3)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
    };
    let hint = |panel: &Browser| rows(panel).last().unwrap().clone();
    let agents = "  ↑/↓ to navigate · Enter to view · Esc to go back";
    for (enter, back) in [(Key::Enter, Key::Esc), (Key::Right, Key::Left)] {
        assert_eq!(rows(&panel)[1], "  Dynamic workflows");
        panel.key(Key::Enter, &runs);
        assert_eq!(pointed(&panel), ["❯ 1 Fan"]);
        assert_eq!(hint(&panel), agents, "the phase has an agent to view");
        panel.key(Key::Down, &runs);
        panel.key(enter, &runs);
        assert_eq!(pointed(&panel), ["❯● b Opus"]);
        assert_eq!(hint(&panel), agents);
        for _ in 0..2 {
            panel.key(Key::Down, &runs);
            assert_eq!(pointed(&panel), ["❯● c Opus"], "the last one stays chosen");
        }
        panel.key(Key::Enter, &runs);
        assert_eq!(rows(&panel)[1], "  c");
        assert!(!panel.key(back, &runs));
        assert_eq!(pointed(&panel), ["❯● c Opus"], "the agent is still chosen");
        panel.key(Key::Up, &runs);
        assert_eq!(pointed(&panel), ["❯● b Opus"]);
        assert!(!panel.key(back, &runs));
        assert_eq!(pointed(&panel), ["❯ 2 Check"], "the phase is still chosen");
        assert!(!panel.key(back, &runs));
    }
    assert!(panel.key(Key::Esc, &runs), "the list closes");

    // Right alone moves to the agents: it opens none.
    panel.key(Key::Enter, &runs);
    panel.key(Key::Right, &runs);
    panel.key(Key::Right, &runs);
    assert_eq!(pointed(&panel), ["❯● a Opus"]);
    assert!(panel.key(Key::CtrlC, &runs), "Ctrl+C closes from any level");
}

/// Esc goes back from an agent though its run is the only one, and to the phase the agent stands in
/// now, where a phase that came up since stands before it.
#[test]
fn an_agent_is_left_for_the_phase_it_stands_in() {
    let ran = |label: &str, phase: Option<&str>| SeenAgent {
        phase: phase.map(str::to_owned),
        ..agent(label, Standing::Running)
    };
    let undeclared = |title: &str| SeenPhase {
        title: title.into(),
        declared: false,
    };
    let mut one = run("one", State::Running, 5, vec![ran("late", Some("Late"))]);
    one.phases = vec![undeclared("Late")];
    let runs = [one.clone()];
    let mut panel = Browser::open(&runs, None);
    assert!(!panel.goes_back(&runs), "Esc closes the only run's view");
    panel.key(Key::Enter, &runs);
    assert!(panel.goes_back(&runs));

    // Agents outside every phase have the first one.
    one.agents.push(ran("loose", None));
    let runs = [one];
    panel.follow(&runs, 0);
    assert!(!panel.key(Key::Esc, &runs));
    let rows = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    assert!(rows[5].starts_with("  │   1 Phase 0 "), "{}", rows[5]);
    assert!(rows[6].starts_with("  │ ❯ 2 Late "), "{}", rows[6]);
}

/// A run that starts over closes the view of an agent it has not called again yet.
#[test]
fn a_run_that_starts_over_closes_an_agent_it_no_longer_has() {
    let ran = |label: &str| agent(label, Standing::Done);
    let before = [run("one", State::Failed, 5, vec![ran("a"), ran("b")])];
    let mut panel = Browser::open(&before, None);
    for key in [Key::Enter, Key::Down, Key::Enter] {
        panel.key(key, &before);
    }
    let shown = |panel: &Browser, runs: &[Seen]| panel.rows(runs, "claude-opus-5-5", 120, 40);
    assert_eq!(shown(&panel, &before)[1], "  b");
    let mut again = run("one", State::Running, 0, vec![ran("a")]);
    assert!(panel.follow(&[again.clone()], 0));
    // It stays closed once the run calls the agent again.
    again.agents.push(agent("b", Standing::Running));
    let again = [again];
    assert!(!panel.follow(&again, 0));
    let rows = shown(&panel, &again);
    assert_eq!(rows[1], "  one");
    assert!(rows[5].starts_with("  │ ❯ 1 Fan "), "{}", rows[5]);
}

/// A phase that ran no agent yet has none to move to, and its hint names no Enter.
#[test]
fn a_phase_without_an_agent_has_none_to_view() {
    let mut one = run(
        "one",
        State::Running,
        5,
        vec![agent("a", Standing::Running)],
    );
    one.phases.push(declared("Later"));
    let runs = [one];
    let mut panel = Browser::open(&runs, None);
    panel.key(Key::Down, &runs);
    let before = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    assert_eq!(
        before.last().unwrap(),
        "  ↑/↓ to navigate · Esc to close",
        "{before:?}"
    );
    panel.key(Key::Enter, &runs);
    panel.key(Key::Right, &runs);
    assert_eq!(panel.rows(&runs, "claude-opus-5-5", 120, 40), before);
}

/// The chosen agent stays in sight, as a chosen phase does (wb-d-many, enter, for the first).
#[test]
fn agents_past_the_screen_scroll_with_the_chosen_one() {
    let agents = (1..=35).map(|n| agent(&format!("w{n}"), Standing::Done));
    let runs = [run("many", State::Completed, 5, agents.collect())];
    let mut panel = Browser::open(&runs, None);
    panel.key(Key::Enter, &runs);
    let rows = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    assert!(rows[5].contains("│ ❯✔ w1 "), "{}", rows[5]);
    assert!(rows[34].ends_with("   1–29 of 35 ↓ ╯"), "{}", rows[34]);
    for _ in 0..20 {
        panel.key(Key::Down, &runs);
    }
    let rows = panel.rows(&runs, "claude-opus-5-5", 120, 40);
    assert!(rows[5].contains("│  ✔ w7 "), "{}", rows[5]);
    assert!(rows[19].contains("│ ❯✔ w21 "), "{}", rows[19]);
    assert!(rows[34].ends_with(" ↑ 7–35 of 35   ╯"), "{}", rows[34]);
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
