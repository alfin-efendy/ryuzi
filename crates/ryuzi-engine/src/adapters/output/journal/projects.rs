//! Where the profile keeps its Sessions: the journal paths under `{data}/projects/{projectKey}/`,
//! their listing, the resume picker's choices, and the Projects store that creates, finds,
//! opens and forks them.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::Value;

use super::decode::{checked_object, decode_records, decode_through, preview_record};
use super::record::checked;
use super::{stays, OpenError, Writer};
use crate::application::session::{
    Choice, Journal, Opened, Recorder, Refusal, Saved, Store, Unopened, Unsaved,
};
use crate::domain::journal::{self, Record, Reopened};
use crate::domain::worktree::resuming::Stay;

/// The longest a project key keeps of its path before the hash is added.
const KEY_LIMIT: usize = 200;

/// Who writes a Session: print mode or the shell, which the comparator records as the
/// entrypoints `sdk-cli` and `cli`. Interactive `--continue` opens only the shell's Sessions
/// (fixtures/sessions/resume-picker-and-continue-120x40.json, printSessionsOnly).
pub use crate::domain::session::Entrypoint;

impl Entrypoint {
    pub fn name(self) -> &'static str {
        match self {
            Entrypoint::Print => "sdk-cli",
            Entrypoint::Shell => "cli",
        }
    }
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
    results_of(&path(data, workspace, session))
}

