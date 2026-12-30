//! The keys among the agents of a run's view (F12 R71; ticket 89), screen by screen against
//! fixtures/background/workflow-panel-agents-120x40.json and, for the pointer alone,
//! workflow-browser-120x40.json: where the pointer goes, the agents f shows, and what r and x ask
//! for. A panel follows the run as its agents are put in the states of the recorded screens.

use super::*;
use Standing::{Done, Failed, Queued, Running, Skipped, Stopped};

const AGENTS: &str = include_str!(
    "../../../../../../../../../tests/fixtures/background/workflow-panel-agents-120x40.json"
);
const F: Key = Key::Char('f');
const R: Key = Key::Char('r');
const X: Key = Key::Char('x');

/// The recorded screens of the case `case` of `fixture`.
fn screens(fixture: &str, case: &str) -> Vec<serde_json::Value> {
    let fixture: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|c| c["case"] == case).unwrap();
    case["screens"].as_array().unwrap().clone()
}

/// An agent of the phase `phase`, with what its recorded row tells.
fn one(phase: &str, label: &str, standing: Standing) -> SeenAgent {
    let tokens = match standing {
        Done => Some(13),
        Failed | Skipped => Some(0),
        _ => None,
    };
    SeenAgent {
        phase: Some(phase.into()),
        id: (standing != Queued).then(|| format!("id-of-{label}")),
        tokens,
        ..agent(label, standing)
    }
}

/// The running run `name` with the agents of its first phase.
fn ran(name: &str, description: &str, phases: &[&str], agents: Vec<SeenAgent>) -> Seen {
    Seen {
        description: description.into(),
        phases: phases.iter().map(|phase| declared(phase)).collect(),
        ..run(name, State::Running, 5, agents)
    }
}

/// `run` once it completed.
fn completed(run: Seen) -> Seen {
    Seen {
        state: State::Completed,
        ..run
    }
}

/// The run `four-ways` with its agents in the states given.
fn four_ways(standings: [Standing; 4]) -> Seen {
    let labels = ["done-agent", "failing-agent", "held-agent", "last-agent"];
    let agents = labels.iter().zip(standings);
    let agents = agents.map(|(label, standing)| one("Mixed", label, standing));
    let agents = agents.collect();
    ran(
        "four-ways",
        "Agents in four states",
        &["Mixed", "Later"],
        agents,
    )
}

/// The run `held-one` with its agent in the state given.
fn held_one(label: &str, standing: Standing) -> Seen {
    let agents = vec![one("Wait", label, standing)];
    ran("held-one", "One held agent", &["Wait"], agents)
}

/// The run `held-pair` with its agents.
fn pair(agents: &[(&str, Standing)]) -> Seen {
    let agents = agents.iter();
    let agents = agents.map(|(label, standing)| one("Pair", label, *standing));
    ran(
        "held-pair",
        "Two agents in a row",
        &["Pair"],
        agents.collect(),
    )
}

/// A row without how long its run or its agent took or was silent.
fn plain(row: &str) -> String {
    let idle = Regex::new(r" · idle \d+s( *\d+s │)$").unwrap();
    let row = idle.replace(row, "$1").into_owned();
    let status = Regex::new(r" +(\d+/\d+ agents? · )\d+s").unwrap();
    let row = status.replace(&row, " $1{t}").into_owned();
    let time = Regex::new(r" +\d+s │$").unwrap();
    time.replace(&row, " {t} │").into_owned()
}

/// The panel open on one run of a recorded case.
struct Replay {
    screens: Vec<serde_json::Value>,
    panel: Browser,
    runs: Vec<Seen>,
}

impl Replay {
    fn of(fixture: &str, case: &str, run: Seen) -> Replay {
        let runs = vec![run];
        Replay {
            screens: screens(fixture, case),
            panel: Browser::open(&runs, None),
            runs,
        }
    }

    fn rows(&self) -> Vec<String> {
        self.panel.rows(&self.runs, MODEL, 120, 40)
    }

    /// Asserts that the panel is that of the recorded screen `label`.
    fn shows(&self, label: &str) {
        let screen = self.screens.iter().find(|s| s["label"] == label);
        let rows = &screen.unwrap_or_else(|| panic!("no screen {label}"))["rows"];
        let rows = (3..40).map(|row| rows[row.to_string()].as_str().unwrap_or_default());
        let mut want: Vec<String> = rows.map(plain).collect();
        // A phase that ran no agent yet has none to view, which the recorded footer offers.
        if want.iter().any(|row| row.contains("│ Not started yet ")) {
            let footer = want.last_mut().unwrap();
            *footer = footer.replace("Enter to view · ", "");
        }
        let got: Vec<String> = self.rows().iter().map(|row| plain(row)).collect();
        assert_eq!(got, want, "{label}");
    }

