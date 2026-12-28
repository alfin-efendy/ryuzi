//! The /workflows panel (F12 R71; ticket 32): the list of the Session's workflow runs, the view of
//! one run's phases and agents (fixtures/background/workflow-browser-120x40.json), that of one of
//! its agents ([`agent`]), the stop, the pause and the save of a run (ticket 88;
//! workflow-panel-actions-120x40.json), and the restart, the stop and the filter of its agents
//! (ticket 89; workflow-panel-agents-120x40.json).

use super::super::background_panel::model_name;
use super::super::glyphs::glyphs;
use super::super::printable;
use super::workflow_review::one_line;
use super::*;
use crate::adapters::output::workflows::{Saving, Unsaved};
use crate::application::tools::workflow::{records, Seen, SeenAgent, Standing, State};
use save_form::{SaveForm, Step};
use std::path::Path;

mod agent;
mod save_form;
#[cfg(test)]
mod tests;

/// The widest a run's name is in the list; the narrowest and the widest the column of the agents'
/// labels is in a run's view, and that of the phases (chunk-s7w16ns0.js).
const NAME: usize = 50;
const LABEL: (usize, usize) = (12, 40);
const PHASE: (usize, usize) = (14, 34);
/// How long the silence of a running agent is before its row tells it (`ua`).
const IDLE: Duration = Duration::from_secs(30);
/// How long the notice of a closed panel that was opened while a Turn ran stays.
pub(super) const DISMISSED: Duration = Duration::from_secs(8);

/// What a key in the panel asks of the shell; a run is named by its ID.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Act {
    Stay,
    Close,
    Stop(String),
    Pause(String),
    Resume(String),
    Save(Saving),
    /// Start the call of the run's running agent again, by the agent's ID.
    Restart(String, String),
    /// Stop the run's running agent alone, by its ID.
    Skip(String, String),
}

/// How the panel was opened, which decides what it says once it closes
/// (fixtures/background/workflow-panel-actions-120x40.json).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Opened {
    /// By /workflows, no Turn running: what it did stands under that command.
    #[default]
    Typed,
    /// By /workflows while a Turn ran: a notice, also of its dismissal (wa-late-resume, wa-late-save).
    MidTurn,
    /// By Enter on a run's row, on that run's view: nothing of its dismissal (wa-row-turn).
    Row,
}

/// The states f shows the agents of, in its order: a run has none that is blocked
/// (chunk-s7w16ns0.js `It`).
const STATES: [Standing; 6] = [
    Standing::Running,
    Standing::Queued,
    Standing::Failed,
    Standing::Done,
    Standing::Skipped,
    Standing::Stopped,
];

#[derive(Default)]
pub(super) struct Browser {
    /// The runs the Session kept, as they were when the panel opened: the newest first.
    recorded: Vec<Seen>,
    /// The chosen run of the list, by its ID; none is the first.
    selected: Option<String>,
    /// The run whose view is open, by its ID.
    viewed: Option<String>,
    /// The run whose view is open and how long it ran, once it ended.
    ended: Option<(String, Duration)>,
    /// The chosen phase of the view.
    phase: usize,
    /// The form that saves a run's script, over the list or the view it was opened from.
    form: Option<SaveForm>,
    /// The chosen agent, by its place among the run's, while the agents of its phase have the
    /// keys: without one the phases have them.
    agent: Option<usize>,
    /// The only state whose agents are shown; without one all are.
    only: Option<Standing>,
    /// The view of the chosen agent, once Enter opened it.
    opened: Option<Box<agent::Opened>>,
    /// How many updates wait for the panel to close.
    pub(super) waiting: usize,
    /// How the panel was opened.
    pub(super) way: Opened,
    /// Nothing blinks (`prefersReducedMotion`).
    pub(super) still: bool,
}

/// The runs the panel lists: those of this process, `live`, then the `recorded` ones that are
/// not among them.
fn listed(live: &[Seen], recorded: &[Seen]) -> Vec<Seen> {
    let mut runs = live.to_vec();
    let earlier = recorded
        .iter()
        .filter(|run| !live.iter().any(|shown| shown.id == run.id));
    runs.extend(earlier.cloned());
    runs
}

