//! A workflow run's records on disk (F12 R66; ticket 47): the Session's folder in Ryuzi's
//! profile, and each agent's conversation in a journal of its own, as a Session's is written.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::adapters::output::journal::{Entrypoint, Writer};
use crate::adapters::output::process;
use crate::application::session::Journal;
use crate::application::tools::workflow::records::Records;
use crate::application::tools::workflow::resume::journal_file;

/// Writes a run's records into the folders their paths name.
pub struct Disk;

impl Records for Disk {
    fn append(&self, path: &Path, line: &str) -> Result<(), String> {
        folder(path)?;
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(path)
            .map_err(|error| error.to_string())?;
        // A process that ended while it wrote left a line without its end: the next one must
        // not join it (chunk-dy1shxyf.js `isTailTorn`).
        let torn = torn(&mut file).map_err(|error| error.to_string())?;
        let closing = if torn { RESUMED } else { "" };
        file.write_all(format!("{closing}{line}\n").as_bytes())
            .map_err(|error| error.to_string())
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        folder(path)?;
        fs::write(path, text).map_err(|error| error.to_string())
    }

    fn read(&self, path: &Path) -> Result<Option<String>, String> {
        match fs::read(path) {
            // A line torn inside a character leaves the others readable.
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn conversation(&self, path: PathBuf, cwd: &Path) -> Box<dyn Journal> {
        Box::new(Writer::create(path, cwd, Entrypoint::Print))
    }

    fn time(&self, ms: u64) -> String {
        process::iso_time(ms)
    }
}

/// Copies the journal of the run `run` from the folder of one Session to that of another, which
/// can resume the run then.
pub fn copy_journal(from: &Path, to: &Path, run: &str) -> io::Result<()> {
    let (from, to) = (journal_file(from, run), journal_file(to, run));
    fs::create_dir_all(to.with_file_name(""))?;
    fs::copy(from, to).map(|_| ())
}

/// What closes off a torn line, before the next one.
const RESUMED: &str = "\n{\"type\":\"resumed\"}\n";

/// Whether the last line of `file` has no end.
fn torn(file: &mut fs::File) -> io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(false);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0];
    file.read_exact(&mut last)?;
    Ok(last != *b"\n")
}

/// Makes the folder of the file at `path`.
fn folder(path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or("the file has no folder")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    /// A journal torn by a process that ended while it wrote is closed off with the `resumed`
    /// line before the next entry, which a resumed run can then read (chunk-dy1shxyf.js,
    /// `isTailTorn`; read from source, not measured).
    #[test]
    fn a_torn_file_is_closed_off_before_the_next_line() {
        let scratch = Scratch::new("torn-journal");
        let journal = scratch.0.join("run").join("journal.jsonl");
        Disk.append(&journal, "first").unwrap();
        Disk.append(&journal, "second").unwrap();
        assert_eq!(Disk.read(&journal).unwrap().unwrap(), "first\nsecond\n");
        fs::write(&journal, "first\n{\"type\":\"resu").unwrap();
        Disk.append(&journal, "third").unwrap();
        Disk.append(&journal, "fourth").unwrap();
        assert_eq!(
            Disk.read(&journal).unwrap().unwrap(),
            "first\n{\"type\":\"resu\n{\"type\":\"resumed\"}\nthird\nfourth\n"
        );
        assert_eq!(Disk.read(&scratch.0.join("none")), Ok(None));
    }
}
