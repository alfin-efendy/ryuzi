//! An Action the Model asks for (plans/001-product-design.md "Action and permission"): a tool use
//! with its input, as the Provider streamed it, and the result that answers it, which records
//! whether the tool ran. Content blocks carry both in the Conversation History.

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
}

/// The result that answers a tool use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub tool_use_id: String,
    pub content: String,
    pub outcome: Outcome,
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
}

impl ToolResult {
    /// A result of a call that did not run.
    pub fn not_run(tool_use_id: &str, content: impl Into<String>) -> ToolResult {
        ToolResult {
            tool_use_id: tool_use_id.to_owned(),
            content: content.into(),
            outcome: Outcome::NotRun,
        }
    }

    /// Whether the result reports an error.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the shell's tool loop of P20's interactive entries uses it"
        )
    )]
    pub fn is_error(&self) -> bool {
        match self.outcome {
            Outcome::Ran(is_error) => is_error.unwrap_or(false),
            Outcome::NotRun => true,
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
    },
    ToolUse(ToolUse),
    ToolResult(ToolResult),
}
