//! Validation of the profile blocks (chunk-xp3vtj82.js Cn, Pn, $n and Ln).
//! Some diagnostics are errors even though the binding remains effective.

use super::*;
use regex::Regex;
use std::collections::{HashMap, HashSet};

// R8t also names contexts with no default keys. The diagnostic lists them in declaration
// order, not the order in which focused contexts are tried.
pub(super) const CONTEXTS:&str="Global, Chat, Autocomplete, Confirmation, HeldMessage, PermissionPrompt, Help, ProactivityMenu, Transcript, HistorySearch, Task, ThemePicker, Settings, Tabs, Attachments, Footer, AbovePrompt, AbovePromptInput, AbovePromptSelect, Pane, PaneField, MessageSelector, DiffDialog, DiffPanel, FeedbackSurvey, SessionTabs, ModelPicker, EffortSlider, Select, Plugin, Scroll, Agents";
const NAMESPACES:&str="app:, strip:, history:, chat:, autocomplete:, confirm:, heldMessage:, permissionPrompt:, tabs:, transcript:, historySearch:, task:, theme:, help:, proactivityMenu:, attachments:, footer:, abovePrompt:, pane:, diff:, feedbackSurvey:, modelPicker:, effortSlider:, select:, plugin:, permission:, settings:, voice:, scroll:, selection:, agents:";

/// The reference's action names (chunk-z0vtgbmd.js `ZLt`), also those without a default key.
const ACTIONS: [&str; 179] = [
    "app:interrupt",
    "app:exit",
    "app:toggleTodos",
    "app:toggleTranscript",
    "app:toggleBrief",
    "app:toggleReplTab",
    "app:toggleDiffNoiseFilter",
    "app:diffFileListUp",
    "app:diffFileListDown",
    "app:toggleDiffPreSession",
    "app:cycleDiffBase",
    "app:closeSession",
    "app:toggleTerminal",
    "app:redraw",
    "app:openArtifact",
    "strip:jump1",
    "strip:jump2",
    "strip:jump3",
    "strip:jump4",
    "strip:jump5",
    "strip:jump6",
    "strip:jump7",
    "strip:jump8",
    "strip:jump9",
    "strip:next",
    "strip:previous",
    "strip:tabNext",
    "strip:tabPrevious",
    "strip:viewAll",
    "strip:toggle",
    "strip:new",
    "history:search",
    "history:previous",
    "history:next",
    "chat:cancel",
    "chat:killAgents",
    "chat:cycleMode",
    "chat:cycleProactivity",
    "chat:attentionUp",
    "chat:attentionDown",
    "chat:modelPicker",
    "chat:increaseEffort",
    "chat:decreaseEffort",
    "chat:fastMode",
    "chat:defaultToNewerModel",
    "chat:thinkingToggle",
    "chat:workflowKeywordToggle",
    "chat:submit",
    "chat:queueSubmit",
    "chat:sendNow",
    "chat:newline",
    "chat:undo",
    "chat:externalEditor",
    "chat:stash",
    "chat:imagePaste",
    "chat:clearInput",
    "chat:clearScreen",
    "autocomplete:accept",
    "autocomplete:dismiss",
    "autocomplete:previous",
    "autocomplete:next",
    "confirm:yes",
    "confirm:no",
    "confirm:previous",
    "confirm:next",
    "confirm:nextField",
    "confirm:previousField",
    "confirm:cycleMode",
    "heldMessage:alwaysDeliver",
    "permissionPrompt:reportUnwanted",
    "confirm:toggle",
    "tabs:next",
    "tabs:previous",
    "transcript:toggleShowAll",
    "transcript:exit",
    "historySearch:next",
    "historySearch:accept",
    "historySearch:cancel",
    "historySearch:execute",
    "historySearch:cycleScope",
    "task:background",
    "theme:toggleSyntaxHighlighting",
    "theme:editCustom",
    "help:dismiss",
    "proactivityMenu:previousMode",
    "proactivityMenu:nextMode",
    "attachments:next",
    "attachments:previous",
    "attachments:remove",
    "attachments:exit",
    "footer:up",
    "footer:down",
    "footer:next",
    "footer:previous",
    "footer:openSelected",
    "footer:clearSelection",
    "footer:close",
    "footer:dismiss",
    "abovePrompt:toggle",
    "abovePrompt:focus",
    "abovePrompt:next",
    "abovePrompt:previous",
    "abovePrompt:press",
    "abovePrompt:leave",
    "abovePrompt:highlightNext",
    "abovePrompt:highlightPrevious",
    "pane:scrollUp",
    "pane:scrollDown",
    "pane:pageUp",
    "pane:pageDown",
    "pane:top",
    "pane:bottom",
    "pane:grow",
    "pane:shrink",
    "pane:close",
    "pane:next",
    "pane:previous",
    "diff:dismiss",
    "diff:previousSource",
    "diff:nextSource",
    "diff:back",
    "diff:previousFile",
    "diff:nextFile",
    "feedbackSurvey:bad",
    "feedbackSurvey:fine",
    "feedbackSurvey:good",
    "modelPicker:decreaseEffort",
    "modelPicker:increaseEffort",
    "modelPicker:thisSessionOnly",
    "effortSlider:decreaseEffort",
    "effortSlider:increaseEffort",
    "effortSlider:toggleUltracode",
    "effortSlider:thisSessionOnly",
    "effortSlider:adaptive",
    "select:next",
    "select:previous",
    "select:pageUp",
    "select:pageDown",
    "select:first",
    "select:last",
    "select:accept",
    "select:cancel",
    "plugin:toggle",
    "plugin:install",
    "plugin:favorite",
    "plugin:cycleMarketplace",
    "permission:toggleDebug",
    "settings:search",
    "settings:retry",
    "settings:periodDay",
    "settings:periodWeek",
    "settings:fixUsage",
    "settings:sortByTokens",
    "voice:pushToTalk",
    "scroll:pageUp",
    "scroll:pageDown",
    "scroll:lineUp",
    "scroll:lineDown",
    "scroll:top",
    "scroll:bottom",
    "scroll:halfPageUp",
    "scroll:halfPageDown",
    "scroll:fullPageUp",
    "scroll:fullPageDown",
    "selection:copy",
    "selection:clear",
    "selection:extendLeft",
    "selection:extendRight",
    "selection:extendUp",
    "selection:extendDown",
    "selection:extendLineStart",
    "selection:extendLineEnd",
    "agents:switchView",
    "agents:togglePin",
    "agents:find",
    "agents:nextGroup",
    "agents:previousGroup",
    "agents:rename",
    "agents:setGroup",
];

