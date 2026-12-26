//! The Writer of a Session journal: opening, forking, record construction and appending.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::super::{files, history, process};
use super::decode::decode_records;
use super::encode::{encode_review, encode_tool};
use super::owner_lock::{acquire, owner, LOCK_FILLING, NOT_OWNER};
use super::projects::{backups_of, profile_of};
use super::record::{blocks_json, record_from, with_checksum, API_ERROR};
use super::{backups, session_of, stays, Entrypoint, OpenError};
use crate::application::session::{MessageDetail, ToolRecord};
use crate::domain::action::Content;
use crate::domain::context::{Count, Reading};
use crate::domain::journal::{
    self, KeptResults, ModeOrigin, Record, Reopened, SavedMode, NO_RESPONSE,
};
use crate::domain::permission::Mode;
use crate::domain::retry::Retrying;
use crate::domain::session::{ContextAnchor, Message};
use crate::domain::turn::{Connection, TurnError};
use crate::domain::worktree::resuming::Stay;

/// The Model a reply the reopened Session wrote itself names, as the comparator's synthetic reply
/// does.
pub(super) const SYNTHETIC: &str = "<synthetic>";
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

/// The writer of one Session's journal.
pub struct Writer {
    pub(super) saved_mode: Option<SavedMode>,
    pub(super) saved_context: ContextAnchor,
    /// What the journal keeps of the calls' results beside their records.
    pub(super) saved_results: KeptResults,
    /// Last value and journal mark, including transitions that cannot restore.
    pub(super) last_mode: Option<(Mode, ModeOrigin)>,
    /// Common recipient of every valid record. A mixed or unbound history has none.
    pub recipient: Option<String>,
    /// Keep the journal's shell marker when print resumes it by title.
    shell_binding: bool,
    pub(super) journal: PathBuf,
    pub(super) lock: PathBuf,
    pub(super) session: String,
    pub(super) cwd: String,
    branch: Option<String>,
    pub(super) entrypoint: Entrypoint,
    nonce: String,
    /// Whether this writer took the lock.
    pub(super) owned: bool,
    pub(super) resumed: bool,
    pub(super) backups: backups::Backups,
    pub(super) assistant: String,
    pub(super) prompt_parents: Vec<Option<String>>,
    /// Record positions on the active chain, in checkpoint order.
    pub(super) checkpoints: Vec<usize>,
    /// UUIDs in decoded record order, excluding file snapshots and metadata.
    pub(super) ids: Vec<String>,
    /// The next prompt's parent for restore precedes this attachment.
    pub(super) attached: bool,
    /// Relative tool paths refer to the working directory at the recorded prompt.
    pub(super) checkpoint_dirs: Vec<PathBuf>,
    pub(super) rewound: bool,
    /// The uuid of the last record, the next record's parent.
    pub(super) leaf: Option<String>,
    pub(super) last_parent: Option<String>,
    /// Whether the journal ends inside a line, which the next record ends first.
    open_line: bool,
    /// The parent's copied records, published together at the child's first write.
    fork: Option<Fork>,
    /// The forking invocation's prompt ID, shared by copied user records and the first prompt.
    prompt_id: Option<String>,
    /// The worktree the Session is in, and the one the journal says it is in.
    pub(super) stay: Option<Stay>,
    kept_stay: Option<Stay>,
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
            saved_context: ContextAnchor::default(),
            saved_results: KeptResults::new(),
            last_mode: None,
            recipient: None,
            shell_binding: entrypoint == Entrypoint::Shell,
            lock: journal.with_extension("lock"),
            session: session_of(&journal),
            cwd: cwd.to_string_lossy().into_owned(),
            branch: match entrypoint {
                Entrypoint::Shell => super::super::git::branch(cwd),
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
            last_parent: None,
            open_line: false,
            fork: None,
            prompt_id: None,
            stay: None,
            kept_stay: None,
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
        acquire(&writer.lock, &writer.nonce, LOCK_FILLING)?;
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
        writer.saved_context = decoded.context_anchor;
        writer.saved_results = decoded.results;
        writer.last_mode = decoded.last_mode;
        writer.shell_binding |= decoded
            .recipient
            .as_deref()
            .is_some_and(|r| r.starts_with("shell:"));
        writer.recipient = decoded.recipient;
        writer.leaf = decoded.leaf;
        writer.open_line = bytes.last().is_some_and(|byte| *byte != b'\n');
        writer.stay = stays::last(&bytes, &session);
        writer.kept_stay.clone_from(&writer.stay);
        Ok((writer, decoded.records))
    }

