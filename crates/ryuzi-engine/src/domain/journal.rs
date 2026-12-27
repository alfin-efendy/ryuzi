//! A Session's journal as the Session sees it (ADR 0010, part 4; the original product design
//! "Data, recovery and trust"): the records that keep its Conversation History, each made durable
//! as the Turn produces it, and how a reopened Session reads them back. A Turn's prompt is recorded
//! before its request, a reply before any Action it asks for runs, and each Action's result as soon
//! as it has one. A reopened Session keeps the valid prefix and never runs an Action again: one
//! whose start was recorded without a result gets the unknown outcome, and a Turn left without a
//! reply is closed by one that says none was requested (fixtures/sessions/print-killed-action.json,
//! print-torn-record.json, esc-interrupt-resume-120x40.json).

use std::collections::{BTreeMap, HashMap, HashSet};

use super::action::{Content, Outcome, ToolResult, ToolUse};
use super::context::{Attachment, Count, Reading, RestoredSkills};
use super::image::Removal;
use super::permission::{Mode, Source};
use super::session::{ContextAnchor, Message};
use super::turn;

/// Volume and full file ID from the open plan handle.
pub type PlanFileId = (u64, [u8; 16]);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanDecision {
    Approved { shown_plan_digest: Option<String> },
    Feedback(String),
    Stopped,
}

/// The snapshot used for a decision, independent of later file changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanReview {
    pub plan: Option<String>,
    pub path: Option<String>,
    pub decision: PlanDecision,
}

impl PlanReview {
    // The durable start precedes any Write in this reply. Apply the snapshot
    // at the result, both live and when reconstructing history.
    pub fn echo(&self, message: &mut Message, id: &str) {
        let (Some(plan), Some(path)) = (&self.plan, &self.path) else {
            return;
        };
        if let Message::AssistantBlocks(blocks) = message {
            for block in blocks {
                if let Content::ToolUse(call) = block {
                    if call.id == id && call.name == "ExitPlanMode" {
                        call.input.insert("plan".into(), plan.clone().into());
                        call.input
                            .insert("planFilePath".into(), path.clone().into());
                    }
                }
            }
        }
    }
}

/// The reply that closes a Turn the journal left without one: the comparator's synthetic reply, a
/// short functional message kept under ADR 0025.
pub const NO_RESPONSE: &str = "No response requested.";
/// The text that follows an interrupted tool call (ADR 0025).
pub const INTERRUPTED: &str = "[Request interrupted by user for tool use]";

/// A cut names the selected record on the current journal chain. The disk
/// adapter translates record positions to UUIDs. A restored prefix can stand
/// alone when the first retained Turn is itself rewound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewindSummary {
    pub cut: Option<usize>,
    pub omitted: Vec<usize>,
    pub before: bool,
    pub count: Option<usize>,
    pub context: String,
    pub summary: String,
}

/// Start of each active Turn, keyed by its prompt record, including attachments.
pub type Starts = std::collections::BTreeMap<usize, usize>;

impl RewindSummary {
    pub fn apply(&self, history: &mut Vec<Message>, starts: &mut Starts) {
        // Older summaries can omit failed or withdrawn Turns as a unit.
        for id in self.omitted.iter().rev() {
            if let Some(start) = starts.remove(id) {
                let end = starts
                    .range(*id..)
                    .next()
                    .map_or(history.len(), |(_, &i)| i);
                history.drain(start..end);
                for (_, i) in starts.range_mut(*id..) {
                    *i -= end - start;
                }
            }
        }
        let offset = match self.cut {
            Some(id) => match starts.get(&id) {
                Some(&at) => at,
                None => return,
            },
            None => history.len(),
        };
        let summary = Message::UserBlocks(vec![Content::Text(self.summary.clone())]);
        if !self.before {
            history.truncate(offset);
            history.push(summary);
            starts.retain(|id, _| Some(*id) < self.cut);
        } else {
            history.splice(..offset, [summary]);
            starts.retain(|id, _| self.cut.is_some_and(|cut| *id >= cut));
            let mut first_prompt = None;
            for start in starts.values_mut() {
                *start = *start - offset + 1;
                let i = *start + usize::from(matches!(history[*start], Message::Attached(_)));
                first_prompt.get_or_insert(i);
                let blocks = match &mut history[i] {
                    Message::User(text) => vec![Content::Text(std::mem::take(text))],
                    Message::ExpandedPrompt { metadata, body, .. } => {
                        let mut blocks = vec![Content::Text(std::mem::take(metadata))];
                        if !body.is_empty() {
                            blocks.push(Content::Text(std::mem::take(body)));
                        }
                        blocks
                    }
                    Message::UserBlocks(_) => continue,
                    _ => unreachable!("a Turn starts with its prompt"),
                };
                history[i] = Message::UserBlocks(blocks);
            }
            // A repeated cut at the same Turn already has a slot.
            if let Some(i) = first_prompt {
                if !matches!(history.get(i+1), Some(Message::System(s)) if s.is_empty()) {
                    history.insert(i + 1, Message::System(String::new()));
                    for later in starts.values_mut().skip(1) {
                        *later += 1;
                    }
                }
            }
        }
        expand_replies(history);
    }
}

/// Retained plain replies use the same representation as journal replies.
pub fn expand_replies(history: &mut [Message]) {
    for message in history {
        if let Message::Assistant(text) = message {
            *message = Message::AssistantBlocks(vec![Content::Text(std::mem::take(text))]);
        }
    }
}

/// What set the mode on a permission-mode row. Plan approvals and legacy
/// question switches are indistinguishable and carry no mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeOrigin {
    Key,
    QuestionSwitch,
    Unmarked,
}

