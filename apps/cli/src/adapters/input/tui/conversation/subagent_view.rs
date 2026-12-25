//! The view of a background sub-agent (F12 R8) or of a teammate (R62): its prompt, or the
//! messages and lines that started the teammate's Turns, the replies and tool calls it has made so
//! far and its end, laid out as the main transcript lays out a conversation, with a call that has
//! no result yet drawn as running (fixtures/background/subagent-view-activity-120x40.json and
//! teammate-view-tools-120x40.json).

use super::super::printable;
use super::super::view::Laid;
use super::running::{wrapped, Call};
use super::teammates::Stopped;
use super::*;
use crate::application::driver::launcher::Transcript;
use crate::application::session::{MessageDetail, Unsaved};
use crate::application::tools::{RecordDetail, Report};
use std::collections::HashMap;
use std::path::Path;

/// What a background agent said and did so far, as the Turn loop records it: kept for its view,
/// whether or not the Session keeps a journal.
pub(super) struct Said {
    /// The Model its replies name.
    model: String,
    /// The clock its replies are timed by.
    preferences: Preferences,
    records: Vec<Record>,
    /// The time and Model of each shown text block of a reply, as it came.
    labels: Vec<String>,
    /// The change each Write or Edit made, by its call's ID.
    changes: HashMap<String, tools::Change>,
    /// When this run of a sub-agent started: at the launch, or at the message that resumed it.
    started: Instant,
    /// When the last record came: a call with no result yet runs since then.
    since: Instant,
    /// The verb and the tips of the view's spinner row, read as the agent started.
    look: spinner::Look,
    /// The tokens the last reply occupied: its input, with what the cache held, and its output.
    tokens: u64,
    /// Whether a reply asked for a call so far.
    called: bool,
}

/// What the footer row of an agent ends its time with: the tokens of its last reply, none before
/// one came. The arrow is `↓` once the agent asked for a call, in an earlier Turn of a teammate
/// too, and `↑` until then (subagent-view-activity-120x40.json, subagent-navigation-120x40.json
/// and teammate-view-tools-120x40.json, mate-turns-run-1; chunk-7efwbsvy.js, `slt`).
pub(super) fn row_count(tokens: u64, called: bool) -> Option<String> {
    let arrow = if called { '↓' } else { '↑' };
    (tokens > 0).then(|| format!("{arrow} {} tokens", super::workflows::thousands(tokens)))
}

impl Said {
    /// Of the agent `task`, whose requests go out on `outgoing`, started in the workspace `root`.
    pub(super) fn new(
        task: &tools::Background,
        outgoing: &Outgoing,
        preferences: &Preferences,
        root: Option<&Path>,
        started: Instant,
    ) -> Self {
        let model = task.launched.as_ref().and_then(|agent| agent.model.clone());
        Self {
            model: model.unwrap_or_else(|| outgoing.model().id),
            preferences: preferences.clone(),
            records: Vec::new(),
            labels: Vec::new(),
            changes: HashMap::new(),
            started,
            since: Instant::now(),
            look: spinner::read(root),
            tokens: 0,
            called: false,
        }
    }

    /// The count of the sub-agent's footer row.
    pub(super) fn count(&self) -> Option<String> {
        row_count(self.tokens, self.called)
    }

    /// What [`count`](Self::count) writes: the tokens of the last reply, and whether one asked
    /// for a call.
    pub(super) fn counted(&self) -> (u64, bool) {
        (self.tokens, self.called)
    }

    /// Starts the count where an earlier run of the sub-agent left it.
    pub(super) fn go_on_from(&mut self, (tokens, called): (u64, bool)) {
        (self.tokens, self.called) = (tokens, called);
    }

