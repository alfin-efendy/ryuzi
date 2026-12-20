//! The profile's keybindings.json. The editor can replace or delete the file, and another
//! editor can save it while the shell is open.

use super::*;
use serde_json::{json, Value};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::SystemTime;

mod diagnostics;
use diagnostics::Diagnostic;

#[cfg(test)]
mod tests;

fn template(platform: Platform) -> String {
    let mut blocks = Vec::new();
    let defaults = defaults(platform);
    for group in defaults.chunk_by(|a, b| a.context == b.context) {
        let context = group[0].context;
        if matches!(context, Context::FeedbackSurvey | Context::PermissionPrompt) {
            continue;
        }
        let mut bindings = json!({});
        for binding in group {
            let Some(action) = binding.action.as_deref() else {
                continue;
            };
            // chunk-e0p5w7mr.js f, a: omit the interrupt/exit keys even in other
            // contexts, and omit the Chat effort shortcuts while that feature is off.
            if matches!(binding.keys.as_str(), "ctrl+c" | "ctrl+d")
                || matches!(action, "chat:increaseEffort" | "chat:decreaseEffort")
            {
                continue;
            }
            bindings[&binding.keys] = json!(action);
        }
        blocks.push(json!({"context": format!("{context:?}"),"bindings":bindings}));
    }
    serde_json::to_string_pretty(&json!({"bindings":blocks})).unwrap() + "\n"
}

#[derive(Debug)]
struct Loaded {
    bindings: Vec<Binding>,
    diagnostics: Vec<Diagnostic>,
}

impl Loaded {
    fn error(platform: Platform, issue: Diagnostic) -> Self {
        Self {
            bindings: defaults(platform),
            diagnostics: vec![issue],
        }
    }
}

#[derive(Debug)]
pub struct Profile {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    loaded: Option<Loaded>,
}

impl Profile {
    pub fn open(path: PathBuf) -> Self {
        let mut profile = Self {
            path,
            stamp: None,
            loaded: None,
        };
        profile.reload();
        profile
    }

    pub fn bindings(&self) -> &[Binding] {
        self.loaded
            .as_ref()
            .map_or_else(|| table(), |loaded| &loaded.bindings)
    }

    // A binding change is observed at the next input. Do not parse a file while an
    // external editor is still writing it. Deletion takes effect immediately.
    pub fn refresh(&mut self, now: SystemTime) {
        let stamp = self.stamp();
        if stamp == self.stamp {
            return;
        }
        if let Some((saved, _)) = stamp {
            if now
                .duration_since(saved)
                .is_ok_and(|age| age < Duration::from_millis(500))
            {
                return;
            }
        }
        self.reload();
    }

    fn stamp(&self) -> Option<(SystemTime, u64)> {
        let stat = fs::metadata(&self.path).ok()?;
        Some((stat.modified().ok()?, stat.len()))
    }