/// The runs whose snapshots are in `folder`, that of the Session's named `workflows`, the last
/// launched first.
fn kept(folder: &Path) -> Vec<Seen> {
    let Ok(files) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut runs: Vec<(u64, Seen)> = files
        .filter_map(|file| {
            let path = file.ok()?.path();
            if path.extension()? != "json" {
                return None;
            }
            let text = std::fs::read_to_string(path).ok()?;
            let mut run = records::recorded(&text)?;
            run.folder = records::recorded_folder(folder.parent()?, &run.id);
            let started = serde_json::from_str::<serde_json::Value>(&text).ok()?;
            Some((started["startTime"].as_u64().unwrap_or_default(), run))
        })
        .collect();
    runs.sort_by_key(|(started, _)| std::cmp::Reverse(*started));
    runs.into_iter().map(|(_, run)| run).collect()
}

impl Browser {
    /// The panel of the `live` runs and of those kept in `folder`.
    pub(super) fn open(live: &[Seen], folder: Option<&Path>) -> Browser {
        let mut panel = Browser {
            recorded: folder.map(kept).unwrap_or_default(),
            ..Browser::default()
        };
        panel.follow(live, 0);
        panel
    }

    /// Takes up the `live` runs, the only one there is with its view (chunk-4w3v5y8w.js `Y`), and
    /// how many updates wait for the panel to close. Whether that opened a view, started one over
    /// or changed how many wait.
    pub(super) fn follow(&mut self, live: &[Seen], waiting: usize) -> bool {
        let mut changed = std::mem::replace(&mut self.waiting, waiting) != waiting;
        let runs = listed(live, &self.recorded);
        if let [only] = runs.as_slice() {
            if self.viewed.as_ref() != Some(&only.id) {
                self.show(&only.id);
                changed = true;
            }
        }
        // A run that ended stays as it is until it is resumed, and its view then starts over
        // (workflow-panel-agents-120x40.json, wp-resumed-under).
        let run = self.viewed_in(&runs);
        let ended = run.filter(|run| run.state != State::Running);
        let ended = ended.map(|run| (run.id.clone(), run.took));
        let before = std::mem::replace(&mut self.ended, ended);
        let viewed = |(id, _): &(String, Duration)| Some(id) == self.viewed.as_ref();
        if before.as_ref().is_some_and(viewed) && before != self.ended {
            self.start_over();
            changed = true;
        }
        changed
    }

