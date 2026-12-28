//! What a workflow run leaves in its Session's folder (F12 R66; ticket 47): the journal of its
//! agent() calls, each agent's metadata and conversation, and the snapshot of the run once it
//! ended (chunk-rf97f02t.js `vre` and `_6l`, chunk-gwsjqgy4.js `We`, chunk-dy1shxyf.js `rW`
//! with `transcriptSubdir`; fixtures/background/workflow-journal-print.json). The client gives
//! the port that writes them ([`Records`]). A record that cannot be written is left out and the
//! run goes on: a later run that reads the journal then runs that call again.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::super::bash::utf16_prefix;
use super::{Seen, SeenAgent, SeenPhase, Standing, State};
use crate::application::chat::CredentialMask;
use crate::application::session::{Journal, Recorder};
use crate::application::workflow::journal::Entry;

/// The most UTF-16 code units a preview of a prompt or a result keeps (chunk-0e2z8v2d.js
/// `TKs`).
const PREVIEW_UNITS: usize = 400;

/// The most phases of a run's progress before one that phase() names replaces the last
/// (chunk-dy1shxyf.js `ya`).
const PHASES: usize = 1000;

/// Where the client writes a workflow run's records.
pub trait Records: Send + Sync {
    /// Appends `line` and a line feed to the file at `path`, which it makes with its folders.
    fn append(&self, path: &Path, line: &str) -> Result<(), String>;
    /// Writes `text` as the file at `path`, with its folders.
    fn write(&self, path: &Path, text: &str) -> Result<(), String>;
    /// The text of the file at `path`, or `None` when there is none.
    fn read(&self, path: &Path) -> Result<Option<String>, String>;
    /// The journal at `path` of a conversation of a Session in `cwd`.
    fn conversation(&self, path: PathBuf, cwd: &Path) -> Box<dyn Journal>;
    /// The time `ms` milliseconds after the Unix epoch as the snapshot writes it.
    fn time(&self, ms: u64) -> String;
}

/// What a client keeps its workflow runs' records with, set with the runner of their agents.
#[derive(Clone)]
pub struct Keeping {
    pub records: Arc<dyn Records>,
    /// The credentials no record may hold.
    pub mask: CredentialMask,
    /// The Model the Session's agents go to, once a Turn has one.
    pub model: Arc<dyn Fn() -> Option<String> + Send + Sync>,
}

/// The Session whose folder holds a run's records.
pub struct Place {
    /// The Session's folder, beside its journal and named by its ID.
    pub folder: PathBuf,
    pub session: String,
    pub cwd: PathBuf,
    /// Whether the Session is saved: only then are the agents' conversations recorded.
    pub persisted: bool,
}

/// The folder of the journal of the run `run` and of its agents' metadata and conversations, in
/// the Session whose folder is `session`.
pub fn folder(session: &Path, run: &str) -> PathBuf {
    session.join("subagents").join("workflows").join(run)
}

/// The [`folder`] of the run `run` that a snapshot tells of, or none for an ID that is not
/// [`plain`].
pub fn recorded_folder(session: &Path, run: &str) -> Option<PathBuf> {
    plain(run).then(|| folder(session, run))
}

/// Whether `id` can only name something in the folder it is joined to: it is made of letters,
/// digits, `-` and `_`, as every ID a run gives is. A run's snapshot or its journal can hold any
/// other, and a run that is resumed takes its agents' from there.
fn plain(id: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    !id.is_empty() && id.bytes().all(allowed)
}

/// The conversation of the agent `id` of a run, in the run's [`folder`], or none for an ID that is
/// not [`plain`].
pub fn conversation(folder: &Path, id: &str) -> Option<PathBuf> {
    plain(id).then(|| folder.join(format!("agent-{id}.jsonl")))
}

/// The metadata of the agent `id` of a run, as its [`conversation`].
pub fn metadata(folder: &Path, id: &str) -> Option<PathBuf> {
    plain(id).then(|| folder.join(format!("agent-{id}.meta.json")))
}

