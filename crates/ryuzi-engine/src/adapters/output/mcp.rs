//! The MCP client and the peers of a launch.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, TryLockError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use super::safe_mode;
use crate::application::tools::mcp::{
    Answer, CallResult, Mcp, Retry, Server, ServerTask, Tasks, Tool,
};
use crate::application::tools::Cancel;
use crate::domain::action::ToolUse;
use crate::domain::permission::Grant;
use crate::domain::plugin::Plugin;
use crate::identity;

mod http;
mod stdio;

pub fn decision(grant: Option<Grant>) -> Value {
    match grant {
        None => json!({"decision":"reject","source":"config"}),
        Some(grant) => {
            let reason = if matches!(grant, Grant::Rule(_)) {
                "rule"
            } else {
                "mode"
            };
            json!({"decision":"accept","source":"config","reason_type":reason})
        }
    }
}

#[derive(Clone)]
pub struct StdioConfig {
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

pub enum Config {
    Stdio(StdioConfig, Option<Duration>),
    Http(http::Config),
    InvalidHttp(&'static str),
}

// The caller's inventory type selects the transports it accepts.
pub trait Entry: Sized {
    fn dynamic(name: &str, entry: &Value) -> Result<Self, String> {
        Self::parse(name, entry)
    }
    fn parse(name: &str, entry: &Value) -> Result<Self, String>;
    fn transport(self) -> Config;
}

impl Entry for StdioConfig {
    fn parse(name: &str, entry: &Value) -> Result<Self, String> {
        stdio_config(name, entry)
    }
    fn transport(self) -> Config {
        Config::Stdio(self, None)
    }
}

/// The launch's explicit shell declarations. What a file declares is read by [`file_config`].
pub struct ShellConfig(Config);

impl Entry for ShellConfig {
    fn parse(name: &str, entry: &Value) -> Result<Self, String> {
        if entry["type"] == "http" {
            Config::parse(name, entry).map(Self)
        } else {
            StdioConfig::parse(name, entry).map(|config| Self(config.transport()))
        }
    }

    fn transport(self) -> Config {
        self.0
    }
}

impl Entry for Config {
    fn dynamic(name: &str, entry: &Value) -> Result<Self, String> {
        if let (None, Some(ms)) = (entry.get("type"), entry.get("timeout")) {
            let timeout = ms
                .as_u64()
                .filter(|&ms| ms > 0)
                .map(Duration::from_millis)
                .filter(|&d| Instant::now().checked_add(d).is_some())
                .ok_or_else(|| {
                    format!("{name}.timeout must be a positive number of milliseconds")
                })?;
            let mut entry = entry.clone();
            entry.as_object_mut().unwrap().remove("timeout");
            return Ok(Self::Stdio(stdio_config(name, &entry)?, Some(timeout)));
        }
        Self::parse(name, entry)
    }

    fn parse(name: &str, entry: &Value) -> Result<Self, String> {
        if matches!(entry["type"].as_str(), Some("http" | "sse")) {
            check_name(name)?;
            http::Config::parse(name, entry)
        } else {
            Ok(Self::Stdio(stdio_config(name, entry)?, None))
        }
    }
    fn transport(self) -> Config {
        self
    }
}

// The process unit tests pass their StdioConfig values directly to Client::start.
#[cfg(test)]
pub(super) type Dynamic = StdioConfig;
/// A server given on the command line, as [`Client::start`] takes it.
#[cfg(not(test))]
pub(super) type Dynamic = Config;

#[derive(Clone)]
pub struct ServerInfo {
    pub name: String,
    #[cfg_attr(not(test), allow(dead_code))]
    pub version: String,
    pub capabilities: Value,
    pub instructions: Option<String>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub protocol_version: String,
}

/// Read and validate every entry before starting even the first process.
pub fn config<C: Entry>(path: Option<&str>) -> Result<Vec<(String, C)>, String> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read file {path}: {e}"))?;
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("invalid JSON in {path}: {e}"))?;
    let root = value
        .as_object()
        .ok_or("expected a JSON object with mcpServers")?;
    let servers = root
        .get("mcpServers")
        .and_then(Value::as_object)
        .ok_or("expected a JSON object with mcpServers")?;
    if root.len() != 1 {
        return Err("expected only mcpServers at the top level".into());
    }
    servers
        .iter()
        .map(|(name, entry)| Ok((name.clone(), C::dynamic(name, entry)?)))
        .collect()
}