    fn key(&mut self, key: Key) -> Act {
        self.panel.key(key, &self.runs)
    }

    /// Asserts that `key` asks for nothing and that the recorded screen `label` follows it.
    fn stays(&mut self, key: Key, label: &str) {
        assert_eq!(self.key(key), Act::Stay, "{label}");
        self.shows(label);
    }

    /// The run goes on to `run` under the open panel, which is then the screen `label`.
    fn goes_on(&mut self, run: Seen, label: &str) {
        self.runs = vec![run];
        self.panel.follow(&self.runs, 0);
        self.shows(label);
    }
}

/// wb-d-phases, wb-d-many: Right and Enter move the pointer from the phases to the first agent of
/// the chosen one, and Left moves it back.
#[test]
fn right_moves_the_pointer_to_the_agents_and_left_back() {
    let agents = vec![
        one("Find", "finder-a", Done),
        one("Find", "finder-b", Running),
    ];
    let phases = ["Find", "Check", "Later"];
    let phased = ran("phased", "Runs two phases", &phases, agents);
    let mut replay = Replay::of(FIXTURE, "wb-d-phases", phased);
    replay.shows("again");
    replay.stays(Key::Right, "right");
    replay.stays(Key::Left, "right-left");

    let agents = (1..=35).map(|n| one("Fan", &format!("worker-{n}"), Done));
    let many = ran("many", "Thirty-five agents", &["Fan"], agents.collect());
    let mut replay = Replay::of(FIXTURE, "wb-d-many", completed(many));
    replay.stays(Key::Enter, "enter");
    // The agents scroll with the chosen one as the phases do (chunk-s7w16ns0.js `Nt`; not
    // recorded), and Up and Down stay among them.
    for _ in 0..50 {
        replay.key(Key::Down);
    }
    let rows = replay.rows();
    assert!(rows[33].contains("│ ❯✔ worker-35 "), "{}", rows[33]);
    assert!(rows[34].contains(" ↑ 7–35 of 35   ╯"), "{}", rows[34]);
    for _ in 0..50 {
        replay.key(Key::Up);
    }
    replay.shows("enter");
}

/// wb-l-order: Enter in the list views a run, whose phases have the keys, and Esc goes back one
/// step at a time.
#[test]
fn escape_goes_back_from_the_agents_to_the_phases_and_then_to_the_list() {
    let asker = |name: &str| {
        let agents = vec![one("Wait", "asker", Done)];
        completed(ran(name, "Answers at once", &["Wait"], agents))
    };
    let mut replay = Replay::of(FIXTURE, "wb-l-order", asker("second-run"));
    replay.runs.push(asker("first-run"));
    replay.panel = Browser::open(&replay.runs, None);
    replay.stays(Key::Enter, "enter");
    let phases = replay.rows();
    replay.key(Key::Enter);
    assert!(replay.panel.goes_back(&replay.runs));
    assert_ne!(replay.rows(), phases);
    replay.stays(Key::Esc, "enter");
    assert_eq!(replay.key(Key::Esc), Act::Stay);
    assert_eq!(replay.rows()[1], "  Dynamic workflows");
}

/// wp-restart, wp-restart-each: r asks for the chosen agent again only while it runs, and in the
/// phases not at all.
#[test]
fn r_restarts_the_chosen_agent_only_while_it_runs() {
    let mut replay = Replay::of(AGENTS, "wp-restart", held_one("held-agent", Running));
    replay.shows("view");
    replay.stays(R, "phases-r");
    replay.stays(Key::Right, "right");
    let again = Act::Restart("held-one".into(), "id-of-held-agent".into());
    assert_eq!(replay.key(R), again);
    let retried = "held-agent (retry 1)";
    replay.goes_on(held_one(retried, Running), "agents-r");
    replay.goes_on(completed(held_one(retried, Done)), "done");
    replay.stays(R, "done-r");
    replay.stays(Key::Left, "done-left");

    let each = four_ways([Done, Failed, Running, Done]);
    let mut replay = Replay::of(AGENTS, "wp-restart-each", each.clone());
    replay.shows("view");
    replay.stays(Key::Right, "right");
    replay.stays(Key::Up, "up");
    replay.stays(R, "done-r");
    replay.stays(Key::Down, "down");
    replay.stays(R, "failed-r");
    replay.stays(Key::Down, "down-2");
    let again = Act::Restart("four-ways".into(), "id-of-held-agent".into());
    assert_eq!(replay.key(R), again);
    let mut each = each;
    each.agents[2].label = retried.into();
    replay.goes_on(each.clone(), "running-r");
    replay.stays(Key::Down, "down-3");
    each.agents[2] = one("Mixed", retried, Done);
    replay.runs = vec![completed(each)];
    replay.stays(Key::Down, "down-4");
}