    /// The run whose view is open, one of `runs`.
    fn viewed_in<'a>(&self, runs: &'a [Seen]) -> Option<&'a Seen> {
        runs.iter()
            .find(|run| Some(&run.id) == self.viewed.as_ref())
    }

    /// Opens the view of the run `id` on its first phase.
    fn show(&mut self, id: &str) {
        self.viewed = Some(id.to_owned());
        self.start_over();
    }

    /// The first phase has the keys, and all its agents are shown.
    fn start_over(&mut self) {
        (self.phase, self.agent, self.only, self.opened) = (0, None, None, None);
    }

    /// The agent whose view is open, and its run, one of `runs`.
    fn open_agent<'a>(&self, runs: &'a [Seen]) -> Option<(&'a Seen, &'a SeenAgent)> {
        self.opened.as_ref()?;
        let run = self.viewed_in(runs)?;
        Some((run, run.agents.get(self.agent?)?))
    }

    /// The agents of `group` that are shown.
    fn shown<'a>(&self, group: &Group<'a>) -> Vec<&'a SeenAgent> {
        let shown = |agent: &&&SeenAgent| self.only.is_none_or(|only| agent.standing == only);
        group.agents.iter().filter(shown).copied().collect()
    }

    /// The chosen phase among the `phases` of `run`, and the chosen one of its agents that are
    /// shown while they have the keys: the one after it where the chosen one is not shown any
    /// longer.
    fn chosen_in(&self, run: &Seen, phases: &[Group]) -> (usize, Option<usize>) {
        let place = |agent: &SeenAgent| place(run, agent);
        let among = |group: &Group| {
            let chosen = self.agent?;
            let mut agents = group.agents.iter();
            agents.find(|agent| place(agent) == Some(chosen))?;
            let shown = self.shown(group);
            let before = |agent: &&&SeenAgent| place(agent) < Some(chosen);
            let at = shown.iter().filter(before).count();
            Some(at.min(shown.len().saturating_sub(1)))
        };
        let mut phased = phases.iter().enumerate();
        phased
            .find_map(|(phase, group)| Some((phase, Some(among(group)?))))
            .unwrap_or_else(|| (self.phase.min(phases.len().saturating_sub(1)), None))
    }

    /// Gives the keys to the agents of `run`, `agent` the chosen one; without one nothing changes.
    fn choose(&mut self, run: &Seen, agent: Option<&&SeenAgent>) {
        self.agent = agent.and_then(|agent| place(run, agent)).or(self.agent);
    }

    /// Shows the agents of the next state there is one of among the `agents` of a phase of `run`,
    /// or all after the last one, and chooses the first (chunk-s7w16ns0.js `ui`).
    fn filter(&mut self, run: &Seen, agents: &[&SeenAgent]) {
        let there = |only: &Standing| agents.iter().any(|agent| agent.standing == *only);
        let after = |now| {
            let mut states = STATES.iter();
            states.position(|only| *only == now).map_or(0, |at| at + 1)
        };
        let next = self.only.map_or(0, after);
        self.only = STATES[next..].iter().copied().find(there);
        let shown = |agent: &&&SeenAgent| self.only.is_none_or(|only| agent.standing == only);
        let first = agents.iter().find(shown);
        self.choose(run, first);
    }

    /// Opens the view of the run `id` from its row, chosen in the list too, so that Esc goes back
    /// to its row there.
    pub(super) fn view(&mut self, id: &str) {
        self.way = Opened::Row;
        self.selected = Some(id.to_owned());
        self.show(id);
    }

    /// Whether Esc goes one level back and not out of the panel.
    pub(super) fn goes_back(&self, live: &[Seen]) -> bool {
        self.agent.is_some() || self.viewed.is_some() && listed(live, &self.recorded).len() > 1
    }

    /// Whether the form that saves a run's script is open.
    pub(super) fn saves(&self) -> bool {
        self.form.is_some()
    }

    pub(super) fn paste(&mut self, text: &str) {
        if let Some(form) = &mut self.form {
            form.paste(text);
        }
    }

    /// The form's script was not saved: the form says why.
    pub(super) fn unsaved(&mut self, why: Unsaved) {
        if let Some(form) = &mut self.form {
            form.unsaved(why);
        }
    }

    /// Takes `key`, and says what it asks of the shell.
    pub(super) fn key(&mut self, key: Key, live: &[Seen]) -> Act {
        if let Some(form) = &mut self.form {
            match form.key(key) {
                Step::Stay => {}
                Step::Back => self.form = None,
                Step::Save(saving) => return Act::Save(saving),
            }
            return Act::Stay;
        }
        let runs = listed(live, &self.recorded);
        match key {
            // The view of an agent has keys of its own.
            Key::Char(key) if self.opened.is_none() => match self.agent_key(key, &runs) {
                Some(act) => act,
                None => self.act(key, &runs),
            },
            key => match self.moves(key, &runs) {
                true => Act::Close,
                false => Act::Stay,
            },
        }
    }

    /// The letter `key` while the agents of the viewed run's chosen phase have the keys, or none
    /// for one that does there what it does in the phases: r starts the chosen agent's call again
    /// and x stops that agent alone, each while it runs, and f shows the agents of one state after
    /// the other.
    fn agent_key(&mut self, key: char, runs: &[Seen]) -> Option<Act> {
        let run = self.viewed_in(runs)?;
        let phases = groups(run);
        let (phase, chosen) = self.chosen_in(run, &phases);
        let at = chosen?;
        let group = phases.get(phase)?;
        let running = (self.shown(group).get(at))
            .filter(|agent| agent.standing == Standing::Running)
            .and_then(|agent| agent.id.clone());
        let act = match key {
            'f' => {
                self.filter(run, &group.agents);
                None
            }
            'r' => running.map(|agent| Act::Restart(run.id.clone(), agent)),
            'x' => running.map(|agent| Act::Skip(run.id.clone(), agent)),
            _ => return None,
        };
        Some(act.unwrap_or(Act::Stay))
    }

    /// The letter `key` on the run viewed, or chosen in the list: x stops one that runs, s opens
    /// the form that saves its script, and in its view p pauses one that runs and resumes a
    /// paused one.
    fn act(&mut self, key: char, runs: &[Seen]) -> Act {
        let run = match self.viewed {
            Some(_) => self.viewed_in(runs),
            None => runs.get(self.chosen(runs)),
        };
        let Some(run) = run else {
            return Act::Stay;
        };
        let runs = run.state == State::Running;
        match key {
            'x' if runs => Act::Stop(run.id.clone()),
            'p' if self.viewed.is_some() && runs => Act::Pause(run.id.clone()),
            'p' if self.viewed.is_some() && run.resumable => Act::Resume(run.id.clone()),
            's' if !run.script.is_empty() => {
                self.form = Some(SaveForm::new(run));
                Act::Stay
            }
            _ => Act::Stay,
        }
    }

    /// Whether `key` closes the panel; else it moves in it.
    fn moves(&mut self, key: Key, runs: &[Seen]) -> bool {
        if let Some(run) = self.viewed_in(runs) {
            return self.run_key(key, run, runs.len() > 1);
        }
        let at = self.chosen(runs);
        match key {
            Key::Esc | Key::CtrlC => return true,
            Key::Up => self.select(runs, at.saturating_sub(1)),
            Key::Down => self.select(runs, at + 1),
            Key::Enter => {
                if let Some(run) = runs.get(at) {
                    self.show(&run.id);
                }
            }
            _ => {}
        }
        false
    }

    /// Takes `key` in the view of `run`, which the list holds with others or alone, or in that of
    /// its open agent, and says whether it closes the panel. Right or Enter moves from a phase to
    /// its agents, and Esc or Left one level back (wb-d-phases, right and right-left; wb-w-detail,
    /// enter and enter-escape).
    fn run_key(&mut self, key: Key, run: &Seen, among_others: bool) -> bool {
        let back = matches!(key, Key::Esc | Key::Left);
        if key == Key::CtrlC {
            return true;
        }
        if let Some(opened) = &mut self.opened {
            match back {
                true => self.opened = None,
                false => opened.key(key),
            }
            return false;
        }
        let phases = groups(run);
        let (phase, chosen) = self.chosen_in(run, &phases);
        let agents = phases.get(phase).map(|group| self.shown(group));
        let agents = agents.unwrap_or_default();
        match (key, chosen) {
            (_, Some(_)) if back => {
                (self.phase, self.agent, self.only) = (phase, None, None);
            }
            (_, None) if back && among_others => self.viewed = None,
            (_, None) if back => return true,
            (Key::Up, None) => self.phase = phase.saturating_sub(1),
            (Key::Down, None) if phase + 1 < phases.len() => self.phase = phase + 1,
            (Key::Enter | Key::Right, None) => self.choose(run, agents.first()),
            (Key::Up, Some(at)) => self.choose(run, agents.get(at.saturating_sub(1))),
            (Key::Down, Some(at)) => self.choose(run, agents.get(at + 1)),
            (Key::Enter, Some(at)) if at < agents.len() => {
                self.choose(run, agents.get(at));
                self.opened = Some(Box::default());
            }
            _ => {}
        }
        false
    }

    fn chosen(&self, runs: &[Seen]) -> usize {
        let id = self.selected.as_deref();
        runs.iter()
            .position(|run| Some(run.id.as_str()) == id)
            .unwrap_or(0)
    }

    fn select(&mut self, runs: &[Seen], at: usize) {
        if let Some(run) = runs.get(at) {
            self.selected = Some(run.id.clone());
        }
    }

    /// The panel's rows on a screen of this size: what waits for it to close, then the panel from
    /// its upper rule down. `model` is the Model of an agent that has none of its own yet.
    pub(super) fn rows(
        &self,
        live: &[Seen],
        model: &str,
        width: usize,
        height: usize,
    ) -> Vec<String> {
        let runs = listed(live, &self.recorded);
        let viewed = self.viewed_in(&runs);
        let panel = match (&self.form, viewed, &self.opened, self.open_agent(&runs)) {
            (Some(form), ..) => form.rows(width).0,
            (None, _, Some(opened), Some((_, agent))) => {
                opened.rows(agent, model, self.still, (width, height))
            }
            (None, Some(run), ..) => {
                let phases = groups(run);
                let chosen = self.chosen_in(run, &phases);
                let shown = phases.get(chosen.0).map(|group| self.shown(group));
                view_rows(
                    run,
                    &phases,
                    chosen,
                    (&shown.unwrap_or_default(), self.only),
                    runs.len() > 1,
                    model,
                    (width, height),
                )
            }
            (None, None, ..) => list_rows(&runs, self.chosen(&runs), width, height),
        };
        // chunk-7efwbsvy.js `jF`.
        let waiting = match self.waiting {
            0 => None,
            1 => Some("Background update".to_owned()),
            count => Some(format!("{count} background updates")),
        };
        let waiting = waiting.map(|what| format!("{what} waiting while this panel is open"));
        let rows = waiting.into_iter().chain(panel);
        // The classic renderer would go on with a wider row on the next one of the terminal.
        rows.map(|mut row| {
            printable::visible(&mut row);
            view::cut(&row, width)
        })
        .collect()
    }

    /// The cell of the form's cursor among the panel's rows.
    pub(super) fn cursor(&self, width: usize) -> Option<(usize, usize)> {
        let (row, column) = self.form.as_ref()?.rows(width).1;
        Some((row + usize::from(self.waiting > 0), column))
    }
}

