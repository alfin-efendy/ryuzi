//! The view of a run's agent (F12 R71; ADR 0098), opened from its row in the run's view: what it
//! runs on and how it stands, its task and its conversation. The conversation is read from the
//! journal its run keeps, so that a running agent, an ended one and one of an earlier process are
//! viewed alike, and laid out as the view of a directly started sub-agent lays out its own
//! ([`super::super::subagent_view`]).

use super::super::super::memory::moved;
use super::super::running::Calls;
use super::super::subagent_view::{Run, Viewed};
use super::*;
use crate::adapters::output::journal::{Follow, Found};
use crate::application::tools::workflow::agents;
use std::cell::{Cell, Ref, RefCell};
use std::collections::HashSet;
use std::io::ErrorKind;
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

/// What the agent of an earlier run ran on whose saved result a call was given, as its metadata
/// tells it.
#[derive(Default)]
struct Earlier {
    kind: Option<String>,
    model: Option<String>,
    effort: Option<String>,
}

#[derive(Default)]
pub(in super::super) struct Opened {
    source: Option<Source>,
    /// How far the conversation's file was read.
    journal: Follow,
    /// Why the file could not be read when it was last tried.
    unread: Option<String>,
    /// The records whose entries can still change: from the last reply on.
    open: Vec<Record>,
    /// How many entries come before theirs, and the one after those, which stands as it was before
    /// them: a call among them can join it.
    settled: usize,
    joined: Option<Entry>,
    viewed: Viewed,
    /// Whether there is a conversation to show.
    kept: bool,
    earlier: Earlier,
    /// The first row of the conversation shown once the person scrolled up, as the entry it
    /// belongs to and its place in that, so that it stays when the entries are laid out anew. Else
    /// the conversation's end shows, also as it grows.
    from: Option<(usize, usize)>,
    /// Ctrl+O shows each call and its result in full, as in the detailed transcript.
    expanded: bool,
    laid: RefCell<Rows>,
    /// Of the last frame: how many rows of the conversation it had room for, the last first row,
    /// and how many entries had rows of their own.
    drawn: Cell<(usize, usize, usize)>,
}

/// The rows of a conversation's entries, as far as they were laid out.
#[derive(Default)]
struct Rows {
    /// The columns they were laid out for, and whether each call shows in full.
    laying: (usize, bool),
    rows: Vec<String>,
    /// Each entry's exclusive end among them.
    ends: Vec<usize>,
}

impl Rows {
    /// How many rows the first `entries` take.
    fn before(&self, entries: usize) -> usize {
        entries.checked_sub(1).map_or(0, |last| self.ends[last])
    }

    /// Keeps the rows of the first `entries`.
    fn truncate(&mut self, entries: usize) {
        self.ends.truncate(entries);
        self.rows.truncate(self.before(self.ends.len()));
    }

    /// Which of the first `entries` the row `row` belongs to, and its place in that; a row after
    /// them is one of the entry that follows.
    fn place(&self, row: usize, entries: usize) -> (usize, usize) {
        let entry = self.ends[..entries].partition_point(|end| *end <= row);
        (entry, row - self.before(entry))
    }

    /// The row at the place `(entry, row)`, or the entry's last where it has fewer now.
    fn at(&self, (entry, row): (usize, usize), entries: usize) -> usize {
        let from = self.before(entry.min(entries));
        match entry < entries {
            true => from + row.min((self.ends[entry] - from).saturating_sub(1)),
            false => from + row,
        }
    }
}

impl Opened {
    /// Takes a key that does not leave the view.
    pub(super) fn key(&mut self, key: Key) {
        if key == Key::CtrlO {
            self.expanded = !self.expanded;
            return;
        }
        let (page, last, entries) = self.drawn.get();
        let (width, _) = self.laid.borrow().laying;
        // The conversation may have changed since the last frame.
        let laid = self.laid(width);
        let entries = entries.min(laid.ends.len());
        let from = self.from.map_or(last, |from| laid.at(from, entries));
        let at = moved(key, from.min(last), page, last);
        let place = (at < last).then(|| laid.place(at, entries));
        drop(laid);
        self.from = place;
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

        let now = Instant::now();
        let running = (self.viewed).running_rows(now, width, self.expanded, (still, false));
        let (running, counted) = running.map_or((Vec::new(), false), |(running, counted)| {
            let blank = [String::new()].into_iter();
            (blank.chain(running.rows).collect(), counted)
        });
        let laid = self.laid(width);
        // The running call's rows count the last entry, a group of calls, when they say so.
        let entries = laid.ends.len() - usize::from(counted);
        let own = laid.before(entries);
        let total = own + running.len();
        let last = total.saturating_sub(room);
        let from = self.from.map_or(last, |from| laid.at(from, entries));
        let from = from.min(last);
        self.drawn.set((room, last, entries));
        let shown = laid.rows[..own].iter().chain(&running);
        rows.extend(shown.skip(from).take(room).cloned());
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
        rows.push(hint(keys, width));
        rows
    }