/// The records of one run.
pub struct Book {
    keeping: Keeping,
    place: Place,
    run: String,
    /// One line at a time: agents end on threads of their own.
    appending: Mutex<()>,
}

impl Book {
    pub fn new(keeping: Keeping, place: Place, run: &str) -> Book {
        Book {
            keeping,
            place,
            run: run.to_owned(),
            appending: Mutex::new(()),
        }
    }

    /// The folder of the run's journal and of its agents' conversations.
    pub(super) fn folder(&self) -> PathBuf {
        folder(&self.place.folder, &self.run)
    }

    pub fn journal(&self) -> PathBuf {
        super::resume::journal_file(&self.place.folder, &self.run)
    }

    pub fn run(&self) -> &str {
        &self.run
    }

    pub fn session(&self) -> &str {
        &self.place.session
    }

    pub fn model(&self) -> Option<String> {
        (self.keeping.model)()
    }

    pub fn time(&self, ms: u64) -> String {
        self.keeping.records.time(ms)
    }

    /// Appends `entry` to the run's journal.
    pub fn note(&self, entry: Entry<'_>) {
        let line = self.keeping.mask.redact(&entry.line());
        let _one = self
            .appending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let _ = self.keeping.records.append(&self.journal(), &line);
    }

    /// Writes the metadata of the run's agent `id`, and gives what records its conversation in
    /// a saved Session: one in the folder the agent works in, the worktree `folder` when it has
    /// one of its own, else the Session's.
    pub fn agent(&self, id: &str, meta: &Value, folder: Option<&Path>) -> Option<Recorder> {
        let records = &self.keeping.records;
        let file = metadata(&self.folder(), id)?;
        let _ = records.write(&file, &self.keeping.mask.redact(&meta.to_string()));
        let file = conversation(&self.folder(), id).filter(|_| self.place.persisted)?;
        let cwd = folder.unwrap_or(&self.place.cwd);
        let mut recorder = Recorder::new(records.conversation(file, cwd));
        recorder.protect(&self.keeping.mask);
        Some(recorder)
    }

    /// Writes the run's snapshot, `workflows/<runId>.json` in the Session's folder.
    pub fn snapshot(&self, snapshot: &Value) {
        let file = self.place.folder.join("workflows");
        let file = file.join(format!("{}.json", self.run));
        let text = self.keeping.mask.redact(&snapshot.to_string());
        let _ = self.keeping.records.write(&file, &text);
    }
}

/// Now, in milliseconds after the Unix epoch.
pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as u64)
}

/// A preview of a prompt or a result: trimmed, cut after [`PREVIEW_UNITS`], or nothing for an
/// empty one (chunk-dy1shxyf.js `Gt`; chunk-0e2z8v2d.js `Doa`).
pub fn preview(text: &str) -> Option<String> {
    let text = text.trim();
    let kept = utf16_prefix(text, PREVIEW_UNITS);
    match () {
        _ if text.is_empty() => None,
        _ if kept.len() < text.len() => Some(format!("{kept}…")),
        _ => Some(text.to_owned()),
    }
}

/// Where a call of the run stands in its snapshot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stage {
    /// Waiting for a slot, or running without a reply.
    #[default]
    Start,
    /// Running, with a reply.
    Progress,
    Done,
    Error,
}

