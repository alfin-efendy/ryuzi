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

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::{json, Map, Value};

mod backups;

use super::{files, history, process};
use crate::application::chat::CredentialMask;
use crate::application::session::{
    Choice, Journal, Opened, Recorder, Refusal, Refused, Saved, SkillDecision, Store, ToolRecord,
    Unopened, Unsaved,
};
use crate::application::tools::Change;
use crate::domain::action::{Content, Image, Outcome, ToolResult, ToolUse};
use crate::domain::context::{Attachment, Count, Reading};
use crate::domain::journal::{
    self, ModeOrigin, PlanDecision, PlanReview, Record, Reopened, SavedMode, NO_RESPONSE,
};
use crate::domain::permission::{Mode, Source};
use crate::domain::session::Message;

/// The Model a reply the reopened Session wrote itself names, as the comparator's synthetic reply
/// does.
const SYNTHETIC: &str = "<synthetic>";
/// What a writer that no longer holds the lock is told.
const NOT_OWNER: &str = "this process no longer owns the Session";
/// The longest a project key keeps of its path before the hash is added.
const KEY_LIMIT: usize = 200;
/// How long a lock file may stay without a readable owner while its writer fills it in.
const LOCK_FILLING: Duration = Duration::from_secs(2);

/// Who writes a Session: print mode or the shell, which the comparator records as the
/// entrypoints `sdk-cli` and `cli`. Interactive `--continue` opens only the shell's Sessions
/// (fixtures/sessions/resume-picker-and-continue-120x40.json, printSessionsOnly).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entrypoint {
    Print,
    Shell,
}

impl Entrypoint {
    pub fn name(self) -> &'static str {
        match self {
            Entrypoint::Print => "sdk-cli",
            Entrypoint::Shell => "cli",
        }
    }
}

/// Why a journal cannot be opened for writing.
#[derive(Debug)]
pub enum OpenError {
    /// A live process owns it; holds that process's id.
    InUse(u32),
    Io(io::Error),
}

/// A folder's key among the profile's projects: its absolute path with every character outside
/// A-Z, a-z and 0-9 replaced by `-` (fixtures/sessions/print-create.json). A key longer than 200
/// characters keeps its first 200, then `-` and a base-36 hash of the whole path, so that it fits
/// a Windows path; the comparator's hash is its own (static reading, not measured).
pub fn project_key(workspace: &Path) -> String {
    let path = workspace.to_string_lossy();
    let key: String = path
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    if key.len() <= KEY_LIMIT {
        return key;
    }
    // FNV-1a over the path's bytes.
    let hash = path.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{}-{}", &key[..KEY_LIMIT], base36(hash))
}

fn base36(mut value: u64) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit((value % 36) as u32, 36).unwrap_or('0'));
        value /= 36;
        if value == 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

/// The journal of Session `session` made in `workspace`, in the profile at `data`.
pub fn path(data: &Path, workspace: &Path, session: &str) -> PathBuf {
    data.join("projects")
        .join(project_key(workspace))
        .join(format!("{session}.jsonl"))
}

/// The folder a command's long output is saved in for Session `session` of the workspace
/// `workspace` (fixtures/authorization/bash-failures-print.json:
/// `projects/{projectKey}/{sessionId}/tool-results/`).
pub fn tool_results(data: &Path, workspace: &Path, session: &str) -> PathBuf {
    data.join("projects")
        .join(project_key(workspace))
        .join(session)
        .join("tool-results")
}

/// The journal of Session `session` in any project of the profile at `data`.
pub fn find(data: &Path, session: &str) -> Option<PathBuf> {
    let name = format!("{session}.jsonl");
    fs::read_dir(data.join("projects"))
        .ok()?
        .flatten()
        .map(|project| project.path().join(&name))
        .find(|journal| journal.is_file())
}

/// The journals of `workspace`'s project, modified last first.
pub fn list(data: &Path, workspace: &Path) -> Vec<Saved> {
    let project = data.join("projects").join(project_key(workspace));
    list_project(&project)
}

fn list_project(project: &Path) -> Vec<Saved> {
    let Ok(entries) = fs::read_dir(project) else {
        return Vec::new();
    };
    let mut listed: Vec<Saved> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .filter(|journal| journal.extension().is_some_and(|ext| ext == "jsonl"))
        .filter_map(|journal| saved(&journal))
        .collect();
    listed.sort_by_key(|saved| std::cmp::Reverse(saved.modified_ms));
    listed
}

/// The journal of `workspace`'s project modified last, among the Sessions `only` wrote when it is
/// given; only then is a journal read, up to its first valid record.
pub fn latest(data: &Path, workspace: &Path, only: Option<Entrypoint>) -> Option<Saved> {
    list(data, workspace)
        .into_iter()
        .find(|saved| only.is_none_or(|only| entrypoint(&saved.location) == Some(only)))
}

/// What the store says of the journal at `journal`, from its metadata alone; `None` when it is no
/// file.
fn saved(journal: &Path) -> Option<Saved> {
    let meta = fs::metadata(journal).ok().filter(|meta| meta.is_file())?;
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        });
    Some(Saved {
        id: session_of(journal),
        location: journal.to_owned(),
        modified_ms,
        bytes: meta.len(),
    })
}

/// The Sessions of one working directory's project in the profile at `data`, which new and
/// reopened Sessions write to as `entrypoint`.
pub struct Projects {
    pub data: PathBuf,
    pub workspace: PathBuf,
    pub entrypoint: Entrypoint,
    pub recipient: Option<String>,
}

impl Projects {
    /// Keep the journal's recipient binding. Editing the picker label does
    /// not transfer this conversation to the account viewing the list.
    pub fn rename(&self, saved: &Saved, name: &str) -> Result<(), String> {
        let (mut writer, _) = Writer::open(
            saved.location.clone(),
            &self.workspace,
            self.entrypoint,
        )
        .map_err(|error| match error {
            OpenError::InUse(pid) => format!("Session is open in another Ryuzi process ({pid})."),
            OpenError::Io(error) => error.to_string(),
        })?;
        writer.append(&Record::Title(name.to_owned()))
    }

    /// Read the selected path without taking a writer lock. A failed read
    /// must not look like a successfully opened empty Session.
    pub fn preview(&self, saved: &Saved) -> io::Result<Reopened> {
        let bytes = fs::read(&saved.location)?;
        let decoded = decode_through(&bytes, None, |_, _| {}, preview_record, None);
        Ok(journal::reopen(decoded.records))
    }

    /// Gdo and C0n (chunk-apeq4vjx.js) count visible Sessions, not files visited.
    pub fn picker_pages(&self) -> impl Iterator<Item = Vec<Choice>> + '_ {
        let mut choices = self
            .list()
            .into_iter()
            .filter_map(|saved| picker_choice(saved, Some(&self.workspace)));
        std::iter::from_fn(move || {
            let page: Vec<_> = choices.by_ref().take(50).collect();
            (!page.is_empty()).then_some(page)
        })
    }

    /// Read only the profile's journals. A foreign cwd is a display value,
    /// never a directory to visit or a source of live branch information.
    pub fn other_projects(&self) -> Vec<Choice> {
        let current = project_key(&self.workspace);
        let Ok(projects) = fs::read_dir(self.data.join("projects")) else {
            return Vec::new();
        };
        projects
            .flatten()
            .filter(|dir| dir.file_name() != current.as_str())
            .filter(|dir| dir.file_type().is_ok_and(|kind| kind.is_dir()))
            .flat_map(|dir| list_project(&dir.path()))
            .filter_map(|saved| picker_choice(saved, None))
            .collect()
    }
}

/// qgn via yIe and oFt: sample 64 KiB at each end. When the head has no
/// label, finish its last line to verify the checksum and Workspace (ADR 0010).
fn picker_choice(mut saved: Saved, workspace: Option<&Path>) -> Option<Choice> {
    const WINDOW: u64 = 65536;
    let mut file = File::open(&saved.location).ok()?;
    saved.bytes = file.metadata().ok()?.len();
    let mut bytes = Vec::new();
    let mut project = None;
    let mut branch = None;
    let mut title = None;
    let mut ai_title = None;
    let mut prompt = None;
    for offset in [0, saved.bytes.saturating_sub(WINDOW)] {
        if offset > 0 {
            file.seek(SeekFrom::Start(offset)).ok()?;
        }
        bytes.clear();
        Read::by_ref(&mut file)
            .take(WINDOW)
            .read_to_end(&mut bytes)
            .ok()?;
        let mut lines = bytes.split(|&b| b == b'\n').peekable();
        while let Some(line) = lines.next() {
            let partial = offset == 0
                && saved.bytes > WINDOW
                && title.is_none()
                && prompt.is_none()
                && !line.is_empty()
                && lines.peek().is_none();
            let row = if partial {
                let mut complete = line.to_vec();
                BufReader::new(Read::by_ref(&mut file).take(saved.bytes - WINDOW))
                    .read_until(b'\n', &mut complete)
                    .ok()?;
                checked_object(complete.strip_suffix(b"\n").unwrap_or(&complete))
            } else {
                checked_object(line)
            };
            let Some(row) = row else { continue };
            if project.is_none() {
                if !row.contains_key("uuid") {
                    continue;
                }
                let source = row
                    .get("forkEntrypoint")
                    .or_else(|| row.get("entrypoint"))?;
                let cwd = row.get("forkCwd").or_else(|| row.get("cwd"))?.as_str()?;
                if source != "cli" || workspace.is_some_and(|local| !same_folder(cwd, local)) {
                    return None;
                }
                project = Some(PathBuf::from(cwd));
            }
            if let Some(name) = row.get("gitBranch").and_then(Value::as_str) {
                branch = Some(name.to_owned());
            }
            match row.get("type").and_then(Value::as_str) {
                Some("title") => title = Some(row.get("title")?.as_str()?.to_owned()),
                Some("custom-title") => title = Some(row.get("customTitle")?.as_str()?.to_owned()),
                Some("ai-title") => ai_title = Some(row.get("aiTitle")?.as_str()?.to_owned()),
                Some("user") => {
                    if let Some(line) = row
                        .get("commandLine")
                        .or_else(|| row.get("message")?.get("content"))
                        .and_then(Value::as_str)
                    {
                        // JMe falls back to Lpn for an incomplete prompt in the head.
                        prompt = Some(if partial {
                            let prefix = line
                                .chars()
                                .take(200)
                                .collect::<String>()
                                .replace(['\n', '\t'], " ");
                            match prefix.trim() {
                                "" => "(session)".to_owned(),
                                text => text.to_owned(),
                            }
                        } else {
                            line.to_owned()
                        });
                    }
                }
                _ => {}
            }
        }
        if project.is_none() || saved.bytes <= WINDOW {
            break;
        }
    }
    Some(Choice {
        saved,
        name: title
            .or(ai_title)
            .or(prompt)
            .filter(|name| !name.trim().is_empty())?,
        branch: branch.unwrap_or_else(|| "HEAD".into()),
        other_project: project.filter(|_| workspace.is_none()),
    })
}

/// qgn -> pOo -> EPs/cIe, with uIe() true. Preserve punctuation and compare real
/// paths for local aliases. An unverified different folder cannot supply history.
fn same_folder(recorded: &str, workspace: &Path) -> bool {
    let comparable = |path: &Path| path.to_string_lossy().replace('\\', "/").to_lowercase();
    let recorded = Path::new(recorded);
    let name = comparable(recorded);
    if name == comparable(workspace) {
        return true;
    }
    if !recorded.is_absolute() || name.starts_with("//") {
        return false;
    }
    match (recorded.canonicalize(), workspace.canonicalize()) {
        (Ok(a), Ok(b)) => comparable(&a) == comparable(&b),
        _ => false,
    }
}

const ENVIRONMENT_BINDING: &str = "env-v2:";

/// A process-local binding seed derived under this profile's secret.
pub fn environment_recipient(
    secret: &[u8; 32],
    provider: &str,
    endpoint: &str,
    key: &str,
) -> String {
    let identity = json!(["journal-recipient-v2", provider, endpoint, key]).to_string();
    format!("{ENVIRONMENT_BINDING}{}", binding_tag(secret, &identity))
}

fn binding_tag(secret: &[u8], message: &str) -> String {
    use base64::prelude::*;
    use ring::hmac;

    let key = hmac::Key::new(hmac::HMAC_SHA256, secret);
    BASE64_URL_SAFE_NO_PAD.encode(hmac::sign(&key, message.as_bytes()).as_ref())
}

fn bound_recipient(recipient: &str, id: &str) -> String {
    match recipient.strip_prefix(ENVIRONMENT_BINDING) {
        Some(seed) => format!(
            "{ENVIRONMENT_BINDING}{}",
            binding_tag(seed.as_bytes(), &id.to_ascii_lowercase())
        ),
        None => recipient.to_owned(),
    }
}

pub fn matches_recipient(reopened: &Reopened, recipient: Option<&str>, shell: bool) -> bool {
    let (Some(saved), Some(id), Some(recipient)) = (&reopened.recipient, &reopened.id, recipient)
    else {
        return false;
    };
    let saved = if shell {
        saved.strip_prefix("shell:").unwrap_or(saved)
    } else {
        saved
    };
    saved == bound_recipient(recipient, id)
}

impl Store for Projects {
    fn create(&self, id: &str) -> Box<dyn Journal> {
        let journal = path(&self.data, &self.workspace, id);
        let mut writer = Writer::create(journal, &self.workspace, self.entrypoint);
        writer.bind_recipient(self.recipient.as_deref());
        Box::new(writer)
    }

    fn holds(&self, id: &str) -> bool {
        path(&self.data, &self.workspace, id).is_file()
    }

    fn find(&self, id: &str) -> Option<Saved> {
        saved(&path(&self.data, &self.workspace, id)).or_else(|| saved(&find(&self.data, id)?))
    }

    fn latest(&self, shell: bool) -> Option<Saved> {
        let only = shell.then_some(Entrypoint::Shell);
        latest(&self.data, &self.workspace, only)
    }

    fn list(&self) -> Vec<Saved> {
        list(&self.data, &self.workspace)
    }

    fn open(&self, saved: &Saved) -> Result<(Box<dyn Journal>, Reopened), Unopened> {
        let journal = saved.location.clone();
        match Writer::open(journal, &self.workspace, self.entrypoint) {
            Ok((mut writer, records)) => {
                let mut reopened =
                    journal::reopen_with_renames(records, self.entrypoint == Entrypoint::Shell);
                reopened.saved_mode = writer.saved_mode;
                reopened.recipient = writer.recipient.take();
                reopened.id = Some(saved.id.clone());
                if let Some(profile) = profile_of(&saved.location) {
                    reopened.tasks = read_tasks(profile, &saved.id);
                }
                writer.bind_recipient(self.recipient.as_deref());
                Ok((Box::new(writer), reopened))
            }
            Err(OpenError::InUse(pid)) => Err(Unopened::InUse(pid)),
            Err(OpenError::Io(error)) => Err(Unopened::Io(error.to_string())),
        }
    }

    fn read(&self, saved: &Saved) -> Reopened {
        let bytes = fs::read(&saved.location).unwrap_or_default();
        let decoded = decode_records(&bytes, &saved.id, &self.workspace, |_| {});
        let mut reopened =
            journal::reopen_with_renames(decoded.records, self.entrypoint == Entrypoint::Shell);
        reopened.saved_mode = decoded.mode;
        reopened.recipient = decoded.recipient;
        reopened.id = Some(saved.id.clone());
        reopened
    }

