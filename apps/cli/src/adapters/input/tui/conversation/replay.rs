//! The entries of a conversation from its records: those of a reopened Session, and of an agent in
//! its view. Its replies and calls go through [`Calls`], as those of the running Turn do, so that a
//! Session reopens as it showed (fixtures/terminal/reopened-call-kinds-120x100.json).

use std::collections::HashMap;
use std::path::PathBuf;

use super::running::Calls;
use super::*;
use crate::application::tools::workflow::is_resume_prompt;
use crate::domain::context::nested_path;
use crate::domain::journal::{Kept, KeptResults};
use crate::domain::shell_diff::ShellDiff;

/// The records of a conversation, and what else gives its entries.
pub(super) struct Source<'a> {
    pub(super) records: &'a [Record],
    /// What was kept of the calls' results beside the records.
    pub(super) results: &'a KeptResults,
    /// The places a call's file is shown from: where the Session was opened, whatever worktree the
    /// call was made in (fixtures/background/worktree-resume-120x40.json).
    pub(super) places: Option<&'a Places>,
    pub(super) mcp: &'a McpTools,
    /// The screen-reader mode draws the conversation.
    pub(super) flat: bool,
    pub(super) of: Of<'a>,
}

impl<'a> Source<'a> {
    /// The records of `reopened`, whose journal is `recorder`, drawn by the `classic` renderer or
    /// the other.
    pub(super) fn session(
        reopened: &'a Reopened,
        recorder: &'a Recorder,
        places: Option<&'a Places>,
        mcp: &'a McpTools,
        flat: bool,
        classic: bool,
    ) -> Self {
        Self {
            records: &reopened.records,
            results: &reopened.results,
            places,
            mcp,
            flat,
            of: Of::Session { recorder, classic },
        }
    }
}

/// Whose records they are, which tells what a call changed in a file.
#[derive(Clone, Copy)]
pub(super) enum Of<'a> {
    /// A Session's, whose journal has the files as they were at its checkpoints. With `classic`,
    /// the transcript starts at the last compaction, as the classic renderer's screen does after
    /// one (fixtures/context/compact-resume-120x40.json).
    Session {
        recorder: &'a Recorder,
        classic: bool,
    },
    /// An agent's.
    Agent {
        changes: Changes<'a>,
        /// A teammate's prompts are its mail and the lines typed to it.
        mate: bool,
        /// The agent works: its calls with no result yet run.
        works: bool,
    },
}

/// What tells what the calls of an agent changed.
#[derive(Clone, Copy)]
pub(super) enum Changes<'a> {
    /// The change each call made, by the call's ID.
    Kept(&'a HashMap<String, tools::Change>),
    /// Their own input, for the records are all there is of the agent ([`Call::told_by_input`]).
    /// These go on from the entry `after`, which a call among them can join.
    ByInput { after: Option<&'a Entry> },
}

/// A call with no result yet, and the checkpoint its Turn started at.
type Asked<'a> = (&'a ToolUse, Option<usize>);

struct Replay<'a> {
    source: Source<'a>,
    entries: Entries,
    calls: Calls,
    asked: HashMap<&'a str, Asked<'a>>,
    /// The Session's plan, which it wrote.
    plan: Option<&'a str>,
    /// A call of the last reply was refused or stopped, whose rows tell of the interruption.
    refused: bool,
    /// The last checkpoint, one of /rewind's points or not: the changes since then are kept under
    /// it.
    checkpoint: Option<usize>,
    /// What the files the calls changed since that checkpoint held after the last of these.
    changed: HashMap<PathBuf, Vec<u8>>,
    /// Where the Turn's entries start, and its Model.
    turn: Option<(usize, &'a str)>,
    /// The background agents the Turn launched, by the descriptions of their calls.
    launched: Vec<String>,
}

/// The transcript the records of `source` give: each prompt; each reply's text, thinking and
/// calls, as they are shown live; and each finished Turn's completion row. A call the Session's or
/// the Turn's end cut off, whose result the journal never got, says so
/// (fixtures/sessions/killed-action-continue-120x40.json, esc-interrupt-resume-120x40.json,
/// resume-picker-and-continue-120x40.json). What the Session owed and wrote later, such as 'No
/// response requested.', is not shown. With it come the calls that still run, for an agent at
/// work. The prompts a restore can go back to are added to `points`.
pub(super) fn transcript(source: Source<'_>, points: &mut Vec<Point>) -> (Entries, Calls) {
    let before = match source.of {
        Of::Agent {
            changes: Changes::ByInput { after },
            ..
        } => after,
        _ => None,
    };
    let mut replay = Replay {
        source,
        entries: before.cloned().into_iter().collect::<Vec<_>>().into(),
        calls: Calls::default(),
        asked: HashMap::new(),
        plan: None,
        refused: false,
        checkpoint: None,
        changed: HashMap::new(),
        turn: None,
        launched: Vec::new(),
    };
    replay.run(points);
    (replay.entries, replay.calls)
}