/// A call of the run as its snapshot tells it.
#[derive(Debug, Default)]
pub struct Told {
    pub label: String,
    pub phase: Option<String>,
    /// The `agentType` the call asked for.
    pub agent_type: Option<String>,
    /// The call's agent works in a worktree of its own.
    pub isolated: bool,
    /// The [`preview`] of its prompt.
    pub prompt: Option<String>,
    pub model: Option<String>,
    /// The effort level the requests of its last attempt carry, when that is known.
    pub effort: Option<String>,
    /// The agent of the call's last attempt, once one started.
    pub agent: Option<String>,
    pub stage: Stage,
    pub queued: u64,
    /// When the call's first attempt started, once its agent had waited `held`.
    pub started: Option<u64>,
    /// How many milliseconds the agent waited for a sibling's reply before it started
    /// ([`super::stagger`]): its entry starts before the wait, and its duration leaves the wait
    /// out (chunk-dy1shxyf.js `Ln` and `Zt`; workflow-stagger-print.json, agents).
    pub held: u64,
    /// When the call last changed.
    pub changed: u64,
    /// The attempt the call is at, from 1; 0 for a call that could not get its worktree, whose
    /// row names none, and no tokens, tool uses or duration (workflow-isolation-print.json,
    /// iso-norepo, records).
    pub attempt: usize,
    /// Why its last attempt but the present one ended: it stalled, or the person restarted it.
    pub retried: Option<&'static str>,
    /// The person stopped its agent alone.
    pub skipped: bool,
    pub last_tool: Option<String>,
    /// A resumed run was given the call's result: no agent ran for it.
    pub cached: bool,
    /// The tokens of its attempts that ended.
    pub tokens: u64,
    /// The tokens of the last reply of the attempt that runs.
    pub replying: u64,
    pub tool_calls: usize,
    /// The [`preview`] of what it answered.
    pub result: Option<String>,
    pub error: Option<String>,
}

impl Told {
    /// The call failed before an agent of it started: it tells only why
    /// (workflow-agent-records-print.json, types-refused; chunk-dy1shxyf.js `Mt`).
    fn unstarted(&self) -> bool {
        self.stage == Stage::Error && self.started.is_none()
    }
}

/// An entry of the snapshot's progress.
#[derive(Debug, Clone, Copy)]
enum Item {
    Phase(usize),
    Call(usize),
}

/// A phase of a run.
#[derive(Debug)]
struct Phase {
    title: String,
    /// A child workflow's, which its agents run in.
    child: bool,
    /// It is an entry of the progress: a child's is one once an agent ran in it.
    told: bool,
    /// The run's `meta` names it.
    declared: bool,
}

/// What a run's snapshot tells as it went: each phase as it was first named and each call as it
/// was made, as they stand, and the lines of the run's log.
#[derive(Debug, Default)]
pub struct Progressed {
    /// The phases; a phase's index is its place here, from 1.
    phases: Vec<Phase>,
    /// The last phase was named by phase() past [`PHASES`], and no call ran in it yet.
    spare: bool,
    items: Vec<Item>,
    calls: Vec<Told>,
    pub logs: Vec<String>,
}

impl Progressed {
    /// Whether a call's latest attempt is the agent `agent`.
    pub fn ran(&self, agent: &str) -> bool {
        self.calls
            .iter()
            .any(|told| told.agent.as_deref() == Some(agent))
    }

    /// The number of the call the agent `agent` runs, from 1.
    pub fn running(&self, agent: &str) -> Option<usize> {
        let runs = |told: &Told| {
            let ended = told.cached || matches!(told.stage, Stage::Done | Stage::Error);
            !ended && told.agent.as_deref() == Some(agent)
        };
        Some(self.calls.iter().position(runs)? + 1)
    }

    /// Names the phase `title` of the run's `meta`.
    pub fn declare(&mut self, title: &str) {
        self.phase(title);
        if let Some(at) = self.place(title) {
            self.phases[at].declared = true;
        }
    }

    /// Names the phase `title` of the run's `meta` or of a call, the first time it is named.
    pub fn phase(&mut self, title: &str) {
        let at = self.numbered(title, false);
        if !std::mem::replace(&mut self.phases[at].told, true) {
            self.items.push(Item::Phase(at + 1));
        }
    }

    /// Keeps the next number for the phase `title` of a child workflow (chunk-dy1shxyf.js
    /// `reservePhase`).
    pub fn reserve(&mut self, title: &str) {
        self.numbered(title, true);
    }

