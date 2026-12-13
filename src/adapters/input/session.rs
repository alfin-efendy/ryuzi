//! Opening the Session a launch names, in Ryuzi's journal (ADR 0010, part 4): a new one, the
//! working directory's newest (`-c`, `--continue`), or the one a `--resume` ID names in any
//! project, with the lines that refuse it (fixtures/sessions/print-continue.json,
//! print-resume.json, resume-picker-and-continue-120x40.json). A journal another live process
//! writes is not opened (ADR 0010; a deliberate difference from
//! fixtures/sessions/print-concurrent-writers.json).

use std::path::{Path, PathBuf};

use super::cli::Reopen;
use crate::adapters::output::journal::{self, Entrypoint, OpenError, Writer};
use crate::adapters::output::{history, profile};
use crate::application::session::{Journal, Recorder};
use crate::domain::journal::{self as records, Record, Reopened};

/// An open Session: its ID, what its journal kept, and the recorder its Turns write to.
pub struct Opened {
    pub id: String,
    pub reopened: Reopened,
    pub recorder: Recorder,
    pub tool_results: Option<PathBuf>,
}

/// Who opens the Session, which decides what `--continue` finds and what happens when it finds
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opener<'a> {
    /// Print mode: `-c` takes the project's newest Session of either kind, or starts a new one.
    Print {
        provider: &'a str,
        recipient: Option<&'a str>,
    },
    /// The shell: `--continue` takes the project's newest shell Session, or is refused.
    Shell,
}

/// Opens the Session `reopen` names for `opener` in `cwd`, or the line that refuses it.
pub fn open(reopen: &Reopen, opener: Opener, cwd: &Path) -> Result<Opened, String> {
    open_in(profile::data_dir(), reopen, opener, cwd)
}

/// As [`open`], with the profile's data directory `data`, if it has one.
fn open_in(
    data: Option<PathBuf>,
    reopen: &Reopen,
    opener: Opener,
    cwd: &Path,
) -> Result<Opened, String> {
    let (entrypoint, recipient) = match opener {
        Opener::Print { recipient, .. } => (Entrypoint::Print, recipient),
        Opener::Shell => (Entrypoint::Shell, None),
    };
    let found = match reopen {
        Reopen::New => None,
        Reopen::Continue => {
            let only = (opener == Opener::Shell).then_some(Entrypoint::Shell);
            let found = data
                .as_deref()
                .and_then(|data| journal::latest(data, cwd, only));
            if found.is_none() && opener == Opener::Shell {
                return Err("No conversation found to continue".to_owned());
            }
            found
        }
        Reopen::Resume(value) if !is_uuid(value) => return Err(not_a_session(value)),
        Reopen::Resume(id) => match data.as_deref().and_then(|data| journal::find(data, id)) {
            Some(found) => Some(found),
            None => return Err(format!("No conversation found with session ID: {id}")),
        },
    };
    let Some(found) = found else {
        let id = history::new_session_id();
        let path = data.as_deref().map(|data| journal::path(data, cwd, &id));
        let tool_results = path.as_deref().map(tool_results);
        let journal: Box<dyn Journal> = match path {
            Some(path) => {
                let mut writer = Writer::create(path, cwd, entrypoint);
                writer.recipient = recipient.map(str::to_owned);
                Box::new(writer)
            }
            None => Box::new(Unsaved),
        };
        return Ok(Opened {
            id,
            reopened: Reopened::default(),
            recorder: Recorder::new(journal),
            tool_results,
        });
    };
    reopen_journal(found, cwd, entrypoint, opener)
}

fn tool_results(journal: &Path) -> PathBuf {
    journal.with_extension("").join("tool-results")
}