/// wp-restart-six: the agent whose call the sixth r ended has failed.
#[test]
fn an_agent_restarted_too_often_has_failed() {
    let mut replay = Replay::of(AGENTS, "wp-restart-six", held_one("held-agent", Running));
    replay.stays(Key::Right, "right");
    let retried = "held-agent (retry 5)";
    replay.goes_on(held_one(retried, Running), "r-5");
    let mut failed = held_one(retried, Failed);
    failed.state = State::Failed;
    replay.goes_on(failed, "r-6");
}

/// wp-stop-agent: among the agents x stops the chosen one alone, while it runs.
#[test]
fn x_stops_the_chosen_agent_and_not_its_run() {
    let held = pair(&[("first-agent", Running)]);
    let mut replay = Replay::of(AGENTS, "wp-stop-agent", held);
    replay.stays(Key::Right, "right");
    let skip = Act::Skip("held-pair".into(), "id-of-first-agent".into());
    assert_eq!(replay.key(X), skip);
    let both = |second| pair(&[("first-agent", Skipped), ("second-agent", second)]);
    replay.goes_on(both(Running), "agents-x");
    replay.stays(X, "skipped-x");
    replay.goes_on(completed(both(Done)), "skipped-r");
    replay.stays(R, "skipped-r");
}

/// The panel of wp-filter among its agents, after `times` f.
fn filtered(times: usize) -> Replay {
    let run = four_ways([Done, Failed, Running, Queued]);
    let mut replay = Replay::of(AGENTS, "wp-filter", run);
    replay.shows("view");
    replay.stays(F, "phases-f");
    replay.stays(Key::Right, "right");
    replay.stays(Key::Down, "down");
    for _ in 0..times {
        assert_eq!(replay.key(F), Act::Stay);
    }
    replay
}

/// wp-filter: the first f shows the agents that run and chooses the first of them.
#[test]
fn f_shows_the_running_agents() {
    let mut replay = filtered(1);
    replay.shows("f-1");
    replay.stays(Key::Up, "f-1-up");
    let again = Act::Restart("four-ways".into(), "id-of-held-agent".into());
    assert_eq!(replay.key(R), again);
}

/// wp-filter: the second f shows the agents that wait for a slot. Their footer offers neither r
/// nor x, which do nothing on them (chunk-s7w16ns0.js `tNs`; not recorded).
#[test]
fn f_shows_the_queued_agents() {
    let mut replay = filtered(2);
    replay.shows("f-2");
    replay.stays(R, "f-2");
    replay.stays(X, "f-2");
}

/// wp-filter: the third f shows the agents that failed.
#[test]
fn f_shows_the_failed_agents() {
    filtered(3).shows("f-3");
}

/// wp-filter: the fourth f shows the agents that completed.
#[test]
fn f_shows_the_completed_agents() {
    filtered(4).shows("f-4");
}

/// wp-filter: after the last state there is an agent in f shows all again, and Left leaves the
/// filter with the agents.
#[test]
fn f_shows_all_agents_again_after_the_last_state() {
    let mut replay = filtered(5);
    replay.shows("f-5");
    replay.stays(F, "f-6");
    replay.stays(Key::Left, "left");
    replay.stays(Key::Right, "right-again");
    replay.stays(Key::Left, "left-again");
    // A phase without agents has none to go to.
    replay.stays(Key::Down, "later");
    replay.stays(Key::Right, "later-right");
}

/// wp-stop-agent: f shows the agents the person stopped alone.
#[test]
fn f_shows_the_skipped_agents() {
    let ended = completed(pair(&[("first-agent", Skipped), ("second-agent", Done)]));
    let mut replay = Replay::of(AGENTS, "wp-stop-agent", ended);
    replay.key(Key::Right);
    replay.stays(F, "f-1");
    replay.stays(F, "f-2");
    replay.stays(F, "f-3");
}