    fn push(&mut self, message: &Message, detail: Option<&RecordDetail<'_>>) {
        if let Some(RecordDetail::Message(MessageDetail::Reply(usage))) = detail {
            self.tokens = usage.tokens().unwrap_or(self.tokens);
        }
        if let Message::AssistantBlocks(blocks) = message {
            let call = |block: &Content| matches!(block, Content::ToolUse(_));
            self.called = self.called || blocks.iter().any(call);
        }
        if let (
            Message::UserBlocks(blocks),
            Some(RecordDetail::Report(Report::Ran {
                change: Some(change),
                ..
            })),
        ) = (message, detail)
        {
            if let Some(Content::ToolResult(result)) = blocks.first() {
                self.changes
                    .insert(result.tool_use_id.clone(), change.clone());
            }
        }
        if let Message::AssistantBlocks(blocks) = message {
            let label = format!("{} {}", self.preferences.clock(true), self.model);
            let shown = |block: &&Content| matches!(block, Content::Text(text) if !is_blank(text));
            let shown = blocks.iter().filter(shown).count();
            self.labels.extend(std::iter::repeat_n(label, shown));
        }
        self.records.push(Record::Message(message.clone()));
        self.since = Instant::now();
    }

    /// The text of the last reply, which a completed sub-agent reports.
    fn last_reply(&self) -> String {
        let blocks = self.records.iter().rev().find_map(|record| match record {
            Record::Message(Message::AssistantBlocks(blocks)) => Some(blocks),
            _ => None,
        });
        let text = |block: &Content| match block {
            Content::Text(text) => Some(text.clone()),
            _ => None,
        };
        blocks.map_or_else(String::new, |blocks| {
            blocks.iter().filter_map(text).collect()
        })
    }
}

/// Keeps each message of a sub-agent for its view on the way to what the Session keeps of it.
pub(super) struct Watched {
    pub(super) said: Arc<Mutex<Said>>,
    pub(super) kept: Option<Box<dyn Transcript>>,
}

impl Transcript for Watched {
    fn open(&mut self) -> Result<(), String> {
        self.kept.as_mut().map_or(Ok(()), |kept| kept.open())
    }

    fn record(
        &mut self,
        message: &Message,
        detail: Option<RecordDetail<'_>>,
    ) -> Result<(), String> {
        let mut said = self.said.lock().unwrap_or_else(|p| p.into_inner());
        said.push(message, detail.as_ref());
        drop(said);
        self.kept
            .as_mut()
            .map_or(Ok(()), |kept| kept.record(message, detail))
    }

    fn ended(&mut self, stopped: bool) {
        if let Some(kept) = &mut self.kept {
            kept.ended(stopped);
        }
    }
}

/// What the layout of an agent's records takes besides them ([`transcript`]).
pub(super) struct Run<'a> {
    /// Whether they are a teammate's, whose prompts are its mail and the lines typed to it.
    pub(super) mate: bool,
    pub(super) changes: &'a HashMap<String, tools::Change>,
    /// Takes the calls with no result yet while the agent works; none once it is at rest, which
    /// leaves them the rows of calls with no result.
    pub(super) pending: Option<&'a mut Vec<Call>>,
}

/// The viewed agent's conversation as laid out, rebuilt when it grows, ends or, a teammate's,
/// turns idle.
#[derive(Default)]
pub(super) struct Viewed {
    id: String,
    records: usize,
    resting: bool,
    /// Counts the rebuilds, so that the screen is drawn again.
    revision: u64,
    entries: Vec<Entry>,
    running: Vec<Call>,
    since: Option<Instant>,
}

impl Conversation {
    /// The ID of the agent whose view is open.
    pub(in super::super) fn viewed_agent(&self) -> Option<&str> {
        self.agent_view().map(|task| task.task.id.as_str())
    }