/// The shell can restore a question switch in fewer cases than a prompt or key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedMode {
    PromptOrKey(Mode),
    QuestionSwitch,
}

/// One record of a Session's journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    /// A message of the Conversation History: a prompt (a Turn's start), a reply's blocks (the
    /// durable start of each Action it asks for), a user message of results (each Action's
    /// durable result) and interruptions, or a system message.
    Message(Message),
    /// A fork keeps the decision without inheriting the writing handle's identity.
    PlanWrite(Message, Option<PlanFileId>),
    PlanInterruption(Message),
    PlanResult {
        message: Message,
        review: PlanReview,
    },
    PlanExit {
        message: Message,
        path: Option<String>,
    },
    PermissionMode {
        mode: Mode,
        origin: ModeOrigin,
    },
    /// A separate tool interruption marker written at a permission question
    /// while a prompt was waiting. The marker alone also occurs after a running call.
    QueuedRefusal,
    RewindSummary(RewindSummary),
    /// A saved message with non-boolean result flags. History treats them as absent.
    /// Keep the block indices so replay cannot infer a successful Action from them.
    InvalidResultFlags {
        message: Message,
        indices: Vec<usize>,
    },
    /// A Turn's prompt with the Provider-qualified Model it was sent to, `provider::id` as
    /// [`ModelRef::qualified`](super::model::ModelRef::qualified) writes it (ADR 0008, ADR 0036);
    /// a prompt recorded without one is a [`Message::User`].
    Prompt {
        message: Message,
        model: String,
    },
    /// The title the user gave the Session (`--name`); the last one recorded names it.
    Title(String),
    /// A helper suggestion, subordinate to an explicit Session title.
    AiTitle(String),
    /// A local command and its visible result. Neither enters Conversation History.
    Command {
        line: String,
        result: Vec<String>,
    },
    /// The notice that a request went again without a picture, after its reply, with what a
    /// reopened Session replaces again. It enters no Conversation History.
    PicturesRemoved {
        notice: String,
        removal: Removal,
    },
    /// What the shell said to the person outside a Turn, as of a worktree that is gone. It enters
    /// no Conversation History.
    Notice(String),
    /// The reply a reopened Session gives a Turn the journal left unanswered.
    NoResponse,
    /// A sent request failed. Its diagnostic closes the Turn without adding a message.
    TurnError {
        text: String,
        status: Option<u16>,
        kind: Option<String>,
    },
    /// A Turn finished after `elapsed_ms` at the local time `clock`, as its completion row says.
    TurnEnded {
        elapsed_ms: u64,
        clock: String,
    },
}

/// What a journal keeps of a call's result beside the text the Model reads: by it the transcript
/// its records give shows the call as it showed while the Session ran.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// What the tool reported of the call, or the text of the error that kept it from that.
    pub used: Option<serde_json::Value>,
    /// The user refused the call before it ran.
    pub rejected: bool,
    /// The user stopped the call once it was allowed to run.
    pub stopped: bool,
    /// A PreToolUse hook blocked the call.
    pub hook: bool,
    /// The source of the rule that denied a file its command redirects.
    pub redirection: Option<Source>,
    /// The words the user added to his Yes.
    pub words: Option<String>,
}

/// What a journal keeps of the results, by the IDs of their calls.
pub type KeptResults = BTreeMap<String, Kept>;

/// A Session read back from its journal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reopened {
    /// Reported size through the last reply on the selected chain.
    pub context_anchor: ContextAnchor,
    /// Mode of the last eligible shell row, only if still current on the selected chain.
    pub saved_mode: Option<SavedMode>,
    /// Recipient binding shared by all records, absent for mixed or unbound histories.
    pub recipient: Option<String>,
    /// The Session ID that scopes the recipient binding.
    pub id: Option<String>,
    /// The records as they were kept, which the transcript is drawn from.
    pub records: Vec<Record>,
    /// What the journal keeps of the calls' results beside their records.
    pub results: KeptResults,
    /// The Conversation History to send: the kept messages, then the repairs'.
    pub history: Vec<Message>,
    pub starts: Starts,
    pub summarized_prefix: bool,
    pub restored_skills: RestoredSkills,
    /// What the reopened Session owes its journal, written before its next prompt or summary: a result for
    /// each Action whose start has none, then a reply for a Turn left on the user's side, then the
    /// notice of the workflow runs that did not finish.
    pub repairs: Vec<Record>,
    /// The Provider-qualified Model the last recorded prompt was sent to, if any.
    pub route: Option<String>,
    /// Tasks read back from the Session's task files, in ascending ID order.
    pub tasks: Vec<serde_json::Value>,
    /// The worktree the Session was in when it ended. A fork begins without it.
    pub worktree: Option<super::worktree::resuming::Stay>,
}

/// A restore inside the kept suffix keeps surviving prefix summaries. Each
/// waits for the next prompt, command, or summary, just like repairs on reopen.
pub fn restore_prefixes(mut records: Vec<Record>, prefixes: Vec<RewindSummary>) -> Reopened {
    let base = records.len();
    let mut owed = Vec::with_capacity(prefixes.len());
    for mut prefix in prefixes {
        prefix.cut = prefix.cut.filter(|&id| id < base);
        prefix.omitted.retain(|&id| id < base);
        records.push(Record::RewindSummary(prefix.clone()));
        owed.push(Record::RewindSummary(prefix));
    }
    let mut reopened = reopen(records);
    owed.extend(reopened.repairs);
    reopened.repairs = owed;
    reopened
}

