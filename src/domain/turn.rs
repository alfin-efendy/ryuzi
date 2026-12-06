//! A Turn's reply as its Provider streamed it: the text, why it stopped, the tokens it used and
//! when each part arrived.

use std::time::Instant;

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
    /// The most output tokens the request allowed.
    pub max_output_tokens: u64,
    /// The reply's text blocks, in order.
    pub text: String,
    pub stop_reason: Option<String>,
    pub usage: Usage,
    pub timeline: Timeline,
}

/// Why a prompt got no reply.
#[derive(Debug, PartialEq, Eq)]
pub enum TurnError {
    /// No Provider and Model are configured that this build can reach, so nothing was sent.
    NotConfigured,
    /// The request was sent but did not end in a complete reply; holds the reason.
    Failed(String),
}
