//! The Session journal on disk (ADR 0010, part 4) in Ryuzi's profile (ADR 0004):
//! `{data}/projects/{projectKey}/{sessionId}.jsonl`, the layout the comparator keeps in its own
//! profile (fixtures/sessions/print-create.json), with Ryuzi's own records. Each line is one
//! compact JSON object ended by LF, UTF-8 without BOM, whose last member is the CRC-32 of the
//! record without it, and is flushed to disk before the Turn goes on. A line that fails its
//! checksum or does not parse is skipped, so a torn tail keeps the valid prefix; it is left as it
//! is, and the next record starts on a line of its own (fixtures/sessions/print-torn-record.json).
//!
//! One writer at a time owns a journal. Its lock file `{sessionId}.lock`, created atomically
//! beside the journal, names the owner's process id, that process's start time and a random
//! nonce. A writer takes the lock over only once its owner is verified dead, and checks before
//! each append that the lock still holds its own nonce, so a writer whose ownership passed to
//! another cannot append.

mod backups;
mod decode;
mod encode;
mod follow;
mod implementation;
mod owner_lock;
mod projects;
mod record;
mod stays;
mod writer;

#[cfg(test)]
mod tests;

pub use follow::{Follow, Found};
pub use owner_lock::{held, Held, OpenError};
pub use projects::{
    find, latest, list, path, project_key, results_of, session_of, tool_results, Entrypoint,
    Projects,
};
pub use writer::{environment_recipient, matches_recipient, Writer};

use super::process;
use crate::application::chat::CredentialMask;
