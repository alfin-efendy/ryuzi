//! Thinking modes learned from Model replies.

use std::collections::HashMap;

/// The thinking mode the request body names. Most models take the comparator's `disabled`;
/// newer ones reject it and name the replacement in their error instead (sonnet-5-5:
/// `between_tools`; opus and fable 5 and sonnet-5-6: `adaptive`, controlled with
/// `output_config.effort`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Thinking {
    Disabled,
    BetweenTools,
    Adaptive,
}

impl Thinking {
    pub(super) fn name(self) -> &'static str {
        match self {
            Thinking::Disabled => "disabled",
            Thinking::BetweenTools => "between_tools",
            Thinking::Adaptive => "adaptive",
        }
    }

    /// The thinking type an error message names as the replacement for `disabled`, if any.
    pub(super) fn required(message: &str) -> Option<Thinking> {
        if message.contains("between_tools") {
            Some(Thinking::BetweenTools)
        } else if message.contains("adaptive") {
            Some(Thinking::Adaptive)
        } else {
            None
        }
    }
}

/// The thinking types models have required in this process, learned from their errors, so a
/// Session does not spend a rejected request per Turn on a model that needs one.
static THINKING_REQUIRED: std::sync::OnceLock<std::sync::Mutex<HashMap<String, Thinking>>> =
    std::sync::OnceLock::new();

/// The thinking mode `model` requires, or `disabled` while none is known for it.
pub(super) fn thinking_for(model: &str) -> Thinking {
    THINKING_REQUIRED
        .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(model)
        .copied()
        .unwrap_or(Thinking::Disabled)
}

/// The default thinking mode for a Claude subscription request: the modern
/// models require adaptive thinking (sonnet-5-5 names `between_tools`), so the
/// first request does not spend a 400 learning it.
pub(super) fn plan_thinking_for(model: &str) -> Thinking {
    if let Some(remembered) = THINKING_REQUIRED
        .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(model)
        .copied()
    {
        return remembered;
    }
    if model.starts_with("claude-sonnet-5-5") {
        Thinking::BetweenTools
    } else if model.starts_with("claude-opus-5")
        || model.starts_with("claude-fable")
        || model.starts_with("claude-sonnet-5")
        || model.starts_with("claude-haiku-5")
    {
        Thinking::Adaptive
    } else {
        Thinking::Disabled
    }
}

/// Records that `model` requires `thinking`, for the rest of this process.
pub(super) fn remember_thinking(model: &str, thinking: Thinking) {
    THINKING_REQUIRED
        .get_or_init(|| std::sync::Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(model.to_owned(), thinking);
}
