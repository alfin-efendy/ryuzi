//! A Session's journal as the Session sees it (ADR 0010, part 4; plans/001-product-design.md
//! "Data, recovery and trust"): the records that keep its Conversation History, each made durable
//! as the Turn produces it, and how a reopened Session reads them back. A Turn's prompt is recorded
//! before its request, a reply before any Action it asks for runs, and each Action's result as soon
//! as it has one. A reopened Session keeps the valid prefix and never runs an Action again: one
//! whose start was recorded without a result gets the unknown outcome, and a Turn left without a
//! reply is closed by one that says none was requested (fixtures/sessions/print-killed-action.json,
//! print-torn-record.json, esc-interrupt-resume-120x40.json).

use std::collections::HashSet;

use super::action::{Content, ToolResult, ToolUse};
use super::permission::Mode;
use super::session::Message;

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
    PermissionMode(Mode),
    /// A separate tool interruption marker written at a permission question
    /// while a prompt was waiting. The marker alone also occurs after a running call.
    QueuedRefusal,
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
    /// A local command and its visible result. Neither enters Conversation History.
    Command {
        line: String,
        result: Vec<String>,
    },
    /// The reply a reopened Session gives a Turn the journal left unanswered.
    NoResponse,
    /// A Turn finished after `elapsed_ms` at the local time `clock`, as its completion row says.
    TurnEnded {
        elapsed_ms: u64,
        clock: String,
    },
}

/// A Session read back from its journal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reopened {
    /// Recipient binding shared by all records, absent for mixed or unbound histories.
    pub recipient: Option<String>,
    /// The Session ID that scopes the recipient binding.
    pub id: Option<String>,
    /// The records as they were kept, which the transcript is drawn from.
    pub records: Vec<Record>,
    /// The Conversation History to send: the kept messages, then the repairs'.
    pub history: Vec<Message>,
    /// What the reopened Session owes its journal, written before its next prompt or summary: a result for
    /// each Action whose start has none, then a reply for a Turn left on the user's side.
    pub repairs: Vec<Record>,
    /// The Provider-qualified Model the last recorded prompt was sent to, if any.
    pub route: Option<String>,
}

/// Reads a Session back from the valid `records` of its journal.
pub fn reopen(records: Vec<Record>) -> Reopened {
    let kept = history(&records);
    let repairs = repairs(&kept);
    let mut all = records.clone();
    all.extend(repairs.iter().cloned());
    let route = records.iter().rev().find_map(|record| match record {
        Record::Prompt { model, .. } => Some(model.clone()),
        _ => None,
    });
    Reopened {
        recipient: None,
        id: None,
        history: history(&all),
        records,
        repairs,
        route,
    }
}

/// The title `records` give their Session: the last one recorded.
pub fn title(records: &[Record]) -> Option<&str> {
    records.iter().rev().find_map(|record| match record {
        Record::Title(title) => Some(title.as_str()),
        _ => None,
    })
}

/// The Conversation History `records` keep. The results of one reply, recorded one by one as
/// each Action ended, and the interruption after them join into one user message, as the Turn
/// kept them.
pub fn history(records: &[Record]) -> Vec<Message> {
    let mut history: Vec<Message> = Vec::new();
    for record in records {
        let message = match record {
            Record::Message(Message::Summary(summary)) => {
                compact(&mut history, summary.clone());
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
            Record::PermissionMode(_) => continue,
            Record::PlanWrite(message, _)
            | Record::PlanInterruption(message)
            | Record::PlanExit { message, .. }
            | Record::Message(message)
            | Record::InvalidResultFlags { message, .. } => message.clone(),
            Record::Prompt { message, .. } => {
                // A prompt submitted after a refused result closes that batch.
                // At the end of the file, reopen still repairs outstanding calls.
                discard_unanswered(&mut history);
                super::session::push_prompt(&mut history, message.clone());
                continue;
            }
            Record::QueuedRefusal => Message::UserBlocks(vec![Content::Text(INTERRUPTED.into())]),
            Record::NoResponse => Message::AssistantBlocks(vec![Content::Text(NO_RESPONSE.into())]),
            Record::TurnEnded { .. } | Record::Title(_) | Record::Command { .. } => continue,
        };
        push_message(&mut history, message);
    }
    history
}

/// Results and interruption text share a user message, live and on reopen.
pub fn push_message(history: &mut Vec<Message>, message: Message) {
    match (history.last_mut(), message) {
        (Some(Message::UserBlocks(joined)), Message::UserBlocks(blocks)) => joined.extend(blocks),
        (_, message) => history.push(message),
    }
}

/// A manual summary replaces the earlier context, never the transcript. Keep the final
/// answer verbatim, but never retain an unpaired tool use across the boundary.
pub fn compact(history: &mut Vec<Message>, summary: String) {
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
}
