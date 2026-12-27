//! The view of a background sub-agent (F12 R8): its prompt, the replies and tool calls it has
//! made so far and its end, laid out as the main transcript lays out a conversation, with a call
//! that has no result yet drawn as running
//! (fixtures/background/subagent-view-activity-120x40.json).

use super::super::printable;
use super::super::view::Laid;
use super::running::{wrapped, Call};
use super::*;
use crate::application::driver::launcher::Transcript;
use crate::application::session::Unsaved;
use crate::application::tools::{RecordDetail, Report};
use std::collections::HashMap;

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
    /// When the last record came: a call with no result yet runs since then.
    since: Instant,
    /// The verb and the tips of the view's spinner row, read as the agent started.
    look: spinner::Look,
    /// What its replies came to so far, the one that streams too.
    pub(super) replies: Following,
}

/// What the footer row of a sub-agent ends its time with: the tokens of its last reply and that
/// reply's prompt, as far as it came (spinner-token-count-120x40.json), none before one came. The arrow is `↓` once the sub-agent asked for a call and `↑` until then
/// (subagent-view-activity-120x40.json and subagent-navigation-120x40.json; chunk-7efwbsvy.js,
/// `slt`).
pub(super) fn row_count(tokens: u64, called: bool) -> Option<String> {
    let arrow = if called { '↓' } else { '↑' };
    (tokens > 0).then(|| format!("{arrow} {} tokens", super::workflows::thousands(tokens)))
}

impl Said {
    pub(super) fn new(model: String, preferences: Preferences, look: spinner::Look) -> Self {
        Self {
            model,
            preferences,
            records: Vec::new(),
            labels: Vec::new(),
            changes: HashMap::new(),
            since: Instant::now(),
            look,
            replies: Following::default(),
        }
    }

    /// The count of the running sub-agent's footer row.
    pub(super) fn count(&self) -> Option<String> {
        row_count(self.replies.tokens(), self.replies.called)
    }

    fn push(&mut self, message: &Message, detail: Option<&RecordDetail<'_>>) {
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

/// What the layout of a sub-agent's records takes besides them ([`transcript`]).
pub(super) struct Run<'a> {
    pub(super) changes: &'a HashMap<String, tools::Change>,
    /// The records are all there is of the sub-agent: what a call changed or answered is told
    /// from its own input ([`Call::tell_by_input`]).
    pub(super) by_input: bool,
    /// The entry before the records, which a call among them can join.
    pub(super) after: Option<Entry>,
    /// Takes the calls with no result yet while the sub-agent runs; none once it ended, which
    /// leaves them the rows of calls with no result.
    pub(super) pending: Option<&'a mut Vec<Call>>,
}

/// A viewed sub-agent's conversation as laid out, rebuilt when it grows or ends.
#[derive(Default)]
pub(super) struct Viewed {
    id: String,
    records: usize,
    ended: bool,
    /// Counts the rebuilds, so that the screen is drawn again.
    revision: u64,
    entries: Vec<Entry>,
    running: Vec<Call>,
    since: Option<Instant>,
}

impl Viewed {
    /// Goes on with `entries` in place of those from the one at `from` on, and with the calls with
    /// no result yet, which run since `since`: for a conversation that is kept elsewhere. Gives how
    /// many entries stay as they were.
    pub(super) fn go_on(
        &mut self,
        from: usize,
        entries: Vec<Entry>,
        running: Vec<Call>,
        since: Instant,
    ) -> usize {
        let before = self.entries[from..].iter().zip(&entries);
        let same = before.take_while(|(old, new)| old == new).count();
        self.entries.truncate(from + same);
        self.entries.extend(entries.into_iter().skip(same));
        (self.running, self.since) = (running, Some(since));
        from + same
    }

    /// The entries, without the last where the running call's rows count it.
    pub(super) fn entries(&self, counted: bool) -> &[Entry] {
        &self.entries[..self.entries.len() - usize::from(counted)]
    }

