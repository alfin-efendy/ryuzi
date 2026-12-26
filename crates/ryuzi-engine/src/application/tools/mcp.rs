//! MCP servers selected for a launch. The tool loop sees their inventory,
//! sign-in requirements and calls, never the underlying transport.
use super::{Actions, Cancel, Effects, Grant, Message, Report, ToolResult, ToolSpec, ToolUse};
use crate::domain::action::Image;
use crate::domain::permission::McpServer;
#[cfg(not(any(test, feature = "testing")))]
use base64::{engine::general_purpose::STANDARD, Engine};
#[cfg(any(test, feature = "testing"))]
pub use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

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
    /// Retry the connection for an unlisted tool, without executing it.
    fn retry_unavailable(&mut self, _server: &str, _cancel: &Cancel) -> Option<String> {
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
    /// `cancel` alone, and `tasks` saying what a Task the server makes of it may do. None when
    /// this server's calls cannot run apart; the caller then makes the call as usual.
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

// ToolSpec borrows static strings. A server's tool is interned once, when it is first offered,
// and never again: the adapter never admits a held name twice. With its cap of 10,000 tools per
// server over a Session (both Ryuzi's bounds, not recorded), at most 10,000 definitions leak per
// server for the life of the process, each from one answer of at most 16 MiB.
fn spec(server: &Server, tool: &Tool) -> ToolSpec {
    ToolSpec {
        name: server.full_name(tool).leak(),
        description: tool.description.clone().unwrap_or_default().leak(),
        schema: tool.input_schema.to_string().leak(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Definition {
    pub spec: ToolSpec,
    pub server: McpServer<'static>,
    /// One of the two sign-in tools supplied for a challenged server.
    pub is_auth_tool: bool,
}

fn sign_in_tools() -> [Tool; 2] {
    [
        Tool {
            name: "authenticate".into(),
            title: None,
            description: Some("Begin signing in to this MCP server and obtain the authorization address.".into()),
            input_schema: json!({"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{},"additionalProperties":false}),
        },
        Tool {
            name: "complete_authentication".into(),
            title: None,
            description: Some("Finish the MCP server sign-in using the address returned by the browser after authorization.".into()),
            input_schema: json!({"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{
                "callback_url":{"description":"The full callback URL from the browser address bar after authorizing, e.g. http://localhost:<port>/callback?code=...&state=...","type":"string"}
            },"required":["callback_url"],"additionalProperties":false}),
        },
    ]
}

fn definitions(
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
            });
        }
    }
    definitions
}

/// What a call that may move to the background gave.
enum Called {
    /// The answer: the result, whether the server is a stdio one, and the image it saved.
    Answered(CallResult, bool, Option<Image>),
    /// The call moved to the background: the result's text ([`super::mcp_task::moved`]).
    Moved(String),
}

pub fn text(blocks: &[Value]) -> Result<String, String> {
    let mut parts = Vec::new();
    for block in blocks {
        let kind = block["type"].as_str().unwrap_or("missing");
        if kind != "text" {
            return Err(format!("Unsupported MCP content block type: {kind}"));
        }
        parts.push(block["text"].as_str().ok_or("Invalid MCP text block")?);
    }
    Ok(parts.join("\n"))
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

    fn mcp_image(
        &mut self,
        server: &str,
        blocks: &mut Vec<Value>,
    ) -> Result<Option<Image>, String> {
        let [caption, image] = blocks.as_mut_slice() else {
            return Ok(None);
        };
        if caption["type"] != "text"
            || !caption["text"].is_string()
            || image["type"] != "image"
            || image["mimeType"] != "image/png"
        {
            return Ok(None);
        }
        let data = image["data"].as_str().ok_or("Missing MCP image data")?;
        let bytes = STANDARD
            .decode(data)
            .map_err(|_| "Invalid MCP image data")?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("Invalid MCP image data".into());
        }
        let folder = self
            .own_results()
            .into_iter()
            .next()
            .ok_or("No MCP image folder")?;
        let file = self
            .effects
            .save_mcp_png(&folder, server, &bytes)
            .map_err(|_| "Could not save MCP image")?;
        let source = file.display().to_string();
        // The picture saved is the one that came; the one sent is fitted to the limits, and one
        // that cannot be sent is told as text (chunk-bh762e2f.js `$p`; chunk-2x0z8mdn.js `qI`;
        // ADR 0095).
        let (saved, note) = match (self.effects.pictures())(&bytes) {
            Err(reason) => {
                *image = json!({"type":"text","text":format!("[Image could not be processed: {reason}]")});
                blocks.push(json!({"type":"text","text":format!("[Image source: {source}]")}));
                return Ok(None);
            }
            Ok(Some(fitted)) => (fitted.image(), fitted.note(Some(&source))),
            Ok(None) => (
                Image {
                    media_type: "image/png".into(),
                    data: data.to_owned(),
                },
                None,
            ),
        };
        let note = note.unwrap_or_else(|| format!("[Image: source: {source}]"));
        *image = json!({"type":"image","source":{"type":"base64","media_type":saved.media_type,"data":saved.data}});
        blocks.push(json!({"type":"text","text":note}));
        Ok(Some(saved))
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
        let specs = definitions(client.servers(), None, needs_auth);
        let mut instructions = Vec::new();
        for server in client.servers() {
            if let Some(text) = server
                .instructions
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                if server.display_name.is_none() {
                    instructions.push(format!("MCP server failed to start\n{text}"));
                } else {
                    instructions.push(format!(
                        "MCP server {} provides this tool guidance\n{text}",
                        server.name
                    ));
                }
            }
        }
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
        self.mcp = Some(client);
    }

    /// Interns the tools a list change added, and returns the announcement of those `model`, the
    /// Model of the running Turn, can find with ToolSearch.
    fn add_mcp_tools(&mut self, added: &[String], model: &str) -> Option<String> {
        let specs = definitions(self.servers(), Some(added), &[]);
        self.judged().add_mcp_tools(specs, model)
    }

    pub fn servers(&self) -> &[Server] {
        self.mcp.as_ref().map_or(&[], |mcp| mcp.servers())
    }

    pub fn mcp_needs_auth(&self) -> &[String] {
        self.mcp.as_ref().map_or(&[], |mcp| mcp.needs_auth())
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
        let client = self.mcp.as_mut().expect("checked MCP inventory");
        // Resolve against the advertised names. A name can itself contain "__".
        let mut matches = client.servers().iter().flat_map(|server| {
            server.tools.iter().filter_map(move |tool| {
                (server.full_name(tool) == call.name).then_some((&server.name, &tool.name))
            })
        });
        let (server, tool) = matches.next().expect("available MCP tool");
        if matches.next().is_some() {
            return Err(format!("Ambiguous MCP tool: {}", call.name));
        }
        let (server, tool) = (server.clone(), tool.clone());
        let stdio = client.is_stdio(&server);
        let began = Instant::now();
        let own = Cancel::default();
        let started = (delay.is_some() || tasks != Tasks::Off)
            .then(|| client.start_call(&server, &tool, call, &own, tasks))
            .flatten();
        let mut reply = match started {
            Some(answer) => {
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
            None => client.call_with_cancel(&server, &tool, call, cancel)?,
        };
        let image = if stdio && !reply.is_error {
            self.mcp_image(&server, &mut reply.content)?
        } else {
            None
        };
        Ok(Called::Answered(reply, stdio, image))
    }

    pub(super) fn run_mcp(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        model: &str,
        announcements: &mut Vec<Message>,
        count_results: &mut Vec<String>,
        cancel: &Cancel,
    ) -> (ToolResult, Report) {
        let plan = self.mcp_plan();
        let reply = match self.call_mcp(call, cancel, plan) {
            // The move's result is the call's, a text block of its own
            // (fixtures/background/bg-mcp-task-print.json, userRecords[0]).
            Ok(Called::Moved(text)) => {
                let blocks = vec![json!({"type":"text","text":text})];
                return (
                    ToolResult::ran(&call.id, text, None),
                    Report::Mcp {
                        grant,
                        blocks: Some(blocks),
                        plain_error: false,
                    },
                );
            }
            Ok(Called::Answered(reply, stdio, image)) => Ok((reply, stdio, image)),
            Err(error) => Err(error),
        };
        if cancel.stopped() && reply.is_err() {
            return (
                ToolResult::not_run(&call.id, super::REJECTED),
                Report::Rejected,
            );
        }
        // A list change taken up during the call is announced after its result
        // (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1]).
        let added = self.mcp.as_mut().map(|mcp| mcp.take_added());
        if let Some(announcement) = added
            .filter(|added| !added.is_empty())
            .and_then(|added| self.add_mcp_tools(&added, model))
        {
            announcements.push(Message::System(announcement));
        }
        let mut image = None;
        let reply = reply.and_then(|(reply, stdio, saved)| {
            let text = if saved.is_some() {
                format!(
                    "{}\n{}",
                    reply.content[0]["text"].as_str().unwrap(),
                    reply.content[2]["text"].as_str().unwrap()
                )
            } else {
                text(&reply.content)?
            };
            image = saved;
            Ok((text, reply, stdio))
        });
        // The stdio fault recording uses an explicit rule. Bypass mode keeps
        // its existing pipe diagnostic.
        let closed = matches!(grant, Grant::Rule(_))
            && matches!(&reply, Err(message) if message == "MCP server closed its output");
        let plain_error = closed || reply.as_ref().is_ok_and(|(_, reply, _)| reply.plain_error);
        let (text, error, blocks) = match reply {
            Ok((mut text, mut reply, stdio)) => {
                // The recording establishes persistence at 200,000 characters, not
                // the lower bound. Keep smaller results inline.
                if stdio
                    && !reply.is_error
                    && reply.content.len() == 1
                    && text.chars().count() >= 200_000
                {
                    let json = serde_json::to_string_pretty(&reply.content).unwrap();
                    let saved = self.own_results().first().and_then(|folder| {
                        self.effects
                            .save_mcp_json(folder, &call.id, json.as_bytes())
                            .ok()
                    });
                    if let Some(path) = saved {
                        count_results.push(text);
                        text = super::bash::persisted(&path, super::bash::utf16_len(&json), &json);
                        reply.content = vec![json!({"type":"text","text":text})];
                    }
                }
                if reply.is_error && stdio && !plain_error {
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
                (
                    text,
                    reply.is_error.then_some(true),
                    (!plain_error).then_some(reply.content),
                )
            }
            Err(_) if closed => ("Connection closed".into(), Some(true), None),
            Err(message) => (
                format!("<tool_use_error>{message}</tool_use_error>"),
                Some(true),
                None,
            ),
        };
        (
            ToolResult {
                image,
                ..ToolResult::ran(&call.id, text, error)
            },
            Report::Mcp {
                grant,
                blocks,
                plain_error,
            },
        )
    }
}
