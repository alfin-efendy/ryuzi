//! Opening and recording a Session (ADR 0010, part 4): the store that keeps Sessions and the
//! journal a Session's Turns are written to, both behind ports; which Session a launch opens; and
//! the order records reach the journal. A reopened Session first writes what it owes, a result for
//! an Action whose outcome is unknown and a reply for a Turn left unanswered, and does so once,
//! before the next prompt or manual summary (ADR 0010 and ADR 0026).

use std::path::PathBuf;

use super::chat::CredentialMask;
use super::tools::workflow::unfinished;
use crate::domain::action::Content;

use crate::domain::context::Attachment;
use crate::domain::journal::{self, Kept, Record, Reopened};
use crate::domain::model::ModelRef;
use crate::domain::permission::{Grant, Mode, Source};
use crate::domain::retry::Retrying;
use crate::domain::session::{Entrypoint, Message};
use crate::domain::turn::TurnError;
use crate::domain::worktree::resuming::Stay;

/// A new approval and a subsequent use of its saved rule have different journal fields.
pub enum SkillDecision {
    Config,
    Once,
    Saved,
    Rule(Source),
}

/// Additional fields on ordinary user records. Replay needs only the original message blocks.
pub enum ToolRecord<'a> {
    /// A foreground command approved at a Bash rule prompt or by --allowedTools, with that
    /// `source`, or one whose changes to files are shown: its `bashEditDiff`.
    Bash {
        source: Option<Source>,
        no_output_expected: bool,
        diff: Option<serde_json::Value>,
    },
    /// A tool server's call: its grant, its tool use result, and whether that is the blocks the
    /// Model got, which the result in the message then holds too.
    Mcp(Option<Grant>, Option<serde_json::Value>, bool),
    Task {
        task: serde_json::Value,
        result: serde_json::Value,
    },
    Loaded(&'a str, SkillDecision),
    Body(&'a str),
    Disabled(&'a str),
    Unknown,
    Denied,
    /// A call the user refused before it ran: at its question, or a Write of the batch whose
    /// first he refused.
    Rejected,
    /// A call the user stopped once it was allowed to run.
    Stopped,
    /// A refused removal of the working directory or one of its ancestors.
    DangerousRemoval,
    /// A call refused for a cause the journal records with the result.
    Refused(Refused),
    /// A TaskStop result as the journal keeps it: the stopped command's object or the error.
    Stop(serde_json::Value),
    /// What the tool reports of the call besides its result's text: the object of a background
    /// command's start, of a queued message, of a search, a page, a Cron job, a move into or out
    /// of a worktree or the answers to questions, or the text of the error that kept it from one.
    Used(serde_json::Value),
    /// The words the user added to the Yes for the call with this ID, or the images he pasted
    /// into its questions.
    Words(&'a str),
}

impl ToolRecord<'_> {
    /// What the journal of a Session gives back of this record, for the view of an agent, whose
    /// records are drawn from memory. The words of a Yes are a message of their own.
    pub fn kept(&self) -> Kept {
        let mut kept = Kept::default();
        match self {
            ToolRecord::Rejected => kept.rejected = true,
            ToolRecord::Stopped => kept.stopped = true,
            ToolRecord::Refused(Refused::HookBlocked) => kept.hook = true,
            ToolRecord::Refused(Refused::Redirection(source)) => kept.redirection = Some(*source),
            ToolRecord::Used(value) => kept.used = Some(value.clone()),
            ToolRecord::Bash {
                diff: Some(diff), ..
            } => kept.used = Some(serde_json::json!({"bashEditDiff": diff})),
            _ => {}
        }
        kept
    }
}

/// Why a call was refused, where a recording shows how the journal keeps it. Every other
/// refusal keeps its plain record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// A command that changes files in the working directories, or reaches outside them,
    /// needed approval and nobody could be asked.
    Unanswered,
    /// A hook's allow could not settle a sensitive path or a link that leaves the working
    /// directories.
    SafetyCheck,
    /// A PreToolUse hook blocked or denied the call.
    HookBlocked,
    /// A PreToolUse hook asked and nobody could be asked.
    HookAsked,
    /// A rule of this source denied a file its command redirects.
    Redirection(Source),
}

/// Metadata saved with the message, outside its Provider-facing content.
#[derive(Clone, Copy)]
pub enum MessageDetail {
    Plain,
    Reply(crate::domain::turn::ContextUsage),
    AutomaticCompaction,
    Compaction(super::chat::CompactionMetadata),
}

/// The stream record refers to the same boundary as the journal.
pub struct CompactionBoundary {
    pub metadata: super::chat::CompactionMetadata,
    pub uuid: Option<String>,
    pub logical_parent_uuid: Option<String>,
    pub preserved_uuids: Vec<String>,
    /// The summary that replaced the conversation, as the next request sends it; print mode
    /// writes it as the user record after the boundary.
    pub summary: Option<String>,
    /// The Model's message that starts what is kept after the summary, when a screen that
    /// replaces the compacted Turns keeps it ([`crate::domain::journal::shown_reply`]).
    pub reply: Option<Message>,
}

impl CompactionBoundary {
    pub fn new(
        metadata: super::chat::CompactionMetadata,
        ids: Option<(String, Option<String>)>,
    ) -> Self {
        let (uuid, logical_parent_uuid) =
            ids.map_or((None, None), |(uuid, parent)| (Some(uuid), parent));
        Self {
            metadata,
            uuid,
            logical_parent_uuid,
            preserved_uuids: Vec::new(),
            summary: None,
            reply: None,
        }
    }
}

/// A Session's journal, behind a port: only its current owner appends.
pub trait Journal: Send {
    /// Appends `record` durably, or says why it cannot: a write failed, or this process no
    /// longer owns the Session.
    fn append(&mut self, record: &Record) -> Result<(), String>;

    fn append_message(&mut self, record: &Record, _detail: MessageDetail) -> Result<(), String> {
        self.append(record)
    }

    fn append_tool(&mut self, record: &Record, _detail: ToolRecord<'_>) -> Result<(), String> {
        self.append(record)
    }

    /// Store the permission mode with the prompt, under the same checksum and parent.
    fn append_prompt(&mut self, record: &Record, _mode: Option<Mode>) -> Result<(), String> {
        self.append(record)
    }

    fn append_checkpoint(&mut self, record: &Record) -> Result<(), String> {
        self.append(record)
    }

    /// Appends the Provider error a request of the Turn is sent again after, as a row that is no
    /// record of the conversation (fixtures/print/retry-after-http-date-529-500.json).
    fn provider_error(&mut self, _retrying: &Retrying) -> Result<(), String> {
        Ok(())
    }

    /// Select the parent for the next prompt without writing (rewind-conversation-120x40.json).
    fn rewind(&mut self, _index: usize) -> Option<Reopened> {
        None
    }

    fn checkpoints(&self) -> &[usize] {
        &[]
    }

    fn file_before(
        &self,
        _index: usize,
        _path: &std::path::Path,
    ) -> Option<(PathBuf, Option<Vec<u8>>)> {
        None
    }

    /// The file at `path`, resolved as at checkpoint `index`, and what it holds now.
    fn file_now(
        &self,
        _index: usize,
        _path: &std::path::Path,
    ) -> Option<(PathBuf, Option<Vec<u8>>)> {
        None
    }

    fn restore_files(&mut self, _index: usize) -> Result<Vec<super::tools::Change>, usize> {
        Err(1)
    }

    fn changes(&self) -> Vec<crate::domain::rewind::Entry> {
        Vec::new()
    }

    /// Keep the original bytes of a successful change (rewind-backups-120x40.json).
    fn track(
        &mut self,
        _change: &super::tools::Change,
        _mask: &CredentialMask,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Records the worktree the Session is in from now on, or that it is in none, for the resume
    /// that goes back to it.
    fn worktree(&mut self, _stay: Option<&Stay>) -> Result<(), String> {
        Ok(())
    }

    /// Records which recipient was selected before writing the next prompt.
    fn bind_recipient(&mut self, _recipient: Option<&str>) {}

    /// A successful /resume makes this Session the latest on close, even
    /// when no Turn follows (resume-picker-and-continue, launches 6 and 7).
    fn mark_resumed(&mut self) {}

    /// Where the full transcript will remain after a successful append.
    fn transcript_path(&self) -> Option<PathBuf> {
        None
    }

    fn last_record_ids(&self) -> Option<(String, Option<String>)> {
        None
    }

    fn compaction_preserved_uuids(&self) -> Vec<String> {
        Vec::new()
    }

    /// The Session's folder for binary tool results, absent for transient journals.
    fn tool_results(&self) -> Option<PathBuf> {
        None
    }

    /// Whether what is appended is kept.
    fn keeps(&self) -> bool {
        true
    }

    /// Keeps a fork's copy now, before any record of its own.
    fn publish(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Keeps `tasks`, another Session's, as this one's.
    fn keep_tasks(&mut self, _tasks: &[serde_json::Value]) -> Result<(), String> {
        Ok(())
    }

    /// Leaves out of a fork's copy, not yet kept, the reply that ended in calls with no result.
    fn forget_unanswered(&mut self) {}
}

/// A Session a [`Store`] keeps: its ID, where the store keeps it, and when it was last modified,
/// in milliseconds since the Unix epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub id: String,
    pub location: PathBuf,
    pub modified_ms: u64,
    pub bytes: u64,
}

/// Why a saved Session cannot be opened for writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unopened {
    /// A live process writes it; holds that process's id.
    InUse(u32),
    Io(String),
}

/// Where a profile keeps its Sessions, for one working directory's project.
pub trait Store {
    /// The journal of a new Session `id` in the project; nothing is kept until its first record.
    fn create(&self, id: &str) -> Box<dyn Journal>;
    /// Whether the project keeps a Session `id`.
    fn holds(&self, id: &str) -> bool;
    /// The Session `id` in any project of the profile.
    fn find(&self, id: &str) -> Option<Saved>;
    /// The project's newest Session, among those the shell wrote when `shell`.
    fn latest(&self, shell: bool) -> Option<Saved>;
    /// The project's Sessions, newest first.
    fn list(&self) -> Vec<Saved>;
    /// Opens `saved` for writing, with its valid records.
    fn open(&self, saved: &Saved) -> Result<(Box<dyn Journal>, Reopened), Unopened>;
    /// The valid records of `saved`, without opening it for writing.
    fn read(&self, saved: &Saved) -> Reopened;
    /// Reads a parent and stages a new journal from the same snapshot without writing the parent.
    fn fork(&self, saved: &Saved, id: &str, persist: bool) -> Result<Opened, Refusal>;
}

/// The Session a launch opens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Reopen {
    /// A new Session.
    #[default]
    New,
    /// `--session-id <id>`: a new Session with this ID.
    Named(String),
    /// `-c`, `--continue`: the working directory's newest Session.
    Continue,
    /// `-r <value>`, `--resume <value>`: the Session the value names, by ID or by title.
    Resume(String),
    /// `--fork-session` with a source and an optional explicit destination ID.
    Fork {
        source: Box<Reopen>,
        id: Option<String>,
    },
    /// `-r`, `--resume` without a value.
    Pick,
}

