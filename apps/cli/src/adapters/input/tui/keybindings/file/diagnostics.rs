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

/// chunk-xp3vtj82.js Pn's checks of the shape that P requires of every block: an object with a
/// string context and an object of string or null actions.
pub(super) fn shape(index: usize, block: &Value) -> Option<Diagnostic> {
    let prefix = format!("Keybinding block {}", index + 1);
    let Some(block) = block.as_object() else {
        return Some(Diagnostic::error(
            "parse_error",
            format!("{prefix} is not an object"),
        ));
    };
    if !block.get("context").is_some_and(Value::is_string) {
        return Some(Diagnostic::error(
            "parse_error",
            format!(r#"{prefix} missing "context" field"#),
        ));
    }
    let Some(bindings) = block.get("bindings").and_then(Value::as_object) else {
        return Some(Diagnostic::error(
            "parse_error",
            format!(r#"{prefix} missing "bindings" field"#),
        ));
    };
    let (key, _) = bindings
        .iter()
        .find(|(_, action)| !action.is_string() && !action.is_null())?;
    Some(Diagnostic::error(
        "invalid_action",
        format!(r#"Invalid action for "{key}": must be a string or null"#),
    ))
}

/// The issues found so far. One with the type, key and context of an earlier one is left out.
#[derive(Default)]
struct Issues {
    seen: HashSet<String>,
    list: Vec<Diagnostic>,
}

impl Issues {
    fn push(&mut self, key: Option<&str>, context: Option<&str>, issue: Diagnostic) {
        let id = format!(
            "{}:{}:{}",
            issue.kind,
            key.unwrap_or("undefined"),
            context.unwrap_or("undefined")
        );
        if self.seen.insert(id) {
            self.list.push(issue);
        }
    }
}

/// The issues of blocks of the right shape (chunk-xp3vtj82.js O): property names repeated in a
/// block (j), each block's context, keys and actions (Pn), a key bound again in a context ($n)
/// and reserved keys (Ln), the last three over every entry, valid or not.
pub(super) fn validate(
    raw: &str,
    blocks: &[Value],
    actions: &[&str],
    platform: Platform,
) -> Vec<Diagnostic> {
    let mut issues = Issues::default();
    for (key, context, issue) in duplicates(raw) {
        issues.push(Some(&key), Some(&context), issue);
    }
    let known = |name: &str| CONTEXTS.split(", ").any(|c| c == name);
    let entries = || {
        blocks.iter().flat_map(|block| {
            let context = block["context"].as_str().unwrap_or_default();
            block["bindings"]
                .as_object()
                .into_iter()
                .flatten()
                .map(move |(key, action)| (context, key.as_str(), action.as_str()))
        })
    };
    for block in blocks {
        let name = block["context"].as_str().unwrap_or_default();
        if !known(name) {
            issues.push(
                None,
                Some(name),
                Diagnostic::error("invalid_context", format!(r#"Unknown context "{name}""#))
                    .suggest(format!("Valid contexts: {CONTEXTS}")),
            );
        }
        let context = known(name).then_some(name);
        for (key, action) in block["bindings"].as_object().into_iter().flatten() {
            check(&mut issues, context, key, action.as_str(), actions);
        }
    }
    let mut bound: Vec<(&str, &str, &str)> = Vec::new();
    for (context, key, action) in entries() {
        let action = action.unwrap_or("null");
        match bound
            .iter_mut()
            .find(|(c, k, _)| *c == context && same_key(k, key))
        {
            Some(previous) => {
                if previous.2 != action {
                    issues.push(
                        Some(key),
                        Some(context),
                        Diagnostic::warning(
                            "duplicate",
                            format!(r#"Duplicate binding "{key}" in {context} context"#),
                        )
                        .suggest(format!(
                            r#"Previously bound to "{}". Only the last binding will be used."#,
                            previous.2
                        )),
                    );
                }
                previous.2 = action;
            }
            None => bound.push((context, key, action)),
        }
    }
    let reserved = reserved(platform);
    for (context, key, _) in entries() {
        for found in reserved.iter().filter(|r| same_key(r.key, key)) {
            issues.push(
                Some(found.key),
                Some(context),
                Diagnostic {
                    kind: "reserved",
                    severity: found.severity,
                    message: format!(r#""{}" may not work: {}"#, found.key, found.reason),
                    suggestion: None,
                },
            );
        }
    }
    issues.list
}

/// Pn's checks of one entry. `context` is the block's when it names a context.
fn check(
    issues: &mut Issues,
    context: Option<&str>,
    key: &str,
    action: Option<&str>,
    actions: &[&str],
) {
    if key != " " && key.split('+').any(|part| part.trim().is_empty()) {
        issues.push(
            Some(key),
            context,
            Diagnostic::error("parse_error", format!(r#"Empty key part in "{key}""#))
                .suggest(r#"Remove extra "+" characters"#),
        );
    }
    let Some(action) = action else {
        return;
    };
    if let Some(command) = action.strip_prefix("command:") {
        if !valid_command(command) {
            let message = format!(
                r#"Command binding "{action}" for "{key}": a command name can only contain "#
            ) + "letters, numbers, colons, hyphens, and underscores";
            issues.push(
                Some(key),
                context,
                Diagnostic::warning("invalid_action", message),
            );
        }
        if let Some(other) = context.filter(|c| *c != "Chat") {
            issues.push(
                Some(key),
                context,
                Diagnostic::warning(
                    "invalid_action",
                    format!(
                        r#"Command binding "{action}" must be in "Chat" context, not "{other}""#
                    ),
                )
                .suggest(r#"Move this binding to a block with "context": "Chat""#),
            );
        }
    } else if !actions.contains(&action) {
        let place = context.map(|c| format!(" in {c}")).unwrap_or_default();
        issues.push(
            Some(key),
            context,
            Diagnostic::error(
                "invalid_action",
                format!(
                    r#"Unknown action "{action}" for "{key}"{place} — this binding is ignored"#
                ),
            )
            .suggest(suggestion(action, actions)),
        );
    }
}

/// Two key patterns name the same keys (chunk-z0vtgbmd.js C8t).
fn same_key(a: &str, b: &str) -> bool {
    let (a, b) = (normal(a), normal(b));
    let strokes = |keys: &str| -> Option<Vec<Stroke>> {
        let chord: Vec<_> = keys.split(' ').filter_map(Stroke::parse).collect();
        (chord.len() == keys.split(' ').count()).then_some(chord)
    };
    a == b || strokes(&a).is_some_and(|chord| strokes(&b) == Some(chord))
}

// Object decoding keeps the last value. Look for repeated property names in the
// original blocks as well, while the earlier occurrences are still visible.
fn duplicates(raw: &str) -> Vec<(String, String, Diagnostic)> {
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
                let issue = Diagnostic::warning(
                    "duplicate",
                    format!(r#"Duplicate key "{k}" in {context} bindings"#),
                )
                .suggest(
                    "This key appears multiple times in the same context. \
                     JSON uses the last value, earlier values are ignored.",
                );
                issues.push((k.to_owned(), context.to_owned(), issue));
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
