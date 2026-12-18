//! Shared helpers for the journal adapter's inline tests.

use std::path::Path;

use super::{Entrypoint, Projects, Writer};
use crate::adapters::output::profile::tests::Scratch;
use crate::domain::journal::Record;
use crate::domain::session::Message;

pub(super) fn mode_store(scratch: &Scratch) -> Projects {
    Projects {
        workspace: scratch.0.clone(),
        data: scratch.0.clone(),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    }
}

pub(super) fn prompt(text: &str) -> Record {
    Record::Message(Message::User(text.into()))
}

pub(super) fn records(scratch: &Scratch) -> Vec<Record> {
    let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
    Writer::open(journal, Path::new("ws"), Entrypoint::Print)
        .map(|(_, records)| records)
        .unwrap()
}

pub(super) fn writer(scratch: &Scratch) -> Writer {
    let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
    Writer::create(journal, Path::new(r"D:\w\ws"), Entrypoint::Print)
}
