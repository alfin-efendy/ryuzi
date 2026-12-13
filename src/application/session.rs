//! Recording a Session's Turns in its journal (ADR 0010, part 4): the port a journal adapter
//! implements, and the order records reach it. A reopened Session first writes what it owes, a
//! result for an Action whose outcome is unknown and a reply for a Turn left unanswered, and does
//! so once, right before its next prompt (fixtures/sessions/print-killed-action.json, step 2).

use crate::domain::context::Attachment;
use crate::domain::journal::{Record, Reopened};
use crate::domain::session::Message;

/// A Session's journal, behind a port: only its current owner appends.
pub trait Journal: Send {
    /// Appends `record` durably, or says why it cannot: a write failed, or this process no
    /// longer owns the Session.
    fn append(&mut self, record: &Record) -> Result<(), String>;
}

/// A Session's journal and the records a reopened Session still owes it.
pub struct Recorder {
    journal: Box<dyn Journal>,
    owed: Vec<Record>,
}

impl Recorder {
    /// The journal of a new Session, which owes nothing.
    pub fn new(journal: Box<dyn Journal>) -> Recorder {
        Recorder {
            journal,
            owed: Vec::new(),
        }
    }

    /// The journal of a reopened Session, which owes its repairs.
    pub fn reopened(journal: Box<dyn Journal>, reopened: &Reopened) -> Recorder {
        Recorder {
            journal,
            owed: reopened.repairs.clone(),
        }
    }

    /// A submitted prompt, before any request: what the Session owes, the files its mentions
    /// `attached`, if any, then the prompt.
    pub fn prompt(&mut self, attached: &[Attachment], prompt: &str) -> Result<(), String> {
        for record in std::mem::take(&mut self.owed) {
            self.journal.append(&record)?;
        }
        if !attached.is_empty() {
            self.message(&Message::Attached(attached.to_vec()))?;
        }
        self.message(&Message::User(prompt.to_owned()))
    }

    /// A message the running Turn added.
    pub fn message(&mut self, message: &Message) -> Result<(), String> {
        self.journal.append(&Record::Message(message.clone()))
    }

    /// The Turn finished after `elapsed_ms`, at the local time `clock`.
    pub fn ended(&mut self, elapsed_ms: u64, clock: &str) -> Result<(), String> {
        self.journal.append(&Record::TurnEnded {
            elapsed_ms,
            clock: clock.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::context::Reading;
    use crate::domain::journal;
    use std::sync::{Arc, Mutex};

    /// A journal in memory, shared with the test.
    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<Vec<Record>>>);

    impl Journal for Memory {
        fn append(&mut self, record: &Record) -> Result<(), String> {
            self.0.lock().unwrap().push(record.clone());
            Ok(())
        }
    }

    /// The repairs are written right before the first prompt and only once.
    #[test]
    fn a_reopened_session_writes_what_it_owes_before_its_next_prompt_once() {
        let kept = vec![Record::Message(Message::User("First prompt.".into()))];
        let reopened = journal::reopen(kept);
        let memory = Memory::default();
        let mut recorder = Recorder::reopened(Box::new(memory.clone()), &reopened);
        assert!(
            memory.0.lock().unwrap().is_empty(),
            "nothing before a prompt"
        );
        recorder.prompt(&[], "Second prompt.").unwrap();
        let attached = vec![Attachment {
            path: "D:\\w\\a.txt".into(),
            reading: Reading::Whole,
            numbered: "1\ta".into(),
        }];
        recorder.prompt(&attached, "Third prompt.").unwrap();
        assert_eq!(
            *memory.0.lock().unwrap(),
            [
                Record::NoResponse,
                Record::Message(Message::User("Second prompt.".into())),
                Record::Message(Message::Attached(attached)),
                Record::Message(Message::User("Third prompt.".into())),
            ]
        );
    }
}