    fn fork(&self, saved: &Saved, id: &str, persist: bool) -> Result<Opened, Refusal> {
        let child = path(&self.data, &self.workspace, id);
        if saved.location.parent() != child.parent() {
            return Err(Refusal::CrossWorkspaceFork(saved.id.clone()));
        }
        let bytes = fs::read(&saved.location).map_err(|error| Refusal::Unreadable {
            id: saved.id.clone(),
            error: error.to_string(),
        })?;
        let mut copies = Vec::new();
        let mut decoded = decode_records(&bytes, &saved.id, &self.workspace, |mut object| {
            if persist {
                // The child inherits the conversation, not the parent's mode or plan grant.
                object.remove("planFileIdentity");
                // Keep transition UUIDs for ancestry. Both marks belong to the parent.
                object.remove("modeKey");
                object.remove("questionSwitch");
                if object.get("type").is_some_and(|t| t == "user") {
                    object.remove("permissionMode");
                }
                copies.push(object);
            }
        });
        for record in &mut decoded.records {
            if let Record::PlanWrite(_, owner) = record {
                *owner = None;
            }
        }
        let mut reopened = journal::reopen(decoded.records);
        reopened.saved_mode = decoded.mode;
        reopened.recipient = decoded.recipient;
        reopened.id = Some(saved.id.clone());
        let recorder = if persist {
            let mut writer = Writer::create(child, &self.workspace, self.entrypoint);
            writer.stage_fork(copies, &saved.id);
            writer.bind_recipient(self.recipient.as_deref());
            Recorder::forked(Box::new(writer), &reopened)
        } else {
            Recorder::forked(Box::new(Unsaved), &reopened)
        };
        Ok(Opened {
            id: id.to_owned(),
            reopened,
            recorder,
        })
    }
}

/// The Session ID a journal's name gives.
pub fn session_of(journal: &Path) -> String {
    journal
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Where the Session of `journal` keeps the earlier versions of the files it changed:
/// `file-history/{session}` in the data directory whose `projects/{project}/` holds the journal
/// (fixtures/sessions/rewind-backups-120x40.json). A journal anywhere else keeps none.
fn backups_of(journal: &Path) -> Option<PathBuf> {
    Some(
        profile_of(journal)?
            .join("file-history")
            .join(session_of(journal)),
    )
}

fn profile_of(journal: &Path) -> Option<&Path> {
    let projects = journal.parent()?.parent()?;
    if projects.file_name()? != "projects" {
        return None;
    }
    projects.parent()
}

/// A reopened Session's tasks, read from its task files under the same lock as writing.
/// Unmeasured: no recording reopens a Session with tasks; task-list-120x40.json only shows a
/// live Session.
fn read_tasks(profile: &Path, session: &str) -> Vec<Value> {
    let folder = profile.join("tasks").join(session);
    let lock = match OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(".lock"))
    {
        Ok(lock) => lock,
        Err(_) => return Vec::new(),
    };
    let _ = lock.lock();
    let Ok(entries) = fs::read_dir(&folder) else {
        return Vec::new();
    };
    let mut files: Vec<(usize, String, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let name = name.strip_suffix(".json")?;
            if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            Some((name.parse().ok()?, name.to_owned(), entry.path()))
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut tasks = Vec::new();
    for (_, name, path) in files {
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        if object.get("id").and_then(Value::as_str) != Some(name.as_str()) {
            continue;
        }
        tasks.push(Value::Object(object));
    }
    tasks
}

/// Who wrote the journal's first valid record.
fn entrypoint(journal: &Path) -> Option<Entrypoint> {
    let file = File::open(journal).ok()?;
    BufReader::new(file)
        .split(b'\n')
        .map_while(Result::ok)
        .find_map(|line| {
            let record = checked(std::str::from_utf8(&line).ok()?)?;
            let Value::Object(record) = serde_json::from_str(&record).ok()? else {
                return None;
            };
            match record.get("entrypoint")?.as_str()? {
                "sdk-cli" => Some(Entrypoint::Print),
                "cli" => Some(Entrypoint::Shell),
                _ => None,
            }
        })
}

/// The writer of one Session's journal.
pub struct Writer {
    saved_mode: Option<SavedMode>,
    /// Last value and journal mark, including transitions that cannot restore.
    last_mode: Option<(Mode, ModeOrigin)>,
    /// Common recipient of every valid record. A mixed or unbound history has none.
    pub recipient: Option<String>,
    journal: PathBuf,
    lock: PathBuf,
    session: String,
    cwd: String,
    branch: Option<String>,
    entrypoint: Entrypoint,
    nonce: String,
    /// Whether this writer took the lock.
    owned: bool,
    resumed: bool,
    backups: backups::Backups,
    assistant: String,
    prompt_parents: Vec<Option<String>>,
    /// Record positions on the active chain, in checkpoint order.
    checkpoints: Vec<usize>,
    /// UUIDs in decoded record order, excluding file snapshots and metadata.
    ids: Vec<String>,
    /// The next prompt's parent for restore precedes this attachment.
    attached: bool,
    /// Relative tool paths refer to the working directory at the recorded prompt.
    checkpoint_dirs: Vec<PathBuf>,
    rewound: bool,
    /// The uuid of the last record, the next record's parent.
    leaf: Option<String>,
    /// Whether the journal ends inside a line, which the next record ends first.
    open_line: bool,
    /// The parent's copied records, published together at the child's first write.
    fork: Option<Fork>,
    /// The forking invocation's prompt ID, shared by copied user records and the first prompt.
    prompt_id: Option<String>,
}

struct Fork {
    records: Vec<Map<String, Value>>,
    parent: String,
    /// What a record from this recipient looked like in the parent Session.
    parent_recipient: Option<String>,
}

impl Writer {
    /// The writer of a new Session's journal, written by `entrypoint` from `cwd`. Nothing is
    /// written, and no lock taken, until its first record.
    pub fn create(journal: PathBuf, cwd: &Path, entrypoint: Entrypoint) -> Writer {
        Writer {
            saved_mode: None,
            last_mode: None,
            recipient: None,
            lock: journal.with_extension("lock"),
            session: session_of(&journal),
            cwd: cwd.to_string_lossy().into_owned(),
            branch: match entrypoint {
                Entrypoint::Shell => super::git::branch(cwd),
                Entrypoint::Print => None,
            },
            entrypoint,
            nonce: history::new_session_id(),
            owned: false,
            resumed: false,
            backups: backups::Backups::new(backups_of(&journal)),
            journal,
            assistant: String::new(),
            prompt_parents: Vec::new(),
            checkpoints: Vec::new(),
            ids: Vec::new(),
            attached: false,
            checkpoint_dirs: Vec::new(),
            rewound: false,
            leaf: None,
            open_line: false,
            fork: None,
            prompt_id: None,
        }
    }

    /// Takes the lock of the existing journal at `path` and reads its valid records; the writer
    /// appends after them as `entrypoint` from `cwd`.
    pub fn open(
        journal: PathBuf,
        cwd: &Path,
        entrypoint: Entrypoint,
    ) -> Result<(Writer, Vec<Record>), OpenError> {
        let mut writer = Writer::create(journal, cwd, entrypoint);
        acquire(&writer.lock, &writer.nonce)?;
        writer.owned = true;
        let bytes = fs::read(&writer.journal).map_err(OpenError::Io)?;
        let mut prompts = Vec::new();
        let session = writer.session.clone();
        let decoded = decode_records(&bytes, &session, cwd, |row| {
            if entrypoint != Entrypoint::Shell {
                return;
            }
            let Some(record) = record_from(&row) else {
                return;
            };
            if matches!(record, Record::Prompt { .. })
                || row.get("checkpoint") == Some(&Value::Bool(true))
            {
                writer.checkpoints.push(writer.ids.len());
                writer.prompt_parents.push(writer.turn_parent());
                prompts.push((
                    row["uuid"].as_str().unwrap().to_owned(),
                    row.get("cwd")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                ));
            }
            writer.attached = matches!(record, Record::Message(Message::Attached(_)));
            writer.ids.push(row["uuid"].as_str().unwrap().to_owned());
        });
        if !prompts.is_empty() {
            writer.backups.rebuild(&bytes, &prompts);
            writer.checkpoint_dirs = prompts.into_iter().map(|(_, cwd)| cwd.into()).collect();
        }
        writer.saved_mode = decoded.mode;
        writer.last_mode = decoded.last_mode;
        writer.recipient = decoded.recipient;
        writer.leaf = decoded.leaf;
        writer.open_line = bytes.last().is_some_and(|byte| *byte != b'\n');
        Ok((writer, decoded.records))
    }

    /// Whether the lock still holds this writer's nonce.
    fn holds(&self) -> bool {
        owner(&self.lock).is_some_and(|owner| owner.nonce == self.nonce)
    }

    fn stage_fork(&mut self, copies: Vec<Map<String, Value>>, parent: &str) {
        let prompt_id = history::new_session_id();
        let mut records = copies;
        // Preserve the copied entrypoint for --continue. Replace the child identity even
        // when the source was itself a fork (ADR 0027).
        if let Some(first) = records.first_mut() {
            first.insert("forkEntrypoint".into(), json!(self.entrypoint.name()));
            first.insert("forkCwd".into(), json!(self.cwd));
        }
        for record in &mut records {
            if record_from(record).is_some() {
                self.ids.push(record["uuid"].as_str().unwrap().to_owned());
            }
            record.insert("sessionId".into(), json!(self.session));
            match record.get("type").and_then(Value::as_str) {
                Some("user") => {
                    record.insert("promptId".into(), json!(prompt_id));
                }
                Some("assistant") => {
                    record
                        .entry("requestSessionId")
                        .or_insert_with(|| json!(parent));
                }
                _ => {}
            }
            self.leaf = record
                .get("uuid")
                .and_then(Value::as_str)
                .map(str::to_owned);
        }
        self.fork = Some(Fork {
            records,
            parent: parent.to_owned(),
            parent_recipient: None,
        });
        self.prompt_id = Some(prompt_id);
    }

    fn bind_recipient(&mut self, recipient: Option<&str>) {
        if let Some(fork) = &mut self.fork {
            fork.parent_recipient =
                recipient.map(|recipient| bound_recipient(recipient, &fork.parent));
        }
        self.recipient = recipient.map(|recipient| {
            let binding = bound_recipient(recipient, &self.session);
            match self.entrypoint {
                Entrypoint::Shell => format!("shell:{binding}"),
                Entrypoint::Print => binding,
            }
        });
    }

    fn own_new(&mut self) -> io::Result<()> {
        if !self.owned {
            if let Some(project) = self.journal.parent() {
                fs::create_dir_all(project)?;
            }
            acquire(&self.lock, &self.nonce).map_err(|error| match error {
                OpenError::Io(error) => error,
                OpenError::InUse(pid) => io::Error::other(format!("in use by process {pid}")),
            })?;
            let available = match fs::symlink_metadata(&self.journal) {
                Ok(_) => Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "Session already exists",
                )),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error),
            };
            if available.is_err() && self.holds() {
                let _ = fs::remove_file(&self.lock);
            }
            available?;
            self.owned = true;
        }
        if !self.holds() {
            return Err(io::Error::other(NOT_OWNER));
        }
        Ok(())
    }

    fn publish_fork(&mut self) -> io::Result<()> {
        let Some(fork) = self.fork.as_ref().filter(|fork| !fork.records.is_empty()) else {
            return Ok(());
        };
        let copy = self.journal.with_extension(format!("{}.fork", self.nonce));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&copy)?;
        let written = (|| {
            for record in &fork.records {
                let saved = record.get("recipient").and_then(Value::as_str);
                let saved = saved.map(|binding| match self.entrypoint {
                    Entrypoint::Shell => binding.strip_prefix("shell:").unwrap_or(binding),
                    Entrypoint::Print => binding,
                });
                let mut record = record.clone();
                // Rebind only a match. A copied legacy verifier or a binding to a different
                // recipient cannot vouch for this child.
                if let Some(recipient) = self.recipient.as_ref().filter(|_| {
                    fork.parent_recipient.is_some() && saved == fork.parent_recipient.as_deref()
                }) {
                    record.insert("recipient".into(), json!(recipient));
                } else {
                    record.remove("recipient");
                }
                writeln!(file, "{}", with_checksum(record))?;
            }
            file.sync_all()
        })();
        drop(file);
        let published = written.and_then(|()| files::publish_new(&copy, &self.journal));
        let _ = fs::remove_file(&copy);
        published?;
        self.fork = None;
        Ok(())
    }

    /// The line of `record`, with `uuid`.
    fn encode(
        &self,
        record: &Record,
        uuid: &str,
        checkpoint: bool,
        mode: Option<Mode>,
        tool: Option<ToolRecord<'_>>,
    ) -> String {
        let mut object = Map::new();
        if checkpoint {
            object.insert("checkpoint".into(), Value::Bool(true));
        }
        let message = |role: &str, content: Value| json!({"role": role, "content": content});
        let (kind, members): (&str, Vec<(&str, Value)>) = match record {
            Record::RewindSummary(boundary) => (
                "system",
                vec![
                    ("subtype", json!("compact_boundary")),
                    ("trigger", json!("manual")),
                    ("summary", json!(boundary.summary)),
                    (
                        "rewind",
                        json!({
                            "cutUuid": boundary.cut.map(|at| &self.ids[at]),
                            "omitted": boundary.omitted.iter().map(|&at| &self.ids[at]).collect::<Vec<_>>(),
                            "before": boundary.before,
                            "count": boundary.count,
                            "context": boundary.context,
                        }),
                    ),
                ],
            ),
            Record::Title(title) if self.entrypoint == Entrypoint::Shell => {
                ("custom-title", vec![("customTitle", json!(title))])
            }
            Record::Title(title) => ("title", vec![("title", json!(title))]),
            Record::TurnError { text, status, kind } => (
                "turn-error",
                vec![
                    ("text", json!(text)),
                    ("status", json!(status)),
                    ("errorType", json!(kind)),
                ],
            ),
            Record::PermissionMode { mode, origin } => {
                match origin {
                    ModeOrigin::Key => {
                        object.insert("modeKey".into(), Value::Bool(true));
                    }
                    ModeOrigin::QuestionSwitch => {
                        object.insert("questionSwitch".into(), Value::Bool(true));
                    }
                    ModeOrigin::Unmarked => {}
                }
                (
                    "permission-mode",
                    vec![("permissionMode", json!(mode.name()))],
                )
            }
            Record::PlanExit {
                message: Message::System(text),
                path,
            } => (
                "attachment",
                vec![
                    (
                        "attachment",
                        json!({"type":"plan_mode_exit","planFilePath":path,"planExists":path.is_some()}),
                    ),
                    ("content", json!(text)),
                ],
            ),
            Record::PlanResult {
                message: Message::UserBlocks(blocks),
                review,
            } => {
                encode_review(&mut object, blocks, review);
                (
                    "user",
                    vec![("message", message("user", blocks_json(blocks)))],
                )
            }
            Record::PlanResult { .. } | Record::PlanExit { .. } => {
                unreachable!("invalid plan record")
            }
            Record::PlanWrite(value, _)
            | Record::PlanInterruption(value)
            | Record::Message(value)
            | Record::InvalidResultFlags { message: value, .. }
            | Record::Prompt { message: value, .. } => {
                if let Record::Prompt { model, .. } = record {
                    object.insert("model".into(), json!(model));
                    if let Some(mode) = mode {
                        object.insert("permissionMode".into(), json!(mode.name()));
                    }
                }
                match value {
                    Message::Summary(summary) => (
                        "system",
                        vec![
                            ("subtype", json!("compact_boundary")),
                            ("trigger", json!("manual")),
                            ("summary", json!(summary)),
                        ],
                    ),
                    Message::User(prompt) => {
                        ("user", vec![("message", message("user", json!(prompt)))])
                    }
                    Message::ExpandedPrompt {
                        line,
                        metadata,
                        body,
                    } => (
                        "user",
                        vec![
                            ("commandLine", json!(line)),
                            (
                                "message",
                                message(
                                    "user",
                                    json!([{"type": "text", "text": metadata}, {"type": "text", "text": body}]),
                                ),
                            ),
                        ],
                    ),
                    Message::UserBlocks(blocks) => {
                        let mut content = blocks_json(blocks);
                        if let Some(ToolRecord::Mcp(_, Some(result))) = &tool {
                            if content[0].get("image").is_none() {
                                content[0]["content"] = result.clone();
                            }
                        }
                        if let Some(detail) = tool {
                            encode_tool(&mut object, blocks, detail, &self.assistant);
                        }
                        if let Record::PlanWrite(_, owner) = record {
                            if let Some(id) = owner {
                                object.insert("planFileIdentity".into(), json!(id));
                            }
                            object.insert(
                                "permissionDecision".into(),
                                json!({"decision":"accept","source":"config","reasonType":"other"}),
                            );
                        }
                        if matches!(record, Record::PlanInterruption(_)) {
                            object.insert("rowSource".into(), json!("harness"));
                        }
                        if let Record::InvalidResultFlags { indices, .. } = record {
                            for &index in indices {
                                content[index]["is_error"] = Value::Null;
                            }
                        }
                        ("user", vec![("message", message("user", content))])
                    }
                    Message::Assistant(text) => {
                        let text = blocks_json(&[Content::Text(text.clone())]);
                        ("assistant", vec![("message", message("assistant", text))])
                    }
                    Message::AssistantBlocks(blocks) => (
                        "assistant",
                        vec![("message", message("assistant", blocks_json(blocks)))],
                    ),
                    Message::System(text) => (
                        "system",
                        vec![("subtype", json!("message")), ("content", json!(text))],
                    ),
                    // The files a prompt's mentions attached, each with its path and numbered
                    // text, and the lines read of it or that it is a folder.
                    Message::Attached(files) => {
                        let files = files
                            .iter()
                            .map(|file| {
                                let mut entry =
                                    json!({"path": file.path, "numbered": file.numbered});
                                match file.reading {
                                    Reading::Whole => {}
                                    // A count is a whole number while a u64 holds it exactly,
                                    // else the double; an infinite limit is null.
                                    Reading::Lines { offset, limit } => {
                                        let number = |count: Count| match count.0 < 2f64.powi(53) {
                                            true => json!(count.0 as u64),
                                            false => json!(count.0),
                                        };
                                        entry["offset"] = number(offset);
                                        entry["limit"] = number(limit);
                                    }
                                    Reading::Folder => entry["folder"] = json!(true),
                                }
                                entry
                            })
                            .collect();
                        ("attachment", vec![("files", Value::Array(files))])
                    }
                }
            }
            Record::Command { line, result } => (
                "system",
                vec![
                    ("subtype", json!("local_command")),
                    ("line", json!(line)),
                    ("result", json!(result)),
                ],
            ),
            Record::QueuedRefusal => (
                "user",
                vec![
                    ("queuedRefusal", json!(true)),
                    (
                        "message",
                        message(
                            "user",
                            json!([{"type":"text", "text":journal::INTERRUPTED}]),
                        ),
                    ),
                ],
            ),
            Record::NoResponse => (
                "assistant",
                vec![(
                    "message",
                    json!({
                        "role": "assistant",
                        "model": SYNTHETIC,
                        "content": [{"type": "text", "text": NO_RESPONSE}],
                        "stop_reason": "stop_sequence",
                    }),
                )],
            ),
            Record::TurnEnded { elapsed_ms, clock } => (
                "system",
                vec![
                    ("subtype", json!("turn_duration")),
                    ("durationMs", json!(elapsed_ms)),
                    ("clock", json!(clock)),
                ],
            ),
        };
        object.insert("type".into(), json!(kind));
        object.insert("uuid".into(), json!(uuid));
        object.insert("parentUuid".into(), json!(self.leaf));
        object.insert("sessionId".into(), json!(self.session));
        object.insert(
            "timestamp".into(),
            json!(process::iso_time(process::now_ms())),
        );
        object.insert("cwd".into(), json!(self.cwd));
        if let Some(branch) = &self.branch {
            object.insert("gitBranch".into(), json!(branch));
        }
        object.insert("entrypoint".into(), json!(self.entrypoint.name()));
        if let Some(recipient) = &self.recipient {
            object.insert("recipient".into(), json!(recipient));
        }
        object.insert("version".into(), json!(crate::identity::VERSION));
        if let Some(prompt_id) = self
            .prompt_id
            .as_ref()
            .filter(|_| matches!(record, Record::Prompt { .. }))
        {
            object.insert("promptId".into(), json!(prompt_id));
        }
        for (name, value) in members {
            object.insert(name.into(), value);
        }
        with_checksum(object)
    }

    fn turn_parent(&self) -> Option<String> {
        self.ids
            .iter()
            .rev()
            .nth(usize::from(self.attached))
            .cloned()
    }

    fn save_task(&self, task: &Value, create: bool) -> io::Result<()> {
        let Some(profile) = profile_of(&self.journal) else {
            return Ok(());
        };
        let folder = profile.join("tasks").join(&self.session);
        fs::create_dir_all(&folder)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join(".lock"))?;
        lock.lock()?;
        let id = task["id"].as_str().expect("generated task ID");
        let path = folder.join(format!("{id}.json"));
        if task["status"] == "deleted" {
            return match fs::remove_file(path) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                result => result,
            };
        }
        let stage = folder.join(format!("{}.tmp", self.nonce));
        let mut file = File::create_new(&stage)?;
        let written = file.write_all(serde_json::to_string_pretty(task)?.as_bytes());
        drop(file);
        let published = written.and_then(|()| {
            if create {
                files::publish_new(&stage, &path)
            } else {
                fs::rename(&stage, &path)
            }
        });
        let _ = fs::remove_file(stage);
        published
    }

    fn write(
        &mut self,
        record: &Record,
        checkpoint: bool,
        mode: Option<Mode>,
        tool: Option<ToolRecord<'_>>,
    ) -> io::Result<()> {
        if let Record::PermissionMode { mode: next, origin } = record {
            // An equal-valued key can replace a question switch after a picker resume.
            if self.entrypoint == Entrypoint::Shell
                && self.last_mode.is_some_and(|(last, mark)| {
                    last == *next && (*origin != ModeOrigin::Key || mark == ModeOrigin::Key)
                })
            {
                return Ok(());
            }
        }
        self.own_new()?;
        self.publish_fork()?;
        if let Some(ToolRecord::Task { task, result }) = &tool {
            self.save_task(task, result.get("task").is_some())?;
        }
        let uuid = history::new_session_id();
        let mut bytes = Vec::new();
        if self.open_line {
            bytes.push(b'\n');
        }
        let prompt =
            self.entrypoint == Entrypoint::Shell && matches!(record, Record::Prompt { .. });
        let checkpoint = self.entrypoint == Entrypoint::Shell && checkpoint;
        if self.entrypoint == Entrypoint::Shell {
            if let Some(name) = journal::renamed(record) {
                metadata(
                    &mut bytes,
                    json!({"type":"agent-name","agentName":name,"sessionId":self.session}),
                );
            }
            if let Record::Title(name) = record {
                let dir = self.journal.with_extension("");
                fs::create_dir_all(&dir)?;
                let title = json!({"customTitle":name,"by":"user","at":process::iso_time(process::now_ms())});
                super::profile::replace(&dir.join("custom-title.json"), |file| {
                    write!(file, "{title}")
                })?;
            }
        }
        let mut snapshot = None;
        if prompt || checkpoint {
            let value = self.backups.snapshot(&self.cwd, &uuid);
            // Keep a local command at the head of the Session it starts
            // (clear-and-export-120x40.json). Its metadata follows it.
            if prompt
                && (!self.checkpoints.is_empty()
                    || value["snapshot"]["trackedFileBackups"] == json!({}))
            {
                metadata(&mut bytes, value);
            } else {
                snapshot = Some(value);
            }
        }
        bytes.extend_from_slice(
            self.encode(record, &uuid, checkpoint, mode, tool)
                .as_bytes(),
        );
        bytes.push(b'\n');
        if prompt && self.rewound {
            metadata(
                &mut bytes,
                json!({"type":"last-prompt","leafUuid":"00000000-0000-0000-0000-000000000000",
                "explicit":true,"sessionId":self.session}),
            );
        }
        if let Some(value) = snapshot {
            metadata(&mut bytes, value);
        }
        if let Err(error) = self.append_bytes(&bytes) {
            // The prompt was not recorded, so its snapshot is not one to go back to.
            self.backups.rewind(self.prompt_parents.len());
            return Err(error);
        }
        if prompt || checkpoint {
            self.checkpoints.push(self.ids.len());
            self.prompt_parents.push(self.turn_parent());
        }
        if prompt {
            self.rewound = false;
            self.last_mode = mode.map(|mode| (mode, ModeOrigin::Unmarked));
        } else if let Record::PermissionMode { mode, origin } = record {
            self.last_mode = Some((*mode, *origin));
        }
        if matches!(
            record,
            Record::Message(Message::AssistantBlocks(_) | Message::Assistant(_))
        ) {
            self.assistant.clone_from(&uuid);
        }
        self.attached = matches!(record, Record::Message(Message::Attached(_)));
        self.ids.push(uuid.clone());
        self.leaf = Some(uuid);
        if matches!(record, Record::Prompt { .. }) {
            self.prompt_id = None;
        }
        Ok(())
    }

    fn append_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.journal)?;
        file.write_all(bytes)?;
        file.sync_data()?;
        self.open_line = false;
        Ok(())
    }
}