/// The panel's last row: the keys that do something, by what each does. Where they do not fit, the
/// first ones the reference leaves out go (chunk-s7w16ns0.js, `Ze`).
fn footer<const N: usize>(hints: [(&str, bool, &str); N], width: usize) -> String {
    let mut hints: Vec<_> = hints.into_iter().filter(|(_, does, _)| *does).collect();
    let text = |hints: &[(&str, bool, &str)]| {
        let hints: Vec<&str> = hints.iter().map(|(.., hint)| *hint).collect();
        hints.join(" · ")
    };
    for key in ["up", "enter", "s", "f", "p", "r"] {
        if wrap::cells(&text(&hints)) >= width {
            hints.retain(|(of, ..)| *of != key);
        }
    }
    format!("  {}", text(&hints))
}

fn list_rows(runs: &[Seen], chosen: usize, width: usize, height: usize) -> Vec<String> {
    let mut rows = vec!["▔".repeat(width), "  Dynamic workflows".into()];
    if runs.is_empty() {
        rows.extend(
            [
                "",
                "  No dynamic workflows yet",
                "  Ask Ryuzi to run a workflow and it shows here",
                "",
                "  Esc to close",
            ]
            .map(str::to_owned),
        );
        return rows;
    }
    let running = runs
        .iter()
        .filter(|run| run.state == State::Running)
        .count();
    let counts: Vec<String> = [(running, "running"), (runs.len() - running, "completed")]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| format!("{count} {word}"))
        .collect();
    rows.push(format!("  {}", counts.join(" · ")));
    rows.push(String::new());
    let names: Vec<String> = runs.iter().map(|run| one_line(&run.name)).collect();
    let widest = names.iter().map(|name| wrap::cells(name)).max();
    let column = widest.unwrap_or_default().min(NAME);
    // The rows around the list, and the header above the panel.
    let room = height.saturating_sub(10).max(1);
    let first = (chosen + 1).saturating_sub(room);
    for (at, (run, name)) in runs.iter().zip(&names).enumerate().skip(first).take(room) {
        let pointer = if at == chosen { glyphs().pointer } else { " " };
        let mark = match run.state {
            State::Running => "●",
            State::Completed => glyphs().tick,
            State::Failed | State::Stopped => glyphs().cross,
            State::Paused => glyphs().circle,
        };
        let name = padded(&view::cut(name, column), column);
        let mut row = format!("  {pointer} {mark} {name}   {}", duration(run.took));
        if run.total > 0 {
            row.push_str(&format!(" · {}", agents(run.total)));
        }
        if run.tokens > 0 {
            row.push_str(&format!(" · {}", tokens(run.tokens)));
        }
        rows.push(view::cut(&row, width.saturating_sub(2)));
    }
    rows.push(String::new());
    let run = &runs[chosen];
    rows.push(footer(
        [
            ("up", true, "↑/↓ to navigate"),
            ("x", run.state == State::Running, "x to stop"),
            ("p", false, ""),
            ("s", !run.script.is_empty(), "s to save"),
            ("enter", true, "Enter to view"),
            ("escape", true, "Esc to close"),
        ],
        width,
    ));
    rows
}