impl Reopen {
    pub fn source(&self) -> &Reopen {
        match self {
            Self::Fork { source, .. } => source.source(),
            reopen => reopen,
        }
    }
}

/// An open Session: its ID, what its journal kept, and the recorder its Turns write to.
pub struct Opened {
    pub id: String,
    pub reopened: Reopened,
    pub recorder: Recorder,
}

/// Why a launch's Session cannot be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The shell's `--continue` found no shell Session in the project.
    NothingToContinue,
    /// No project holds a Session with this ID.
    NoSuchId(String),
    /// The value is not a UUID and no Session of the project has it as its title.
    NoSuchTitle(String),
    /// Several Sessions of the project have the value as their title, newest first.
    Ambiguous { value: String, matches: Vec<Saved> },
    /// `--resume` without a value, where it needs one.
    NeedsValue,
    /// `--session-id` names a Session the project already keeps.
    IdInUse(String),
    /// A fork's source is in another Workspace.
    CrossWorkspaceFork(String),
    /// Another live process writes the Session.
    Busy { id: String, pid: u32 },
    /// The Session cannot be opened.
    Unreadable { id: String, error: String },
}

/// Check explicit IDs without claiming a journal or staging a fork. Print checks them
/// before reading stdin and opening rechecks them in case the store has changed.
pub fn check_ids(store: Option<&dyn Store>, reopen: &Reopen) -> Result<(), Refusal> {
    if let Reopen::Named(id) | Reopen::Fork { id: Some(id), .. } = reopen {
        available(store, id)?;
    }
    if let Reopen::Resume(id) = reopen.source() {
        if is_uuid(id) {
            by_id(store, id)?;
        }
    }
    Ok(())
}

