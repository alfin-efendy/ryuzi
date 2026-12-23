//! The files of an agent team under the profile (F12 R63; ADR 0004):
//! `teams/<team>/config.json` and each member's inbox, `teams/<team>/inboxes/<member>.json`, a
//! JSON array of messages (fixtures/background/teammate-alone-print.json, `teamFiles`).

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::PathBuf;

use serde_json::Value;

use crate::application::tools::team::Files;
use crate::domain::plugin::json;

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

    /// The file is locked while it is rewritten, so that two senders lose no message. One that
    /// does not parse counts as empty, and a byte that is not UTF-8 is U+FFFD
    /// (chunk-tpy2495e.js `umt`).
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
        let mut text = Vec::new();
        file.read_to_end(&mut text)?;
        let mut messages = match json::parse(&String::from_utf8_lossy(&text)) {
            Ok(Value::Array(messages)) => messages,
            _ => Vec::new(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use serde_json::json;

    /// chunk-tpy2495e.js `umt`: an inbox that does not parse is taken for an empty one, so that
    /// a file a sender left torn does not keep its member from every later message.
    #[test]
    fn an_inbox_that_does_not_parse_takes_the_message_as_an_empty_one() {
        let scratch = Scratch::new("team-files");
        let files = TeamFiles::new(scratch.0.clone());
        let inbox = scratch.0.join("teams/probe/inboxes/team-lead.json");
        let read = || serde_json::from_slice::<Value>(&fs::read(&inbox).unwrap()).unwrap();
        files.post("probe", "team-lead", &json!({"n": 1})).unwrap();
        files.post("probe", "team-lead", &json!({"n": 2})).unwrap();
        assert_eq!(read(), json!([{"n": 1}, {"n": 2}]));
        for torn in [&b"[{\"n\": 1"[..], b"{}", b"\xff\xfe"] {
            fs::write(&inbox, torn).unwrap();
            files.post("probe", "team-lead", &json!({"n": 3})).unwrap();
            assert_eq!(read(), json!([{"n": 3}]));
        }
    }

    /// The reference reads the file as text, in which a byte that is not UTF-8 is U+FFFD, and
    /// parses that as `JSON.parse` does: one bad character costs no waiting message.
    #[test]
    fn a_bad_character_in_an_inbox_keeps_its_messages() {
        let scratch = Scratch::new("team-files-character");
        let files = TeamFiles::new(scratch.0.clone());
        let inbox = scratch.0.join("teams/probe/inboxes/team-lead.json");
        files.post("probe", "team-lead", &json!({"n": 1})).unwrap();
        for bad in [&b"[{\"text\": \"a\xff\"}]"[..], br#"[{"text": "a\ud83d"}]"#] {
            fs::write(&inbox, bad).unwrap();
            files.post("probe", "team-lead", &json!({"n": 2})).unwrap();
            let kept: Value = serde_json::from_slice(&fs::read(&inbox).unwrap()).unwrap();
            assert_eq!(kept, json!([{"text": "a\u{fffd}"}, {"n": 2}]));
        }
    }
}