/// The entries `records` give alone.
#[cfg(test)]
pub(in super::super) fn preview(records: &[Record]) -> Vec<Entry> {
    previewed(records, &KeptResults::new())
}

/// Render saved records without installing a journal or restoring history into a live chat.
pub(in super::super) fn previewed(records: &[Record], results: &KeptResults) -> Vec<Entry> {
    let recorder = Recorder::new(Box::new(crate::application::session::Unsaved));
    let source = Source {
        records,
        results,
        places: None,
        mcp: &McpTools::new(),
        flat: false,
        of: Of::Session {
            recorder: &recorder,
            classic: false,
        },
    };
    transcript(source, &mut Vec::new()).0.into()
}

/// The record of the last compaction in `records`, by command or automatic.
pub(super) fn last_compaction(records: &[Record]) -> Option<usize> {
    let summary = |record: &Record| matches!(record, Record::Message(Message::Summary(_)));
    records.iter().rposition(summary)
}

/// The `/compact` command that left the summary `records` hold `at` that place: its checkpoint is
/// the summary's. An automatic compaction's summary is no point: the prompt after it has its own.
fn compact_command(records: &[Record], at: usize) -> Option<&Record> {
    let Record::Message(Message::Summary(_)) = records[at] else {
        return None;
    };
    records.get(at + 1).filter(|next| {
        matches!(next, Record::Command { line, .. }
            if line.split_whitespace().next() == Some("/compact"))
    })
}