/// Deprecated action names and the names they bind (chunk-z0vtgbmd.js `p` and `S`).
const DEPRECATED: [(&str, &str); 6] = [
    ("messageSelector:up", "select:previous"),
    ("messageSelector:down", "select:next"),
    ("messageSelector:top", "select:first"),
    ("messageSelector:bottom", "select:last"),
    ("messageSelector:select", "select:accept"),
    ("diff:viewDetails", "select:accept"),
];

/// The action an entry's name binds, if the name is known.
pub(super) fn known_action(name: &str) -> Option<&'static str> {
    ACTIONS.into_iter().find(|a| *a == name).or_else(|| {
        DEPRECATED
            .into_iter()
            .find(|(old, _)| *old == name)
            .map(|(_, new)| new)
    })
}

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

/// The loader prepends j's per-block warnings to O's deduplicated list. Only the
/// latter combines issues across blocks (Pn, $n and Ln).
pub(super) fn validate(raw: &str, blocks: &[Value], platform: Platform) -> Vec<Diagnostic> {
    let mut issues = Issues {
        list: duplicates(raw),
        ..Issues::default()
    };
    let known = |name: &str| CONTEXTS.split(", ").any(|c| c == name);
    let mut entries = Vec::new();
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
            check(&mut issues, context, key, action.as_str());
            if let Some(pattern) = canonical_pattern(key) {
                entries.push((name, key, pattern, action.as_str().unwrap_or("null")));
            }
        }
    }
    let mut bound = HashMap::new();
    for &(context, key, ref pattern, action) in &entries {
        if let Some(previous) = bound.insert((context, pattern), action) {
            if !previous.is_empty() && previous != action {
                issues.push(
                    Some(key),
                    Some(context),
                    Diagnostic::warning(
                        "duplicate",
                        format!(r#"Duplicate binding "{key}" in {context} context"#),
                    )
                    .suggest(format!(
                        r#"Previously bound to "{previous}". Only the last binding will be used."#
                    )),
                );
            }
        }
    }
    let reserved = reserved(platform);
    for (context, key, pattern, _) in entries {
        // Ln compares a single parsed press, whose modifier flags are booleans.
        if pattern.contains(' ') {
            continue;
        }
        let mut parts: Vec<_> = pattern.split('+').collect();
        parts.dedup();
        let pattern = parts.join("+");
        if let Some(found) = reserved.iter().find(|r| r.key == pattern) {
            // Ln formats the parsed chord. Caps Lock aliases retain their spelling.
            let label = if found.key == "capslock" {
                normal(key)
            } else {
                pattern
            };
            issues.push(
                Some(&label),
                Some(context),
                Diagnostic {
                    kind: "reserved",
                    severity: found.severity,
                    message: format!(r#""{label}" may not work: {}"#, found.reason),
                    suggestion: None,
                },
            );
        }
    }
    issues.list
}

/// Pn's checks of one entry. `context` is the block's when it names a context.
fn check(issues: &mut Issues, context: Option<&str>, key: &str, action: Option<&str>) {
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
    } else if known_action(action).is_none() {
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
            .suggest(suggestion(action)),
        );
    } else if action == "voice:pushToTalk" && plain_letter(key) && canonical_pattern(key).is_some()
    {
        issues.push(
            Some(key),
            context,
            Diagnostic::warning(
                "invalid_action",
                format!(
                    r#"Binding "{key}" to voice:pushToTalk prints into the input during warmup; "#
                ) + "use space or a modifier combo like meta+k",
            ),
        );
    }
}