/// A phase of a run's view: its title and its agents.
struct Group<'a> {
    title: String,
    agents: Vec<&'a SeenAgent>,
}

/// The phases of `run` (chunk-fj0nb138.js `EVi`): those its meta names, each with the first phase
/// left that ran an agent under a like title, and then the others that ran one, its agents
/// outside every phase first.
fn groups(run: &Seen) -> Vec<Group<'_>> {
    let of = |title: Option<&str>| {
        let agents = run.agents.iter();
        agents
            .filter(|agent| agent.phase.as_deref() == title)
            .collect::<Vec<_>>()
    };
    let titled = |title: &str, agents| Group {
        title: title.to_owned(),
        agents,
    };
    let mut ran: Vec<Group> = Vec::new();
    if run.agents.iter().any(|agent| agent.phase.is_some()) {
        ran.push(titled("Phase 0", of(None)));
        ran.extend((run.phases.iter()).map(|phase| titled(&phase.title, of(Some(&phase.title)))));
        ran.retain(|group| !group.agents.is_empty());
    }
    let mut groups: Vec<Group> = Vec::new();
    for phase in run.phases.iter().filter(|phase| phase.declared) {
        let like = ran.iter().position(|ran| alike(&phase.title, &ran.title));
        groups.push(match like {
            Some(at) => ran.remove(at),
            None => titled(&phase.title, Vec::new()),
        });
    }
    groups.append(&mut ran);
    if groups.is_empty() && !run.agents.is_empty() {
        groups.push(titled("Agents", run.agents.iter().collect()));
    }
    groups
}

