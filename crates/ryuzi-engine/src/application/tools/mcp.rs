//! MCP servers selected for a launch. The tool loop sees their inventory,
//! sign-in requirements and calls, never the underlying transport.
use super::mcp_clients::{Client, Clients, SESSION};
use super::mcp_result::{pictures, too_long, Limits};
use super::{
    Actions, Cancel, Effects, Grant, Message, Report, ToolResult, ToolSpec, ToolUse, Worker,
};
use crate::application::chat::ResultCounter;
use crate::domain::action::{Image, ResultBlock};
use crate::domain::image::{undecoded, Format};
use crate::domain::permission::McpServer;
#[cfg(not(any(test, feature = "testing")))]
use base64::{engine::general_purpose::STANDARD, Engine};
#[cfg(any(test, feature = "testing"))]
pub use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Tries a server's connection again, until the handle it is given is cancelled: why its tools are
/// not there yet.
pub type Retry = Box<dyn FnOnce(&Cancel) -> Option<String> + Send>;

pub trait Mcp: Send {
    fn servers(&self) -> &[Server];
    fn is_stdio(&self, _server: &str) -> bool {
        false
    }
    fn needs_auth(&self) -> &[String] {
        &[]
    }
    /// The unambiguous server whose sign-in failure allows a retry.
    fn refused_server(&self, _tool: &str) -> Option<String> {
        None
    }
    /// What tries the connection again for an unlisted tool, without executing it. It can wait for
    /// the server for long, so it runs apart from the client.
    fn retry_unavailable(&mut self, _server: &str) -> Option<Retry> {
        None
    }
    fn call(&mut self, server: &str, tool: &str, call: &ToolUse) -> Result<CallResult, String>;
    fn call_with_cancel(
        &mut self,
        server: &str,
        tool: &str,
        call: &ToolUse,
        _cancel: &Cancel,
    ) -> Result<CallResult, String> {
        self.call(server, tool, call)
    }
    /// Starts the call on a thread of its own, for a call that may go on running after its Turn
    /// has moved on: the channel its [`Answer`] comes on, the call being cancelled through
    /// `cancel` alone, and `tasks` saying what a Task the server makes of it may do. It waits for
    /// nothing: a server that has to be started again is started on that thread. None when this
    /// server's calls cannot run apart; the caller then makes the call as usual.
    fn start_call(
        &mut self,
        _server: &str,
        _tool: &str,
        _call: &ToolUse,
        _cancel: &Cancel,
        _tasks: Tasks,
    ) -> Option<Receiver<Answer>> {
        None
    }
    /// The full names of the tools that a server's list change added to [`Mcp::servers`] since
    /// the last time this was asked.
    fn take_added(&mut self) -> Vec<String> {
        Vec::new()
    }
}

/// What a server's Task of a call that runs apart may do ([`Mcp::start_call`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tasks {
    /// The call declares no Tasks extension: the server answers it itself.
    #[default]
    Off,
    /// The server may make a Task of the call, which is followed as part of the call.
    Inline,
    /// The server may make a Task of the call, which is told at once and followed apart.
    Apart,
}

/// What comes on the channel of a call that runs apart.
#[derive(Debug)]
pub enum Answer {
    /// The server made a Task of the call: the Task's end comes after this.
    Task(ServerTask),
    /// The call's result, as [`Mcp::call_with_cancel`] would give it.
    Done(Result<CallResult, String>),
    /// The server cancelled its Task of the call, and why.
    Cancelled(String),
}

/// A Task a server made of a call.
#[derive(Debug, Clone)]
pub struct ServerTask {
    /// The ID the server knows it by.
    pub id: String,
    /// How long the server asked to be left between two questions about it.
    pub poll: Duration,
    /// Set when the Session leaves the Task running on the server: the questions about it end
    /// without tasks/cancel.
    pub left: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct Server {
    pub name: String,
    pub source: &'static str,
    /// The connected peer's name, absent on a failed connection.
    pub display_name: Option<String>,
    pub instructions: Option<String>,
    pub tools: Vec<Tool>,
}

#[derive(Clone)]
pub struct Tool {
    pub name: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub input_schema: Value,
    /// Whether the server says that the tool only reads (`annotations.readOnlyHint`). It is the
    /// server's own claim, which counts in plan mode alone.
    pub read_only: bool,
}

#[derive(Debug, PartialEq)]
pub struct CallResult {
    pub content: Vec<Value>,
    pub is_error: bool,
    /// The failure is plain text rather than a tool's content blocks.
    pub plain_error: bool,
    pub reconnected_server: Option<String>,
}

impl Server {
    fn normalized_name(&self) -> String {
        // Only plugin inventory names have separators outside the tool alphabet.
        self.name.replace(':', "_")
    }

