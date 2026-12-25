//! The worktree a reopened Session goes back to, and what the end of the shell leaves of it (F12
//! R56 and R58; fixtures/background/worktree-resume-120x40.json).

use std::path::Path;

use super::{tools, Conversation, Entry};
use crate::adapters::output::git::worktree::resuming as git;
use crate::application::session::Opened;
use crate::domain::worktree::{self, resuming::Start};

impl Conversation {
    /// Puts the Session `opened` in the worktree it was in when it ended, looked at from the
    /// folder `launch`. The notice says why it does not go there, and its journal keeps that for
    /// the next resume: what cannot be written there is seen at the next Turn.
    pub(in super::super) fn back_to_worktree(
        &mut self,
        opened: &mut Opened,
        launch: &Path,
    ) -> Option<Entry> {
        let out = match git::start(opened.reopened.worktree.take()?, launch) {
            Start::In(session) => {
                if let Some((actions, _)) = &self.actions {
                    let mut actions = actions.lock().unwrap_or_else(|e| e.into_inner());
                    actions.resume_in_worktree(session);
                }
                self.name_the_folder();
                return None;
            }
            Start::Out(out) => out,
        };
        if out.clears() {
            let _ = opened.recorder.worktree(None);
        }
        let _ = opened.recorder.notice(&out.in_shell());
        Some(Entry::Notice(out.in_shell()))
    }

    /// The name of the last worktree that was the Session's own, while its folder is there and
    /// `-w` takes the name.
    pub(in super::super) fn own_worktree(&self) -> Option<String> {
        let path = tools::judged(&self.judgement).own_worktree.clone()?;
        let name = worktree::name(&path).filter(|_| !self.hosted && path.is_dir())?;
        (!name.starts_with('-') && worktree::refusal(&name).is_none()).then_some(name)
    }

    /// The Session is in no worktree when it is resumed next.
    pub(in super::super) fn end_stay(&self) {
        if let Some(journal) = &self.journal {
            let mut journal = journal.lock().unwrap_or_else(|e| e.into_inner());
            let _ = journal.worktree(None);
        }
    }
}