    /// What the agent runs on and how it stands, as far as it is known.
    fn details(&self, agent: &SeenAgent, model: &str) -> Vec<String> {
        let standing = match agent.standing {
            Standing::Queued => "queued",
            Standing::Running => "running",
            Standing::Done => "done",
            Standing::Failed => "failed",
            Standing::Skipped => "stopped",
            Standing::Stopped => "stopped",
        };
        // A call that names no type starts the default one, but one that failed before an agent
        // started may have named another, which its row does not tell. The row of a call given a
        // saved result tells neither the type nor the effort, and the Model its own agent would
        // have run on.
        let Earlier {
            kind,
            model: ran_on,
            effort,
        } = &self.earlier;
        let refused = agent.standing == Standing::Failed && agent.id.is_none();
        let kind = (agent.kind.as_deref().or(kind.as_deref()))
            .or_else(|| (!agent.cached && !refused).then_some(agents::NAME));
        let effort = agent.effort.as_deref().or(effort.as_deref());
        let model = (ran_on.as_deref().or(agent.model.as_deref())).unwrap_or(model);
        let told = [
            Some(standing.to_owned()),
            agent.cached.then(|| "cached".to_owned()),
            kind.map(one_line),
            Some(model_name(model)),
            effort.map(effort_name),
            agent.isolated.then(|| "worktree".to_owned()),
            agent.time.map(elapsed),
            agent.tokens.map(tokens),
        ];
        told.into_iter().flatten().collect()
    }

    /// The rows of the conversation without those of its running call. Those of an entry that did
    /// not change since the last frame of these columns stay.
    fn laid(&self, width: usize) -> Ref<'_, Rows> {
        let mut laid = self.laid.borrow_mut();
        let laying = (width, self.expanded);
        if laid.laying != laying {
            *laid = Rows {
                laying,
                ..Rows::default()
            };
        }
        for entry in &self.viewed.entries(false)[laid.ends.len()..] {
            let rows = view::entry_rows(entry, width, self.expanded);
            // The first entry has no blank row above it.
            let first = usize::from(laid.ends.is_empty());
            let rows = rows.into_iter().skip(first);
            laid.rows.extend(rows.flat_map(|row| broken(row, width)));
            let end = laid.rows.len();
            laid.ends.push(end);
        }
        drop(laid);
        self.laid.borrow()
    }
}

