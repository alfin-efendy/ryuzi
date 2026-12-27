//! The /workflows panel (F12 R71; ticket 32): the list of the Session's workflow runs, the view of
//! one run's phases and agents (fixtures/background/workflow-browser-120x40.json) and that of one
//! of its agents ([`agent`]). The reference's actions on a run or an agent (stop, pause, restart,
//! filter, save) are not built, so the panel offers none of them.

use super::super::background_panel::model_name;
use super::super::glyphs::glyphs;
use super::super::printable;
use super::workflow_review::one_line;
use super::*;
use crate::application::tools::workflow::{records, Seen, SeenAgent, Standing, State};
use std::path::Path;

mod agent;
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

#[derive(Default)]
pub(super) struct Browser {
    /// The runs the Session kept, as they were when the panel opened: the newest first.
    recorded: Vec<Seen>,
    /// The chosen run of the list, by its ID; none is the first.
    selected: Option<String>,
    /// The run whose view is open, by its ID.
    viewed: Option<String>,
    /// The chosen phase of the view.
    phase: usize,
    /// The chosen agent, by its place among the run's, while the agents of its phase have the
    /// keys: without one the phases have them.
    agent: Option<usize>,
    /// The view of the chosen agent, once Enter opened it.
    opened: Option<Box<agent::Opened>>,
    /// How many updates wait for the panel to close.
    pub(super) waiting: usize,
    /// A Turn ran when the panel opened, so that closing it leaves a notice.
    pub(super) mid_turn: bool,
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
    /// how many updates wait for the panel to close. Whether that opened a view or changed how
    /// many wait.
    pub(super) fn follow(&mut self, live: &[Seen], waiting: usize) -> bool {
        let mut changed = std::mem::replace(&mut self.waiting, waiting) != waiting;
        let runs = listed(live, &self.recorded);
        if let [only] = runs.as_slice() {
            if self.viewed.as_ref() != Some(&only.id) {
                self.show(&only.id);
                changed = true;
            }
        }
        // A resumed run starts over, without the agents it has not called again yet.
        let agents = self.viewed_in(&runs).map_or(0, |run| run.agents.len());
        if self.agent.is_some_and(|agent| agent >= agents) {
            (self.agent, self.opened) = (None, None);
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
        (self.phase, self.agent, self.opened) = (0, None, None);
    }

    /// The agent whose view is open, and its run, one of `runs`.
    fn open_agent<'a>(&self, runs: &'a [Seen]) -> Option<(&'a Seen, &'a SeenAgent)> {
        self.opened.as_ref()?;
        let run = self.viewed_in(runs)?;
        Some((run, run.agents.get(self.agent?)?))
    }

    /// The chosen phase among the `phases` of `run`, and the chosen one of its agents while they
    /// have the keys.
    fn chosen_in(&self, run: &Seen, phases: &[Group]) -> (usize, Option<usize>) {
        let chosen = self.agent.and_then(|at| run.agents.get(at));
        let among = |group: &Group| {
            let mut agents = group.agents.iter();
            agents.position(|agent| chosen.is_some_and(|chosen| std::ptr::eq(*agent, chosen)))
        };
        let mut phased = phases.iter().enumerate();
        phased
            .find_map(|(phase, group)| Some((phase, Some(among(group)?))))
            .unwrap_or_else(|| (self.phase.min(phases.len().saturating_sub(1)), None))
    }

    /// Gives the keys to the agents of `run`, `agent` the chosen one; without one nothing changes.
    fn choose(&mut self, run: &Seen, agent: Option<&&SeenAgent>) {
        let place = |agent: &&SeenAgent| {
            let mut agents = run.agents.iter();
            agents.position(|other| std::ptr::eq(other, *agent))
        };
        self.agent = agent.and_then(place).or(self.agent);
    }

    /// Opens the view of the run `id`, chosen in the list too, so that Esc goes back to its row.
    pub(super) fn view(&mut self, id: &str) {
        self.selected = Some(id.to_owned());
        self.show(id);
    }

    /// Whether Esc goes one level back and not out of the panel.
    pub(super) fn goes_back(&self, live: &[Seen]) -> bool {
        self.agent.is_some() || self.viewed.is_some() && listed(live, &self.recorded).len() > 1
    }