/// The line `record` holds that a restore can go back to.
fn restorable(record: &Record) -> Option<String> {
    match record {
        Record::Prompt {
            message: Message::User(line) | Message::ExpandedPrompt { line, .. },
            ..
        }
        | Record::Command { line, .. } => Some(line.clone()),
        Record::Prompt {
            message: Message::UserBlocks(blocks),
            ..
        } => {
            if let Some((command, _)) = bash::user_command(blocks) {
                return Some(command);
            }
            let line: String = blocks
                .iter()
                .filter_map(|block| match block {
                    Content::Text(text) if text != USER_INTERRUPT => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            (!line.is_empty()).then_some(line)
        }
        _ => None,
    }
}

impl<'a> Replay<'a> {
    fn run(&mut self, points: &mut Vec<Point>) {
        let records = self.source.records;
        let (recorder, starts_at) = match self.source.of {
            Of::Session { recorder, classic } => {
                let starts_at = last_compaction(records).filter(|_| classic);
                (Some(recorder), starts_at)
            }
            Of::Agent { .. } => (None, None),
        };
        let checkpoints: &[usize] = recorder.map_or(&[], |recorder| recorder.checkpoints());
        let mut ahead = checkpoints.iter().copied().enumerate().peekable();
        for (at, record) in records.iter().enumerate() {
            if follows_turn(record) {
                self.settle();
            }
            if let Record::Prompt { model, .. } = record {
                self.turn = Some((self.entries.len(), super::super::resume::model_id(model)));
            }
            let checkpoint = ahead.next_if(|&(_, position)| position == at);
            if let Some((index, _)) = checkpoint {
                self.checkpoint = Some(index);
                self.changed.clear();
            }
            let command = compact_command(records, at);
            if let Record::Message(Message::Summary(summary)) = record {
                if starts_at == Some(at) {
                    self.starts_compacted(at, summary, command.and(self.checkpoint), points);
                } else if recorder.is_none() {
                    // A teammate's view starts there (team-interrupt-120x40.json, t-compact).
                    if let Of::Agent { mate: true, .. } = self.source.of {
                        self.push(compacted_entry(None, self.source.places, None));
                    }
                    self.push(Entry::Summary(summary.clone()));
                } else {
                    self.compacted(at, summary, points);
                }
            }
            if let Some((index, _)) = checkpoint {
                if let Some(line) = restorable(command.unwrap_or(record)) {
                    self.calls.collapse_call(&mut self.entries);
                    points.push(Point {
                        line,
                        sent: Instant::now(),
                        history: None,
                        transcript: self.entries.len(),
                        index,
                    });
                }
            }
            match record {
                Record::RewindSummary(boundary) => {
                    self.calls.collapse_call(&mut self.entries);
                    super::super::rewind::show_summary(
                        &mut self.entries,
                        points,
                        boundary,
                        checkpoints,
                        recorder.and_then(Recorder::transcript_path).as_deref(),
                        self.source.places.and_then(|p| p.home.as_deref()),
                    );
                }
                record => self.take(at, record),
            }
        }
        if !matches!(self.source.of, Of::Agent { works: true, .. }) {
            self.settle();
        }
        self.calls.collapse_call(&mut self.entries);
    }

    /// The classic renderer's screen starts at the compaction whose `summary` is the record `at`
    /// that place, with the last reply before it. `command` is the point of the `/compact` that
    /// asked for it.
    fn starts_compacted(
        &mut self,
        at: usize,
        summary: &str,
        command: Option<usize>,
        points: &mut Vec<Point>,
    ) {
        self.calls.collapse_call(&mut self.entries);
        let path = match self.source.of {
            Of::Session { recorder, .. } => recorder.transcript_path(),
            Of::Agent { .. } => None,
        };
        let history = journal::history(&self.source.records[..at]);
        let end = self.entries.len();
        let start = super::super::rewind::replace_compacted(
            &mut self.entries,
            points,
            compacted_entry(path, self.source.places, command),
            summary.to_owned(),
            journal::shown_reply(&history),
            end,
        );
        // The Turn that a compaction between its rounds belongs to goes on.
        if let Some((from, _)) = &mut self.turn {
            *from = (*from).max(start) - start + super::super::rewind::COMPACTED_HEAD;
        }
    }

    /// The fullscreen renderer keeps every entry, and the `summary` that is the record `at` that
    /// place goes above what the compaction kept, as it did live.
    fn compacted(&mut self, at: usize, summary: &str, points: &mut [Point]) {
        let history = journal::history(&self.source.records[..at]);
        let reply = journal::shown_reply(&history);
        let summary = summary.to_owned();
        let place = (self.calls).compacted(summary, reply, &mut self.entries, points);
        if let (Some(place), Some((from, _))) = (place, &mut self.turn) {
            *from += usize::from(*from >= place);
        }
    }

    /// Adds what `record`, the one `at` that place, leaves.
    fn take(&mut self, at: usize, record: &'a Record) {
        match record {
            // A command's record holds its expansion beside its line, a prompt's only itself.
            Record::Message(Message::User(prompt))
            | Record::Prompt {
                message: Message::User(prompt),
                ..
            } => self.prompt(prompt, true),
            Record::Message(Message::ExpandedPrompt { line, .. })
            | Record::Prompt {
                message: Message::ExpandedPrompt { line, .. },
                ..
            } => self.prompt(line, false),
            Record::Prompt {
                message: Message::UserBlocks(blocks),
                ..
            } => self.prompts(blocks),
            Record::Message(Message::Assistant(text)) => {
                self.calls.reply(text.clone(), None, &mut self.entries);
            }
            Record::Message(Message::AssistantBlocks(blocks)) => {
                self.refused = false;
                blocks.iter().for_each(|block| self.reply(block));
            }
            Record::PlanResult {
                message: Message::UserBlocks(blocks),
                review,
            } => {
                if let Some(Content::ToolResult(result)) = blocks.first() {
                    self.asked.remove(result.tool_use_id.as_str());
                    self.calls.withdraw(&result.tool_use_id, &mut self.entries);
                    let places = self.source.places;
                    super::super::plan::replay(review, places, &mut self.entries);
                }
            }
            Record::PlanWrite(Message::UserBlocks(blocks), _) => {
                if let Some(Content::ToolResult(result)) = blocks.first() {
                    let id = result.tool_use_id.as_str();
                    if let Some((call, _)) = self.asked.remove(id) {
                        self.plan = call.file_path();
                    }
                    self.answer(id, &planned(), ("", false), false);
                }
            }
            Record::Message(Message::UserBlocks(blocks))
            | Record::InvalidResultFlags {
                message: Message::UserBlocks(blocks),
                ..
            } => {
                for block in blocks {
                    match block {
                        Content::Text(text) => self.told(text),
                        Content::ToolResult(result) => self.result(at, result),
                        _ => {}
                    }
                }
            }
            Record::Command { line, result } => self.push(Entry::Submitted {
                line: line.clone(),
                result: result.clone(),
            }),
            Record::PicturesRemoved { notice, .. } | Record::Notice(notice) => {
                self.entries.push(Entry::Notice(notice.clone()));
            }
            Record::TurnEnded { elapsed_ms, clock } => self.turn_ended(*elapsed_ms, clock),
            Record::TurnError { text, status, .. } => {
                show_error(&mut self.entries, *status, text.clone());
            }
            // A sub-agent's message or an observer's report that joined the Turn, under the rows
            // of the calls before it, as it showed live. An agent's view shows no message, which
            // may be one of the conversation it was forked from.
            Record::Message(Message::System(text)) => {
                let shown = matches!(self.source.of, Of::Session { .. });
                let messages = shown.then(|| peers::replayed(text)).flatten();
                let report = observers::replayed(text, true);
                for entry in messages.into_iter().flatten().chain(report) {
                    self.push(entry);
                }
            }
            Record::RewindSummary(_)
            | Record::PlanWrite(..)
            | Record::PlanInterruption(_)
            | Record::PlanExit { .. }
            | Record::PlanResult { .. }
            | Record::PermissionMode { .. }
            | Record::Message(Message::Attached(_) | Message::Summary(_))
            | Record::QueuedRefusal
            | Record::NoResponse
            | Record::InvalidResultFlags { .. }
            | Record::Prompt { .. }
            | Record::Title(_)
            | Record::AiTitle(_) => {}
        }
    }

    /// Adds `entry` after the rows of the call that ran last.
    fn push(&mut self, entry: Entry) {
        self.calls.collapse_call(&mut self.entries);
        self.entries.push(entry);
    }

    /// The Turn is over: its calls with no result get none, and the agents it launched say how to
    /// manage them.
    fn settle(&mut self) {
        self.calls.collapse_call(&mut self.entries);
        let left: Vec<_> = self.calls.pending.iter().map(|c| c.id.clone()).collect();
        for id in left {
            self.calls.unrecorded(&id, &mut self.entries);
        }
        self.asked.clear();
        background::launches(std::mem::take(&mut self.launched), &mut self.entries);
    }

    fn turn_ended(&mut self, elapsed_ms: u64, clock: &str) {
        self.settle();
        if let Some((start, id)) = self.turn.take() {
            // The journal keeps the completion clock for the whole Turn.
            let clock = match clock.len() == 7 && clock.ends_with('M') {
                true => format!("0{clock}"),
                false => clock.to_owned(),
            };
            for entry in &mut self.entries[start..] {
                match entry {
                    Entry::Reply { label, .. } => *label = Some(format!("{clock} {id}")),
                    Entry::Agent { label, .. } => *label = format!("{clock} {id}"),
                    _ => {}
                }
            }
        }
        let elapsed = Duration::from_millis(elapsed_ms);
        self.entries.push(Entry::Row(worked_row(elapsed, clock)));
    }

    /// Adds the prompt or the command's line `prompt`; `typed`, the record holds it as it was typed.
    fn prompt(&mut self, prompt: &str, typed: bool) {
        if let Of::Agent { mate: true, .. } = self.source.of {
            if prompt != USER_INTERRUPT {
                self.entries.extend(teammates::received(prompt));
            } else {
                self.calls.collapse_call(&mut self.entries);
                self.entries
                    .extend(subagent_view::interrupted(&self.entries));
            }
            return;
        }
        // The note on missed jobs, and the prompt that resumes a workflow run, whose command has
        // its own rows: no row showed them.
        if crate::domain::cron::is_missed_note(prompt) || is_resume_prompt(prompt) {
            return;
        }
        // What a team sent the lead shows as its rows did when it came.
        if let Some(shown) = teammates::mail_entries(prompt) {
            self.entries.extend(shown);
            return;
        }
        // The two marks are at the start of the text and exclude each other: another Session's
        // message is framed, so one that quotes a run's notice stays a message.
        if let Some(entry) = peers::replayed(prompt) {
            self.entries.extend(entry);
            return;
        }
        self.entries
            .push(background::told_row(prompt).unwrap_or_else(|| {
                let line = prompt.to_owned();
                match typed {
                    true => Entry::prompt(line, Vec::new()),
                    false => Entry::Submitted {
                        line,
                        result: Vec::new(),
                    },
                }
            }));
    }

    /// Adds the prompts sent together, or a command typed in shell mode.
    fn prompts(&mut self, blocks: &[Content]) {
        if let Some(entry) = user_shell::entry(blocks) {
            self.entries.push(entry);
            return;
        }
        for (i, block) in blocks.iter().enumerate() {
            let Content::Text(text) = block else { continue };
            if let Some(entry) = peers::replayed(text) {
                self.entries.extend(entry);
            } else if let Some(row) = background::told_row(text) {
                // Ends told together are a block each.
                self.entries.push(row);
            } else if i == 0 && text == USER_INTERRUPT && blocks.len() > 1 {
                self.entries.push(Entry::Row(format!("∷ {INTERRUPTION}")));
            } else {
                let line = match i + 1 < blocks.len() {
                    true => text.strip_suffix('\n').unwrap_or(text),
                    false => text,
                };
                self.entries.push(Entry::prompt(line.into(), Vec::new()));
            }
        }
    }

    /// Adds `block` of a reply.
    fn reply(&mut self, block: &'a Content) {
        match block {
            Content::Text(text) => self.calls.reply(text.clone(), None, &mut self.entries),
            Content::Thinking {
                thinking,
                took: Some(took),
                ..
            } => (self.calls).think(thinking.clone(), *took, Instant::now(), &mut self.entries),
            Content::ToolUse(call) => {
                let context = CallContext {
                    label: &String::new,
                    places: self.source.places,
                    mcp: self.source.mcp,
                    flat: self.source.flat,
                };
                self.calls.asked(call, Instant::now(), &context);
                let by_input = matches!(
                    self.source.of,
                    Of::Agent {
                        changes: Changes::ByInput { .. },
                        ..
                    }
                );
                if let Some(asked) = self.calls.pending.last_mut().filter(|_| by_input) {
                    asked.by_input = Some(call.clone());
                }
                self.asked.insert(&call.id, (call, self.checkpoint));
            }
            _ => {}
        }
    }

    /// Adds a text that came with results or between a Turn's replies.
    fn told(&mut self, text: &str) {
        let stopped = text.trim_end_matches('\n') == INTERRUPTED && !self.refused;
        if text == USER_INTERRUPT || stopped {
            self.push(Entry::Row(format!("∷ {INTERRUPTION}")));
        } else if let Some(prompt) = tools::delivered_prompt(text) {
            self.push(Entry::prompt(prompt.to_owned(), Vec::new()));
        } else if let Some(entry) = peers::replayed(text) {
            entry.into_iter().for_each(|entry| self.push(entry));
        } else if text.contains(tools::workflow::unfinished::NOTICE) {
            background::told_row(text)
                .into_iter()
                .for_each(|row| self.push(row));
        } else if let Some(path) = nested_path(text) {
            let root = self.source.places.and_then(Places::root);
            let shown = root.and_then(|root| path.strip_prefix(root).ok());
            let shown = shown.unwrap_or(path).display().to_string();
            self.calls.attached(vec![shown], &mut self.entries);
        }
    }

    /// Adds the `result` that the record `at` that place holds, as the report of its call gave it.
    fn result(&mut self, at: usize, result: &'a ToolResult) {
        let id = result.tool_use_id.as_str();
        let Some((call, point)) = self.asked.remove(id) else {
            return;
        };
        let none = Kept::default();
        let results = self.source.results;
        let kept = results.get(id).unwrap_or(&none);
        let content = result.content.as_str();
        let failed = result.outcome == Outcome::Ran(Some(true));
        self.refused |= !matches!(result.outcome, Outcome::Ran(_));
        let report = match result.outcome {
            Outcome::Unknown => return self.calls.unrecorded(id, &mut self.entries),
            Outcome::Ran(_) => self.ran(call, content, failed, kept, point),
            Outcome::NotRun if content == tools::CANCELLED => {
                return self.calls.cancelled(id, &mut self.entries);
            }
            // The worktree that a stopped sub-agent left can follow the words.
            Outcome::NotRun if content.starts_with(REJECTED) => {
                match self.rejected(at, call, kept, point) {
                    Some(report) => report,
                    None => return self.calls.cancelled(id, &mut self.entries),
                }
            }
            Outcome::NotRun => match kept.redirection {
                Some(source) => Report::RedirectionDenied(source),
                None if kept.hook => Report::Denied,
                None => tools::refusal(&call.name, content),
            },
        };
        if call.name == tools::question::SPEC.name {
            self.questions(call, &report, kept);
        }
        if call.name == "Agent" && matches!(report, Report::Ran { .. }) && !failed {
            self.agent(call, content, kept);
        }
        if kept.words.is_some() {
            // It asked in its place, which left the words added to the Yes before.
            self.calls.select(id, &mut self.entries);
            self.calls.said.clone_from(&kept.words);
        }
        self.answer(id, &report, (content, kept.hook), failed);
        if call.name == tools::plan::ENTER.name && report == Report::Rejected {
            // A separate tool marker follows both No and an ordinary Escape before the question.
            // Replacement can leave no tool marker at all.
            let entering = match tool_marker(self.source.records, at + 1) {
                Some(_) => Entering::Declined,
                None => Entering::Interrupted,
            };
            self.calls.stayed_out_of_plan(entering, &mut self.entries);
        }
    }

    /// Hands the call `id` its `report`, as the event of its answer does live.
    fn answer(&mut self, id: &str, report: &Report, said: (&str, bool), failed: bool) {
        // The Session's count of changed lines is of what ran since it opened.
        let mut uncounted = SessionUsage::new();
        (self.calls).answered(id, report, said, failed, &mut self.entries, &mut uncounted);
    }

    /// The report of `call`, which ran with the result `content`.
    fn ran(
        &mut self,
        call: &ToolUse,
        content: &str,
        failed: bool,
        kept: &Kept,
        point: Option<usize>,
    ) -> Report {
        if call.name == "Edit" && !failed && self.plan.is_some() && call.file_path() == self.plan {
            return planned();
        }
        let grant = permission::Grant::Workspace;
        let used = kept.used.as_ref();
        let number = |key: &str| used.and_then(|used| used[key].as_u64());
        match call.name.as_str() {
            "WebSearch" => {
                if let Some(requests) = number("searchCount") {
                    return Report::Searched { grant, requests };
                }
            }
            "WebFetch" => {
                let status = used.and_then(|used| used["status"].as_str());
                if let (Some(bytes), Some(status)) = (number("bytes"), status) {
                    let receipt = tools::web_fetch::Receipt {
                        bytes: bytes as usize,
                        status: status.to_owned(),
                    };
                    return Report::Fetched { grant, receipt };
                }
            }
            name if tools::worktree::is_tool(name) || tools::cron::is_tool(name) => {
                if let Some(record) = used {
                    let record = record.clone();
                    return Report::Worktree { grant, record };
                }
            }
            name if name.starts_with("mcp__") => {
                return Report::Mcp {
                    grant,
                    record: None,
                    blocks: false,
                };
            }
            "Bash" => {
                let diff = used.map(|used| ShellDiff::from_record(&used["bashEditDiff"]));
                if let Some(diff) = diff.flatten() {
                    let run = tools::ShellRun {
                        diff: Some(Box::new(diff)),
                        ..tools::ShellRun::default()
                    };
                    return Report::Ran {
                        grant,
                        shell: Some(run),
                        change: None,
                    };
                }
            }
            _ => {}
        }
        let change = match failed {
            true => None,
            false => self.change(call, content, point),
        };
        Report::Ran {
            grant,
            shell: None,
            change,
        }
    }

    /// What the file change `call` made, from its input and the file as the Turn found it or as
    /// the calls before this one left it.
    fn change(
        &mut self,
        call: &ToolUse,
        content: &str,
        point: Option<usize>,
    ) -> Option<tools::Change> {
        let recorder = match self.source.of {
            Of::Agent { changes, .. } => {
                return match changes {
                    Changes::Kept(changes) => changes.get(&call.id).cloned(),
                    Changes::ByInput { .. } => None,
                }
            }
            Of::Session { recorder, .. } => recorder,
        };
        if call.name == "NotebookEdit" {
            return tools::Change::recorded_cell(call, Some(content));
        }
        let (path, before) = recorder.file_before(point?, call)?;
        let before = self.changed.get(&path).cloned().or(before);
        let change = tools::Change::recorded(call, path, before)?;
        let after = change.after.clone();
        self.changed.insert(change.path.clone(), after);
        Some(change)
    }

    /// The report of `call`, which the user refused or stopped, once its rows have what they take;
    /// none when it was not run since the Turn was replaced.
    fn rejected(
        &mut self,
        at: usize,
        call: &ToolUse,
        kept: &Kept,
        point: Option<usize>,
    ) -> Option<Report> {
        let phase = match (kept.rejected, kept.stopped) {
            (true, _) => Phase::Asking,
            (_, true) => Phase::Running,
            // An older journal kept neither.
            _ => tool_marker(self.source.records, at).or_else(|| {
                let silent = call.name == "ToolSearch" || call.name == tools::plan::ENTER.name;
                silent.then_some(Phase::Running)
            })?,
        };
        let change = match call.name.as_str() {
            "NotebookEdit" => tools::Change::recorded_cell(call, None),
            "Edit" => self.unmade(call, point),
            _ => None,
        };
        let shown = self.calls.select(&call.id, &mut self.entries)?;
        shown.phase = phase;
        if change.is_some() {
            shown.hunks = preview_hunks(call, change.as_ref());
            shown.change = change;
        }
        Some(Report::Rejected)
    }

    /// What the refused Edit `call` would have made of its file as that is now, or of the text it
    /// names alone once the file has it no more or is gone
    /// (fixtures/terminal/reopened-refused-edits-120x100.json, changed).
    fn unmade(&self, call: &ToolUse, point: Option<usize>) -> Option<tools::Change> {
        let recorded = match self.source.of {
            Of::Session { recorder, .. } => point.and_then(|at| recorder.file_now(at, call)),
            Of::Agent { .. } => None,
        };
        let (path, now) = recorded.or_else(|| {
            let path = PathBuf::from(call.file_path()?);
            let now = std::fs::read(&path).ok();
            Some((path, now))
        })?;
        tools::Change::recorded(call, path.clone(), now).or_else(|| {
            let old = call.text("old_string")?.as_bytes().to_vec();
            tools::Change::recorded(call, path, Some(old))
        })
    }

    /// The questions of `call` leave what their dialog left.
    fn questions(&mut self, call: &ToolUse, report: &Report, kept: &Kept) {
        let items = tools::question::asked(call);
        let left = match report {
            Report::Ran { .. } => super::super::question::answered(&items, Vec::new(), |item| {
                let given = &kept.used.as_ref()?["answers"][item.question.as_str()];
                given.as_str().map(str::to_owned)
            }),
            Report::Rejected if !self.asks() => None,
            Report::Rejected | Report::Declined => Some(super::super::question::declined(&items)),
            _ => None,
        };
        if let Some(entry) = left {
            self.push(entry);
        }
    }

    /// Whether the call the user refused had asked.
    fn asks(&self) -> bool {
        (self.calls.call.as_ref()).is_some_and(|call| call.phase == Phase::Asking)
    }

    /// Takes what the sub-agent of `call` handed back in `content` and came to, or that it was
    /// launched.
    fn agent(&mut self, call: &ToolUse, content: &str, kept: &Kept) {
        let said = tools::agent::final_message(content);
        // An agent's view lists none of the agents it launched to manage.
        let lists = matches!(self.source.of, Of::Session { .. });
        if lists && said.is_none() && !content.starts_with(tools::team::SPAWNED) {
            let description = call.text("description").unwrap_or_default();
            let title = web_permission_text(description, false).into_owned();
            self.launched.push(title);
        }
        if let Some(shown) = self.calls.select(&call.id, &mut self.entries) {
            shown.done = (said.as_ref())
                .map(|_| Call::agent_done(tools::agent::totals(kept.used.as_ref(), content)));
            shown.result = said.map(|text| Call::agent_text(&text, shown.flat));
        }
    }
}

/// The report of a call that changed the Session's plan, whose rows tell nothing of the change.
fn planned() -> Report {
    let change = tools::Change {
        path: PathBuf::new(),
        before: None,
        after: Vec::new(),
        cell: None,
    };
    Report::Ran {
        grant: permission::Grant::PlanFile,
        shell: None,
        change: Some(change),
    }
}

/// Whether `record` comes once the Turn before it is over: a prompt, or the error it ended with.
fn follows_turn(record: &Record) -> bool {
    matches!(
        record,
        Record::Message(Message::User(_) | Message::ExpandedPrompt { .. })
            | Record::Prompt { .. }
            | Record::TurnError { .. }
    )
}