    fn reload(&mut self) {
        self.stamp = self.stamp();
        let platform = Platform::current();
        self.loaded = match fs::read_to_string(&self.path) {
            Ok(raw) => Some(parse(&raw, platform)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => Some(Loaded::error(platform, Diagnostic::read(error))),
        };
    }

    fn create(&self) -> io::Result<bool> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        match fs::File::create_new(&self.path) {
            Ok(mut file) => {
                file.write_all(template(Platform::current()).as_bytes())?;
                Ok(true)
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub fn edit(
        &mut self,
        open: impl FnOnce(&std::path::Path) -> Result<(), String>,
    ) -> Vec<String> {
        let path = self.path.display();
        let created = match self.create() {
            Ok(created) => created,
            Err(error) => return vec![format!("Couldn't create {path}: {error}")],
        };
        let result = match open(&self.path) {
            Ok(()) if created => vec![
                format!("Created {path} with template."),
                "Opened in your editor.".into(),
            ],
            Ok(()) => vec![format!("Opened {path} in your editor.")],
            Err(error) if created => vec![format!("Created {path}. {error}")],
            Err(error) => vec![format!("Your keybindings are in {path}. {error}")],
        };
        self.reload();
        result
    }
}

// Keep an explicit null in the table: a removed Ctrl+G must not fall through
// to the draft editor, and a removed chord must not start a wait.
fn parse(raw: &str, platform: Platform) -> Loaded {
    let root: Value = match serde_json::from_str(raw) {
        Ok(value) => value,
        Err(error) => {
            let reason = if error.is_eof() {
                "Unexpected EOF"
            } else {
                "Unable to parse JSON string"
            };
            return Loaded::error(
                platform,
                Diagnostic::read(format!("JSON Parse error: {reason}")),
            );
        }
    };
    let Some(blocks) = root.get("bindings") else {
        return Loaded::error(
            platform,
            Diagnostic::error(
                "parse_error",
                r#"keybindings.json must have a "bindings" array"#,
            )
            .suggest(r#"Use format: { "bindings": [ ... ] }"#),
        );
    };
    let Some(blocks) = blocks.as_array() else {
        return Loaded::error(
            platform,
            Diagnostic::error("parse_error", r#""bindings" must be an array"#)
                .suggest(r#"Set "bindings" to an array of keybinding blocks"#),
        );
    };
    let mut loaded = Loaded {
        bindings: defaults(platform),
        diagnostics: diagnostics::duplicates(raw),
    };
    let mut actions = Vec::new();
    for name in loaded.bindings.iter().filter_map(|b| b.action.as_deref()) {
        if !actions.contains(&name) {
            actions.push(name);
        }
    }
    let mut entries = vec![];
    let mut malformed = false;
    for (index, block) in blocks.iter().enumerate() {
        let prefix = format!("Keybinding block {}", index + 1);
        if !block.is_object() {
            loaded.diagnostics.push(Diagnostic::error(
                "parse_error",
                format!("{prefix} is not an object"),
            ));
            malformed = true;
            continue;
        }
        let name = block["context"].as_str();
        if let Some(name) = name {
            if !diagnostics::CONTEXTS.split(", ").any(|c| c == name) {
                loaded.diagnostics.push(
                    Diagnostic::error("invalid_context", format!(r#"Unknown context "{name}""#))
                        .suggest(format!("Valid contexts: {}", diagnostics::CONTEXTS)),
                );
            }
        } else {
            loaded.diagnostics.push(Diagnostic::error(
                "parse_error",
                format!(r#"{prefix} missing "context" field"#),
            ));
            malformed = true;
        }
        let Some(bindings) = block["bindings"].as_object() else {
            loaded.diagnostics.push(Diagnostic::error(
                "parse_error",
                format!(r#"{prefix} missing "bindings" field"#),
            ));
            malformed = true;
            continue;
        };
        let context = Context::ORDER
            .into_iter()
            .find(|c| name.is_some_and(|s| s == format!("{c:?}")));
        for (key, value) in bindings {
            if !value.is_string() && !value.is_null() {
                loaded.diagnostics.push(Diagnostic::error(
                    "invalid_action",
                    format!(r#"Invalid action for "{key}": must be a string or null"#),
                ));
                malformed = true;
                continue;
            }
            if let Some(context) = context {
                if let Some(entry) = entry(
                    context,
                    key,
                    value.as_str(),
                    &actions,
                    &mut loaded.diagnostics,
                ) {
                    entries.push(entry);
                }
            }
        }
    }
    if !malformed {
        loaded.merge(entries, platform);
    }
    loaded
}

fn entry(
    context: Context,
    key: &str,
    action: Option<&str>,
    actions: &[&str],
    issues: &mut Vec<Diagnostic>,
) -> Option<Binding> {
    if key != " " && key.split('+').any(|part| part.trim().is_empty()) {
        issues.push(
            Diagnostic::error("parse_error", format!(r#"Empty key part in "{key}""#))
                .suggest(r#"Remove extra "+" characters"#),
        );
        return None;
    }
    if let Some(name) = action {
        if let Some(command) = name.strip_prefix("command:") {
            if context != Context::Chat {
                issues.push(Diagnostic::warning("invalid_action",format!(r#"Command binding "{name}" must be in "Chat" context, not "{context:?}""#)).suggest(r#"Move this binding to a block with "context": "Chat""#));
                return None;
            }
            if command.is_empty()
                || !command
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_'))
            {
                issues.push(Diagnostic::warning("invalid_action",format!(r#"Command binding "{name}" for "{key}": a command name can only contain letters, numbers, colons, hyphens, and underscores"#)));
                return None;
            }
        } else if !actions.contains(&name) {
            issues.push(Diagnostic::error("invalid_action",format!(r#"Unknown action "{name}" for "{key}" in {context:?} — this binding is ignored"#)).suggest(diagnostics::suggestion(name,actions)));
            return None;
        }
    }
    let keys = if key == " " {
        "space".to_owned()
    } else {
        key.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    };
    Some(Binding {
        context,
        keys,
        action: action.map(str::to_owned),
    })
}

impl Loaded {
    fn merge(&mut self, entries: Vec<Binding>, platform: Platform) {
        let reserved = reserved(platform);
        let mut warnings = vec![];
        let mut user: Vec<Binding> = vec![];
        for entry in entries {
            let chord = entry.chord();
            let single = !entry.keys.contains(' ');
            if let Some(key) = reserved.iter().find(|k| {
                single
                    && (k.key == entry.keys
                        || Stroke::parse(k.key).is_some_and(|stroke| chord == [stroke]))
            }) {
                warnings.push(Diagnostic {
                    kind: "reserved",
                    severity: key.severity,
                    message: format!(r#""{}" may not work: {}"#, key.key, key.reason),
                    suggestion: None,
                });
            }
            // Diagnose even undeliverable reserved keys such as Caps Lock, but
            // never let an invalid prefix collapse a chord to its final key.
            if chord.len() != entry.keys.split(' ').count() {
                continue;
            }
            let same = |other: &Binding| other.context == entry.context && other.chord() == chord;
            if let Some(previous) = user.iter_mut().find(|b| same(b)) {
                if previous.action != entry.action {
                    let old = previous.action.as_deref().unwrap_or("null");
                    self.diagnostics.push(
                        Diagnostic::warning(
                            "duplicate",
                            format!(
                                r#"Duplicate binding "{}" in {:?} context"#,
                                entry.keys, entry.context
                            ),
                        )
                        .suggest(format!(
                            r#"Previously bound to "{old}". Only the last binding will be used."#
                        )),
                    );
                }
                *previous = entry;
            } else {
                self.bindings.retain(|b| !same(b));
                user.push(entry);
            }
        }
        self.diagnostics.extend(warnings);
        self.bindings.extend(user);
    }
}