    pub fn tool_prefix(&self) -> String {
        format!("mcp__{}__", self.normalized_name())
    }

    pub fn full_name(&self, tool: &Tool) -> String {
        // This rewrite follows a reading of the comparator's code, not a recording. That
        // code replaces UTF-16 units, so a character outside the basic plane gives two
        // underscores.
        let mut name = self.tool_prefix();
        for c in tool.name.chars() {
            match c {
                'A'..='Z' | 'a'..='z' | '0'..='9' | '_' | '-' => name.push(c),
                _ => name.extend(std::iter::repeat_n('_', c.len_utf16())),
            }
        }
        name
    }
}

/// `text` for the life of the process, held once however often a server gives it.
fn interned(text: String) -> &'static str {
    static HELD: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = held.get(text.as_str()) {
        return known;
    }
    let text: &'static str = text.leak();
    held.insert(text);
    text
}

// ToolSpec borrows static strings. The adapter never admits a held name twice. With its cap of
// 10,000 tools per server over a Session (both Ryuzi's bounds, not recorded), at most 10,000
// definitions leak per server for the life of the process, each from one answer of at most 16 MiB.
// A definition's server gives the same ones each time it starts, which are held once.
fn spec(server: &Server, tool: &Tool) -> ToolSpec {
    ToolSpec {
        name: interned(server.full_name(tool)),
        description: interned(tool.description.clone().unwrap_or_default()),
        schema: interned(tool.input_schema.to_string()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Definition {
    pub spec: ToolSpec,
    pub server: McpServer<'static>,
    /// One of the two sign-in tools supplied for a challenged server.
    pub is_auth_tool: bool,
    /// The number of the client whose server has it.
    pub client: u64,
}

impl Client {
    /// The definitions of its servers' tools: all, or those `added` names.
    pub(super) fn definitions(&self, added: Option<&[String]>) -> Vec<Definition> {
        let client = self.lock();
        client.map_or_else(Vec::new, |client| {
            definitions(self.number, client.servers(), added, &[])
        })
    }

    /// Whether the server of the tool `name` says that it only reads, by the last list taken up.
    fn only_reads(&self, name: &str) -> bool {
        self.settle();
        let client = self.lock();
        let servers = client.as_ref().map_or(&[][..], |client| client.servers());
        servers.iter().any(|server| {
            let mut reading = server.tools.iter().filter(|tool| tool.read_only);
            reading.any(|tool| server.full_name(tool) == name)
        })
    }

    /// What its connected servers say of their tools, for the Model, each with the server's name.
    pub(super) fn guidance(&self) -> Vec<(String, String)> {
        let client = self.lock();
        let servers = client.as_ref().map_or(&[][..], |client| client.servers());
        let connected = servers
            .iter()
            .filter(|server| server.display_name.is_some());
        let told = connected.filter_map(|server| Some((server.name.clone(), guidance(server)?)));
        told.collect()
    }
}

/// What `server` says of its tools, or why it did not start.
fn guidance(server: &Server) -> Option<String> {
    let text = server.instructions.as_deref()?;
    let started = server.display_name.is_some();
    (!text.trim().is_empty()).then(|| match started {
        false => format!("MCP server failed to start\n{text}"),
        true => format!(
            "MCP server {} provides this tool guidance\n{text}",
            server.name
        ),
    })
}

fn sign_in_tools() -> [Tool; 2] {
    [
        Tool {
            name: "authenticate".into(),
            title: None,
            description: Some("Begin signing in to this MCP server and obtain the authorization address.".into()),
            input_schema: json!({"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{},"additionalProperties":false}),
            read_only: false,
        },
        Tool {
            name: "complete_authentication".into(),
            title: None,
            description: Some("Finish the MCP server sign-in using the address returned by the browser after authorization.".into()),
            input_schema: json!({"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{
                "callback_url":{"description":"The full callback URL from the browser address bar after authorizing, e.g. http://localhost:<port>/callback?code=...&state=...","type":"string"}
            },"required":["callback_url"],"additionalProperties":false}),
            read_only: false,
        },
    ]
}

fn definitions(
    client: u64,
    servers: &[Server],
    added: Option<&[String]>,
    needs_auth: &[String],
) -> Vec<Definition> {
    // Even a server skipped at startup reserves its normalized name.
    let mut counts = BTreeMap::new();
    for server in servers {
        *counts.entry(server.normalized_name()).or_insert(0) += 1;
    }
    let mut definitions = Vec::new();
    for server in servers {
        let normalized = server.normalized_name();
        let unique = counts[&normalized] == 1;
        let auth = needs_auth.contains(&server.name).then(sign_in_tools);
        let tools = server
            .tools
            .iter()
            .map(|tool| (tool, false))
            .chain(auth.iter().flatten().map(|tool| (tool, true)));
        for (tool, is_auth_tool) in tools {
            if added.is_some_and(|names| !names.contains(&server.full_name(tool))) {
                continue;
            }
            let spec = spec(server, tool);
            // Borrow from the interned name using the known length, including any "__".
            let start = "mcp__".len();
            let owner = &spec.name[start..start + normalized.len()];
            let server = if unique {
                McpServer::Unique(owner)
            } else {
                McpServer::Ambiguous(owner)
            };
            definitions.push(Definition {
                spec,
                server,
                is_auth_tool,
                client,
            });
        }
    }
    definitions
}

/// What a call that may move to the background gave.
enum Called {
    /// The answer: the result, and what the Model gets of it when that is not its texts as they
    /// came.
    Answered(CallResult, Option<Fitted>),
    /// The call moved to the background: the result's text ([`super::mcp_task::moved`]).
    Moved(String),
}

/// What the Model gets of a result that does not go as it came.
enum Fitted {
    /// Its blocks one by one, as those of a picture or of a result that was cut.
    Apart(Vec<ResultBlock>),
    /// The text that names the file of a result over the token limit. The records hold it too.
    Named(String),
    /// The text with a preview of the file of a result that is too long. The records hold the
    /// blocks it stands for.
    Preview(String),
}

/// The bytes of base64 data as the reference's `atob` reads it: ASCII white space is dropped and
/// the padding is not needed, but a character outside the alphabet, or a `=` that is not at the
/// end, makes it no base64.
fn atob(data: &str) -> Option<Vec<u8>> {
    use base64::engine::{general_purpose::STANDARD_NO_PAD, Engine as _};
    let kept: String = data
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '\n' | '\x0c' | '\r'))
        .collect();
    let body = kept.trim_end_matches('=');
    if kept.len() - body.len() > 2 || body.len() % 4 == 1 {
        return None;
    }
    STANDARD_NO_PAD.decode(body).ok()
}

/// The blocks of a result as the stream-json records and the journal's tool use result hold
/// them: a text, a picture as `{"type":"image","source":...}`, then its note.
fn shown(blocks: &[ResultBlock]) -> Vec<Value> {
    blocks
        .iter()
        .map(|block| match block {
            ResultBlock::Text(text) => json!({"type":"text","text":text}),
            ResultBlock::Image(image) => json!({"type":"image","source":{
                "type":"base64","media_type":image.media_type,"data":image.data}}),
        })
        .collect()
}

pub fn text(blocks: &[Value]) -> Result<String, String> {
    Ok(texts(blocks)?.join("\n"))
}

fn texts(blocks: &[Value]) -> Result<Vec<&str>, String> {
    let mut parts = Vec::new();
    for block in blocks {
        let kind = block["type"].as_str().unwrap_or("missing");
        if kind != "text" {
            return Err(format!("Unsupported MCP content block type: {kind}"));
        }
        parts.push(block["text"].as_str().ok_or("Invalid MCP text block")?);
    }
    Ok(parts)
}

impl<E: Effects> Actions<E> {
    /// The recorded server operation is a whole text read in the workspace.
    /// Apply the usual read rules and don't extend this to additional directories.
    pub fn mcp_read(&mut self, path: &std::path::Path) -> Option<Value> {
        let root = self.cwd();
        if !path.is_absolute()
            || !path.starts_with(&root)
            || path
                .components()
                .any(|c| c == std::path::Component::ParentDir)
            || !self.can_read(path)
        {
            return None;
        }
        let resolved = self.real(path)?;
        if !resolved.starts_with(self.real(&root)?) || super::read::binary_error(path).is_some() {
            return None;
        }
        let cap = super::read::byte_limit(path, None, false)?;
        let (size, file) = self.effects.open_read(&resolved).ok()?;
        let content = String::from_utf8(super::read::load(file, size, cap).ok()?).ok()?;
        if content.contains('\0') {
            return None;
        }
        let lines = content.split('\n').count();
        Some(
            json!({"type":"text","file":{"filePath":path,"content":content,
            "numLines":lines,"startLine":1,"totalLines":lines}}),
        )
    }

    /// Converts each block of a tool server's result on its own, in the server's order: a text
    /// stays, and a picture is saved as it came, then sent fitted to the limits and followed by
    /// the text that names the saved file (chunk-bh762e2f.js `qa`, `$p`; ADR 0095). The
    /// blocks come back as the ones the Model gets; none when the result holds no picture. A
    /// block that is neither a text nor a picture refuses the result with its type, as it does
    /// without a picture, and data that is not base64 fails the whole result with the reason.
    fn mcp_image(
        &mut self,
        server: &str,
        blocks: &[Value],
    ) -> Result<Option<Vec<ResultBlock>>, String> {
        if !blocks.iter().any(|block| block["type"] == "image") {
            return Ok(None);
        }
        // A block that is neither a text nor a picture is refused, as it is without a picture,
        // with its own type in the message.
        if let Some(other) = blocks
            .iter()
            .find(|block| !matches!(block["type"].as_str(), Some("text" | "image")))
        {
            let kind = other["type"].as_str().unwrap_or("missing");
            return Err(format!("Unsupported MCP content block type: {kind}"));
        }
        // Every picture is read before any is saved, so a result that fails saves nothing.
        let mut pictures = Vec::new();
        for block in blocks.iter() {
            if block["type"] != "image" {
                continue;
            }
            let bytes = block["data"].as_str().and_then(atob).ok_or_else(|| {
                format!("MCP server {server:?} returned an image whose data is not valid base64")
            })?;
            pictures.push(bytes);
        }
        let folder = self
            .own_results()
            .into_iter()
            .next()
            .ok_or("No MCP image folder")?;
        let mut pictures = pictures.into_iter();
        let mut converted = Vec::new();
        for block in blocks.iter() {
            if block["type"] != "image" {
                let text = block["text"].as_str().ok_or("Invalid MCP text block")?;
                converted.push(ResultBlock::Text(text.to_owned()));
                continue;
            }
            let bytes = pictures.next().expect("a picture read for each block");
            // The bytes say the format: their own type and extension win over the declared one
            // (chunk-bh762e2f.js `$p`).
            let format = Format::of(&bytes);
            let extension = match (format, block["mimeType"].as_str()) {
                (Some(Format::Jpeg), _) | (None, Some("image/jpeg")) => "jpg",
                (Some(Format::Gif), _) | (None, Some("image/gif")) => "gif",
                (Some(Format::Webp), _) | (None, Some("image/webp")) => "webp",
                (Some(Format::Png), _) | (None, _) => "png",
            };
            let file = self
                .effects
                .save_mcp_picture(&folder, server, extension, &bytes)
                .map_err(|_| "Could not save MCP image")?;
            let source = file.display().to_string();
            // The picture saved is the one that came; the one sent is fitted to the limits, and
            // one that cannot be sent is told as text (chunk-2x0z8mdn.js `qI`). Bytes of none of
            // the four formats are no picture, whatever the codec makes of them.
            let fit = match format {
                Some(_) => (self.effects.pictures())(&bytes),
                None => undecoded(&bytes, false).map(|()| None),
            };
            match fit {
                Err(reason) => {
                    converted.push(ResultBlock::Text(format!(
                        "[Image could not be processed: {reason}]"
                    )));
                    converted.push(ResultBlock::Text(format!("[Image source: {source}]")));
                }
                Ok(fitted) => {
                    let (sent, note) = match fitted {
                        Some(fitted) => (fitted.image(), fitted.note(Some(&source))),
                        None => (
                            Image {
                                media_type: format
                                    .map_or("image/png", Format::media_type)
                                    .to_owned(),
                                data: STANDARD.encode(&bytes),
                            },
                            None,
                        ),
                    };
                    converted.push(ResultBlock::Image(sent));
                    converted.push(ResultBlock::Text(
                        note.unwrap_or_else(|| format!("[Image: source: {source}]")),
                    ));
                }
            }
        }
        Ok(Some(converted))
    }

    /// Fits a result that is no error to what the Model takes (chunk-bh762e2f.js `Lf`, then
    /// chunk-wfknskkg.js `Ie`). One over the token limit is saved in a file that its text then
    /// names, or cut when it holds a picture, the saving is off or no file could be written. One
    /// whose text is still too long is saved with a preview. `pictured` holds the blocks of a
    /// result that came with a picture, which can all be texts by now. `content` becomes the
    /// blocks the records hold, and what the Model gets comes back when it is not their texts.
    fn fit_mcp(
        &mut self,
        call: &ToolUse,
        (server, tool, stdio): (&str, &str, bool),
        content: &mut Vec<Value>,
        pictured: Option<Vec<ResultBlock>>,
        cancel: &Cancel,
    ) -> Result<Option<Fitted>, String> {
        let limits = self.result_limits;
        let slot = self.result_counter.lock();
        let counter = slot.unwrap_or_else(|p| p.into_inner()).clone();
        let mut apart = pictured.is_some();
        let mut blocks = match pictured {
            Some(blocks) => blocks,
            None => texts(content)?
                .into_iter()
                .map(|text| ResultBlock::Text(text.to_owned()))
                .collect(),
        };
        if let Some(counter) = &counter {
            // Esc ends the wait for a count as it ends a web tool's request; before and after it
            // the call is an ordinary tool's. Once the Turn stops, nothing more is asked and the
            // estimate decides, so that the result of the call that ran is kept.
            let count = |blocks: &[ResultBlock]| {
                if cancel.is_cancelled() || !cancel.start(Worker::Web) {
                    return None;
                }
                let tokens = counter.count(blocks, &cancel.interrupt);
                cancel.start(Worker::Tools);
                tokens
            };
            let over = |blocks: &[ResultBlock]| limits.exceeded(blocks, || count(blocks));
            if over(&blocks) {
                let saved = (limits.saves && pictures(&blocks) == 0)
                    .then(|| self.save_over_limit(server, tool, &blocks))
                    .flatten();
                if let Some(text) = saved {
                    return Ok(Some(Fitted::Named(text)));
                }
                // The Provider is asked again before a cut, as recorded
                // (mcp-result-forms-print.json, e-false).
                if over(&blocks) {
                    blocks = limits.cut(blocks);
                    apart = true;
                }
            }
        }
        if apart {
            *content = shown(&blocks);
        }
        if too_long(&blocks, counter.is_some(), stdio) {
            let json = serde_json::to_string_pretty(&content).unwrap();
            let folder = self.own_results().into_iter().next();
            let saved = folder.and_then(|folder| {
                let saved = self
                    .effects
                    .save_mcp_json(&folder, &call.id, json.as_bytes());
                saved.ok()
            });
            if let Some(path) = saved {
                let text = super::bash::persisted(&path, super::bash::utf16_len(&json), &json);
                return Ok(Some(Fitted::Preview(text)));
            }
        }
        Ok(apart.then_some(Fitted::Apart(blocks)))
    }

    /// Saves a result over the token limit, one text as it is and several as JSON: what the
    /// Model is told of the file, or none when it could not be written.
    fn save_over_limit(
        &mut self,
        server: &str,
        tool: &str,
        blocks: &[ResultBlock],
    ) -> Option<String> {
        let (text, several) = match blocks {
            [ResultBlock::Text(text)] => (text.clone(), false),
            blocks => (serde_json::to_string_pretty(&shown(blocks)).unwrap(), true),
        };
        let folder = self.own_results().into_iter().next()?;
        let saved = self.effects.save_mcp_text(&folder, server, tool, &text);
        Some(self.result_limits.told(&saved.ok()?, &text, several))
    }

    /// Sets how large a tool server's result may be ([`Limits::read`]).
    pub fn with_result_limits(mut self, limits: Limits) -> Self {
        self.result_limits = limits;
        self
    }

    /// Where the driver puts what counts a tool server's result, for each reply of a Turn.
    pub(in crate::application) fn result_counter(&self) -> Arc<Mutex<Option<ResultCounter>>> {
        self.result_counter.clone()
    }

    pub fn with_mcp(mut self, client: impl Mcp + 'static) -> Self {
        self.set_mcp(client);
        self
    }

    pub fn set_mcp(&mut self, client: impl Mcp + 'static) {
        self.set_boxed_mcp(Box::new(client));
    }

    /// As [`Actions::set_mcp`], with the started servers behind a port.
    pub(in crate::application) fn set_boxed_mcp(&mut self, client: Box<dyn Mcp>) {
        // ToolSpec borrows static strings. A launch has a single,
        // fixed inventory. Intern its definitions once, never per request.
        let shell = self.judged().entrypoint() == crate::domain::session::Entrypoint::Shell;
        let needs_auth = if shell { client.needs_auth() } else { &[] };
        let specs = definitions(SESSION, client.servers(), None, needs_auth);
        let instructions: Vec<String> = client.servers().iter().filter_map(guidance).collect();
        {
            let mut judged = self.judged();
            if !judged.mcp_connecting.is_empty() {
                let sign_in = specs
                    .iter()
                    .filter(|definition| definition.is_auth_tool)
                    .map(|definition| definition.spec.name);
                judged.mcp_added.extend(sign_in.clone());
                judged.mcp_unannounced.extend(sign_in);
            }
            judged.mcp_pending.clear();
            judged.mcp_tools = specs;
            judged.mcp_instructions = instructions.join("\n\n");
        }
        self.mcp = Clients::of_session(client);
        self.declare_servers();
    }

    /// Takes up the tools that list changes added since this conversation last did, and returns
    /// the announcement of those `model`, the Model of the running Turn, can find with
    /// ToolSearch.
    fn take_added_tools(&mut self, model: &str) -> Option<String> {
        let added = self.mcp.take_added().into_iter();
        let mut specs: Vec<Definition> = added
            .flat_map(|(client, names)| client.definitions(Some(&names)))
            .collect();
        let mut judged = self.judged();
        specs.retain(|new| {
            !judged
                .mcp_tools
                .iter()
                .any(|t| t.spec.name == new.spec.name)
        });
        if specs.is_empty() {
            return None;
        }
        judged.add_mcp_tools(specs, model)
    }

    /// Whether the server of the tool `name` says that it only reads. A tool without the hint
    /// counts as one that writes.
    pub(super) fn only_reads(&self, name: &str) -> bool {
        let number = {
            let judged = self.judged();
            let mut tools = judged.mcp_tools.iter();
            let tool = tools.find(|tool| tool.spec.name == name);
            tool.map(|tool| tool.client)
        };
        let client = number.and_then(|number| self.mcp.get(number));
        client.is_some_and(|client| client.only_reads(name))
    }

    /// What the Session's client gives by `read`, the default without one.
    fn of_session<T: Default>(&self, read: impl FnOnce(&mut Box<dyn Mcp>) -> T) -> T {
        let client = self.mcp.get(SESSION);
        let given = client.and_then(|client| client.lock().map(|mut client| read(&mut client)));
        given.unwrap_or_default()
    }

    /// The Session's tool servers.
    pub fn servers(&self) -> Vec<Server> {
        self.of_session(|client| client.servers().to_vec())
    }

    pub fn mcp_needs_auth(&self) -> Vec<String> {
        self.of_session(|client| client.needs_auth().to_vec())
    }

    /// Tries the connection again of the server that a call of the unknown tool `tool` means and
    /// whose sign-in failed: why the tool is not there yet.
    pub(super) fn retry_refused_server(&self, tool: &str, cancel: &Cancel) -> Option<String> {
        let retry = self.of_session(|client| {
            let server = client.refused_server(tool)?;
            client.retry_unavailable(&server)
        })?;
        retry(cancel)
    }

    /// How this call may run apart: after how long it moves to the background, and what a
    /// server's Task of it may do. Only a call of the main conversation moves
    /// (chunk-bh762e2f.js: `!te.agentId`); print mode asks a server for no Task, and the shell
    /// follows a sub-agent's as part of its call.
    fn mcp_plan(&self) -> (Option<Duration>, Tasks) {
        let judged = self.judged();
        let print = judged.entrypoint() == crate::domain::session::Entrypoint::Print;
        let child = matches!(judged.agents, super::agent::Scope::Child(_));
        drop(judged);
        if print {
            return (self.mcp_tasks.delay.filter(|_| !child), Tasks::Off);
        }
        let shell = self.mcp_tasks.shell;
        match child {
            true if shell.tasks != Tasks::Off => (None, Tasks::Inline),
            true => (None, Tasks::Off),
            false => (shell.delay, shell.tasks),
        }
    }

    fn call_mcp(
        &mut self,
        call: &ToolUse,
        cancel: &Cancel,
        (delay, tasks): (Option<Duration>, Tasks),
    ) -> Result<Called, String> {
        // The F11 sign-in exchange is a prerequisite for executing these definitions.
        if self
            .judged()
            .mcp_tools
            .iter()
            .any(|definition| definition.is_auth_tool && definition.spec.name == call.name)
        {
            return Err("MCP server sign-in is not yet available in Ryuzi".into());
        }
        let (number, child) = {
            let judged = self.judged();
            let mut tools = judged.mcp_tools.iter();
            let tool = tools.find(|definition| definition.spec.name == call.name);
            let child = matches!(judged.agents, super::agent::Scope::Child(_));
            (tool.expect("checked MCP inventory").client, child)
        };
        // The servers of the definition of a sub-agent that has ended since are gone.
        let ended = || format!("The MCP server of {} is not running any more", call.name);
        let client = self.mcp.get(number).ok_or_else(ended)?;
        let mut held = client.lock().ok_or_else(ended)?;
        // Resolve against the advertised names. A name can itself contain "__".
        let mut matches = held.servers().iter().flat_map(|server| {
            server.tools.iter().filter_map(move |tool| {
                (server.full_name(tool) == call.name).then_some((&server.name, &tool.name))
            })
        });
        let (server, tool) = matches.next().expect("available MCP tool");
        if matches.next().is_some() {
            return Err(format!("Ambiguous MCP tool: {}", call.name));
        }
        let (server, tool) = (server.clone(), tool.clone());
        let stdio = held.is_stdio(&server);
        let began = Instant::now();
        let own = Cancel::default();
        // Beside a call of another conversation it runs apart from the client, which both share.
        let apart = delay.is_some() || tasks != Tasks::Off || child || self.mcp.shares(number);
        let started = apart
            .then(|| held.start_call(&server, &tool, call, &own, tasks))
            .flatten();
        let mut reply = match started {
            Some(answer) => {
                drop(held);
                let moved = match super::mcp_task::wait(&answer, began, delay, cancel, &own) {
                    super::mcp_task::Waited::Answered(reply) => Err(reply?),
                    super::mcp_task::Waited::Moved(elapsed) => Ok((elapsed, None)),
                    super::mcp_task::Waited::Task(task) => Ok((began.elapsed(), Some(task))),
                };
                match moved {
                    Err(reply) => reply,
                    Ok((elapsed, task)) => {
                        let id = &call.id;
                        let text = self.move_mcp(server, tool, id, answer, own, elapsed, task);
                        return Ok(Called::Moved(text));
                    }
                }
            }
            None => {
                let reply = held.call_with_cancel(&server, &tool, call, cancel);
                drop(held);
                reply?
            }
        };
        // An error result is its text blocks alone: its pictures are not sent and not saved
        // (chunk-bh762e2f.js `sS`). A picture that cannot be read fails the result as a plain
        // error that names the server.
        let fitted = if reply.is_error {
            reply
                .content
                .retain(|block| block["type"].as_str().is_none_or(|kind| kind != "image"));
            if reply.content.is_empty() {
                // The reference's words when no text is left (chunk-bh762e2f.js `sS`).
                reply.content = vec![json!({"type":"text","text":"Unknown error"})];
            }
            None
        } else {
            match self.mcp_image(&server, &reply.content) {
                Ok(pictured) => {
                    let from = (server.as_str(), tool.as_str(), stdio);
                    self.fit_mcp(call, from, &mut reply.content, pictured, cancel)?
                }
                Err(message) if message.starts_with("MCP server ") => {
                    reply = CallResult {
                        content: vec![json!({"type":"text","text":message})],
                        is_error: true,
                        plain_error: true,
                        reconnected_server: reply.reconnected_server,
                    };
                    None
                }
                Err(message) => return Err(message),
            }
        };
        Ok(Called::Answered(reply, fitted))
    }

    pub(super) fn run_mcp(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        model: &str,
        announcements: &mut Vec<Message>,
        cancel: &Cancel,
    ) -> (ToolResult, Report) {
        let plan = self.mcp_plan();
        let reply = match self.call_mcp(call, cancel, plan) {
            // The move's result is the call's, a text block of its own
            // (fixtures/background/bg-mcp-task-print.json, userRecords[0]).
            Ok(Called::Moved(text)) => {
                let record = json!([{"type":"text","text":text}]);
                return (
                    ToolResult::ran(&call.id, text, None),
                    Report::Mcp {
                        grant,
                        record: Some(record),
                        blocks: true,
                    },
                );
            }
            Ok(Called::Answered(reply, fitted)) => Ok((reply, fitted)),
            Err(error) => Err(error),
        };
        // The person stopped the shell's Turn, or print mode's was interrupted
        // (fixtures/print/interrupt-during-mcp-call.json).
        if (cancel.stopped() || cancel.is_cancelled()) && reply.is_err() {
            return (
                ToolResult::not_run(&call.id, super::REJECTED),
                Report::Rejected,
            );
        }
        // A list change taken up during the call is announced after its result
        // (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1]).
        if let Some(announcement) = self.take_added_tools(model) {
            announcements.push(Message::System(announcement));
        }
        let mut sent = Vec::new();
        // The text the Model gets, what the records hold, and whether those are the blocks the
        // Model gets.
        let reply = reply.and_then(|(reply, fitted)| {
            let content = json!(reply.content);
            let (text, record, blocks) = match fitted {
                None => (text(&reply.content)?, content, true),
                Some(Fitted::Apart(blocks)) => {
                    // The text blocks joined: a result of one picture and its caption has always
                    // said `caption\nsource` here.
                    let text = blocks
                        .iter()
                        .filter_map(|block| match block {
                            ResultBlock::Text(text) => Some(text.as_str()),
                            ResultBlock::Image(_) => None,
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    sent = blocks;
                    (text, content, true)
                }
                Some(Fitted::Named(text)) => (text.clone(), json!(text), false),
                Some(Fitted::Preview(text)) => (text, content, false),
            };
            Ok((text, record, blocks, reply))
        });
        // The stdio fault recording uses an explicit rule. Bypass mode keeps
        // its existing pipe diagnostic.
        let closed = matches!(grant, Grant::Rule(_))
            && matches!(&reply, Err(message) if message == "MCP server closed its output");
        let plain_error = closed || reply.as_ref().is_ok_and(|(.., reply)| reply.plain_error);
        let failed = |text: &str| json!(format!("Error: {text}"));
        let (text, error, record, blocks) = match reply {
            Ok((mut text, mut record, mut blocks, reply)) => {
                if reply.is_error {
                    // A failed call's text keeps its first and last characters, as a command's.
                    // The records hold it as it is here, without the note that may follow.
                    text = super::bash::cut_middle(text);
                    (record, blocks) = (failed(&text), false);
                }
                // The tool's own error, from either transport, may come from a call made without
                // its schema (mcp-result-forms-print.json, c-error and d-error).
                if reply.is_error && !plain_error {
                    let judged = self.judged();
                    if judged.searching(model)
                        && !judged.discovery.loaded.contains(call.name.as_str())
                    {
                        if let Some(tool) = judged.enabled_mcp(model).find(|t| t.name == call.name)
                        {
                            text.push_str(&format!(
                                "\n\nThe schema for {} was not loaded in the prompt. Its input schema is {}. \
                                 Use ToolSearch with query \"select:{}\" to load it before retrying.",
                                tool.name, tool.schema, tool.name
                            ));
                        }
                    }
                }
                if let Some(server) = reply.reconnected_server {
                    announcements.push(Message::System(format!(
                        "The following MCP servers are still connecting — their tools (typically named \
                         mcp__<server>__*) are not yet available but will appear shortly:\n{server}\n\n\
                         If the user's request might be served by one of these servers (even if they \
                         didn't name it explicitly), call ToolSearch with a relevant keyword — ToolSearch \
                         will wait for connecting servers and search their tools once available. Do not \
                         report a capability as unavailable without first searching."
                    )));
                }
                (text, reply.is_error.then_some(true), Some(record), blocks)
            }
            Err(_) if closed => {
                let text = "Connection closed";
                (text.into(), Some(true), Some(failed(text)), false)
            }
            Err(message) => (
                format!("<tool_use_error>{message}</tool_use_error>"),
                Some(true),
                None,
                false,
            ),
        };
        // The first picture sent stays in `image`, with the joined text in `content`, as a
        // result of one picture has always had them; `blocks` says every block's place.
        let image = sent.iter().find_map(|block| match block {
            ResultBlock::Image(image) => Some(image.clone()),
            ResultBlock::Text(_) => None,
        });
        (
            ToolResult {
                image,
                blocks: sent,
                ..ToolResult::ran(&call.id, text, error)
            },
            Report::Mcp {
                grant,
                record,
                blocks,
            },
        )
    }
}