    /// Takes `key`, and says whether it closes the panel.
    pub(super) fn key(&mut self, key: Key, live: &[Seen]) -> bool {
        let runs = listed(live, &self.recorded);
        if let Some(run) = self.viewed_in(&runs) {
            return self.run_key(key, run, runs.len() > 1);
        }
        let at = self.chosen(&runs);
        match key {
            Key::Esc | Key::CtrlC => return true,
            Key::Up => self.select(&runs, at.saturating_sub(1)),
            Key::Down => self.select(&runs, at + 1),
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
        let agents = phases.get(phase).map_or(&[][..], |group| &group.agents);
        match (key, chosen) {
            (_, Some(_)) if back => (self.phase, self.agent) = (phase, None),
            (_, None) if back && among_others => self.viewed = None,
            (_, None) if back => return true,
            (Key::Up, None) => self.phase = phase.saturating_sub(1),
            (Key::Down, None) if phase + 1 < phases.len() => self.phase = phase + 1,
            (Key::Enter | Key::Right, None) => self.choose(run, agents.first()),
            (Key::Up, Some(at)) => self.choose(run, agents.get(at.saturating_sub(1))),
            (Key::Down, Some(at)) => self.choose(run, agents.get(at + 1)),
            (Key::Enter, Some(_)) => self.opened = Some(Box::default()),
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
        let panel = match (self.viewed_in(&runs), &self.opened, self.open_agent(&runs)) {
            (_, Some(opened), Some((_, agent))) => {
                opened.rows(agent, model, self.still, (width, height))
            }
            (Some(run), ..) => {
                let phases = groups(run);
                let chosen = self.chosen_in(run, &phases);
                view_rows(run, &phases, chosen, runs.len() > 1, model, (width, height))
            }
            (None, ..) => list_rows(&runs, self.chosen(&runs), width, height),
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
    let keys = vec!["↑/↓ to navigate", "Enter to view", "Esc to close"];
    rows.push(hint(keys, width));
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

/// Whether two titles name one phase: they are the same but for case and the space around them,
/// or one begins with the other.
fn alike(one: &str, other: &str) -> bool {
    let [one, other] = [one, other].map(|title| title.trim().to_lowercase());
    match one.is_empty() || other.is_empty() {
        true => one == other,
        false => one.starts_with(&other) || other.starts_with(&one),
    }
}

/// The view of `run` with its phases `groups`: the chosen phase and, while its agents have the
/// keys, the chosen one of them.
fn view_rows(
    run: &Seen,
    groups: &[Group],
    (chosen, agent): (usize, Option<usize>),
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
    if groups.is_empty() {
        rows.push("  No agents yet.".into());
        rows.resize(height.saturating_sub(8).max(3), String::new());
        rows.push(format!("  {close}"));
        return rows;
    }
    let inside = width.saturating_sub(2);
    let ended = match run.state {
        State::Running => "",
        State::Completed => " · done",
        State::Failed => " · failed",
        State::Stopped => " · stopped",
    };
    // The agents of the phases the view shows (chunk-fj0nb138.js `RVi`).
    let completed = |group: &Group| {
        let done = group.agents.iter().filter(|a| a.standing == Standing::Done);
        done.count()
    };
    let shown = groups.iter().map(|group| group.agents.len()).sum();
    let status = format!(
        "{}/{} · {}{ended}",
        groups.iter().map(completed).sum::<usize>(),
        agents(run.total.max(shown)),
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
    let heading = format!(
        " {} · {} ",
        one_line(&group.title),
        agents(group.agents.len())
    );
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
    let first = around(agent.unwrap_or_default(), group.agents.len());
    let labels = group
        .agents
        .iter()
        .map(|a| wrap::cells(&one_line(&a.label)));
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
        let row = match group.agents.get(first + at) {
            Some(one) => agent_row(one, agent == Some(first + at), column, model, right),
            None if at == 0 && group.agents.is_empty() => " Not started yet".into(),
            None => String::new(),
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
        lower(first, body, group.agents.len(), right)
    ));
    rows.push(String::new());
    let mut keys = vec!["↑/↓ to navigate", close];
    // A phase that ran no agent yet has none to view.
    if !group.agents.is_empty() {
        keys.insert(1, "Enter to view");
    }
    rows.push(hint(keys, width));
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

/// What a phase shows before its title: that all its agents completed, that one failed, or its
/// number while neither holds.
fn mark(group: &Group, at: usize) -> String {
    let agents = &group.agents;
    let settled = |a: &&SeenAgent| matches!(a.standing, Standing::Done | Standing::Failed);
    let failed = agents.iter().any(|a| a.standing == Standing::Failed);
    match () {
        _ if agents.is_empty() || !agents.iter().all(settled) => (at + 1).to_string(),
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