    /// Lays the viewed agent's conversation out again once the view, its records or whether it is
    /// at rest changed. Whether it did.
    pub(in super::super) fn refresh_agent_view(&mut self) -> bool {
        self.agents.forget_cleared();
        let viewed = self
            .agent_view()
            .and_then(|task| Some((task, task.launched.as_ref()?)));
        let Some((task, child)) = viewed else {
            let open = !self.agents.viewed.id.is_empty();
            if open {
                self.agents.viewed = Viewed {
                    revision: self.agents.viewed.revision + 1,
                    ..Viewed::default()
                };
            }
            return open;
        };
        let id = &task.task.id;
        let mate = self.agents.mates.lists(id);
        let said = self.agents.said_by(id);
        let old = &self.agents.viewed;
        let records = said.as_ref().map_or(0, |said| said.records.len());
        let resting = self.agents.at_rest(task);
        if (&old.id, old.records, old.resting) == (id, records, resting) {
            return false;
        }
        let mut entries = Vec::new();
        // The records of a teammate hold what started each of its Turns.
        if !mate {
            entries.push(Entry::AgentPrompt {
                from_main: super::super::shell::subagent_history(),
                prompt: web_permission_text(&child.prompt, true).into_owned(),
            });
        }
        let mut running = Vec::new();
        if let Some(said) = &said {
            let recorder = Recorder::new(Box::new(Unsaved));
            let run = Run {
                mate,
                changes: &said.changes,
                pending: (!resting).then_some(&mut running),
            };
            let mut rows = transcript(
                &said.records,
                self.places.as_ref(),
                &self.mcp,
                &recorder,
                &mut Vec::new(),
                Some(run),
            );
            let mut labels = said.labels.iter();
            for entry in &mut rows {
                if let Entry::Reply { text, label } = entry {
                    *text = web_permission_text(text, true).into_owned();
                    *label = labels.next().cloned();
                }
            }
            entries.append(&mut rows);
        }
        // The report is the last reply, which is drawn already; what was added to it is not.
        let last = said.as_ref().map_or_else(String::new, |s| s.last_reply());
        let end = child.end.as_ref().map(|end| match end {
            Ok(report) => (report.text.strip_prefix(&last))
                .filter(|_| !last.is_empty())
                .unwrap_or(&report.text)
                .trim_start_matches('\n'),
            Err(why) => why,
        });
        if let Some(end) = end.filter(|end| !is_blank(end)) {
            entries.push(Entry::reply(web_permission_text(end, true).into_owned()));
        }
        // The stop ends the conversation as it ends a Turn, under a call it cut within that
        // call's rows (subagent-row-ends-120x40.json, stopped-view-run-1). The view of a teammate
        // stopped at work, which no recording has, ends the same way.
        let mates = &self.agents.mates;
        let stopped = self.agents.stopped_at(id).is_some()
            || mates.stopped.get(id).is_some_and(Stopped::at_work);
        let told = match entries.last() {
            Some(Entry::Rows(rows)) => rows.last().is_some_and(|row| row.ends_with(INTERRUPTION)),
            _ => false,
        };
        if stopped && !told {
            entries.push(Entry::Row(format!("∷ {INTERRUPTION}")));
        }
        let viewed = Viewed {
            id: id.clone(),
            records,
            resting,
            revision: old.revision + 1,
            entries,
            running,
            since: said.as_ref().map(|said| said.since),
        };
        drop(said);
        self.agents.viewed = viewed;
        true
    }

    pub(in super::super) fn agent_view_revision(&self) -> u64 {
        self.agents.viewed.revision
    }

    /// Makes the viewed agent as old as if it had been launched `by` earlier, or the Turn of the
    /// viewed teammate had. A resumed run started when it was resumed all the same.
    #[cfg(test)]
    pub(in super::super) fn age_viewed_agent(&mut self, by: Duration) {
        let id = self.viewed_agent().unwrap().to_owned();
        let agents = &mut self.agents;
        let task = (agents.active.iter_mut())
            .chain(&mut agents.finished)
            .chain(&mut agents.mates.rows)
            .find(|task| task.task.id == id);
        let launch = &mut task.unwrap().shell.started;
        let first = agents.said.get(&id).map(|said| said.lock().unwrap());
        if let Some(mut said) = first.filter(|said| said.started == *launch) {
            said.started -= by;
        }
        *launch -= by;
    }

    /// The viewed agent's entries, without the last where the running call's rows count it.
    pub(in super::super) fn agent_entries(&self, counted: bool) -> &[Entry] {
        let entries = &self.agents.viewed.entries;
        &entries[..entries.len() - usize::from(counted)]
    }