/// Reads a Session back from the valid `records` of its journal.
pub fn reopen(records: Vec<Record>) -> Reopened {
    reopen_with_renames(records, false)
}

/// The shell replays an explicit rename on the next request. Print
/// continues to exclude local commands, even when reading a shell journal.
pub fn reopen_with_renames(records: Vec<Record>, replay: bool) -> Reopened {
    let (kept, starts, summarized_prefix, restored_skills) = project(&records, replay);
    // A prefix summary with a retained suffix leaves that suffix's ending intact.
    let last = records.iter().rev().find(|r| {
        !matches!(
            r,
            Record::Command { .. }
                | Record::Title(_)
                | Record::AiTitle(_)
                | Record::TurnEnded { .. }
                | Record::PermissionMode { .. }
                | Record::PicturesRemoved { .. }
                | Record::Notice(_)
        ) && !matches!(r, Record::RewindSummary(b) if b.before && b.cut.is_some())
    });
    let repairs = if matches!(
        last,
        Some(Record::TurnError { .. } | Record::RewindSummary(_))
    ) {
        Vec::new()
    } else {
        repairs(&kept)
    };
    let history = if repairs.is_empty() {
        kept
    } else {
        let mut all = records.clone();
        all.extend(repairs.iter().cloned());
        project(&all, replay).0
    };
    let route = records.iter().rev().find_map(|record| match record {
        Record::Prompt { model, .. } => Some(model.clone()),
        _ => None,
    });
    Reopened {
        context_anchor: ContextAnchor::default(),
        saved_mode: None,
        recipient: None,
        id: None,
        history,
        starts,
        summarized_prefix,
        restored_skills,
        records,
        results: KeptResults::new(),
        repairs,
        route,
        tasks: Vec::new(),
        worktree: None,
    }
}

impl Reopened {
    /// The Turn the journal left unanswered, taken out of the history: its last message from the
    /// user's side, which a Session handed over in that Turn sends again, and the context
    /// recorded after it, such as a hook's. A reply that ended in calls with no result leaves the
    /// records and the history whole, what it said before them too, and the repairs that would
    /// close the Turn are dropped (fixtures/background/slash-background-120x40.json, `busy` and
    /// `busyTool`; chunk-5gvh4fmz.js `lPn`). `None` when the Turn was answered.
    pub fn take_unanswered_turn(&mut self) -> Option<(Message, Vec<Message>)> {
        let history = project(&self.records, false).0;
        let lost: HashSet<String> = unanswered(&history)
            .into_iter()
            .map(|call| call.id.clone())
            .collect();
        let at = history.iter().rposition(from_user)?;
        if lost.is_empty() && history[at + 1..].iter().any(from_model) {
            return None;
        }
        let asked = self.records.iter().rposition(|record| match record {
            Record::Prompt { message, .. }
            | Record::Message(message)
            | Record::PlanWrite(message, _)
            | Record::PlanInterruption(message)
            | Record::PlanExit { message, .. }
            | Record::PlanResult { message, .. }
            | Record::InvalidResultFlags { message, .. } => from_user(message),
            Record::QueuedRefusal => true,
            _ => false,
        })?;
        let after = self.records.split_off(asked + 1);
        let kept = after
            .into_iter()
            .filter(|record| !matches!(record, Record::Message(message) if from_model(message)));
        self.records.extend(kept);
        for record in &mut self.records {
            if let Record::Message(Message::AssistantBlocks(blocks)) = record {
                blocks.retain(
                    |block| !matches!(block, Content::ToolUse(call) if lost.contains(&call.id)),
                );
            }
        }
        self.history = project(&self.records, false).0;
        self.repairs.clear();
        let context = self.history.split_off(at + 1);
        Some((self.history.pop()?, context))
    }
}

/// Whether `message` is a prompt or results, which a reply answers.
fn from_user(message: &Message) -> bool {
    matches!(
        message,
        Message::User(_) | Message::ExpandedPrompt { .. } | Message::UserBlocks(_)
    )
}

fn from_model(message: &Message) -> bool {
    matches!(message, Message::Assistant(_) | Message::AssistantBlocks(_))
}

/// Like the picker, prefer the last explicit title over the last AI title.
pub fn title(records: &[Record]) -> Option<&str> {
    let mut generated = None;
    for record in records.iter().rev() {
        match record {
            Record::Title(title) => return Some(title),
            Record::AiTitle(title) if generated.is_none() => generated = Some(title.as_str()),
            _ => {}
        }
    }
    generated
}

/// Only an explicit, successful /rename changes the composer name. Editing
/// the picker title leaves the last such name in place.
pub fn renamed(record: &Record) -> Option<&str> {
    let Record::Command { line, result } = record else {
        return None;
    };
    let (command, name) = line.split_once(' ')?;
    let output = result.first()?.strip_prefix("Session renamed to: ")?;
    (matches!(command, "/rename" | "/name") && output == name).then_some(name)
}

/// The colour a /color set, as its answer names it: a name of its list, or `default` for a reset
/// (fixtures/terminal/prompt-bar-colour-120x40.json). A refused name sets none.
pub fn colored(record: &Record) -> Option<&str> {
    let Record::Command { line, result } = record else {
        return None;
    };
    if line.split(' ').next() != Some("/color") {
        return None;
    }
    match result.first()?.as_str() {
        "Session color reset to default" => Some("default"),
        output => output.strip_prefix("Session color set to: "),
    }
}

/// The Conversation History `records` keep. The results of one reply, recorded one by one as
/// each Action ended, and the interruption after them join into one user message, as the Turn
/// kept them.
pub fn history(records: &[Record]) -> Vec<Message> {
    project(records, false).0
}

