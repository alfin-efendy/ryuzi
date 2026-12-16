//! The MCP client and the peers of a launch.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, ChildStdout};
use std::sync::{mpsc, Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use crate::application::tools::mcp::{CallResult, Mcp, Server, Tool};
use crate::domain::action::ToolUse;
use crate::domain::permission::Grant;
use crate::domain::plugin::Plugin;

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

pub struct StdioConfig {
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

pub enum Config {
    Stdio(StdioConfig),
    Http(http::Config),
    InvalidHttp(&'static str),
}

// The shell accepts only stdio. The caller's inventory type selects its parser.
pub trait Entry: Sized {
    fn parse(name: &str, entry: &Value) -> Result<Self, String>;
    fn transport(self) -> Config;
}

impl Entry for StdioConfig {
    fn parse(name: &str, entry: &Value) -> Result<Self, String> {
        stdio_config(name, entry)
    }
    fn transport(self) -> Config {
        Config::Stdio(self)
    }
}

impl Entry for Config {
    fn parse(name: &str, entry: &Value) -> Result<Self, String> {
        if entry.get("type").is_some_and(|kind| kind == "http") {
            check_name(name)?;
            http::Config::parse(name, entry)
        } else {
            stdio_config(name, entry).map(Self::Stdio)
        }
    }
    fn transport(self) -> Config {
        self
    }
}

// The process unit tests pass their StdioConfig values directly to Client::start.
#[cfg(test)]
type Dynamic = StdioConfig;
#[cfg(not(test))]
type Dynamic = Config;

pub struct ServerInfo {
    pub name: String,
    #[cfg_attr(not(test), allow(dead_code))]
    pub version: String,
    pub capabilities: Value,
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
        .map(|(name, entry)| Ok((name.clone(), C::parse(name, entry)?)))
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

/// The stdio servers of `entries`, in `.mcp.json` order.
pub fn project_stdio_servers(entries: Map<String, Value>) -> Vec<(String, StdioConfig)> {
    entries
        .into_iter()
        .filter_map(|(name, entry)| {
            let config = file_config::<StdioConfig>(&name, entry)?;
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

// Files can specify stdio explicitly. Other transports and unknown fields fail per entry.
fn file_config<C: Entry>(name: &str, mut entry: Value) -> Option<C> {
    if entry.get("type").is_some_and(|kind| kind == "stdio") {
        entry.as_object_mut().unwrap().remove("type");
    }
    C::parse(name, &entry).ok()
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
    let command = entry["command"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("{name}.command must be a nonempty string"))?
        .to_owned();
    let args = serde_json::from_value(entry["args"].clone())
        .map_err(|_| format!("{name}.args must be an array of strings"))?;
    let env = match entry.get("env") {
        None => BTreeMap::new(),
        Some(env) if env.is_object() => serde_json::from_value(env.clone())
            .map_err(|_| format!("{name}.env values must be strings"))?,
        Some(_) => return Err(format!("{name}.env must be an object")),
    };
    Ok(StdioConfig { command, args, env })
}

pub struct Client {
    servers: Vec<Server>,
    needs_auth: Vec<String>,
    peers: BTreeMap<String, Peer>,
}

const START_LIMIT: Duration = Duration::from_secs(30);
type Connection = Result<(Peer, Vec<Tool>), Error>;

#[derive(Default)]
struct ProcessSlot {
    process: Weak<stdio::Process>,
    closed: bool,
    ready: bool,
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

fn expire(slot: &Slot) -> bool {
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    if !slot.ready {
        slot.close();
    }
    !slot.ready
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
    config: StdioConfig,
}

/// Drops from the project `.mcp.json` entries every server whose name a command-line
/// (`--mcp-config`) server holds, so the shadowed project server is never asked about or
/// started. Both print mode and the shell read project entries through this.
pub fn without_dynamic<C>(
    mut project: Map<String, Value>,
    dynamic: &[(String, C)],
) -> Map<String, Value> {
    for (name, _) in dynamic {
        project.shift_remove(name);
    }
    project
}

impl From<(String, StdioConfig)> for StartupServer {
    fn from((name, config): (String, StdioConfig)) -> Self {
        Self {
            name,
            source: "dynamic",
            config,
        }
    }
}

impl From<(String, &'static str, StdioConfig)> for StartupServer {
    fn from((name, source, config): (String, &'static str, StdioConfig)) -> Self {
        Self {
            name,
            source,
            config,
        }
    }
}

struct Pending {
    name: String,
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
                mut config,
            } = server.into();
            let workspace = workspace.to_owned();
            let slot = Slot::default();
            shutdown.slots.push(slot.clone());
            let process_slot = slot.clone();
            let sender = sender.clone();
            let worker = thread::Builder::new().spawn(move || {
                let _until_finished = sender;
                session_names(&mut config.env, &workspace, "cli");
                let (process, (reader, writer)) = start_in_slot(&process_slot, deadline, || {
                    let (process, reader, writer) = stdio::start(&config, &workspace, None)?;
                    Ok((process, (reader, writer)))
                })?;
                let mut protocol = Protocol::new(reader, writer, &workspace);
                let result = protocol.handshake(deadline);
                // Commit success under the same lock used by both deadline checks.
                let mut slot = process_slot.lock().unwrap_or_else(|e| e.into_inner());
                if slot.closed || Instant::now() >= deadline {
                    slot.close();
                    return Err(Error::Timeout);
                }
                let (info, tools) = result?;
                slot.ready = true;
                Ok((
                    Peer {
                        info,
                        transport: Transport::Stdio {
                            protocol,
                            _process: process,
                        },
                    },
                    tools,
                ))
            });
            pending.push(Pending {
                name,
                source,
                slot,
                worker,
            });
        }
        let slots = shutdown.slots.clone();
        // If the timer cannot start, poll still expires unfinished connections.
        let _ = timer_thread.spawn(move || {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if timer.recv_timeout(remaining) == Err(mpsc::RecvTimeoutError::Timeout) {
                for slot in slots {
                    expire(&slot);
                }
            }
        });
        (Self { deadline, pending }, shutdown)
    }

    pub fn poll(&mut self) -> Option<(Client, Vec<String>)> {
        if Instant::now() < self.deadline
            && self
                .pending
                .iter()
                .any(|p| p.worker.as_ref().is_ok_and(|w| !w.is_finished()))
        {
            return None;
        }
        let entries = self.pending.drain(..).map(
            |Pending {
                 name,
                 source,
                 slot,
                 worker,
             }| {
                let connect = move || {
                    let worker = worker?;
                    if !worker.is_finished() && expire(&slot) {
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

impl Client {
    /// `entrypoint` is the launch's entry point as the journal names it.
    pub fn start(
        project: Map<String, Value>,
        dynamic: Vec<(String, Dynamic)>,
        plugins: Vec<(&Plugin, Map<String, Value>)>,
        workspace: &Path,
        entrypoint: &str,
        notices: &mut Vec<String>,
    ) -> Self {
        // A project server whose name a command-line server holds is dropped, and the project's
        // servers stand before the command line's; the interactive shell's session must match.
        let project = without_dynamic(project, &dynamic);
        let project = project.into_iter().map(|(name, entry)| {
            let config = file_config::<Config>(&name, entry);
            (name, "project", config, None)
        });
        let dynamic = dynamic
            .into_iter()
            .map(|(name, config)| (name, "dynamic", Some(config.transport()), None));
        let plugins = plugins.into_iter().flat_map(|(plugin, entries)| {
            entries.into_iter().map(move |(name, entry)| {
                let config =
                    file_config::<Config>(&name, entry).filter(|_| plain_name(&plugin.name));
                let name = format!("plugin:{}:{name}", plugin.name);
                (name, "plugin", config, Some(plugin))
            })
        });
        let entries =
            project
                .chain(dynamic)
                .chain(plugins)
                .map(|(name, source, config, plugin)| {
                    let server = name.clone();
                    let connect = config.map(|config| {
                        move || match config {
                            Config::Http(config) => http::connect(server, config),
                            Config::InvalidHttp(field) => {
                                Err(Error::Http(http::Fault::InvalidCharacter(field)))
                            }
                            Config::Stdio(mut config) => {
                                session_names(&mut config.env, workspace, entrypoint);
                                Peer::connect(&config, workspace, plugin)
                            }
                        }
                    });
                    (name, source, connect)
                });
        Self::assemble(entries, entrypoint, notices)
    }

    fn assemble<F: FnOnce() -> Connection>(
        entries: impl Iterator<Item = (String, &'static str, Option<F>)>,
        entrypoint: &str,
        notices: &mut Vec<String>,
    ) -> Self {
        let mut peers = BTreeMap::new();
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
                match connect() {
                    Ok((peer, tools)) => {
                        server.display_name = Some(peer.info.name.clone());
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
                                if earlier == &server.name && plain_name(&tool.name) {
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
                        peers.insert(server.name.clone(), peer);
                    }
                    Err(Error::Http(http::Fault::NeedsAuth)) => needs_auth.push(name.clone()),
                    Err(Error::Http(http::Fault::InvalidCharacter(field))) => notices.push(
                        format!("MCP server {name:?} failed: invalid character in {field}."),
                    ),
                    Err(Error::Timeout) => notices.push(format!(
                        "MCP server {:?} failed: connection timed out after 30000ms.",
                        server.name
                    )),
                    Err(_) if entrypoint == "cli" => {
                        notices.push(format!("MCP server {:?} failed to start.", server.name))
                    }
                    Err(_) => {}
                }
            }
            servers.push(server);
        }
        Self {
            servers,
            needs_auth,
            peers,
        }
    }

    /// The connected servers, in configuration order, with how they were configured and the
    /// tools they offer. A failed or still-connecting server is not listed.
    pub fn started_servers(&self) -> Vec<StartedServer> {
        self.servers
            .iter()
            .filter(|server| self.peers.contains_key(&server.name))
            .map(|server| StartedServer {
                name: server.name.clone(),
                source: server.source,
                tools: server.tools.iter().map(|tool| tool.name.clone()).collect(),
            })
            .collect()
    }
}

/// A connected server as the read-only /mcp panel shows it.
pub struct StartedServer {
    pub name: String,
    pub source: &'static str,
    pub tools: Vec<String>,
}

impl Mcp for Client {
    fn servers(&self) -> &[Server] {
        &self.servers
    }

    fn needs_auth(&self) -> &[String] {
        &self.needs_auth
    }

    fn call(&mut self, server: &str, tool: &str, call: &ToolUse) -> Result<CallResult, String> {
        if !self.servers.iter().any(|s| {
            s.name == server
                && s.tools
                    .iter()
                    .any(|t| t.name == tool && s.full_name(t) == call.name)
        }) {
            return Err(format!("MCP tool {} is unavailable", call.name));
        }
        self.peers
            .get_mut(server)
            .ok_or_else(|| format!("MCP server {server} is unavailable"))?
            .call_tool(tool, Value::Object(call.input.clone()), &call.id)
            .map_err(|error| match error {
                Error::Failed(text) => text,
                Error::Timeout => "MCP request timed out".into(),
                Error::Http(_) => format!("MCP server {server:?} request failed"),
                Error::Rpc(error) => error["message"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| error.to_string()),
            })
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        for peer in std::mem::take(&mut self.peers).into_values() {
            peer.close();
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Timeout,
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
    pub info: ServerInfo,
    transport: Transport,
}

enum Transport {
    // Fields drop in order. Close stdin before waiting for the server to exit.
    Stdio {
        protocol: Protocol<Pipes<BufReader<ChildStdout>, ChildStdin>>,
        _process: Arc<stdio::Process>,
    },
    Http(Box<Protocol<http::Session>>),
}

impl Peer {
    pub fn connect(
        config: &StdioConfig,
        workspace: &Path,
        plugin: Option<&Plugin>,
    ) -> Result<(Self, Vec<Tool>), Error> {
        let deadline = Instant::now() + START_LIMIT;
        let (process, reader, writer) = stdio::start(config, workspace, plugin)?;
        let mut protocol = Protocol::new(reader, writer, workspace);
        // A deadline checked between lines cannot interrupt a blocked pipe. Keep the
        // process here while the worker owns the pipes for the entire handshake.
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new().spawn(move || {
            let result = protocol
                .handshake(deadline)
                .map(|(info, tools)| (info, protocol, tools));
            let _ = send.send(result);
        })?;
        match receive.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(Ok((info, protocol, tools))) => Ok((
                Self {
                    info,
                    transport: Transport::Stdio {
                        protocol,
                        _process: Arc::new(process),
                    },
                },
                tools,
            )),
            Err(mpsc::RecvTimeoutError::Timeout) | Ok(Err(Error::Timeout)) => {
                process.end_tree();
                // Reap outside the connection budget, without waiting for the EOF grace period.
                std::thread::spawn(move || drop(process));
                Err(Error::Timeout)
            }
            Ok(Err(error)) => Err(error),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err(Error::Failed("MCP startup worker stopped".into()))
            }
        }
    }

    pub fn call_tool(
        &mut self,
        name: &str,
        arguments: Value,
        tool_use_id: &str,
    ) -> Result<CallResult, Error> {
        match &mut self.transport {
            Transport::Stdio { protocol, .. } => {
                protocol.call_tool(name, &arguments, tool_use_id, None)
            }
            Transport::Http(protocol) => protocol.call_http(name, arguments, tool_use_id),
        }
    }

    pub fn close(self) {
        drop(self);
    }
}

struct Pipes<R, W> {
    writer: W,
    reader: R,
    workspace: PathBuf,
}

trait Exchange {
    fn exchange(&mut self, message: &Value, deadline: Option<Instant>) -> Result<Value, Error>;
}

struct Protocol<T> {
    io: T,
    next_id: u64,
}

fn string(object: &Value, key: &str) -> Result<String, Error> {
    object[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::Failed(format!("Missing {key} in MCP response")))
}

impl<R: BufRead, W: Write> Protocol<Pipes<R, W>> {
    fn new(reader: R, writer: W, workspace: &Path) -> Self {
        Self {
            io: Pipes {
                writer,
                reader,
                workspace: workspace.to_owned(),
            },
            next_id: 0,
        }
    }
}

impl<T: Exchange> Protocol<T> {
    fn handshake(&mut self, deadline: Instant) -> Result<(ServerInfo, Vec<Tool>), Error> {
        let info = self.initialize(Some(deadline))?;
        let tools = if info.capabilities["tools"].is_object() {
            self.list_tools(Some(deadline))?
        } else {
            Vec::new()
        };
        Ok((info, tools))
    }

    fn initialize(&mut self, deadline: Option<Instant>) -> Result<ServerInfo, Error> {
        const VERSION: &str = "2025-11-25";
        let client = json!({
            "name":"ryuzi", "title":"Ryuzi", "version":env!("CARGO_PKG_VERSION"),
            "description":"A coding agent that works in your terminal."
        });
        let capabilities =
            json!({"roots":{"listChanged":true}, "elicitation":{"form":{}, "url":{}}});
        let probe = json!({
            "jsonrpc":"2.0", "id":"server-discover-probe-1", "method":"server/discover",
            "params":{"_meta":{
                "io.modelcontextprotocol/protocolVersion":"2026-07-28",
                "io.modelcontextprotocol/clientInfo":client,
                "io.modelcontextprotocol/clientCapabilities":capabilities
            }}
        });
        // An RPC error (including method not found) still leads to initialize.
        self.io.exchange(&probe, deadline)?;
        let result = self.request(
            "initialize",
            Some(json!({
                "protocolVersion":VERSION, "capabilities":capabilities, "clientInfo":client
            })),
            deadline,
        )?;
        let protocol_version = string(&result, "protocolVersion")?;
        if !matches!(
            protocol_version.as_str(),
            VERSION | "2025-06-18" | "2025-03-26" | "2024-11-05" | "2024-10-07"
        ) {
            return Err(Error::Failed(format!(
                "Server's protocol version is not supported: {protocol_version}"
            )));
        }
        let info = ServerInfo {
            name: string(&result["serverInfo"], "name")?,
            version: string(&result["serverInfo"], "version")?,
            capabilities: result["capabilities"].clone(),
            protocol_version,
        };
        self.io.exchange(
            &json!({"jsonrpc":"2.0", "method":"notifications/initialized"}),
            deadline,
        )?;
        Ok(info)
    }

    fn list_tools(&mut self, deadline: Option<Instant>) -> Result<Vec<Tool>, Error> {
        let result = self.request("tools/list", None, deadline)?;
        result["tools"]
            .as_array()
            .ok_or_else(|| Error::Failed("Missing tools list".into()))?
            .iter()
            .map(|tool| {
                Ok(Tool {
                    name: string(tool, "name")?,
                    title: tool["title"].as_str().map(str::to_owned),
                    description: tool["description"].as_str().map(str::to_owned),
                    input_schema: tool["inputSchema"].clone(),
                })
            })
            .collect()
    }

    fn call_tool(
        &mut self,
        name: &str,
        arguments: &Value,
        tool_use_id: &str,
        deadline: Option<Instant>,
    ) -> Result<CallResult, Error> {
        let params = json!({
            "name":name, "arguments":arguments,
            "_meta":{"ryuzi/toolUseId":tool_use_id,"progressToken":self.next_id}
        });
        let mut result = self.request("tools/call", Some(params), deadline)?;
        let Value::Array(content) = result["content"].take() else {
            return Err(Error::Failed("Missing tool result content".into()));
        };
        Ok(CallResult {
            content,
            is_error: result["isError"] == true,
            reconnected_server: None,
        })
    }

    fn request(
        &mut self,
        method: &str,
        params: Option<Value>,
        deadline: Option<Instant>,
    ) -> Result<Value, Error> {
        // Keep the recorded insertion order, including the absence of params for tools/list.
        let mut message = json!({"method":method});
        if let Some(params) = params {
            message["params"] = params;
        }
        message["jsonrpc"] = json!("2.0");
        message["id"] = json!(self.next_id);
        self.next_id += 1;
        let mut reply = self.io.exchange(&message, deadline)?;
        if let Some(error) = reply.get_mut("error") {
            return Err(Error::Rpc(error.take()));
        }
        Ok(reply["result"].take())
    }
}

impl<R: BufRead, W: Write> Pipes<R, W> {
    fn send(&mut self, message: &Value) -> Result<(), Error> {
        writeln!(self.writer, "{message}")?;
        self.writer.flush()?;
        Ok(())
    }
}

impl<R: BufRead, W: Write> Exchange for Pipes<R, W> {
    /// Only one client request is outstanding. The server has its own request IDs.
    fn exchange(&mut self, request: &Value, deadline: Option<Instant>) -> Result<Value, Error> {
        self.send(request)?;
        let Some(id) = request.get("id") else {
            return Ok(Value::Null);
        };
        let mut line = Vec::new();
        loop {
            if deadline.is_some_and(|end| Instant::now() >= end) {
                return Err(Error::Timeout);
            }
            line.clear();
            if self.reader.read_until(b'\n', &mut line)? == 0 {
                return Err(Error::Failed("MCP server closed its output".into()));
            }
            let Ok(message) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            if message["method"] == "roots/list" {
                let uri = url::Url::from_file_path(&self.workspace)
                    .map_err(|_| Error::Failed("Invalid workspace path".into()))?;
                self.send(&json!({
                    "result":{"roots":[{"uri":uri.as_str()}]}, "jsonrpc":"2.0", "id":message["id"]
                }))?;
            } else if message.get("method").is_none() && message["id"] == *id {
                return Ok(message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "../../../fixtures/protocols/mcp-client-lifecycle-print.json"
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

    fn replay(version: &str) {
        let log = transcript();
        let replies = lines(&log, "out").replace("2025-11-25", version);
        let mut sent = Vec::new();
        let mut protocol = Protocol::new(replies.as_bytes(), &mut sent, workspace());
        let info = protocol.initialize(None).unwrap();
        assert_eq!(info.name, "peer-server");
        assert_eq!(info.version, "0.1.0");
        assert_eq!(info.capabilities, json!({"tools":{"listChanged":false}}));
        assert_eq!(info.protocol_version, version);
        let tools = protocol.list_tools(None).unwrap();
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
        // fixtures/protocols/mcp-client-lifecycle-print.json includes both identity fields.
        // Ryuzi has a description but no website URL.
        let expected = lines(&log, "in")
            .replace(r#""name":"claude-code","title":"Claude Code","version":"2.1.337","description":"{productDescription}","websiteUrl":"{productUrl}""#,
                concat!(r#""name":"ryuzi","title":"Ryuzi","version":""#, env!("CARGO_PKG_VERSION"),
                    r#"","description":"A coding agent that works in your terminal.""#))
            .replace("claudecode/toolUseId", "ryuzi/toolUseId");
        assert_eq!(sent, expected.as_bytes());
    }

    #[test]
    fn discovery_and_initialize_describe_ryuzi() {
        let replies = lines(&transcript(), "out");
        let mut sent = Vec::new();
        Protocol::new(replies.as_bytes(), &mut sent, workspace())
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
        let mut protocol = Protocol::new(replies.as_bytes(), &mut sent, workspace());
        assert!(
            matches!(protocol.initialize(None), Err(Error::Failed(s)) if s.contains("1999-01-01"))
        );
        assert_eq!(String::from_utf8(sent).unwrap().lines().count(), 2);
    }

    #[test]
    fn roots_list_during_a_request_has_one_uri_and_keeps_the_request_id() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../fixtures/protocols/mcp-roots-list-print.json"
        ))
        .unwrap();
        let roots = fixture["peerTranscript"]["lines"].as_array().unwrap();
        let mut replies = lines(&transcript()[..4], "out");
        replies.push_str(&lines(roots, "out"));
        replies.push_str(&lines(&transcript()[6..7], "out"));
        let mut sent = Vec::new();
        let mut protocol = Protocol::new(replies.as_bytes(), &mut sent, workspace());
        protocol.initialize(None).unwrap();
        assert_eq!(protocol.list_tools(None).unwrap().len(), 1);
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
        let mut protocol = Protocol::new(replies.as_bytes(), Vec::new(), workspace());
        protocol.initialize(None).unwrap();
        protocol.list_tools(None).unwrap();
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
}
