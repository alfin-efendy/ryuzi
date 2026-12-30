//! Reads a journal that its writer goes on with: all of it the first time, and then only what was
//! added.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use serde_json::{Map, Value};

use super::decode::{checked_object, decode_through, keep_result, preview_record};
use super::record::is_api_error;
use crate::domain::journal::{KeptResults, Record};
use crate::domain::session::Message;

/// How far a journal was read.
#[derive(Debug, Default)]
pub struct Follow {
    /// The bytes read, to the end of a whole line.
    read: u64,
    /// The ID of the last record read, which the next one names as its parent.
    last: Option<String>,
    results: KeptResults,
}

/// What [`Follow::read`] read.
#[derive(Debug, PartialEq)]
pub enum Found {
    /// Every record of the journal, in place of those read before.
    All(Vec<Record>),
    /// The records after those read before.
    More(Vec<Record>),
}

impl Follow {
    /// What the journal keeps of the calls' results beside the records read so far.
    pub fn results(&self) -> &KeptResults {
        &self.results
    }

    /// The records of the journal at `journal` since the last call. It takes no writer lock, so
    /// that a conversation can be read while it goes on.
    pub fn read(&mut self, journal: &Path) -> io::Result<Found> {
        let mut file = File::open(journal)?;
        let mut bytes = Vec::new();
        if self.last.is_some() && file.metadata()?.len() >= self.read {
            file.seek(SeekFrom::Start(self.read))?;
            file.read_to_end(&mut bytes)?;
            if let Some(records) = self.added(&bytes) {
                return Ok(Found::More(records));
            }
            bytes.clear();
            file.rewind()?;
        }
        file.read_to_end(&mut bytes)?;
        let mut last = None;
        let copied = |row: Map<String, Value>, _, _| last = id(&row);
        let decoded = decode_through(&bytes, None, copied, preview_record, None);
        (self.read, self.last) = (whole(&bytes) as u64, last);
        self.results = decoded.results;
        Ok(Found::All(decoded.records))
    }

    /// The records in the `bytes` after those read, or none when they do not just follow: a damaged
    /// line, a record whose parent is not the last one, and a rewind's summary, which names records
    /// before it.
    fn added(&mut self, bytes: &[u8]) -> Option<Vec<Record>> {
        let end = whole(bytes);
        let mut last = self.last.clone();
        let mut records = Vec::new();
        let lines = bytes[..end].split(|byte| *byte == b'\n');
        for line in lines.filter(|line| !line.is_empty()) {
            let row = checked_object(line)?;
            let Some(id) = id(&row) else {
                continue;
            };
            if row.get("parentUuid").and_then(Value::as_str) != last.as_deref() {
                return None;
            }
            last = Some(id);
            if is_api_error(&row) {
                continue;
            }
            match preview_record(&row) {
                Some(Record::RewindSummary(_)) => return None,
                record => {
                    if let Some(Record::Message(Message::UserBlocks(blocks))) = &record {
                        keep_result(&row, blocks, &mut self.results);
                    }
                    records.extend(record);
                }
            }
        }
        (self.read, self.last) = (self.read + end as u64, last);
        Some(records)
    }
}

fn id(row: &Map<String, Value>) -> Option<String> {
    row.get("uuid").and_then(Value::as_str).map(str::to_owned)
}

/// How many of `bytes` hold whole lines. A last line without its end counts only when it holds a
/// record: else its writer has not finished it.
fn whole(bytes: &[u8]) -> usize {
    let ended = bytes.iter().rposition(|byte| *byte == b'\n');
    let ended = ended.map_or(0, |at| at + 1);
    match checked_object(&bytes[ended..]) {
        Some(_) => bytes.len(),
        None => ended,
    }
}

#[cfg(test)]
mod tests {
    use super::super::record::with_checksum;
    use super::super::tests::{prompt, writer};
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::Journal;
    use serde_json::json;
    use std::fs;
    use std::io::Write;

    /// A journal that grows gives each record once, also one that was read while it was written.
    #[test]
    fn a_growing_journal_gives_only_what_was_added() {
        let scratch = Scratch::new("follow-growing");
        let mut writer = writer(&scratch);
        let file = scratch.0.join("projects").join("ws").join("s1.jsonl");
        let mut follow = Follow::default();
        assert!(follow.read(&file).is_err(), "there is none yet");
        for text in ["one", "two"] {
            writer.append(&prompt(text)).unwrap();
        }
        let all = Found::All(vec![prompt("one"), prompt("two")]);
        assert_eq!(follow.read(&file).unwrap(), all);
        assert_eq!(follow.read(&file).unwrap(), Found::More(Vec::new()));
        for text in ["three", "four"] {
            writer.append(&prompt(text)).unwrap();
        }
        let more = Found::More(vec![prompt("three"), prompt("four")]);
        assert_eq!(follow.read(&file).unwrap(), more);

        writer.append(&prompt("five")).unwrap();
        drop(writer);
        let bytes = fs::read(&file).unwrap();
        fs::write(&file, &bytes[..bytes.len() - 9]).unwrap();
        assert_eq!(follow.read(&file).unwrap(), Found::More(Vec::new()));
        fs::write(&file, &bytes).unwrap();
        let five = Found::More(vec![prompt("five")]);
        assert_eq!(follow.read(&file).unwrap(), five);
    }

    /// Whatever does not just follow what was read has the whole journal read, as if it were opened
    /// then: a record that leaves others out, one that names no record of the journal, a damaged
    /// line and another journal.
    #[test]
    fn a_journal_that_did_not_just_grow_is_read_as_a_whole() {
        let row = |id: &str, parent: Option<&str>| {
            let row = json!({"uuid": id, "parentUuid": parent, "type": "user",
                "message": {"role": "user", "content": id}});
            with_checksum(row.as_object().unwrap().clone())
        };
        let scratch = Scratch::new("follow-changed");
        let file = scratch.0.join("journal.jsonl");
        let two = [row("a", None), row("b", Some("a"))].join("\n") + "\n";
        let damaged = row("c", Some("b")).replace("\"c\"", "\"x\"");
        for (added, want) in [
            (row("d", Some("a")), vec!["a", "d"]),
            (row("e", Some("gone")), vec!["a", "b", "e"]),
            (damaged, vec!["a", "b"]),
        ] {
            fs::write(&file, &two).unwrap();
            let mut follow = Follow::default();
            follow.read(&file).unwrap();
            let mut open = fs::OpenOptions::new().append(true).open(&file).unwrap();
            writeln!(open, "{added}").unwrap();
            let last = *want.last().unwrap();
            let all = Found::All(want.into_iter().map(prompt).collect());
            assert_eq!(follow.read(&file).unwrap(), all, "{added}");
            writeln!(open, "{}", row("f", Some(last))).unwrap();
            let next = Found::More(vec![prompt("f")]);
            assert_eq!(follow.read(&file).unwrap(), next, "after {added}");
        }
        fs::write(&file, &two).unwrap();
        let mut follow = Follow::default();
        follow.read(&file).unwrap();
        fs::write(&file, row("z", None)).unwrap();
        let other = Found::All(vec![prompt("z")]);
        assert_eq!(follow.read(&file).unwrap(), other);
    }
}