/// The place of `agent` among those of `run`, which holds it.
fn place(run: &Seen, agent: &SeenAgent) -> Option<usize> {
    (run.agents.iter()).position(|other| std::ptr::eq(other, agent))
}

/// Whether two titles name one phase: they are the same but for case and the space around them,
/// or one begins with the other.
fn alike(one: &str, other: &str) -> bool {
    let [one, other] = [one, other].map(|title| title.trim().to_lowercase());
    match one.is_empty() || other.is_empty() {
        true => one == other,
        false => one.starts_with(&other) || other.starts_with(&one),
    }
}

/// The word for an agent's state, as the filter names it.
fn state_name(standing: Standing) -> &'static str {
    match standing {
        Standing::Queued => "queued",
        Standing::Running => "running",
        Standing::Done => "completed",
        Standing::Failed => "failed",
        Standing::Skipped => "skipped",
        Standing::Stopped => "stopped",
    }
}

/// The view of `run` with its phases `groups`: the chosen phase and, while its agents have the
/// keys, the chosen one of those `shown`, which are the ones of the state `only` or all.
fn view_rows(
    run: &Seen,
    groups: &[Group],
    (chosen, agent): (usize, Option<usize>),
    (shown, only): (&[&SeenAgent], Option<Standing>),
    among_others: bool,
    model: &str,
    (width, height): (usize, usize),
) -> Vec<String> {
    let close = if among_others || agent.is_some() {
        "Esc to go back"
    } else {
        "Esc to close"
    };
    let mut rows = vec!["▔".repeat(width)];
    let runs = run.state == State::Running;
    let viewable = (groups.get(chosen)).is_some_and(|group| !group.agents.is_empty());
    let agent_runs = agent
        .and_then(|at| shown.get(at))
        .is_some_and(|agent| agent.standing == Standing::Running);
    let stop = match width < 40 || agent.is_some() {
        true => "x to stop",
        false => "x to stop workflow",
    };
    let filter = only.map_or_else(
        || "f to filter".to_owned(),
        |only| format!("f to filter ({})", state_name(only)),
    );
    let pause = match runs {
        true => "p to pause",
        false => "p to resume",
    };
    let footer = footer(
        [
            ("up", !groups.is_empty(), "↑/↓ to navigate"),
            ("x", if agent.is_some() { agent_runs } else { runs }, stop),
            ("r", agent_runs, "r to restart"),
            ("p", runs || run.resumable, pause),
            ("f", agent.is_some(), &filter),
            ("s", !run.script.is_empty(), "s to save"),
            // A phase that ran no agent yet has none to view.
            ("enter", viewable, "Enter to view"),
            ("escape", true, close),
        ],
        width,
    );
    if groups.is_empty() {
        rows.push("  No agents yet.".into());
        rows.resize(height.saturating_sub(8).max(3), String::new());
        rows.push(footer);
        return rows;
    }
    let inside = width.saturating_sub(2);
    let ended = match run.state {
        State::Running => "",
        State::Completed => " · done",
        State::Failed => " · failed",
        State::Stopped => " · stopped",
        State::Paused => " · paused",
    };
    // The agents of the phases the view shows (chunk-fj0nb138.js `RVi`).
    let completed = |group: &Group| {
        let done = group.agents.iter().filter(|a| a.standing == Standing::Done);
        done.count()
    };
    let all = groups.iter().map(|group| group.agents.len()).sum();
    let status = format!(
        "{}/{} · {}{ended}",
        groups.iter().map(completed).sum::<usize>(),
        agents(run.total.max(all)),
        elapsed(run.took)
    );
    let room = inside.saturating_sub(2 + 2 + wrap::cells(&status));
    let description = view::cut(&one_line(&run.description), room);
    let gap = inside.saturating_sub(2 + wrap::cells(&description) + wrap::cells(&status));
    rows.push(view::cut(&format!("  {}", one_line(&run.name)), inside));
    rows.push(format!("  {description}{}{status}", " ".repeat(gap)));
    rows.push(String::new());

    // The phases at the left, as wide as their titles need.
    let count = |group: &Group| match group.agents.len() {
        0 => String::new(),
        all => format!("{}/{all}", completed(group)),
    };
    // Each phase's title, and the cells its row needs beside it: the pointer, its mark and the
    // agents that completed.
    let phases: Vec<(String, String, usize)> = (groups.iter().enumerate())
        .map(|(at, group)| {
            let count = match count(group) {
                count if count.is_empty() => count,
                count => format!(" {count}"),
            };
            let beside = 3 + wrap::cells(&mark(group, at)) + count.len();
            (one_line(&group.title), count, beside)
        })
        .collect();
    let widest = (phases.iter())
        .map(|(title, _, beside)| wrap::cells(title) + beside)
        .max();
    let titles = (widest.unwrap_or_default().clamp(PHASE.0, PHASE.1))
        .min(width.saturating_sub(35))
        .max(12);
    let left = titles + 2;
    let right = inside.saturating_sub(5 + left);
    let group = &groups[chosen];
    let count = match only {
        Some(only) => format!("showing {} {}", shown.len(), state_name(only)),
        None => agents(shown.len()),
    };
    let heading = format!(" {} · {count} ", one_line(&group.title));
    let heading = view::cut(&heading, right.saturating_sub(1));
    rows.push(format!(
        "  ╭{}┬{heading}{}╮",
        filled(" Phases ", left),
        "─".repeat(right.saturating_sub(wrap::cells(&heading)))
    ));

    // The rows around the two panes, and the header above the panel.
    let body = height.saturating_sub(11).max(1);
    let around = |chosen: usize, all: usize| {
        let from = chosen.saturating_sub(body / 2);
        from.min(all.saturating_sub(body))
    };
    let from = around(chosen, groups.len());
    let first = around(agent.unwrap_or_default(), shown.len());
    let labels = shown.iter().map(|a| wrap::cells(&one_line(&a.label)));
    let column = labels.max().unwrap_or_default().clamp(LABEL.0, LABEL.1);
    for at in 0..body {
        let phase = match phases.get(from + at) {
            Some((title, count, beside)) => {
                let at = from + at;
                let pointer = pointer(at == chosen && agent.is_none());
                let room = titles.saturating_sub(*beside);
                let title = padded(&view::cut(title, room), room);
                format!(" {pointer} {} {title}{count} ", mark(&groups[at], at))
            }
            None => String::new(),
        };
        let row = match (shown.get(first + at), only) {
            (Some(one), _) => agent_row(one, agent == Some(first + at), column, model, right),
            (None, _) if at > 0 || !shown.is_empty() => String::new(),
            (None, Some(only)) => format!(" No {} agents", state_name(only)),
            (None, None) => " Not started yet".into(),
        };
        rows.push(format!(
            "  │{}│{}│",
            padded(&view::cut(&phase, left), left),
            padded(&view::cut(&row, right), right)
        ));
    }
    rows.push(format!(
        "  ╰{}┴{}╯",
        lower(from, body, phases.len(), left),
        lower(first, body, shown.len(), right)
    ));
    rows.push(String::new());
    rows.push(footer);
    rows
}