    /// The place of the phase `title`, a new one at the end the first time.
    fn numbered(&mut self, title: &str, child: bool) -> usize {
        self.spare = false;
        self.place(title).unwrap_or_else(|| {
            self.phases.push(Phase {
                title: title.to_owned(),
                child,
                told: false,
                declared: false,
            });
            self.phases.len() - 1
        })
    }

    fn place(&self, title: &str) -> Option<usize> {
        self.phases.iter().position(|phase| phase.title == title)
    }

    /// Names the phase `title` as phase() does: past [`PHASES`] in the place of the last one it
    /// named, unless a call ran in that (chunk-dy1shxyf.js `ni`).
    pub fn named(&mut self, title: &str) {
        let past = self.phases.len() >= PHASES && self.place(title).is_none();
        match self.phases.last_mut() {
            Some(last) if past && self.spare => title.clone_into(&mut last.title),
            _ => {
                self.phase(title);
                self.spare = past;
            }
        }
    }

    /// Adds the next call, numbered as the run numbers it.
    pub fn call(&mut self, call: Told) {
        if let Some(phase) = &call.phase {
            self.phase(phase);
        }
        self.items.push(Item::Call(self.calls.len()));
        self.calls.push(call);
    }

    /// Takes the next number for a call that gets no row, and names its `phase`.
    pub fn unlisted(&mut self, phase: Option<&str>) {
        if let Some(phase) = phase {
            self.phase(phase);
        }
        self.calls.push(Told::default());
    }

    /// The call numbered `index`, from 1.
    pub fn of(&mut self, index: usize) -> Option<&mut Told> {
        self.calls.get_mut(index.checked_sub(1)?)
    }

    /// The phases and the agents as they stand at `now`; an agent of an `ended` run that did not
    /// end is stopped.
    pub(super) fn seen(&self, now: u64, ended: bool) -> (Vec<SeenPhase>, Vec<SeenAgent>) {
        let phases = (self.phases.iter())
            .filter(|phase| phase.told)
            .map(|phase| SeenPhase {
                title: phase.title.clone(),
                declared: phase.declared,
            })
            .collect();
        let mut agents = Vec::new();
        for item in &self.items {
            let Item::Call(at) = *item else {
                continue;
            };
            let call = &self.calls[at];
            let standing = match call.stage {
                Stage::Done => Standing::Done,
                Stage::Error if call.skipped => Standing::Skipped,
                Stage::Error => Standing::Failed,
                _ if ended => Standing::Stopped,
                _ if call.started.is_some() => Standing::Running,
                _ => Standing::Queued,
            };
            // As its entry in the snapshot: a stopped call tells no tokens, and one given a saved
            // result neither those nor a time. A running one tells those it has so far
            // (chunk-dy1shxyf.js `Dt`).
            let settled = matches!(call.stage, Stage::Done | Stage::Error);
            let until = match standing {
                Standing::Running => Some(now),
                _ => (settled && !call.cached).then_some(call.changed),
            };
            let time = (until.zip(call.started)).map(|(until, at)| until.saturating_sub(at));
            agents.push(SeenAgent {
                label: call.label.clone(),
                phase: call.phase.clone(),
                standing,
                model: call.model.clone(),
                effort: call.effort.clone(),
                isolated: call.isolated,
                tokens: match standing {
                    Standing::Running => Some(call.tokens + call.replying).filter(|&some| some > 0),
                    _ => time.filter(|_| settled).map(|_| call.tokens),
                },
                time: time.map(Duration::from_millis),
                idle: Duration::from_millis(match standing {
                    Standing::Running => now.saturating_sub(call.changed),
                    _ => 0,
                }),
                id: call.agent.clone(),
                kind: call.agent_type.clone().filter(|_| !call.unstarted()),
                task: call.prompt.clone(),
                result: call.result.clone(),
                error: call.error.clone(),
                cached: call.cached,
            });
        }
        (phases, agents)
    }

