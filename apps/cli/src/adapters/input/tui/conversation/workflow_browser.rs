//! The /workflows panel (F12 R71; ticket 32): the list of the Session's workflow runs and the
//! view of one run's phases and agents (fixtures/background/workflow-browser-120x40.json). The
//! reference's actions on a run or an agent (stop, pause, restart, filter, save, view an agent)
//! are not built, so the panel offers none of them.

use super::super::background_panel::model_name;
use super::super::glyphs::glyphs;
use super::workflow_review::one_line;
use super::*;
use crate::application::tools::workflow::{records, Seen, SeenAgent, Standing, State};
use std::path::Path;

#[cfg(test)]
mod tests;

/// The widest a run's name is in the list, and an agent's label and a phase's title in a run's
/// view; the narrowest the column of the labels and that of the phases are.
const NAME: usize = 50;
const LABEL: (usize, usize) = (12, 40);
const PHASE: usize = 26;
const PHASES: usize = 16;
/// How long the notice of a panel closed while a Turn ran stays.
pub(super) const DISMISSED: Duration = Duration::from_secs(8);

#[derive(Default)]
pub(super) struct Browser {
    /// The runs the Session kept, as they were when the panel opened: the newest first.
    recorded: Vec<Seen>,
    /// The chosen run of the list, by its ID; none is the first.
    selected: Option<String>,
    /// The run whose view is open, and whether it was opened from the list.
    viewed: Option<(String, bool)>,
    /// The chosen phase of the view.
    phase: usize,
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

/// The runs whose snapshots are in `folder`, the last launched first.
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
            let run = records::recorded(&text)?;
            let started = serde_json::from_str::<serde_json::Value>(&text).ok()?;
            Some((started["startTime"].as_u64().unwrap_or_default(), run))
        })
        .collect();
    runs.sort_by_key(|(started, _)| std::cmp::Reverse(*started));
    runs.into_iter().map(|(_, run)| run).collect()
}

impl Browser {
    /// The panel of the `live` runs and of those kept in `folder`. The only run there is opens
    /// at once.
    pub(super) fn open(live: &[Seen], folder: Option<&Path>) -> Browser {
        let recorded = folder.map(kept).unwrap_or_default();
        let viewed = match listed(live, &recorded).as_slice() {
            [only] => Some((only.id.clone(), false)),
            _ => None,
        };
        Browser {
            recorded,
            viewed,
            ..Browser::default()
        }
    }

    /// Whether Esc goes back to the list and not out of the panel.
    pub(super) fn goes_back(&self) -> bool {
        self.viewed.as_ref().is_some_and(|(_, listed)| *listed)
    }

