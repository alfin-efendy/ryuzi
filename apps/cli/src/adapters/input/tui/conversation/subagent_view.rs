//! The view of a background sub-agent (F12 R8) or of a teammate (R62): its prompt, or the
//! messages and lines that started the teammate's Turns, the replies and tool calls it has made so
//! far and its end, laid out as the main transcript lays out a conversation, with a call that has
//! no result yet drawn as running (fixtures/background/subagent-view-activity-120x40.json and
//! teammate-view-tools-120x40.json).

use super::super::printable;
use super::super::view::Laid;
use super::running::{wrapped, Active, Call};
use super::*;
use crate::application::driver::launcher::{Follows, Transcript};
use crate::application::session::ToolRecord;
use crate::application::tools::{RecordDetail, Report};
use crate::domain::journal::KeptResults;
use std::collections::HashMap;
use std::path::Path;

/// How many content blocks at the end of a teammate's conversation are kept for its view: there
/// the last 50 messages, of one block each (teammate-view-tools-120x40.json, mate-many-run-1).
const MATE_BLOCKS: usize = 50;

/// What a background agent said and did so far, as the Turn loop records it: kept for its view,
/// whether or not the Session keeps a journal.
pub(super) struct Said {
    /// The Model its replies name.
    model: String,
    /// The clock its replies are timed by.
    preferences: Preferences,
    records: Vec<Record>,
    /// How many records came, with those dropped since.
    came: usize,
    /// Whether they are a teammate's, which lives as long as its Session: only the last
    /// [`MATE_BLOCKS`] stay.
    mate: bool,
    /// The time and Model of each shown text block of a reply, as it came.
    labels: Vec<String>,
    /// The change each Write or Edit made, by its call's ID.
    changes: HashMap<String, tools::Change>,
    /// What else came with the results, as the journal of a Session keeps it.
    results: KeptResults,
    /// When this run of a sub-agent started: at the launch, or at the message that resumed it.
    started: Instant,
    /// When the last record came: a call with no result yet runs since then.
    since: Instant,
    /// The verb and the tips of the view's spinner row, read as the agent started.
    look: spinner::Look,
    /// What its replies came to so far, the one that streams too.
    pub(super) replies: Following,
}

