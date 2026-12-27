//! The view of a run's agent (F12 R71; ADR 0098), opened from its row in the run's view: what it
//! runs on and how it stands, its task and its conversation. The conversation is read from the
//! journal its run keeps, so that a running agent, an ended one and one of an earlier process are
//! viewed alike, and laid out as the view of a directly started sub-agent lays out its own
//! ([`super::super::subagent_view`]).

use super::super::super::memory::moved;
use super::super::subagent_view::{Run, Viewed};
use super::*;
use crate::adapters::output::journal;
use crate::application::tools::workflow::agents;
use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::time::SystemTime;

#[cfg(test)]
mod tests;

/// A screen of fewer rows than this has none to spare above the view or for a gap in it.
const SHORT: usize = 16;

/// What the view was laid out from: the agent and where it stood, and the length and the time of
/// its conversation's file, when it had one.
#[derive(PartialEq, Eq)]
struct Source {
    id: Option<String>,
    standing: Standing,
    file: Option<(u64, Option<SystemTime>)>,
}

/// What the rows of the conversation depend on besides it: the columns, whether each call shows
/// in full, and whether the running call's rows count the last entry.
type Laying = (usize, bool, bool);

#[derive(Default)]
pub(in super::super) struct Opened {
    source: Option<Source>,
    viewed: Viewed,
    /// Whether there is a conversation to show.
    kept: bool,
    /// The type and the effort of the earlier run's agent whose saved result the call was given.
    earlier: (Option<String>, Option<String>),
    /// The first row of the conversation shown once the person scrolled up: else its end shows,
    /// also as it grows.
    from: Option<usize>,
    /// Ctrl+O shows each call and its result in full, as in the detailed transcript.
    expanded: bool,
    laid: RefCell<Option<(Laying, Vec<String>)>>,
    /// The rows of the conversation the last frame had room for, and the last first row.
    drawn: Cell<(usize, usize)>,
}

impl Opened {
    /// Takes a key that does not leave the view.
    pub(super) fn key(&mut self, key: Key) {
        if key == Key::CtrlO {
            self.expanded = !self.expanded;
            self.from = None;
            return;
        }
        let (page, last) = self.drawn.get();
        let at = moved(key, self.from.unwrap_or(last).min(last), page, last);
        self.from = (at < last).then_some(at);
    }

    /// The panel's rows for `agent` on a screen of this size, from the upper rule down. `model` is
    /// the Model of an agent that has none of its own yet.
    pub(super) fn rows(
        &self,
        agent: &SeenAgent,
        model: &str,
        still: bool,
        (width, height): (usize, usize),
    ) -> Vec<String> {
        let inside = width.saturating_sub(2);
        let (above, gap) = if height < SHORT { (1, 0) } else { (3, 1) };
        let all = height.saturating_sub(above);
        let label = view::cut(&format!("  {}", one_line(&agent.label)), inside);
        let mut rows = vec!["▔".repeat(width), label];
        let mut details = joined(self.details(agent, model), inside.saturating_sub(2));
        // Besides them: the rule, the label, the gap, the row under the conversation and the hint.
        details.truncate(all.saturating_sub(5 + gap).max(1));
        let room = all.saturating_sub(4 + gap + details.len()).max(1);
        rows.extend(details.iter().map(|row| format!("  {row}")));
        rows.resize(rows.len() + gap, String::new());
        let head = rows.len();

        let running = (self.viewed).running_rows(Instant::now(), width, self.expanded, still);
        let (running, counted) = running.map_or((Vec::new(), false), |(running, counted)| {
            let blank = [String::new()].into_iter();
            (blank.chain(running.rows).collect(), counted)
        });
        let laid = self.laid(width, counted);
        let total = laid.len() + running.len();
        let last = total.saturating_sub(room);
        let from = self.from.unwrap_or(last).min(last);
        self.drawn.set((room, last));
        let shown = laid.iter().chain(&running).skip(from).take(room);
        rows.extend(shown.cloned());
        rows.resize(head + room, String::new());
        rows.push(match last {
            0 => String::new(),
            _ => format!("  {}", lower(from, room, total, inside.saturating_sub(2))),
        });

        let mut keys = Vec::new();
        if last > 0 {
            keys.extend(["↑/↓ to scroll", "PgUp/PgDn", "Home/End"]);
        }
        if self.kept {
            keys.push(match self.expanded {
                false => "ctrl+o to expand",
                true => "ctrl+o to collapse",
            });
        }
        keys.push("Esc to go back");
        while keys.len() > 1 && wrap::cells(&keys.join(" · ")) + 2 > inside {
            keys.remove(keys.len() - 2);
        }
        rows.push(format!("  {}", keys.join(" · ")));
        rows
    }

    /// What the agent runs on and how it stands, as far as it is known.
    fn details(&self, agent: &SeenAgent, model: &str) -> Vec<String> {
        let standing = match agent.standing {
            Standing::Queued => "queued",
            Standing::Running => "running",
            Standing::Done => "done",
            Standing::Failed => "failed",
            Standing::Stopped => "stopped",
        };
        // A call without a type of its own starts the default one; that of a saved result is the
        // earlier agent's.
        let (kind, effort) = &self.earlier;
        let kind = (agent.kind.as_deref().or(kind.as_deref()))
            .or_else(|| (!agent.cached).then_some(agents::NAME));
        let effort = agent.effort.as_deref().or(effort.as_deref());
        let told = [
            Some(standing.to_owned()),
            agent.cached.then(|| "cached".to_owned()),
            kind.map(one_line),
            Some(model_name(agent.model.as_deref().unwrap_or(model))),
            effort.map(effort_name),
            agent.isolated.then(|| "worktree".to_owned()),
            agent.time.map(elapsed),
            agent.tokens.map(tokens),
        ];
        told.into_iter().flatten().collect()
    }