/// Metadata has the journal checksum but no UUID or parent (rewind-backups-120x40.json).
fn metadata(bytes: &mut Vec<u8>, record: Value) {
    let Value::Object(object) = record else {
        unreachable!()
    };
    bytes.extend_from_slice(with_checksum(object).as_bytes());
    bytes.push(b'\n');
}

impl Journal for Writer {
    /// rewind-conversation-120x40.json: the old branch stays in the journal.
    fn rewind(&mut self, index: usize) -> Option<Reopened> {
        let parent = self.prompt_parents.get(index)?.clone();
        let bytes = fs::read(&self.journal).ok()?;
        // A mode key after rewind compares against the retained branch.
        let mut parent_mode = None;
        let Decoded {
            mut records, leaf, ..
        } = decode_through(
            &bytes,
            self.leaf.as_deref(),
            |row, last_mode| {
                if row["uuid"].as_str() == parent.as_deref() {
                    parent_mode = last_mode;
                }
            },
            record_from,
            Some((&self.session, Path::new(&self.cwd))),
        );
        if leaf != self.leaf {
            return None;
        }
        let end = match &parent {
            Some(id) => self.ids.iter().position(|p| p == id)? + 1,
            None => 0,
        };
        // Up to placed summaries *before* the retained Turn even though they
        // were appended later. Carry them onto the branch at the next save.
        let prefixes: Vec<_> = records
            .get(end..)?
            .iter()
            .filter_map(|row| match row {
                Record::RewindSummary(b)
                    if b.before && b.cut.is_some_and(|at| at <= self.checkpoints[index]) =>
                {
                    Some(b.clone())
                }
                _ => None,
            })
            .collect();
        records.truncate(end);
        self.ids.truncate(end);
        self.checkpoints.truncate(index);
        self.attached = false;
        self.leaf = parent;
        self.last_mode = parent_mode;
        self.rewound = true;
        self.prompt_parents.truncate(index);
        self.checkpoint_dirs.truncate(index);
        self.backups.rewind(index);
        Some(if prefixes.is_empty() {
            journal::reopen(records)
        } else {
            journal::restore_prefixes(records, prefixes)
        })
    }

    fn checkpoints(&self) -> &[usize] {
        &self.checkpoints
    }

    fn file_before(&self, index: usize, path: &Path) -> Option<(PathBuf, Option<Vec<u8>>)> {
        let root = self
            .checkpoint_dirs
            .get(index)
            .cloned()
            .unwrap_or_else(|| self.cwd.clone().into());
        let places = crate::domain::permission::Places {
            working: vec![root],
            home: None,
        };
        let path = places.resolve(path);
        let before = self.backups.before(index, &path)?;
        Some((path, before))
    }

    fn restore_files(&mut self, index: usize) -> Result<Vec<Change>, usize> {
        self.backups.restore(&self.cwd, index)
    }

    fn changes(&self) -> Vec<crate::domain::rewind::Entry> {
        self.backups.entries(&self.cwd).unwrap_or_default()
    }