/// What the footer row of an agent ends its time with: the tokens of its last reply and that
/// reply's prompt, as far as it came (spinner-token-count-120x40.json), none before one came. The
/// arrow is `↓` once the agent asked for a call, in an earlier Turn of a teammate too, and `↑`
/// until then (subagent-view-activity-120x40.json, subagent-navigation-120x40.json and
/// teammate-view-tools-120x40.json, mate-turns-run-1; chunk-7efwbsvy.js, `slt`).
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
            came: 0,
            mate: false,
            labels: Vec::new(),
            changes: HashMap::new(),
            results: KeptResults::new(),
            started,
            since: Instant::now(),
            look: spinner::read(root),
            replies: Following::default(),
        }
    }

    /// The same of a teammate, bounded.
    pub(super) fn of_a_teammate(self) -> Self {
        Self { mate: true, ..self }
    }

    /// The count of the sub-agent's footer row.
    pub(super) fn count(&self) -> Option<String> {
        row_count(self.replies.tokens(), self.replies.called)
    }

    /// What [`count`](Self::count) writes, for a later run of the sub-agent.
    pub(super) fn counted(&self) -> Following {
        self.replies.at_rest()
    }

    /// Starts the count where an earlier run of the sub-agent left it.
    pub(super) fn go_on_from(&mut self, earlier: Following) {
        self.replies = earlier;
    }

    fn push(&mut self, message: &Message, detail: Option<&RecordDetail<'_>>) {
        let first = match message {
            Message::UserBlocks(blocks) => blocks.first(),
            _ => None,
        };
        match (first, detail) {
            (
                Some(Content::ToolResult(result)),
                Some(RecordDetail::Report(Report::Ran {
                    change: Some(change),
                    ..
                })),
            ) => {
                self.changes
                    .insert(result.tool_use_id.clone(), change.clone());
            }
            (Some(Content::Text(words)), Some(RecordDetail::Tool(ToolRecord::Words(id)))) => {
                self.results.entry((*id).to_owned()).or_default().words = Some(words.clone());
            }
            (Some(Content::ToolResult(result)), Some(RecordDetail::Tool(record))) => {
                self.results
                    .insert(result.tool_use_id.clone(), record.kept());
            }
            _ => {}
        }
        if let Message::AssistantBlocks(blocks) = message {
            let label = format!("{} {}", self.preferences.clock(true), self.model);
            (self.labels).extend(std::iter::repeat_n(label, shown_texts(blocks)));
        }
        self.records.push(Record::Message(message.clone()));
        self.came += 1;
        if self.mate {
            self.drop_first();
        }
        self.since = Instant::now();
    }

    /// Drops the first messages while those after them hold [`MATE_BLOCKS`], with the labels and
    /// the changes kept for them.
    fn drop_first(&mut self) {
        let size = |record: &Record| match record {
            Record::Message(Message::UserBlocks(blocks) | Message::AssistantBlocks(blocks)) => {
                blocks.len()
            }
            _ => 1,
        };
        let mut held: usize = self.records.iter().map(size).sum();
        while held - size(&self.records[0]) >= MATE_BLOCKS {
            held -= size(&self.records[0]);
            match self.records.remove(0) {
                Record::Message(Message::AssistantBlocks(blocks)) => {
                    self.labels.drain(..shown_texts(&blocks));
                }
                Record::Message(Message::UserBlocks(blocks)) => {
                    for block in &blocks {
                        if let Content::ToolResult(result) = block {
                            self.changes.remove(&result.tool_use_id);
                            self.results.remove(&result.tool_use_id);
                        }
                    }
                }
                _ => {}
            }
        }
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

/// How many text blocks of the reply `blocks` the view shows, each with a label.
fn shown_texts(blocks: &[Content]) -> usize {
    let shown = |block: &&Content| matches!(block, Content::Text(text) if !is_blank(text));
    blocks.iter().filter(shown).count()
}

/// Counts the replies of the agent that `said` is kept of while they stream.
pub(super) fn follows(said: &Arc<Mutex<Said>>) -> Follows {
    let said = said.clone();
    Box::new(move |on| on(&mut said.lock().unwrap_or_else(|p| p.into_inner()).replies))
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
        let records = said.as_ref().map_or(0, |said| said.came);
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
            let source = Replayed {
                records: &said.records,
                results: &said.results,
                places: self.places.as_ref(),
                mcp: &self.mcp,
                flat: self.flat,
                of: Of::Agent {
                    changes: &said.changes,
                    mate,
                    works: !resting,
                },
            };
            let (mut rows, calls) = transcript(source, &mut Vec::new());
            running = calls.pending;
            for call in &mut running {
                call.phase = Phase::Running;
            }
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
        let stopped = self.agents.stopped_at(id).is_some();
        let last = match entries.last() {
            Some(Entry::Rows(rows)) => rows.last(),
            Some(Entry::Group(members)) => (members.last())
                .and_then(|member| member.detail.as_ref())
                .and_then(|(_, rows)| rows.last()),
            _ => None,
        };
        let told = last.is_some_and(|row| row.ends_with(INTERRUPTION));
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
    /// (teammate-view-tools-120x40.json, mate-turns-run-1), the tokens of its footer row on
    /// their way there, with `↑` while a reply is awaited and `↓` otherwise, and what the Model's
    /// thinking is at. The tip is the one a Turn as old as the run at its last record shows
    /// (subagent-view-activity-120x40.json, the steps enter and returned).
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
        let awaited = !said.replies.answering()
            && self.agents.viewed.running.is_empty()
            && !matches!(
                said.records.last(),
                Some(Record::Message(Message::AssistantBlocks(_)))
            );
        let glyph = spinner_frame(elapsed, self.reduced_motion);
        let (count, note) = self.reply_progress(&said.replies, awaited, now);
        let row = spinner_row(glyph, &said.look.verb, elapsed, count, &note);
        let age = said.since.saturating_duration_since(started);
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
            let mut counts = grouped::Counts::default();
            counts.add(call.counted().iter());
            let rows = call.rows(Active {
                now,
                width,
                cancel: &Cancel::default(),
                batch: false,
                still,
                hosted: true,
                counts,
                begun: false,
                thinking: None,
            });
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

    /// The view of a teammate holds the last blocks of its conversation, each reply with the time
    /// it came and each result with its change, however long the teammate goes on.
    #[test]
    fn a_teammates_records_go_with_their_labels_and_changes() {
        let mut said = Said {
            model: "opus".into(),
            preferences: Preferences::default(),
            records: Vec::new(),
            came: 0,
            mate: true,
            labels: Vec::new(),
            changes: HashMap::new(),
            results: KeptResults::new(),
            started: Instant::now(),
            since: Instant::now(),
            look: spinner::Look::default(),
            replies: Following::default(),
        };
        // Each round is a reply of three blocks, one of them with nothing to show, and a result.
        for round in 0..40 {
            said.preferences = Preferences::stopped("24-hour-utc", "", round * 60_000);
            let id = format!("toolu_{round}");
            let call = ToolUse {
                id: id.clone(),
                name: "Write".into(),
                input: Default::default(),
            };
            let text = |text: &str| Content::Text(text.into());
            let reply = vec![text(" "), text("Written."), Content::ToolUse(call)];
            said.push(&Message::AssistantBlocks(reply), None);
            let change = tools::Change {
                path: "note.txt".into(),
                before: None,
                after: Vec::new(),
                cell: None,
            };
            said.changes.insert(id.clone(), change);
            let result = Content::ToolResult(ToolResult::ran(&id, "Done.", None));
            said.push(&Message::UserBlocks(vec![result]), None);
        }
        // Thirteen rounds hold 52 blocks, and those after the first of them's reply 49.
        assert_eq!((said.came, said.records.len()), (80, 26));
        assert_eq!(said.labels.len(), 13);
        assert!(said.labels[0].starts_with("00:27"), "{:?}", said.labels);
        let kept = |round: u64| said.changes.contains_key(&format!("toolu_{round}"));
        assert_eq!((said.changes.len(), kept(26), kept(27)), (13, false, true));
    }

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
