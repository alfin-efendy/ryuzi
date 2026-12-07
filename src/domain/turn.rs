//! A Turn's reply as its Provider streamed it: the text, why it stopped, the tokens it used and
//! when each part arrived, and each content block as it completed.

use std::time::{Duration, Instant};

/// Token counts a Provider reports for one reply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_input_tokens: u64,
    pub cache_read_input_tokens: u64,
}

/// When the parts of a reply arrived.
#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    /// The request was about to be sent.
    pub sent: Instant,
    /// The first event of the reply arrived.
    pub first_event: Instant,
    /// The first reply text arrived; `None` when the reply has no text.
    pub first_text: Option<Instant>,
    /// The reply was complete.
    pub finished: Instant,
}

/// A complete reply to one submitted prompt.
#[derive(Clone, Debug)]
pub struct Reply {
    /// The Model ID the request named, unchanged.
    pub model: String,
    /// The reply's text blocks, in order.
    pub text: String,
    pub stop_reason: Option<String>,
    pub usage: Usage,
    pub timeline: Timeline,
}

/// A complete content block of a reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Text(String),
    /// The Model's thinking, its signature, and how long the block took to stream.
    Thinking {
        thinking: String,
        signature: String,
        duration: Duration,
    },
}

/// A content block as it completed, with the message it belongs to: the message's ID and Model
/// as the Provider named them, the request's ID if the Provider gave one, the usage reported so
/// far, and the usage object the message's start reported, as the Provider's JSON text, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub message_id: String,
    pub model: String,
    pub request_id: Option<String>,
    pub usage: Usage,
    pub started_usage: Option<String>,
    pub block: Block,
}

/// Why a prompt got no reply.
#[derive(Debug, PartialEq, Eq)]
pub enum TurnError {
    /// The request was sent but did not end in a complete reply; holds the reason.
    Failed(String),
    /// The connection ended after the response started and before the message was complete; holds
    /// the usage the Provider reported. The Turn is not re-sent (ADR 0009).
    Dropped(Usage),
    /// The Provider's settings cannot make a valid request, so nothing was sent; holds the
    /// message that says which setting to fix.
    Invalid(String),
}
