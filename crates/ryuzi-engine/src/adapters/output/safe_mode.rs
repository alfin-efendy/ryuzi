//! Safe mode: a launch without the user's, the project's and the plugins' customizations
//! (F09 R7, fixtures/settings/safe-mode-print.json and safe-mode-120x40.json). `--safe-mode` and
//! `RYUZI_SAFE_MODE`, the comparator's `CLAUDE_CODE_SAFE_MODE` (ADR 0004), turn it on. The launch
//! decides it once with [`decide`], before anything is loaded, and each loader asks [`on`] where
//! it would read its files. Permission rules, the Model settings, the settings' variables and
//! credentials are no customization: they stay as they are.

use std::sync::OnceLock;

/// The variable that turns safe mode on. It is set for the processes of a launch in safe mode, so
/// that a `ryuzi` one of them starts is in it too (safe-mode-print.json, calls).
pub const VARIABLE: &str = "RYUZI_SAFE_MODE";

/// What turned safe mode on, which decides how a person leaves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Option,
    Variable,
    /// A background Session: the launch that started it was in safe mode, and there is no
    /// launch of its own to repeat without it.
    Background,
}

static DECIDED: OnceLock<Option<By>> = OnceLock::new();

/// Decides whether this process is in safe mode: by its option, which `background` says a
/// background Session was started with, or else by the variable. Called once, before a thread
/// starts and before any customization is read.
pub fn decide(option: bool, background: bool) {
    let by = decided(option, background, std::env::var(VARIABLE).ok().as_deref());
    if by.is_some() {
        std::env::set_var(VARIABLE, "1");
    }
    let _ = DECIDED.set(by);
}

/// Leaves this process out of safe mode, and those it starts: the background service and its
/// workers serve every Session, and each Session's own words say whether it is in it.
pub fn leave_to_sessions() {
    std::env::remove_var(VARIABLE);
    let _ = DECIDED.set(None);
}

/// What turned safe mode on, or `None` without it.
pub fn by() -> Option<By> {
    DECIDED.get().copied().flatten()
}

/// Whether the customizations stay unread.
pub fn on() -> bool {
    by().is_some()
}

fn decided(option: bool, background: bool, variable: Option<&str>) -> Option<By> {
    match option {
        true if background => Some(By::Background),
        true => Some(By::Option),
        false => variable.filter(|value| truthy(value)).map(|_| By::Variable),
    }
}

/// `1`, `true`, `yes` or `on`, in any case and between spaces (safe-mode-print.json, variable).
fn truthy(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    matches!(value.as_str(), "1" | "true" | "yes" | "on")
}

impl By {
    /// How a person leaves safe mode, as a clause of a sentence.
    pub fn way_out(self) -> &'static str {
        match self {
            By::Option => "restart without --safe-mode",
            By::Variable => "unset RYUZI_SAFE_MODE",
            By::Background => "run /stop, then ryuzi --resume from your shell",
        }
    }

    /// [`By::way_out`] at the start of a sentence.
    pub fn way_out_first(self) -> String {
        let way = self.way_out();
        way[..1].to_uppercase() + &way[1..]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fixtures/settings/safe-mode-print.json, `variable`: the values that turn it on.
    #[test]
    fn the_variable_turns_it_on_with_a_true_word_only() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/settings/safe-mode-print.json"
        ))
        .unwrap();
        let values = fixture["expected"]["variable"]["values"]
            .as_array()
            .unwrap();
        assert!(values.len() > 8);
        for case in values {
            let value = case["value"].as_str().unwrap();
            let on = case["safeMode"].as_bool().unwrap();
            assert_eq!(
                decided(false, false, Some(value)).is_some(),
                on,
                "{value:?}"
            );
        }
        assert_eq!(decided(false, false, None), None);
    }

    #[test]
    fn a_sentence_starts_with_the_way_out() {
        let first = By::Option.way_out_first();
        assert_eq!(first, "Restart without --safe-mode");
        assert_eq!(By::Variable.way_out_first(), "Unset RYUZI_SAFE_MODE");
    }

    #[test]
    fn the_option_goes_before_the_variable() {
        assert_eq!(decided(true, false, Some("0")), Some(By::Option));
        assert_eq!(decided(true, false, Some("1")), Some(By::Option));
        assert_eq!(decided(true, true, None), Some(By::Background));
        assert_eq!(decided(false, true, Some("true")), Some(By::Variable));
    }
}