fn available(store: Option<&dyn Store>, id: &str) -> Result<(), Refusal> {
    if store.is_some_and(|store| store.holds(id)) {
        return Err(Refusal::IdInUse(id.to_owned()));
    }
    Ok(())
}

fn by_id(store: Option<&dyn Store>, id: &str) -> Result<Saved, Refusal> {
    store
        .and_then(|store| store.find(id))
        .ok_or_else(|| Refusal::NoSuchId(id.to_owned()))
}

/// Opens the Session `reopen` names for `entrypoint` in `store`, the profile's Sessions of the working
/// directory's project, if the profile has a location. A new Session is named by `new_id`. With
/// `persist` false nothing is written: a reopened Session is only read, and a new one is not kept
/// (fixtures/sessions/print-no-persistence.json).
pub fn open(
    store: Option<&dyn Store>,
    reopen: &Reopen,
    entrypoint: Entrypoint,
    persist: bool,
    new_id: impl FnOnce() -> String,
) -> Result<Opened, Refusal> {
    let found = match reopen.source() {
        Reopen::New => None,
        Reopen::Named(id) => {
            available(store, id)?;
            return Ok(fresh(store, id.clone(), persist));
        }
        Reopen::Continue => {
            let found = store.and_then(|store| store.latest(entrypoint == Entrypoint::Shell));
            if found.is_none() && entrypoint == Entrypoint::Shell {
                return Err(Refusal::NothingToContinue);
            }
            found
        }
        Reopen::Resume(id) if is_uuid(id) => Some(by_id(store, id)?),
        Reopen::Resume(value) => Some(titled(store, value)?),
        Reopen::Pick => return Err(Refusal::NeedsValue),
        Reopen::Fork { .. } => unreachable!("the source is not a fork"),
    };
    if let Reopen::Fork { id, .. } = reopen {
        let id = id.clone().unwrap_or_else(new_id);
        available(store, &id)?;
        return match (store, found) {
            (Some(store), Some(saved)) => store.fork(&saved, &id, persist),
            _ => Ok(fresh(store, id, persist)),
        };
    }
    let (Some(store), Some(saved)) = (store, found) else {
        return Ok(fresh(store, new_id(), persist));
    };
    if !persist {
        let mut reopened = store.read(&saved);
        owe_unfinished(&mut reopened, &saved.id);
        return Ok(Opened {
            reopened,
            id: saved.id,
            recorder: Recorder::new(Box::new(Unsaved)),
        });
    }
    open_saved(store, saved)
}

/// Open exactly the journal the caller selected, without another project lookup.
pub fn open_saved(store: &dyn Store, saved: Saved) -> Result<Opened, Refusal> {
    match store.open(&saved) {
        Ok((journal, mut reopened)) => {
            let owed = owe_unfinished(&mut reopened, &saved.id);
            let mut recorder = Recorder::reopened(journal, &reopened);
            recorder.unfinished = owed.then(|| saved.id.clone());
            Ok(Opened {
                id: saved.id,
                reopened,
                recorder,
            })
        }
        Err(Unopened::InUse(pid)) => Err(Refusal::Busy { id: saved.id, pid }),
        Err(Unopened::Io(error)) => Err(Refusal::Unreadable {
            id: saved.id,
            error,
        }),
    }
}

/// The Session `id` owes the Model the workflow runs that did not finish before its process ended
/// (F12 R66): the notice goes with its next prompt, which also writes it, so that it is told once.
/// Whether there is one.
fn owe_unfinished(reopened: &mut Reopened, id: &str) -> bool {
    let Some(notice) = unfinished::unfinished(reopened, id) else {
        return false;
    };
    reopened.history.push(notice.clone());
    reopened.repairs.push(Record::Message(notice));
    true
}

/// A new Session `id`, kept in `store` when there is one and `persist` holds.
fn fresh(store: Option<&dyn Store>, id: String, persist: bool) -> Opened {
    let journal = match store {
        Some(store) if persist => store.create(&id),
        _ => Box::new(Unsaved),
    };
    Opened {
        id,
        reopened: Reopened::default(),
        recorder: Recorder::new(journal),
    }
}

/// A picker's local name (ADR 0007) does not make the last prompt a title for lookup.
pub struct Choice {
    pub saved: Saved,
    pub name: String,
    pub branch: String,
    /// Only the current project's Sessions can be opened from this picker.
    pub other_project: Option<PathBuf>,
}

/// The Session already open in the shell is never a switch target
/// (chunk-a0n7jvjg.js, T0o and Lo). Apply this to later pages too.
pub fn picker_pages<'a>(
    pages: impl Iterator<Item = Vec<Choice>> + 'a,
    current: Option<&'a str>,
) -> impl Iterator<Item = Vec<Choice>> + 'a {
    pages.filter_map(move |mut page| {
        if let Some(id) = current {
            page.retain(|choice| !choice.saved.id.eq_ignore_ascii_case(id));
        }
        (!page.is_empty()).then_some(page)
    })
}

