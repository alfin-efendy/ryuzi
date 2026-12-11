//! How the input adapters name a Turn that got no reply.

use std::borrow::Cow;

use crate::domain::turn::TurnError;

/// The comparator's message for a connection that ended after the response started
/// (fixtures/print/connection-reset-after-response-start.json). It names `ANTHROPIC_BASE_URL`,
/// which Ryuzi reads the Anthropic Provider's base URL from (ADR 0004, ADR 0008).
pub const CONNECTION_DROPPED: &str = "API Error: Connection dropped (ECONNRESET). Check the gateway set in ANTHROPIC_BASE_URL, then try again.";

/// Why the Turn got no reply, as the user reads it.
pub fn reason(error: &TurnError) -> Cow<'_, str> {
    match error {
        TurnError::Failed(reason) | TurnError::Invalid(reason) => Cow::Borrowed(reason),
        TurnError::Answered { status, message } => {
            Cow::Owned(format!("the Provider answered {status}: {message}"))
        }
        TurnError::Dropped(_) => Cow::Borrowed(CONNECTION_DROPPED),
    }
}