/// The row that names `keys`, the last of them how to leave. Where `width` cells do not hold them
/// all, those before the last are left out from the end.
fn hint(mut keys: Vec<&str>, width: usize) -> String {
    while keys.len() > 1 && wrap::cells(&keys.join(" · ")) + 2 > width {
        keys.remove(keys.len() - 2);
    }
    format!("  {}", keys.join(" · "))
}

/// The pointer at a `chosen` row, or the cell it takes.
fn pointer(chosen: bool) -> &'static str {
    match chosen {
        true => glyphs().pointer,
        false => " ",
    }
}

/// What a phase shows before its title: that all its agents completed, that one failed or was
/// stopped alone, or its number while neither holds.
fn mark(group: &Group, at: usize) -> String {
    let agents = &group.agents;
    let fell = |a: &&SeenAgent| matches!(a.standing, Standing::Failed | Standing::Skipped);
    let failed = agents.iter().any(fell);
    let settled = agents
        .iter()
        .all(|a| a.standing == Standing::Done || fell(a));
    match () {
        _ if agents.is_empty() || !settled => (at + 1).to_string(),
        _ if failed => glyphs().cross.into(),
        _ => glyphs().tick.into(),
    }
}

/// The effort `level` as a row names it.
fn effort_name(level: &str) -> String {
    format!("{} effort", one_line(level))
}