    /// The progress as the snapshot lists it.
    fn entries(&self) -> Vec<Value> {
        (self.items.iter())
            .map(|item| match *item {
                Item::Phase(index) => {
                    let phase = &self.phases[index - 1];
                    let mut entry = json!({"type": "workflow_phase", "index": index,
                        "title": phase.title});
                    if phase.child {
                        entry["kind"] = "child".into();
                    }
                    entry
                }
                Item::Call(at) => self.entry(at),
            })
            .collect()
    }

    /// The entry of the call at `at`, its members in the comparator's order.
    fn entry(&self, at: usize) -> Value {
        let call = &self.calls[at];
        let unstarted = call.unstarted();
        let ended = matches!(call.stage, Stage::Done | Stage::Error) && !unstarted;
        let mut entry = Map::new();
        let mut put = |name: &str, value: Value| {
            if !value.is_null() {
                entry.insert(name.to_owned(), value);
            }
        };
        put("type", json!("workflow_agent"));
        put("index", json!(at + 1));
        put("label", json!(call.label));
        if let Some(phase) = &call.phase {
            put("phaseIndex", json!(self.place(phase).map(|at| at + 1)));
            put("phaseTitle", json!(phase));
        }
        put("agentId", json!(call.agent));
        if !unstarted {
            put("agentType", json!(call.agent_type));
        }
        put("isolation", json!(call.isolated.then_some("worktree")));
        put("model", json!(call.model));
        // Ryuzi's own member (ADR 0098).
        put("effort", json!(call.effort));
        let stage = match call.stage {
            Stage::Start => "start",
            Stage::Progress => "progress",
            Stage::Done => "done",
            Stage::Error => "error",
        };
        put("state", json!(stage));
        if unstarted {
            put("error", json!(call.error));
        }
        let started = call.started.map(|at| at.saturating_sub(call.held));
        put("startedAt", json!(started));
        // A saved result's entry has members of its own order and no attempt.
        if call.cached {
            put("lastProgressAt", json!(call.changed));
            put("cached", json!(true));
            put("resultPreview", json!(call.result));
            put("promptPreview", json!(call.prompt));
            return Value::Object(entry);
        }
        put("queuedAt", json!(call.queued));
        if !unstarted {
            put("attempt", json!(call.attempt));
        }
        put("lastAttemptReason", json!(call.retried));
        put("lastToolName", json!(call.last_tool));
        put("promptPreview", json!(call.prompt));
        put("promptFramed", json!(call.started.map(|_| true)));
        put("lastProgressAt", json!(call.changed));
        if ended {
            put("error", json!(call.error));
            put("skipped", json!(call.skipped.then_some(true)));
            put("tokens", json!(call.tokens));
            put("toolCalls", json!(call.tool_calls));
            let started = call.started.unwrap_or(call.queued);
            put("durationMs", json!(call.changed.saturating_sub(started)));
        }
        put("resultPreview", json!(call.result));
        Value::Object(entry)
    }
}