/// `row` in rows of `width` cells, the later ones as far in as its text starts.
fn broken(row: String, width: usize) -> Vec<String> {
    if wrap::cells(&row) <= width {
        return vec![row];
    }
    let lead = |c: &char| matches!(c, ' ' | '\u{a0}' | '⎿' | '●');
    let lead: String = row.chars().take_while(lead).take(width / 2).collect();
    let column = width.saturating_sub(wrap::cells(&lead)).max(1);
    let further = " ".repeat(wrap::cells(&lead));
    let pieces = wrap::hard(&row[lead.len()..], column).into_iter();
    pieces
        .enumerate()
        .map(|(at, piece)| match at {
            0 => format!("{lead}{piece}"),
            _ => format!("{further}{piece}"),
        })
        .collect()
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

/// Whether each call of `records` has its result among them.
fn answered(records: &[Record]) -> bool {
    let mut asked = HashSet::new();
    for record in records {
        let (Record::Message(message)
        | Record::Prompt { message, .. }
        | Record::PlanResult { message, .. }
        | Record::PlanWrite(message, _)
        | Record::InvalidResultFlags { message, .. }) = record
        else {
            continue;
        };
        let (Message::AssistantBlocks(blocks) | Message::UserBlocks(blocks)) = message else {
            continue;
        };
        for block in blocks {
            match block {
                Content::ToolUse(call) => asked.insert(&call.id),
                Content::ToolResult(result) => asked.remove(&result.tool_use_id),
                _ => false,
            };
        }
    }
    asked.is_empty()
}

impl Conversation {
    /// Brings the open view of a run's agent up to how the agent stands and to what its run keeps
    /// of its conversation. Whether it changed.
    pub(in super::super) fn refresh_run_agent(&mut self) -> bool {
        let Some(Panel::Workflows(panel)) = &mut self.panel else {
            return false;
        };
        if panel.opened.is_none() {
            return false;
        }
        let runs = listed(&self.workflows.seen(), &panel.recorded);
        let Some((run, agent)) = panel.open_agent(&runs) else {
            return false;
        };
        let Some(mut opened) = panel.opened.take() else {
            return false;
        };
        let changed = self.follow_run_agent(&mut opened, agent, run.folder.as_deref());
        if let Some(Panel::Workflows(panel)) = &mut self.panel {
            panel.opened = Some(opened);
        }
        changed
    }

    /// Brings `opened`, the view of `agent` of the run that keeps its records in `folder`, up to
    /// date. Whether it changed.
    fn follow_run_agent(
        &self,
        opened: &mut Opened,
        agent: &SeenAgent,
        folder: Option<&Path>,
    ) -> bool {
        let kept = folder.zip(agent.id.as_deref());
        let file = kept.and_then(|(folder, id)| records::conversation(folder, id));
        let written = match file.as_deref().map(Path::metadata) {
            Some(Ok(written)) => Ok(Some(written)),
            Some(Err(why)) if why.kind() != ErrorKind::NotFound => Err(why.to_string()),
            _ => Ok(None),
        };
        let told = written.as_ref().ok().and_then(Option::as_ref);
        let modified = told.and_then(|file| file.modified().ok());
        let length = told.map_or(0, |file| file.len());
        let source = Source {
            id: agent.id.clone(),
            standing: agent.standing,
            file: told.map(|_| (length, modified)),
        };
        let same = opened.source.as_ref() == Some(&source);
        if same && opened.unread.is_none() {
            return false;
        }
        if (opened.source.as_ref()).is_none_or(|before| before.id != source.id) {
            *opened = Opened {
                expanded: opened.expanded,
                ..Opened::default()
            };
        }
        let found = written.and_then(|written| match file.filter(|_| written.is_some()) {
            Some(file) => (opened.journal.read(&file)).map_err(|why| why.to_string()),
            // One that comes back is read from its start.
            None => {
                opened.journal = Follow::default();
                Ok(Found::All(Vec::new()))
            }
        });
        // A file that could not be read is tried again, and tells so once.
        let unread = found.as_ref().err().cloned();
        if same && unread == opened.unread {
            return false;
        }
        opened.unread = unread;

        let text = |text: &str| web_permission_text(text, true).into_owned();
        let task = |task: &str| Entry::AgentPrompt {
            from_main: false,
            prompt: text(task),
        };
        let mut from = opened.settled;
        match found {
            Ok(Found::More(records)) => opened.open.extend(records),
            Ok(Found::All(mut records)) => {
                opened.kept = !records.is_empty();
                // The task as the agent was given it, without the frame that is for it alone.
                let first = match records.first() {
                    Some(
                        Record::Prompt {
                            message: Message::User(framed),
                            ..
                        }
                        | Record::Message(Message::User(framed)),
                    ) => Some(agents::unframed(framed)),
                    _ => None,
                };
                if first.is_some() {
                    records.remove(0);
                }
                let first = first.or_else(|| agent.task.clone());
                opened.joined = first.filter(|_| opened.kept).as_deref().map(task);
                (opened.open, opened.settled, from) = (records, 0, 0);
            }
            Err(_) => {}
        }
        opened.source = Some(source);

        let mut entries = Vec::new();
        let mut calls = Calls::default();
        if opened.kept {
            entries = self.settle_run_agent(opened);
            let run = Run {
                after: opened.joined.as_ref(),
                results: opened.journal.results(),
                works: agent.standing == Standing::Running,
            };
            let mut rows;
            (rows, calls) = self.kept_conversation(&opened.open, run);
            entries.append(&mut rows);
        } else {
            entries.extend(agent.task.as_deref().map(task));
        }
        let unread = match &opened.unread {
            Some(why) => Some(format!(
                "The conversation of this agent could not be read: {why}"
            )),
            None if opened.kept => None,
            None if length > 0 => {
                Some("The conversation of this agent could not be read.".to_owned())
            }
            None => Some(absent(agent).to_owned()),
        };
        entries.extend(unread.map(Entry::Wrapped));
        let result = agent.result.as_deref().filter(|_| !opened.kept);
        entries.extend(result.map(|told| Entry::reply(text(told))));
        entries.extend(agent.error.as_deref().map(|why| Entry::reply(text(why))));

        // A running call runs since the last record was written.
        let since = modified.and_then(|at| at.elapsed().ok());
        let since = since.and_then(|age| Instant::now().checked_sub(age));
        let since = since.unwrap_or_else(Instant::now);
        let same = opened.viewed.go_on(from, entries, calls, since);
        opened.laid.get_mut().truncate(same);

        let meta: serde_json::Value = kept
            .filter(|_| agent.cached)
            .and_then(|(folder, id)| records::metadata(folder, id))
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|meta| serde_json::from_slice(&meta).ok())
            .unwrap_or_default();
        let told = |name: &str| meta[name].as_str().map(str::to_owned);
        opened.earlier = Earlier {
            kind: told("agentType"),
            // The ID that was sent, which an older record leaves out beside the call's word.
            model: told("resolvedModel").or_else(|| told("model")),
            effort: told("effort"),
        };
        true
    }

    /// The entries of `opened` that no later record can change any more, all but the last, which
    /// is kept for a call to join. The records before the last reply are theirs, once each call
    /// among them has its result; the others stay open.
    fn settle_run_agent(&self, opened: &mut Opened) -> Vec<Entry> {
        let reply =
            |record: &Record| matches!(record, Record::Message(Message::AssistantBlocks(_)));
        let last = opened.open.iter().rposition(reply).unwrap_or(0);
        if last == 0 || !answered(&opened.open[..last]) {
            return Vec::new();
        }
        let records: Vec<Record> = opened.open.drain(..last).collect();
        let run = Run {
            after: opened.joined.as_ref(),
            results: opened.journal.results(),
            works: false,
        };
        let (mut entries, _) = self.kept_conversation(&records, run);
        opened.joined = entries.pop();
        opened.settled += entries.len();
        entries
    }
}