    fn track(
        &mut self,
        change: &crate::application::tools::Change,
        mask: &CredentialMask,
    ) -> Result<(), String> {
        if self.entrypoint == Entrypoint::Shell {
            self.own_new().map_err(|e| e.to_string())?;
            if let Some(delta) = self
                .backups
                .delta(&self.cwd, &self.assistant, change, mask)
                .map_err(|e| e.to_string())?
            {
                let mut bytes = Vec::new();
                metadata(&mut bytes, delta);
                self.append_bytes(&bytes).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn bind_recipient(&mut self, recipient: Option<&str>) {
        Writer::bind_recipient(self, recipient);
    }

    fn mark_resumed(&mut self) {
        self.resumed = true;
    }

    fn transcript_path(&self) -> Option<PathBuf> {
        Some(self.journal.clone())
    }

    fn tool_results(&self) -> Option<PathBuf> {
        Some(self.journal.with_extension("").join("tool-results"))
    }

    fn append_checkpoint(&mut self, record: &Record) -> Result<(), String> {
        self.write(record, true, None, None)
            .map_err(|e| e.to_string())
    }

    fn append_tool(&mut self, record: &Record, detail: ToolRecord<'_>) -> Result<(), String> {
        self.write(record, false, None, Some(detail))
            .map_err(|e| e.to_string())
    }

    fn append(&mut self, record: &Record) -> Result<(), String> {
        self.append_prompt(record, None)
    }

    fn append_prompt(&mut self, record: &Record, mode: Option<Mode>) -> Result<(), String> {
        // A summary is the first record of a successful compaction, before
        // the command row (rewind-edges-120x40.json).
        self.write(
            record,
            matches!(record, Record::Message(Message::Summary(_))),
            mode,
            None,
        )
        .map_err(|error| match error.to_string() {
            reason if reason == NOT_OWNER => reason,
            reason => format!("{}: {reason}", self.journal.display()),
        })
    }
}

impl Drop for Writer {
    /// A writer that still owns the journal gives it up: its lock goes.
    fn drop(&mut self) {
        if self.owned && self.holds() {
            // Preserve the ordering for --continue without inventing a Turn
            // or copying the comparator's private exit records (ADR 0010).
            if self.resumed {
                let _ = OpenOptions::new()
                    .write(true)
                    .open(&self.journal)
                    .and_then(|file| file.set_modified(std::time::SystemTime::now()));
            }
            let _ = fs::remove_file(&self.lock);
        }
    }
}

/// A lock's owner as its file names it.
struct Owner {
    pid: u32,
    started: Option<u64>,
    nonce: String,
}

impl Owner {
    /// Whether the owner still runs: its process id names a running process that started when
    /// the owner did. A process whose start cannot be read counts as the owner.
    fn alive(&self) -> bool {
        if process::gone(self.pid) {
            return false;
        }
        match (process::started(self.pid), self.started) {
            (Some(now), Some(then)) => now == then,
            _ => true,
        }
    }
}

/// The owner the lock file at `lock` names, if it can be read.
fn owner(lock: &Path) -> Option<Owner> {
    let text = fs::read_to_string(lock).ok()?;
    let Value::Object(owner) = serde_json::from_str(&text).ok()? else {
        return None;
    };
    Some(Owner {
        pid: u32::try_from(owner.get("pid")?.as_u64()?).ok()?,
        started: owner.get("started").and_then(Value::as_u64),
        nonce: owner.get("nonce")?.as_str()?.to_owned(),
    })
}

/// Takes the lock at `lock` for this process with `nonce`: creates it, or, when it exists, takes
/// it over once its owner is verified dead. A live owner keeps it.
fn acquire(lock: &Path, nonce: &str) -> Result<(), OpenError> {
    let started = Instant::now();
    loop {
        match OpenOptions::new().write(true).create_new(true).open(lock) {
            Ok(mut file) => {
                let pid = std::process::id();
                let owner = json!({"pid": pid, "started": process::started(pid), "nonce": nonce});
                return file
                    .write_all(owner.to_string().as_bytes())
                    .and_then(|()| file.sync_all())
                    .map_err(OpenError::Io);
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::AlreadyExists | io::ErrorKind::PermissionDenied
                ) =>
            {
                let filling = || {
                    fs::metadata(lock)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|at| at.elapsed().ok())
                        .is_some_and(|age| age < LOCK_FILLING)
                };
                match owner(lock) {
                    Some(owner) if owner.alive() => return Err(OpenError::InUse(owner.pid)),
                    // Being filled in by the writer that just made it.
                    None if filling() && started.elapsed() < LOCK_FILLING => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    // A dead owner's lock goes. Another process that reads it at that moment, or
                    // removes it first, keeps Windows from removing it for a moment.
                    _ => match fs::remove_file(lock) {
                        Err(error)
                            if error.kind() == io::ErrorKind::PermissionDenied
                                && started.elapsed() < LOCK_FILLING =>
                        {
                            thread::sleep(Duration::from_millis(10));
                        }
                        Err(error) if error.kind() != io::ErrorKind::NotFound => {
                            return Err(OpenError::Io(error))
                        }
                        _ => {}
                    },
                }
            }
            Err(error) => return Err(OpenError::Io(error)),
        }
    }
}

struct Decoded {
    records: Vec<Record>,
    recipient: Option<String>,
    leaf: Option<String>,
    mode: Option<SavedMode>,
    last_mode: Option<(Mode, ModeOrigin)>,
}

/// Read the recipient and mode from the same bytes as the history.
fn decode_records(
    bytes: &[u8],
    session: &str,
    workspace: &Path,
    mut copy: impl FnMut(Map<String, Value>),
) -> Decoded {
    decode_through(
        bytes,
        None,
        |row, _| copy(row),
        record_from,
        Some((session, workspace)),
    )
}

/// Follow a chosen prompt's parent even across a summary (rewind-edges-120x40.json).
fn decode_through(
    bytes: &[u8],
    through: Option<&str>,
    mut copy: impl FnMut(Map<String, Value>, Option<(Mode, ModeOrigin)>),
    decode: fn(&Map<String, Value>) -> Option<Record>,
    scope: Option<(&str, &Path)>,
) -> Decoded {
    let mut records = Vec::new();
    let mut common = None;
    let mut leaf = None;
    // History can skip a damaged line. A permission mode before that line
    // cannot safely be treated as the Session's final mode.
    let mut mode = None;
    let mut last_mode = None;
    let mut valid_since = None;
    let mut objects = Vec::new();
    for line in bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
    {
        let Some(object) = checked_object(line) else {
            valid_since = Some(objects.len());
            continue;
        };
        if let Some(uuid) = object.get("uuid").and_then(Value::as_str) {
            objects.push((uuid.to_owned(), object));
        } else if object.contains_key("permissionMode")
            || object.get("type").is_some_and(|t| t == "permission-mode")
        {
            valid_since = Some(objects.len());
        }
    }
    if let Some(id) = through {
        if let Some(at) = objects.iter().position(|(uuid, _)| uuid == id) {
            objects.truncate(at + 1);
        }
    }
    let read = on_chain(&objects, &mut valid_since);
    let mut local_prefix = true;
    let mut positions = std::collections::HashMap::new();
    for (index, ((uuid, object), read)) in objects.into_iter().zip(read).enumerate() {
        if !read {
            continue;
        }
        let recipient = object
            .get("recipient")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut record = decode(&object);
        if let Some((session, workspace)) = scope {
            let local = object.get("sessionId").and_then(Value::as_str) == Some(session);
            let local_shell = object.get("entrypoint").is_some_and(|v| v == "cli")
                && object
                    .get("cwd")
                    .and_then(Value::as_str)
                    .is_some_and(|cwd| same_folder(cwd, workspace));
            // Only a question switch depends on every record leading up to it.
            local_prefix &= local && local_shell && record.is_some();
            if !local || record.is_none() {
                last_mode = None;
                mode = None;
            } else if matches!(
                record,
                Some(Record::Prompt { .. } | Record::PermissionMode { .. })
            ) {
                let mark = match &record {
                    Some(Record::PermissionMode { origin, .. }) => *origin,
                    _ => ModeOrigin::Unmarked,
                };
                let value = recorded_mode(&object);
                last_mode = value.map(|mode| (mode, mark));
                mode = match record {
                    Some(Record::PermissionMode {
                        origin: ModeOrigin::QuestionSwitch,
                        mode: Mode::AcceptEdits,
                    }) if local_prefix && valid_since.is_none() => Some(SavedMode::QuestionSwitch),
                    Some(
                        Record::Prompt { .. }
                        | Record::PermissionMode {
                            origin: ModeOrigin::Key,
                            ..
                        },
                    ) if local_shell && index >= valid_since.unwrap_or(0) => {
                        value.map(SavedMode::PromptOrKey)
                    }
                    _ => None,
                };
            } else if object.contains_key("permissionMode") {
                last_mode = None;
                mode = None;
            }
        }
        if let Some(Record::RewindSummary(boundary)) = &mut record {
            let range = &object["rewind"];
            if let Some(id) = range["cutUuid"].as_str() {
                let Some(&cut) = positions.get(id) else {
                    local_prefix = false;
                    continue;
                };
                boundary.cut = Some(cut);
            }
            boundary.omitted = range["omitted"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|id| positions.get(id.as_str()?).copied())
                .collect();
        }
        copy(object, last_mode);
        let Some(record) = record else {
            continue;
        };
        if records.is_empty() {
            common = recipient;
        } else if common != recipient {
            common = None;
        }
        positions.insert(uuid.clone(), records.len());
        records.push(record);
        leaf = Some(uuid);
    }
    Decoded {
        records,
        recipient: common,
        leaf,
        mode,
        last_mode,
    }
}

/// Which of the records, in the file's order, lead to the last one. A restore leaves the turns
/// it removed in the file, and the prompt after it names the record before them as its parent
/// (fixtures/sessions/rewind-conversation-120x40.json): the records between the two are not
/// read. A record whose parent is no earlier record of the file follows the one before it, as
/// every record did before the parents were read.
fn on_chain(
    objects: &[(String, Map<String, Value>)],
    valid_since: &mut Option<usize>,
) -> Vec<bool> {
    let places: std::collections::HashMap<&str, usize> = objects
        .iter()
        .enumerate()
        .map(|(at, (uuid, _))| (uuid.as_str(), at))
        .collect();
    let mut read = vec![false; objects.len()];
    let mut next = objects.len().checked_sub(1);
    while let Some(at) = next {
        read[at] = true;
        if objects[at].1.get("parentUuid") == Some(&Value::Null) {
            break;
        }
        let parent = objects[at].1.get("parentUuid").and_then(Value::as_str);
        next = parent
            .and_then(|parent| places.get(parent).copied())
            .filter(|parent| *parent < at)
            .or_else(|| {
                // Keep the history fallback, but it cannot establish mode ancestry.
                *valid_since = (*valid_since).max(Some(at));
                at.checked_sub(1)
            });
    }
    read
}

fn checked_object(line: &[u8]) -> Option<Map<String, Value>> {
    let body = checked(std::str::from_utf8(line).ok()?)?;
    serde_json::from_str(&body).ok()
}

/// vAr counts a user row with text even when another block cannot be
/// decoded. Keep only its text for preview, never for history or dispatch.
fn preview_record(record: &Map<String, Value>) -> Option<Record> {
    record_from(record).or_else(|| {
        if record.get("type")? != "user" {
            return None;
        }
        let blocks = record.get("message")?.get("content")?.as_array()?;
        let text = blocks
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str().map(|s| Content::Text(s.to_owned())))
            .collect::<Vec<_>>();
        (!text.is_empty()).then_some(Record::Message(Message::UserBlocks(text)))
    })
}

fn skill_decision(decision: SkillDecision) -> Value {
    match decision {
        SkillDecision::Config => json!({"decision":"accept","source":"config"}),
        SkillDecision::Once => {
            json!({"decision":"accept","source":"user_temporary","grantScope":"once","reasonCode":"unknown"})
        }
        SkillDecision::Saved => {
            json!({"decision":"accept","source":"user_permanent","reasonCode":"unknown"})
        }
        SkillDecision::Rule(source) => {
            let (source, rule) = match source {
                Source::User => ("user_permanent", "userSettings"),
                Source::Project => ("user_permanent", "projectSettings"),
                Source::Local => ("user_permanent", "localSettings"),
                Source::CliArg => ("user_temporary", "cliArg"),
                Source::Session => ("user_temporary", "session"),
            };
            json!({"decision":"accept","source":source,"reasonType":"rule","ruleSource":rule})
        }
    }
}

// skill-tool-print.json. Keep these fields outside message.content so earlier readers
// see ordinary results followed by user text. The checksum covers both.
fn encode_tool(
    object: &mut Map<String, Value>,
    blocks: &[Content],
    detail: ToolRecord<'_>,
    assistant: &str,
) {
    if let ToolRecord::Body(id) = detail {
        object.insert("isMeta".into(), json!(true));
        object.insert("turnCompanion".into(), json!(true));
        object.insert("sourceToolUseID".into(), json!(id));
        return;
    }
    let [Content::ToolResult(result)] = blocks else {
        return;
    };
    // Only the two members the recordings show; the rest of the record stays as it was.
    if let ToolRecord::Refused(refused) = detail {
        let (kind, decision) = refusal_members(refused);
        object.insert("toolDenialKind".into(), json!(kind));
        object.insert("permissionDecision".into(), decision);
        return;
    }
    object.insert("sourceToolAssistantUUID".into(), json!(assistant));
    let value = match detail {
        ToolRecord::RejectedWrite => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            object.insert("toolDenialBeforeRun".into(), json!(true));
            json!("User rejected tool use")
        }
        ToolRecord::Bash {
            source,
            no_output_expected,
        } => {
            let decision = if source == Source::CliArg {
                json!({"decision":"accept","source":"config",
                    "reasonType":"rule","ruleSource":"cliArg"})
            } else if source == Source::Local {
                json!({"decision":"accept","source":"user_permanent",
                    "reasonCode":"bashMiss:no-rule-match"})
            } else {
                json!({"decision":"accept","source":"user_temporary","grantScope":"once",
                    "reasonCode":"bashMiss:no-rule-match"})
            };
            object.insert("permissionDecision".into(), decision);
            // Use the already masked result, without the empty-output placeholder.
            let stdout = match result.content.as_str() {
                crate::application::tools::bash::NO_OUTPUT => "",
                text => text,
            };
            json!({"stdout":stdout,"stderr":"","interrupted":false,"isImage":false,
                "noOutputExpected":no_output_expected})
        }
        ToolRecord::Task { result, .. } => {
            object.insert(
                "permissionDecision".into(),
                json!({"decision":"accept","source":"config"}),
            );
            object.insert("toolResultScreened".into(), json!(false));
            result
        }
        ToolRecord::Mcp(grant, content) => {
            object.insert("permissionDecision".into(), super::mcp::decision(grant));
            if grant.is_none() {
                object.insert("toolDenialKind".into(), json!("user-rejected"));
            }
            content.unwrap_or_else(|| json!(format!("Error: {}", result.content)))
        }
        ToolRecord::Loaded(name, decision) => {
            object.insert("permissionDecision".into(), skill_decision(decision));
            object.insert("toolResultScreened".into(), json!(false));
            json!({"success":true,"commandName":name})
        }
        ToolRecord::Disabled(name) => {
            object.insert("toolResultTypedCommand".into(), json!(name));
            json!(format!("Error: {}", result.content))
        }
        ToolRecord::Unknown => json!(format!("Error: {}", result.content)),
        ToolRecord::Stop(value) | ToolRecord::Background(value) => value,
        ToolRecord::Denied => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            object.insert(
                "permissionDecision".into(),
                json!({"decision":"reject","source":"config","reasonCode":"unknown"}),
            );
            json!(format!("Error: {}", result.content))
        }
        // fixtures/authorization/default-mode-workspace-removal-print.json, journal.
        ToolRecord::DangerousRemoval => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            object.insert(
                "permissionDecision".into(),
                json!({"decision":"reject","source":"config","reasonCode":"safetyCheck",
                    "circuitBreaker":"dangerousRemoval"}),
            );
            json!(format!("Error: {}", result.content))
        }
        ToolRecord::Body(_) | ToolRecord::Refused(_) => unreachable!(),
    };
    object.insert("toolUseResult".into(), value);
}

/// The toolDenialKind and permissionDecision of a refused call's result, as recorded:
/// fixtures/authorization/default-mode-workspace-removal-print.json (tw-nohook-a, -e, -f) and
/// extensions/pretooluse-allow-reach-print.json (ha-plan) for an unanswered approval;
/// extensions/pretooluse-allow-protected-inside-print.json, -outside-print.json and
/// pretooluse-allow-outside-print.json (hc-out-p) for the safety check;
/// extensions/user-tool-hook-inputs-and-matchers-print.json (hk-pre-block, hk-pre-json-deny) for a
/// hook's block; pretooluse-allow-reach-print.json (ha-two-hooks-b) for a hook's ask.
fn refusal_members(refused: Refused) -> (&'static str, Value) {
    match refused {
        Refused::Unanswered => (
            "user-rejected",
            json!({"decision":"reject","source":"config","reasonCode":"unknown"}),
        ),
        Refused::SafetyCheck => (
            "user-rejected",
            json!({"decision":"reject","source":"config","reasonCode":"safetyCheck"}),
        ),
        Refused::HookBlocked => (
            "permission-rule",
            json!({"decision":"reject","source":"hook","reasonType":"hook",
                "reasonCode":"hook:PreToolUse"}),
        ),
        Refused::HookAsked => (
            "user-rejected",
            json!({"decision":"reject","source":"config","reasonCode":"hook:PreToolUse"}),
        ),
    }
}

// ADR 0041, plan-dialog-no-auto-outcomes-120x40.json expected.transcript.
// Decision metadata belongs only to the durable copy of the result.
fn encode_review(object: &mut Map<String, Value>, blocks: &[Content], review: &PlanReview) {
    let Some(Content::ToolResult(result)) = blocks.first() else {
        return;
    };
    match &review.decision {
        PlanDecision::Approved { shown_plan_digest } => {
            object.insert(
                "toolUseResult".into(),
                json!({"plan":review.plan,"filePath":review.path,"isAgent":false}),
            );
            let mut decision = json!({"decision":"accept","source":"user_temporary","grantScope":"session","reasonCode":"unknown"});
            if let Some(digest) = shown_plan_digest {
                decision["shownPlanDigest"] = json!(digest);
            }
            object.insert("permissionDecision".into(), decision);
        }
        PlanDecision::Feedback(_) | PlanDecision::Stopped => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            object.insert(
                "shownPlan".into(),
                json!({"plan":review.plan,"filePath":review.path}),
            );
            if let PlanDecision::Feedback(words) = &review.decision {
                object.insert(
                    "toolUseResult".into(),
                    json!(format!("Error: {}", result.content)),
                );
                object.insert(
                    "permissionDecision".into(),
                    json!({"decision":"reject","source":"user_reject","reasonCode":"unknown"}),
                );
                object.insert("userFeedback".into(), json!(words));
                object.insert("holdsPersonsWords".into(), json!(true));
            } else {
                object.insert("toolUseResult".into(), json!("User rejected tool use"));
                object.insert("toolDenialBeforeRun".into(), json!(true));
            }
        }
    }
}