/// The one Session of the project whose title is `value` as a whole, ignoring case and the
/// spaces around either (fixtures/sessions/print-resume-by-title.json).
fn titled(store: Option<&dyn Store>, value: &str) -> Result<Saved, Refusal> {
    let wanted = value.trim().to_lowercase();
    let mut matches: Vec<Saved> = match store {
        Some(store) => store
            .list()
            .into_iter()
            .filter(|saved| {
                let records = store.read(saved);
                let title =
                    journal::title(&records.records).map(|title| title.trim().to_lowercase());
                title.is_some_and(|title| !title.is_empty() && title == wanted)
            })
            .collect(),
        None => Vec::new(),
    };
    match matches.len() {
        0 => Err(Refusal::NoSuchTitle(value.to_owned())),
        1 => Ok(matches.remove(0)),
        _ => Err(Refusal::Ambiguous {
            value: value.to_owned(),
            matches,
        }),
    }
}

/// Whether `value` is a UUID: 8, 4, 4, 4 and 12 hexadecimal digits joined by `-`.
pub fn is_uuid(value: &str) -> bool {
    let lengths: Vec<usize> = value.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12] && value.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
}

/// A journal that keeps nothing: a profile without a location, or a run without persistence.
pub struct Unsaved;

impl Journal for Unsaved {
    fn append(&mut self, _: &Record) -> Result<(), String> {
        Ok(())
    }

    fn keeps(&self) -> bool {
        false
    }
}

/// A Session's journal, the records a reopened Session still owes it, and whether the journal
/// keeps any record of the Session yet.
pub struct Recorder {
    mask: CredentialMask,
    journal: Box<dyn Journal>,
    owed: Vec<Record>,
    /// The Session itself, while the notice of its unfinished workflow runs is owed.
    unfinished: Option<String>,
    kept: bool,
}

impl Recorder {
    /// The journal of a new Session, which owes nothing.
    pub fn new(journal: Box<dyn Journal>) -> Recorder {
        Recorder {
            mask: CredentialMask::default(),
            journal,
            owed: Vec::new(),
            unfinished: None,
            kept: false,
        }
    }

    /// The journal of a reopened Session, which owes its repairs.
    pub fn reopened(journal: Box<dyn Journal>, reopened: &Reopened) -> Recorder {
        Recorder {
            mask: CredentialMask::default(),
            kept: journal.keeps(),
            journal,
            owed: reopened.repairs.clone(),
            unfinished: None,
        }
    }

    /// Capture the active set before a Turn hands its recorder to a worker.
    pub fn protect(&mut self, mask: &CredentialMask) {
        self.mask.clone_from(mask);
    }

    /// Titles the Session `title`, recorded with its next prompt.
    pub fn name(&mut self, title: &str) {
        self.owed.push(Record::Title(title.to_owned()));
    }

    pub fn bind_recipient(&mut self, recipient: Option<&str>) {
        self.journal.bind_recipient(recipient);
    }

    pub fn mark_resumed(&mut self) {
        self.journal.mark_resumed();
    }

    /// The worktree the Session is in from now on, or none.
    pub fn worktree(&mut self, stay: Option<&Stay>) -> Result<(), String> {
        self.journal.worktree(stay)
    }

    /// What the shell said to the person outside a Turn, for the transcript of a later resume.
    pub fn notice(&mut self, text: &str) -> Result<(), String> {
        self.append(Record::Notice(text.to_owned()))
    }

    pub fn transcript_path(&self) -> Option<PathBuf> {
        self.journal.transcript_path()
    }

    pub fn compaction_boundary(
        &self,
        metadata: super::chat::CompactionMetadata,
    ) -> CompactionBoundary {
        let mut boundary = CompactionBoundary::new(metadata, self.journal.last_record_ids());
        boundary.preserved_uuids = self.journal.compaction_preserved_uuids();
        boundary
    }

    pub fn tool_results(&self) -> Option<PathBuf> {
        self.journal.tool_results()
    }

    /// Whether the journal keeps a record of the Session.
    pub fn kept(&self) -> bool {
        self.kept
    }

    /// A fork owes the same repairs as its parent, but has not written any records yet.
    pub fn forked(journal: Box<dyn Journal>, reopened: &Reopened) -> Recorder {
        Recorder {
            mask: CredentialMask::default(),
            kept: false,
            journal,
            owed: reopened.repairs.clone(),
            unfinished: None,
        }
    }

    /// A Session handed over in a Turn answers it: its copy leaves out the reply that ended in
    /// calls with no result, and it owes none of the repairs that would close the Turn.
    pub fn resume_unanswered(&mut self) {
        self.journal.forget_unanswered();
        self.owed.clear();
        self.unfinished = None;
    }

    /// Keeps the task list a shell handed over with the Session.
    pub fn keep_tasks(&mut self, tasks: &[serde_json::Value]) -> Result<(), String> {
        self.journal.keep_tasks(tasks)
    }

    /// Keeps a fork's copy now, so that a Session handed over can be opened again before its
    /// first Turn.
    pub fn publish(&mut self) -> Result<(), String> {
        self.journal.publish()?;
        self.kept |= self.journal.keeps();
        Ok(())
    }

    /// A submitted prompt, before any request: what the Session owes, then the prompt with the
    /// Model it goes to, in its Provider-qualified form.
    #[cfg(any(test, feature = "testing"))]
    pub fn prompt(&mut self, prompt: &str, model: &ModelRef) -> Result<(), String> {
        self.prompt_message(&[], &Message::User(prompt.to_owned()), model, None)
    }
    /// A submitted prompt as [`Recorder::prompt`] writes it, with the files its mentions
    /// `attached`, if any, just before it.
    pub fn prompt_message(
        &mut self,
        attached: &[Attachment],
        prompt: &Message,
        model: &ModelRef,
        mode: Option<Mode>,
    ) -> Result<(), String> {
        self.flush_owed(true)?;
        if !attached.is_empty() {
            self.message(&Message::Attached(attached.to_vec()))?;
        }
        let mut record = Record::Prompt {
            message: prompt.clone(),
            model: model.qualified(),
        };
        protect_record(&mut record, &self.mask);
        self.journal.append_prompt(&record, mode)?;
        self.kept |= self.journal.keeps();
        Ok(())
    }

    /// A local command's transcript entry, independent of Turns and their repairs.
    pub fn command(&mut self, line: &str, result: &[String]) -> Result<(), String> {
        self.flush_summaries()?;
        self.append(Record::Command {
            line: line.to_owned(),
            result: result.to_vec(),
        })
    }

