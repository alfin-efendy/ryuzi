//! An Action the Model asks for (the original product design "Action and permission"): a tool use
//! with its input, as the Provider streamed it, and the result that answers it, which records
//! whether the tool ran. Content blocks carry both in the Conversation History.

use std::time::Duration;

use serde_json::{Map, Value};

/// A tool use: its ID, the tool's name and its input object, members in the order streamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolUse {
    pub id: String,
    pub name: String,
    pub input: Map<String, Value>,
}

impl ToolUse {
    /// The input member `key`, when it is a string.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.input.get(key).and_then(Value::as_str)
    }

    pub fn file_path(&self) -> Option<&str> {
        self.text(match self.name.as_str() {
            "NotebookEdit" => "notebook_path",
            _ => "file_path",
        })
    }
}

/// The result that answers a tool use, including any image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub tool_use_id: String,
    pub content: String,
    /// Carry this text as a single block on transports that distinguish it from a string.
    pub text_block: bool,
    /// Read returns only an image. For a captioned MCP image, `content` holds
    /// the caption and a final line naming the saved file.
    pub image: Option<Image>,
    /// A tool server's result that holds pictures, block by block in the server's order, each
    /// picture followed by the text that names its saved file; or one that was cut, with the
    /// notice that says so as its last block. Empty for every other result
    /// and for one a journal wrote before this member: `content` and `image` then say it all.
    /// `content` stays the text blocks joined and `image` the first picture.
    pub blocks: Vec<ResultBlock>,
    pub outcome: Outcome,
}

/// One block of a tool server's result as the Model gets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultBlock {
    Text(String),
    Image(Image),
}

/// An image as a result carries it: its media type and its bytes in base64, unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub media_type: String,
    pub data: String,
}

/// Whether the tool ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It ran. Its result says whether it failed, or, for a tool whose result does not say,
    /// nothing.
    Ran(Option<bool>),
    /// It did not run: the call was denied, rejected or refused before any effect. The result is
    /// an error.
    NotRun,
    /// Whether it ran is unknown: its start was recorded and its result was not, as when the
    /// process ended while it ran (ADR 0010, part 4). It is never run again. The result is an
    /// error.
    Unknown,
}

/// The result a reopened Session gives a call whose start was recorded without a result: the
/// comparator's text, a short functional message that names no product (ADR 0025;
/// fixtures/sessions/print-killed-action.json `interruptedToolResult`).
pub const UNKNOWN_OUTCOME: &str = "[Tool call interrupted: the session ended before this call's \
                                   result was recorded, so its outcome is unknown. Check whether \
                                   it took effect before relying on it or running it again.]";

impl ToolResult {
    /// A result of a call that did not run.
    pub fn not_run(tool_use_id: &str, content: impl Into<String>) -> ToolResult {
        ToolResult {
            tool_use_id: tool_use_id.to_owned(),
            content: content.into(),
            text_block: false,
            image: None,
            blocks: Vec::new(),
            outcome: Outcome::NotRun,
        }
    }

    /// A result of a call that ran: its text and, if the tool's result says it, whether it
    /// failed.
    pub fn ran(
        tool_use_id: &str,
        content: impl Into<String>,
        is_error: Option<bool>,
    ) -> ToolResult {
        ToolResult {
            tool_use_id: tool_use_id.to_owned(),
            content: content.into(),
            text_block: false,
            image: None,
            blocks: Vec::new(),
            outcome: Outcome::Ran(is_error),
        }
    }

    /// Every picture the result holds, in the order it holds them: those of its blocks, or
    /// its one `image` when it has no blocks.
    pub fn pictures(&self) -> impl Iterator<Item = &Image> {
        let blocks = self.blocks.iter().filter_map(|block| match block {
            ResultBlock::Image(image) => Some(image),
            ResultBlock::Text(_) => None,
        });
        let single = self
            .blocks
            .is_empty()
            .then_some(self.image.as_ref())
            .flatten();
        blocks.chain(single)
    }

    /// The result of a call whose outcome is unknown.
    pub fn unknown(tool_use_id: &str) -> ToolResult {
        ToolResult {
            tool_use_id: tool_use_id.to_owned(),
            content: UNKNOWN_OUTCOME.to_owned(),
            text_block: false,
            image: None,
            blocks: Vec::new(),
            outcome: Outcome::Unknown,
        }
    }
}

/// One block of a message's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Text(String),
    /// The Model's thinking and its signature, sent back unchanged.
    Thinking {
        thinking: String,
        signature: String,
        /// Provider ID or qualified Model, and the responder's account.
        /// Environment and public keys have an empty account. Older journals may have no origin.
        origin: Option<[String; 2]>,
        /// How long the Model came to this thinking: from the end of what came before it, the
        /// prompt, a result or a block, to its own. None where it says nothing, and in the
        /// journals of earlier builds.
        took: Option<Duration>,
    },
    ToolUse(ToolUse),
    ToolResult(ToolResult),
    /// An image a prompt carries, such as one pasted into the draft
    /// (fixtures/terminal/image-paste-120x40.json).
    Image(Image),
}