/// The same folder of the Session that keeps `journal`, beside it.
pub fn results_of(journal: &Path) -> PathBuf {
    journal.with_extension("").join("tool-results")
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
/// given. A Session in a worktree elsewhere is no Session of `workspace`
/// (fixtures/background/worktree-resume-print.json, print-continue).
pub fn latest(data: &Path, workspace: &Path, only: Option<Entrypoint>) -> Option<Saved> {
    list(data, workspace).into_iter().find(|saved| {
        only.is_none_or(|only| entrypoint(&saved.location) == Some(only))
            && worktree(saved).is_none_or(|stay| stay.path == workspace)
    })
}

/// The worktree the Session `saved` was last in, by its journal.
fn worktree(saved: &Saved) -> Option<Stay> {
    stays::last(&fs::read(&saved.location).ok()?, &saved.id)
}

/// What the store says of the journal at `journal`, from its metadata alone; `None` when it is no
/// file.
pub(super) fn saved(journal: &Path) -> Option<Saved> {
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
        let decoded = decode_through(&bytes, None, |_, _, _| {}, preview_record, None);
        let mut reopened = journal::reopen(decoded.records);
        reopened.results = decoded.results;
        Ok(reopened)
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
pub(super) fn same_folder(recorded: &str, workspace: &Path) -> bool {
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
                reopened.context_anchor = writer.saved_context;
                reopened.results = std::mem::take(&mut writer.saved_results);
                reopened.recipient = writer.recipient.take();
                reopened.id = Some(saved.id.clone());
                reopened.worktree.clone_from(&writer.stay);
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
        reopened.context_anchor = decoded.context_anchor;
        reopened.results = decoded.results;
        reopened.recipient = decoded.recipient;
        reopened.id = Some(saved.id.clone());
        reopened.worktree = stays::last(&bytes, &saved.id);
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
        reopened.context_anchor = decoded.context_anchor;
        reopened.results = decoded.results;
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
pub(super) fn backups_of(journal: &Path) -> Option<PathBuf> {
    Some(
        profile_of(journal)?
            .join("file-history")
            .join(session_of(journal)),
    )
}

pub(super) fn profile_of(journal: &Path) -> Option<&Path> {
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

#[cfg(test)]
mod tests {
    use super::super::tests::prompt;
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use std::thread;
    use std::time::Duration;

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

    #[test]
    fn both_entrypoints_keep_tool_results_beside_the_writing_journal() {
        let scratch = Scratch::new("journal-tool-results");
        let data = &scratch.0;
        let workspace = Path::new("work");
        let expected = data.join("projects/work/child/tool-results");
        assert_eq!(tool_results(data, workspace, "child"), expected);
        for entrypoint in [Entrypoint::Print, Entrypoint::Shell] {
            let writer = Writer::create(path(data, workspace, "child"), workspace, entrypoint);
            let recorder = Recorder::new(Box::new(writer));
            assert_eq!(recorder.tool_results().as_ref(), Some(&expected));
        }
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

    const OLD_TRIGGER: &str = "0c0c0c0c-0000-4000-8000-000000000001";

    /// A shell Session with an automatic, a manual and a rewind summary boundary.
    fn compacted_session(store: &Projects) {
        use crate::application::session::MessageDetail;
        use crate::domain::action::Content;
        use crate::domain::journal::RewindSummary;
        use crate::domain::session::Message;
        let journal = path(&store.data, &store.workspace, OLD_TRIGGER);
        let mut writer = Writer::create(journal, &store.workspace, Entrypoint::Shell);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "test".into(),
        };
        let reply = |text: &str| {
            Record::Message(Message::AssistantBlocks(vec![Content::Text(text.into())]))
        };
        let usage = MessageDetail::Reply(crate::domain::turn::ContextUsage {
            input_tokens: 40,
            output_tokens: 2,
            ..Default::default()
        });
        let summary = |text: &str| Record::Message(Message::Summary(text.into()));
        writer.append(&submit("A")).unwrap();
        writer.append_message(&reply("One"), usage).unwrap();
        writer
            .append_message(
                &summary("Automatic summary."),
                MessageDetail::AutomaticCompaction,
            )
            .unwrap();
        writer.append(&submit("B")).unwrap();
        writer.append_message(&reply("Two"), usage).unwrap();
        writer.append(&summary("Manual summary.")).unwrap();
        writer.append(&submit("C")).unwrap();
        writer.append_message(&reply("Three"), usage).unwrap();
        writer
            .append(&Record::RewindSummary(RewindSummary {
                cut: Some(6),
                omitted: Vec::new(),
                before: true,
                count: Some(2),
                context: String::new(),
                summary: "Up to C.".into(),
            }))
            .unwrap();
        writer.append(&submit("D")).unwrap();
        writer.append_message(&reply("Four"), usage).unwrap();
    }

    /// The summaries a reader kept, in order.
    fn summaries(reopened: &Reopened) -> Vec<&str> {
        use crate::domain::session::Message;
        reopened
            .records
            .iter()
            .filter_map(|record| match record {
                Record::Message(Message::Summary(text)) => Some(text.as_str()),
                Record::RewindSummary(boundary) => Some(boundary.summary.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Sessions saved before the boundary nested its trigger under `compactMetadata` carry it at
    /// the top level. `read` gives the same result for the Session in either form.
    fn reads_the_old_trigger_alike<T: PartialEq + std::fmt::Debug>(
        name: &str,
        read: impl Fn(&Projects, &str) -> T,
    ) -> T {
        let scratch = Scratch::new(name);
        let store = super::super::tests::mode_store(&scratch);
        compacted_session(&store);
        let nested = read(&store, "0c0c0c0c-0000-4000-8000-000000000002");
        let journal = path(&store.data, &store.workspace, OLD_TRIGGER);
        let mut moved = 0;
        let old: String = fs::read_to_string(&journal)
            .unwrap()
            .lines()
            .map(|line| match checked_object(line.as_bytes()) {
                Some(row) if row.get("subtype").is_some_and(|s| s == "compact_boundary") => {
                    moved += 1;
                    let row = row
                        .into_iter()
                        .map(|(key, value)| match key.as_str() {
                            "compactMetadata" => ("trigger".to_owned(), value["trigger"].clone()),
                            _ => (key, value),
                        })
                        .collect();
                    format!("{}\n", super::super::record::with_checksum(row))
                }
                _ => format!("{line}\n"),
            })
            .collect();
        assert_eq!(
            moved, 3,
            "every boundary moves its trigger to the top level"
        );
        assert!(!old.contains("compactMetadata"));
        fs::write(&journal, old).unwrap();
        assert_eq!(read(&store, "0c0c0c0c-0000-4000-8000-000000000003"), nested);
        nested
    }

    /// `--resume <id>` and `--continue` in the shell, and `--resume` of print mode without
    /// persistence, which only reads.
    #[test]
    fn resume_and_continue_open_a_session_with_the_old_trigger() {
        use crate::application::session::{open, Reopen};
        let cases = [
            (Reopen::Resume(OLD_TRIGGER.into()), Entrypoint::Shell, true),
            (Reopen::Continue, Entrypoint::Shell, true),
            (Reopen::Resume(OLD_TRIGGER.into()), Entrypoint::Print, false),
        ];
        for (at, (reopen, entrypoint, persist)) in cases.into_iter().enumerate() {
            let reopened =
                reads_the_old_trigger_alike(&format!("old-trigger-open-{at}"), |store, _| {
                    open(Some(store), &reopen, entrypoint, persist, || unreachable!())
                        .unwrap()
                        .reopened
                });
            assert_eq!(
                summaries(&reopened),
                ["Automatic summary.", "Manual summary.", "Up to C."],
                "{reopen:?}"
            );
        }
    }

    #[test]
    fn a_fork_opens_a_session_with_the_old_trigger() {
        use crate::application::session::{open, Reopen};
        let reopened = reads_the_old_trigger_alike("old-trigger-fork", |store, child| {
            let fork = Reopen::Fork {
                source: Box::new(Reopen::Resume(OLD_TRIGGER.into())),
                id: Some(child.into()),
            };
            open(
                Some(store),
                &fork,
                Entrypoint::Shell,
                true,
                || unreachable!(),
            )
            .unwrap()
            .reopened
        });
        assert_eq!(
            summaries(&reopened),
            ["Automatic summary.", "Manual summary.", "Up to C."]
        );
    }

    /// The resume picker's list and its preview.
    #[test]
    fn the_session_list_shows_a_session_with_the_old_trigger() {
        let (listed, preview) = reads_the_old_trigger_alike("old-trigger-list", |store, _| {
            let listed: Vec<(String, String)> = store
                .picker_pages()
                .flatten()
                .map(|choice| (choice.saved.id, choice.name))
                .collect();
            (listed, store.preview(&store.list()[0]).unwrap())
        });
        assert_eq!(listed, [(OLD_TRIGGER.to_owned(), "D".to_owned())]);
        assert_eq!(
            summaries(&preview),
            ["Automatic summary.", "Manual summary.", "Up to C."]
        );
    }

    /// `/rewind` to C: the Turns before C stay, and the summary placed up to C comes back.
    #[test]
    fn rewind_opens_a_session_with_the_old_trigger() {
        let restored = reads_the_old_trigger_alike("old-trigger-rewind", |store, _| {
            let journal = path(&store.data, &store.workspace, OLD_TRIGGER);
            let (mut writer, _) =
                Writer::open(journal, &store.workspace, Entrypoint::Shell).unwrap();
            // Checkpoints: A, the automatic summary, B, the manual summary, C, D.
            writer.rewind(4).unwrap()
        });
        assert_eq!(
            summaries(&restored),
            ["Automatic summary.", "Manual summary.", "Up to C."]
        );
        assert!(matches!(
            restored.repairs.as_slice(),
            [Record::RewindSummary(boundary)] if boundary.summary == "Up to C."
        ));
    }
}
