//! Validation of the profile blocks (chunk-xp3vtj82.js Cn, Pn, $n and Ln).
//! Some diagnostics are errors even though the binding remains effective.

use super::*;
use regex::Regex;
use std::collections::HashSet;

// R8t also names contexts with no default keys. The diagnostic lists them in declaration
// order, not the order in which focused contexts are tried.
pub(super) const CONTEXTS:&str="Global, Chat, Autocomplete, Confirmation, HeldMessage, PermissionPrompt, Help, ProactivityMenu, Transcript, HistorySearch, Task, ThemePicker, Settings, Tabs, Attachments, Footer, AbovePrompt, AbovePromptInput, AbovePromptSelect, Pane, PaneField, MessageSelector, DiffDialog, DiffPanel, FeedbackSurvey, SessionTabs, ModelPicker, EffortSlider, Select, Plugin, Scroll, Agents";
const NAMESPACES:&str="app:, strip:, history:, chat:, autocomplete:, confirm:, heldMessage:, permissionPrompt:, tabs:, transcript:, historySearch:, task:, theme:, help:, proactivityMenu:, attachments:, footer:, abovePrompt:, pane:, diff:, feedbackSurvey:, modelPicker:, effortSlider:, select:, plugin:, permission:, settings:, voice:, scroll:, selection:, agents:";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Diagnostic {
    pub kind: &'static str,
    pub severity: Severity,
    pub message: String,
    pub suggestion: Option<String>,
}

impl Diagnostic {
    pub fn error(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            severity: Severity::Error,
            message: message.into(),
            suggestion: None,
        }
    }

    pub fn warning(kind: &'static str, message: String) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(kind, message)
        }
    }

    pub fn suggest(mut self, text: impl Into<String>) -> Self {
        self.suggestion = Some(text.into());
        self
    }

    pub fn read(error: impl std::fmt::Display) -> Self {
        Self::error(
            "parse_error",
            format!("Couldn't read keybindings.json: {error}"),
        )
    }
}

// Object decoding keeps the last value. Look for repeated property names in the
// original blocks as well, while the earlier occurrences are still visible.
pub(super) fn duplicates(raw: &str) -> Vec<Diagnostic> {
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    static KEY: OnceLock<Regex> = OnceLock::new();
    let block = BLOCK.get_or_init(|| Regex::new(r#""bindings"\s*:\s*\{([^{}]*)\}"#).unwrap());
    let key = KEY.get_or_init(|| Regex::new(r#""((?:[^"\\]|\\.)*)"\s*:"#).unwrap());
    let mut issues = vec![];
    for found in block.captures_iter(raw) {
        let before = &raw[..found.get(0).unwrap().start()];
        let context = before
            .rsplit_once("\"context\"")
            .and_then(|(_, s)| s.split('"').nth(1))
            .unwrap_or("unknown");
        let mut seen = HashSet::new();
        let mut reported = HashSet::new();
        for entry in key.captures_iter(&found[1]) {
            let k = entry.get(1).unwrap().as_str();
            if !seen.insert(k) && reported.insert(k) {
                issues.push(Diagnostic::warning("duplicate",format!(r#"Duplicate key "{k}" in {context} bindings"#)).suggest("This key appears multiple times in the same context. JSON uses the last value, earlier values are ignored."));
            }
        }
    }
    issues
}

pub(super) fn suggestion(name: &str, actions: &[&str]) -> String {
    let lower = name.to_ascii_lowercase();
    let nearest = actions
        .iter()
        .filter(|a| a.len().abs_diff(name.len()) <= 2)
        .map(|a| {
            (
                distance(lower.as_bytes(), a.to_ascii_lowercase().as_bytes()),
                a,
            )
        })
        .min_by_key(|(distance, _)| *distance);
    if let Some((0..=2, action)) = nearest {
        return format!(r#"Did you mean "{action}"?"#);
    }
    let space = format!("{}:", name.split(':').next().unwrap());
    let valid: Vec<_> = actions
        .iter()
        .copied()
        .filter(|a| a.starts_with(&space))
        .collect();
    if valid.is_empty() {
        format!("Valid action namespaces: {NAMESPACES}")
    } else {
        format!(r#"Valid "{space}" actions: {}"#, valid.join(", "))
    }
}

fn distance(a: &[u8], b: &[u8]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diagonal + usize::from(x != y))
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            diagonal = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}