fn decode_review(record: &Map<String, Value>) -> Option<PlanReview> {
    let (snapshot, decision) = if let Some(shown) = record.get("shownPlan") {
        let decision = match record.get("userFeedback").and_then(Value::as_str) {
            Some(text) => PlanDecision::Feedback(text.to_owned()),
            None => PlanDecision::Stopped,
        };
        (shown, decision)
    } else {
        let result = record.get("toolUseResult")?;
        let permission = record.get("permissionDecision")?;
        if result.get("isAgent")? != false || permission["decision"] != "accept" {
            return None;
        }
        let shown_plan_digest = permission["shownPlanDigest"].as_str().map(str::to_owned);
        (result, PlanDecision::Approved { shown_plan_digest })
    };
    Some(PlanReview {
        plan: snapshot["plan"].as_str().map(str::to_owned),
        path: snapshot["filePath"].as_str().map(str::to_owned),
        decision,
    })
}

fn recorded_mode(record: &Map<String, Value>) -> Option<Mode> {
    let name = record.get("permissionMode")?.as_str()?;
    Mode::parse(name).filter(|mode| mode.name() == name)
}

fn record_from(record: &Map<String, Value>) -> Option<Record> {
    let message = record.get("message");
    let content = || message?.get("content");
    let prompt = |message: Message| match record.get("model").and_then(Value::as_str) {
        Some(model) => Record::Prompt {
            message,
            model: model.to_owned(),
        },
        None => Record::Message(message),
    };
    let decoded = match record.get("type")?.as_str()? {
        "user" if record.contains_key("commandLine") => {
            let line = record.get("commandLine")?.as_str()?.to_owned();
            let blocks = content()?.as_array()?;
            let [metadata, body] = blocks.as_slice() else {
                return None;
            };
            prompt(Message::ExpandedPrompt {
                line,
                metadata: metadata.get("text")?.as_str()?.to_owned(),
                body: body.get("text")?.as_str()?.to_owned(),
            })
        }
        "user" => match content()? {
            Value::String(text) => prompt(Message::User(text.clone())),
            Value::Array(blocks) => match (user_blocks_from(blocks)?, decode_review(record)) {
                (Record::Message(message), Some(review)) => Record::PlanResult { message, review },
                (Record::Message(message), None)
                    if record.get("rowSource").is_some_and(|s| s == "harness") =>
                {
                    Record::PlanInterruption(message)
                }
                (Record::Message(message), None)
                    if record
                        .get("permissionDecision")
                        .is_some_and(|d| d["source"] == "config" && d["reasonType"] == "other") =>
                {
                    let owner = match record.get("planFileIdentity") {
                        Some(value) => Some(serde_json::from_value(value.clone()).ok()?),
                        None => None,
                    };
                    Record::PlanWrite(message, owner)
                }
                (Record::Message(Message::UserBlocks(blocks)), None)
                    if record.get("queuedRefusal") == Some(&Value::Bool(true))
                        && matches!(blocks.as_slice(), [Content::Text(t)] if t == journal::INTERRUPTED) =>
                {
                    Record::QueuedRefusal
                }
                (Record::Message(message), None) => prompt(message),
                (other, _) => other,
            },
            _ => return None,
        },
        "assistant" if message?.get("model").and_then(Value::as_str) == Some(SYNTHETIC) => {
            Record::NoResponse
        }
        "assistant" => Record::Message(Message::AssistantBlocks(blocks_from(
            content()?.as_array()?,
        )?)),
        "system" => match record.get("subtype")?.as_str()? {
            "message" => {
                Record::Message(Message::System(record.get("content")?.as_str()?.to_owned()))
            }
            "compact_boundary" if record.get("rewind").is_some() => {
                let range = record.get("rewind")?;
                // decode_through resolves the UUID on the selected chain.
                let before = range.get("before")?.as_bool()?;
                match range.get("cutUuid")? {
                    Value::String(_) => {}
                    Value::Null if before => {}
                    _ => return None,
                }
                Record::RewindSummary(crate::domain::journal::RewindSummary {
                    cut: None,
                    omitted: Vec::new(),
                    before,
                    count: range.get("count")?.as_u64().and_then(|n| n.try_into().ok()),
                    context: range.get("context")?.as_str()?.to_owned(),
                    summary: record.get("summary")?.as_str()?.to_owned(),
                })
            }
            "compact_boundary" => Record::Message(Message::Summary(
                record.get("summary")?.as_str()?.to_owned(),
            )),
            "local_command" => Record::Command {
                line: record.get("line")?.as_str()?.to_owned(),
                result: serde_json::from_value(record.get("result")?.clone()).ok()?,
            },
            "turn_duration" => Record::TurnEnded {
                elapsed_ms: record.get("durationMs")?.as_u64()?,
                clock: record.get("clock")?.as_str()?.to_owned(),
            },
            _ => return None,
        },
        "title" => Record::Title(record.get("title")?.as_str()?.to_owned()),
        "custom-title" => Record::Title(record.get("customTitle")?.as_str()?.to_owned()),
        "turn-error" => Record::TurnError {
            text: record.get("text")?.as_str()?.to_owned(),
            status: record
                .get("status")
                .and_then(Value::as_u64)
                .and_then(|n| n.try_into().ok()),
            kind: record
                .get("errorType")
                .and_then(Value::as_str)
                .map(str::to_owned),
        },
        "permission-mode" => Record::PermissionMode {
            mode: recorded_mode(record)?,
            origin: match (record.get("modeKey"), record.get("questionSwitch")) {
                (Some(Value::Bool(true)), None) => ModeOrigin::Key,
                (None, Some(Value::Bool(true))) => ModeOrigin::QuestionSwitch,
                _ => ModeOrigin::Unmarked,
            },
        },
        "attachment"
            if record
                .get("attachment")
                .is_some_and(|a| a["type"] == "plan_mode_exit") =>
        {
            Record::PlanExit {
                message: Message::System(record.get("content")?.as_str()?.to_owned()),
                path: record["attachment"]["planFilePath"]
                    .as_str()
                    .map(str::to_owned),
            }
        }
        "attachment" => Record::Message(Message::Attached(
            record
                .get("files")?
                .as_array()?
                .iter()
                .map(|file| {
                    let number = |key| file.get(key).and_then(Value::as_f64).map(Count);
                    let reading = match (file.get("folder"), number("offset"), number("limit")) {
                        (Some(Value::Bool(true)), _, _) => Reading::Folder,
                        // Only an infinite limit is written as no number.
                        (_, Some(offset), limit) => Reading::Lines {
                            offset,
                            limit: limit.unwrap_or(Count(f64::INFINITY)),
                        },
                        _ => Reading::Whole,
                    };
                    Some(Attachment {
                        path: file.get("path")?.as_str()?.into(),
                        reading,
                        numbered: file.get("numbered")?.as_str()?.to_owned(),
                    })
                })
                .collect::<Option<_>>()?,
        )),
        _ => return None,
    };
    Some(decoded)
}

fn with_checksum(record: Map<String, Value>) -> String {
    let body = Value::Object(record).to_string();
    format!(
        "{},\"crc\":\"{:08x}\"}}",
        &body[..body.len() - 1],
        crc32(body.as_bytes())
    )
}

