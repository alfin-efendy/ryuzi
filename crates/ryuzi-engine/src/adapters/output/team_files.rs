//! The files of an agent team under the profile (F12 R63; ADR 0004):
//! `teams/<team>/config.json` and each member's inbox, `teams/<team>/inboxes/<member>.json`, a
//! JSON array of messages (fixtures/background/teammate-alone-print.json, `teamFiles`).

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::PathBuf;

use serde_json::Value;

use crate::application::tools::team::Files;

/// The team files of the profile in `data`, its data folder.
#[derive(Debug)]
pub struct TeamFiles {
    data: PathBuf,
}

impl TeamFiles {
    pub fn new(data: PathBuf) -> Self {
        TeamFiles { data }
    }
}

impl Files for TeamFiles {
    /// The team's name as it is, after the profile's folder (a-all, `teamConfig`).
    fn config(&self, team: &str) -> String {
        format!("{}/teams/{team}/config.json", self.data.display())
    }

    /// The file is locked while it is rewritten, so that two senders lose no message.
    fn post(&self, team: &str, to: &str, message: &Value) -> io::Result<()> {
        let inboxes = self.data.join("teams").join(safe(team)).join("inboxes");
        fs::create_dir_all(&inboxes)?;
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(inboxes.join(format!("{}.json", safe(to))))?;
        file.lock()?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        let mut messages: Vec<Value> = match text.is_empty() {
            true => Vec::new(),
            false => serde_json::from_str(&text)?,
        };
        messages.push(message.clone());
        let text = serde_json::to_string_pretty(&messages)?;
        file.rewind()?;
        file.set_len(0)?;
        file.write_all(text.as_bytes())
    }
}

/// `name` as a file or folder name: every UTF-16 unit but an ASCII letter, a digit, `_` and `-`
/// becomes `-` (a-odd-names).
fn safe(name: &str) -> String {
    name.encode_utf16()
        .map(|unit| match char::from_u32(unit.into()) {
            Some(c) if c.is_ascii_alphanumeric() || c == '_' || c == '-' => c,
            _ => '-',
        })
        .collect()
}