fn project(
    records: &[Record],
    replay_renames: bool,
) -> (Vec<Message>, Starts, bool, RestoredSkills) {
    let mut history: Vec<Message> = Vec::new();
    let mut skills = RestoredSkills::default();
    let mut starts = Starts::new();
    let mut prefix = false;
    // A compaction's restored reads stay before the next prompt, unlike a prompt's own files.
    let mut restored = None;
    for (id, record) in records.iter().enumerate() {
        let message = match record {
            Record::RewindSummary(boundary) => {
                restored = None;
                boundary.apply(&mut history, &mut starts);
                prefix |= boundary.before;
                continue;
            }
            Record::Message(Message::Summary(summary)) => {
                skills.collect_loads(&history);
                compact(&mut history, summary.clone());
                restored = history.len().checked_sub(1);
                starts.clear();
                prefix = false;
                continue;
            }
            // The record can remain after credential masking dropped its only thinking block.
            Record::Message(Message::AssistantBlocks(blocks)) if blocks.is_empty() => continue,
            Record::PlanResult { message, review } => {
                if let Message::UserBlocks(blocks) = message {
                    if let (Some(Content::ToolResult(result)), Some(assistant)) = (
                        blocks.first(),
                        history
                            .iter_mut()
                            .rev()
                            .find(|m| matches!(m, Message::AssistantBlocks(_))),
                    ) {
                        review.echo(assistant, &result.tool_use_id);
                    }
                }
                message.clone()
            }
            Record::PermissionMode { .. }
            | Record::TurnError { .. }
            | Record::PicturesRemoved { .. }
            | Record::Notice(_) => continue,
            Record::PlanWrite(message, _)
            | Record::PlanInterruption(message)
            | Record::PlanExit { message, .. }
            | Record::Message(message)
            | Record::InvalidResultFlags { message, .. } => message.clone(),
            Record::Prompt { message, .. } => {
                // A prompt submitted after a refused result closes that batch.
                // At the end of the file, reopen still repairs outstanding calls.
                discard_unanswered(&mut history);
                message.clone()
            }
            Record::QueuedRefusal => Message::UserBlocks(vec![Content::Text(INTERRUPTED.into())]),
            Record::NoResponse => Message::AssistantBlocks(vec![Content::Text(NO_RESPONSE.into())]),
            // The opening /clear checkpoint refers to the start of the new
            // Session. The command itself is never sent (ADR 0027).
            Record::Command { line, .. } if id == 0 && line.starts_with("/clear") => {
                starts.insert(id, 0);
                continue;
            }
            Record::Command { .. } if replay_renames => {
                let Some(name) = renamed(record) else {
                    continue;
                };
                // picker-search-and-rename measures the reminder's length
                // and name only. Its wording is local.
                Message::UserBlocks(vec![
                    Content::Text(format!(
                        "<command-name>/rename</command-name>\n            <command-message>rename</command-message>\n            <command-args>{name}</command-args>\n"
                    )),
                    Content::Text(format!(
                        "<local-command-stdout>Session renamed to: {name}</local-command-stdout>\n"
                    )),
                    Content::Text(format!(
                        "<system-reminder>The user renamed this session to \"{name}\". \
                         This is the current name of the conversation.</system-reminder>"
                    )),
                ])
            }
            Record::TurnEnded { .. }
            | Record::Title(_)
            | Record::AiTitle(_)
            | Record::Command { .. } => continue,
        };
        let prompt = matches!(record, Record::Prompt { .. });
        if prompt || matches!(message, Message::User(_) | Message::ExpandedPrompt { .. }) {
            let attached = matches!(history.last(), Some(Message::Attached(_)))
                && restored.take() != Some(history.len() - 1);
            starts.insert(id, history.len() - usize::from(attached));
        }
        if prompt {
            super::session::push_prompt(&mut history, message);
        } else {
            push_message(&mut history, message);
        }
    }
    (history, starts, prefix, skills)
}

/// Results and interruption text share a user message, live and on reopen. A follow-up's text
/// joins it where the request had it: before the system messages that came after the results.
pub fn push_message(history: &mut Vec<Message>, message: Message) {
    let system = |message: &Message| matches!(message, Message::System(_));
    let end = match turn::is_follow_up(&message) {
        true => history.iter().rposition(|message| !system(message)),
        false => history.len().checked_sub(1),
    };
    match (end.map(|end| &mut history[end]), message) {
        (Some(Message::UserBlocks(joined)), Message::UserBlocks(blocks)) => joined.extend(blocks),
        (_, message) => history.push(message),
    }
}

/// A summary replaces the earlier context, never the transcript. A compaction
/// between tool rounds retains the complete latest exchange.
pub fn compact(history: &mut Vec<Message>, summary: String) {
    if let Some(start) = paired_tool_tail(history) {
        history.splice(..start, [Message::Summary(summary)]);
        return;
    }
    let restored = restored_reads(history);
    let last = history.pop().filter(|message| match message {
        Message::Assistant(_) => true,
        Message::AssistantBlocks(blocks) => !blocks
            .iter()
            .any(|block| matches!(block, Content::ToolUse(_))),
        _ => false,
    });
    history.clear();
    history.push(Message::Summary(summary));
    history.extend(last);
    if !restored.is_empty() {
        history.push(Message::Attached(restored));
    }
}