    /// A local command at a Session boundary (rewind-edges-120x40.json).
    pub fn checkpoint_command(&mut self, line: &str) -> Result<(), String> {
        let mut record = Record::Command {
            line: line.into(),
            result: Vec::new(),
        };
        protect_record(&mut record, &self.mask);
        self.journal.append_checkpoint(&record)?;
        self.kept |= self.journal.keeps();
        Ok(())
    }

    /// The prompt write flushed any debts. Move only the writer, without
    /// scheduling reopen repairs for the still-live preceding Turn.
    pub fn withdraw(&mut self, index: usize) -> bool {
        self.journal.rewind(index).is_some()
    }

    /// The notice of the workflow runs that did not finish, until a prompt told it.
    pub fn unfinished_notice(&self) -> Option<&Message> {
        unfinished::owed(&self.owed)
    }

    pub fn rewind(&mut self, index: usize) -> Option<Reopened> {
        let checkpoint = self.journal.checkpoints().get(index).copied();
        let mut restored = self.journal.rewind(index)?;
        // A second restore can cross pending prefixes before their first write.
        let pending: Vec<_> = self
            .owed
            .iter()
            .filter_map(|record| match record {
                Record::RewindSummary(prefix)
                    if prefix.cut.is_some() && prefix.cut <= checkpoint =>
                {
                    Some(prefix.clone())
                }
                _ => None,
            })
            .collect();
        if !pending.is_empty() {
            let results = std::mem::take(&mut restored.results);
            let mut carried: Vec<_> = restored
                .repairs
                .iter()
                .filter_map(|record| match record {
                    Record::RewindSummary(prefix) => Some(prefix.clone()),
                    _ => None,
                })
                .collect();
            let base = restored.records.len() - carried.len();
            restored.records.truncate(base);
            carried.extend(pending);
            restored = journal::restore_prefixes(restored.records, carried);
            restored.results = results;
        }
        if let Some(id) = &self.unfinished {
            owe_unfinished(&mut restored, id);
        }
        self.owed = std::mem::take(&mut restored.repairs);
        Some(restored)
    }

    pub fn checkpoints(&self) -> &[usize] {
        self.journal.checkpoints()
    }

    /// The file `call` names and what it held at checkpoint `index`, for
    /// [`super::tools::Change::recorded`].
    pub fn file_before(
        &self,
        index: usize,
        call: &crate::domain::action::ToolUse,
    ) -> Option<(PathBuf, Option<Vec<u8>>)> {
        (self.journal).file_before(index, std::path::Path::new(call.file_path()?))
    }

    /// The file `call` names, as from checkpoint `index`, and what it holds now.
    pub fn file_now(
        &self,
        index: usize,
        call: &crate::domain::action::ToolUse,
    ) -> Option<(PathBuf, Option<Vec<u8>>)> {
        (self.journal).file_now(index, std::path::Path::new(call.file_path()?))
    }

    pub fn restore_files(&mut self, index: usize) -> Result<Vec<super::tools::Change>, usize> {
        self.journal.restore_files(index)
    }

    pub fn changes(&self) -> Vec<crate::domain::rewind::Entry> {
        self.journal.changes()
    }

    pub fn track(&mut self, change: &super::tools::Change) -> Result<(), String> {
        self.journal.track(change, &self.mask)
    }

    /// A summary can be the first change after a restart. Close outstanding Actions
    /// on the same side of the boundary as their calls, even without a new prompt.
    pub fn message(&mut self, message: &Message) -> Result<(), String> {
        self.message_with(message, MessageDetail::Plain)
    }

    pub fn message_with(&mut self, message: &Message, detail: MessageDetail) -> Result<(), String> {
        if matches!(message, Message::Summary(_)) {
            self.flush_owed(false)?;
        }
        let mut record = Record::Message(message.clone());
        protect_record(&mut record, &self.mask);
        self.journal.append_message(&record, detail)?;
        self.kept |= self.journal.keeps();
        Ok(())
    }

    pub fn tool(&mut self, message: &Message, detail: ToolRecord<'_>) -> Result<(), String> {
        let mut record = Record::Message(message.clone());
        protect_record(&mut record, &self.mask);
        let name;
        let detail = match detail {
            ToolRecord::Task {
                mut task,
                mut result,
            } => {
                self.mask.redact_json(None, &mut task);
                self.mask.redact_json(None, &mut result);
                ToolRecord::Task { task, result }
            }
            ToolRecord::Mcp(grant, Some(mut content), blocks) => {
                self.mask.redact_json(None, &mut content);
                ToolRecord::Mcp(grant, Some(content), blocks)
            }
            ToolRecord::Stop(mut value) => {
                self.mask.redact_json(None, &mut value);
                // A stop's result is its object's JSON text, where a quoted secret is escaped
                // out of the mask's reach: it is kept as the masked object's text instead.
                if let (true, Record::Message(Message::UserBlocks(blocks))) =
                    (value.is_object(), &mut record)
                {
                    for block in blocks {
                        if let Content::ToolResult(result) = block {
                            result.content = value.to_string();
                        }
                    }
                }
                ToolRecord::Stop(value)
            }
            // Masked as a stop's object; the result text stays as it is.
            ToolRecord::Used(mut value) => {
                self.mask.redact_json(None, &mut value);
                ToolRecord::Used(value)
            }
            ToolRecord::Bash {
                source,
                no_output_expected,
                diff: Some(mut diff),
            } => {
                self.mask.redact_json(None, &mut diff);
                ToolRecord::Bash {
                    source,
                    no_output_expected,
                    diff: Some(diff),
                }
            }
            ToolRecord::Loaded(skill, decision) => {
                name = self.mask.redact(skill);
                ToolRecord::Loaded(&name, decision)
            }
            ToolRecord::Disabled(skill) => {
                name = self.mask.redact(skill);
                ToolRecord::Disabled(&name)
            }
            other => other,
        };
        self.journal.append_tool(&record, detail)?;
        self.kept |= self.journal.keeps();
        Ok(())
    }