/// The run that the [`snapshot`] `text` tells of, without its folder ([`recorded_folder`]), or
/// none when it is no snapshot. An agent whose ID is not [`plain`] has none.
pub fn recorded(text: &str) -> Option<Seen> {
    let snapshot: Value = serde_json::from_str(text).ok()?;
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let number = |value: &Value| value.as_u64().unwrap_or_default();
    let state = match snapshot["status"].as_str()? {
        "completed" => State::Completed,
        "failed" => State::Failed,
        "killed" => State::Stopped,
        _ => return None,
    };
    let declared: Vec<&Value> = (snapshot["phases"].as_array().into_iter().flatten())
        .map(|phase| &phase["title"])
        .collect();
    let mut phases = Vec::new();
    let mut agents = Vec::new();
    for entry in snapshot["workflowProgress"].as_array()? {
        if entry["type"] == "workflow_phase" {
            let phase = SeenPhase {
                title: text(&entry["title"])?,
                declared: declared.contains(&&entry["title"]),
            };
            phases.push((number(&entry["index"]), phase));
            continue;
        }
        agents.push(SeenAgent {
            label: text(&entry["label"])?,
            phase: text(&entry["phaseTitle"]),
            standing: match entry["state"].as_str()? {
                "done" => Standing::Done,
                "error" if entry["skipped"] == true => Standing::Skipped,
                "error" => Standing::Failed,
                _ => Standing::Stopped,
            },
            model: text(&entry["model"]),
            effort: text(&entry["effort"]),
            isolated: entry["isolation"] == "worktree",
            tokens: entry["tokens"].as_u64(),
            time: entry["durationMs"].as_u64().map(Duration::from_millis),
            idle: Duration::ZERO,
            id: text(&entry["agentId"]),
            kind: text(&entry["agentType"]),
            task: text(&entry["promptPreview"]),
            result: text(&entry["resultPreview"]),
            error: text(&entry["error"]),
            cached: entry["cached"] == true,
        });
    }
    phases.sort_by_key(|(index, _)| *index);
    Some(Seen {
        id: text(&snapshot["runId"])?,
        name: text(&snapshot["workflowName"])?,
        description: text(&snapshot["summary"])?,
        state,
        script: text(&snapshot["script"]).unwrap_or_default().into(),
        resumable: false,
        took: Duration::from_millis(number(&snapshot["durationMs"])),
        total: number(&snapshot["agentCount"]) as usize,
        tokens: number(&snapshot["totalTokens"]),
        folder: None,
        phases: phases.into_iter().map(|(_, phase)| phase).collect(),
        agents,
    })
}

/// What a run's snapshot tells of the run itself, known at its launch.
#[derive(Debug, Clone, Default)]
pub struct Header {
    pub task: String,
    pub script: String,
    /// The file of the script: the one the launching call named, or the copy saved for it.
    pub script_path: Option<String>,
    pub args: Option<Value>,
    pub name: String,
    pub description: String,
    pub title: Option<String>,
    /// The phases the script's `meta` names, each with what it says of it.
    pub phases: Vec<Value>,
}

/// How a run ended, as its snapshot tells it.
pub struct Ending {
    /// `completed`, `failed` or `killed`.
    pub status: &'static str,
    /// What the run returned; `Null` for a run that did not return.
    pub result: Option<Value>,
    pub error: Option<String>,
    pub duration_ms: u64,
    pub agents: usize,
    pub tokens: u64,
    pub tool_calls: usize,
}

/// The snapshot of a run launched at `started` with `header`, its members in the comparator's
/// order (chunk-gwsjqgy4.js, the `_6l` call).
pub fn snapshot(
    book: &Book,
    header: &Header,
    (started, model): (u64, Option<&str>),
    progressed: &Progressed,
    ending: Ending,
) -> Value {
    let mut snapshot = Map::new();
    let mut put = |name: &str, value: Value| {
        snapshot.insert(name.to_owned(), value);
    };
    put("runId", json!(book.run()));
    put("timestamp", json!(book.time(now())));
    put("taskId", json!(header.task));
    put("script", json!(header.script));
    if let Some(path) = &header.script_path {
        put("scriptPath", json!(path));
    }
    if let Some(args) = &header.args {
        put("args", args.clone());
    }
    if let Some(result) = ending.result {
        put("result", result);
    }
    put("agentCount", json!(ending.agents));
    put("logs", json!(progressed.logs));
    put("durationMs", json!(ending.duration_ms));
    if let Some(error) = ending.error {
        put("error", json!(error));
    }
    put("summary", json!(header.description));
    put("workflowName", json!(header.name));
    if let Some(title) = &header.title {
        put("title", json!(title));
    }
    put("status", json!(ending.status));
    put("startTime", json!(started));
    if !header.phases.is_empty() {
        put("phases", json!(header.phases));
    }
    if let Some(model) = model {
        put("defaultModel", json!(model));
    }
    put("workflowProgress", json!(progressed.entries()));
    put("totalTokens", json!(ending.tokens));
    put("totalToolCalls", json!(ending.tool_calls));
    Value::Object(snapshot)
}