/// The first key of `keys` is a letter with no modifier.
fn plain_letter(keys: &str) -> bool {
    let first = keys.split_whitespace().next().unwrap_or_default();
    first.len() == 1 && first.chars().all(|c| c.is_ascii_alphabetic())
}

/// Compare file spellings independently of what the terminal can deliver (C8t).
/// Y drops patterns where one press contains two non-modifier keys.
fn canonical_pattern(key: &str) -> Option<String> {
    let keys = normal(key);
    let mut chord = Vec::new();
    for press in keys.split(' ') {
        let mut modifiers = Vec::new();
        let mut name = "";
        let mut has_key = false;
        for part in press.split('+') {
            match part {
                "ctrl" | "control" => modifiers.push("ctrl"),
                "alt" | "opt" | "option" | "meta" => modifiers.push("alt"),
                "cmd" | "command" | "super" | "win" => modifiers.push("cmd"),
                "shift" => modifiers.push("shift"),
                "" => name = "",
                _ if has_key => return None,
                _ => {
                    has_key = true;
                    name = match part {
                        "esc" => "escape",
                        "return" => "enter",
                        "del" => "delete",
                        "↑" => "up",
                        "↓" => "down",
                        "←" => "left",
                        "→" => "right",
                        "caps" | "caps-lock" | "caps_lock" => "capslock",
                        _ => part,
                    };
                }
            }
        }
        modifiers.sort_unstable();
        modifiers.push(name);
        chord.push(modifiers.join("+"));
    }
    Some(chord.join(" "))
}

// Object decoding keeps the last value. Look for repeated property names in the
// original blocks as well, while the earlier occurrences are still visible.
fn duplicates(raw: &str) -> Vec<Diagnostic> {
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    static KEY: OnceLock<Regex> = OnceLock::new();
    let block = BLOCK.get_or_init(|| {
        Regex::new(r#""bindings"\s*:\s*\{([^{}]*(?:\{[^{}]*\}[^{}]*)*)\}"#).unwrap()
    });
    let key = KEY.get_or_init(|| Regex::new(r#""((?:[^"\\]|\\.)*)"\s*:"#).unwrap());
    // The block's context is the one written before its bindings, with no brace between.
    static CONTEXT: OnceLock<Regex> = OnceLock::new();
    let named = CONTEXT.get_or_init(|| Regex::new(r#""context"\s*:\s*"([^"]+)"[^{]*$"#).unwrap());
    let mut issues = vec![];
    for found in block.captures_iter(raw) {
        let before = &raw[..found.get(0).unwrap().start()];
        let context = named
            .captures(before)
            .map_or("unknown", |name| name.get(1).unwrap().as_str());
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
                issues.push(issue);
            }
        }
    }
    issues
}

pub(super) fn suggestion(name: &str) -> String {
    // En compares JavaScript string indices (UTF-16 code units).
    let lower: Vec<_> = name.to_lowercase().encode_utf16().collect();
    let nearest = ACTIONS
        .iter()
        .filter(|a| a.len().abs_diff(lower.len()) <= 2)
        .map(|a| {
            let candidate: Vec<_> = a.to_ascii_lowercase().encode_utf16().collect();
            (distance(&lower, &candidate), a)
        })
        .min_by_key(|(distance, _)| *distance);
    if let Some((0..=2, action)) = nearest {
        return format!(r#"Did you mean "{action}"?"#);
    }
    let space = format!("{}:", name.split(':').next().unwrap());
    let valid: Vec<_> = ACTIONS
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

fn distance(a: &[u16], b: &[u16]) -> usize {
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