/// wp-pause: p among the agents pauses the run and stays there; f then shows the agents the pause
/// stopped, and r and x do nothing.
#[test]
fn f_shows_the_stopped_agents_of_a_paused_run() {
    let run = four_ways([Done, Failed, Running, Queued]);
    let mut replay = Replay::of(AGENTS, "wp-pause", run);
    for key in [Key::Right, Key::Down] {
        replay.key(key);
    }
    replay.stays(Key::Down, "down-2");
    assert_eq!(replay.key(Key::Char('p')), Act::Pause("four-ways".into()));
    let mut paused = four_ways([Done, Failed, Stopped, Stopped]);
    (paused.state, paused.resumable) = (State::Paused, true);
    replay.goes_on(paused, "agents-p");
    replay.stays(R, "paused-r");
    replay.stays(X, "paused-x");
    replay.stays(F, "f-1");
    replay.stays(F, "f-2");
    replay.stays(F, "f-3");
}

/// wp-resumed-under: a paused run that is resumed under the open panel starts its view over, so the
/// phases have the keys again and x is the run's, also while its agents are the same ones.
#[test]
fn a_run_resumed_under_the_panel_gives_the_keys_back_to_its_phases() {
    let mut paused = four_ways([Done, Failed, Stopped, Stopped]);
    (paused.state, paused.resumable) = (State::Paused, true);
    let mut replay = Replay::of(AGENTS, "wp-resumed-under", paused);
    replay.shows("again");
    replay.stays(Key::Right, "right-again");
    replay.stays(F, "f-again");
    let mut resumed = four_ways([Done, Failed, Running, Queued]);
    // The saved result of the first agent is given without an agent that runs for it.
    (resumed.agents[0].tokens, resumed.agents[0].time) = (None, None);
    replay.goes_on(resumed.clone(), "resumed");
    replay.stays(Key::Right, "resumed-right");
    // It goes on, and its view stays.
    replay.goes_on(resumed, "resumed-right");
    replay.stays(Key::Left, "resumed-left");
}

/// wp-filter-empties: a filter stays while the agents change state under it, also when it shows
/// none any more, and f goes on from it.
#[test]
fn a_filter_stays_when_no_agent_is_left_in_its_state() {
    let run = four_ways([Done, Failed, Running, Queued]);
    let mut replay = Replay::of(AGENTS, "wp-filter-empties", run);
    replay.stays(Key::Right, "right");
    replay.stays(F, "f-1");
    replay.key(F);
    replay.goes_on(four_ways([Done, Failed, Done, Running]), "f-2");
    let ended = completed(four_ways([Done, Failed, Done, Done]));
    replay.goes_on(ended, "emptied");
    replay.stays(R, "emptied-r");
    replay.stays(Key::Down, "emptied-down");
    replay.stays(F, "f-3");
    replay.stays(F, "f-4");
    replay.stays(F, "f-5");
}

/// Where the keys do not fit, the filter goes after the save and the restart after the pause
/// (chunk-s7w16ns0.js, `Ze`; not recorded).
#[test]
fn a_narrow_footer_among_the_agents_leaves_keys_out() {
    let runs = [held_one("held-agent", Running)];
    let mut panel = Browser::open(&runs, None);
    panel.key(Key::Right, &runs);
    let keys = [
        (90, "p to pause · f to filter · s to save · "),
        (75, "p to pause · f to filter · "),
        (60, "p to pause · "),
        (45, ""),
    ];
    for (width, keys) in keys {
        let footer = format!("  x to stop · r to restart · {keys}Esc to go back");
        let rows = panel.rows(&runs, MODEL, width, 40);
        assert_eq!(rows.last(), Some(&footer));
    }
    let rows = panel.rows(&runs, MODEL, 35, 40);
    assert_eq!(rows.last().unwrap(), "  x to stop · Esc to go back");
}

/// Under a filter the chosen agent stays the chosen one while another before it leaves, and the one
/// after it is chosen once it leaves itself (Ryuzi's own; not recorded).
#[test]
fn the_choice_under_a_filter_follows_its_agent() {
    let held = |standings: [Standing; 3]| {
        let agents = ["a", "b", "c"].into_iter().zip(standings);
        vec![pair(&agents.collect::<Vec<_>>())]
    };
    let mut runs = held([Running, Running, Running]);
    let mut panel = Browser::open(&runs, None);
    for key in [Key::Right, F, Key::Down] {
        panel.key(key, &runs);
    }
    let skip = |label: &str| Act::Skip(runs[0].id.clone(), format!("id-of-{label}"));
    let (b, c) = (skip("b"), skip("c"));
    assert_eq!(panel.key(X, &runs), b);
    for (standings, chosen) in [([Done, Running, Running], b), ([Done, Done, Running], c)] {
        runs = held(standings);
        panel.follow(&runs, 0);
        assert_eq!(panel.key(X, &runs), chosen);
    }
    // Enter opens the view of the one that is pointed at.
    panel.key(Key::Enter, &runs);
    assert_eq!(panel.rows(&runs, MODEL, 120, 40)[1], "  c");
}