    /// Takes `key`, and says whether it closes the panel.
    pub(super) fn key(&mut self, key: Key, live: &[Seen]) -> bool {
        let runs = listed(live, &self.recorded);
        if let Some((id, from_list)) = &self.viewed {
            let phases = runs
                .iter()
                .find(|run| run.id == *id)
                .map_or(0, |run| groups(run).len());
            match key {
                Key::CtrlC => return true,
                Key::Esc | Key::Left if !from_list => return true,
                Key::Esc | Key::Left => self.viewed = None,
                Key::Up => self.phase = self.phase.saturating_sub(1),
                Key::Down if self.phase + 1 < phases => self.phase += 1,
                _ => {}
            }
            return false;
        }
        let at = self.chosen(&runs);
        match key {
            Key::Esc | Key::CtrlC => return true,
            Key::Up => self.select(&runs, at.saturating_sub(1)),
            Key::Down => self.select(&runs, at + 1),
            Key::Enter => {
                if let Some(run) = runs.get(at) {
                    self.viewed = Some((run.id.clone(), true));
                    self.phase = 0;
                }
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

    /// The panel's rows, from its upper rule down, on a screen of this size. `model` is the
    /// Model of an agent that has none of its own yet.
    pub(super) fn rows(
        &self,
        live: &[Seen],
        model: &str,
        width: usize,
        height: usize,
    ) -> Vec<String> {
        let runs = listed(live, &self.recorded);
        let viewed = self.viewed.as_ref().and_then(|(id, from_list)| {
            let run = runs.iter().find(|run| run.id == *id)?;
            Some((run, *from_list))
        });
        match viewed {
            Some((run, from_list)) => view_rows(run, self.phase, from_list, model, width, height),
            None => list_rows(&runs, self.chosen(&runs), width, height),
        }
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
        let mut row = format!("  {pointer} {mark} {name}   {}", elapsed(run.took));
        if run.total > 0 {
            row.push_str(&format!(" · {}", agents(run.total)));
        }
        if run.tokens > 0 {
            row.push_str(&format!(" · {}", tokens(run.tokens)));
        }
        rows.push(view::cut(&row, width.saturating_sub(2)));
    }
    rows.push(String::new());
    rows.push("  ↑/↓ to navigate · Enter to view · Esc to close".into());
    rows
}

/// A phase of a run's view: its title and its agents.
struct Group<'a> {
    title: String,
    agents: Vec<&'a SeenAgent>,
}

/// The phases of `run`, then its agents outside every phase.
fn groups(run: &Seen) -> Vec<Group<'_>> {
    let of = |title: Option<&str>| {
        let agents = run.agents.iter();
        agents
            .filter(|agent| agent.phase.as_deref() == title)
            .collect()
    };
    let mut groups: Vec<Group> = run
        .phases
        .iter()
        .map(|title| Group {
            title: title.clone(),
            agents: of(Some(title)),
        })
        .collect();
    let loose: Vec<&SeenAgent> = of(None);
    if !loose.is_empty() {
        let title = if groups.is_empty() {
            "Agents"
        } else {
            "Phase 0"
        };
        groups.push(Group {
            title: title.into(),
            agents: loose,
        });
    }
    groups
}

fn view_rows(
    run: &Seen,
    chosen: usize,
    from_list: bool,
    model: &str,
    width: usize,
    height: usize,
) -> Vec<String> {
    let close = if from_list {
        "Esc to go back"
    } else {
        "Esc to close"
    };
    let mut rows = vec!["▔".repeat(width)];
    let groups = groups(run);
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
    let status = format!(
        "{}/{} · {}{ended}",
        run.done,
        agents(run.total),
        elapsed(run.took)
    );
    let room = inside.saturating_sub(2 + 2 + wrap::cells(&status));
    let description = view::cut(&one_line(&run.description), room);
    let gap = inside.saturating_sub(2 + wrap::cells(&description) + wrap::cells(&status));
    rows.push(view::cut(&format!("  {}", one_line(&run.name)), inside));
    rows.push(format!("  {description}{}{status}", " ".repeat(gap)));
    rows.push(String::new());

    // The phases at the left, as wide as their titles need.
    let chosen = chosen.min(groups.len() - 1);
    let count = |group: &Group| {
        let done = group.agents.iter().filter(|a| a.standing == Standing::Done);
        match group.agents.len() {
            0 => String::new(),
            all => format!("{}/{all}", done.count()),
        }
    };
    let phases: Vec<(String, String)> = groups
        .iter()
        .map(|group| (view::cut(&one_line(&group.title), PHASE), count(group)))
        .collect();
    let left = phases
        .iter()
        .map(|(title, count)| 5 + wrap::cells(title) + 1 + count.len() + 1)
        .max()
        .unwrap_or_default()
        .max(PHASES)
        .min(inside.saturating_sub(5) / 2);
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
    let labels = group
        .agents
        .iter()
        .map(|a| wrap::cells(&one_line(&a.label)));
    let column = labels.max().unwrap_or_default().clamp(LABEL.0, LABEL.1);
    for at in 0..body {
        let phase =
            (phases.get(at).zip(groups.get(at))).map_or_else(String::new, |(cell, group)| {
                let (title, count) = cell;
                let pointer = if at == chosen { glyphs().pointer } else { " " };
                let mark = mark(group, at);
                let used = 5 + wrap::cells(title) + count.len() + 1;
                let gap = " ".repeat(left.saturating_sub(used));
                format!(" {pointer} {mark} {title}{gap}{count} ")
            });
        let agent = match group.agents.get(at) {
            Some(agent) => agent_row(agent, column, model, right),
            None if at == 0 && group.agents.is_empty() => " Not started yet".into(),
            None => String::new(),
        };
        rows.push(format!(
            "  │{}│{}│",
            padded(&view::cut(&phase, left), left),
            padded(&view::cut(&agent, right), right)
        ));
    }
    let more = match group.agents.len() {
        all if all > body => format!("   1–{body} of {all} ↓ "),
        _ => String::new(),
    };
    let rule = "─".repeat(right.saturating_sub(wrap::cells(&more)));
    rows.push(format!("  ╰{}┴{rule}{more}╯", "─".repeat(left)));
    rows.push(String::new());
    rows.push(format!("  ↑/↓ to navigate · {close}"));
    rows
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

/// An agent's row in the pane of `room` cells, its label in a column of `column` cells.
fn agent_row(agent: &SeenAgent, column: usize, model: &str, room: usize) -> String {
    let (mark, word) = match agent.standing {
        Standing::Queued => ("◌", Some("queued")),
        Standing::Running => ("●", None),
        Standing::Done => (glyphs().tick, None),
        Standing::Failed => (glyphs().cross, Some("failed")),
        Standing::Stopped => ("◌", Some("stopped")),
    };
    let label = padded(&view::cut(&one_line(&agent.label), column), column);
    let model = model_name(agent.model.as_deref().unwrap_or(model));
    let mut row = format!("  {mark} {label} {model}");
    if matches!(agent.standing, Standing::Done | Standing::Failed) {
        row.push_str(&format!(" · {}", tokens(agent.tokens)));
    }
    if let Some(word) = word {
        row.push_str(&format!(" · {word}"));
    }
    // One that waits or was stopped tells no time.
    if matches!(agent.standing, Standing::Queued | Standing::Stopped) {
        return row;
    }
    let time = elapsed(agent.time);
    let room = room.saturating_sub(wrap::cells(&time) + 1);
    let row = view::cut(&row, room.saturating_sub(1));
    format!("{}{time} ", padded(&row, room))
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