    /// The spinner row of the viewed agent at `now` and the tip row under it, while it works: the
    /// time since this run started, which for a resumed sub-agent is its resume
    /// (subagent-row-ends-120x40.json, resume-named-run-1) and for a teammate its Turn's start
    /// (teammate-view-tools-120x40.json, mate-turns-run-1), and the tokens of its last reply,
    /// with `↑` while a reply is awaited and `↓` otherwise. The tip is the one a Turn as old as
    /// the run at its last record shows (subagent-view-activity-120x40.json, the steps enter and
    /// returned).
    pub(in super::super) fn agent_spinner(&self, now: Instant) -> Option<(String, Option<String>)> {
        let task = self.agent_view()?;
        if self.agents.at_rest(task) {
            return None;
        }
        let said = self.agents.said_by(&task.task.id)?;
        let started = match self.agents.mates.lists(&task.task.id) {
            true => task.shell.started,
            false => said.started,
        };
        let elapsed = now.saturating_duration_since(started);
        let awaited = self.agents.viewed.running.is_empty()
            && !matches!(
                said.records.last(),
                Some(Record::Message(Message::AssistantBlocks(_)))
            );
        let count = (said.tokens > 0).then(|| {
            let arrow = if awaited { '↑' } else { '↓' };
            format!(
                "{arrow} {} tokens",
                super::workflows::thousands(said.tokens)
            )
        });
        let glyph = spinner_frame(elapsed, self.reduced_motion);
        let row = spinner_row(glyph, &said.look.verb, elapsed, count, "");
        let age = said.since.saturating_duration_since(started);
        let tip = spinner::tip_row(&said.look, self.picked_tip.as_ref(), age);
        Some((row, tip))
    }

    /// The rows of the viewed agent's running call at `now`, and whether they stand for the
    /// group that ends its entries too. A running shell command is counted with the group's
    /// commands that returned; `detailed`, it shows its command and that it runs.
    pub(in super::super) fn agent_running(
        &self,
        now: Instant,
        width: usize,
        detailed: bool,
    ) -> Option<(Laid, bool)> {
        let viewed = &self.agents.viewed;
        let call = (viewed.running.first()).filter(|call| call.shows_running())?;
        let elapsed = now.saturating_duration_since(viewed.since?);
        let still = self.reduced_motion;
        let group = match viewed.entries.last() {
            Some(Entry::Group(members)) if !detailed => Some(members),
            _ => None,
        };
        let Some(command) = call.plain_command() else {
            let counted = group.is_some() && call.kind().is_some();
            let rows = call.rows(now, &Cancel::default(), width, false, still, true);
            return Some((rows, counted));
        };
        // A call's time shows from its third second, as a foreground command's does.
        let time = (elapsed.as_secs() >= 2).then(|| duration(elapsed));
        let after = |before: &str, after: &str| {
            (time.as_ref()).map_or_else(String::new, |time| format!("{before}{time}{after}"))
        };
        let blink = bullet(elapsed, still);
        // A command loses its control characters as its output does, on the one row.
        let command = printable::line(command.replace('\n', "\\n"));
        if detailed {
            let mut rows = wrapped(&format!("{blink}Bash({command})"), 2, width);
            rows.push(format!("  ⎿ \u{a0}Running…{}", after(" (", ")")));
            return Some((rows, false));
        }
        let earlier =
            group.filter(|members| members.iter().all(|m| m.kind == grouped::Kind::Command));
        let pending = viewed.running.iter();
        let count = earlier.map_or(0, Vec::len)
            + pending
                .filter(|call| call.plain_command().is_some())
                .count();
        let noun = if count == 1 { "command" } else { "commands" };
        let title = format!("{blink}Running {count} shell {noun}{}…", after(" · ", ""));
        let mut rows = wrapped(&title, 2, width);
        let target = format!("  ⎿  $ {command}{}", after(" (", ")"));
        rows.append(wrapped(&target, 5, width));
        Some((rows, earlier.is_some()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::credentials::Memory;

    /// A call the main transcript shows no row for while it runs has none in the view either.
    #[test]
    fn a_call_the_transcript_hides_while_it_runs_has_no_running_row() {
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        for (tool, drawn) in [
            ("SendMessage", false),
            ("ToolSearch", false),
            ("Write", true),
        ] {
            let now = Instant::now();
            let mut call = Call::streaming(tool.into(), now, &McpTools::new());
            call.phase = Phase::Running;
            view.agents.viewed = Viewed {
                running: vec![call],
                since: Some(now),
                ..Viewed::default()
            };
            for detailed in [false, true] {
                let rows = view.agent_running(now, 120, detailed);
                assert_eq!(rows.is_some(), drawn, "{tool}");
            }
        }
    }
}