    pub fn queued_refusal(&mut self) -> Result<(), String> {
        self.append(Record::QueuedRefusal)
    }

    pub fn rewind_summary(
        &mut self,
        boundary: &crate::domain::journal::RewindSummary,
    ) -> Result<(), String> {
        self.flush_owed(false)?;
        self.append(Record::RewindSummary(boundary.clone()))
    }

    fn flush_summaries(&mut self) -> Result<(), String> {
        while matches!(self.owed.first(), Some(Record::RewindSummary(_))) {
            let record = self.owed[0].clone();
            self.append(record)?;
            self.owed.remove(0);
        }
        Ok(())
    }

    fn flush_owed(&mut self, include_titles: bool) -> Result<(), String> {
        while let Some(record) = self.owed.first() {
            if !include_titles && matches!(record, Record::Title(_)) {
                break;
            }
            self.append(record.clone())?;
            self.owed.remove(0);
        }
        self.unfinished = None;
        Ok(())
    }

    /// The request is sent again after `retrying`'s error, recorded with the error status's
    /// message and body masked.
    pub fn provider_error(&mut self, retrying: &Retrying) -> Result<(), String> {
        let mut retrying = retrying.clone();
        if let TurnError::Answered(answer) = &mut retrying.error {
            answer.message = self.mask.redact(&answer.message);
            answer.body = self.mask.redact(&answer.body);
        }
        self.journal.provider_error(&retrying)?;
        self.kept |= self.journal.keeps();
        Ok(())
    }

    /// The Turn finished after `elapsed_ms`, at the local time `clock`.
    pub fn ended(&mut self, elapsed_ms: u64, clock: &str) -> Result<(), String> {
        self.append(Record::TurnEnded {
            elapsed_ms,
            clock: clock.to_owned(),
        })
    }

    pub fn reviewed(
        &mut self,
        message: &Message,
        review: crate::domain::journal::PlanReview,
    ) -> Result<(), String> {
        self.append(Record::PlanResult {
            message: message.clone(),
            review,
        })
    }

    pub fn exited_plan(
        &mut self,
        message: &Message,
        path: Option<String>,
        mode: crate::domain::permission::Mode,
    ) -> Result<(), String> {
        self.append(Record::PlanExit {
            message: message.clone(),
            path,
        })?;
        self.append(Record::PermissionMode {
            mode,
            origin: journal::ModeOrigin::Unmarked,
        })
    }

    pub fn append(&mut self, mut record: Record) -> Result<(), String> {
        protect_record(&mut record, &self.mask);
        self.journal.append(&record)?;
        self.kept |= self.journal.keeps();
        Ok(())
    }
}