    /// Whether the lock still holds this writer's nonce.
    pub(super) fn holds(&self) -> bool {
        owner(&self.lock).is_some_and(|owner| owner.nonce == self.nonce)
    }

    pub(super) fn stage_fork(&mut self, copies: Vec<Map<String, Value>>, parent: &str) {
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

    /// Keeps a fork's copy now, taking the Session's lock as its first record would.
    pub(super) fn publish_copy(&mut self) -> io::Result<()> {
        if self.fork.is_some() {
            self.own_new()?;
            self.publish_fork()?;
        }
        Ok(())
    }

    /// Takes the calls that have no result out of the unwritten copy, with all of the reply they
    /// ended: a row left with nothing goes, and the rows after it follow its parent.
    pub(super) fn forget_unanswered_calls(&mut self) {
        let Some(fork) = &mut self.fork else {
            return;
        };
        let blocks = |row: &Map<String, Value>, kind: &str, id: &str| -> Vec<String> {
            let content = row
                .get("message")
                .and_then(|message| message["content"].as_array());
            (content.into_iter().flatten())
                .filter(|block| block["type"] == kind)
                .filter_map(|block| block[id].as_str().map(str::to_owned))
                .collect()
        };
        let answered: HashSet<String> = (fork.records.iter())
            .flat_map(|row| blocks(row, "tool_result", "tool_use_id"))
            .collect();
        // The last row a reply answers: a reply after it is the one that was cut off.
        let asked = fork.records.iter().rposition(|row| row["type"] == "user");
        let mut at = 0;
        // The rows that went, each with its parent.
        let mut gone: HashMap<String, Value> = HashMap::new();
        fork.records.retain_mut(|row| {
            let cut_off = asked.is_some_and(|asked| at > asked) && row["type"] == "assistant";
            at += 1;
            let parent = row.get("parentUuid").and_then(Value::as_str);
            if let Some(parent) = parent.and_then(|parent| gone.get(parent)).cloned() {
                row.insert("parentUuid".into(), parent);
            }
            if !cut_off {
                let calls = blocks(row, "tool_use", "id");
                if calls.iter().all(|call| answered.contains(call)) {
                    return true;
                }
                let Some(content) = row
                    .get_mut("message")
                    .and_then(|message| message["content"].as_array_mut())
                else {
                    return true;
                };
                content.retain(|block| {
                    block["type"] != "tool_use"
                        || block["id"].as_str().is_some_and(|id| answered.contains(id))
                });
                if !content.is_empty() {
                    return true;
                }
            }
            if let Some(id) = row.get("uuid").and_then(Value::as_str) {
                let parent = row.get("parentUuid").cloned().unwrap_or(Value::Null);
                gone.insert(id.to_owned(), parent);
            }
            false
        });
        self.ids.retain(|id| !gone.contains_key(id));
        while let Some(parent) = self.leaf.as_ref().and_then(|leaf| gone.get(leaf)) {
            self.leaf = parent.as_str().map(str::to_owned);
        }
    }

    pub(super) fn bind_recipient(&mut self, recipient: Option<&str>) {
        if let Some(fork) = &mut self.fork {
            fork.parent_recipient =
                recipient.map(|recipient| bound_recipient(recipient, &fork.parent));
        }
        self.recipient = recipient.map(|recipient| {
            let binding = bound_recipient(recipient, &self.session);
            if self.shell_binding {
                format!("shell:{binding}")
            } else {
                binding
            }
        });
    }

    pub(super) fn own_new(&mut self) -> io::Result<()> {
        if !self.owned {
            if let Some(project) = self.journal.parent() {
                fs::create_dir_all(project)?;
            }
            acquire(&self.lock, &self.nonce, LOCK_FILLING).map_err(|error| match error {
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
        detail: Option<MessageDetail>,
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
                    ("compactMetadata", json!({"trigger": "manual"})),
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
            Record::AiTitle(title) => ("ai-title", vec![("aiTitle", json!(title))]),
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
                    Message::Summary(summary) => {
                        let metadata = match detail {
                            Some(MessageDetail::Compaction(metadata)) => json!({
                                "trigger": metadata.trigger(),
                                "preTokens": metadata.pre_tokens,
                                "postTokens": metadata.post_tokens,
                                "cumulativeDroppedTokens": 0,
                                "durationMs": metadata.duration_ms,
                            }),
                            _ => {
                                json!({"trigger": if matches!(detail, Some(MessageDetail::AutomaticCompaction)) { "auto" } else { "manual" }})
                            }
                        };
                        (
                            "system",
                            vec![
                                ("subtype", json!("compact_boundary")),
                                ("compactMetadata", metadata),
                                ("summary", json!(summary)),
                            ],
                        )
                    }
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
                        if let Some(ToolRecord::Mcp(_, Some(result), true)) = &tool {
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
                    Message::AssistantBlocks(blocks) => {
                        let mut reply = message("assistant", blocks_json(blocks));
                        if let Some(MessageDetail::Reply(usage)) = detail {
                            reply["usage"] = json!({
                                "input_tokens": usage.input_tokens,
                                "output_tokens": usage.output_tokens,
                                "cache_creation_input_tokens": usage.cache_creation_input_tokens,
                                "cache_read_input_tokens": usage.cache_read_input_tokens,
                            });
                        }
                        ("assistant", vec![("message", reply)])
                    }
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
            Record::Notice(text) => (
                "system",
                vec![
                    ("subtype", json!("informational")),
                    ("content", json!(text)),
                    ("level", json!("warning")),
                ],
            ),
            // A subtype of its own: a build that does not know it passes over the row.
            Record::PicturesRemoved { notice, removal } => {
                let pictures = removal.pictures.iter();
                let pictures: Vec<Value> = pictures
                    .map(|key| json!({"length": key.length, "sha256": key.sha256}))
                    .collect();
                (
                    "system",
                    vec![
                        ("subtype", json!("pictures_removed")),
                        ("content", json!(notice)),
                        ("reason", json!(removal.reason)),
                        ("pictures", Value::Array(pictures)),
                    ],
                )
            }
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
        self.envelope(&mut object);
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

    /// The members every row names its Session, time, place and writer with.
    fn envelope(&self, object: &mut Map<String, Value>) {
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
    }

    /// A retry links the journal chain without taking a conversation record position.
    /// See print/retry-after-http-date-529-500.json and print/failures-json-and-stream-json.json.
    pub(super) fn write_api_error(&mut self, retrying: &Retrying) -> io::Result<()> {
        let (source, error) = match &retrying.error {
            TurnError::Answered(answer) => (
                "request_retry",
                json!({
                    "message": sdk_message(answer.status, &answer.body),
                    "status": answer.status,
                    "requestId": answer.request_id,
                    "formatted": format!("{} {}", answer.status, answer.message),
                    "connection": null,
                    "isNetworkDown": false,
                    "rateLimits": null,
                    "noResponse": null,
                }),
            ),
            TurnError::Cut | TurnError::Unreachable(Connection::Dropped) => (
                "connection_retry",
                json!({
                    "message": "Connection error.",
                    "formatted": "Connection dropped (ECONNRESET)",
                    "connection": {
                        "code": "ECONNRESET",
                        "message": "ECONNRESET: The socket connection was closed unexpectedly. \
                            For more information, pass `verbose: true` in the second argument to fetch()",
                        "isSSLError": false,
                    },
                    "isNetworkDown": false,
                    "rateLimits": null,
                    "noResponse": null,
                }),
            ),
            _ => return Ok(()),
        };
        self.own_new()?;
        self.publish_fork()?;
        let uuid = history::new_session_id();
        let mut object = Map::new();
        object.insert("parentUuid".into(), json!(self.leaf));
        self.envelope(&mut object);
        object.insert("type".into(), json!("system"));
        object.insert("subtype".into(), json!(API_ERROR));
        object.insert("level".into(), json!("error"));
        object.insert("error".into(), error);
        object.insert(
            "retryInMs".into(),
            json!(u64::try_from(retrying.delay.as_millis()).unwrap_or(u64::MAX)),
        );
        object.insert("retryAttempt".into(), json!(retrying.attempt));
        object.insert("maxRetries".into(), json!(retrying.max_retries));
        object.insert("source".into(), json!(source));
        object.insert("uuid".into(), json!(uuid));
        let mut bytes = Vec::new();
        if self.open_line {
            bytes.push(b'\n');
        }
        bytes.extend_from_slice(with_checksum(object).as_bytes());
        bytes.push(b'\n');
        self.append_bytes(&bytes)?;
        self.last_parent = self.leaf.replace(uuid);
        Ok(())
    }

    fn turn_parent(&self) -> Option<String> {
        self.ids
            .iter()
            .rev()
            .nth(usize::from(self.attached))
            .cloned()
    }

    /// Writes `tasks` to files of this Session's, taking its lock as its first record would.
    pub(super) fn copy_tasks(&mut self, tasks: &[Value]) -> io::Result<()> {
        self.own_new()?;
        // An ID names a file.
        let named = |task: &&Value| {
            let id = task["id"].as_str().unwrap_or_default();
            !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())
        };
        let mut tasks = tasks.iter().filter(named);
        tasks.try_for_each(|task| self.save_task(task, false))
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

    pub(super) fn write(
        &mut self,
        record: &Record,
        checkpoint: bool,
        mode: Option<Mode>,
        tool: Option<ToolRecord<'_>>,
        detail: Option<MessageDetail>,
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
            // The colour comes before the /color command that set it
            // (prompt-bar-colour-120x40.json, colorsSession).
            if let Some(color) = journal::colored(record) {
                metadata(
                    &mut bytes,
                    json!({"type":"agent-color","agentColor":color,"sessionId":self.session}),
                );
            }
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
                super::super::profile::replace(&dir.join("custom-title.json"), |file| {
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
            self.encode(record, &uuid, checkpoint, mode, tool, detail)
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
        // A Session launched into a worktree says so once the journal keeps something of it.
        if self.stay != self.kept_stay {
            metadata(&mut bytes, stays::row(&self.session, self.stay.as_ref()));
        }
        if let Err(error) = self.append_bytes(&bytes) {
            // The prompt was not recorded, so its snapshot is not one to go back to.
            self.backups.rewind(self.prompt_parents.len());
            return Err(error);
        }
        self.kept_stay.clone_from(&self.stay);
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
        self.last_parent = self.leaf.replace(uuid);
        if matches!(record, Record::Prompt { .. }) {
            self.prompt_id = None;
        }
        Ok(())
    }

    /// The Session is in the worktree of `stay` from now on, or in none. A journal that keeps
    /// nothing yet says so with its first record.
    pub(super) fn write_stay(&mut self, stay: Option<&Stay>) -> io::Result<()> {
        self.stay = stay.cloned();
        if !self.owned || self.fork.is_some() || self.stay == self.kept_stay {
            return Ok(());
        }
        self.own_new()?;
        let mut bytes = Vec::new();
        if self.open_line {
            bytes.push(b'\n');
        }
        metadata(&mut bytes, stays::row(&self.session, stay));
        self.append_bytes(&bytes)?;
        self.kept_stay.clone_from(&self.stay);
        Ok(())
    }

    pub(super) fn append_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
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

/// The message the comparator's API client gives an error `status` with `body`: the status, then
/// the body as compact JSON, or as it came when it is no JSON.
fn sdk_message(status: u16, body: &str) -> String {
    match serde_json::from_str::<Value>(body) {
        Ok(parsed) => format!("{status} {parsed}"),
        Err(_) => format!("{status} {body}"),
    }
}

/// Metadata has the journal checksum but no UUID or parent (rewind-backups-120x40.json).
pub(super) fn metadata(bytes: &mut Vec<u8>, record: Value) {
    let Value::Object(object) = record else {
        unreachable!()
    };
    bytes.extend_from_slice(with_checksum(object).as_bytes());
    bytes.push(b'\n');
}

#[cfg(test)]
mod tests {
    use super::super::{
        decode::checked_object,
        record::checked,
        tests::{prompt, records, writer},
    };
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::Journal;
    use crate::domain::action::ToolResult;

    /// A print run and the shell bind one account, endpoint and Session alike, and only the shell
    /// marks its records. A history both wrote stays bound, or every later resume asks before
    /// sending it where it already went; print mode still takes a shell history by title only.
    #[test]
    fn a_history_print_and_the_shell_wrote_keeps_one_recipient() {
        let scratch = Scratch::new("print-then-shell");
        let mut print = writer(&scratch);
        print.bind_recipient(Some("binding"));
        print.append(&prompt("From print.")).unwrap();
        let journal = print.journal.clone();
        drop(print);
        let open = |entrypoint| {
            let (writer, _) = Writer::open(journal.clone(), Path::new(r"D:\w\ws"), entrypoint)
                .unwrap_or_else(|_| panic!("the journal does not open"));
            writer
        };
        let mut shell = open(Entrypoint::Shell);
        assert_eq!(shell.recipient.as_deref(), Some("binding"));
        shell.bind_recipient(Some("binding"));
        shell.append(&prompt("From the shell.")).unwrap();
        drop(shell);

        let reopened = Reopened {
            recipient: open(Entrypoint::Shell).recipient.clone(),
            id: Some("s1".into()),
            ..Reopened::default()
        };
        assert!(matches_recipient(&reopened, Some("binding"), true));
        assert!(!matches_recipient(&reopened, Some("binding"), false));
        assert!(!matches_recipient(&reopened, Some("other"), true));

        // Another recipient's record still leaves the history with no common one.
        let mut other = open(Entrypoint::Print);
        other.bind_recipient(Some("other"));
        other.append(&prompt("Sent elsewhere.")).unwrap();
        drop(other);
        assert_eq!(open(Entrypoint::Shell).recipient, None);
    }

    /// The history dispatch rule: a history both wrote is taken for the Provider, endpoint, key
    /// and Session it was bound to, and any other asks first.
    #[test]
    fn a_mixed_history_still_asks_for_another_provider_endpoint_key_or_session() {
        let scratch = Scratch::new("print-then-shell-elsewhere");
        let secret = [7; 32];
        let bound =
            |provider, endpoint, key| environment_recipient(&secret, provider, endpoint, key);
        let own = bound("anthropic", "https://a.invalid", "key-a");
        let mut print = writer(&scratch);
        print.bind_recipient(Some(&own));
        print.append(&prompt("From print.")).unwrap();
        let (journal, id) = (print.journal.clone(), print.session.clone());
        drop(print);
        let open = || {
            let (writer, _) =
                Writer::open(journal.clone(), Path::new(r"D:\w\ws"), Entrypoint::Shell)
                    .unwrap_or_else(|_| panic!("the journal does not open"));
            writer
        };
        let mut shell = open();
        shell.bind_recipient(Some(&own));
        shell.append(&prompt("From the shell.")).unwrap();
        drop(shell);
        let reopened = |id: &str| Reopened {
            recipient: open().recipient.clone(),
            id: Some(id.into()),
            ..Reopened::default()
        };
        assert!(matches_recipient(&reopened(&id), Some(&own), true));
        for other in [
            bound("openai", "https://a.invalid", "key-a"),
            bound("anthropic", "https://b.invalid", "key-a"),
            bound("anthropic", "https://a.invalid", "key-b"),
        ] {
            assert!(!matches_recipient(&reopened(&id), Some(&other), true));
        }
        assert!(!matches_recipient(&reopened("another"), Some(&own), true));
        assert!(!matches_recipient(&reopened(&id), None, true));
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

    /// slash-background-120x40.json `busyTool`: the copy of a Turn left at a call keeps the prompt
    /// and its context, and neither the call nor what its reply said before it.
    #[test]
    fn a_copy_leaves_out_the_reply_that_ended_in_a_lost_call() {
        let scratch = Scratch::new("fork-lost-call");
        let mut writer = writer(&scratch);
        let row = |kind: &str, id: &str, parent: Value, content: Value| {
            let row = json!({"type": kind, "uuid": id, "parentUuid": parent,
                "message": {"role": kind, "content": content}});
            row.as_object().unwrap().clone()
        };
        let mut context = row("system", "context", json!("prompt"), Value::Null);
        context.insert("subtype".into(), json!("message"));
        context.insert("content".into(), json!("Hook context."));
        let said = json!([
            {"type": "text", "text": "I will run it."},
            {"type": "tool_use", "id": "t1", "name": "Bash", "input": {}},
        ]);
        writer.stage_fork(
            vec![
                row("user", "prompt", Value::Null, json!("Run it.")),
                context,
                row("assistant", "reply", json!("context"), said),
            ],
            "parent",
        );
        writer.forget_unanswered_calls();
        let kept = &writer.fork.as_ref().unwrap().records;
        let kept: Vec<_> = kept.iter().map(|row| row["uuid"].clone()).collect();
        assert_eq!(kept, ["prompt", "context"]);
        assert_eq!(writer.ids, ["prompt", "context"]);
        assert_eq!(writer.leaf.as_deref(), Some("context"));
    }

    /// A finished reply and a result that arrived stay in the copy: of the reply whose other call
    /// was lost only that call goes.
    #[test]
    fn a_copy_keeps_the_result_that_arrived_beside_a_lost_call() {
        let scratch = Scratch::new("fork-kept-result");
        let mut writer = writer(&scratch);
        let row = |kind: &str, id: &str, parent: Value, content: Value| {
            let row = json!({"type": kind, "uuid": id, "parentUuid": parent,
                "message": {"role": kind, "content": content}});
            row.as_object().unwrap().clone()
        };
        let text = |text: &str| json!({"type": "text", "text": text});
        let call = |id: &str| json!({"type": "tool_use", "id": id, "name": "Bash", "input": {}});
        let result = json!([{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]);
        let both = json!([text("Both."), call("t1"), call("t2")]);
        writer.stage_fork(
            vec![
                row("user", "first", Value::Null, json!("Hello.")),
                row("assistant", "done", json!("first"), json!([text("Hi.")])),
                row("user", "prompt", json!("done"), json!("Run both.")),
                row("assistant", "reply", json!("prompt"), both),
                row("user", "result", json!("reply"), result),
            ],
            "parent",
        );
        writer.forget_unanswered_calls();
        let kept = &writer.fork.as_ref().unwrap().records;
        assert_eq!(kept.len(), 5);
        assert_eq!(kept[1]["message"]["content"], json!([text("Hi.")]));
        assert_eq!(
            kept[3]["message"]["content"],
            json!([text("Both."), call("t1")])
        );
        assert_eq!(writer.leaf.as_deref(), Some("result"));
    }

    /// prompt-bar-colour-120x40.json, colorsSession: an agent-color record with the Session's id
    /// before each /color command a shell Session records; none for a refused name.
    #[test]
    fn a_shell_color_command_is_preceded_by_its_agent_color() {
        let scratch = Scratch::new("agent-color");
        let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
        let mut writer = Writer::create(journal.clone(), Path::new(r"D:\w\ws"), Entrypoint::Shell);
        let command = |line: &str, result: &str| Record::Command {
            line: line.into(),
            result: vec![result.into()],
        };
        for record in [
            command("/color red", "Session color set to: red"),
            command("/color mauve", "\"mauve\" isn't an available color."),
            command("/color default", "Session color reset to default"),
        ] {
            writer.append(&record).unwrap();
        }
        let bytes = fs::read(&journal).unwrap();
        let records: Vec<_> = bytes
            .split(|b| *b == b'\n')
            .filter_map(checked_object)
            .collect();
        let kinds: Vec<String> = records
            .iter()
            .map(|record| match record["type"].as_str().unwrap() {
                "agent-color" => {
                    assert_eq!(record["sessionId"], json!(writer.session));
                    format!("agent-color {}", record["agentColor"].as_str().unwrap())
                }
                _ => format!("command {}", record["line"].as_str().unwrap()),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "agent-color red",
                "command /color red",
                "command /color mauve",
                "agent-color default",
                "command /color default"
            ]
        );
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

    /// slash-background-state-120x40.json, `left`: a handed-over list is the new Session's own.
    #[test]
    fn a_copied_task_list_is_read_with_the_session_and_names_no_other_file() {
        let scratch = Scratch::new("task-copy");
        let mut writer = writer(&scratch);
        let task = |id: &str| json!({"id": id, "subject": "Write", "status": "in_progress"});
        writer
            .copy_tasks(&[task("2"), task("../3"), task(""), json!(4)])
            .unwrap();
        let folder = scratch.0.join("tasks/s1");
        let kept = fs::read_to_string(folder.join("2.json")).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&kept).unwrap(), task("2"));
        let mut names: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, [".lock", "2.json"]);
        assert!(!scratch.0.join("tasks/3.json").exists());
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
}