    /// The rows of the running call at `now`, and whether they stand for the group that ends the
    /// entries too. A running shell command is counted with the group's commands that returned;
    /// `detailed`, it shows its command and that it runs. `still`, nothing blinks.
    pub(super) fn running_rows(
        &self,
        now: Instant,
        width: usize,
        detailed: bool,
        still: bool,
    ) -> Option<(Laid, bool)> {
        let call = (self.running.first()).filter(|call| call.shows_running())?;
        let elapsed = now.saturating_duration_since(self.since?);
        let group = match self.entries.last() {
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
        let pending = self.running.iter();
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

impl Conversation {
    /// The `records` of a sub-agent's conversation as `run` has them laid out, the `labels` over
    /// its replies.
    pub(super) fn agent_conversation(
        &self,
        records: &[Record],
        run: Run<'_>,
        labels: &[String],
    ) -> Vec<Entry> {
        let recorder = Recorder::new(Box::new(Unsaved));
        let before = usize::from(run.after.is_some());
        let mut rows = transcript(
            records,
            self.places.as_ref(),
            &self.mcp,
            &recorder,
            &mut Vec::new(),
            Some(run),
        );
        let mut labels = labels.iter();
        for entry in rows.iter_mut().skip(before) {
            if let Entry::Reply { text, label } = entry {
                *text = web_permission_text(text, true).into_owned();
                *label = labels.next().cloned();
            }
        }
        rows
    }

    /// The ID of the agent whose view is open.
    pub(in super::super) fn viewed_agent(&self) -> Option<&str> {
        self.agent_view().map(|task| task.task.id.as_str())
    }

    /// Lays the viewed sub-agent's conversation out again once the view, its records or its end
    /// changed. Whether it did.
    pub(in super::super) fn refresh_agent_view(&mut self) -> bool {
        self.agents.forget_cleared();
        let viewed = self
            .agent_view()
            .and_then(|task| Some((&task.task.id, task.launched.as_ref()?)));
        let Some((id, child)) = viewed else {
            let open = !self.agents.viewed.id.is_empty();
            if open {
                self.agents.viewed = Viewed {
                    revision: self.agents.viewed.revision + 1,
                    ..Viewed::default()
                };
            }
            return open;
        };
        let said = self.agents.said.get(id);
        let said = said.map(|said| said.lock().unwrap_or_else(|p| p.into_inner()));
        let old = &self.agents.viewed;
        let records = said.as_ref().map_or(0, |said| said.records.len());
        let ended = child.end.is_some();
        if (&old.id, old.records, old.ended) == (id, records, ended) {
            return false;
        }
        let mut entries = vec![Entry::AgentPrompt {
            from_main: super::super::shell::subagent_history(),
            prompt: web_permission_text(&child.prompt, true).into_owned(),
        }];
        let mut running = Vec::new();
        if let Some(said) = &said {
            let run = Run {
                changes: &said.changes,
                by_input: false,
                after: None,
                pending: (!ended).then_some(&mut running),
            };
            entries.append(&mut self.agent_conversation(&said.records, run, &said.labels));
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
        let viewed = Viewed {
            id: id.clone(),
            records,
            ended,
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

    /// Makes the viewed agent as old as if it had started `by` earlier.
    #[cfg(test)]
    pub(in super::super) fn age_viewed_agent(&mut self, by: Duration) {
        let id = self.viewed_agent().unwrap().to_owned();
        let task = self
            .agents
            .active
            .iter_mut()
            .find(|task| task.task.id == id);
        task.unwrap().shell.started -= by;
    }

    /// The viewed sub-agent's entries, without the last where the running call's rows count it.
    pub(in super::super) fn agent_entries(&self, counted: bool) -> &[Entry] {
        self.agents.viewed.entries(counted)
    }

    /// The spinner row of the viewed sub-agent at `now` and the tip row under it, while it runs:
    /// the time since it started, the tokens of its footer row on their way there, with `↑` while
    /// a reply is awaited and `↓` otherwise, and what the Model's thinking is at. The tip is the one a Turn as old as the sub-agent at its last
    /// record shows (subagent-view-activity-120x40.json, the steps enter and returned).
    pub(in super::super) fn agent_spinner(&self, now: Instant) -> Option<(String, Option<String>)> {
        let task = self.agent_view()?;
        task.launched.as_ref().filter(|child| child.end.is_none())?;
        let said = self.agents.said.get(&task.task.id)?;
        let said = said.lock().unwrap_or_else(|p| p.into_inner());
        let elapsed = now.saturating_duration_since(task.shell.started);
        let awaited = !said.replies.answering()
            && self.agents.viewed.running.is_empty()
            && !matches!(
                said.records.last(),
                Some(Record::Message(Message::AssistantBlocks(_)))
            );
        let glyph = spinner_frame(elapsed, self.reduced_motion);
        let (count, note) = self.reply_progress(&said.replies, awaited, now);
        let row = spinner_row(glyph, &said.look.verb, elapsed, count, &note);
        let age = said.since.saturating_duration_since(task.shell.started);
        let tip = spinner::tip_row(&said.look, self.picked_tip.as_ref(), age);
        Some((row, tip))
    }

    /// What the spinner row of an agent's view says of `replies` at `now`: their tokens, and the
    /// Model's thinking.
    pub(super) fn reply_progress(
        &self,
        replies: &Following,
        awaited: bool,
        now: Instant,
    ) -> (Option<String>, String) {
        let tokens = match self.reduced_motion {
            true => replies.tokens(),
            false => replies.running(now),
        };
        (
            row_count(tokens, !awaited),
            thinking_note(replies.note(now)),
        )
    }

    /// The rows of the viewed sub-agent's running call ([`Viewed::running_rows`]).
    pub(in super::super) fn agent_running(
        &self,
        now: Instant,
        width: usize,
        detailed: bool,
    ) -> Option<(Laid, bool)> {
        let viewed = &self.agents.viewed;
        viewed.running_rows(now, width, detailed, self.reduced_motion)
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
