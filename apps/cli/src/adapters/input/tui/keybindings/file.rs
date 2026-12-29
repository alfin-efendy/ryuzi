//! The profile's keybindings.json. The editor can replace or delete the file, and another
//! editor can save it while the shell is open.

use super::*;
use crate::adapters::output::safe_mode;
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

    /// The profile's keybindings.json, for a screen the shell shows before its composer or
    /// beside it: the onboarding offer and the resume picker.
    pub fn in_profile() -> Option<Self> {
        crate::adapters::output::profile::data_dir()
            .map(|dir| Self::open(dir.join("keybindings.json")))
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
        // The default keys alone, with the file unread (fixtures/settings/safe-mode-120x40.json,
        // keys).
        if safe_mode::on() {
            return;
        }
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
        let later = safe_mode::by().map(later).unwrap_or_default();
        let result = match open(&self.path) {
            Ok(()) if created => vec![
                format!("Created {path} with template."),
                format!("Opened in your editor.{later}"),
            ],
            Ok(()) => vec![format!("Opened {path} in your editor.{later}")],
            Err(error) if created => vec![format!("Created {path}. {error}")],
            Err(error) => vec![format!("Your keybindings are in {path}. {error}")],
        };
        self.reload();
        result
    }
}

/// What /keybindings adds in safe mode, which does not read the file.
fn later(by: safe_mode::By) -> String {
    format!(
        " (Safe mode: custom keybindings are disabled this session — changes take effect after \
         you {}.)",
        by.way_out()
    )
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
    // chunk-xp3vtj82.js P: a block of another shape gives one issue, and the defaults stay.
    if let Some(issue) = blocks
        .iter()
        .enumerate()
        .find_map(|(index, block)| diagnostics::shape(index, block))
    {
        return Loaded::error(platform, issue);
    }
    let mut loaded = Loaded {
        bindings: defaults(platform),
        diagnostics: Vec::new(),
    };
    let diagnostics = diagnostics::validate(raw, blocks, platform);
    let mut entries = vec![];
    for block in blocks {
        let name = block["context"].as_str();
        let Some(context) = Context::ORDER
            .into_iter()
            .find(|c| name.is_some_and(|s| s == format!("{c:?}")))
        else {
            continue;
        };
        for (key, value) in block["bindings"].as_object().into_iter().flatten() {
            entries.extend(entry(context, key, value.as_str()));
        }
    }
    loaded.diagnostics = diagnostics;
    loaded.merge(entries);
    loaded
}

/// A key pattern as a binding holds it: lowercase, one space between the keys of a chord.
fn normal(key: &str) -> String {
    if key == " " {
        return "space".to_owned();
    }
    key.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// A command name holds only letters, digits, colons, hyphens and underscores.
fn valid_command(command: &str) -> bool {
    !command.is_empty()
        && command
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_'))
}

/// The binding an entry adds, if it is valid. Its issues are the validator's.
fn entry(context: Context, key: &str, action: Option<&str>) -> Option<Binding> {
    if key != " " && key.split('+').any(|part| part.trim().is_empty()) {
        return None;
    }
    let action = match action {
        None => None,
        Some(name) => Some(match name.strip_prefix("command:") {
            Some(command) if context == Context::Chat && valid_command(command) => name,
            Some(_) => return None,
            None => diagnostics::known_action(name)?,
        }),
    };
    Some(Binding {
        context,
        keys: normal(key),
        action: action.map(str::to_owned),
    })
}

impl Loaded {
    fn merge(&mut self, entries: Vec<Binding>) {
        let mut user: Vec<Binding> = vec![];
        for entry in entries {
            let chord = entry.chord();
            // Never let an invalid prefix collapse a chord to its final key.
            if chord.len() != entry.keys.split(' ').count() {
                continue;
            }
            // A later entry of the same keys shadows the earlier, and is the later binding
            // (chunk-xp3vtj82.js `fn`).
            let same = |other: &Binding| other.context == entry.context && other.chord() == chord;
            user.retain(|b| !same(b));
            self.bindings.retain(|b| !same(b));
            user.push(entry);
        }
        self.bindings.extend(user);
    }
}