/// Only redact the durable copy. IDs, ancestry and the live request stay intact.
/// A signed thinking block cannot be edited and replayed with its old signature.
fn protect_record(record: &mut Record, mask: &CredentialMask) {
    let redact = |s: &mut String| *s = mask.redact(s);
    let message = match record {
        Record::PermissionMode { .. } => return,
        Record::TurnError { text, kind, .. } => {
            redact(text);
            if let Some(kind) = kind {
                redact(kind);
            }
            return;
        }
        Record::PlanResult { message, review } => {
            if let Some(plan) = &mut review.plan {
                redact(plan);
            }
            if let Some(path) = &mut review.path {
                redact(path);
            }
            if let crate::domain::journal::PlanDecision::Feedback(words) = &mut review.decision {
                redact(words);
            }
            message
        }
        Record::PlanExit { message, path } => {
            if let Some(path) = path {
                redact(path);
            }
            message
        }
        Record::PlanWrite(message, _)
        | Record::PlanInterruption(message)
        | Record::Prompt { message, .. }
        | Record::InvalidResultFlags { message, .. }
        | Record::Message(message) => message,
        Record::Command { line, result } => {
            redact(line);
            result.iter_mut().for_each(redact);
            return;
        }
        Record::RewindSummary(boundary) => {
            redact(&mut boundary.context);
            return redact(&mut boundary.summary);
        }
        Record::Title(text) | Record::AiTitle(text) | Record::Notice(text) => return redact(text),
        Record::PicturesRemoved { notice, removal } => {
            redact(notice);
            return redact(&mut removal.reason);
        }
        Record::TurnEnded { .. } | Record::NoResponse | Record::QueuedRefusal => return,
    };
    match message {
        Message::User(s) | Message::Assistant(s) | Message::Summary(s) | Message::System(s) => {
            redact(s)
        }
        Message::ExpandedPrompt {
            line,
            metadata,
            body,
        } => {
            redact(line);
            redact(metadata);
            redact(body);
        }
        Message::Attached(files) => {
            for file in files {
                redact(&mut file.numbered);
                if let Some(path) = file.path.to_str() {
                    file.path = mask.redact(path).into();
                }
            }
        }
        Message::UserBlocks(blocks) | Message::AssistantBlocks(blocks) => {
            blocks.retain_mut(|block| {
                match block {
                    Content::Text(s) => redact(s),
                    Content::Thinking {
                        thinking,
                        signature,
                        ..
                    } => {
                        return mask.redact(thinking) == *thinking
                            && mask.redact(signature) == *signature
                    }
                    Content::ToolResult(result) => {
                        redact(&mut result.content);
                        for block in &mut result.blocks {
                            if let crate::domain::action::ResultBlock::Text(text) = block {
                                redact(text);
                            }
                        }
                    }
                    Content::ToolUse(call) => {
                        for (field, value) in &mut call.input {
                            mask.redact_json(Some(field), value);
                        }
                    }
                    Content::Image(_) => {}
                }
                true
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::context::Reading;
    use std::cell::RefCell;
    use std::sync::{Arc, Mutex};

    /// The texts of a tool server's result, beside its pictures, are masked block by block: the
    /// durable copy holds no connected key in `content` or in `blocks`.
    #[test]
    fn a_results_blocks_are_masked_like_its_text() {
        use crate::domain::action::{Image, ResultBlock, ToolResult};
        const KEY: &str = "sk-ant-mock-not-a-real-key";
        let mask = CredentialMask::knowing(KEY);
        let picture = Image {
            media_type: "image/png".into(),
            data: "AAA".into(),
        };
        let result = ToolResult {
            blocks: vec![
                ResultBlock::Text(format!("env: {KEY} end")),
                ResultBlock::Image(picture.clone()),
                ResultBlock::Text(format!("[Image: source: {KEY}.png]")),
            ],
            image: Some(picture.clone()),
            ..ToolResult::ran(
                "t1",
                format!("env: {KEY} end\n[Image: source: {KEY}.png]"),
                None,
            )
        };
        let mut record = Record::Message(Message::UserBlocks(vec![Content::ToolResult(result)]));
        protect_record(&mut record, &mask);
        let Record::Message(Message::UserBlocks(blocks)) = &record else {
            panic!("the results")
        };
        let Content::ToolResult(kept) = &blocks[0] else {
            panic!("a result")
        };
        assert_eq!(
            kept.content,
            "env: <token> end\n[Image: source: <token>.png]"
        );
        assert_eq!(
            kept.blocks,
            [
                ResultBlock::Text("env: <token> end".into()),
                ResultBlock::Image(picture),
                ResultBlock::Text("[Image: source: <token>.png]".into()),
            ]
        );
    }

    /// A journal in memory, shared with the test.
    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<Vec<Record>>>);

    impl Journal for Memory {
        fn append(&mut self, record: &Record) -> Result<(), String> {
            self.0.lock().unwrap().push(record.clone());
            Ok(())
        }
    }

    fn prompt(text: &str) -> Record {
        Record::Prompt {
            message: Message::User(text.into()),
            model: "anthropic::m".into(),
        }
    }

    /// The Model the tests' prompts go to.
    fn m() -> ModelRef {
        ModelRef {
            provider: "anthropic".into(),
            id: "m".into(),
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
        recorder.prompt("Second prompt.", &m()).unwrap();
        let attached = vec![Attachment {
            path: "D:\\w\\a.txt".into(),
            reading: Reading::Whole,
            numbered: "1\ta".into(),
        }];
        recorder
            .prompt_message(
                &attached,
                &Message::User("Third prompt.".into()),
                &m(),
                None,
            )
            .unwrap();
        assert_eq!(
            *memory.0.lock().unwrap(),
            [
                Record::NoResponse,
                prompt("Second prompt."),
                Record::Message(Message::Attached(attached)),
                prompt("Third prompt."),
            ]
        );
    }

    #[test]
    fn compaction_after_an_unanswered_prompt_saves_its_closing_reply_once() {
        let records = vec![prompt("Interrupted.")];
        let reopened = journal::reopen(records.clone());
        assert_eq!(reopened.repairs, [Record::NoResponse]);
        let memory = Memory(Arc::new(Mutex::new(records)));
        let mut recorder = Recorder::reopened(Box::new(memory.clone()), &reopened);
        let summary = Message::Summary("Outcome.".into());
        recorder.message(&summary).unwrap();
        recorder.command("/compact", &[]).unwrap();

        let restart = || journal::reopen(memory.0.lock().unwrap().clone());
        let mut live = reopened.history;
        journal::compact(&mut live, "Outcome.".into());
        assert_eq!(restart().history, live);
        assert!(restart().repairs.is_empty());
        recorder.prompt("Next.", &m()).unwrap();
        let answer = Message::Assistant("Answer.".into());
        recorder.message(&answer).unwrap();
        live.extend([Message::User("Next.".into()), answer]);
        let resumed = restart();
        assert_eq!(resumed.history, live);
        assert_eq!(
            resumed.records,
            [
                prompt("Interrupted."),
                Record::NoResponse,
                Record::Message(summary),
                Record::Command {
                    line: "/compact".into(),
                    result: vec![],
                },
                prompt("Next."),
                Record::Message(Message::Assistant("Answer.".into())),
            ]
        );
    }

    #[test]
    fn compaction_before_a_prompt_keeps_repaired_history_identical_after_restart() {
        let records = vec![
            prompt("First."),
            Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(
                crate::domain::action::ToolUse {
                    id: "t1".into(),
                    name: "Read".into(),
                    input: Default::default(),
                },
            )])),
        ];
        let reopened = journal::reopen(records.clone());
        assert_eq!(reopened.repairs.len(), 2);
        for new_fork in [false, true] {
            let memory = Memory(Arc::new(Mutex::new(records.clone())));
            let mut recorder = if new_fork {
                Recorder::forked(Box::new(memory.clone()), &reopened)
            } else {
                Recorder::reopened(Box::new(memory.clone()), &reopened)
            };
            recorder.name("Retitled");
            let mut live = reopened.history.clone();
            journal::compact(&mut live, "Outcome.".into());
            recorder
                .message(&Message::Summary("Outcome.".into()))
                .unwrap();
            let restart = || journal::reopen(memory.0.lock().unwrap().clone());
            assert_eq!(restart().history, live);
            assert_eq!(journal::title(&restart().records), None);
            recorder.prompt("Next.", &m()).unwrap();
            let answer = Message::Assistant("Answer.".into());
            recorder.message(&answer).unwrap();
            live.extend([Message::User("Next.".into()), answer]);
            assert_eq!(restart().history, live);
            assert_eq!(journal::title(&restart().records), Some("Retitled"));
            assert!(restart().repairs.is_empty());
        }
    }

    /// A title is recorded before the Session's next prompt, and the journal is kept from the
    /// first record on.
    #[test]
    fn a_title_is_recorded_with_the_next_prompt() {
        let memory = Memory::default();
        let mut recorder = Recorder::new(Box::new(memory.clone()));
        recorder.name("Alpha title");
        assert!(!recorder.kept());
        recorder.prompt("First prompt.", &m()).unwrap();
        assert!(recorder.kept());
        assert_eq!(
            *memory.0.lock().unwrap(),
            [Record::Title("Alpha title".into()), prompt("First prompt.")]
        );
    }

    /// A store in memory: its Sessions newest first, each with whether the shell wrote it, and
    /// the IDs it was asked to open for writing or to read.
    #[derive(Default)]
    struct Shelf {
        saved: Vec<(Saved, bool, Vec<Record>)>,
        opened: RefCell<Vec<String>>,
        read: RefCell<Vec<String>>,
    }

    impl Shelf {
        fn with(mut self, id: &str, shell: bool, records: Vec<Record>) -> Shelf {
            let saved = Saved {
                id: id.into(),
                location: PathBuf::from(id),
                modified_ms: 0,
                bytes: 0,
            };
            self.saved.push((saved, shell, records));
            self
        }

        fn records(&self, id: &str) -> Vec<Record> {
            let found = self.saved.iter().find(|(saved, _, _)| saved.id == id);
            found
                .map(|(_, _, records)| records.clone())
                .unwrap_or_default()
        }
    }

    impl Store for Shelf {
        fn create(&self, _: &str) -> Box<dyn Journal> {
            Box::new(Memory::default())
        }
        fn holds(&self, id: &str) -> bool {
            self.saved.iter().any(|(saved, _, _)| saved.id == id)
        }
        fn find(&self, id: &str) -> Option<Saved> {
            let found = self.saved.iter().find(|(saved, _, _)| saved.id == id);
            found.map(|(saved, _, _)| saved.clone())
        }
        fn latest(&self, shell: bool) -> Option<Saved> {
            let mut kept = self.saved.iter();
            let found = kept.find(|(_, by_shell, _)| !shell || *by_shell);
            found.map(|(saved, _, _)| saved.clone())
        }
        fn list(&self) -> Vec<Saved> {
            self.saved
                .iter()
                .map(|(saved, _, _)| saved.clone())
                .collect()
        }
        fn open(&self, saved: &Saved) -> Result<(Box<dyn Journal>, Reopened), Unopened> {
            self.opened.borrow_mut().push(saved.id.clone());
            Ok((
                Box::new(Memory::default()),
                journal::reopen(self.records(&saved.id)),
            ))
        }
        fn read(&self, saved: &Saved) -> Reopened {
            self.read.borrow_mut().push(saved.id.clone());
            journal::reopen(self.records(&saved.id))
        }
        fn fork(&self, _: &Saved, _: &str, _: bool) -> Result<Opened, Refusal> {
            unreachable!("these tests do not fork a Session")
        }
    }

    const A: &str = "0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
    const B: &str = "1f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
    const C: &str = "2f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";

    fn shelf() -> Shelf {
        Shelf::default()
            .with(
                C,
                false,
                vec![Record::Title("Shared".into()), prompt("Three.")],
            )
            .with(
                B,
                true,
                vec![Record::Title(" shared ".into()), prompt("Two.")],
            )
            .with(
                A,
                false,
                vec![Record::Title("Alpha".into()), prompt("One.")],
            )
    }

    fn opened(store: &Shelf, reopen: Reopen, entrypoint: Entrypoint) -> Result<String, Refusal> {
        open(Some(store), &reopen, entrypoint, true, || "new".into()).map(|opened| opened.id)
    }

    /// fixtures/sessions/resume-picker-and-continue-120x40.json printSessionsOnly,
    /// print-resume-by-title.json and print-session-id.json, through the port. Only a title
    /// lookup reads the Sessions' records.
    #[test]
    fn a_launch_opens_the_session_its_options_name() {
        let shelf = shelf();
        assert_eq!(
            opened(&shelf, Reopen::Continue, Entrypoint::Print),
            Ok(C.into())
        );
        assert_eq!(
            opened(&shelf, Reopen::Continue, Entrypoint::Shell),
            Ok(B.into())
        );
        assert_eq!(
            opened(&shelf, Reopen::Resume(A.into()), Entrypoint::Print),
            Ok(A.into())
        );
        assert!(shelf.read.borrow().is_empty(), "a record was read");
        assert_eq!(
            opened(&Shelf::default(), Reopen::Continue, Entrypoint::Shell),
            Err(Refusal::NothingToContinue)
        );
        assert_eq!(
            opened(&Shelf::default(), Reopen::Continue, Entrypoint::Print),
            Ok("new".into())
        );
        assert_eq!(
            opened(&shelf, Reopen::Resume(" ALPHA ".into()), Entrypoint::Print),
            Ok(A.into())
        );
        assert_eq!(*shelf.read.borrow(), [C, B, A]);
        assert_eq!(
            opened(&shelf, Reopen::Resume("Alp".into()), Entrypoint::Print),
            Err(Refusal::NoSuchTitle("Alp".into()))
        );
        let Err(Refusal::Ambiguous { matches, .. }) =
            opened(&shelf, Reopen::Resume("Shared".into()), Entrypoint::Print)
        else {
            panic!("not ambiguous");
        };
        let ids: Vec<&str> = matches.iter().map(|saved| saved.id.as_str()).collect();
        assert_eq!(ids, [C, B]);
        assert_eq!(
            opened(&shelf, Reopen::Pick, Entrypoint::Print),
            Err(Refusal::NeedsValue)
        );
        assert_eq!(
            opened(&shelf, Reopen::Named(A.into()), Entrypoint::Print),
            Err(Refusal::IdInUse(A.into()))
        );
        let unknown = "9f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
        assert_eq!(
            opened(&shelf, Reopen::Named(unknown.into()), Entrypoint::Print),
            Ok(unknown.into())
        );
        assert_eq!(
            opened(&shelf, Reopen::Resume(unknown.into()), Entrypoint::Print),
            Err(Refusal::NoSuchId(unknown.into()))
        );
    }

    /// Without persistence a reopened Session is read and not opened for writing, and keeps
    /// nothing; its route is the last prompt's Model.
    #[test]
    fn without_persistence_a_session_is_only_read() {
        let shelf = shelf();
        let mut opened = open(
            Some(&shelf),
            &Reopen::Continue,
            Entrypoint::Print,
            false,
            || "new".into(),
        )
        .unwrap();
        assert_eq!(opened.id, C);
        assert!(shelf.opened.borrow().is_empty());
        assert_eq!(opened.reopened.route.as_deref(), Some("anthropic::m"));
        opened.recorder.prompt("Four.", &m()).unwrap();
        assert!(!opened.recorder.kept());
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
