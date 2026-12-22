//! `resumeFromRunId` (F12 R66; ticket 54): an earlier run of this Session runs again under its
//! ID, and its agent() calls take the results its journal saved, up to the first call that has
//! none to give (chunk-8d7sd4x9.js `validateInput` and `X`, chunk-gwsjqgy4.js `Qe`,
//! chunk-dy1shxyf.js `yKs`, `$s` and the use `agent()` makes of them;
//! fixtures/background/workflow-resume-print.json). A run may be resumed once it has ended and
//! exited, while the Session still keeps its journal: the journal alone says that the run is
//! this Session's, so a Session reopened later resumes it too.
//!
//! The line a run logs about what it was given is the comparator's, as a person reads it; the
//! refusals and what a notification says are Ryuzi's own words (ADR 0025 as amended by ADR
//! 0079).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::{Actions, Effects};
use crate::application::workflow::journal::{self, Replay};

/// The journal of the run `run` of the Session whose folder is `session`.
pub(super) fn journal_file(session: &Path, run: &str) -> PathBuf {
    let workflows = session.join("subagents").join("workflows");
    workflows.join(run).join("journal.jsonl")
}

/// The refusal of a run that still runs, under the Task `task`.
pub(super) fn running(run: &str, task: &str) -> String {
    format!(
        "Workflow run {run} has not ended: task {task} is still running it. Stop it with TaskStop \
         with task_id \"{task}\" before you resume it."
    )
}

/// The refusal of a run that no longer runs but has not exited: an agent of the Task `task` is
/// still ending.
pub(super) fn exiting(run: &str, task: &str) -> String {
    format!(
        "Workflow run {run} has not exited: task {task} is ending, and its agents have not all \
         stopped. A resume now would run two copies of its agents on one journal: wait until it \
         has exited, then resume it."
    )
}

/// The refusal of a run of which the Session, whose folder is `session`, keeps no journal.
fn missing(run: &str, session: Option<&Path>) -> String {
    let mut text = format!(
        "No journal of workflow run {run} is in this session, so there is nothing to resume: only \
         a run of this session can be resumed. Call Workflow without resumeFromRunId to run it \
         from the start"
    );
    if let Some(session) = session {
        let agents = journal_file(session, run).with_file_name("");
        text.push_str(&format!(
            ", or read the agent-<id>.jsonl files in {} and write a script that goes on from them",
            agents.display()
        ));
    }
    text.push('.');
    text
}

impl<E: Effects> Actions<E> {
    /// The journal the run `run` resumes from, or why it cannot be resumed now.
    pub(in crate::application::tools) fn resumable(&self, run: &str) -> Result<String, String> {
        if let Some(busy) = self.workflows.busy(run) {
            return Err(busy);
        }
        let session = self.session_folder();
        let (Some(keeping), Some(folder)) = (&self.workflow_records, &session) else {
            return Err(missing(run, session.as_deref()));
        };
        match keeping.records.read(&journal_file(folder, run)) {
            Ok(Some(journal)) => Ok(journal),
            Ok(None) => Err(missing(run, session.as_deref())),
            Err(why) => Err(format!(
                "The journal of workflow run {run} could not be read, so it was not resumed: {why}"
            )),
        }
    }
}

/// The first call of a resumed run that ended the reuse.
#[derive(Debug, Clone, Copy)]
struct Miss {
    /// The call's number in the run, from 1.
    call: usize,
    /// The earlier run journaled it as failed.
    failed: bool,
}

/// What a resumed run takes from the journal it resumes from, and what it was given so far.
#[derive(Debug)]
pub struct Resumed {
    replay: Replay,
    given: usize,
    miss: Option<Miss>,
    /// Where the chain of replay keys goes on from after a call, by the call's key, when the
    /// call's result is another than the key's first ([`journal::replaced`]).
    moved: HashMap<String, String>,
}

impl Resumed {
    /// A resume from the journal's text.
    pub fn new(journal: &str) -> Resumed {
        Resumed {
            replay: Replay::read(journal),
            given: 0,
            miss: None,
            moved: HashMap::new(),
        }
    }

    /// The saved result of the call numbered `call` with the replay key `key`, and the agent that
    /// gave it, or none when the call runs anew; and the line the run logs when this call is the
    /// first that ends the reuse.
    pub(super) fn take(
        &mut self,
        key: &str,
        call: usize,
    ) -> (Option<(Value, String)>, Option<String>) {
        let ended = self.replay.ended();
        if let Some(result) = self.replay.hit(key).cloned() {
            self.given += 1;
            let agent = self.replay.agent(key).to_owned();
            if self.replay.replaced(key) {
                let next = journal::replaced(key, &agent);
                self.moved.insert(key.to_owned(), next);
            }
            return (Some((result, agent)), None);
        }
        if ended || !self.replay.ended() {
            return (None, None);
        }
        let failed = self.replay.failed(key);
        self.miss = Some(Miss { call, failed });
        (None, self.line())
    }

    /// The call with `key` ran anew and the agent `agent` gave its result: when the journal
    /// already knew the key, the calls after it are keyed apart from those of its earlier result.
    pub(super) fn ran(&mut self, key: &str, agent: &str) {
        if self.replay.knows(key) {
            let next = journal::replaced(key, agent);
            self.moved.insert(key.to_owned(), next);
        }
    }

    /// Where a chain that ends in `key` goes on from, when that is not `key` itself.
    pub(super) fn moved(&self, key: &str) -> Option<String> {
        self.moved.get(key).cloned()
    }

    /// The comparator's line about the results given (`$s`); none for a journal that saved none.
    fn line(&self) -> Option<String> {
        let (given, saved) = (self.given, self.replay.saved());
        if saved == 0 {
            return None;
        }
        let results = if saved == 1 { "result" } else { "results" };
        let start = match (given, self.miss) {
            (0, Some(_)) => "Resume matched nothing:",
            _ => "Resume:",
        };
        let mut line = format!(
            "{start} {given} of the journal's {saved} saved {results} served from cache."
        );
        if let Some(miss) = self.miss {
            let why = match miss.failed {
                true => {
                    "left no saved result in the earlier run (it failed, was skipped or refused, \
                     or its result could not be saved)"
                }
                false => {
                    "has no saved result (it or a call before it changed through a script edit, a \
                     reorder or different args, an earlier resume re-ran it without finishing, or \
                     the earlier run never started it)"
                }
            };
            line.push_str(&format!(
                " Call {} and every call after it run fresh, not from cache: it {why}.",
                miss.call
            ));
        }
        Some(line)
    }

    /// What the run's notification says of the results given, in Ryuzi's words.
    pub(super) fn told(&self) -> Option<String> {
        let (given, saved) = (self.given, self.replay.saved());
        if saved == 0 {
            return None;
        }
        let results = if saved == 1 { "result" } else { "results" };
        let mut told = format!(
            "Resumed run: its calls were given {given} of the {saved} saved {results} of its \
             journal."
        );
        if let Some(miss) = self.miss {
            let why = match miss.failed {
                true => "as it failed, was skipped or refused, or its result could not be saved",
                false => {
                    "as it or a call before it changed with an edit of the script, a new order or \
                     other args, an earlier resume ran it again without finishing it, or the \
                     earlier run never started it"
                }
            };
            told.push_str(&format!(
                " Call {} and every call after it ran anew: the journal had no saved result of \
                 it, {why}.",
                miss.call
            ));
        }
        Some(told)
    }
}
