//! How the input adapters name a Turn that got no reply.

use std::borrow::Cow;

use crate::domain::turn::TurnError;

/// The comparator's message for a connection that ended after the response started
/// (fixtures/print/connection-reset-after-response-start.json), naming `gateway`, the variable
/// Ryuzi reads that Provider's base URL from: `ANTHROPIC_BASE_URL`, as the comparator's names it
/// (ADR 0004, ADR 0008), or `OPENAI_BASE_URL` for the OpenAI Provider.
pub fn connection_dropped(gateway: &str) -> String {
    format!(
        "API Error: Connection dropped (ECONNRESET). Check the gateway set in {gateway}, then try \
         again."
    )
}

/// Why the Turn got no reply, as the user reads it.
pub fn reason(error: &TurnError) -> Cow<'_, str> {
    match error {
        TurnError::Failed(reason) | TurnError::Invalid(reason) => Cow::Borrowed(reason),
        TurnError::Answered { status, message } => {
            Cow::Owned(format!("the Provider answered {status}: {message}"))
        }
        TurnError::Dropped { gateway, .. } => Cow::Owned(connection_dropped(gateway)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_connection_names_the_providers_gateway() {
        assert_eq!(
            connection_dropped("ANTHROPIC_BASE_URL"),
            "API Error: Connection dropped (ECONNRESET). Check the gateway set in \
             ANTHROPIC_BASE_URL, then try again."
        );
        let dropped = TurnError::Dropped {
            usage: Box::default(),
            gateway: "OPENAI_BASE_URL",
        };
        assert_eq!(
            reason(&dropped),
            "API Error: Connection dropped (ECONNRESET). Check the gateway set in \
             OPENAI_BASE_URL, then try again."
        );
    }
}