/// The Model's last message, when the classic renderer's screen keeps it and what follows it as
/// the history is compacted: the next request carries it, and the Model had replied before it
/// (fixtures/context/compact-classic-120x40.json).
pub fn shown_reply(history: &[Message]) -> Option<&Message> {
    let start = paired_tool_tail(history)
        .or_else(|| finished_reply(history.last()?).then(|| history.len() - 1))?;
    let replied = |m: &Message| matches!(m, Message::Assistant(_) | Message::AssistantBlocks(_));
    history[..start]
        .iter()
        .any(replied)
        .then(|| &history[start])
}

/// A reply in words that calls no tool and is not the one that closes a Turn left without one.
fn finished_reply(message: &Message) -> bool {
    match message {
        Message::Assistant(text) => text != NO_RESPONSE,
        Message::AssistantBlocks(blocks) => {
            !matches!(blocks.as_slice(), [Content::Text(text)] if text == NO_RESPONSE)
                && !blocks
                    .iter()
                    .any(|block| matches!(block, Content::ToolUse(_)))
        }
        _ => false,
    }
}

/// A finished text reply after a paired tool round is retained outside the summary request.
pub fn completed_tool_reply(history: &[Message]) -> bool {
    let Some((last, earlier)) = history.split_last() else {
        return false;
    };
    finished_reply(last) && paired_tool_tail(earlier).is_some()
}

