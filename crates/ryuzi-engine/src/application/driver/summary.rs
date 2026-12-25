//! The summary of a batch of tool calls (f01-cli-and-print R43): the helper Model's one-line
//! label of what the batch did, which print mode writes as a tool_use_summary record
//! (fixtures/print/stream-json-tool-use-summary.json).

use crate::domain::action::Content;
use crate::domain::session::Message;

/// The batch of tool calls a Turn answered last: the IDs of its calls, in call order, and the
/// prompt that asks the helper Model to summarize it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Batch {
    /// Where its reply stands among the Turn's messages: a Provider can give the calls of two
    /// replies the same IDs.
    pub at: usize,
    pub ids: Vec<String>,
    pub prompt: String,
}

/// The last batch among the messages a Turn `added`: the calls of its last reply, each with its
/// tool name, input and result, and that reply's text when its last block is text, as the
/// comparator takes the last assistant message's text (chunk-7pst6nva.js). None when that reply
/// called no tool. The words are Ryuzi's own (ADR 0025, ADR 0079).
pub(super) fn last_batch(added: &[Message]) -> Option<Batch> {
    let at = added
        .iter()
        .rposition(|message| matches!(message, Message::AssistantBlocks(_)))?;
    let Message::AssistantBlocks(blocks) = &added[at] else {
        return None;
    };
    let calls: Vec<_> = blocks
        .iter()
        .filter_map(|block| match block {
            Content::ToolUse(call) => Some(call),
            _ => None,
        })
        .collect();
    if calls.is_empty() {
        return None;
    }
    let result = |id: &str| {
        added[at + 1..]
            .iter()
            .filter_map(|message| match message {
                Message::UserBlocks(blocks) => Some(blocks),
                _ => None,
            })
            .flatten()
            .find_map(|block| match block {
                Content::ToolResult(result) if result.tool_use_id == id => {
                    Some(result.content.as_str())
                }
                _ => None,
            })
            .unwrap_or_default()
    };
    let mut prompt = String::from(
        "Label what the tool calls below did, in a few words, like the subject line of a \
         commit: past tense, the most telling name kept, about 30 characters at most. Reply \
         with the label alone.\n",
    );
    if let Some(Content::Text(text)) = blocks.last() {
        prompt.push_str(&format!("\nWhat the assistant said last: {text}\n"));
    }
    for call in &calls {
        let input = serde_json::Value::Object(call.input.clone());
        prompt.push_str(&format!(
            "\nTool: {}\nInput: {input}\nOutput: {}\n",
            call.name,
            result(&call.id)
        ));
    }
    Some(Batch {
        at,
        ids: calls.iter().map(|call| call.id.clone()).collect(),
        prompt,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action::{ToolResult, ToolUse};

    fn call(id: &str, path: &str) -> Content {
        let input = serde_json::json!({ "file_path": path });
        Content::ToolUse(ToolUse {
            id: id.into(),
            name: "Read".into(),
            input: input.as_object().unwrap().clone(),
        })
    }

    fn result(id: &str, text: &str) -> Content {
        Content::ToolResult(ToolResult::not_run(id, text))
    }

    #[test]
    fn a_batch_carries_each_call_in_order_and_the_text_of_a_last_text_block() {
        let added = [
            Message::AssistantBlocks(vec![
                Content::Text("Reading now.".into()),
                call("a", "x.txt"),
                call("b", "y.txt"),
                Content::Text("For the release.".into()),
            ]),
            Message::UserBlocks(vec![result("b", "why"), result("a", "ex")]),
        ];
        let batch = last_batch(&added).unwrap();
        assert_eq!((batch.at, batch.ids.len()), (0, 2));
        assert_eq!(batch.ids, ["a", "b"]);
        let x = batch
            .prompt
            .find(r#"Input: {"file_path":"x.txt"}"#)
            .unwrap();
        let ex = batch.prompt.find("Output: ex").unwrap();
        let y = batch
            .prompt
            .find(r#"Input: {"file_path":"y.txt"}"#)
            .unwrap();
        let why = batch.prompt.find("Output: why").unwrap();
        assert!(x < ex && ex < y && y < why, "{}", batch.prompt);
        assert!(batch.prompt.contains("For the release."));
        assert!(!batch.prompt.contains("Reading now."));
    }

    #[test]
    fn a_reply_without_calls_is_no_batch() {
        let added = [
            Message::AssistantBlocks(vec![call("a", "x.txt")]),
            Message::UserBlocks(vec![result("a", "ex")]),
            Message::AssistantBlocks(vec![Content::Text("Done.".into())]),
        ];
        assert_eq!(last_batch(&added), None);
        assert_eq!(last_batch(&[]), None);
    }
}