/// Opens the journal at `found` for writing and reads it back.
fn reopen_journal(
    found: PathBuf,
    cwd: &Path,
    entrypoint: Entrypoint,
    opener: Opener,
) -> Result<Opened, String> {
    let id = journal::session_of(&found);
    let tool_results = Some(tool_results(&found));
    match Writer::open(found, cwd, entrypoint) {
        Ok((mut writer, kept)) => {
            let reopened = records::reopen(kept);
            let previous = writer.recipient.take();
            if let Opener::Print {
                provider,
                recipient,
            } = opener
            {
                if !reopened.history.is_empty()
                    && (recipient.is_none() || previous.as_deref() != recipient)
                {
                    return Err(format!("Error: Sending this conversation to {provider} requires confirmation. Start a new Session. Nothing was sent."));
                }
                writer.recipient = recipient.map(str::to_owned);
            }
            let recorder = Recorder::reopened(Box::new(writer), &reopened);
            Ok(Opened {
                id,
                reopened,
                recorder,
                tool_results,
            })
        }
        Err(OpenError::InUse(pid)) => Err(format!(
            "Error: Session {id} is open in another Ryuzi process ({pid}). Wait for it to finish, \
             or continue in that process."
        )),
        Err(OpenError::Io(error)) => Err(format!("Error: Session {id} cannot be opened: {error}")),
    }
}

/// Whether `value` is a UUID: 8, 4, 4, 4 and 12 hexadecimal digits joined by `-`.
pub fn is_uuid(value: &str) -> bool {
    let lengths: Vec<usize> = value.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12] && value.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
}

/// The refusal of a print `--resume` value that is neither a UUID nor a session title, with
/// Ryuzi's command name (ADR 0001). No Session has a title until P14 names them.
fn not_a_session(value: &str) -> String {
    format!(
        "Error: --resume requires a valid session ID or session title when used with --print. \
         Usage: ryuzi -p --resume <session-id|title>. Provided value \"{value}\" is not a UUID \
         and does not match any session title."
    )
}

/// A journal for a profile with no location: nothing is kept.
struct Unsaved;

impl Journal for Unsaved {
    fn append(&mut self, _: &Record) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::domain::session::Message;

    /// fixtures/sessions/resume-picker-and-continue-120x40.json, launch 8 and printSessionsOnly:
    /// the shell's `--continue` takes only the shell's Sessions and is refused without one, where
    /// print mode's `-c` continues a print Session; an unknown ID and a value that is not a UUID
    /// are refused (print-resume.json).
    #[test]
    fn continue_without_an_interactive_session_refuses() {
        let scratch = Scratch::new("session-open");
        let data = Some(scratch.0.clone());
        let ws = Path::new(r"D:\w\ws-a");
        let print = "0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
        let mut writer =
            Writer::create(journal::path(&scratch.0, ws, print), ws, Entrypoint::Print);
        writer.recipient = Some("test".into());
        writer
            .append(&Record::Message(Message::User("Alpha topic.".into())))
            .unwrap();
        drop(writer);
        let refusal = |reopen: &Reopen, opener| open_in(data.clone(), reopen, opener, ws).err();
        assert_eq!(
            refusal(&Reopen::Continue, Opener::Shell).as_deref(),
            Some("No conversation found to continue")
        );
        let print_opener = Opener::Print {
            provider: "anthropic",
            recipient: Some("test"),
        };
        let continued = open_in(data.clone(), &Reopen::Continue, print_opener, ws).unwrap();
        assert_eq!(continued.id, print);
        assert_eq!(continued.reopened.repairs, [Record::NoResponse]);
        drop(continued);
        let unknown = "1f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
        assert_eq!(
            refusal(&Reopen::Resume(unknown.into()), Opener::Shell),
            Some(format!("No conversation found with session ID: {unknown}"))
        );
        assert_eq!(
            refusal(&Reopen::Resume("Alpha topic.".into()), print_opener),
            Some(not_a_session("Alpha topic."))
        );
        let fresh = open_in(
            data.clone(),
            &Reopen::Continue,
            print_opener,
            Path::new("D:/w/ws-b"),
        )
        .unwrap();
        assert!(is_uuid(&fresh.id) && fresh.id != print);
        assert!(fresh.reopened.records.is_empty());
    }

    #[test]
    fn a_uuid_is_five_groups_of_hexadecimal_digits() {
        assert!(is_uuid("0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b"));
        assert!(is_uuid("0F6E1B52-6D3A-4C1E-9B7A-2D4C8E6F1A3B"));
        assert!(!is_uuid("not-a-session"));
        assert!(!is_uuid("0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3"));
        assert!(!is_uuid("0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3g"));
        assert!(!is_uuid("0f6e1b526d3a4c1e9b7a2d4c8e6f1a3b"));
    }
}