/// Rebuild the Read attachments from the completed calls and their recorded results, as a
/// prompt's mentioned files are attached (followup/manual-tool, request 8). The newest
/// successful read of each file supplies its text without repeating the Action.
fn restored_reads(history: &[Message]) -> Vec<Attachment> {
    let mut calls = HashMap::new();
    let mut files: Vec<Attachment> = Vec::new();
    for message in history {
        match message {
            Message::AssistantBlocks(blocks) => {
                for call in blocks.iter().filter_map(|block| match block {
                    Content::ToolUse(call) if call.name == "Read" => Some(call),
                    _ => None,
                }) {
                    if let Some(path) = call.file_path() {
                        let number = |key: &str| call.input.get(key)?.as_f64().map(Count);
                        let reading = match (number("offset"), number("limit")) {
                            (None, None) => Reading::Whole,
                            (offset, limit) => Reading::Lines {
                                offset: offset.unwrap_or(Count(1.0)),
                                limit: limit.unwrap_or(Count(f64::INFINITY)),
                            },
                        };
                        calls.insert(call.id.as_str(), (path, reading));
                    }
                }
            }
            Message::UserBlocks(blocks) => {
                for result in blocks.iter().filter_map(|block| match block {
                    Content::ToolResult(result)
                        if matches!(result.outcome, Outcome::Ran(None | Some(false)))
                            && result.image.is_none() =>
                    {
                        Some(result)
                    }
                    _ => None,
                }) {
                    if let Some((path, reading)) = calls.remove(result.tool_use_id.as_str()) {
                        files.retain(|file| file.path.as_os_str() != path);
                        files.push(Attachment {
                            path: path.into(),
                            reading,
                            numbered: result.content.clone(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    files
}

/// The assistant call and its complete results, with any subsequent system notes.
pub fn paired_tool_tail(history: &[Message]) -> Option<usize> {
    let start = history.iter().rposition(|message| {
        matches!(message, Message::Assistant(_) | Message::AssistantBlocks(_))
    })?;
    let Message::AssistantBlocks(blocks) = &history[start] else {
        return None;
    };
    (blocks
        .iter()
        .any(|block| matches!(block, Content::ToolUse(_)))
        && history[start + 1..]
            .iter()
            .all(|message| matches!(message, Message::UserBlocks(_) | Message::System(_)))
        && unanswered(&history[start..]).is_empty())
    .then_some(start)
}

/// Calls are decided before the next reply starts. Only the last reply
/// can still lack results when a Turn is interrupted.
pub fn unanswered(history: &[Message]) -> Vec<&ToolUse> {
    let replied = history.iter().rposition(|message| {
        matches!(message, Message::Assistant(_) | Message::AssistantBlocks(_))
    });
    if let Some(Message::AssistantBlocks(blocks)) = replied.map(|at| &history[at]) {
        let answered: HashSet<&str> = history[replied.unwrap_or_default() + 1..]
            .iter()
            .flat_map(|message| match message {
                Message::UserBlocks(blocks) => blocks.as_slice(),
                _ => &[],
            })
            .filter_map(|block| match block {
                Content::ToolResult(result) => Some(result.tool_use_id.as_str()),
                _ => None,
            })
            .collect();
        return blocks
            .iter()
            .filter_map(|block| match block {
                Content::ToolUse(call) if !answered.contains(call.id.as_str()) => Some(call),
                _ => None,
            })
            .collect();
    }
    Vec::new()
}

/// Keep the recorded text and completed calls when the journal refused a
/// result. The raw call stays on disk for recovery if the Session ends here.
pub fn discard_unanswered(history: &mut Vec<Message>) {
    let missing: Vec<_> = unanswered(history)
        .into_iter()
        .map(|call| call.id.clone())
        .collect();
    if missing.is_empty() {
        return;
    }
    if let Some(at) = history
        .iter()
        .rposition(|m| matches!(m, Message::AssistantBlocks(_)))
    {
        if let Message::AssistantBlocks(blocks) = &mut history[at] {
            blocks.retain(|b| !matches!(b, Content::ToolUse(call) if missing.contains(&call.id)));
            if blocks.is_empty() {
                history.remove(at);
            }
        }
    }
}

/// A reopened Session supplies unknown outcomes and closes an unanswered Turn.
fn repairs(history: &[Message]) -> Vec<Record> {
    let mut repairs = Vec::new();
    let unknown: Vec<_> = unanswered(history)
        .into_iter()
        .map(|call| Content::ToolResult(ToolResult::unknown(&call.id)))
        .collect();
    if !unknown.is_empty() {
        repairs.push(Record::Message(Message::UserBlocks(unknown)));
    }
    let user_side = match repairs.last() {
        Some(_) => true,
        None => matches!(
            history.last(),
            Some(
                Message::User(_)
                    | Message::ExpandedPrompt { .. }
                    | Message::UserBlocks(_)
                    | Message::System(_)
            )
        ),
    };
    if user_side {
        repairs.push(Record::NoResponse);
    }
    repairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action::{Outcome, ToolUse, UNKNOWN_OUTCOME};
    use serde_json::Map;

    /// A follow-up's text stands where the request had it, with the results and before a system
    /// message that came after them, live and on reopen.
    #[test]
    fn a_follow_up_joins_the_results_before_a_system_message() {
        let results = || vec![Content::ToolResult(ToolResult::ran("t1", "Done.", None))];
        let update = Message::System("Now.".into());
        let followed = "Output token limit hit. Resume directly — no apology, no recap of what \
                        you were doing. Pick up mid-thought if that is where the cut happened. \
                        Break remaining work into smaller pieces.";
        let told = turn::follow_up_message(followed);
        assert!(turn::is_follow_up(&told));
        let Message::UserBlocks(text) = told.clone() else {
            unreachable!()
        };
        let messages = [
            Message::User("One.".into()),
            Message::AssistantBlocks(vec![call("t1")]),
            Message::UserBlocks(results()),
            update.clone(),
            told,
        ];
        let kept = messages.clone().map(Record::Message);
        let mut live = Vec::new();
        for message in messages {
            push_message(&mut live, message);
        }
        assert_eq!(live.len(), 4);
        assert_eq!(live[2], Message::UserBlocks([results(), text].concat()));
        assert_eq!(live[3], update);
        assert_eq!(history(&kept), live);
    }

    fn call(id: &str) -> Content {
        Content::ToolUse(ToolUse {
            id: id.into(),
            name: "Bash".into(),
            input: Map::new(),
        })
    }

    fn prompt(text: &str) -> Record {
        Record::Message(Message::User(text.into()))
    }

    fn reply(blocks: Vec<Content>) -> Record {
        Record::Message(Message::AssistantBlocks(blocks))
    }

    fn results(blocks: Vec<Content>) -> Record {
        Record::Message(Message::UserBlocks(blocks))
    }

    fn ran(id: &str) -> Content {
        Content::ToolResult(ToolResult::ran(id, "ok", Some(false)))
    }

    fn text(text: &str) -> Content {
        Content::Text(text.into())
    }

    #[test]
    fn colored_reads_the_colour_from_the_answer_of_color() {
        let command = |line: &str, result: &str| Record::Command {
            line: line.into(),
            result: vec![result.into()],
        };
        let set = command("/color green", "Session color set to: green");
        assert_eq!(colored(&set), Some("green"));
        // Without a name the answer names the colour drawn.
        let drawn = command("/color", "Session color set to: pink");
        assert_eq!(colored(&drawn), Some("pink"));
        let reset = command("/color default", "Session color reset to default");
        assert_eq!(colored(&reset), Some("default"));
        let refused = command(
            "/color mauve",
            "\"mauve\" isn't an available color. Options: red, blue, green, yellow, purple, orange, pink, cyan, default",
        );
        assert_eq!(colored(&refused), None);
        assert_eq!(
            colored(&command("/colors", "Session color set to: red")),
            None
        );
        assert_eq!(colored(&prompt("Session color set to: red")), None);
    }

    /// followup/manual-tool/run-1, request 8: after the kept reply, the file the conversation
    /// read comes back as a Read call in a message of its own, then its result, which joins the
    /// next prompt. The next prompt starts after it.
    #[test]
    fn compaction_restores_a_finished_read_as_an_attachment_before_the_next_prompt() {
        let mut input = Map::new();
        input.insert("file_path".into(), "D:\\ws\\notes.txt".into());
        let read = Content::ToolUse(ToolUse {
            id: "r1".into(),
            name: "Read".into(),
            input,
        });
        let records = vec![
            prompt("Read notes.txt"),
            reply(vec![read]),
            results(vec![Content::ToolResult(ToolResult::ran(
                "r1",
                "1\tTOOL-CONTENT\n2\t",
                Some(false),
            ))]),
            reply(vec![text("TOOL-DONE")]),
            Record::Message(Message::Summary("Summary".into())),
            prompt("After"),
            reply(vec![text("AFTER-DONE")]),
        ];
        let reopened = reopen(records);
        assert_eq!(
            reopened.history,
            [
                Message::Summary("Summary".into()),
                Message::AssistantBlocks(vec![text("TOOL-DONE")]),
                Message::Attached(vec![crate::domain::context::Attachment {
                    path: "D:\\ws\\notes.txt".into(),
                    reading: crate::domain::context::Reading::Whole,
                    numbered: "1\tTOOL-CONTENT\n2\t".into(),
                }]),
                Message::User("After".into()),
                Message::AssistantBlocks(vec![text("AFTER-DONE")]),
            ]
        );
        assert_eq!(reopened.starts.get(&5), Some(&3));
    }

    /// fixtures/context/compact-classic-120x40.json: after one Turn with one reply the classic
    /// screen keeps nothing; after two, or a Turn with a tool round, it keeps the last reply.
    #[test]
    fn a_compaction_shows_the_last_reply_only_after_an_earlier_one() {
        let user = || Message::User("Prompt.".into());
        let said = || Message::AssistantBlocks(vec![text("Reply.")]);
        let ran = || Message::AssistantBlocks(vec![call("toolu_1")]);
        let result = || Message::UserBlocks(vec![text("Result.")]);
        let shows_last_reply = |history: &[Message]| shown_reply(history).is_some();
        assert!(!shows_last_reply(&[user(), said()]));
        assert!(shows_last_reply(&[user(), said(), user(), said()]));
        assert!(shows_last_reply(&[user(), ran(), result(), said()]));
        assert!(shows_last_reply(&[
            Message::Summary("Before.".into()),
            said(),
            user(),
            said()
        ]));
        // No finished reply ends these: there is none to keep.
        assert!(!shows_last_reply(&[user(), said(), user()]));
        assert!(!shows_last_reply(&[user(), said(), user(), ran()]));
        // An interrupted Turn's finished tool round is sent again: it stays, after a reply.
        let answer = Content::ToolResult(ToolResult::ran("toolu_1", "ok", None));
        let stopped = || Message::UserBlocks(vec![answer.clone(), text(INTERRUPTED)]);
        assert!(shows_last_reply(&[
            user(),
            said(),
            user(),
            ran(),
            stopped()
        ]));
        assert!(!shows_last_reply(&[user(), ran(), stopped()]));
        let none = Message::AssistantBlocks(vec![text(NO_RESPONSE)]);
        assert!(!shows_last_reply(&[user(), said(), user(), none]));
    }

    #[test]
    fn rewind_summary_waits_for_a_prompt_across_local_commands_and_reopen() {
        let records = vec![
            prompt("First"),
            reply(vec![text("Kept")]),
            prompt("Second"),
            reply(vec![text("Condensed")]),
            Record::RewindSummary(RewindSummary {
                cut: Some(2),
                omitted: Vec::new(),
                before: false,
                count: Some(3),
                context: String::new(),
                summary: "Summary".into(),
            }),
            Record::Command {
                line: "/context".into(),
                result: Vec::new(),
            },
        ];
        let reopened = reopen(records);
        assert!(reopened.repairs.is_empty());
        assert_eq!(
            reopened.history,
            [
                Message::User("First".into()),
                Message::AssistantBlocks(vec![text("Kept")]),
                Message::UserBlocks(vec![text("Summary")]),
            ]
        );
    }

    #[test]
    fn summarize_from_c_then_up_to_b_keeps_the_suffix_summary_on_reopen() {
        let boundary = |cut, before, summary: &str| {
            Record::RewindSummary(RewindSummary {
                cut: Some(cut),
                omitted: Vec::new(),
                before,
                count: None,
                context: String::new(),
                summary: summary.into(),
            })
        };
        let records = vec![
            prompt("A"),
            reply(vec![text("One")]),
            prompt("B"),
            reply(vec![text("Two")]),
            prompt("C"),
            reply(vec![text("Three")]),
            boundary(4, false, "From C"),
            boundary(2, true, "Up to B"),
        ];
        // The old last-record check treated the retained summary as a user
        // prompt and added "No response requested." after it.
        let reopened = reopen(records);
        assert!(reopened.repairs.is_empty());
        assert_eq!(
            reopened.history,
            [
                Message::UserBlocks(vec![text("Up to B")]),
                Message::UserBlocks(vec![text("B")]),
                Message::System(String::new()),
                Message::AssistantBlocks(vec![text("Two")]),
                Message::UserBlocks(vec![text("From C")]),
            ]
        );
    }

    #[test]
    fn an_assistant_record_emptied_by_masking_never_replays_an_empty_message() {
        let kept = vec![prompt("What is next?"), reply(Vec::new())];
        let reopened = reopen(kept.clone());
        assert_eq!(reopened.records, kept);
        assert_eq!(reopened.repairs, [Record::NoResponse]);
        assert_eq!(
            reopened.history,
            [
                Message::User("What is next?".into()),
                Message::AssistantBlocks(vec![text(NO_RESPONSE)])
            ]
        );
    }

    /// fixtures/sessions/print-killed-action.json: the journal ends with the reply that asked for
    /// the Action, with no result. The reopened Session owes the call its unknown outcome, then a
    /// reply that closes the Turn, and sends both after the kept history.
    #[test]
    fn a_reopened_turn_left_at_an_action_gets_its_outcome_unknown_and_no_response() {
        let kept = vec![prompt("Count and wait."), reply(vec![call("t1")])];
        let reopened = reopen(kept.clone());
        let unknown = Content::ToolResult(ToolResult::unknown("t1"));
        assert_eq!(
            reopened.repairs,
            [results(vec![unknown.clone()]), Record::NoResponse]
        );
        assert_eq!(reopened.records, kept);
        assert_eq!(
            reopened.history,
            [
                Message::User("Count and wait.".into()),
                Message::AssistantBlocks(vec![call("t1")]),
                Message::UserBlocks(vec![unknown]),
                Message::AssistantBlocks(vec![text(NO_RESPONSE)]),
            ]
        );
        let result = ToolResult::unknown("t1");
        assert_eq!(
            (result.content.as_str(), result.outcome),
            (UNKNOWN_OUTCOME, Outcome::Unknown)
        );
        // Killed between two calls of one reply: only the call without a result gets one.
        let between = reopen(vec![
            prompt("Two calls."),
            reply(vec![call("t1"), call("t2")]),
            results(vec![ran("t1")]),
        ]);
        assert_eq!(
            between.repairs,
            [
                results(vec![Content::ToolResult(ToolResult::unknown("t2"))]),
                Record::NoResponse
            ]
        );
        assert_eq!(
            between.history[2],
            Message::UserBlocks(vec![
                ran("t1"),
                Content::ToolResult(ToolResult::unknown("t2"))
            ])
        );
    }

    /// fixtures/sessions/print-torn-record.json and esc-interrupt-resume-120x40.json: a Turn whose
    /// reply was torn away, or that stopped at an interrupted call, ends on the user's side and is
    /// closed by one reply; once that reply and a later Turn are kept, nothing more is owed.
    #[test]
    fn a_turn_left_without_a_reply_is_closed_once() {
        assert_eq!(
            reopen(vec![prompt("First prompt.")]).repairs,
            [Record::NoResponse]
        );
        let interrupted = vec![
            prompt("Ping the loopback address."),
            reply(vec![call("t2")]),
            results(vec![Content::ToolResult(ToolResult::not_run(
                "t2", "rejected",
            ))]),
            results(vec![text("[Request interrupted by user for tool use]\n")]),
        ];
        let reopened = reopen(interrupted.clone());
        assert_eq!(reopened.repairs, [Record::NoResponse]);
        assert_eq!(
            reopened.history[2],
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run("t2", "rejected")),
                text("[Request interrupted by user for tool use]\n"),
            ]),
            "the result and the interruption join into one message"
        );
        let mut later = interrupted;
        later.extend([
            Record::NoResponse,
            prompt("After continue."),
            reply(vec![text("Later reply.")]),
            Record::TurnEnded {
                elapsed_ms: 10,
                clock: "1:02 PM".into(),
            },
        ]);
        let reopened = reopen(later);
        assert!(reopened.repairs.is_empty());
        assert_eq!(
            reopened.history.last(),
            Some(&Message::AssistantBlocks(vec![text("Later reply.")]))
        );
    }

    #[test]
    fn a_finished_session_owes_nothing() {
        assert!(reopen(Vec::new()).repairs.is_empty());
        let finished = vec![
            prompt("Run it."),
            reply(vec![call("t1")]),
            results(vec![ran("t1")]),
            reply(vec![text("Done.")]),
        ];
        assert!(reopen(finished).repairs.is_empty());
    }

    /// slash-background-120x40.json `busyTool`: a Session handed over in a Turn sends its last
    /// message from the user's side again, without the calls that never got a result.
    #[test]
    fn an_unanswered_turn_is_taken_without_its_lost_calls() {
        // A call ran and the next one was lost: the results are sent again, the lost call goes.
        let mut reopened = reopen(vec![
            prompt("Run it."),
            reply(vec![call("t1")]),
            results(vec![ran("t1")]),
            reply(vec![call("t2")]),
        ]);
        let pending = reopened.take_unanswered_turn();
        assert_eq!(
            pending,
            Some((Message::UserBlocks(vec![ran("t1")]), Vec::new()))
        );
        assert_eq!(
            reopened.history,
            [
                Message::User("Run it.".into()),
                Message::AssistantBlocks(vec![call("t1")])
            ]
        );
        assert!(reopened.repairs.is_empty());
        assert!(!reopened.records.iter().any(|record| matches!(
            record,
            Record::Message(Message::AssistantBlocks(blocks)) if blocks.contains(&call("t2"))
        )));
        // A prompt with no reply, or with a lost call alone, is taken itself.
        for records in [
            vec![prompt("Run it.")],
            vec![prompt("Run it."), reply(vec![call("t1")])],
        ] {
            let mut reopened = reopen(records);
            let pending = reopened.take_unanswered_turn();
            assert_eq!(pending, Some((Message::User("Run it.".into()), Vec::new())));
            assert!(reopened.history.is_empty());
        }
        // An answered Turn is not taken.
        let mut reopened = reopen(vec![prompt("Run it."), reply(vec![text("Done.")])]);
        assert_eq!(reopened.take_unanswered_turn(), None);
    }

    /// One of a reply's two calls has its result: only the other call goes, and the result is sent
    /// again with what was recorded after it.
    #[test]
    fn an_unanswered_turn_keeps_the_result_that_arrived_beside_a_lost_call() {
        let note = Message::System("Hook context.".into());
        let mut reopened = reopen(vec![
            prompt("Run both."),
            reply(vec![text("I will run both."), call("t1"), call("t2")]),
            results(vec![ran("t1")]),
            Record::Message(note.clone()),
        ]);
        let pending = reopened.take_unanswered_turn();
        assert_eq!(
            pending,
            Some((Message::UserBlocks(vec![ran("t1")]), vec![note]))
        );
        assert_eq!(
            reopened.history,
            [
                Message::User("Run both.".into()),
                Message::AssistantBlocks(vec![text("I will run both."), call("t1")])
            ]
        );
    }

    /// The reference takes the whole reply that ended in the lost call back, what it said before
    /// the call too, and asks again (chunk-5gvh4fmz.js `lPn` and `CWr`).
    #[test]
    fn an_unanswered_turn_is_taken_without_what_its_lost_call_announced() {
        let context = || Message::System("Hook context.".into());
        let mut reopened = reopen(vec![
            prompt("Run it."),
            Record::Message(context()),
            reply(vec![text("I will run it."), call("t1")]),
        ]);
        let pending = reopened.take_unanswered_turn();
        let asked = Message::User("Run it.".into());
        assert_eq!(pending, Some((asked, vec![context()])));
        assert!(reopened.history.is_empty());
        assert_eq!(
            reopened.records,
            [prompt("Run it."), Record::Message(context())]
        );
        assert!(reopened.repairs.is_empty());
    }
}