/// The record of a line whose last member is the checksum of the record without it,
/// `{...,"crc":"xxxxxxxx"}`, as JSON text without that member; `None` when the check fails.
fn checked(line: &str) -> Option<String> {
    const TAIL: usize = r#","crc":"00000000"}"#.len();
    let start = line.len().checked_sub(TAIL)?;
    let hex = line
        .get(start..)?
        .strip_prefix(r#","crc":""#)?
        .strip_suffix(r#""}"#)?;
    let body = format!("{}}}", &line[..start]);
    (u32::from_str_radix(hex, 16).ok()? == crc32(body.as_bytes())).then_some(body)
}

/// CRC-32 (IEEE 802.3, reflected).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Content blocks as the journal keeps them. A tool_result says whether its call ran, did not
/// run or has an unknown outcome, and, for one that ran, whether its result says it failed, and
/// keeps the image a result returns in place of text.
fn blocks_json(blocks: &[Content]) -> Value {
    let blocks = blocks.iter().map(|block| match block {
        Content::Text(text) => json!({"type": "text", "text": text}),
        Content::Thinking {
            thinking,
            signature,
            origin,
        } => {
            let mut block =
                json!({"type": "thinking", "thinking": thinking, "signature": signature});
            if let Some(origin) = origin {
                block["origin"] = json!(origin);
            }
            block
        }
        Content::ToolUse(call) => json!({
            "type": "tool_use",
            "id": call.id,
            "name": call.name,
            "input": Value::Object(call.input.clone()),
        }),
        Content::ToolResult(result) => {
            let mut block = json!({
                "type": "tool_result",
                "tool_use_id": result.tool_use_id,
                "content": result.content,
            });
            let (outcome, is_error) = match result.outcome {
                Outcome::Ran(is_error) => ("ran", is_error),
                Outcome::NotRun => ("not-run", None),
                Outcome::Unknown => ("unknown", None),
            };
            block["outcome"] = json!(outcome);
            if let Some(is_error) = is_error {
                block["is_error"] = json!(is_error);
            }
            if let Some(image) = &result.image {
                block["image"] = json!({"media_type": image.media_type, "data": image.data});
            }
            block
        }
    });
    Value::Array(blocks.collect())
}

/// The content blocks the journal kept; `None` when one of them cannot be read.
fn user_blocks_from(blocks: &[Value]) -> Option<Record> {
    if let Some(blocks) = blocks_from(blocks) {
        return Some(Record::Message(Message::UserBlocks(blocks)));
    }
    // Older journals tolerated a malformed is_error as an omitted flag. Preserve
    // that history without trusting the affected results for tool discovery.
    let mut repaired = blocks.to_vec();
    let mut indices = Vec::new();
    for (index, block) in repaired.iter_mut().enumerate() {
        if block["type"] == "tool_result" && block.get("is_error").is_some_and(|v| !v.is_boolean())
        {
            block.as_object_mut()?.remove("is_error");
            indices.push(index);
        }
    }
    Some(Record::InvalidResultFlags {
        message: Message::UserBlocks(blocks_from(&repaired)?),
        indices,
    })
}

fn blocks_from(blocks: &[Value]) -> Option<Vec<Content>> {
    blocks
        .iter()
        .map(|block| {
            let text = |key: &str| Some(block.get(key)?.as_str()?.to_owned());
            Some(match block.get("type")?.as_str()? {
                "text" => Content::Text(text("text")?),
                "thinking" => Content::Thinking {
                    thinking: text("thinking")?,
                    signature: text("signature")?,
                    // Also read the earlier [provider, account, revision] form.
                    origin: block["origin"]
                        .as_array()
                        .and_then(|parts| match &parts[..] {
                            [provider, account] | [provider, account, _] => {
                                Some([provider.as_str()?.into(), account.as_str()?.into()])
                            }
                            _ => None,
                        }),
                },
                "tool_use" => Content::ToolUse(ToolUse {
                    id: text("id")?,
                    name: text("name")?,
                    input: block.get("input")?.as_object()?.clone(),
                }),
                "tool_result" => Content::ToolResult(ToolResult {
                    tool_use_id: text("tool_use_id")?,
                    content: match block.get("content")? {
                        Value::Array(blocks) => {
                            crate::application::tools::mcp::text(blocks).ok()?
                        }
                        _ => text("content")?,
                    },
                    image: match block.get("image") {
                        None => None,
                        Some(image) => Some(Image {
                            media_type: image.get("media_type")?.as_str()?.to_owned(),
                            data: image.get("data")?.as_str()?.to_owned(),
                        }),
                    },
                    outcome: match block.get("outcome")?.as_str()? {
                        "ran" => Outcome::Ran(match block.get("is_error") {
                            None => None,
                            Some(flag) => Some(flag.as_bool()?),
                        }),
                        "not-run" => Outcome::NotRun,
                        "unknown" => Outcome::Unknown,
                        _ => return None,
                    },
                }),
                _ => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use SavedMode::PromptOrKey;

    #[test]
    fn thinking_replay_distinguishes_legacy_blocks_from_revision_bound_blocks() {
        let old = json!({"type":"thinking","thinking":"private","signature":"signed"});
        let mut bound = old.clone();
        bound["origin"] = json!(["anthropic", "work", "old"]);
        let blocks = blocks_from(&[old.clone(), bound]).unwrap();
        let saved = blocks_json(&blocks);
        assert_eq!(saved[0], old);
        assert_eq!(saved[1]["origin"], json!(["anthropic", "work"]));
    }

    fn mode_store(scratch: &Scratch) -> Projects {
        Projects {
            workspace: scratch.0.clone(),
            data: scratch.0.clone(),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        }
    }

    fn save_accept(store: &Projects, id: &str) -> Saved {
        let mut writer = store.create(id);
        writer
            .append_prompt(
                &Record::Prompt {
                    message: Message::User("First.".into()),
                    model: "p::m".into(),
                },
                Some(Mode::AcceptEdits),
            )
            .unwrap();
        store.find(id).unwrap()
    }

    #[test]
    fn resume_mode_other_workspace() {
        let scratch = Scratch::new("other-workspace");
        let mut store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        store.workspace = scratch.0.join("other");
        let found = store.find("parent").unwrap();
        assert_eq!(found.location, saved.location);
        assert_eq!(store.open(&found).unwrap().1.saved_mode, None);
        assert!(matches!(
            store.fork(&found, "child", true),
            Err(Refusal::CrossWorkspaceFork(_))
        ));
    }

    #[test]
    fn resume_mode_foreign_prompt() {
        let scratch = Scratch::new("foreign-mode");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let other = path(&store.data, &store.workspace, "other");
        fs::copy(saved.location, &other).unwrap();
        assert_eq!(
            store
                .open(&store.find("other").unwrap())
                .unwrap()
                .1
                .saved_mode,
            None
        );
    }

    #[test]
    fn resume_mode_missing_parent() {
        let scratch = Scratch::new("missing-parent");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let tail = json!({"uuid":"tail","type":"title","title":"Later",
            "parentUuid":"missing","sessionId":"parent","cwd":store.workspace,"entrypoint":"cli"});
        let line = with_checksum(tail.as_object().unwrap().clone());
        writeln!(
            OpenOptions::new()
                .append(true)
                .open(&saved.location)
                .unwrap(),
            "{line}"
        )
        .unwrap();
        let reopened = store.open(&saved).unwrap().1;
        assert_eq!(reopened.records.len(), 2);
        assert_eq!(reopened.saved_mode, None);
    }

    #[test]
    fn resume_mode_copied_prompt() {
        let scratch = Scratch::new("copied-mode");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let mut child = store.fork(&saved, "child", true).unwrap();
        assert_eq!(
            child.reopened.saved_mode,
            Some(PromptOrKey(Mode::AcceptEdits))
        );
        child.recorder.command("/help", &[]).unwrap();
        drop(child);
        let child = store.find("child").unwrap();
        assert_eq!(store.open(&child).unwrap().1.saved_mode, None);
    }

    #[test]
    fn resume_mode_copied_key() {
        let scratch = Scratch::new("copied-key");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        store
            .open(&saved)
            .unwrap()
            .0
            .append(&Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Key,
            })
            .unwrap();
        let mut child = store.fork(&saved, "child", true).unwrap();
        assert_eq!(child.reopened.saved_mode, Some(PromptOrKey(Mode::Plan)));
        child.recorder.command("/help", &[]).unwrap();
        drop(child);
        let child = store.find("child").unwrap();
        assert_eq!(store.open(&child).unwrap().1.saved_mode, None);
    }

    #[test]
    fn resume_mode_question_switch_prefix() {
        let scratch = Scratch::new("switch-prefix");
        let workspace = &scratch.0;
        let line = |v: &Value| with_checksum(v.as_object().unwrap().clone());
        let local = json!({"uuid":"a","parentUuid":null,"type":"title","title":"Here",
            "sessionId":"s","cwd":workspace,"entrypoint":"cli"});
        let switch = json!({"uuid":"b","parentUuid":"a","type":"permission-mode",
            "sessionId":"s","cwd":workspace,"entrypoint":"cli",
            "permissionMode":"acceptEdits","questionSwitch":true});
        let key = json!({"uuid":"k","parentUuid":"b","type":"permission-mode",
            "sessionId":"s","cwd":workspace,"entrypoint":"cli",
            "permissionMode":"plan","modeKey":true});
        let prompt = json!({"uuid":"p","parentUuid":"b","type":"user",
            "sessionId":"s","cwd":workspace,"entrypoint":"cli","model":"p::m",
            "message":{"content":"Next."},"permissionMode":"plan"});
        let read = |rows: &[&Value]| {
            let bytes = rows
                .iter()
                .map(|row| line(row))
                .collect::<Vec<_>>()
                .join("\n");
            decode_records(bytes.as_bytes(), "s", workspace, |_| {}).mode
        };
        let switched = Some(SavedMode::QuestionSwitch);
        assert_eq!(read(&[&local, &switch]), switched);
        for (field, value, after) in [
            ("sessionId", json!("other"), None),
            ("entrypoint", json!("print"), switched),
            ("cwd", json!(workspace.join("other")), switched),
            ("type", json!("unknown"), None),
        ] {
            let mut bad = local.clone();
            bad[field] = value;
            assert_eq!(read(&[&bad, &switch]), None, "{field}");
            for next in [&key, &prompt] {
                assert_eq!(read(&[&bad, &switch, next]), Some(PromptOrKey(Mode::Plan)));
            }
            bad["uuid"] = json!("c");
            bad["parentUuid"] = json!("b");
            assert_eq!(read(&[&local, &switch, &bad]), after, "{field}");
            bad["parentUuid"] = json!("a");
            assert_eq!(read(&[&local, &bad, &switch]), switched, "{field}");
        }
    }

    #[test]
    fn resume_mode_question_switch_then_equal_key() {
        let scratch = Scratch::new("switch-key");
        let store = mode_store(&scratch);
        let mut writer = store.create("session");
        writer
            .append_prompt(
                &Record::Prompt {
                    message: Message::User("Write.".into()),
                    model: "p::m".into(),
                },
                Some(Mode::Default),
            )
            .unwrap();
        writer
            .append(&Record::PermissionMode {
                mode: Mode::AcceptEdits,
                origin: ModeOrigin::QuestionSwitch,
            })
            .unwrap();
        drop(writer);
        let saved = store.find("session").unwrap();
        let key = Record::PermissionMode {
            mode: Mode::AcceptEdits,
            origin: ModeOrigin::Key,
        };
        let (mut writer, reopened) = store.open(&saved).unwrap();
        assert_eq!(reopened.saved_mode, Some(SavedMode::QuestionSwitch));
        writer.append(&key).unwrap();
        writer.append(&key).unwrap();
        drop(writer);
        let reopened = store.read(&saved);
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::AcceptEdits)));
        assert_eq!(reopened.records.last(), Some(&key));
        assert_eq!(reopened.records.len(), 3);
    }

    #[test]
    fn resume_mode_copied_question_switch() {
        let scratch = Scratch::new("copied-switch");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let prompt = json!({"uuid":"a","parentUuid":null,"type":"user","model":"p::m",
            "message":{"content":"Write."},"permissionMode":"default"});
        let switch = json!({"uuid":"b","parentUuid":"a","type":"permission-mode",
            "permissionMode":"acceptEdits","questionSwitch":true});
        let line = |mut row: Value| {
            row["sessionId"] = json!("parent");
            row["cwd"] = json!(store.workspace);
            row["entrypoint"] = json!("cli");
            with_checksum(row.as_object().unwrap().clone())
        };
        std::fs::write(&saved.location, [line(prompt), line(switch)].join("\n")).unwrap();
        let mut child = store.fork(&saved, "child", true).unwrap();
        assert_eq!(child.reopened.saved_mode, Some(SavedMode::QuestionSwitch));
        child.recorder.command("/help", &[]).unwrap();
        drop(child);
        let child = store.find("child").unwrap();
        assert_eq!(store.open(&child).unwrap().1.saved_mode, None);
        let copy = fs::read_to_string(child.location).unwrap();
        assert!(copy.contains("permission-mode"));
        assert!(!copy.contains("questionSwitch"));
    }

    #[test]
    fn resume_mode_print_prompt_and_exit_clear_the_shell_mode() {
        let scratch = Scratch::new("mode-origins");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let (mut writer, _) =
            Writer::open(saved.location.clone(), &store.workspace, Entrypoint::Print).unwrap();
        writer
            .append_prompt(
                &Record::Prompt {
                    message: Message::User("Again.".into()),
                    model: "p::m".into(),
                },
                None,
            )
            .unwrap();
        assert_eq!(store.read(&saved).saved_mode, None);
        writer
            .append(&Record::PermissionMode {
                mode: Mode::AcceptEdits,
                origin: ModeOrigin::Unmarked,
            })
            .unwrap();
        drop(writer);
        assert_eq!(store.open(&saved).unwrap().1.saved_mode, None);
    }

    #[test]
    fn resume_mode_unmarked_tail_preserves_history() {
        let scratch = Scratch::new("mode-tail");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let (mut writer, reopened) = store.open(&saved).unwrap();
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::AcceptEdits)));
        let before = reopened.history;
        writer
            .append(&Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Unmarked,
            })
            .unwrap();
        drop(writer);
        let reopened = store.open(&saved).unwrap().1;
        assert_eq!(reopened.saved_mode, None);
        assert!(matches!(
            reopened.records.last(),
            Some(Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Unmarked
            })
        ));
        assert_eq!(reopened.history, before);
    }

    #[test]
    fn resume_mode_kept_after_a_hook_context() {
        // A PostToolUse hook's added context is one system message record, one line.
        let scratch = Scratch::new("mode-hook-context");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let before = fs::read_to_string(&saved.location).unwrap().lines().count();
        let context = Record::Message(Message::System(
            "PostToolUse:Write hook additional context: CONTEXT".into(),
        ));
        let (mut writer, _) = store.open(&saved).unwrap();
        writer.append(&context).unwrap();
        drop(writer);
        let text = fs::read_to_string(&saved.location).unwrap();
        assert_eq!(text.lines().count(), before + 1);
        let reopened = store.open(&saved).unwrap().1;
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::AcceptEdits)));
        assert_eq!(reopened.records.last(), Some(&context));
    }

    #[test]
    fn resume_mode_duplicate_check_follows_rewind() {
        let scratch = Scratch::new("mode-rewind");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "session");
        let (mut writer, _) = store.open(&saved).unwrap();
        writer
            .append_prompt(
                &Record::Prompt {
                    message: Message::User("Discard.".into()),
                    model: "p::m".into(),
                },
                Some(Mode::Plan),
            )
            .unwrap();
        drop(writer);
        let (mut writer, _) = store.open(&saved).unwrap();
        writer.rewind(1).unwrap();
        writer
            .append(&Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Key,
            })
            .unwrap();
        drop(writer);
        let reopened = store.read(&saved);
        assert!(matches!(
            reopened.records.last(),
            Some(Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Key
            })
        ));
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::Plan)));
        assert_eq!(reopened.records.len(), 2);
    }

    #[test]
    fn resume_mode_canonical_names_only() {
        let row = |name: &str| {
            let object = json!({"type":"permission-mode","permissionMode":name});
            record_from(object.as_object().unwrap())
        };
        for mode in [
            Mode::Default,
            Mode::AcceptEdits,
            Mode::Plan,
            Mode::DontAsk,
            Mode::BypassPermissions,
        ] {
            assert_eq!(
                row(mode.name()),
                Some(Record::PermissionMode {
                    mode,
                    origin: ModeOrigin::Unmarked
                })
            );
        }
        assert_eq!(row("manual"), None);
    }

    #[test]
    fn resume_mode_reads_only_the_last_reliable_mode_on_the_active_chain() {
        let scratch = Scratch::new("resume-mode");
        let store = mode_store(&scratch);
        let path = scratch.0.join("session.jsonl");
        let line = |mut value: Value| {
            value["sessionId"] = json!("session");
            value["cwd"] = json!(store.workspace);
            value["entrypoint"] = json!("cli");
            with_checksum(value.as_object().unwrap().clone())
        };
        let accept = line(json!({"uuid":"a","type":"user","model":"p::m",
            "message":{"content":"Edit."},"permissionMode":"acceptEdits"}));
        let plan = line(
            json!({"uuid":"b","parentUuid":"a","type":"user","model":"p::m",
            "message":{"content":"Plan."},"permissionMode":"plan"}),
        );
        let abandoned = line(
            json!({"uuid":"c","parentUuid":"b","type":"user","model":"p::m",
            "message":{"content":"Changed."},"permissionMode":"acceptEdits"}),
        );
        let branch = line(json!({"uuid":"d","parentUuid":"b","type":"title","title":"Branch"}));
        let read = |lines: &[&str]| {
            fs::write(&path, lines.join("\n")).unwrap();
            store.open(&saved(&path).unwrap()).unwrap().1.saved_mode
        };
        assert_eq!(read(&[&accept]), Some(PromptOrKey(Mode::AcceptEdits)));
        assert_eq!(
            read(&[&accept, &plan, &abandoned, &branch]),
            Some(PromptOrKey(Mode::Plan))
        );
        assert_eq!(
            read(&[&accept, &plan, &abandoned]),
            Some(PromptOrKey(Mode::AcceptEdits))
        );
        for bad in [
            // A legacy question switch and a plan approval are indistinguishable.
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"acceptEdits"}),
            ),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"acceptEdits","questionSwitch":"true"}),
            ),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"acceptEdits","questionSwitch":true,"modeKey":true}),
            ),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"plan","questionSwitch":true}),
            ),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"future"}),
            ),
            line(json!({"uuid":"b","parentUuid":"a","type":"permission-mode"})),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"user","model":"p::m",
                "message":{"content":"Next."},"permissionMode":false}),
            ),
            plan.replace("Plan.", "damaged"),
            "{".into(),
        ] {
            assert_eq!(read(&[&accept, &bad]), None, "{bad}");
        }
    }

    #[test]
    fn tool_search_malformed_flag_keeps_siblings_on_reopen() {
        use crate::adapters::output::tools::Local;
        use crate::application::tools::Actions;
        use crate::domain::permission::{Places, Policy};

        let hit = |name| {
            format!(
                "<functions>\n<function>{}</function>\n</functions>",
                json!({"name":name,"description":"tool","parameters":{}})
            )
        };
        let calls = json!({"uuid":"a","type":"assistant","message":{"content":[
            {"type":"tool_use","id":"r","name":"Read","input":{}},
            {"type":"tool_use","id":"s","name":"ToolSearch","input":{}},
            {"type":"tool_use","id":"t","name":"ToolSearch","input":{}}
        ]}});
        let results = json!({"uuid":"b","parentUuid":"a","type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"r","outcome":"ran","content":"read","is_error":null},
            {"type":"tool_result","tool_use_id":"s","outcome":"ran","content":hit("WebFetch"),"is_error":null},
            {"type":"text","text":"sibling"},
            {"type":"tool_result","tool_use_id":"t","outcome":"ran","content":hit("NotebookEdit")}
        ]}});
        let bytes = [calls, results]
            .map(|v| with_checksum(v.as_object().unwrap().clone()))
            .join("\n");
        let reopened =
            journal::reopen(decode_records(bytes.as_bytes(), "s", Path::new("."), |_| {}).records);
        assert_eq!(
            reopened.history[1],
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::ran("r", "read", None)),
                Content::ToolResult(ToolResult::ran("s", hit("WebFetch"), None)),
                Content::Text("sibling".into()),
                Content::ToolResult(ToolResult::ran("t", hit("NotebookEdit"), None)),
            ])
        );
        let places = Places {
            working: vec![PathBuf::from("ws")],
            home: None,
        };
        let actions = Actions::new(Policy::default(), places, Local::new(|_| None, false));
        actions.restore_tools(&reopened.records);
        assert!(!actions.offered().iter().any(|t| t.name == "WebFetch"));
        assert!(actions.offered().iter().any(|t| t.name == "NotebookEdit"));
    }

    #[test]
    fn tool_search_malformed_error_flag_is_not_a_success() {
        for invalid in [json!("false"), json!(null), json!(0)] {
            let result = json!({"type":"tool_result","tool_use_id":"s","outcome":"ran",
                "content":"<functions>\n<function>{\"name\":\"WebFetch\"}</function>\n</functions>",
                "is_error":invalid});
            assert!(blocks_from(&[result]).is_none());
        }
    }

    fn prompt(text: &str) -> Record {
        Record::Message(Message::User(text.into()))
    }

    /// rewind-files-120x40.json and rewind-both-120x40.json, next prompt's snapshot.
    #[test]
    fn rewind_files_next_snapshot_versions_the_replacements() {
        let scratch = Scratch::new("rewind-next");
        let ws = &scratch.0;
        let journal = path(ws, ws, "s1");
        let mut writer = Writer::create(journal.clone(), ws, Entrypoint::Shell);
        let submit = |writer: &mut Writer, text: &str| {
            writer
                .append(&Record::Prompt {
                    message: Message::User(text.into()),
                    model: "test".into(),
                })
                .unwrap()
        };
        let notes = ws.join("notes.txt");
        let new = ws.join("new.txt");
        submit(&mut writer, "Edit");
        fs::write(&notes, "edited").unwrap();
        writer
            .track(
                &Change {
                    path: notes.clone(),
                    before: Some(b"old".to_vec()),
                    after: b"edited".to_vec(),
                    cell: None,
                },
                &CredentialMask::default(),
            )
            .unwrap();
        submit(&mut writer, "Write");
        fs::write(&new, "created").unwrap();
        writer
            .track(
                &Change {
                    path: new,
                    before: None,
                    after: b"created".to_vec(),
                    cell: None,
                },
                &CredentialMask::default(),
            )
            .unwrap();
        submit(&mut writer, "Next");
        let before = fs::read(&journal).unwrap();
        assert_eq!(
            writer.restore_files(0),
            Ok(vec![Change {
                path: notes,
                before: Some(b"edited".to_vec()),
                after: b"old".to_vec(),
                cell: None,
            }])
        );
        assert_eq!(before, fs::read(&journal).unwrap());
        submit(&mut writer, "After");
        let raw = fs::read_to_string(&journal).unwrap();
        let last = raw
            .lines()
            .rfind(|line| line.contains("file-history-snapshot"))
            .unwrap();
        let row = Value::Object(checked_object(last.as_bytes()).unwrap());
        let files = &row["snapshot"]["trackedFileBackups"];
        assert_eq!(files["notes.txt"]["version"], 3);
        assert_eq!(files["new.txt"]["version"], 3);
        assert!(files["new.txt"]["backupFileName"].is_null());
        let copy = files["notes.txt"]["backupFileName"].as_str().unwrap();
        assert!(copy.ends_with("@v3"));
        assert_eq!(
            fs::read(ws.join("file-history/s1").join(copy)).unwrap(),
            b"old"
        );
    }

    /// rewind-reopen-120x40.json. Surviving deltas supply baselines and a new
    /// prompt reuses the final snapshot without copying unchanged files.
    #[test]
    fn rewind_reopen_rebuilds_parents_snapshots_and_deltas() {
        let scratch = Scratch::new("rewind-rebuild");
        let ws = &scratch.0;
        let journal = path(ws, ws, "s1");
        let mut writer = Writer::create(journal.clone(), ws, Entrypoint::Shell);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "test".into(),
        };
        writer.append(&submit("First")).unwrap();
        let parent = writer.leaf.clone();
        writer.append(&submit("Edit")).unwrap();
        let notes = ws.join("notes.txt");
        fs::write(&notes, "edited").unwrap();
        writer
            .track(
                &crate::application::tools::Change {
                    path: notes,
                    before: Some(b"old".to_vec()),
                    after: b"edited".to_vec(),
                    cell: None,
                },
                &CredentialMask::default(),
            )
            .unwrap();
        writer.append(&submit("Discard")).unwrap();
        writer.rewind(2);
        writer.append(&submit("After")).unwrap();
        drop(writer);
        let (mut writer, _) = Writer::open(journal.clone(), ws, Entrypoint::Shell).unwrap();
        assert_eq!(writer.prompt_parents.len(), 3);
        assert_eq!(writer.changes()[1].turn.summary(), "notes.txt +1 -1");
        writer.append(&submit("Resume")).unwrap();
        assert_eq!(fs::read_dir(ws.join("file-history/s1")).unwrap().count(), 2);
        let raw = fs::read_to_string(&journal).unwrap();
        let snapshot = raw
            .lines()
            .rfind(|l| l.contains("file-history-snapshot"))
            .unwrap();
        let value = Value::Object(checked_object(snapshot.as_bytes()).unwrap());
        assert_eq!(
            value["snapshot"]["trackedFileBackups"]["notes.txt"]["version"],
            2
        );
        writer.rewind(1);
        assert_eq!(writer.leaf, parent);
    }

    /// rewind-edges-120x40.json, clearrestore. The replacement starts a new chain
    /// when the command had no parent (ADR 0027).
    #[test]
    fn rewind_to_the_root_does_not_revive_the_old_branch() {
        let scratch = Scratch::new("rewind-root");
        let ws = &scratch.0;
        let journal = path(ws, ws, "s1");
        let mut writer = Writer::create(journal.clone(), ws, Entrypoint::Shell);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "test".into(),
        };
        writer.append(&submit("First")).unwrap();
        writer.rewind(0);
        writer.append(&submit("After")).unwrap();
        drop(writer);
        let (_, records) = Writer::open(journal, ws, Entrypoint::Shell).unwrap();
        assert_eq!(records, [submit("After")]);
    }

    /// sessions/rewind-backups-120x40.json, all five prompts and both first changes.
    #[test]
    fn rewind_backups_and_records() {
        use crate::application::tools::Change;
        let scratch = Scratch::new("rewind");
        let ws = scratch.0.join("ws");
        fs::create_dir_all(&ws).unwrap();
        let journal = path(&scratch.0, &ws, "s1");
        let mut writer = Writer::create(journal.clone(), &ws, Entrypoint::Shell);
        let dir = scratch.0.join("file-history/s1");
        let notes = ws.join("notes.txt");
        let new = ws.join("new.txt");
        let original = "line one\nline two\nline three\n";
        let twice = "line one\nline 2 edited\nline 3 edited\n";
        let third = "line 1 edited\nline 2 edited\nline 3 edited\n";
        let created = "new file line 1\nnew file line 2\n";
        fs::write(&notes, original).unwrap();
        let mut ids = Vec::new();
        let mut calls = Vec::new();
        let mut turn = |text: &str, changes: &[(&Path, &str)]| {
            writer
                .append(&Record::Prompt {
                    message: Message::User(text.into()),
                    model: "test".into(),
                })
                .unwrap();
            ids.push(writer.leaf.clone().unwrap());
            for &(path, text) in changes {
                let tool = if path == notes { "Edit" } else { "Write" };
                writer
                    .append(&Record::Message(Message::AssistantBlocks(vec![
                        Content::ToolUse(ToolUse {
                            name: tool.into(),
                            id: tool.into(),
                            input: Map::new(),
                        }),
                    ])))
                    .unwrap();
                calls.push(writer.leaf.clone().unwrap());
                let change = Change {
                    path: path.into(),
                    before: fs::read(path).ok(),
                    after: text.as_bytes().into(),
                    cell: None,
                };
                fs::write(path, text).unwrap();
                writer.track(&change, &CredentialMask::default()).unwrap();
            }
        };
        turn("Alpha topic.", &[]);
        assert!(!dir.exists());
        turn(
            "Edit the notes twice.",
            &[
                (&notes, "line one\nline 2 edited\nline three\n"),
                (&notes, twice),
            ],
        );
        turn("Edit and write.", &[(&notes, third), (&new, created)]);
        turn("Write it again.", &[(&new, "second content\n")]);
        turn("Echo topic.", &[]);

        let raw = fs::read_to_string(journal).unwrap();
        let entries: Vec<_> = raw
            .lines()
            .map(|line| Value::Object(checked_object(line.as_bytes()).unwrap()))
            .filter(|row| row["type"].as_str().unwrap().starts_with("file-history-"))
            .collect();
        assert_eq!(entries.len(), 7, "{raw}");
        let hash = |p: &Path| {
            let path = p.to_string_lossy().replace('/', "\\");
            let digest = ring::digest::digest(&ring::digest::SHA256, path.as_bytes());
            format!(
                "{:016x}",
                u64::from_be_bytes(digest.as_ref()[..8].try_into().unwrap())
            )
        };
        let (n, f) = (hash(&notes), hash(&new));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 5);
        for (name, bytes) in [
            (format!("{n}@v1"), original),
            (format!("{n}@v2"), twice),
            (format!("{n}@v3"), third),
            (format!("{f}@v2"), created),
            (format!("{f}@v3"), "second content\n"),
        ] {
            assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), bytes);
        }
        let timestamp = |v: &Value| {
            let s = v.as_str().unwrap();
            assert_eq!(s.len(), 24);
            assert!(s.ends_with('Z'));
            s.to_owned()
        };
        let backup = |name: Option<&String>, version: usize, v: &Value| {
            json!({
                "backupFileName": name.map(|h| format!("{h}@v{version}")), "version":version,
                "backupTime": timestamp(&v["backupTime"]), "realParentDir":ws
            })
        };
        for (i, call, prompt, file, hash) in
            [(2, 0, 1, "notes.txt", Some(&n)), (4, 3, 2, "new.txt", None)]
        {
            let row = &entries[i];
            assert_eq!(
                *row,
                json!({"type":"file-history-delta","messageId":calls[call],
                "trackingPath":file,"backup":backup(hash,1,&row["backup"]),
                "snapshotMessageId":ids[prompt],"timestamp":timestamp(&row["timestamp"])})
            );
        }
        for (prompt, i) in [0, 1, 3, 5, 6].into_iter().enumerate() {
            let snap = &entries[i]["snapshot"];
            let files = &snap["trackedFileBackups"];
            let mut expected = json!({});
            if prompt >= 2 {
                expected["notes.txt"] = backup(Some(&n), prompt.min(3), &files["notes.txt"]);
            }
            if prompt >= 3 {
                expected["new.txt"] = backup(Some(&f), prompt - 1, &files["new.txt"]);
            }
            assert_eq!(
                entries[i],
                json!({"type":"file-history-snapshot","messageId":ids[prompt],
                "snapshot":{"messageId":ids[prompt],"trackedFileBackups":expected,
                    "timestamp":timestamp(&snap["timestamp"])},"isSnapshotUpdate":false})
            );
        }
        let notes_at = |i: usize| &entries[i]["snapshot"]["trackedFileBackups"]["notes.txt"];
        assert_eq!(notes_at(5), notes_at(6));
    }

    /// The backups stand beside `projects/` in the journal's data directory, and a tracked
    /// file that cannot be read keeps its last version without the prompt being refused.
    #[test]
    fn rewind_snapshot_keeps_the_last_version_of_a_file_it_cannot_read() {
        use crate::application::tools::Change;
        let scratch = Scratch::new("rewind-unreadable");
        let ws = scratch.0.join("ws");
        fs::create_dir_all(&ws).unwrap();
        let journal = path(&scratch.0, &ws, "s1");
        let mut writer = Writer::create(journal.clone(), &ws, Entrypoint::Shell);
        let prompt = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "test".into(),
        };
        writer.append(&prompt("First.")).unwrap();
        let notes = ws.join("notes.txt");
        let change = Change {
            path: notes.clone(),
            before: Some(b"old".to_vec()),
            after: b"new".to_vec(),
            cell: None,
        };
        writer.track(&change, &CredentialMask::default()).unwrap();
        let copies = scratch.0.join("file-history").join("s1");
        assert_eq!(fs::read_dir(&copies).unwrap().count(), 1);
        // A folder in the file's place cannot be read as a file.
        fs::create_dir_all(&notes).unwrap();
        writer.append(&prompt("Second.")).unwrap();
        let raw = fs::read_to_string(&journal).unwrap();
        let last = raw
            .lines()
            .rfind(|line| line.contains("file-history-snapshot"))
            .unwrap();
        let row = Value::Object(checked_object(last.as_bytes()).unwrap());
        assert_eq!(
            row["snapshot"]["trackedFileBackups"]["notes.txt"]["version"],
            1
        );
        assert_eq!(fs::read_dir(&copies).unwrap().count(), 1);
        let elsewhere = scratch.0.join("s2.jsonl");
        assert_eq!(backups_of(&elsewhere), None);
    }

    /// rewind-conversation-120x40.json: the turns a restore removed stay in the file, and a
    /// reopened Session does not read them.
    #[test]
    fn reopening_reads_only_the_records_that_lead_to_the_last_one() {
        let scratch = Scratch::new("rewind-chain");
        let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
        let mut writer = Writer::create(journal, Path::new(r"D:\w\ws"), Entrypoint::Shell);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "anthropic::example".into(),
        };
        let reply = |text: &str| {
            Record::Message(Message::AssistantBlocks(vec![Content::Text(text.into())]))
        };
        for record in [
            submit("Alpha."),
            reply("One."),
            submit("Bravo."),
            reply("Two."),
        ] {
            writer.append(&record).unwrap();
        }
        writer.rewind(1);
        for record in [submit("Charlie."), reply("Three.")] {
            writer.append(&record).unwrap();
        }
        drop(writer);
        assert_eq!(
            records(&scratch),
            [
                submit("Alpha."),
                reply("One."),
                submit("Charlie."),
                reply("Three.")
            ]
        );
    }

    fn records(scratch: &Scratch) -> Vec<Record> {
        let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
        Writer::open(journal, Path::new("ws"), Entrypoint::Print)
            .map(|(_, records)| records)
            .unwrap()
    }

    fn writer(scratch: &Scratch) -> Writer {
        let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
        Writer::create(journal, Path::new(r"D:\w\ws"), Entrypoint::Print)
    }

    #[test]
    fn only_the_forking_prompt_shares_the_copied_prompt_id() {
        let scratch = Scratch::new("fork-prompt-id");
        let mut writer = writer(&scratch);
        let mut parent = Map::new();
        parent.insert("type".into(), json!("user"));
        parent.insert("uuid".into(), json!("parent-prompt"));
        parent.insert("recipient".into(), json!("legacy-binding"));
        writer.stage_fork(vec![parent], "parent");
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "anthropic::example".into(),
        };
        for record in [
            Record::Message(Message::UserBlocks(vec![Content::ToolResult(
                ToolResult::unknown("before-first-prompt"),
            )])),
            submit("Forking prompt"),
            Record::Message(Message::UserBlocks(vec![Content::ToolResult(
                ToolResult::unknown("within-first-turn"),
            )])),
            submit("Later prompt"),
        ] {
            writer.append(&record).unwrap();
        }
        let bytes = fs::read(&writer.journal).unwrap();
        let records: Vec<_> = bytes
            .split(|b| *b == b'\n')
            .filter_map(checked_object)
            .collect();
        assert_eq!(records.len(), 5);
        let stamp = records[0]["promptId"].as_str().unwrap();
        assert!(!records[0].contains_key("recipient"));
        assert_eq!(records[2]["promptId"], stamp);
        for at in [1, 3, 4] {
            assert!(!records[at].contains_key("promptId"), "{:?}", records[at]);
        }
    }

    #[test]
    fn removing_a_task_whose_file_is_gone_is_not_an_error() {
        let scratch = Scratch::new("task-remove-missing");
        let writer = writer(&scratch);
        let task = |status: &str| json!({"id":"1","status":status});
        writer.save_task(&task("deleted"), false).unwrap();
        writer.save_task(&task("pending"), true).unwrap();
        writer.save_task(&task("deleted"), false).unwrap();
        writer.save_task(&task("deleted"), false).unwrap();
        fs::create_dir_all(scratch.0.join("tasks/s1/1.json")).unwrap();
        assert!(writer.save_task(&task("deleted"), false).is_err());
    }

    #[test]
    fn failed_turn_record_closes_only_the_marked_tail() {
        let first = prompt("A");
        assert_eq!(
            journal::reopen(vec![first.clone()]).repairs,
            [Record::NoResponse]
        );
        let error = json!({"type":"turn-error","text":"API Error: 400 bad",
                           "status":400,"errorType":"invalid_request_error"});
        let failure = record_from(error.as_object().unwrap()).expect("a failed Turn");
        assert_eq!(
            failure,
            Record::TurnError {
                text: "API Error: 400 bad".into(),
                status: Some(400),
                kind: Some("invalid_request_error".into()),
            }
        );
        let scratch = Scratch::new("failed-turn");
        let mut writer = writer(&scratch);
        writer.append(&first).unwrap();
        writer.append(&failure).unwrap();
        drop(writer);
        let reopened = journal::reopen(records(&scratch));
        assert_eq!(reopened.records, [first, failure]);
        assert_eq!(reopened.history, [Message::User("A".into())]);
        assert!(reopened.repairs.is_empty());
    }

    /// A Bash call that started a background command keeps the start's object as its
    /// toolUseResult beside its result text (fixtures/background/bg-start-1-print.json,
    /// expected.journal). A Session written so, and one written before, whose record has no such
    /// member, give the same records back: reopened, read as `-c` and `--resume` find it, rewound
    /// to its first prompt, and forked, whose copy keeps the object as written.
    #[test]
    fn a_background_start_reads_back_with_or_without_its_object() {
        let started = "Command running in background with ID: b1. Output is being written to: \
                       D:\\t\\b1.output. You will be notified when it completes. To check interim \
                       output, use Read on that file path.";
        let mut input = Map::new();
        input.insert("command".into(), json!("sleep 3"));
        input.insert("run_in_background".into(), json!(true));
        let reply = |text: &str| {
            Record::Message(Message::AssistantBlocks(vec![Content::Text(text.into())]))
        };
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "anthropic::example".into(),
        };
        let result = Record::Message(Message::UserBlocks(vec![Content::ToolResult(
            ToolResult::ran("t1", started, Some(false)),
        )]));
        let written = vec![
            submit("Start it."),
            Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(ToolUse {
                id: "t1".into(),
                name: "Bash".into(),
                input,
            })])),
            result.clone(),
            reply("Started."),
            submit("And then?"),
            reply("Done."),
        ];
        let used = json!({"stdout":"","stderr":"","interrupted":false,"isImage":false,
            "noOutputExpected":false,"backgroundTaskId":"b1","backgroundOutputPath":"D:\\t\\b1.output"});
        for (id, object) in [("before", None), ("after", Some(used))] {
            let scratch = Scratch::new(&format!("background-start-{id}"));
            let store = mode_store(&scratch);
            let mut journal = store.create(id);
            for record in &written {
                match (&object, record == &result) {
                    (Some(used), true) => journal
                        .append_tool(record, ToolRecord::Background(used.clone()))
                        .unwrap(),
                    _ => journal.append(record).unwrap(),
                }
            }
            drop(journal);
            let kept = |file: &Path| {
                let text = fs::read_to_string(file).unwrap();
                text.lines()
                    .filter_map(checked)
                    .map(|body| serde_json::from_str::<Value>(&body).unwrap())
                    .find_map(|record| record.get("toolUseResult").cloned())
            };
            let saved = store.find(id).unwrap();
            assert_eq!(kept(&saved.location), object, "{id}");
            assert_eq!(store.read(&saved).records, written, "{id}");
            let (mut journal, reopened) = store.open(&saved).unwrap();
            assert_eq!(reopened.records, written, "{id}");
            let rewound = journal.rewind(1).unwrap();
            assert_eq!(rewound.records, written[..4], "{id}");
            drop(journal);
            let mut fork = store.fork(&saved, "fork", true).unwrap();
            assert_eq!(fork.reopened.records, written, "{id}");
            fork.recorder
                .message(&Message::User("Next.".into()))
                .unwrap();
            drop(fork);
            let forked = store.find("fork").unwrap();
            assert_eq!(kept(&forked.location), object, "{id}");
            let (_, reopened) = store.open(&forked).unwrap();
            assert_eq!(reopened.records[..written.len()], written, "{id}");
        }
    }

    /// Every kind of record is read back as written, each line ending with the checksum of the
    /// record before it, and each record's parent the record before it.
    #[test]
    fn records_round_trip_with_their_checksums() {
        let scratch = Scratch::new("journal-round-trip");
        let mut input = Map::new();
        input.insert("command".into(), json!("echo é"));
        let attached = |path: &str, reading| Attachment {
            path: path.into(),
            reading,
            numbered: "2\tb".into(),
        };
        let written = vec![
            Record::Message(Message::Attached(vec![
                attached(r"D:\w\ws\a.txt", Reading::Whole),
                attached(
                    r"D:\w\ws\b.txt",
                    Reading::Lines {
                        offset: 2.into(),
                        limit: 1.into(),
                    },
                ),
                attached(
                    r"D:\w\ws\c.txt",
                    Reading::Lines {
                        offset: Count(1e21),
                        limit: Count(f64::INFINITY),
                    },
                ),
                attached(r"D:\w\ws\src", Reading::Folder),
            ])),
            prompt("First prompt."),
            Record::Message(Message::AssistantBlocks(vec![
                Content::Thinking {
                    thinking: "Hmm.".into(),
                    signature: "sig".into(),
                    origin: Some(["anthropic".into(), "work".into()]),
                },
                Content::Text("Running it.".into()),
                Content::ToolUse(ToolUse {
                    id: "t1".into(),
                    name: "Bash".into(),
                    input,
                }),
            ])),
            Record::Message(Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::ran("t1", "é\n", Some(false))),
                Content::ToolResult(ToolResult::ran("t2", "Written.", None)),
                Content::ToolResult(ToolResult::not_run("t3", "No.")),
                Content::ToolResult(ToolResult::unknown("t4")),
                Content::Text("[Request interrupted by user for tool use]\n".into()),
            ])),
            Record::Message(Message::System("Directories added.".into())),
            Record::Title("Alpha title".into()),
            Record::Prompt {
                message: Message::User("Second prompt.".into()),
                model: "anthropic::claude-opus-5-5".into(),
            },
            Record::NoResponse,
            Record::TurnError {
                text: "Connection error".into(),
                status: None,
                kind: None,
            },
            Record::TurnEnded {
                elapsed_ms: 1234,
                clock: "1:02 PM".into(),
            },
        ];
        let mut writer = writer(&scratch);
        for record in &written {
            writer.append(record).unwrap();
        }
        drop(writer);
        assert_eq!(records(&scratch), written);
        let text = fs::read_to_string(scratch.0.join("projects/ws/s1.jsonl")).unwrap();
        let mut parent = Value::Null;
        for line in text.lines() {
            let body = checked(line).expect("a valid checksum");
            let record: Value = serde_json::from_str(&body).unwrap();
            assert_eq!(record["sessionId"], "s1");
            assert_eq!(record["parentUuid"], parent);
            assert_eq!(record["entrypoint"], "sdk-cli");
            assert_eq!(record["cwd"], r"D:\w\ws");
            parent = record["uuid"].clone();
        }
        assert!(text.ends_with('\n') && !text.contains('\r'));
        assert!(
            !scratch.0.join("projects/ws/s1.lock").exists(),
            "the lock goes with its writer"
        );
    }

    /// A line cut in the middle, with or without a garbage tail, is skipped and kept; the next
    /// record ends it with an LF first, and the record after the tear follows the last whole
    /// record.
    #[test]
    fn a_torn_or_garbage_line_is_skipped_and_the_next_append_ends_it_first() {
        for garbage in [false, true] {
            let scratch = Scratch::new("journal-torn");
            let mut writer = writer(&scratch);
            writer.append(&prompt("First prompt.")).unwrap();
            writer
                .append(&Record::Message(Message::Assistant("Reply one.".into())))
                .unwrap();
            drop(writer);
            let journal = scratch.0.join("projects/ws/s1.jsonl");
            let text = fs::read_to_string(&journal).unwrap();
            let (first, second) = text.trim_end().split_once('\n').unwrap();
            let mut torn = format!("{first}\n").into_bytes();
            torn.extend_from_slice(&second.as_bytes()[..second.len() / 2]);
            if garbage {
                torn.extend_from_slice(&[0; 32]);
                torn.extend_from_slice(b"#garbage tail, not JSON#");
            }
            fs::write(&journal, &torn).unwrap();
            let (mut reopened, kept) =
                Writer::open(journal.clone(), Path::new("ws"), Entrypoint::Print).unwrap();
            assert_eq!(kept, [prompt("First prompt.")]);
            reopened.append(&Record::NoResponse).unwrap();
            drop(reopened);
            let bytes = fs::read(&journal).unwrap();
            assert!(bytes.starts_with(&torn));
            assert_eq!(bytes[torn.len()], b'\n');
            let appended = std::str::from_utf8(&bytes[torn.len() + 1..]).unwrap();
            let record: Value =
                serde_json::from_str(&checked(appended.trim_end()).unwrap()).unwrap();
            let first: Value = serde_json::from_str(&checked(first).unwrap()).unwrap();
            assert_eq!(record["parentUuid"], first["uuid"]);
            assert_eq!(
                records(&scratch),
                [prompt("First prompt."), Record::NoResponse]
            );
        }
    }

    /// ADR 0010's fence: once the lock names another writer, as a handoff or a takeover leaves
    /// it, this writer cannot append and the journal stays as it was.
    #[test]
    fn a_stale_writer_cannot_append_after_a_handoff() {
        let scratch = Scratch::new("journal-stale");
        let mut writer = writer(&scratch);
        writer.append(&prompt("First prompt.")).unwrap();
        let journal = scratch.0.join("projects/ws/s1.jsonl");
        let lock = scratch.0.join("projects/ws/s1.lock");
        let before = fs::read(&journal).unwrap();
        let pid = std::process::id();
        let handed = json!({"pid": pid, "started": process::started(pid), "nonce": "other"});
        fs::write(&lock, handed.to_string()).unwrap();
        assert_eq!(
            writer.append(&prompt("Second prompt.")),
            Err(NOT_OWNER.to_owned())
        );
        assert_eq!(fs::read(&journal).unwrap(), before);
        drop(writer);
        assert!(lock.exists(), "a stale writer leaves the new owner's lock");
    }

    /// A live owner keeps its journal; a lock whose process is gone, or whose process id now names
    /// a process started at another time, is taken over.
    #[test]
    fn a_live_owner_keeps_the_session_and_a_dead_ones_lock_is_taken_over() {
        let scratch = Scratch::new("journal-owner");
        let mut first = writer(&scratch);
        first.append(&prompt("First prompt.")).unwrap();
        let journal = scratch.0.join("projects/ws/s1.jsonl");
        let lock = scratch.0.join("projects/ws/s1.lock");
        match Writer::open(journal.clone(), Path::new("ws"), Entrypoint::Print) {
            Err(OpenError::InUse(pid)) => assert_eq!(pid, std::process::id()),
            other => panic!("not refused: {:?}", other.map(|(_, records)| records)),
        }
        drop(first);
        assert!(!lock.exists());
        // A process that has exited.
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let gone = child.id();
        child.wait().unwrap();
        drop(child);
        fs::write(
            &lock,
            json!({"pid": gone, "started": 1, "nonce": "dead"}).to_string(),
        )
        .unwrap();
        let (taken, kept) =
            Writer::open(journal.clone(), Path::new("ws"), Entrypoint::Print).unwrap();
        assert_eq!(kept, [prompt("First prompt.")]);
        assert!(taken.holds());
        drop(taken);
        assert!(!lock.exists());
        // This process's id with another start time: the id was reused.
        let pid = std::process::id();
        fs::write(
            &lock,
            json!({"pid": pid, "started": process::started(pid).unwrap() + 1, "nonce": "old"})
                .to_string(),
        )
        .unwrap();
        let (taken, _) = Writer::open(journal, Path::new("ws"), Entrypoint::Print).unwrap();
        assert!(taken.holds());
    }

    #[test]
    fn the_project_key_replaces_every_character_outside_ascii_letters_and_digits() {
        assert_eq!(project_key(Path::new(r"D:\probe\ws-a")), "D--probe-ws-a");
        assert_eq!(
            project_key(Path::new(r"D:\é ü\x_y.z")),
            "D------x-y-z",
            "one '-' for each character, whatever its UTF-8 length"
        );
        let long = format!(r"D:\{}", "a".repeat(250));
        let key = project_key(Path::new(&long));
        assert!(key.starts_with(&format!("D--{}", "a".repeat(197))));
        assert_eq!(&key[200..201], "-");
        assert!(key[201..].chars().all(|c| c.is_ascii_alphanumeric()));
        assert_ne!(key, project_key(Path::new(&format!("{long}b"))));
    }

    /// A project's journals are listed modified last first; `--continue` takes the one modified
    /// last, of the shell's Sessions only when asked; `--resume` finds a journal in any project.
    #[test]
    fn the_newest_journal_of_a_project_and_a_journal_by_id_are_found() {
        let scratch = Scratch::new("journal-find");
        let data = &scratch.0;
        let workspace = Path::new(r"D:\w\ws");
        let mut print = Writer::create(path(data, workspace, "p1"), workspace, Entrypoint::Print);
        print.append(&prompt("Print.")).unwrap();
        drop(print);
        thread::sleep(Duration::from_millis(30));
        let mut shell = Writer::create(path(data, workspace, "s1"), workspace, Entrypoint::Shell);
        shell.append(&prompt("Shell.")).unwrap();
        drop(shell);
        thread::sleep(Duration::from_millis(30));
        let mut later = Writer::create(path(data, workspace, "p2"), workspace, Entrypoint::Print);
        later.append(&prompt("Later.")).unwrap();
        drop(later);
        let listed: Vec<String> = list(data, workspace)
            .into_iter()
            .map(|saved| saved.id)
            .collect();
        assert_eq!(listed, ["p2", "s1", "p1"]);
        let newest = |only| latest(data, workspace, only).map(|saved| saved.location);
        assert_eq!(newest(None), Some(path(data, workspace, "p2")));
        assert_eq!(
            newest(Some(Entrypoint::Shell)),
            Some(path(data, workspace, "s1"))
        );
        assert!(list(data, Path::new(r"D:\w\other")).is_empty());
        assert!(latest(data, Path::new(r"D:\w\other"), None).is_none());
        assert_eq!(find(data, "s1"), Some(path(data, workspace, "s1")));
        assert_eq!(find(data, "s9"), None);
        assert_eq!(session_of(&path(data, workspace, "s1")), "s1");
    }

    /// A refused call's decision members (session::Refused) are additions to its result's
    /// record and nothing else: the line is the plain line plus toolDenialKind and
    /// permissionDecision. A Session with them reopens, resumes, rewinds and forks as the same
    /// Session written before them, which still opens unchanged.
    #[test]
    fn refusal_members_keep_a_session_readable() {
        let kinds = [
            Refused::Unanswered,
            Refused::SafetyCheck,
            Refused::HookBlocked,
            Refused::HookAsked,
        ];
        let scratch = Scratch::new("refusal-members");
        let store = mode_store(&scratch);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "p::m".into(),
        };
        let write = |id: &str, members: bool| {
            let mut journal = store.create(id);
            for (turn, text) in ["First.", "Second."].into_iter().enumerate() {
                journal.append(&submit(text)).unwrap();
                for (i, &kind) in kinds.iter().enumerate() {
                    let call = format!("t{turn}{i}");
                    let tool = Content::ToolUse(ToolUse {
                        id: call.clone(),
                        name: "Bash".into(),
                        input: Map::new(),
                    });
                    journal
                        .append(&Record::Message(Message::AssistantBlocks(vec![tool])))
                        .unwrap();
                    let refused = ToolResult::not_run(&call, "Refused.");
                    let result =
                        Record::Message(Message::UserBlocks(vec![Content::ToolResult(refused)]));
                    match members {
                        true => journal.append_tool(&result, ToolRecord::Refused(kind)),
                        false => journal.append(&result),
                    }
                    .unwrap();
                }
                let done = Message::Assistant("Done.".into());
                journal.append(&Record::Message(done)).unwrap();
            }
            store.find(id).unwrap()
        };
        let with = write("with", true);
        let before = write("before", false);
        let result_lines = |saved: &Saved| -> Vec<String> {
            let text = fs::read_to_string(&saved.location).unwrap();
            text.lines()
                .filter(|line| line.contains(r#""type":"tool_result""#))
                .map(str::to_owned)
                .collect()
        };
        let (new, old) = (result_lines(&with), result_lines(&before));
        assert_eq!((new.len(), old.len()), (2 * kinds.len(), 2 * kinds.len()));
        for ((new, old), &kind) in new.iter().zip(&old).zip(kinds.iter().cycle()) {
            let mut object = checked_object(new.as_bytes()).unwrap();
            let plain = checked_object(old.as_bytes()).unwrap();
            assert!(!plain.contains_key("toolDenialKind"));
            assert!(!plain.contains_key("permissionDecision"));
            let (denial, decision) = refusal_members(kind);
            assert_eq!(object.shift_remove("toolDenialKind"), Some(json!(denial)));
            assert_eq!(object.shift_remove("permissionDecision"), Some(decision));
            // Byte for byte the plain line once that line's own identity is put in.
            for key in ["uuid", "parentUuid", "sessionId", "timestamp"] {
                object.insert(key.into(), plain[key].clone());
            }
            assert_eq!(&with_checksum(object), old);
        }
        let read = |saved: &Saved| {
            let (journal, reopened) = store.open(saved).unwrap();
            drop(journal);
            (reopened.records, reopened.history, reopened.repairs)
        };
        assert_eq!(read(&with), read(&before));
        let refused = |records: &[Record]| {
            let result = |r: &&Record| {
                matches!(r, Record::Message(Message::UserBlocks(b))
                    if matches!(b.as_slice(), [Content::ToolResult(_)]))
            };
            records.iter().filter(result).count()
        };
        assert_eq!(refused(&read(&with).0), 2 * kinds.len());
        // Rewind to the first prompt, then resume with another.
        let rewound = [&with, &before].map(|saved| {
            let (mut journal, _) = store.open(saved).unwrap();
            let kept = journal.rewind(1).unwrap();
            journal.append(&submit("Again.")).unwrap();
            (kept.records, kept.history)
        });
        assert_eq!(rewound[0], rewound[1]);
        assert_eq!(refused(&rewound[0].0), kinds.len());
        assert_eq!(read(&with), read(&before));
        let (records, _, _) = read(&with);
        assert_eq!(records.last(), Some(&submit("Again.")));
        // A fork copies the members with the records and reads as the plain fork.
        let fork = |saved: &Saved, id: &str| {
            let mut child = store.fork(saved, id, true).unwrap();
            let reopened = child.reopened.clone();
            child.recorder.command("/help", &[]).unwrap();
            drop(child);
            (reopened.records, reopened.history)
        };
        assert_eq!(fork(&with, "with-fork"), fork(&before, "before-fork"));
        let with_fork = store.find("with-fork").unwrap();
        let before_fork = store.find("before-fork").unwrap();
        assert_eq!(read(&with_fork), read(&before_fork));
        let copied = result_lines(&with_fork);
        assert!(!copied.is_empty());
        assert!(copied
            .iter()
            .all(|line| line.contains(r#""toolDenialKind""#)));
        assert!(result_lines(&before_fork)
            .iter()
            .all(|line| !line.contains(r#""toolDenialKind""#)));
    }
}