/// An agent's row in the pane of `room` cells, its label in a column of `column` cells, with the
/// pointer when it is `chosen`.
fn agent_row(agent: &SeenAgent, chosen: bool, column: usize, model: &str, room: usize) -> String {
    let (mark, word) = match agent.standing {
        Standing::Queued => ("◌", Some("queued")),
        Standing::Running => ("●", None),
        Standing::Done => (glyphs().tick, None),
        Standing::Failed => (glyphs().cross, Some("failed")),
        Standing::Skipped => (glyphs().cross, Some("skipped")),
        Standing::Stopped => ("◌", Some("stopped")),
    };
    let label = padded(&view::cut(&one_line(&agent.label), column), column);
    let model = model_name(agent.model.as_deref().unwrap_or(model));
    let mut row = format!(" {}{mark} {label} {model}", pointer(chosen));
    // Whole seconds, not rounded.
    let idle = Duration::from_secs(agent.idle.as_secs());
    let told = [
        agent.effort.as_deref().map(effort_name),
        agent.isolated.then(|| "worktree".to_owned()),
        agent.tokens.map(tokens),
        (idle >= IDLE).then(|| format!("idle {}", duration(idle))),
        word.map(str::to_owned),
    ];
    for part in told.into_iter().flatten() {
        row.push_str(&format!(" · {part}"));
    }
    let Some(time) = agent.time.map(elapsed) else {
        return row;
    };
    let room = room.saturating_sub(wrap::cells(&time) + 1);
    let row = view::cut(&row, room.saturating_sub(1));
    format!("{}{time} ", padded(&row, room))
}

/// The lower border of a pane of `room` cells that shows `body` of its `all` rows, those `from`
/// on; it says which when they are not all.
fn lower(from: usize, body: usize, all: usize, room: usize) -> String {
    if all <= body {
        return "─".repeat(room);
    }
    let to = from + body;
    let above = if from > 0 { "↑" } else { " " };
    let below = if to < all { "↓" } else { " " };
    let shown = format!(" {above} {}–{to} of {all} {below} ", from + 1);
    let shown = view::cut(&shown, room);
    format!(
        "{}{shown}",
        "─".repeat(room.saturating_sub(wrap::cells(&shown)))
    )
}

/// `text` followed by the spaces that fill `cells` cells.
fn padded(text: &str, cells: usize) -> String {
    let pad = " ".repeat(cells.saturating_sub(wrap::cells(text)));
    format!("{text}{pad}")
}

/// `title` at the head of a rule of `cells` cells.
fn filled(title: &str, cells: usize) -> String {
    let title = view::cut(title, cells);
    let rule = "─".repeat(cells.saturating_sub(wrap::cells(&title)));
    format!("{title}{rule}")
}

fn agents(count: usize) -> String {
    let noun = if count == 1 { "agent" } else { "agents" };
    format!("{count} {noun}")
}

fn tokens(count: u64) -> String {
    format!(
        "{} tokens",
        super::workflows::thousands(count).replace(".0", "")
    )
}

fn elapsed(time: Duration) -> String {
    super::workflows::elapsed(time)
}