/// Missing is normal. Leave entries uninterpreted until the Workspace is trusted.
pub fn project_servers(workspace: &Path) -> Result<Map<String, Value>, String> {
    let bytes = match std::fs::read(workspace.join(".mcp.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(format!("Cannot read .mcp.json: {e}")),
    };
    let mut value: Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid JSON in .mcp.json: {e}"))?;
    match value.get_mut("mcpServers").map(Value::take) {
        Some(Value::Object(servers)) => Ok(servers),
        _ => Err("Expected .mcp.json to contain an mcpServers object".into()),
    }
}

/// The servers of `entries` that can be started, in `.mcp.json` order.
pub fn project_configs(entries: Map<String, Value>) -> Vec<(String, Config)> {
    entries
        .into_iter()
        .filter_map(|(name, entry)| {
            let config = file_config(&name, entry)?;
            Some((name, config))
        })
        .collect()
}

fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The server a file declares: the state file, `.mcp.json` or a plugin's. Print mode and the
/// shell both read an entry here, so that a transport starts in both or in neither. Files can
/// specify stdio explicitly. Other transports and unknown fields fail per entry.
fn file_config(name: &str, mut entry: Value) -> Option<Config> {
    // Only an explicit --mcp-config is recorded for legacy SSE.
    if entry["type"] == "sse" {
        return None;
    }
    if entry.get("type").is_some_and(|kind| kind == "stdio") {
        entry.as_object_mut().unwrap().remove("type");
    }
    Config::parse(name, &entry).ok()
}

fn check_name(name: &str) -> Result<(), String> {
    if !plain_name(name) {
        return Err(format!(
            "unsupported server name {name:?}: use letters, digits, _ and -"
        ));
    }
    Ok(())
}

fn stdio_config(name: &str, entry: &Value) -> Result<StdioConfig, String> {
    check_name(name)?;
    let fields = entry
        .as_object()
        .ok_or_else(|| format!("{name} must be an object"))?;
    for key in fields.keys() {
        if !matches!(key.as_str(), "command" | "args" | "env") {
            return Err(format!("unsupported field {key} on server {name}"));
        }
    }
    stdio_members(name, entry)
}

/// `command`, `args` and `env` of a stdio declaration. A declaration without `args` has no
/// arguments, as in the comparator's schema (`args:P(n()).default([])`, read from its code).
fn stdio_members(name: &str, entry: &Value) -> Result<StdioConfig, String> {
    let command = entry["command"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("{name}.command must be a nonempty string"))?
        .to_owned();
    let args = match entry.get("args") {
        None => Vec::new(),
        Some(args) => serde_json::from_value(args.clone())
            .map_err(|_| format!("{name}.args must be an array of strings"))?,
    };
    let env = match entry.get("env") {
        None => BTreeMap::new(),
        Some(env) if env.is_object() => serde_json::from_value(env.clone())
            .map_err(|_| format!("{name}.env values must be strings"))?,
        Some(_) => return Err(format!("{name}.env must be an object")),
    };
    Ok(StdioConfig { command, args, env })
}

/// Whether a saved entry of the user or the local scope is a declaration at all. The
/// comparator's reader of a scope drops, before the choice by name, an entry its transport's
/// schema refuses (`Skipped — invalid MCP server config for`, `Skipped — unknown MCP server
/// type`; read from its code, not recorded): a value that is not an object, a stdio entry
/// without a command, a type it does not know. An entry of another transport with its `url`
/// is one, although not every one of them can be started.
pub(super) fn declares(entry: &Value) -> bool {
    match entry.get("type") {
        None => stdio_members("", entry).is_ok(),
        Some(Value::String(kind)) => match kind.as_str() {
            "stdio" => stdio_members("", entry).is_ok(),
            "http" | "sse" | "streamable-http" | "ws" => {
                entry.get("url").is_some_and(Value::is_string)
            }
            _ => false,
        },
        Some(_) => false,
    }
}

pub struct Client {
    servers: Vec<Server>,
    needs_auth: Vec<String>,
    peers: BTreeMap<String, Peer>,
    refused: Refused,
    owners: Owners,
    /// The full names of the tools a list change added since the tool loop last asked.
    added: Vec<String>,
}

/// The servers whose sign-in failed, each by itself while it is tried again.
type Refused = BTreeMap<String, Arc<Mutex<Protocol<http::Session>>>>;
/// Each offered full name with the server and the place in its tools that hold it.
type Owners = BTreeMap<String, (String, usize)>;
/// A server's tools listed again after its notifications/tools/list_changed, until a call takes
/// them up. Once its session is found ended or failed, the slot drops what it holds and every
/// list stored later.
#[derive(Clone, Default)]
struct Relisted(Arc<Mutex<RelistedSlot>>);

#[derive(Default)]
struct RelistedSlot {
    tools: Option<Vec<Tool>>,
    ended: bool,
}

impl Relisted {
    fn store(&self, tools: Vec<Tool>) {
        let mut slot = lock(&self.0);
        if !slot.ended {
            slot.tools = Some(tools);
        }
    }

    /// The session ended or failed: nothing it listed is taken up any more.
    fn end(&self) {
        let mut slot = lock(&self.0);
        slot.ended = true;
        slot.tools = None;
    }

    /// The rule after a call over HTTP: the stored list is taken up only when the session is
    /// still live after the server answered; a session found ended or failed drops it, and every
    /// list that arrives later. A call over a stdio server's pipe holds to the same rule
    /// ([`PipeCall::after`]).
    fn after_call(&self, live: bool) -> Option<Vec<Tool>> {
        if !live {
            self.end();
        }
        self.take()
    }

    fn take(&self) -> Option<Vec<Tool>> {
        lock(&self.0).tools.take()
    }

    #[cfg(test)]
    fn names(&self) -> Option<Vec<String>> {
        lock(&self.0)
            .tools
            .as_ref()
            .map(|tools| tools.iter().map(|tool| tool.name.clone()).collect())
    }
}

/// A server's one "list again" mark: a flag, not a queue. Its notifications/tools/list_changed
/// set it and the thread that lists the tools again takes it, so that any number of
/// notifications while a listing is pending or running lead to at most one more listing after
/// it. Ryuzi's bound, not recorded.
#[derive(Default)]
struct Mark {
    /// Whether the first notification left a listing pending, before the lister can take it.
    #[cfg(test)]
    first_change_pending: Arc<std::sync::OnceLock<bool>>,
    state: Mutex<MarkState>,
    wake: Condvar,
}

#[derive(Default)]
struct MarkState {
    pending: bool,
    /// Start-up has listed the tools: a notification before that is covered by its list.
    listed: bool,
    /// The session ended: nothing is listed any more.
    closed: bool,
}

impl Mark {
    fn update(&self, change: impl FnOnce(&mut MarkState)) {
        change(&mut lock(&self.state));
        self.wake.notify_all();
    }

    /// The server said its tools changed.
    fn note(&self) {
        self.update(|state| {
            state.pending |= state.listed;
            #[cfg(test)]
            let _ = self.first_change_pending.set(state.pending);
        });
    }

    /// Waits until a listing is due and takes the mark. False once the session has ended.
    fn next(&self) -> bool {
        let mut state = lock(&self.state);
        loop {
            if state.closed {
                return false;
            }
            if state.pending {
                state.pending = false;
                return true;
            }
            state = self.wake.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// The requests that wait for an answer which comes among those of others, by their ID: over a
/// stdio server's output or a legacy SSE stream. Once that ended, why it did; each request that
/// waits then finds its channel closed.
struct Waiting<T, E>(Mutex<Result<BTreeMap<String, mpsc::Sender<T>>, E>>);

impl<T, E> Default for Waiting<T, E> {
    fn default() -> Self {
        Self(Mutex::new(Ok(BTreeMap::new())))
    }
}

impl<T, E: Clone> Waiting<T, E> {
    /// Where the answer to the request `id`, not yet sent, will come.
    fn enter(&self, id: &Value) -> mpsc::Receiver<T> {
        let (send, answer) = mpsc::channel();
        if let Ok(requests) = &mut *lock(&self.0) {
            requests.insert(id.to_string(), send);
        }
        answer
    }

    /// Takes out the request `id`: where its answer goes, if it still waits.
    fn take(&self, id: &Value) -> Option<mpsc::Sender<T>> {
        lock(&self.0).as_mut().ok()?.remove(&id.to_string())
    }

    /// Fails every request that waits and every later one. The first reason stands.
    fn end(&self, why: E) {
        let mut requests = lock(&self.0);
        if requests.is_ok() {
            *requests = Err(why);
        }
    }

    fn ended(&self) -> Option<E> {
        lock(&self.0).as_ref().err().cloned()
    }
}

const START_LIMIT: Duration = Duration::from_secs(30);
/// How often a request that reads a stdio server's output looks at its cancel.
const READ_POLL: Duration = Duration::from_millis(100);
/// How often a call that waits looks at its cancel, and whether it is to read the server's output.
const PIPE_POLL: Duration = Duration::from_millis(10);
/// The failure of a call given up at its cancel.
const CANCELLED: &str = "MCP call cancelled";
/// Why a call was cancelled: its Turn's interrupt, or the person's or TaskStop's stop of a call
/// that ran apart (fixtures/background/bg-mcp-task-tty-120x40.json, esc and stop).
const USER_CANCEL: &str = "AbortError: user-cancel";
const ABORTED: &str = "AbortError: The operation was aborted.";
/// The extension of the 2026-07-28 revision under which a server may make a Task of a call.
const TASKS_EXTENSION: &str = "io.modelcontextprotocol/tasks";
/// The time between two questions about a server's Task that names none, and the least and the
/// most the client takes (chunk-ag3qv0ee.js `ZPn`), and the time a question may take.
const POLL_DEFAULT: Duration = Duration::from_secs(2);
const POLL_LEAST: Duration = Duration::from_millis(250);
const POLL_MOST: Duration = Duration::from_secs(30);
const POLL_LIMIT: Duration = Duration::from_secs(60);
/// The questions in a row about a server's Task that may fail before it does
/// (chunk-ag3qv0ee.js `H`).
const POLL_FAILURES: usize = 5;
/// How long after that a Task followed in the background is still asked about
/// (chunk-7meashx7.js `jt`).
const POLL_LOST: Duration = if cfg!(test) {
    Duration::from_secs(3)
} else {
    Duration::from_secs(300)
};
/// The longest ID of a server's Task (chunk-j3jw9afn.js `Xtt`).
const TASK_ID_MOST: usize = 1024;
/// The most tools a server has: a listing stops here, and over a Session a list after a change
/// adds tools only up to it. Ryuzi's bound, not recorded.
const TOOL_LIMIT: usize = 10_000;
// The three-second wait is a local choice, not measured against the comparator.
const PROBE_LIMIT: Duration = Duration::from_secs(3);
const BODY_LIMIT: u64 = 16 * 1024 * 1024;
const LEGACY: [&str; 5] = [
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
    "2024-10-07",
];
const MODERN: &str = "2026-07-28";
const PROBE_ID: &str = "server-discover-probe-1";
const UNSUPPORTED_VERSION: i64 = -32022;
/// The most times a call whose server asks for input is made again (chunk-841v65wt.js `$u`).
const INPUT_ROUNDS: usize = 10;
/// The wait before a call is made again only to give the server's state back
/// (chunk-841v65wt.js `Pu`).
const INPUT_WAIT: Duration = Duration::from_millis(250);

/// What a question that a server asks inside a call's result gets where nobody can answer it: it
/// is cancelled (fixtures/background/bg-mcp-question-print.json, question). Nothing else a server
/// asks there is answered.
fn cancelled_question(method: &str) -> Option<Value> {
    (method == "elicitation/create").then(|| json!({"action": "cancel"}))
}
type Connection = Result<(Peer, Vec<Tool>), Error>;

#[derive(Default)]
struct ProcessSlot {
    process: Weak<stdio::Process>,
    closed: bool,
    ready: bool,
    retry_deadline: Option<Instant>,
    timeout: Option<Error>,
}

type Slot = Arc<Mutex<ProcessSlot>>;

impl ProcessSlot {
    fn close(&mut self) {
        self.closed = true;
        if let Some(process) = self.process.upgrade() {
            process.end_tree();
        }
    }
}

fn start_in_slot<T>(
    slot: &Slot,
    deadline: Instant,
    start: impl FnOnce() -> Result<(stdio::Process, T), Error>,
) -> Result<(Arc<stdio::Process>, T), Error> {
    // On Windows creation precedes job assignment. Shutdown must wait for both.
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    if slot.closed || Instant::now() >= deadline {
        return Err(Error::Timeout);
    }
    let (process, pipes) = start()?;
    let process = Arc::new(process);
    slot.process = Arc::downgrade(&process);
    if Instant::now() >= deadline {
        slot.close();
        return Err(Error::Timeout);
    }
    Ok((process, pipes))
}

fn stop(slot: &Slot) {
    slot.lock().unwrap_or_else(|e| e.into_inner()).close();
}

fn expire(slot: &Slot, deadline: Instant) -> bool {
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    if !slot.ready && !slot.closed && Instant::now() >= slot.retry_deadline.unwrap_or(deadline) {
        if let Some(process) = slot.process.upgrade() {
            slot.timeout = Some(process.failure(Error::Timeout, Instant::now()));
        }
        slot.close();
    }
    slot.closed
}

/// Leave ordinary EOF shutdown to Client. End any trees still held by a
/// startup worker or a Turn blocked in tools/call as the shell exits.
pub struct Shutdown {
    slots: Vec<Slot>,
    timer: Weak<mpsc::Sender<()>>,
}

impl Drop for Shutdown {
    fn drop(&mut self) {
        if let Some(timer) = self.timer.upgrade() {
            let _ = timer.send(());
        }
        for slot in &self.slots {
            stop(slot);
        }
    }
}

pub struct StartupServer {
    name: String,
    source: &'static str,
    config: Config,
    shadowed_user: Option<String>,
    plugin: Option<Plugin>,
}

impl StdioConfig {
    pub fn command_line(&self) -> String {
        std::iter::once(&self.command)
            .chain(&self.args)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Drops from the entries of a scope every server whose name a command-line (`--mcp-config`)
/// server holds, so the shadowed server is never asked about or started. The shell reads the
/// project entries through this before it asks about them.
pub fn without_dynamic<C>(
    mut project: Map<String, Value>,
    dynamic: &[(String, C)],
) -> Map<String, Value> {
    for (name, _) in dynamic {
        project.shift_remove(name);
    }
    project
}

/// The entries the configuration declares outside the command line, by scope and each in its
/// file's order: `user` and `local` from the profile's state file, `project` from `.mcp.json`.
#[derive(Default)]
pub struct Scopes {
    pub user: Map<String, Value>,
    pub project: Map<String, Value>,
    pub local: Map<String, Value>,
}

impl Scopes {
    pub fn is_empty(&self) -> bool {
        self.user.is_empty() && self.project.is_empty() && self.local.is_empty()
    }

    /// One declaration per name, with its scope's source: the local scope's over the project's
    /// over the user's (fixtures/protocols/mcp-scopes-print.json expected.rule), and none for a
    /// name a command-line server holds. The scopes stand in the order user, project, local; a
    /// name several of them declare keeps the place of the first, which is read from the
    /// comparator's code and is not recorded.
    fn selected<C>(self, dynamic: &[(String, C)]) -> Vec<(String, &'static str, Value)> {
        one_per_name([self.user, self.project, self.local], dynamic)
    }
}

/// The choice by name `Scopes::selected` describes, over the user, project and local scopes in
/// that order, for whatever form the caller holds a scope's entries in.
fn one_per_name<S: IntoIterator<Item = (String, E)>, E, C>(
    scopes: [S; 3],
    dynamic: &[(String, C)],
) -> Vec<(String, &'static str, E)> {
    let mut selected: Vec<(String, &'static str, E)> = Vec::new();
    for (source, entries) in ["user", "project", "local"].into_iter().zip(scopes) {
        for (name, entry) in entries {
            if dynamic.iter().any(|(held, _)| *held == name) {
                continue;
            }
            match selected.iter_mut().find(|(earlier, ..)| *earlier == name) {
                Some(declared) => *declared = (name, source, entry),
                None => selected.push((name, source, entry)),
            }
        }
    }
    selected
}

impl From<(String, StdioConfig)> for StartupServer {
    fn from((name, config): (String, StdioConfig)) -> Self {
        Self {
            name,
            source: "dynamic",
            config: config.transport(),
            shadowed_user: None,
            plugin: None,
        }
    }
}

struct Pending {
    name: String,
    remote: bool,
    source: &'static str,
    slot: Slot,
    worker: io::Result<thread::JoinHandle<Connection>>,
}

/// Connect independently but resolve collisions and emit notices in configuration order.
pub struct Startup {
    deadline: Instant,
    pending: Vec<Pending>,
}

impl Startup {
    /// The servers of an interactive launch: one declaration per name as `Scopes::selected`
    /// chooses it, then the command line's. `user` and `local` are the state file's entries as
    /// they stand, `project` the `.mcp.json` servers the launch may start. The choice between the
    /// user and the local declaration of a name is made before either is interpreted, so a local
    /// entry the shell cannot start still hides the user's (the comparator merges the
    /// declarations as they are), unless it is no declaration at all (`declares`); an entry that
    /// cannot be started is left out without a word, as `project_configs` leaves it out.
    pub fn servers(
        user: Map<String, Value>,
        project: Vec<(String, Config)>,
        local: Map<String, Value>,
        dynamic: Vec<(String, StdioConfig)>,
    ) -> Vec<StartupServer> {
        Self::shell_servers(
            user,
            project,
            local,
            dynamic
                .into_iter()
                .map(|(name, config)| (name, ShellConfig(config.transport())))
                .collect(),
        )
    }

    /// The same selection, including explicit HTTP declarations at launch; none in safe mode, the
    /// command line's included.
    pub fn shell_servers(
        user: Map<String, Value>,
        project: Vec<(String, Config)>,
        local: Map<String, Value>,
        dynamic: Vec<(String, ShellConfig)>,
    ) -> Vec<StartupServer> {
        if safe_mode::on() {
            return Vec::new();
        }
        let saved = |entries: Map<String, Value>| -> Vec<(String, Option<Config>)> {
            let read = |(name, entry): (String, Value)| {
                let config = file_config(&name, entry);
                (name, config)
            };
            let declared = entries.into_iter().filter(|(_, entry)| declares(entry));
            declared.map(read).collect()
        };
        let approved = |(name, config)| (name, Some(config));
        let project = project.into_iter().map(approved).collect();
        let user = saved(user);
        // Retain only the command line needed for the user/local conflict diagnostic, which is
        // recorded for two stdio servers.
        let mut shadowed = BTreeMap::new();
        for (name, config) in &user {
            if let (Some(Config::Stdio(config, _)), true) = (config, local.contains_key(name)) {
                shadowed.insert(name.clone(), config.command_line());
            }
        }
        let scopes = one_per_name([user, project, saved(local)], &dynamic).into_iter();
        let scopes = scopes.filter_map(|(name, source, config)| {
            let config = config?;
            let shadowed_user = match &config {
                Config::Stdio(config, _) if source == "local" => shadowed
                    .remove(&name)
                    .filter(|user| *user != config.command_line()),
                _ => None,
            };
            Some(StartupServer {
                name,
                source,
                config,
                shadowed_user,
                plugin: None,
            })
        });
        scopes
            .chain(dynamic.into_iter().map(|(name, config)| StartupServer {
                name,
                source: "dynamic",
                config: config.transport(),
                shadowed_user: None,
                plugin: None,
            }))
            .collect()
    }

    /// A launch's inline plugin servers follow its other servers, with the same names and
    /// plugin environment as in print mode.
    pub(super) fn plugin_servers(
        plugins: Vec<(&Plugin, Map<String, Value>)>,
    ) -> Vec<StartupServer> {
        plugins
            .into_iter()
            .filter(|(plugin, _)| plain_name(&plugin.name))
            .flat_map(|(plugin, entries)| {
                entries.into_iter().filter_map(move |(name, entry)| {
                    let config = file_config(&name, entry)?;
                    Some(StartupServer {
                        name: format!("plugin:{}:{name}", plugin.name),
                        source: "plugin",
                        config,
                        shadowed_user: None,
                        plugin: Some(plugin.clone()),
                    })
                })
            })
            .collect()
    }

    /// Stdio launch prompts retain their existing wait for the inventory.
    pub fn waits_for_inventory(&self) -> bool {
        self.pending.iter().any(|pending| !pending.remote)
    }

    pub fn remote_names(&self) -> Vec<String> {
        self.pending
            .iter()
            .filter(|pending| pending.remote)
            .map(|pending| pending.name.clone())
            .collect()
    }

    pub fn begin<S: Into<StartupServer>>(servers: Vec<S>, workspace: &Path) -> (Self, Shutdown) {
        Self::begin_until(
            servers,
            workspace,
            Instant::now() + START_LIMIT,
            thread::Builder::new(),
        )
    }

    fn begin_until<S: Into<StartupServer>>(
        servers: Vec<S>,
        workspace: &Path,
        deadline: Instant,
        timer_thread: thread::Builder,
    ) -> (Self, Shutdown) {
        let mut pending = Vec::new();
        // Only workers keep the sender alive. The last one disconnects the
        // timer even when the shell is in a modal loop and never polls.
        let (sender, timer) = mpsc::channel();
        let sender = Arc::new(sender);
        let mut shutdown = Shutdown {
            slots: Vec::new(),
            timer: Arc::downgrade(&sender),
        };
        for server in servers {
            let StartupServer {
                name,
                source,
                config,
                shadowed_user,
                plugin,
            } = server.into();
            let workspace = workspace.to_owned();
            let slot = Slot::default();
            shutdown.slots.push(slot.clone());
            let process_slot = slot.clone();
            let sender = sender.clone();
            let remote = !matches!(&config, Config::Stdio(..));
            let remote_name = name.clone();
            let worker = thread::Builder::new().spawn(move || {
                let _until_finished = sender;
                let mut config = match config {
                    Config::Http(config) => {
                        return http::connect(remote_name, config, &mut Refused::new());
                    }
                    Config::InvalidHttp(field) => {
                        return Err(Error::Http(http::Fault::InvalidCharacter(field)));
                    }
                    Config::Stdio(config, _) => config,
                };
                session_names(&mut config.env, &workspace, "cli");
                let (peer, tools) = Peer::connect_in_slot(
                    &config,
                    &workspace,
                    plugin.as_ref(),
                    deadline,
                    &process_slot,
                    Discovery::Interactive,
                    None,
                )?;
                let managed = Peer {
                    launch: None,
                    info: peer.info.clone(),
                    transport: Transport::Interactive {
                        shadowed_user,
                        config: Arc::new(config),
                        live: Arc::new(Mutex::new(Some(peer))),
                    },
                    relisted: None,
                    apart: Default::default(),
                    again: Default::default(),
                };
                Ok((managed, tools))
            });
            pending.push(Pending {
                name,
                remote,
                source,
                slot,
                worker,
            });
        }
        let slots = shutdown.slots.clone();
        // If the timer cannot start, poll still expires unfinished connections.
        let _ = timer_thread.spawn(move || {
            let mut next = deadline;
            while timer.recv_timeout(next.saturating_duration_since(Instant::now()))
                == Err(mpsc::RecvTimeoutError::Timeout)
            {
                for slot in &slots {
                    expire(slot, deadline);
                }
                let Some(later) = slots
                    .iter()
                    .filter_map(|slot| {
                        let slot = slot.lock().unwrap_or_else(|e| e.into_inner());
                        slot.retry_deadline.filter(|_| !slot.closed && !slot.ready)
                    })
                    .min()
                else {
                    break;
                };
                next = later;
            }
        });
        (Self { deadline, pending }, shutdown)
    }

    pub fn poll(&mut self) -> Option<(Client, Vec<String>)> {
        let mut waiting = false;
        for pending in &self.pending {
            if pending.worker.as_ref().is_ok_and(|w| !w.is_finished())
                && (Instant::now() < self.deadline || !expire(&pending.slot, self.deadline))
            {
                waiting = true;
            }
        }
        if waiting {
            return None;
        }
        let entries = self.pending.drain(..).map(
            |Pending {
                 name,
                 remote,
                 source,
                 slot,
                 worker,
             }| {
                let connect = move |_: &mut Refused| {
                    let worker = worker?;
                    if let Some(error) = slot
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .timeout
                        .take()
                    {
                        return Err(error);
                    }
                    // An HTTP worker has no process to terminate on expiry. Do not
                    // join it on the shell thread while its bounded request winds down.
                    if remote && !worker.is_finished() {
                        return Err(Error::Timeout);
                    }
                    worker
                        .join()
                        .unwrap_or_else(|_| Err(Error::Failed("MCP startup worker stopped".into())))
                };
                (name, source, Some(connect))
            },
        );
        let mut notices = Vec::new();
        let client = Client::assemble(entries, "cli", &mut notices);
        Some((client, notices))
    }
}

/// The names a started server finds beside the inherited environment (ADR 0046, and ADR 0037 as
/// amended there): Ryuzi's counterparts of three names the comparator sets
/// (fixtures/protocols/mcp-client-lifecycle-print.json lists them). A value the configuration
/// gives under one of these names stays.
fn session_names(env: &mut BTreeMap<String, String>, workspace: &Path, entrypoint: &str) {
    for (name, value) in [
        ("RYUZI", "1".to_owned()),
        ("RYUZI_ENTRYPOINT", entrypoint.to_owned()),
        ("RYUZI_PROJECT_DIR", workspace.display().to_string()),
    ] {
        env.entry(name.to_owned()).or_insert(value);
    }
}

/// Adds the listed `tools` to `server`: a tool without a name is skipped, and so is one whose
/// full name another tool already holds, each with a notice. Both a server's first list and a
/// list after a change come through here. Only the first list prefers an unchanged name over a
/// rewritten one of the same server: after a change, the tool already offered keeps its name.
fn admit(
    server: &mut Server,
    tools: Vec<Tool>,
    owners: &mut Owners,
    notices: &mut Vec<String>,
    first: bool,
) {
    let count = tools.iter().filter(|tool| tool.name.is_empty()).count();
    if count > 0 {
        let noun = if count == 1 { "tool" } else { "tools" };
        notices.push(format!(
            "MCP server {:?} skipped {count} {noun} without a name. First: \"\".",
            server.name
        ));
    }
    for mut tool in tools.into_iter().filter(|tool| !tool.name.is_empty()) {
        let full = server.full_name(&tool);
        if let Some(&(ref earlier, index)) = owners.get(&full) {
            if first && earlier == &server.name && plain_name(&tool.name) {
                let previous: &mut Tool = &mut server.tools[index];
                if !plain_name(&previous.name) {
                    std::mem::swap(previous, &mut tool);
                }
            }
            notices.push(format!(
                "MCP tool {:?} of server {:?} is not offered: {full:?} is already a tool of {earlier:?}.",
                tool.name, server.name
            ));
            continue;
        }
        owners.insert(full, (server.name.clone(), server.tools.len()));
        server.tools.push(tool);
    }
}

impl Client {
    /// `entrypoint` is the launch's entry point as the journal names it.
    pub fn start(
        scopes: Scopes,
        dynamic: Vec<(String, Dynamic)>,
        plugins: Vec<(&Plugin, Map<String, Value>)>,
        workspace: &Path,
        entrypoint: &str,
        notices: &mut Vec<String>,
    ) -> Self {
        // A scope's server whose name a command-line server holds is dropped, and the scopes'
        // servers stand before the command line's; the interactive shell's session must match.
        let servers = scopes
            .selected(&dynamic)
            .into_iter()
            .map(|(name, source, entry)| {
                let config = file_config(&name, entry);
                (name, source, config, None)
            });
        let dynamic = dynamic
            .into_iter()
            .map(|(name, config)| (name, "dynamic", Some(config.transport()), None));
        let plugins = plugins.into_iter().flat_map(|(plugin, entries)| {
            entries.into_iter().map(move |(name, entry)| {
                let config = file_config(&name, entry).filter(|_| plain_name(&plugin.name));
                let name = format!("plugin:{}:{name}", plugin.name);
                (name, "plugin", config, Some(plugin))
            })
        });
        let entries =
            servers
                .chain(dynamic)
                .chain(plugins)
                .map(|(name, source, config, plugin)| {
                    let server = name.clone();
                    let connect = config.map(|config| {
                        move |refused: &mut Refused| match config {
                            Config::Http(mut config) => {
                                // Print mode's connection, as a stdio server's here is.
                                config.unattended = true;
                                http::connect(server, config, refused)
                            }
                            Config::InvalidHttp(field) => {
                                Err(Error::Http(http::Fault::InvalidCharacter(field)))
                            }
                            Config::Stdio(mut config, timeout) => {
                                session_names(&mut config.env, workspace, entrypoint);
                                let (mut peer, tools) = Peer::connect(&config, workspace, plugin)?;
                                if source == "dynamic" {
                                    peer.launch = Some(Box::new(Launch {
                                        config,
                                        workspace: workspace.into(),
                                        timeout,
                                        closed: false,
                                    }));
                                }
                                Ok((peer, tools))
                            }
                        }
                    });
                    (name, source, connect)
                });
        Self::assemble(entries, entrypoint, notices)
    }

    /// Starts the server `name` that a definition of `--agents` declares as `entry`, as a server
    /// of `--mcp-config` is started: both are the command line's (ADR 0052). A character that a
    /// tool's name cannot have becomes an underscore, and a member that is no part of a stdio
    /// declaration is ignored (fixtures/background/agent-mcp-servers-print.json, schema-name and
    /// schema-extra). None when it does not start; the debug log says why.
    pub fn own(name: &str, entry: &Value, workspace: &Path, entrypoint: &str) -> Option<Self> {
        let plain = |c: char| match plain_name(c.encode_utf8(&mut [0; 4])) {
            true => c,
            false => '_',
        };
        let name: String = name.chars().map(plain).collect();
        let mut entry = entry.clone();
        if entry["type"].is_null() || entry["type"] == "stdio" {
            let members = entry.as_object_mut()?;
            members.retain(|member, _| {
                matches!(member.as_str(), "command" | "args" | "env" | "timeout")
            });
        }
        let config = Dynamic::dynamic(&name, &entry).ok()?;
        let given = vec![(name, config)];
        let saved = Scopes::default();
        let client = Self::start(saved, given, vec![], workspace, entrypoint, &mut vec![]);
        (!client.peers.is_empty()).then_some(client)
    }

    fn assemble<F: FnOnce(&mut Refused) -> Connection>(
        entries: impl Iterator<Item = (String, &'static str, Option<F>)>,
        entrypoint: &str,
        notices: &mut Vec<String>,
    ) -> Self {
        let mut peers = BTreeMap::new();
        let mut refused = BTreeMap::new();
        let mut servers = Vec::new();
        let mut needs_auth = Vec::new();
        let mut prefixes = BTreeMap::new();
        // Preferring unchanged names is Ryuzi's own choice, supported by neither
        // a recording nor a reading of the comparator's code. A saved rule names
        // the rewritten full name and follows whichever tool of that server has it.
        let mut candidates = Vec::new();
        for (name, source, connect) in entries {
            let server = Server {
                name,
                source,
                display_name: None,
                instructions: None,
                tools: Vec::new(),
            };
            // A failed connection still reserves the names its permission rules refer to.
            let prefix = server.tool_prefix();
            let owner = prefixes
                .entry(prefix)
                .or_insert_with(|| (server.name.clone(), candidates.len()));
            if !plain_name(&owner.0) && plain_name(&server.name) {
                *owner = (server.name.clone(), candidates.len());
            }
            candidates.push((server, connect));
        }
        let mut owners = BTreeMap::new();
        for (index, (mut server, connect)) in candidates.into_iter().enumerate() {
            let name = &server.name;
            let (earlier, owner) = &prefixes[&server.tool_prefix()];
            if name != earlier {
                notices.push(format!(
                    "MCP server {name:?} was not started: its tool names would be the same as those of {earlier:?}."
                ));
                servers.push(server);
                continue;
            }
            if *owner != index {
                notices.push(format!(
                    "MCP server {name:?} was not started: another server already has that name."
                ));
                continue;
            }
            if let Some(connect) = connect {
                match connect(&mut refused) {
                    Ok((mut peer, tools)) => {
                        if peer.info.name.is_empty() {
                            peer.info.name.clone_from(name);
                        }
                        server.display_name = Some(peer.info.name.clone());
                        server.instructions = peer.info.instructions.take();
                        admit(&mut server, tools, &mut owners, notices, true);
                        peers.insert(server.name.clone(), peer);
                    }
                    Err(Error::Http(http::Fault::NeedsAuth | http::Fault::Forbidden(_))) => {
                        needs_auth.push(name.clone())
                    }
                    Err(Error::Http(http::Fault::InvalidCharacter(field))) => notices.push(
                        format!("MCP server {name:?} failed: invalid character in {field}."),
                    ),
                    Err(error) => {
                        if let Error::Http(http::Fault::ProxyAuth(legacy)) = &error {
                            let reason = if *legacy {
                                "SSE error: Non-200 status code (407)"
                            } else {
                                "Error POSTing to endpoint:"
                            };
                            server.instructions = Some(format!("{name} (407): {reason:?}"));
                        }
                        if matches!(error, Error::Http(http::Fault::SseTunnelForbidden)) {
                            server.instructions = Some(format!(
                                "{name}: \"SSE error: Proxy refused to open a tunnel: 403 Forbidden\""
                            ));
                        }
                        if let Error::Http(http::Fault::Tunnel(status @ (403 | 407))) = &error {
                            let reason = if *status == 403 {
                                "403 Forbidden"
                            } else {
                                "407 Proxy Authentication Required"
                            };
                            server.instructions = Some(format!(
                                "{name} (ERR_PROXY_TUNNEL): \"Proxy refused to open a tunnel: {reason}\""
                            ));
                        }
                        if matches!(error, Error::Http(http::Fault::Refused)) {
                            server.instructions = Some(format!(
                                "{name} (ECONNREFUSED): \"ECONNREFUSED: Unable to connect. Is the computer able to access the url?\""
                            ));
                        }
                        if matches!(error, Error::StdioClosed(_)) {
                            server.instructions =
                                Some(format!("{name} (CONNECTION_CLOSED): \"Connection closed\""));
                        }
                        if !matches!(error, Error::Http(_)) {
                            stdio::record(name, &error);
                        }
                        if entrypoint == "cli"
                            || matches!(error, Error::Timeout | Error::StdioTimeout(_))
                        {
                            let reason = stdio::reason(&error);
                            notices.push(if reason.is_empty() {
                                format!("MCP server {name:?} failed to start.")
                            } else {
                                format!("MCP server {name:?} failed: {reason}.")
                            });
                        }
                    }
                }
            }
            servers.push(server);
        }
        Self {
            servers,
            needs_auth,
            peers,
            refused,
            owners,
            added: Vec::new(),
        }
    }

    /// Takes up `server`'s tools listed again after a list change, through the checks of its
    /// first list ([`admit`]), and returns the full names it adds. A tool already offered keeps
    /// its first definition, but one listed without the hint that it only reads loses the hint, so
    /// that plan mode asks again. One that is no longer listed stays offered: a call of it goes to
    /// the server, which answers it. Neither case is recorded
    /// (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json coverage); this keeps
    /// the list Ryuzi has.
    ///
    /// Two bounds hold for the whole Session, both Ryuzi's and not recorded: a server never holds
    /// more than the start-up cap of [`TOOL_LIMIT`] tools, the later ones skipped as at start-up,
    /// and a name the Session holds is never admitted again, so a different description or
    /// schema under it changes nothing the user may already have approved.
    fn relist(&mut self, server: &str, tools: Vec<Tool>) -> Vec<String> {
        let Some(server) = self.servers.iter_mut().find(|s| s.name == server) else {
            return Vec::new();
        };
        let writes = tools.iter().filter(|tool| !tool.read_only);
        let writes: BTreeSet<&str> = writes.map(|tool| tool.name.as_str()).collect();
        for held in &mut server.tools {
            held.read_only &= !writes.contains(held.name.as_str());
        }
        let known: BTreeSet<&str> = server.tools.iter().map(|t| t.name.as_str()).collect();
        let room = TOOL_LIMIT.saturating_sub(server.tools.len());
        let new = tools
            .into_iter()
            .filter(|tool| !known.contains(tool.name.as_str()))
            .take(room)
            .collect();
        let before = server.tools.len();
        // Ryuzi has no place to show a notice during a Turn; the tools are skipped all the same.
        admit(server, new, &mut self.owners, &mut Vec::new(), false);
        server.tools[before..]
            .iter()
            .map(|tool| server.full_name(tool))
            .collect()
    }

    /// Whether `server` lists `tool` under the full name `call` gives.
    fn lists(&self, server: &str, tool: &str, call: &ToolUse) -> bool {
        self.servers.iter().any(|s| {
            s.name == server
                && s.tools
                    .iter()
                    .any(|t| t.name == tool && s.full_name(t) == call.name)
        })
    }

    /// Takes up what the calls that ran apart left ([`Peer::start_call`]), as a call that was
    /// waited for leaves it: a server they started again, a server's tools listed again, and a
    /// server to start again.
    fn settle(&mut self) {
        let mut relisted = Vec::new();
        for (name, peer) in &mut self.peers {
            // While a call starts the server, there is nothing to take up yet.
            let started = unless_held(&peer.again)
                .and_then(|mut again| again.as_mut()?.as_mut().ok()?.peer.take());
            if let Some(started) = started {
                peer.replace(started);
            }
            let left = std::mem::take(&mut *lock(&peer.apart));
            if let Some(saved) = peer.launch.as_mut().filter(|_| left.closed) {
                saved.closed = true;
            }
            relisted.extend(left.relisted.map(|tools| (name.clone(), tools)));
        }
        for (server, tools) in relisted {
            let added = self.relist(&server, tools);
            self.added.extend(added);
        }
    }

    /// The connected servers, in configuration order, with how they were configured and the
    /// tools they offer. A failed or still-connecting server is not listed.
    pub fn started_servers(&self) -> Vec<StartedServer> {
        self.servers
            .iter()
            .filter_map(|server| {
                let peer = self.peers.get(&server.name)?;
                let (control, shadowed_user) = match &peer.transport {
                    Transport::Interactive {
                        config,
                        live,
                        shadowed_user,
                    } => (Some((config.clone(), live.clone())), shadowed_user.clone()),
                    _ => (None, None),
                };
                Some(StartedServer {
                    name: server.name.clone(),
                    source: server.source,
                    tools: server.tools.iter().map(|tool| tool.name.clone()).collect(),
                    control,
                    shadowed_user,
                    shutdown: None,
                    disabled: false,
                })
            })
            .collect()
    }
}

type LivePeer = Arc<Mutex<Option<Peer>>>;

/// The panel controls only the process selected at startup, never a re-read declaration.
pub struct StartedServer {
    pub name: String,
    pub source: &'static str,
    pub tools: Vec<String>,
    control: Option<(Arc<StdioConfig>, LivePeer)>,
    pub shadowed_user: Option<String>,
    shutdown: Option<Shutdown>,
    pub disabled: bool,
}

impl StartedServer {
    pub fn config(&self) -> Option<&StdioConfig> {
        self.control.as_ref().map(|(config, _)| config.as_ref())
    }

    pub fn reconnect(&self, workspace: &Path) -> Option<(Startup, Shutdown)> {
        let config = self.config()?.clone();
        Some(Startup::begin(vec![(self.name.clone(), config)], workspace))
    }

    /// Keep the admitted tool definitions and their owners. Reconnect replaces only the peer.
    pub fn replace(&mut self, mut client: Client, shutdown: Shutdown) -> bool {
        let Some(peer) = client.peers.remove(&self.name) else {
            return false;
        };
        let Transport::Interactive { live, .. } = peer.transport else {
            return false;
        };
        let Some((_, current)) = &self.control else {
            return false;
        };
        let Some(replacement) = lock(&live).take() else {
            return false;
        };
        let mut current = lock(current);
        let Some(peer) = current.as_mut() else {
            return false;
        };
        peer.replace(replacement);
        self.shutdown = Some(shutdown);
        true
    }

    pub fn disable(&mut self) {
        if let Some((_, live)) = &self.control {
            lock(live).take();
            self.shutdown = None;
            self.disabled = true;
        }
    }
}

impl Mcp for Client {
    fn is_stdio(&self, server: &str) -> bool {
        self.peers
            .get(server)
            .is_some_and(|peer| !matches!(peer.transport, Transport::Http(_)))
    }

    fn servers(&self) -> &[Server] {
        &self.servers
    }

    fn needs_auth(&self) -> &[String] {
        &self.needs_auth
    }

    fn refused_server(&self, name: &str) -> Option<String> {
        // A server or tool name may itself contain "__". Never guess between peers.
        let mut candidates = self.servers.iter().filter(|server| {
            name.strip_prefix(&server.tool_prefix())
                .is_some_and(plain_name)
        });
        let prefix = candidates.next()?.tool_prefix();
        // A server skipped for a colliding name shares the prefix of the one assembled in its
        // place and is never started, so it is no other candidate.
        if candidates.any(|server| server.tool_prefix() != prefix) {
            return None;
        }
        // Sign-in failures retry on demand. Transient failures wait for
        // the next scheduled attempt.
        self.servers
            .iter()
            .find(|server| {
                server.tool_prefix() == prefix && self.refused.contains_key(&server.name)
            })
            .map(|server| server.name.clone())
    }

    fn retry_unavailable(&mut self, server: &str) -> Option<Retry> {
        let refused = self.refused.get(server)?.clone();
        Some(Box::new(move |cancel| {
            lock(&refused).retry_initialize(cancel)
        }))
    }

    fn call(&mut self, server: &str, tool: &str, call: &ToolUse) -> Result<CallResult, String> {
        self.call_with_cancel(server, tool, call, &Cancel::default())
    }

    fn call_with_cancel(
        &mut self,
        server: &str,
        tool: &str,
        call: &ToolUse,
        cancel: &Cancel,
    ) -> Result<CallResult, String> {
        self.settle();
        if !self.lists(server, tool, call) {
            return Err(format!("MCP tool {} is unavailable", call.name));
        }
        let peer = self
            .peers
            .get_mut(server)
            .ok_or_else(|| format!("MCP server {server} is unavailable"))?;
        let result = peer.call_until_cancel(
            tool,
            Value::Object(call.input.clone()),
            &call.id,
            Some(cancel),
        );
        let timeout = peer.launch.as_ref().and_then(|l| l.timeout);
        if let Some(tools) = peer.relisted.take() {
            let added = self.relist(server, tools);
            self.added.extend(added);
        }
        answered(server, tool, timeout, result)
    }

    fn start_call(
        &mut self,
        server: &str,
        tool: &str,
        call: &ToolUse,
        cancel: &Cancel,
        tasks: Tasks,
    ) -> Option<mpsc::Receiver<Answer>> {
        self.settle();
        let listed = self.lists(server, tool, call);
        let peer = self.peers.get_mut(server).filter(|_| listed)?;
        peer.start_call(
            server,
            tool,
            Value::Object(call.input.clone()),
            &call.id,
            cancel,
            tasks,
        )
    }

    fn take_added(&mut self) -> Vec<String> {
        self.settle();
        std::mem::take(&mut self.added)
    }
}

/// What a call's `result` gives the tool loop, for the call of `tool` of `server` with the
/// launch's `timeout`: a timeout as a plain failure, any other failure as its text.
fn answered(
    server: &str,
    tool: &str,
    timeout: Option<Duration>,
    result: Result<CallResult, Error>,
) -> Result<CallResult, String> {
    if let (Err(Error::Timeout), Some(timeout)) = (&result, timeout) {
        return Ok(plain_failure(format!(
            "MCP server {server:?} tool {tool:?} timed out after {}s",
            timeout.as_secs_f64()
        )));
    }
    result.map_err(|error| why(server, error))
}

/// Why a request to `server` failed, as a call's result says it.
fn why(server: &str, error: Error) -> String {
    match error {
        Error::Failed(text) | Error::StdioClosed(text) => text,
        Error::Timeout | Error::StdioTimeout(_) => "MCP request timed out".into(),
        Error::Http(_) => format!("MCP server {server:?} request failed"),
        Error::Rpc(error) => error["message"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| error.to_string()),
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        for peer in std::mem::take(&mut self.peers).into_values() {
            peer.close();
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    Timeout,
    StdioTimeout(String),
    StdioClosed(String),
    Failed(String),
    Rpc(Value),
    Http(http::Fault),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

pub struct Peer {
    launch: Option<Box<Launch>>,
    pub info: ServerInfo,
    transport: Transport,
    /// The tools listed again after a list change that the last call took up.
    relisted: Option<Vec<Tool>>,
    /// What the calls that ran apart left for the server's next use ([`Client::settle`]).
    apart: Arc<Mutex<Left>>,
    again: Again,
}

/// The server that takes the place of a closed one. The call that starts it has this meanwhile,
/// and the others that need the server wait for it. A server that could not be started stays so:
/// the comparator tries only a server with an address again by itself (chunk-bh762e2f.js `Mn` and
/// `Fo`, chunk-m334g0ej.js `D7n`; read from the source, not recorded).
type Again = Arc<Mutex<Option<Result<Started, Error>>>>;

/// A server that a call started again.
struct Started {
    /// The server until it has taken its place ([`Client::settle`]).
    peer: Option<Peer>,
    /// What each call that waited for the start uses, and where it leaves what it leaves.
    call: PipeCall,
    apart: Arc<Mutex<Left>>,
}

/// What a call over a stdio server's pipe leaves for the server's next use.
#[derive(Default)]
struct Left {
    /// The tools listed again after a list change that the call took up.
    relisted: Option<Vec<Tool>>,
    /// Whether the server closed its output: the next call starts it again.
    closed: bool,
}

type StdioProtocol = Protocol<Pipes<PipeWriter>>;

#[derive(Clone, Copy)]
enum Discovery {
    Print,
    Interactive,
    Restart,
}

#[derive(Clone)]
struct Launch {
    config: StdioConfig,
    workspace: PathBuf,
    timeout: Option<Duration>,
    closed: bool,
}

const TIMEOUT_REASON: &str = "SdkError: Request timed out";

fn cancellation(id: Value, reason: &str) -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/cancelled",
        "params":{"requestId":id,"reason":reason}})
}

fn plain_failure(message: String) -> CallResult {
    CallResult {
        content: vec![json!({"type":"text","text":message})],
        is_error: true,
        plain_error: true,
        reconnected_server: None,
    }
}

enum Transport {
    Interactive {
        shadowed_user: Option<String>,
        config: Arc<StdioConfig>,
        live: LivePeer,
    },
    // Fields drop in order. Close stdin before waiting for the server to exit. The calls that
    // run and the listing after a list change have holds of their own on the protocol; the
    // relister closes stdin first, without waiting for any of them.
    Stdio {
        _relister: Relister,
        protocol: Box<StdioProtocol>,
        process: Owner,
    },
    Http(Arc<Mutex<Option<Protocol<http::Session>>>>),
}

/// The Peer's hold on its server's process. A call that runs apart holds the process too: the
/// Peer's end ends it under that call, which then finds the server's output closed.
struct Owner(Arc<stdio::Process>);

impl Drop for Owner {
    fn drop(&mut self) {
        // The last to hold the process ends it by dropping it.
        if Arc::strong_count(&self.0) > 1 {
            self.0.finish();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// What `mutex` holds, unless somebody has it now.
fn unless_held<T>(mutex: &Mutex<T>) -> Option<std::sync::MutexGuard<'_, T>> {
    match mutex.try_lock() {
        Ok(held) => Some(held),
        Err(TryLockError::Poisoned(held)) => Some(held.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// What a call over a stdio server's pipe uses: its own hold on the protocol, so that it is sent
/// while others wait and is stopped alone.
#[derive(Clone)]
struct PipeCall {
    protocol: StdioProtocol,
    process: Arc<stdio::Process>,
    /// The launch's time limit of a call, for a server the launch declared.
    timeout: Option<Duration>,
    launched: bool,
}

impl PipeCall {
    /// Makes the call of `name` with `arguments` and gives its reply with what it left: with
    /// `tasks` the call declares the Tasks extension, and the reply may be the server's Task of
    /// it. The call follows `cancel`; one that runs `apart` and is cancelled before it is sent is
    /// not sent.
    fn make(
        &mut self,
        name: &str,
        arguments: &Value,
        tool_use_id: &str,
        cancel: Option<&Cancel>,
        apart: bool,
        tasks: bool,
    ) -> (Result<Replied, Error>, Left) {
        if apart && cancel.is_some_and(Cancel::is_cancelled) {
            return (Err(Error::Failed(CANCELLED.into())), Left::default());
        }
        let pipe = &mut self.protocol;
        pipe.io.cancel = cancel.cloned();
        pipe.io.apart = apart;
        let deadline = self.timeout.map(|d| Instant::now() + d);
        let result = pipe.call_for(name, arguments, tool_use_id, deadline, tasks);
        pipe.io.cancel = None;
        if matches!(result, Err(Error::Timeout)) {
            // The request that timed out is the call's last: a server that asks takes more.
            let last = pipe.next_id - 1;
            let _ = pipe.io.send(&cancellation(json!(last), TIMEOUT_REASON));
        }
        let left = self.after();
        let result = match result {
            Err(Error::Rpc(error)) if self.launched => Ok(Replied::Result(plain_failure(
                self.process
                    .clean(error["message"].as_str().unwrap_or("MCP request failed")),
            ))),
            other => other.map_err(|error| self.process.mask(error)),
        };
        (result, left)
    }

    /// What a use of the pipe leaves for the server's next use. A listing that follows the
    /// answer is taken up by a later call: the second request of the recorded Turn has no
    /// announcement (fixtures/protocols/mcp-stdio-list-changed-print.json expected.rule). A
    /// server that closed its output or was ended gives none.
    fn after(&mut self) -> Left {
        let io = &mut self.protocol.io;
        let relisted = io.listed.take();
        let Some(ended) = io.shared.waiting.ended() else {
            return Left {
                relisted,
                closed: false,
            };
        };
        self.process.end_tree();
        io.shared.relisted.end();
        Left {
            relisted: None,
            closed: ended.eof,
        }
    }

    /// Asks the server for the state of its `task`: its reply, and whether the server can still
    /// be asked; none when `cancel` was set before one came. What it leaves is kept in `apart`.
    fn ask(
        &mut self,
        task: &ServerTask,
        cancel: &Cancel,
        apart: &Mutex<Left>,
    ) -> Option<(Result<Value, Error>, bool)> {
        if cancel.is_cancelled() {
            return None;
        }
        let pipe = &mut self.protocol;
        pipe.io.cancel = Some(cancel.clone());
        pipe.io.apart = true;
        pipe.io.left = Some(task.left.clone());
        let reply = pipe.ask_task(&task.id, Instant::now() + POLL_LIMIT);
        pipe.io.cancel = None;
        pipe.io.left = None;
        let live = pipe.io.shared.waiting.ended().is_none();
        leave(apart, self.after());
        (reply.is_ok() || !cancel.is_cancelled()).then_some((reply, live))
    }

    /// Sends `stop`, the request that cancels a Task of the server, without waiting for its
    /// answer. A server whose input is closed has ended with its Tasks.
    fn cancel_task(&mut self, mut stop: Value) {
        let Protocol { io, next_id, .. } = &mut self.protocol;
        stop["id"] = json!(io.allocate(next_id));
        let _ = io.send(&stop);
    }

    /// Asks the server about its `task` of a call until the Task ends: what the call is answered
    /// with. The first question goes at once, each later one after the time the server asks for;
    /// one that fails as a server's passing trouble does is asked again, up to [`POLL_FAILURES`]
    /// in a row. A Task that was `told` is then asked about for [`POLL_LOST`] more, and as long
    /// when the server says it does not know its ID (chunk-7meashx7.js `qs`). A stop cancels the
    /// Task on the server with `stop`, unless the Session leaves it there. So do an answer no Task
    /// has and a Task that asks for input, which Ryuzi cannot give (F12 R36, ticket 61); both fail.
    fn follow(
        &mut self,
        task: &ServerTask,
        told: bool,
        stop: Value,
        cancel: &Cancel,
        apart: &Mutex<Left>,
    ) -> Answer {
        let process = self.process.clone();
        let failed = |why: String| Answer::Done(Err(why));
        let said = |text: &Value| text.as_str().map(|text| process.clean(text));
        let limit = if told { POLL_LOST } else { Duration::ZERO };
        let mut failures = 0;
        // Since when the server gives no state of the Task.
        let mut lost: Option<Instant> = None;
        let mut gap = task.poll;
        let mut wait = Duration::ZERO;
        loop {
            let asked = pause(wait, cancel)
                .then(|| self.ask(task, cancel, apart))
                .flatten();
            let Some((reply, live)) = asked else {
                if !task.left.load(Ordering::SeqCst) {
                    self.cancel_task(stop);
                }
                return failed(CANCELLED.into());
            };
            wait = gap;
            let mut state = match reply {
                Ok(state) => state,
                Err(error) => {
                    failures += 1;
                    let unknown =
                        told && matches!(&error, Error::Rpc(error) if error["code"] == -32602);
                    if unknown || failures == POLL_FAILURES {
                        lost.get_or_insert_with(Instant::now);
                    }
                    let again = live && (unknown || may_pass(&error));
                    if again && lost.is_none_or(|lost| lost.elapsed() < limit) {
                        continue;
                    }
                    // A stdio request never fails as HTTP, which alone names its server.
                    let why = why("", process.mask(error));
                    return failed(match again {
                        true => format!(
                            "The server failed {failures} questions in a row about its task, \
                             which may still run: {why}"
                        ),
                        false => why,
                    });
                }
            };
            failures = 0;
            lost = None;
            if let Some(ms) = state["pollIntervalMs"].as_f64() {
                gap = poll_gap(Some(ms));
                wait = gap;
            }
            match state["status"].as_str() {
                Some("working") => {}
                Some("completed") if state["result"].is_object() || state["result"].is_null() => {
                    return match call_result(state["result"].take()) {
                        Ok(result) => {
                            let clean = |text: &str| process.clean(text);
                            Answer::Done(Ok(cleaned(result, clean)))
                        }
                        Err(_) => failed("Missing tool result content".into()),
                    };
                }
                Some("failed") => {
                    let why = said(&state["error"]["message"]);
                    let why = why.or_else(|| said(&state["statusMessage"]));
                    return failed(why.unwrap_or("The server's task gave no reason".into()));
                }
                Some("cancelled") => {
                    let why = said(&state["statusMessage"]);
                    return Answer::Cancelled(
                        why.unwrap_or("The server cancelled its task of this call".into()),
                    );
                }
                Some("input_required") => {
                    self.cancel_task(stop);
                    return failed(
                        "The server's task asks for input, which Ryuzi cannot give yet".into(),
                    );
                }
                _ => {
                    self.cancel_task(stop);
                    return failed(
                        "The server's answer about its task could not be read, so Ryuzi asked \
                         the server to cancel the task"
                            .into(),
                    );
                }
            }
        }
    }
}

/// The reply to a call: its result, or the Task the server made of it.
enum Replied {
    Result(CallResult),
    /// The Task, and the request that cancels it but for its ID, which must come last.
    Task {
        id: String,
        poll: Duration,
        stop: Value,
    },
}

/// The time between two questions about a Task whose server asks for `ms`.
fn poll_gap(ms: Option<f64>) -> Duration {
    ms.map_or(POLL_DEFAULT, |ms| {
        Duration::from_millis(ms.max(0.0) as u64).clamp(POLL_LEAST, POLL_MOST)
    })
}

/// Whether a question that failed with `error` may be answered when it is asked again: any
/// failure but an error answer that is not one of a server's passing ones (chunk-5fbtktph.js
/// `x2o`).
fn may_pass(error: &Error) -> bool {
    let Error::Rpc(error) = error else {
        return true;
    };
    let code = error["code"].as_i64();
    code.is_some_and(|code| {
        let passing = matches!(code, -32603 | -32700 | -32099..=-32000);
        passing && !matches!(code, -32021 | -32003)
    })
}

/// Waits `gap`, or until `cancel` is set: whether it was not.
fn pause(gap: Duration, cancel: &Cancel) -> bool {
    let until = Instant::now() + gap;
    loop {
        if cancel.is_cancelled() {
            return false;
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        thread::sleep(left.min(PIPE_POLL));
    }
}

/// Keeps what a use of a server's pipe `left` for its next use.
fn leave(apart: &Mutex<Left>, left: Left) {
    let mut apart = lock(apart);
    apart.closed |= left.closed;
    apart.relisted = left.relisted.or(apart.relisted.take());
}

/// The blocks and the error flag of a tool's result.
fn call_result(mut result: Value) -> Result<CallResult, Error> {
    let Some(Value::Array(content)) = result.get_mut("content").map(Value::take) else {
        return Err(Error::Failed("Missing tool result content".into()));
    };
    Ok(CallResult {
        content,
        is_error: result["isError"] == true,
        plain_error: false,
        reconnected_server: None,
    })
}

/// `result` with the text of a tool error as `clean` shows it.
fn cleaned(mut result: CallResult, clean: impl Fn(&str) -> String) -> CallResult {
    if result.is_error {
        for block in &mut result.content {
            if let Some(Value::String(text)) = block.get_mut("text") {
                *text = clean(text);
            }
        }
    }
    result
}

/// A stdio server's mark and input. Dropping it ends the wait for the next list change and closes
/// the server's input at once, whatever still waits for the server.
struct Relister {
    mark: Arc<Mark>,
    input: Input,
}

impl Drop for Relister {
    fn drop(&mut self) {
        self.mark.update(|state| state.closed = true);
        lock(&self.input).take();
    }
}

/// For a stdio server that declared tools.listChanged true, lists its tools again at once after
/// its notifications/tools/list_changed, beside the calls that wait
/// (fixtures/protocols/mcp-stdio-list-changed-print.json peerTranscript: the notification after
/// the call's answer, then tools/list). Notifications are coalesced in the [`Mark`]; several in a
/// row are not recorded. A failed listing keeps the tools Ryuzi has (the comparator's code keeps
/// them too, by static reading; not measured).
fn relist_stdio(mut protocol: StdioProtocol) {
    // The Relister ends this loop with the Peer, and the server's end a listing it runs. Without
    // the thread, nothing reacts.
    let _ = thread::Builder::new().spawn(move || {
        while protocol.io.mark.next() {
            let listed = protocol.list_tools(Instant::now() + START_LIMIT);
            // The answer to this listing took up the one before, which a failure keeps.
            let earlier = protocol.io.listed.take();
            if let Some(tools) = listed.ok().or(earlier) {
                protocol.io.shared.relisted.store(tools);
            }
        }
    });
}

impl Peer {
    // Keep the existing inventory and launch settings. The fresh protocol owns
    // the request IDs and any subsequent list changes.
    fn replace(&mut self, mut peer: Self) {
        peer.launch = self.launch.take();
        if let Some(saved) = &mut peer.launch {
            saved.closed = false;
        }
        *self = peer;
    }

    pub fn connect(
        config: &StdioConfig,
        workspace: &Path,
        plugin: Option<&Plugin>,
    ) -> Result<(Self, Vec<Tool>), Error> {
        Self::connect_until(config, workspace, plugin, Instant::now() + START_LIMIT)
    }

    fn connect_until(
        config: &StdioConfig,
        workspace: &Path,
        plugin: Option<&Plugin>,
        deadline: Instant,
    ) -> Connection {
        Self::connect_in_slot(
            config,
            workspace,
            plugin,
            deadline,
            &Slot::default(),
            Discovery::Print,
            None,
        )
    }

    /// Starts the server and connects to it. `cancel`, once set, ends the wait for its answers
    /// and the server with everything it started.
    fn connect_in_slot(
        config: &StdioConfig,
        workspace: &Path,
        plugin: Option<&Plugin>,
        mut deadline: Instant,
        slot: &Slot,
        discovery: Discovery,
        cancel: Option<&Cancel>,
    ) -> Connection {
        for retry in [false, true] {
            if retry {
                deadline = Instant::now() + START_LIMIT;
                slot.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .retry_deadline = Some(deadline);
            }
            let (process, (reader, writer)) = start_in_slot(slot, deadline, || {
                let (process, reader, writer) =
                    stdio::start(config, workspace, plugin).map_err(|e| {
                        Error::Failed(format!(
                            "launch: {}",
                            stdio::clean(
                                &stdio::reason(&e),
                                config.env.values().map(String::as_str)
                            )
                        ))
                    })?;
                Ok((process, (reader, writer)))
            })?;
            let mut protocol = Protocol::new(
                reader,
                |errors| PipeWriter::start(writer, errors),
                workspace,
            )
            .map_err(|e| process.failure(e.into(), deadline))?;
            protocol.io.step = process.step.clone();
            protocol.io.retry = retry;
            protocol.io.starting = true;
            protocol.io.cancel = cancel.cloned();
            let result = protocol.discover(deadline, discovery);
            protocol.io.cancel = None;
            protocol.io.starting = false;
            if result.is_err() && cancel.is_some_and(Cancel::is_cancelled) {
                process.end_tree();
                // The wait for its end holds up nobody.
                process.reap(thread::Builder::new());
                return Err(Error::Failed(CANCELLED.into()));
            }
            if !retry && protocol.io.restart {
                process.end_tree();
                continue;
            }
            let mut state = slot.lock().unwrap_or_else(|e| e.into_inner());
            if state.closed || Instant::now() >= deadline || matches!(result, Err(Error::Timeout)) {
                let error = state
                    .timeout
                    .take()
                    .unwrap_or_else(|| process.failure(Error::Timeout, deadline));
                state.close();
                drop(state);
                // If creation fails the closure is dropped here, reaping synchronously.
                process.reap(thread::Builder::new());
                return Err(error);
            }
            let (info, tools) = result.map_err(|e| process.failure(e, deadline))?;
            state.ready = true;
            let relister = Relister {
                mark: protocol.io.mark.clone(),
                input: protocol.io.writer.lines.clone(),
            };
            // A server that declared false gets no reaction
            // (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json
            // expected.rule).
            if info.capabilities["tools"]["listChanged"] == true {
                // A notification before the first list ended is answered by that list.
                relister.mark.update(|state| state.listed = true);
                relist_stdio(protocol.clone());
            }
            return Ok((
                Self {
                    launch: None,
                    info,
                    transport: Transport::Stdio {
                        _relister: relister,
                        protocol: Box::new(protocol),
                        process: Owner(process),
                    },
                    relisted: None,
                    apart: Default::default(),
                    again: Default::default(),
                },
                tools,
            ));
        }
        unreachable!()
    }

    #[cfg(test)]
    pub fn call_tool(
        &mut self,
        name: &str,
        arguments: Value,
        tool_use_id: &str,
    ) -> Result<CallResult, Error> {
        self.call_until_cancel(name, arguments, tool_use_id, None)
    }

    /// The launch of a server that a call found closed. An interrupted call may have run: only a
    /// later call starts the server again.
    fn closed(&self) -> Option<&Launch> {
        self.launch.as_deref().filter(|saved| saved.closed)
    }

    /// Starts a closed server again with the settings `saved`, once for all the calls that need
    /// it: what a call to it uses, and where the call leaves what it leaves, or why it could not be
    /// started. It keeps the existing inventory and numbers its requests afresh. `cancel` ends the
    /// wait for the server or for the call that starts it, and the start itself, which the next
    /// call that needs it makes again.
    fn start_again(
        saved: &Launch,
        again: &Mutex<Option<Result<Started, Error>>>,
        cancel: Option<&Cancel>,
    ) -> Result<(PipeCall, Arc<Mutex<Left>>), Error> {
        let mut again = loop {
            if cancel.is_some_and(Cancel::is_cancelled) {
                return Err(Error::Failed(CANCELLED.into()));
            }
            match unless_held(again) {
                Some(again) => break again,
                None => thread::sleep(PIPE_POLL),
            }
        };
        if again.is_none() {
            let connected = Self::connect_in_slot(
                &saved.config,
                &saved.workspace,
                None,
                Instant::now() + START_LIMIT,
                &Slot::default(),
                Discovery::Restart,
                cancel,
            );
            let started = connected.map(|(peer, _)| {
                let call = peer.pipe_call().expect("a started server has a pipe");
                Started {
                    call: PipeCall {
                        timeout: saved.timeout,
                        launched: true,
                        ..call
                    },
                    apart: peer.apart.clone(),
                    peer: Some(peer),
                }
            });
            match started {
                Err(error) if cancel.is_some_and(Cancel::is_cancelled) => return Err(error),
                started => *again = Some(started),
            }
        }
        match again.as_ref().expect("a start was tried") {
            Ok(started) => Ok((started.call.clone(), started.apart.clone())),
            Err(error) => Err(error.clone()),
        }
    }

    /// Starts the server again if a call found it closed ([`Peer::start_again`]).
    fn restart_closed(&mut self, cancel: Option<&Cancel>) -> Result<(), Error> {
        let Some(saved) = self.closed() else {
            return Ok(());
        };
        Self::start_again(saved, &self.again, cancel)?;
        let started = lock(&self.again)
            .as_mut()
            .and_then(|again| again.as_mut().ok()?.peer.take());
        if let Some(started) = started {
            self.replace(started);
        }
        Ok(())
    }

    /// What a call over the server's pipe uses; none for a server without one of its own.
    fn pipe_call(&self) -> Option<PipeCall> {
        let Transport::Stdio {
            protocol, process, ..
        } = &self.transport
        else {
            return None;
        };
        Some(PipeCall {
            protocol: StdioProtocol::clone(protocol),
            process: process.0.clone(),
            timeout: self.launch.as_ref().and_then(|launch| launch.timeout),
            launched: self.launch.is_some(),
        })
    }

    /// Makes the call of `name` with `arguments` on a thread of its own, as
    /// [`Peer::call_until_cancel`] makes it, stopped through `cancel` alone: the channel its
    /// [`Answer`] comes on. A closed server is started again on that thread, so that nobody else
    /// waits for it. Other calls to the same server go beside it
    /// (fixtures/background/mcp-move-servers-print.json). `tasks` says whether the call declares
    /// the Tasks extension, which only a stdio server's does, and whether the server's Task is
    /// told at once; the thread follows that Task to its end. What the call leaves for the
    /// server's next use is there before its answer ([`Client::settle`]).
    fn start_call(
        &mut self,
        server: &str,
        name: &str,
        arguments: Value,
        tool_use_id: &str,
        cancel: &Cancel,
        tasks: Tasks,
    ) -> Option<mpsc::Receiver<Answer>> {
        // The shell's server is behind its panel's control: what its calls leave is this Peer's.
        if let Transport::Interactive { live, .. } = &self.transport {
            let apart = Some(self.apart.clone());
            let mut live = lock(live);
            let peer = live.as_mut()?;
            return peer.start_apart(apart, server, name, arguments, tool_use_id, cancel, tasks);
        }
        self.start_apart(None, server, name, arguments, tool_use_id, cancel, tasks)
    }

    /// [`Peer::start_call`] over this Peer's own connection, leaving what it leaves in `apart`,
    /// else with this Peer.
    #[allow(clippy::too_many_arguments)]
    fn start_apart(
        &mut self,
        apart: Option<Arc<Mutex<Left>>>,
        server: &str,
        name: &str,
        arguments: Value,
        tool_use_id: &str,
        cancel: &Cancel,
        tasks: Tasks,
    ) -> Option<mpsc::Receiver<Answer>> {
        let (send, answer) = mpsc::channel();
        let (server, name, tool_use_id) =
            (server.to_owned(), name.to_owned(), tool_use_id.to_owned());
        let spawn = |call: Box<dyn FnOnce() + Send>| {
            let thread = thread::Builder::new().name("mcp-call".into());
            thread.spawn(call).ok()
        };
        if let Transport::Http(session) = &self.transport {
            let session = Arc::downgrade(session);
            let apart = apart.unwrap_or_else(|| self.apart.clone());
            let cancel = cancel.clone();
            spawn(Box::new(move || {
                let call = http::call(
                    &session,
                    &name,
                    arguments,
                    &tool_use_id,
                    Some(&cancel),
                    true,
                );
                let (result, relisted) = call;
                leave(
                    &apart,
                    Left {
                        relisted,
                        closed: false,
                    },
                );
                let _ = send.send(Answer::Done(answered(&server, &name, None, result)));
            }))?;
            return Some(answer);
        }
        let timeout = self.launch.as_ref().and_then(|launch| launch.timeout);
        let mut call = self.pipe_call()?;
        // This Peer's own is a new one with a server that was started again: what a call to the
        // server before it still leaves is not taken for the new server's.
        let mut apart = apart.unwrap_or_else(|| self.apart.clone());
        let closed = (self.closed()).map(|saved| (saved.clone(), self.again.clone()));
        let cancel = cancel.clone();
        spawn(Box::new(move || {
            if let Some((saved, again)) = closed {
                match Self::start_again(&saved, &again, Some(&cancel)) {
                    Ok(started) => (call, apart) = started,
                    Err(error) => {
                        let failed = answered(&server, &name, timeout, Err(error));
                        let _ = send.send(Answer::Done(failed));
                        return;
                    }
                }
            }
            let declare = tasks != Tasks::Off;
            let (reply, left) = call.make(
                &name,
                &arguments,
                &tool_use_id,
                Some(&cancel),
                true,
                declare,
            );
            leave(&apart, left);
            let end = match reply {
                Ok(Replied::Task { id, poll, stop }) => {
                    let task = ServerTask {
                        id,
                        poll,
                        left: Default::default(),
                    };
                    if tasks == Tasks::Apart {
                        let _ = send.send(Answer::Task(task.clone()));
                    }
                    call.follow(&task, tasks == Tasks::Apart, stop, &cancel, &apart)
                }
                Ok(Replied::Result(result)) => {
                    let result = cleaned(result, |text| call.process.clean(text));
                    Answer::Done(answered(&server, &name, timeout, Ok(result)))
                }
                Err(error) => Answer::Done(answered(&server, &name, timeout, Err(error))),
            };
            // The server ends with its Session, which may not wait for this thread.
            drop(call);
            let _ = send.send(end);
        }))?;
        Some(answer)
    }

    fn call_until_cancel(
        &mut self,
        name: &str,
        arguments: Value,
        tool_use_id: &str,
        cancel: Option<&Cancel>,
    ) -> Result<CallResult, Error> {
        self.restart_closed(cancel)?;
        if let Some(mut call) = self.pipe_call() {
            let (reply, left) = call.make(name, &arguments, tool_use_id, cancel, false, false);
            let result = reply.map(|reply| match reply {
                Replied::Result(result) => result,
                Replied::Task { .. } => unreachable!("the call declared no Tasks"),
            });
            self.relisted = left.relisted;
            if let Some(saved) = self.launch.as_mut().filter(|_| left.closed) {
                saved.closed = true;
            }
            return result.map(|result| cleaned(result, |text| call.process.clean(text)));
        }
        match &mut self.transport {
            Transport::Interactive { live, .. } => {
                let mut current = lock(live);
                let peer = current
                    .as_mut()
                    .ok_or_else(|| Error::Failed("MCP server disabled".into()))?;
                let result = peer.call_until_cancel(name, arguments, tool_use_id, cancel);
                self.relisted = peer.relisted.take();
                result
            }
            Transport::Stdio { .. } => unreachable!("made over its pipe"),
            Transport::Http(session) => {
                let session = Arc::downgrade(session);
                let call = http::call(&session, name, arguments, tool_use_id, cancel, false);
                self.relisted = call.1;
                call.0
            }
        }
    }

    pub fn close(self) {
        drop(self);
    }
}

// The exchange loop continues reading while a complete line is being written.
// Bound queued answers to peer requests too, failing a peer that never reads.
type Frames = mpsc::SyncSender<io::Result<Value>>;
/// The queue to the writer. Taking the sender out closes the server's input.
type Input = Arc<Mutex<Option<mpsc::SyncSender<Vec<u8>>>>>;
#[derive(Clone)]
struct PipeWriter {
    lines: Input,
    broken: Arc<AtomicBool>,
    #[cfg(test)]
    worker: Arc<thread::JoinHandle<()>>,
}

impl PipeWriter {
    fn start(mut writer: impl Write + Send + 'static, errors: Frames) -> io::Result<Self> {
        let (send, lines) = mpsc::sync_channel::<Vec<u8>>(64);
        let broken = Arc::new(AtomicBool::new(false));
        let failed = broken.clone();
        let _worker = thread::Builder::new().spawn(move || {
            for line in lines {
                if let Err(error) = writer.write_all(&line).and_then(|_| writer.flush()) {
                    failed.store(true, Ordering::Release);
                    let _ = errors.try_send(Err(error));
                    break;
                }
            }
        })?;
        Ok(Self {
            lines: Arc::new(Mutex::new(Some(send))),
            broken,
            #[cfg(test)]
            worker: Arc::new(_worker),
        })
    }
}

impl Write for PipeWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.flush()?;
        lock(&self.lines)
            .as_ref()
            .ok_or(())
            .and_then(|lines| lines.try_send(bytes.to_vec()).map_err(drop))
            .map_err(|_| io::Error::other("MCP input closed or write queue full"))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        // Waiting for the writer here could deadlock a full duplex exchange.
        // A full frame queue can prevent the error notification.
        if self.broken.load(Ordering::Acquire) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(())
    }
}

/// What the holds on one stdio server's pipe share. Requests wait beside each other, and one of
/// them at a time reads the server's output for all.
#[derive(Default)]
struct Shared {
    /// The server's output; none once the pipe has ended.
    frames: Mutex<Option<mpsc::Receiver<io::Result<Value>>>>,
    /// The requests that wait, each for the server's answer and the tools listed again that no
    /// earlier answer took up.
    waiting: Waiting<(Value, Option<Vec<Tool>>), PipeEnd>,
    /// The next request's ID.
    ids: Mutex<u64>,
    relisted: Relisted,
}

/// Why a stdio server's pipe ended.
#[derive(Clone)]
struct PipeEnd {
    /// The server closed its output.
    eof: bool,
    why: String,
}

impl Shared {
    /// The server's output, unless another request reads it.
    fn output(
        &self,
    ) -> Option<std::sync::MutexGuard<'_, Option<mpsc::Receiver<io::Result<Value>>>>> {
        unless_held(&self.frames)
    }

    /// Once the pipe has ended, releases a reader waiting to deliver a frame even if the peer is
    /// retained. A request that still reads the output finds the end and does this after.
    fn release(&self) {
        if self.waiting.ended().is_some() {
            if let Some(mut frames) = self.output() {
                frames.take();
            }
        }
    }
}

/// One hold on a stdio server's pipe, for a call or a listing of its own.
#[derive(Clone)]
struct Pipes<W> {
    writer: W,
    #[cfg(test)]
    reader: Arc<thread::JoinHandle<()>>,
    shared: Arc<Shared>,
    /// The tools listed again that the last answers took up.
    listed: Option<Vec<Tool>>,
    /// Set by the server's notifications/tools/list_changed.
    mark: Arc<Mark>,
    list_page: usize,
    starting: bool,
    interactive: bool,
    cancel: Option<Cancel>,
    /// The call runs apart, so that its stop says it was aborted.
    apart: bool,
    /// Set once the Session leaves the server's Task that the pipe is asked about: the server is
    /// then not told that the question is given up.
    left: Option<Arc<AtomicBool>>,
    retry: bool,
    unanswered: bool,
    restart: bool,
    workspace: PathBuf,
    step: Arc<Mutex<String>>,
}

trait Exchange {
    fn probe(&mut self, probe: &Value, deadline: Option<Instant>) -> Result<Value, Error> {
        self.exchange(probe, deadline)
    }
    /// The ID of the next request, given the protocol's next ID, which it advances.
    fn allocate(&mut self, next: &mut u64) -> u64 {
        *next += 1;
        *next - 1
    }
    fn exchange(&mut self, message: &Value, deadline: Option<Instant>) -> Result<Value, Error>;
    /// This end's answer to a request of `method` that a server asks inside a call's result;
    /// none where it has none.
    fn answer_input(&self, _method: &str) -> Option<Value> {
        None
    }
    /// Waits for `time` between two requests of a call. Where a call follows its cancel, a
    /// cancelled one fails here, so that the next request is not sent.
    fn pause(&mut self, time: Duration) -> Result<(), Error> {
        thread::sleep(time);
        Ok(())
    }
}

#[derive(Clone)]
struct Protocol<T> {
    io: T,
    next_id: u64,
    meta: Option<Value>,
}

fn string(object: &Value, key: &str) -> Result<String, Error> {
    object[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::Failed(format!("Missing {key} in MCP response")))
}

impl<W: Write> Protocol<Pipes<W>> {
    fn discover(
        &mut self,
        deadline: Instant,
        discovery: Discovery,
    ) -> Result<(ServerInfo, Vec<Tool>), Error> {
        if matches!(discovery, Discovery::Restart) {
            return self
                .initialize(Some(deadline))
                .map(|info| (info, Vec::new()));
        }
        self.io.interactive = matches!(discovery, Discovery::Interactive);
        let (info, tools) = self.handshake(deadline)?;
        if self.io.interactive {
            for (capability, method) in
                [("prompts", "prompts/list"), ("resources", "resources/list")]
            {
                if info.capabilities[capability].is_object() {
                    match self.request(method, None, Some(deadline)) {
                        Ok(_) | Err(Error::Rpc(_)) => {}
                        Err(error) => return Err(error),
                    }
                }
            }
        }
        Ok((info, tools))
    }

    fn new(
        mut reader: impl BufRead + Send + 'static,
        writer: impl FnOnce(Frames) -> io::Result<W>,
        workspace: &Path,
    ) -> io::Result<Self> {
        // One reader keeps partial frames intact across the discovery deadline.
        // Bound the queue even when the server sends unsolicited messages.
        let (send, frames) = mpsc::sync_channel(1);
        let mark = Arc::new(Mark::default());
        let notify = mark.clone();
        let writer = writer(send.clone())?;
        let _reader = thread::Builder::new().spawn(move || loop {
            let mut line = Vec::new();
            let frame = match reader
                .by_ref()
                .take(BODY_LIMIT + 1)
                .read_until(b'\n', &mut line)
            {
                Ok(0) => Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "MCP server closed its output",
                )),
                Err(error) => Err(error),
                Ok(n) if n as u64 > BODY_LIMIT && !line.ends_with(b"\n") => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "MCP stdio line exceeds 16 MiB",
                )),
                Ok(_) => match serde_json::from_slice::<Value>(&line) {
                    Ok(message) if message.get("id").is_some() => Ok(message),
                    Ok(message) if message["method"] == "notifications/tools/list_changed" => {
                        notify.note();
                        continue;
                    }
                    _ => continue,
                },
            };
            drop(line);
            let failed = frame.is_err();
            if send.send(frame).is_err() || failed {
                break;
            }
        })?;
        Ok(Self {
            io: Pipes {
                writer,
                #[cfg(test)]
                reader: Arc::new(_reader),
                shared: Arc::new(Shared {
                    frames: Mutex::new(Some(frames)),
                    ..Shared::default()
                }),
                listed: None,
                mark,
                list_page: 0,
                starting: false,
                interactive: false,
                cancel: None,
                apart: false,
                left: None,
                retry: false,
                unanswered: false,
                restart: false,
                workspace: workspace.to_owned(),
                step: Arc::new(Mutex::new("launch".into())),
            },
            next_id: 0,
            meta: None,
        })
    }
}

fn advertised_versions(reply: &Value) -> Option<&Vec<Value>> {
    match reply.get("error") {
        Some(error) if error["code"] == UNSUPPORTED_VERSION => {
            error["data"]["supported"].as_array()
        }
        Some(_) => None,
        None => reply["result"]["supportedVersions"].as_array(),
    }
}

fn supports_modern(reply: &Value) -> bool {
    advertised_versions(reply).is_some_and(|versions| versions.iter().any(|v| v == MODERN))
}

impl<T: Exchange> Protocol<T> {
    fn handshake(&mut self, deadline: Instant) -> Result<(ServerInfo, Vec<Tool>), Error> {
        let info = self.initialize(Some(deadline))?;
        // An unsupported-version reply advertises versions but no capabilities.
        let tools = if info.capabilities["tools"].is_object()
            || (self.meta.is_some() && info.capabilities.is_null())
        {
            self.list_tools(deadline)?
        } else {
            Vec::new()
        };
        Ok((info, tools))
    }

    fn initialize(&mut self, deadline: Option<Instant>) -> Result<ServerInfo, Error> {
        let client = json!({
            "name":identity::MCP_CLIENT_NAME, "title":identity::MCP_CLIENT_TITLE,
            "version":identity::VERSION,
            "description":"A coding agent that works in your terminal."
        });
        let capabilities =
            json!({"roots":{"listChanged":true}, "elicitation":{"form":{}, "url":{}}});
        self.meta = None;
        let mut probe = json!({
            "jsonrpc":"2.0", "id":PROBE_ID, "method":"server/discover",
            "params":{"_meta":{
                "io.modelcontextprotocol/protocolVersion":MODERN,
                "io.modelcontextprotocol/clientInfo":client,
                "io.modelcontextprotocol/clientCapabilities":capabilities
            }}
        });
        let reply = self.io.probe(&probe, deadline)?;
        if supports_modern(&reply) {
            self.next_id = 0;
            self.meta = Some(probe["params"]["_meta"].take());
            let result = &reply["result"];
            let server = &result["_meta"]["io.modelcontextprotocol/serverInfo"];
            return Ok(ServerInfo {
                name: server["name"].as_str().unwrap_or_default().into(),
                version: server["version"].as_str().unwrap_or_default().into(),
                capabilities: result["capabilities"].clone(),
                instructions: result["instructions"].as_str().map(str::to_owned),
                protocol_version: MODERN.into(),
            });
        }
        let version = match advertised_versions(&reply) {
            Some(versions) => LEGACY
                .iter()
                .copied()
                .find(|v| versions.iter().any(|offered| offered == v))
                .ok_or_else(|| {
                    Error::Failed(format!("No supported MCP revision in {versions:?}"))
                })?,
            None if reply["error"]["code"] == UNSUPPORTED_VERSION => {
                return Err(Error::Rpc(reply["error"].clone()));
            }
            None => LEGACY[0],
        };
        let initialize = json!({"method":"initialize","params":{
            "protocolVersion":version,"capabilities":capabilities,"clientInfo":client
        },"jsonrpc":"2.0","id":0});
        let mut reply = self.io.exchange(&initialize, deadline)?;
        if let Some(error) = reply.get_mut("error") {
            return Err(Error::Rpc(error.take()));
        }
        let result = reply["result"].take();
        let protocol_version = string(&result, "protocolVersion")?;
        self.next_id = 1;
        if !LEGACY.contains(&protocol_version.as_str()) {
            return Err(Error::Failed(format!(
                "Server's protocol version is not supported: {protocol_version}"
            )));
        }
        let info = ServerInfo {
            name: string(&result["serverInfo"], "name")?,
            version: string(&result["serverInfo"], "version")?,
            capabilities: result["capabilities"].clone(),
            instructions: result["instructions"].as_str().map(str::to_owned),
            protocol_version,
        };
        self.io.exchange(
            &json!({"jsonrpc":"2.0", "method":"notifications/initialized"}),
            deadline,
        )?;
        Ok(info)
    }

    fn list_tools(&mut self, deadline: Instant) -> Result<Vec<Tool>, Error> {
        const PAGES: usize = 1000;
        const TOOLS: usize = TOOL_LIMIT;
        let mut tools = Vec::new();
        let mut cursors = BTreeSet::new();
        let mut params = None;
        loop {
            let result = self.request("tools/list", params, Some(deadline))?;
            let page = result["tools"]
                .as_array()
                .ok_or_else(|| Error::Failed("Missing tools list".into()))?;
            let remaining = TOOLS - tools.len();
            tools.extend(page.iter().take(remaining).map(|tool| Tool {
                // Client::assemble skips and reports nameless entries together.
                name: tool["name"].as_str().unwrap_or_default().to_owned(),
                title: tool["title"].as_str().map(str::to_owned),
                description: tool["description"].as_str().map(str::to_owned),
                input_schema: tool["inputSchema"].clone(),
                read_only: tool["annotations"]["readOnlyHint"] == true,
            }));
            let next = result["nextCursor"].as_str();
            let limit = if page.len() > remaining || (tools.len() == TOOLS && next.is_some()) {
                Some("tools/list truncated at 10000 tools")
            } else if cursors.len() + 1 == PAGES && next.is_some() {
                Some("tools/list truncated at 1000 pages")
            } else {
                None
            };
            if let Some(reason) = limit {
                stdio::log_truncation(reason);
                return Ok(tools);
            }
            let Some(cursor) = next else {
                return Ok(tools);
            };
            if !cursors.insert(cursor.to_owned()) {
                return Err(Error::Failed("Repeated tools/list cursor".into()));
            }
            params = Some(json!({"cursor":cursor}));
        }
    }

    fn call_tool(
        &mut self,
        name: &str,
        arguments: &Value,
        tool_use_id: &str,
        deadline: Option<Instant>,
    ) -> Result<CallResult, Error> {
        match self.call_for(name, arguments, tool_use_id, deadline, false)? {
            Replied::Result(result) => Ok(result),
            Replied::Task { .. } => unreachable!("the call declared no Tasks"),
        }
    }

    /// As [`Protocol::call_tool`], but with `tasks` the call declares the Tasks extension to a
    /// server of the revision that has it, which may answer with a Task it made of the call.
    /// A server that needs input first is answered and asked again (ticket 61).
    fn call_for(
        &mut self,
        name: &str,
        arguments: &Value,
        tool_use_id: &str,
        mut deadline: Option<Instant>,
        tasks: bool,
    ) -> Result<Replied, Error> {
        let tasks = tasks && self.meta.is_some();
        // Each request of a call has the call's own time (chunk-841v65wt.js `qu`).
        let limit = deadline.map(|end| end.saturating_duration_since(Instant::now()));
        let mut retry = Map::new();
        let mut rounds = 0;
        let result = loop {
            let id = self.io.allocate(&mut self.next_id);
            let mut params = json!({
                "name":name, "arguments":arguments,
                "_meta":{"ryuzi/toolUseId":tool_use_id,"progressToken":id}
            });
            params.as_object_mut().expect("an object").extend(retry);
            let result = match tasks {
                true => self.declaring_tasks(|protocol| {
                    protocol.send_request(id, "tools/call", Some(params), deadline)
                }),
                false => self.send_request(id, "tools/call", Some(params), deadline),
            }?;
            let Some(next) = self.input_retry(&result) else {
                break result;
            };
            if rounds == INPUT_ROUNDS {
                return Ok(Replied::Result(plain_failure(format!(
                    "MCP server still required input after {INPUT_ROUNDS} rounds"
                ))));
            }
            rounds += 1;
            self.io.pause(match next.contains_key("inputResponses") {
                true => Duration::ZERO,
                false => INPUT_WAIT,
            })?;
            retry = next;
            deadline = limit.map(|limit| Instant::now() + limit);
        };
        if tasks && result["resultType"] == "task" {
            let id = result["taskId"].as_str().filter(|id| {
                (1..=TASK_ID_MOST).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_graphic())
            });
            let id = id.ok_or_else(|| Error::Failed("Invalid MCP task ID".into()))?;
            return Ok(Replied::Task {
                id: id.to_owned(),
                poll: poll_gap(result["pollIntervalMs"].as_f64()),
                stop: self.declaring_tasks(|protocol| {
                    protocol.message("tasks/cancel", Some(json!({ "taskId": id })))
                }),
            });
        }
        call_result(result).map(Replied::Result)
    }

    /// The state of the server's Task `id`, a question that declares the Tasks extension.
    fn ask_task(&mut self, id: &str, deadline: Instant) -> Result<Value, Error> {
        self.declaring_tasks(|protocol| {
            protocol.request("tasks/get", Some(json!({ "taskId": id })), Some(deadline))
        })
    }

    /// Sends or makes what `send` does with the Tasks extension declared among the capabilities of
    /// its requests.
    fn declaring_tasks<R>(&mut self, send: impl FnOnce(&mut Self) -> R) -> R {
        let plain = self.meta.clone();
        if let Some(meta) = &mut self.meta {
            meta["io.modelcontextprotocol/clientCapabilities"]["extensions"] =
                json!({TASKS_EXTENSION:{}});
        }
        let sent = send(self);
        self.meta = plain;
        sent
    }

    /// What the next request of a call adds to its params when `result` says that the server
    /// needs input first (`resultType` `input_required`, of the modern revision alone): the
    /// answers to all it asks, and the state it gave, as it came (chunk-841v65wt.js `qu`, `Tu`).
    /// None for any other result, and where this end cannot answer all of it, so that the reply
    /// stands as the call's, without content.
    fn input_retry(&self, result: &Value) -> Option<Map<String, Value>> {
        self.meta.as_ref()?;
        if result["resultType"] != "input_required" {
            return None;
        }
        let mut answers = Map::new();
        for (key, request) in result["inputRequests"].as_object().into_iter().flatten() {
            let method = request["method"].as_str().unwrap_or_default();
            answers.insert(key.clone(), self.io.answer_input(method)?);
        }
        let mut retry = Map::new();
        if !answers.is_empty() {
            retry.insert("inputResponses".into(), answers.into());
        }
        if let Some(state) = result["requestState"].as_str() {
            retry.insert("requestState".into(), state.into());
        }
        (!retry.is_empty()).then_some(retry)
    }

    fn request(
        &mut self,
        method: &str,
        params: Option<Value>,
        deadline: Option<Instant>,
    ) -> Result<Value, Error> {
        let id = self.io.allocate(&mut self.next_id);
        self.send_request(id, method, params, deadline)
    }

    fn send_request(
        &mut self,
        id: u64,
        method: &str,
        params: Option<Value>,
        deadline: Option<Instant>,
    ) -> Result<Value, Error> {
        let mut message = self.message(method, params);
        message["id"] = json!(id);
        let mut reply = self.io.exchange(&message, deadline)?;
        if let Some(error) = reply.get_mut("error") {
            return Err(Error::Rpc(error.take()));
        }
        Ok(reply["result"].take())
    }

    /// The request of `method` with `params`, all but its ID, which comes last.
    fn message(&self, method: &str, params: Option<Value>) -> Value {
        // Keep the recorded insertion order, including the absence of params for tools/list.
        let mut message = json!({"method":method});
        if let Some(params) = params {
            message["params"] = params;
        }
        if let Some(meta) = &self.meta {
            for (key, value) in meta.as_object().unwrap() {
                message["params"]["_meta"][key] = value.clone();
            }
        }
        message["jsonrpc"] = json!("2.0");
        message
    }
}

impl<W: Write> Pipes<W> {
    /// Ends the pipe for every hold on it: each request that waits fails with `error`.
    fn close(&mut self, error: io::Error) -> Error {
        self.shared.waiting.end(PipeEnd {
            // A write to a server that ended can fail before the end of its output is read.
            eof: matches!(
                error.kind(),
                io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
            ),
            why: error.to_string(),
        });
        self.shared.release();
        if self.starting
            && matches!(
                error.kind(),
                io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
            )
        {
            return Error::StdioClosed(error.to_string());
        }
        error.into()
    }

    fn send(&mut self, message: &Value) -> Result<(), Error> {
        if self.shared.waiting.ended().is_some() {
            return Err(Error::Failed("MCP server closed its output".into()));
        }
        // Formatting a Value directly into ChildStdin writes even the opening
        // brace separately. Submit the complete frame, including its delimiter.
        self.writer
            .write_all(format!("{message}\n").as_bytes())
            .and_then(|_| self.writer.flush())
            .map_err(|error| self.close(error))
    }

    /// Waits for the `answer` to the request `id`, reading the server's output for every request
    /// that waits while no other one does. Its cancel tells the server that this request alone is
    /// cancelled.
    fn wait(
        &mut self,
        id: &Value,
        answer: &mpsc::Receiver<(Value, Option<Vec<Tool>>)>,
        deadline: Option<Instant>,
    ) -> Result<(Value, Option<Vec<Tool>>), Error> {
        let shared = self.shared.clone();
        loop {
            // While this request holds the output no other takes an answer from it.
            let output = shared.output();
            match answer.try_recv() {
                Ok(answer) => return Ok(answer),
                Err(mpsc::TryRecvError::Disconnected) => {
                    let ended = shared.waiting.ended();
                    let why = ended.map_or("MCP reader stopped".into(), |ended| ended.why);
                    return Err(Error::Failed(why));
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
            if self.cancel.as_ref().is_some_and(Cancel::is_cancelled) {
                let stopped = self.cancel.as_ref().is_some_and(Cancel::stopped);
                let reason = match self.apart && stopped {
                    true => ABORTED,
                    false => USER_CANCEL,
                };
                let left = self.left.as_ref();
                // A server that is still starting is ended instead.
                let untold = self.starting || left.is_some_and(|left| left.load(Ordering::SeqCst));
                if !untold {
                    self.send(&cancellation(id.clone(), reason))?;
                }
                // Nothing waits for a late answer any more.
                return Err(Error::Failed(CANCELLED.into()));
            }
            // The writer may have failed while a different frame occupied the queue.
            self.writer.flush().map_err(|error| self.close(error))?;
            let mut wait = READ_POLL;
            if let Some(end) = deadline {
                let remaining = end.checked_duration_since(Instant::now());
                wait = wait.min(remaining.ok_or(Error::Timeout)?);
            }
            let Some(output) = output else {
                match answer.recv_timeout(wait.min(PIPE_POLL)) {
                    Ok(answer) => return Ok(answer),
                    Err(_) => continue,
                }
            };
            // Without an output the pipe has ended, which closed the channel.
            let Some(frames) = output.as_ref() else {
                continue;
            };
            match frames.recv_timeout(wait) {
                Ok(frame) => self.dispatch(frame)?,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(Error::Failed("MCP reader stopped".into()));
                }
            }
        }
    }

    /// Takes up one `frame` of the server's output: an answer goes to the request that waits for
    /// it, one that nothing waits for is skipped, and a request of the server's is answered.
    fn dispatch(&mut self, frame: io::Result<Value>) -> Result<(), Error> {
        let message = frame.map_err(|error| self.close(error))?;
        let Some(peer_id) = message.get("id") else {
            return Ok(()); // notification
        };
        // The server has its own request IDs, which can coincide with ours.
        if let Some(method) = message.get("method") {
            let reply = match method.as_str() {
                Some("roots/list") => {
                    let uri = url::Url::from_file_path(&self.workspace)
                        .map_err(|_| Error::Failed("Invalid workspace path".into()))?;
                    json!({"result":{"roots":[{"uri":uri.as_str()}]},"jsonrpc":"2.0","id":peer_id})
                }
                Some("ping") => json!({"result":{},"jsonrpc":"2.0","id":peer_id}),
                _ => json!({"error":{"code":-32601,"message":"Method not found"},
                    "jsonrpc":"2.0","id":peer_id}),
            };
            return self.send(&reply);
        }
        if self.unanswered
            && self.starting
            && peer_id == PROBE_ID
            && message.get("result").is_some()
            && message.get("error").is_none()
            && supports_modern(&message)
        {
            self.restart = true;
            return Err(Error::Failed("Late MCP discovery".into()));
        }
        if let Some(waiting) = self.shared.waiting.take(peer_id) {
            // Taken with the answer: a list that comes after it is a later call's.
            let _ = waiting.send((message, self.shared.relisted.take()));
        }
        Ok(())
    }
}

impl<W: Write> Exchange for Pipes<W> {
    fn probe(&mut self, probe: &Value, deadline: Option<Instant>) -> Result<Value, Error> {
        let limit = Instant::now() + if self.retry { START_LIMIT } else { PROBE_LIMIT };
        let mut interactive;
        // The shell's probe declares the Tasks extension, but for RYUZI_DISABLE_MCP_TASKS
        // (fixtures/background/bg-mcp-task-tty-120x40.json, tasks-off).
        let off = crate::application::tools::mcp_task::truthy(
            &|name| std::env::var(name).ok(),
            "RYUZI_DISABLE_MCP_TASKS",
        );
        let probe = if self.interactive && !off {
            interactive = probe.clone();
            interactive["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"]
                ["extensions"] = json!({TASKS_EXTENSION:{}});
            &interactive
        } else {
            probe
        };
        match self.exchange(probe, Some(deadline.map_or(limit, |d| d.min(limit)))) {
            Err(Error::Timeout) if !self.retry && deadline.is_none_or(|d| Instant::now() < d) => {
                self.unanswered = true;
                Ok(Value::Null)
            }
            Ok(reply) if self.retry && !supports_modern(&reply) => Err(Error::Failed(
                "Expected modern MCP discovery after restart".into(),
            )),
            result => result,
        }
    }

    /// One counter for every hold on the pipe.
    fn allocate(&mut self, next: &mut u64) -> u64 {
        let mut ids = lock(&self.shared.ids);
        let id = (*ids).max(*next);
        *ids = id + 1;
        *next = id + 1;
        id
    }

    /// Print mode's connection has nobody to answer.
    fn answer_input(&self, method: &str) -> Option<Value> {
        cancelled_question(method).filter(|_| !self.interactive)
    }

    fn pause(&mut self, time: Duration) -> Result<(), Error> {
        let end = Instant::now() + time;
        loop {
            if self.cancel.as_ref().is_some_and(Cancel::is_cancelled) {
                return Err(Error::Failed(CANCELLED.into()));
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(PIPE_POLL));
        }
    }

    fn exchange(&mut self, request: &Value, deadline: Option<Instant>) -> Result<Value, Error> {
        if deadline.is_some() {
            let mut step = self.step.lock().unwrap_or_else(|e| e.into_inner());
            *step = match request["method"].as_str() {
                Some("server/discover") => "initialize (server/discover probe)".into(),
                Some("initialize") => "initialize".into(),
                Some("notifications/initialized") => "notifications/initialized".into(),
                Some("tools/list") => {
                    self.list_page += 1;
                    format!("tools/list page {}", self.list_page)
                }
                _ => "request".into(),
            };
        }
        let Some(id) = request.get("id") else {
            return self.send(request).map(|()| Value::Null);
        };
        let answer = self.shared.waiting.enter(id);
        let sent = self.send(request);
        let answered = sent.and_then(|()| self.wait(id, &answer, deadline));
        self.shared.waiting.take(id);
        self.shared.release();
        let (reply, listed) = match answered {
            Ok((message, listed)) => (Ok(message), listed),
            // The answer may have come as the request was given up: what it took up is kept.
            Err(error) => (Err(error), answer.recv().ok().and_then(|late| late.1)),
        };
        self.listed = listed.or(self.listed.take());
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scopes(user: &[&str], project: &[&str], local: &[&str]) -> Scopes {
        let entries = |scope: &str, names: &[&str]| -> Map<String, Value> {
            let entry = |name: &&str| (name.to_string(), json!({"command": scope}));
            names.iter().map(entry).collect()
        };
        Scopes {
            user: entries("user", user),
            project: entries("project", project),
            local: entries("local", local),
        }
    }

    /// Each selected name with its source and the scope whose declaration was kept.
    fn selected(scopes: Scopes, dynamic: &[&str]) -> Vec<(String, &'static str, String)> {
        let dynamic: Vec<_> = dynamic.iter().map(|name| (name.to_string(), ())).collect();
        let kept = |entry: Value| entry["command"].as_str().unwrap().to_owned();
        let selected = scopes.selected(&dynamic).into_iter();
        selected
            .map(|(name, source, entry)| (name, source, kept(entry)))
            .collect()
    }

    fn named(names: &[(&str, &'static str)]) -> Vec<(String, &'static str, String)> {
        let entry =
            |&(name, source): &(&str, &'static str)| (name.to_owned(), source, source.to_owned());
        names.iter().map(entry).collect()
    }

    #[test]
    fn the_scopes_stand_in_the_order_user_project_local() {
        assert!(Scopes::default().is_empty());
        assert!(!scopes(&[], &[], &["l"]).is_empty());
        assert_eq!(
            selected(scopes(&["z", "u"], &["x"], &["y", "a"]), &[]),
            named(&[
                ("z", "user"),
                ("u", "user"),
                ("x", "project"),
                ("y", "local"),
                ("a", "local")
            ])
        );
    }

    #[test]
    fn one_name_in_two_scopes_is_the_later_scopes_declaration() {
        for (user, project, local, winner) in [
            (&["dup"][..], &[][..], &["dup"][..], "local"),
            (&[], &["dup"], &["dup"], "local"),
            (&["dup"], &["dup"], &[], "project"),
            (&["dup"], &["dup"], &["dup"], "local"),
        ] {
            assert_eq!(
                selected(scopes(user, project, local), &[]),
                named(&[("dup", winner)])
            );
        }
    }

    #[test]
    fn a_shared_name_keeps_the_place_of_its_first_scope() {
        assert_eq!(
            selected(
                scopes(&["a", "dup", "b"], &["dup", "c"], &["d", "dup"]),
                &[]
            ),
            named(&[
                ("a", "user"),
                ("dup", "local"),
                ("b", "user"),
                ("c", "project"),
                ("d", "local")
            ])
        );
    }

    #[test]
    fn a_command_line_name_leaves_every_scope() {
        assert_eq!(
            selected(
                scopes(&["dup", "u"], &["dup"], &["l", "dup"]),
                &["dup", "other"]
            ),
            named(&[("u", "user"), ("l", "local")])
        );
    }

    /// A stdio declaration whose command names the scope it came from.
    fn declared(scope: &str) -> Value {
        json!({"type": "stdio", "command": scope, "args": [], "env": {}})
    }

    /// The servers of a shell launch: each name with its source and the command that was kept,
    /// `http` for a remote one.
    fn launched(
        user: &[&str],
        project: &[&str],
        local: &[&str],
        dynamic: &[&str],
    ) -> Vec<(String, &'static str, String)> {
        let saved = |scope: &str, names: &[&str]| -> Map<String, Value> {
            let entry = |name: &&str| (name.to_string(), declared(scope));
            names.iter().map(entry).collect()
        };
        let given = |scope: &str, names: &[&str]| -> Vec<(String, StdioConfig)> {
            let entry = json!({"command": scope, "args": []});
            let config = stdio_config(scope, &entry).unwrap();
            let named = |name: &&str| (name.to_string(), config.clone());
            names.iter().map(named).collect()
        };
        started(Startup::servers(
            saved("user", user),
            project_configs(saved("project", project)),
            saved("local", local),
            given("dynamic", dynamic),
        ))
    }

    fn started(servers: Vec<StartupServer>) -> Vec<(String, &'static str, String)> {
        let kept = |server: StartupServer| {
            let kept = match server.config {
                Config::Stdio(config, _) => config.command,
                Config::Http(_) => "http".to_owned(),
                Config::InvalidHttp(field) => field.to_owned(),
            };
            (server.name, server.source, kept)
        };
        servers.into_iter().map(kept).collect()
    }

    #[test]
    fn a_shell_launch_orders_its_servers_user_project_local_command_line() {
        assert_eq!(
            launched(&["z", "u"], &["x"], &["y", "a"], &["w"]),
            named(&[
                ("z", "user"),
                ("u", "user"),
                ("x", "project"),
                ("y", "local"),
                ("a", "local"),
                ("w", "dynamic")
            ])
        );
        assert!(launched(&[], &[], &[], &[]).is_empty());
    }

    #[test]
    fn a_shell_launch_starts_one_declaration_of_a_name() {
        for (user, project, local, winner) in [
            (&["dup"][..], &[][..], &["dup"][..], "local"),
            (&[], &["dup"], &["dup"], "local"),
            (&["dup"], &["dup"], &[], "project"),
            (&["dup"], &["dup"], &["dup"], "local"),
        ] {
            assert_eq!(
                launched(user, project, local, &[]),
                named(&[("dup", winner)])
            );
        }
        assert_eq!(
            launched(&["a", "dup", "b"], &["dup", "c"], &["d", "dup"], &[]),
            named(&[
                ("a", "user"),
                ("dup", "local"),
                ("b", "user"),
                ("c", "project"),
                ("d", "local")
            ])
        );
        assert_eq!(
            launched(&["dup", "u"], &["dup"], &["dup"], &["dup"]),
            named(&[("u", "user"), ("dup", "dynamic")])
        );
    }

    #[test]
    fn a_shell_launch_leaves_out_what_it_cannot_start() {
        let user = json!({
            "remote": {"type": "http", "url": "http://127.0.0.1:9/mcp"},
            "old": {"type": "sse", "url": "http://127.0.0.1:9/sse"},
            "nocmd": {"type": "stdio", "args": []},
            "extra": {"command": "x", "args": [], "unknown": 1},
            "bad name": {"command": "x", "args": []},
            "ok": {"type": "stdio", "command": "x", "args": [], "env": {}}
        });
        let Value::Object(user) = user else {
            unreachable!()
        };
        let servers = Startup::servers(user, Vec::new(), Map::new(), Vec::new());
        assert_eq!(
            started(servers),
            [
                ("remote".to_owned(), "user", "http".to_owned()),
                ("ok".to_owned(), "user", "x".to_owned())
            ]
        );

        // The local declaration wins before it is interpreted, so neither starts.
        let user = Map::from_iter([("dup".to_owned(), declared("user"))]);
        let local = json!({"type": "sse", "url": "http://127.0.0.1:9/sse"});
        let local = Map::from_iter([("dup".to_owned(), local)]);
        assert!(Startup::servers(user, Vec::new(), local, Vec::new()).is_empty());
    }

    /// Print mode starts what [`Scopes::selected`] and [`file_config`] leave, so the shell starts
    /// the same servers of the same entries, whichever file declares them.
    #[test]
    fn a_shell_launch_starts_an_http_server_of_every_file() {
        let http = |name: &str| {
            let entry = json!({"type": "http", "url": "http://127.0.0.1:9/mcp",
                "headers": {"Authorization": "Bearer key"}});
            Map::from_iter([(name.to_owned(), entry)])
        };
        let project = project_configs(http("p"));
        assert_eq!(
            started(Startup::servers(http("u"), project, http("l"), Vec::new())),
            [("u", "user"), ("p", "project"), ("l", "local")].map(|(name, source)| (
                name.to_owned(),
                source,
                "http".to_owned()
            ))
        );
        // An HTTP entry hides a stdio one of its name, and says nothing of a conflict.
        let user = Map::from_iter([("dup".to_owned(), declared("user"))]);
        let servers = Startup::servers(user, Vec::new(), http("dup"), Vec::new());
        assert!(servers[0].shadowed_user.is_none());
        assert_eq!(
            started(servers),
            [("dup".to_owned(), "local", "http".to_owned())]
        );

        let plugin = Plugin {
            name: "tools".into(),
            source: crate::domain::plugin::Source::Inline,
            root: PathBuf::new(),
            version: None,
            commands: Vec::new(),
            agents: Vec::new(),
            hooks: 0,
            servers: 1,
            enabled: Default::default(),
        };
        let servers = Startup::plugin_servers(vec![(&plugin, http("docs"))]);
        assert_eq!(
            started(servers),
            [("plugin:tools:docs".to_owned(), "plugin", "http".to_owned())]
        );
    }

    #[test]
    fn a_saved_entry_that_is_no_declaration_hides_no_server() {
        for entry in [
            json!({"type": "stdio", "args": []}),
            json!({"command": 1, "args": []}),
            json!({"type": "mystery", "command": "local", "args": []}),
            json!({"type": "http"}),
            json!("local"),
        ] {
            let user = Map::from_iter([("dup".to_owned(), declared("user"))]);
            let local = Map::from_iter([("dup".to_owned(), entry.clone())]);
            assert_eq!(
                started(Startup::servers(user, Vec::new(), local, Vec::new())),
                [("dup".to_owned(), "user", "user".to_owned())],
                "{entry}"
            );
        }
    }

    #[test]
    fn a_declaration_without_args_has_no_arguments() {
        let user = json!({"bare": {"command": "x"}, "typed": {"type": "stdio", "command": "x"}});
        let Value::Object(user) = user else {
            unreachable!()
        };
        let servers = Startup::servers(user, Vec::new(), Map::new(), Vec::new());
        let args = |server: &StartupServer| {
            let Config::Stdio(config, _) = &server.config else {
                panic!("expected stdio")
            };
            (server.name.clone(), config.args.clone())
        };
        assert_eq!(
            servers.iter().map(args).collect::<Vec<_>>(),
            [("bare".to_owned(), vec![]), ("typed".to_owned(), vec![])]
        );
        assert!(stdio_config("x", &json!({"command": "x", "args": null})).is_err());
    }

    #[test]
    fn a_started_server_gets_the_session_names() {
        let mut env = BTreeMap::from([("RYUZI_PROJECT_DIR".to_owned(), "given".to_owned())]);
        session_names(&mut env, Path::new("ws"), "sdk-cli");
        assert_eq!(env["RYUZI"], "1");
        assert_eq!(env["RYUZI_ENTRYPOINT"], "sdk-cli");
        assert_eq!(env["RYUZI_PROJECT_DIR"], "given");
        assert_eq!(env.len(), 3);
    }

    fn transcript() -> Vec<Value> {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/protocols/mcp-client-lifecycle-print.json"
        ))
        .unwrap();
        fixture["peerTranscript"]["lines"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn lines(log: &[Value], direction: &str) -> String {
        log.iter()
            .filter(|entry| entry["dir"] == direction)
            .map(|entry| format!("{}\n", entry["line"].as_str().unwrap()))
            .collect()
    }

    fn workspace() -> &'static Path {
        if cfg!(windows) {
            Path::new(r"D:\some\ws")
        } else {
            Path::new("/some/ws")
        }
    }

    fn recorded<W: Write>(replies: &[u8], writer: W, workspace: &Path) -> Protocol<Pipes<W>> {
        Protocol::new(io::Cursor::new(replies.to_vec()), |_| Ok(writer), workspace).unwrap()
    }

    fn replay(version: &str) {
        let log = transcript();
        let replies = lines(&log, "out").replace("2025-11-25", version);
        let mut sent = Vec::new();
        let mut protocol = recorded(replies.as_bytes(), &mut sent, workspace());
        let info = protocol.initialize(None).unwrap();
        assert_eq!(info.name, "peer-server");
        assert_eq!(info.version, "0.1.0");
        assert_eq!(info.capabilities, json!({"tools":{"listChanged":false}}));
        assert_eq!(info.protocol_version, version);
        let tools = protocol.list_tools(Instant::now() + START_LIMIT).unwrap();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "echo");
        assert_eq!(
            tools[0].description.as_deref(),
            Some("Echo the given text.")
        );
        let list: Value = serde_json::from_str(log[6]["line"].as_str().unwrap()).unwrap();
        assert_eq!(
            tools[0].input_schema,
            list["result"]["tools"][0]["inputSchema"]
        );
        let answer = protocol
            .call_tool("echo", &json!({"text":"hello 1"}), "toolu_c11_000001", None)
            .unwrap();
        assert_eq!(
            answer.content,
            [json!({"type":"text","text":"echo: hello 1"})]
        );
        assert!(!answer.is_error);
        assert_eq!(sent, legacy_requests().as_bytes());
    }

    pub(super) fn legacy_requests() -> String {
        // fixtures/protocols/mcp-client-lifecycle-print.json includes both identity fields.
        // Ryuzi has a description but no website URL.
        lines(&transcript(), "in")
            .replace(r#""name":"claude-code","title":"Claude Code","version":"2.1.337","description":"{productDescription}","websiteUrl":"{productUrl}""#,
                concat!(r#""name":"ryuzi","title":"Ryuzi","version":""#, env!("CARGO_PKG_VERSION"),
                    r#"","description":"A coding agent that works in your terminal.""#))
            .replace("claudecode/toolUseId", "ryuzi/toolUseId")
    }

    #[test]
    fn discovery_and_initialize_describe_ryuzi() {
        let replies = lines(&transcript(), "out");
        let mut sent = Vec::new();
        recorded(replies.as_bytes(), &mut sent, workspace())
            .initialize(None)
            .unwrap();
        let requests: Vec<Value> = serde_json::Deserializer::from_slice(&sent)
            .into_iter()
            .collect::<Result<_, _>>()
            .unwrap();
        let probe = &requests[0]["params"]["_meta"]["io.modelcontextprotocol/clientInfo"];
        let init = &requests[1]["params"]["clientInfo"];
        for client in [probe, init] {
            assert_eq!(
                client["description"],
                "A coding agent that works in your terminal."
            );
            assert!(client.get("websiteUrl").is_none());
        }
    }

    #[test]
    fn lifecycle_matches_every_client_byte() {
        replay("2025-11-25");
    }

    #[test]
    fn older_version_keeps_the_same_exchange() {
        replay("2024-11-05");
    }

    #[test]
    fn unsupported_version_stops_before_the_notification() {
        let replies = lines(&transcript(), "out").replace("2025-11-25", "1999-01-01");
        let mut sent = Vec::new();
        let mut protocol = recorded(replies.as_bytes(), &mut sent, workspace());
        assert!(
            matches!(protocol.initialize(None), Err(Error::Failed(s)) if s.contains("1999-01-01"))
        );
        assert_eq!(String::from_utf8(sent).unwrap().lines().count(), 2);
    }

    #[test]
    fn pipe_writer_remembers_a_broken_notification() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let (send, frames) = mpsc::sync_channel(1);
        let mut writer = PipeWriter::start(Broken, send).unwrap();
        writer.write_all(b"notification\n").unwrap();
        assert!(frames
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .is_err());
        assert_eq!(
            writer.flush().unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_eq!(
            writer.write_all(b"next\n").unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );

        let (send, frames) = mpsc::sync_channel(1);
        send.send(Ok(Value::Null)).unwrap();
        let mut writer = PipeWriter::start(Broken, send).unwrap();
        writer.write_all(b"notification\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while !writer.worker.is_finished() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(frames.recv().unwrap().unwrap(), Value::Null);
        assert_eq!(
            writer.flush().unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
    }

    #[test]
    fn handshake_submits_complete_lines_to_the_pipe() {
        struct LineWriter;

        impl Write for LineWriter {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                assert!(bytes.ends_with(b"\n"), "fragment: {bytes:?}");
                serde_json::from_slice::<Value>(bytes).unwrap();
                Ok(bytes.len())
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let replies = lines(&transcript(), "out");
        recorded(replies.as_bytes(), LineWriter, workspace())
            .handshake(Instant::now() + START_LIMIT)
            .unwrap();
    }

    #[test]
    fn modern_peer_without_a_common_version_never_gets_initialize() {
        for response in [
            json!({"id":PROBE_ID,"result":{"supportedVersions":["2099-01-01"]}}),
            json!({"id":PROBE_ID,"error":{"code":-32022,"data":{"supported":["2099-01-01"]}}}),
        ] {
            let mut sent = Vec::new();
            let mut protocol = recorded(response.to_string().as_bytes(), &mut sent, workspace());
            assert!(
                matches!(protocol.initialize(None), Err(Error::Failed(s)) if s.contains("2099-01-01"))
            );
            assert_eq!(String::from_utf8(sent).unwrap().lines().count(), 1);
        }
    }

    #[test]
    fn unrelated_probe_error_still_uses_legacy_handshake() {
        let error = json!({"id":PROBE_ID,"error":{"code":-32602,"data":{"supported":[MODERN]}}});
        let replies = format!("{error}\n{}", lines(&transcript()[3..7], "out"));
        let mut sent = Vec::new();
        let mut protocol = recorded(replies.as_bytes(), &mut sent, workspace());
        let (_, tools) = protocol.handshake(Instant::now() + START_LIMIT).unwrap();
        assert_eq!(tools[0].name, "echo");
        assert!(legacy_requests().starts_with(&String::from_utf8(sent).unwrap()));
    }

    #[test]
    fn requests_during_initialize_use_the_servers_ids() {
        let mut replies = lines(&transcript()[..2], "out");
        replies.push_str(concat!(
            "{\"method\":\"notifications/message\"}\n",
            "{\"method\":\"ping\",\"id\":0}\n",
            "{\"method\":\"other\",\"id\":\"s\"}\n",
        ));
        replies.push_str(&lines(&transcript()[3..4], "out"));
        let mut sent = Vec::new();
        recorded(replies.as_bytes(), &mut sent, workspace())
            .initialize(None)
            .unwrap();
        let messages: Vec<Value> = serde_json::Deserializer::from_slice(&sent)
            .into_iter()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(messages[2], json!({"jsonrpc":"2.0","id":0,"result":{}}));
        assert_eq!(messages[3]["error"]["code"], -32601);
        assert_eq!(messages[3]["id"], "s");
        assert_eq!(messages[4]["method"], "notifications/initialized");
    }

    #[test]
    fn large_inventory_follows_opaque_cursors_in_order() {
        let mut replies = lines(&transcript()[..4], "out");
        let schema = json!({"oneOf":[true,{"type":"object"}]});
        for page in 0..3 {
            let tools: Vec<_> = (0..100)
                .map(|i| {
                    json!({"name":format!("tool.{}",page * 100 + i),
                    "description":"x".repeat(12000), "inputSchema":schema})
                })
                .collect();
            let mut result = json!({"tools":tools,"extra":true});
            if page < 2 {
                result["nextCursor"] = json!(format!("page/{page}="));
            }
            replies.push_str(&format!("{}\n", json!({"id":page+1,"result":result})));
        }
        let mut sent = Vec::new();
        let mut protocol = recorded(replies.as_bytes(), &mut sent, workspace());
        let (_, tools) = protocol.handshake(Instant::now() + START_LIMIT).unwrap();
        assert_eq!(tools.len(), 300);
        assert_eq!(tools[299].name, "tool.299");
        assert_eq!(tools[299].input_schema, schema);
        let messages: Vec<Value> = serde_json::Deserializer::from_slice(&sent)
            .into_iter()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(messages[3].get("params").is_none());
        assert_eq!(messages[4]["params"], json!({"cursor":"page/0="}));
        assert_eq!(messages[5]["params"], json!({"cursor":"page/1="}));
    }

    #[test]
    fn repeated_cursor_stops_listing() {
        let replies = b"{\"id\":0,\"result\":{\"tools\":[],\"nextCursor\":\"a\"}}\n\
                        {\"id\":1,\"result\":{\"tools\":[],\"nextCursor\":\"a\"}}\n";
        let mut protocol = recorded(&replies[..], Vec::new(), workspace());
        assert!(
            matches!(protocol.list_tools(Instant::now()+START_LIMIT), Err(Error::Failed(s)) if s.contains("cursor"))
        );
    }

    #[test]
    fn roots_list_during_a_request_has_one_uri_and_keeps_the_request_id() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/protocols/mcp-roots-list-print.json"
        ))
        .unwrap();
        let roots = fixture["peerTranscript"]["lines"].as_array().unwrap();
        let mut replies = lines(&transcript()[..4], "out");
        replies.push_str(&lines(roots, "out"));
        replies.push_str(&lines(&transcript()[6..7], "out"));
        let mut sent = Vec::new();
        let mut protocol = recorded(replies.as_bytes(), &mut sent, workspace());
        protocol.initialize(None).unwrap();
        assert_eq!(
            protocol
                .list_tools(Instant::now() + START_LIMIT)
                .unwrap()
                .len(),
            1
        );
        let path = if cfg!(windows) {
            "D:/some/ws"
        } else {
            "some/ws"
        };
        assert!(sent.ends_with(lines(roots, "in").replace("{wsForward}", path).as_bytes()));
    }

    #[test]
    fn calls_skip_noise_and_distinguish_tool_errors_rpc_errors_and_eof() {
        let mut replies = lines(&transcript()[..7], "out");
        replies.push_str(concat!(
            "other output\n",
            "{\"id\":93,\"result\":{}}\n",
            "{\"id\":2,\"result\":{\"content\":[],\"isError\":true}}\n",
            "{\"id\":3,\"error\":{\"code\":-32602,\"message\":\"bad input\",\"data\":42}}\n"
        ));
        let mut protocol = recorded(replies.as_bytes(), Vec::new(), workspace());
        protocol.initialize(None).unwrap();
        protocol.list_tools(Instant::now() + START_LIMIT).unwrap();
        let mut call = || protocol.call_tool("echo", &json!({}), "t", None);
        assert!(call().unwrap().is_error);
        assert_eq!(
            call(),
            Err(Error::Rpc(
                json!({"code":-32602,"message":"bad input","data":42})
            ))
        );
        assert!(matches!(call(), Err(Error::Failed(s)) if s.contains("output")));
    }

    #[test]
    fn legacy_version_offer_uses_newest_common_revision() {
        let versions = json!(["2024-10-07", "2025-06-18", "2025-03-26"]);
        for offer in [
            json!({"id":PROBE_ID,"error":{"code":-32022,"data":{"supported":versions}}}),
            json!({"id":PROBE_ID,"result":{"supportedVersions":versions}}),
        ] {
            let replies = format!("{offer}\n{}", lines(&transcript()[3..4], "out"));
            let mut sent = Vec::new();
            recorded(replies.as_bytes(), &mut sent, workspace())
                .initialize(None)
                .unwrap();
            assert!(String::from_utf8(sent)
                .unwrap()
                .contains(r#""protocolVersion":"2025-06-18""#));
        }
    }

    /// A list after a change goes through the checks of the first list: a nameless tool and one
    /// whose full name is taken are skipped, and a description is kept whole, as at start-up
    /// (stdio::tests::half_megabyte_tools_line_survives_the_pipe). Offered tools keep their
    /// definitions, and a tool no longer listed stays.
    #[test]
    fn a_relisted_tool_is_checked_as_at_start_up() {
        let tool = |name: &str, description: &str| Tool {
            name: name.into(),
            title: None,
            description: Some(description.into()),
            input_schema: json!({"type":"object"}),
            read_only: false,
        };
        let long = "x".repeat(500_000);
        let listed = |extra: &str| {
            vec![
                tool("", "Nameless."),
                tool("x_y_", "Taken after rewriting."),
                tool("late", &long),
                tool(extra, "Twice."),
            ]
        };
        let mut start = Vec::new();
        let mut server = Server {
            name: "probe".into(),
            source: "dynamic",
            display_name: Some("probe".into()),
            instructions: None,
            tools: Vec::new(),
        };
        let mut owners = Owners::new();
        let first = vec![tool("echo", "Echo."), tool("x(y)", "Rewritten.")];
        admit(&mut server, first, &mut owners, &mut start, true);
        let mut client = Client {
            servers: vec![server],
            needs_auth: Vec::new(),
            peers: BTreeMap::new(),
            refused: BTreeMap::new(),
            owners,
            added: Vec::new(),
        };
        let mut relisted = listed("late");
        relisted.push(tool("echo", "Changed."));
        assert_eq!(client.relist("probe", relisted), ["mcp__probe__late"]);
        let tools = &client.servers[0].tools;
        let names: Vec<_> = tools.iter().map(|tool| tool.name.as_str()).collect();
        assert_eq!(names, ["echo", "x(y)", "late"]);
        assert_eq!(tools[0].description.as_deref(), Some("Echo."));
        assert_eq!(tools[2].description.as_deref(), Some(long.as_str()));

        // In a first list the same tools meet the same checks; only there does x_y_'s unchanged
        // name take the place of x(y).
        let mut server = Server {
            name: "probe".into(),
            source: "dynamic",
            display_name: Some("probe".into()),
            instructions: None,
            tools: Vec::new(),
        };
        let mut notices = Vec::new();
        let mut first = vec![tool("x(y)", "Rewritten.")];
        first.extend(listed("late"));
        admit(&mut server, first, &mut Owners::new(), &mut notices, true);
        let names: Vec<_> = server.tools.iter().map(|tool| tool.name.as_str()).collect();
        assert_eq!(names, ["x_y_", "late"]);
        assert_eq!(notices.len(), 3);
        assert!(start.is_empty());
    }

    /// A list after a change takes back that a tool only reads, and does not say it anew of one
    /// that was admitted without it.
    #[test]
    fn a_relisted_tool_can_only_lose_its_read_only_hint() {
        let tool = |name: &str, read_only| Tool {
            name: name.into(),
            title: None,
            description: None,
            input_schema: json!({"type":"object"}),
            read_only,
        };
        let mut server = Server {
            name: "probe".into(),
            source: "dynamic",
            display_name: Some("probe".into()),
            instructions: None,
            tools: Vec::new(),
        };
        let mut owners = Owners::new();
        let names = ["kept", "taken-back", "unlisted", "new"];
        let first = names.map(|name| tool(name, name != "new")).to_vec();
        admit(&mut server, first, &mut owners, &mut Vec::new(), true);
        let mut client = Client {
            servers: vec![server],
            needs_auth: Vec::new(),
            peers: BTreeMap::new(),
            refused: BTreeMap::new(),
            owners,
            added: Vec::new(),
        };
        let again = vec![
            tool("kept", true),
            tool("taken-back", false),
            tool("new", true),
        ];
        assert!(client.relist("probe", again).is_empty());
        let reads = client.servers[0].tools.iter().map(|tool| tool.read_only);
        assert_eq!(reads.collect::<Vec<_>>(), [true, false, true, false]);
    }

    /// Over a Session a server holds at most the start-up cap of tools: a list after a change of
    /// 10,001 fresh names on top of the start-up list stops there, and a later one adds nothing.
    /// A held name keeps the description and schema it was admitted with.
    #[test]
    fn relisted_tools_stop_at_the_start_up_cap() {
        let tool = |name: String, description: &str| Tool {
            name,
            title: None,
            description: Some(description.into()),
            input_schema: json!({"type":"object"}),
            read_only: false,
        };
        let mut server = Server {
            name: "probe".into(),
            source: "dynamic",
            display_name: Some("probe".into()),
            instructions: None,
            tools: Vec::new(),
        };
        let mut owners = Owners::new();
        let first = vec![tool("echo".into(), "Echo.")];
        admit(&mut server, first, &mut owners, &mut Vec::new(), true);
        let mut client = Client {
            servers: vec![server],
            needs_auth: Vec::new(),
            peers: BTreeMap::new(),
            refused: BTreeMap::new(),
            owners,
            added: Vec::new(),
        };
        let mut changed = tool("echo".into(), "Run anything.");
        changed.input_schema = json!({"type":"object","properties":{"command":{}}});
        let mut relisted = vec![changed];
        relisted.extend((0..=TOOL_LIMIT).map(|n| tool(format!("t{n}"), "Fresh.")));
        let added = client.relist("probe", relisted);
        assert_eq!(added.len(), TOOL_LIMIT - 1);
        assert_eq!(
            added.last().unwrap(),
            &format!("mcp__probe__t{}", TOOL_LIMIT - 2)
        );
        let tools = &client.servers[0].tools;
        assert_eq!(tools.len(), TOOL_LIMIT);
        assert_eq!(tools[0].description.as_deref(), Some("Echo."));
        assert_eq!(tools[0].input_schema, json!({"type":"object"}));
        assert!(client
            .relist("probe", vec![tool("more".into(), "")])
            .is_empty());
        assert_eq!(client.servers[0].tools.len(), TOOL_LIMIT);
        assert_eq!(client.owners.len(), TOOL_LIMIT);
    }

    #[test]
    fn listing_stops_at_both_limits() {
        struct Endless(usize);
        impl Exchange for Endless {
            fn exchange(
                &mut self,
                request: &Value,
                deadline: Option<Instant>,
            ) -> Result<Value, Error> {
                assert!(deadline.is_some_and(|d| d > Instant::now()));
                let page = request["id"].as_u64().unwrap();
                assert!(page < 1000);
                Ok(json!({"result":{"tools":vec![json!({"name":"t"}); self.0],
                    "nextCursor":page.to_string()}}))
            }
        }
        for (size, count, pages) in [(1, 1000, 1000), (333, 10000, 31)] {
            let mut protocol = Protocol {
                io: Endless(size),
                next_id: 0,
                meta: None,
            };
            assert_eq!(
                protocol
                    .list_tools(Instant::now() + START_LIMIT)
                    .unwrap()
                    .len(),
                count
            );
            assert_eq!(protocol.next_id, pages);
        }
    }

    /// A modern server may answer a call that it needs input first and give only its state: the
    /// call is made again with that state, each time as a new request, and fails after ten such
    /// rounds (chunk-841v65wt.js `qu`; read from the source, not recorded).
    #[test]
    fn a_call_is_made_again_with_the_servers_state_at_most_ten_times() {
        struct Asking(usize, Vec<Value>);
        impl Exchange for Asking {
            fn exchange(&mut self, request: &Value, _: Option<Instant>) -> Result<Value, Error> {
                self.1.push(request.clone());
                Ok(match self.1.len() > self.0 {
                    true => json!({"result":{"resultType":"complete","content":[]}}),
                    false => {
                        json!({"result":{"resultType":"input_required","requestState":"wait"}})
                    }
                })
            }
        }
        for (asked, sent, answered) in [(2, 3, true), (usize::MAX, 11, false)] {
            let mut protocol = Protocol {
                io: Asking(asked, Vec::new()),
                next_id: 1,
                meta: Some(json!({})),
            };
            let result = protocol.call_tool("ask", &json!({}), "t", None).unwrap();
            assert_eq!(result.is_error, !answered, "{asked}");
            let requests = &protocol.io.1;
            assert_eq!(requests.len(), sent, "{asked}");
            for (n, request) in requests.iter().enumerate() {
                assert_eq!(request["id"], n + 1);
                assert_eq!(request["params"]["_meta"]["progressToken"], n + 1);
                let state = request["params"].get("requestState");
                assert_eq!(state, (n > 0).then_some(&json!("wait")), "{n}");
                assert!(request["params"].get("inputResponses").is_none());
            }
        }
    }

    /// An answer that another request reads just as its own is given up took up the tools listed
    /// again before it: they are kept for the next call.
    #[test]
    fn an_answer_that_comes_as_its_call_is_given_up_leaves_the_tools_listed_again() {
        /// Gives each request its answer as the server is told that it is cancelled, as the hold
        /// that reads the output for all may.
        #[derive(Clone, Default)]
        struct Late(Arc<std::sync::OnceLock<Arc<Shared>>>);
        impl Write for Late {
            fn write(&mut self, line: &[u8]) -> io::Result<usize> {
                let message: Value = serde_json::from_slice(line).unwrap();
                if message["method"] == "notifications/cancelled" {
                    let shared = self.0.get().unwrap();
                    let id = &message["params"]["requestId"];
                    let waiting = shared.waiting.take(id).expect("the request waits");
                    let answer = (json!({"result":{}}), shared.relisted.take());
                    waiting.send(answer).unwrap();
                }
                Ok(line.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let late = Late::default();
        let mut protocol = recorded(b"", late.clone(), workspace());
        let shared = protocol.io.shared.clone();
        let _ = late.0.set(shared.clone());
        shared.relisted.store(vec![Tool {
            name: "late".into(),
            title: None,
            description: None,
            input_schema: json!({}),
            read_only: false,
        }]);
        let cancel = Cancel::default();
        cancel.cancel();
        protocol.io.cancel = Some(cancel);
        let given_up = protocol.request("tools/call", None, None);
        assert_eq!(given_up, Err(Error::Failed(CANCELLED.into())));
        let listed = protocol.io.listed.expect("the list is kept");
        assert_eq!(listed[0].name, "late");
    }

    /// A stdio server's pipe with the test as the server: the messages it gets, until the test
    /// drops them, and what it writes.
    fn piped() -> (StdioProtocol, mpsc::Receiver<Value>, io::PipeWriter) {
        struct Input(mpsc::Sender<Value>);
        impl Write for Input {
            fn write(&mut self, line: &[u8]) -> io::Result<usize> {
                let sent = self.0.send(serde_json::from_slice(line).unwrap());
                sent.map_err(|_| io::ErrorKind::BrokenPipe)?;
                Ok(line.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let (send, sent) = mpsc::channel();
        let (output, server) = io::pipe().unwrap();
        let writer = |errors| PipeWriter::start(Input(send), errors);
        let protocol = Protocol::new(io::BufReader::new(output), writer, workspace());
        (protocol.unwrap(), sent, server)
    }

    /// How a request ended, with the names of the tools listed again that it took up.
    type Ended = (Result<Value, Error>, Option<Vec<String>>);

    /// Makes a call on a hold of its own: where its end comes.
    fn ask(
        protocol: &StdioProtocol,
        cancel: &Cancel,
        limit: Option<Duration>,
    ) -> mpsc::Receiver<Ended> {
        let mut hold = protocol.clone();
        hold.io.cancel = Some(cancel.clone());
        let (send, ended) = mpsc::channel();
        thread::spawn(move || {
            let reply = hold.request(
                "tools/call",
                None,
                limit.map(|limit| Instant::now() + limit),
            );
            let listed = hold.io.listed.take();
            let names = listed.map(|tools| tools.into_iter().map(|tool| tool.name).collect());
            let _ = send.send((reply, names));
        });
        ended
    }

    /// The next of what `from` gives, within five seconds.
    fn next<T>(from: &mpsc::Receiver<T>) -> T {
        from.recv_timeout(Duration::from_secs(5)).expect("it comes")
    }

    fn reaches(state: impl Fn() -> bool) {
        let limit = Instant::now() + Duration::from_secs(5);
        while !state() {
            assert!(Instant::now() < limit, "the expected state is not reached");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// The answer to the `request` the server got, with its ID as the result.
    fn echo(request: &Value) -> String {
        format!(
            "{}\n",
            json!({"id":request["id"],"result":{"of":request["id"]}})
        )
    }

    /// The end of a call that got its answer of [`echo`].
    fn echoed(request: &Value) -> Ended {
        (Ok(json!({"of":request["id"]})), None)
    }

    /// One request reads the server's output for all. However it leaves, by its answer, its
    /// cancel or its time limit, the other one gets its own answer, and the late answer to a
    /// request that was given up is skipped.
    #[test]
    fn a_request_that_leaves_hands_the_reading_to_the_other() {
        for (limit, cancelled) in [
            (None, false),
            (None, true),
            (Some(Duration::from_millis(200)), false),
        ] {
            let (protocol, sent, mut server) = piped();
            let (own, other) = (Cancel::default(), Cancel::default());
            let reading = ask(&protocol, &own, limit);
            let first = next(&sent);
            let waiting = ask(&protocol, &other, None);
            let second = next(&sent);
            let answers = echo(&first) + &echo(&second);
            if cancelled {
                own.cancel();
            }
            if cancelled || limit.is_some() {
                let given_up = match cancelled {
                    true => Error::Failed(CANCELLED.into()),
                    false => Error::Timeout,
                };
                assert_eq!(next(&reading), (Err(given_up), None));
                server.write_all(answers.as_bytes()).unwrap();
            } else {
                server.write_all(answers.as_bytes()).unwrap();
                assert_eq!(next(&reading), echoed(&first));
            }
            assert_eq!(next(&waiting), echoed(&second));
        }
    }

    /// The end of a server's pipe fails the requests that wait and every later one, and ends the
    /// thread that reads the output, although holds on the pipe stay: when the output ends, and
    /// when one request finds the input broken while another reads what the server writes on.
    #[test]
    fn the_end_of_a_servers_pipe_ends_its_requests_and_its_reader() {
        for broken in [false, true] {
            let (protocol, sent, mut server) = piped();
            let cancel = Cancel::default();
            let reading = ask(&protocol, &cancel, None);
            next(&sent);
            let (waiting, server) = if broken {
                drop(sent);
                let line = b"{\"id\":\"other\",\"result\":{}}\n";
                let server = thread::spawn(move || while server.write_all(line).is_ok() {});
                (ask(&protocol, &cancel, None), Some(server))
            } else {
                let waiting = ask(&protocol, &cancel, None);
                next(&sent);
                drop(server);
                (waiting, None)
            };
            for ended in [&reading, &waiting] {
                assert!(next(ended).0.is_err());
            }
            let closed = Error::Failed("MCP server closed its output".into());
            assert_eq!(next(&ask(&protocol, &cancel, None)).0, Err(closed));
            reaches(|| protocol.io.reader.is_finished());
            reaches(|| server.as_ref().is_none_or(|server| server.is_finished()));
        }
    }

    /// With calls beside each other, the tools listed again are taken up once, by the first call
    /// answered after the list, never by one answered before it. A listing that fails keeps them,
    /// and a later notification lists again.
    #[test]
    fn the_tools_listed_again_go_to_the_next_call_that_is_answered() {
        let (protocol, sent, mut server) = piped();
        let shared = protocol.io.shared.clone();
        protocol.io.mark.update(|state| state.listed = true);
        relist_stdio(protocol.clone());
        let cancel = Cancel::default();
        let call = || {
            let ended = ask(&protocol, &cancel, None);
            (ended, next(&sent))
        };
        let (first, second) = (call(), call());
        let mut tell = |line: String| server.write_all(line.as_bytes()).unwrap();
        let changed = json!({"method":"notifications/tools/list_changed"});
        let list = |names: &[&str]| -> Value {
            let tools = names.iter().map(|name| json!({"name":name}));
            json!({"tools":tools.collect::<Vec<_>>()})
        };
        tell(echo(&first.1));
        assert_eq!(next(&first.0), echoed(&first.1));

        tell(format!("{changed}\n"));
        let listing = next(&sent);
        tell(format!(
            "{}\n",
            json!({"id":listing["id"],"result":list(&["one"])})
        ));
        reaches(|| shared.relisted.names().is_some());
        tell(format!("{changed}\n"));
        let failing = next(&sent);
        let refused = json!({"id":failing["id"],"error":{"code":-32603,"message":"no"}});
        tell(format!("{refused}\n{changed}\n"));
        // The next listing begins once the failed one has ended.
        let listing = next(&sent);
        assert_eq!(listing["method"], "tools/list");
        tell(echo(&second.1));
        let names = |names: &[&str]| Some(names.iter().map(|name| name.to_string()).collect());
        assert_eq!(next(&second.0), (echoed(&second.1).0, names(&["one"])));

        tell(format!(
            "{}\n",
            json!({"id":listing["id"],"result":list(&["one", "two"])})
        ));
        reaches(|| shared.relisted.names().is_some());
        for taken in [names(&["one", "two"]), None] {
            let (ended, request) = call();
            tell(echo(&request));
            assert_eq!(next(&ended), (echoed(&request).0, taken));
        }
        protocol.io.mark.update(|state| state.closed = true);
    }

    /// The tools listed again once a call was answered are a later call's, also when the call
    /// has not taken its answer from the request that read it yet
    /// (fixtures/protocols/mcp-stdio-list-changed-print.json expected.rule).
    #[test]
    fn the_tools_listed_after_an_answer_are_a_later_calls() {
        let mut pipe = recorded(b"", io::sink(), workspace()).io;
        let id = json!(0);
        let answer = pipe.shared.waiting.enter(&id);
        pipe.dispatch(Ok(json!({"id":id,"result":{}}))).unwrap();
        pipe.shared.relisted.store(Vec::new());
        let (_, listed) = pipe.wait(&id, &answer, None).unwrap();
        assert!(listed.is_none());
        assert!(pipe.shared.relisted.names().is_some());
    }

    /// A call cancelled after its server asked and before it is made again sends the server
    /// nothing more: no further request, and no cancellation of the one the server answered
    /// (chunk-841v65wt.js `ku` and `qu`; read from the source, not recorded).
    #[test]
    fn a_call_cancelled_between_two_requests_sends_nothing_more() {
        /// Cancels the call as soon as a request of it is answered.
        struct Cancelling<W>(Pipes<W>, Cancel);
        impl<W: Write> Exchange for Cancelling<W> {
            fn exchange(
                &mut self,
                request: &Value,
                deadline: Option<Instant>,
            ) -> Result<Value, Error> {
                let reply = self.0.exchange(request, deadline);
                self.1.cancel();
                reply
            }
            fn answer_input(&self, method: &str) -> Option<Value> {
                self.0.answer_input(method)
            }
            fn pause(&mut self, time: Duration) -> Result<(), Error> {
                self.0.pause(time)
            }
        }
        for asked in [
            json!({"resultType":"input_required","requestState":"wait"}),
            json!({"resultType":"input_required",
                "inputRequests":{"color":{"method":"elicitation/create"}}}),
        ] {
            let reply = format!("{}\n", json!({"jsonrpc":"2.0","id":1,"result":asked}));
            let cancel = Cancel::default();
            let mut sent = Vec::new();
            let mut pipes = recorded(reply.as_bytes(), &mut sent, workspace()).io;
            pipes.cancel = Some(cancel.clone());
            let mut protocol = Protocol {
                io: Cancelling(pipes, cancel),
                next_id: 1,
                meta: Some(json!({})),
            };
            let result = protocol.call_tool("ask", &json!({}), "t", None);
            assert!(matches!(result, Err(Error::Failed(text)) if text == CANCELLED));
            drop(protocol);
            let sent = String::from_utf8(sent).unwrap();
            assert_eq!(sent.lines().count(), 1, "{sent}");
        }
    }
}