    /// The conversation's rows without those of its running call.
    fn laid(&self, width: usize, counted: bool) -> Ref<'_, Vec<String>> {
        let laying = (width, self.expanded, counted);
        if !matches!(&*self.laid.borrow(), Some((of, _)) if *of == laying) {
            let entries = self.viewed.entries(counted);
            let rows = view::conversation_rows(entries, width, self.expanded);
            self.laid.replace(Some((laying, rows)));
        }
        Ref::map(self.laid.borrow(), |laid| &laid.as_ref().expect("laid").1)
    }
}

/// `parts` on as few rows of `room` cells as hold them, a dot between two on one row.
fn joined(parts: Vec<String>, room: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for part in parts {
        match rows.last_mut() {
            Some(row) if wrap::cells(row) + 3 + wrap::cells(&part) <= room => {
                row.push_str(&format!(" · {part}"));
            }
            _ => rows.push(view::cut(&part, room)),
        }
    }
    rows
}

/// Why there is no conversation of `agent` to show.
fn absent(agent: &SeenAgent) -> &'static str {
    // Only an agent that started tells a time; a snapshot can name one by an ID that is none.
    let started = agent.standing == Standing::Done || agent.time.is_some();
    match (agent.standing, &agent.id) {
        (Standing::Queued, _) => "It has not started yet, so there is no conversation.",
        (_, None) if !started => "It never started, so there is no conversation.",
        _ => "No conversation of this agent was kept.",
    }
}

impl Conversation {
    /// Brings the open view of a run's agent up to how the agent stands and to what its run keeps
    /// of its conversation. Whether it changed.
    pub(in super::super) fn refresh_run_agent(&mut self) -> bool {
        let panel = match &self.panel {
            Some(Panel::Workflows(panel)) if panel.opened.is_some() => panel,
            _ => return false,
        };
        let runs = listed(&self.workflows.seen(), &panel.recorded);
        let Some((run, agent)) = panel.open_agent(&runs) else {
            return false;
        };
        let kept = run.folder.as_deref().zip(agent.id.as_deref());
        let file = kept.map(|(folder, id)| records::conversation(folder, id));
        let written = file.as_ref().and_then(|file| file.metadata().ok());
        let modified = written.as_ref().and_then(|file| file.modified().ok());
        let source = Source {
            id: agent.id.clone(),
            standing: agent.standing,
            file: written.as_ref().map(|file| (file.len(), modified)),
        };
        if (panel.opened.as_ref()).is_some_and(|open| open.source.as_ref() == Some(&source)) {
            return false;
        }
        let read = file.filter(|_| written.is_some());
        let read = read.and_then(|file| journal::read(&file).ok());
        let read = read.filter(|records| !records.is_empty());
        // A running call runs since the last record was written.
        let since = modified.and_then(|at| at.elapsed().ok());
        let since = since.and_then(|age| Instant::now().checked_sub(age));
        let viewed = self.run_agent(agent, read.as_deref(), since.unwrap_or_else(Instant::now));
        // The row of a call given a saved result names neither.
        let meta: serde_json::Value = kept
            .filter(|_| agent.cached)
            .and_then(|(folder, id)| std::fs::read(records::metadata(folder, id)).ok())
            .and_then(|meta| serde_json::from_slice(&meta).ok())
            .unwrap_or_default();
        let told = |name: &str| meta[name].as_str().map(str::to_owned);
        let earlier = (told("agentType"), told("effort"));
        let Some(Panel::Workflows(Browser {
            opened: Some(opened),
            ..
        })) = &mut self.panel
        else {
            return false;
        };
        opened.source = Some(source);
        opened.viewed = viewed;
        opened.kept = read.is_some();
        opened.earlier = earlier;
        opened.laid.take();
        true
    }

    /// The conversation of `agent` in the journal's `records`, its task first and why it failed
    /// last; without records, that there are none and what the run tells of it.
    fn run_agent(&self, agent: &SeenAgent, records: Option<&[Record]>, since: Instant) -> Viewed {
        let text = |text: &str| web_permission_text(text, true).into_owned();
        let task = |task: &str| Entry::AgentPrompt {
            from_main: false,
            prompt: text(task),
        };
        let mut entries = Vec::new();
        let mut running = Vec::new();
        if let Some(records) = records {
            // The task as the agent was given it, without the frame that is for it alone.
            let (first, records) = match records.split_first() {
                Some((
                    Record::Prompt {
                        message: Message::User(framed),
                        ..
                    }
                    | Record::Message(Message::User(framed)),
                    rest,
                )) => (Some(agents::unframed(framed)), rest),
                _ => (agent.task.clone(), records),
            };
            entries.extend(first.as_deref().map(task));
            let run = Run {
                changes: &HashMap::new(),
                by_input: true,
                after: None,
                pending: (agent.standing == Standing::Running).then_some(&mut running),
            };
            entries.append(&mut self.agent_conversation(records, run, &[]));
        } else {
            entries.extend(agent.task.as_deref().map(task));
            entries.push(Entry::Wrapped(absent(agent).to_owned()));
            entries.extend(agent.result.as_deref().map(|told| Entry::reply(text(told))));
        }
        entries.extend(agent.error.as_deref().map(|why| Entry::reply(text(why))));
        Viewed::kept(entries, running, since)
    }
}
