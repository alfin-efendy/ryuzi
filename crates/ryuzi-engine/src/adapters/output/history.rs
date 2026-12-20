//! The prompt history, `history.jsonl` in the profile directory: one JSON object per line, as the
//! comparator writes it (fixtures/terminal/exit-paths.json, lone-esc-hold-120x40.json). The
//! `project` field keeps the Workspace's path with backslashes (first-run-120x40.json).

use std::collections::hash_map::RandomState;
use std::fs::OpenOptions;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{process, profile};

/// Appends `display` to the history of `workspace` in session `session`.
pub fn append<'a>(
    display: &str,
    pastes: impl Iterator<Item = (usize, &'a str)>,
    workspace: &Path,
    session: &str,
) -> io::Result<()> {
    let Some(dir) = profile::profile_dir() else {
        return Ok(());
    };
    let mut line = record(display, pastes, workspace, session, process::now_ms()).to_string();
    line.push('\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("history.jsonl"))?
        .write_all(line.as_bytes())
}

/// The shell commands of the history of `workspace`, newest first, each once, at most 50: the
/// entries whose display starts with '!', without it and trimmed (chunk-7efwbsvy.js, `aTo`).
pub fn shell_commands(workspace: &Path) -> Vec<String> {
    let Some(dir) = profile::profile_dir() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(dir.join("history.jsonl")) else {
        return Vec::new();
    };
    let project = workspace.to_string_lossy();
    let mut commands: Vec<String> = Vec::new();
    for line in text.lines().rev() {
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if entry["project"].as_str() != Some(project.as_ref()) {
            continue;
        }
        let Some(command) = entry["display"].as_str().and_then(|d| d.strip_prefix('!')) else {
            continue;
        };
        let command = command.trim();
        if !command.is_empty() && !commands.iter().any(|known| known == command) {
            commands.push(command.to_owned());
        }
        if commands.len() >= 50 {
            break;
        }
    }
    commands
}

fn record<'a>(
    display: &str,
    pastes: impl Iterator<Item = (usize, &'a str)>,
    workspace: &Path,
    session: &str,
    timestamp: u64,
) -> Value {
    let contents = pastes
        .map(|(id, content)| {
            (
                id.to_string(),
                json!({"id": id, "type": "text", "content": content}),
            )
        })
        .collect();
    let mut record = Map::new();
    record.insert("display".into(), display.into());
    record.insert("pastedContents".into(), Value::Object(contents));
    record.insert("timestamp".into(), timestamp.into());
    record.insert("project".into(), workspace.to_string_lossy().into());
    record.insert("sessionId".into(), session.into());
    Value::Object(record)
}

/// A new session id: a random version 4 UUID.
pub fn new_session_id() -> String {
    let half = || {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u128(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
        );
        hasher.write_u32(std::process::id());
        hasher.finish()
    };
    let bits = (u128::from(half()) << 64) | u128::from(half());
    // The version (4) and variant (10) bits.
    let bits = (bits & !(0xf << 76) & !(0x3 << 62)) | (0x4 << 76) | (0x2 << 62);
    let hex = format!("{bits:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_keeps_the_comparators_keys_and_order() {
        let record = record(
            "/exit",
            std::iter::empty(),
            Path::new(r"D:\w\ws"),
            "0b8f6a3e-1d2c-4f5e-9a7b-c6d5e4f3a2b1",
            1_796_579_555_878,
        );
        assert_eq!(
            record.to_string(),
            r#"{"display":"/exit","pastedContents":{},"timestamp":1796579555878,"project":"D:\\w\\ws","sessionId":"0b8f6a3e-1d2c-4f5e-9a7b-c6d5e4f3a2b1"}"#
        );
    }

    #[test]
    fn session_ids_are_version_4_uuids() {
        let id = new_session_id();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"), "{id}");
        assert_ne!(id, new_session_id());
    }
}
