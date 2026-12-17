//! MCP servers selected for a launch. The tool loop sees their inventory,
//! sign-in requirements and calls, never the underlying transport.
use super::{Actions, Cancel, Effects, Grant, Message, Report, ToolResult, ToolSpec, ToolUse};
use crate::domain::permission::McpServer;
use serde_json::Value;
use std::collections::BTreeMap;

pub trait Mcp: Send {
    fn servers(&self) -> &[Server];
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
    /// The full names of the tools that a server's list change added to [`Mcp::servers`] since
    /// the last time this was asked.
    fn take_added(&mut self) -> Vec<String> {
        Vec::new()
    }
}

pub struct Server {
    pub name: String,
    pub source: &'static str,
    /// The connected peer's name, absent on a failed connection.
    pub display_name: Option<String>,
    pub instructions: Option<String>,
    pub tools: Vec<Tool>,
}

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
}

fn definitions(servers: &[Server], added: Option<&[String]>) -> Vec<Definition> {
    // Even a server skipped at startup reserves its normalized name.
    let mut counts = BTreeMap::new();
    for server in servers {
        *counts.entry(server.normalized_name()).or_insert(0) += 1;
    }
    let mut definitions = Vec::new();
    for server in servers {
        let normalized = server.normalized_name();
        let unique = counts[&normalized] == 1;
        for tool in &server.tools {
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
            definitions.push(Definition { spec, server });
        }
    }
    definitions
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
    pub fn with_mcp(mut self, client: impl Mcp + 'static) -> Self {
        self.set_mcp(client);
        self
    }

    pub fn set_mcp(&mut self, client: impl Mcp + 'static) {
        // ToolSpec borrows static strings. A launch has a single,
        // fixed inventory. Intern its definitions once, never per request.
        let specs = definitions(client.servers(), None);
        let mut instructions = Vec::new();
        for server in client.servers() {
            if let Some(text) = server
                .instructions
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                instructions.push(format!(
                    "MCP server {} provides this tool guidance\n{text}",
                    server.name
                ));
            }
        }
        {
            let mut judged = self.judged();
            judged.mcp_tools = specs;
            judged.mcp_instructions = instructions.join("\n\n");
        }
        self.mcp = Some(Box::new(client));
    }

    /// Interns the tools a list change added, and returns the announcement of those `model`, the
    /// Model of the running Turn, can find with ToolSearch.
    fn add_mcp_tools(&mut self, added: &[String], model: &str) -> Option<String> {
        let specs = definitions(self.servers(), Some(added));
        self.judged().add_mcp_tools(specs, model)
    }

    pub fn servers(&self) -> &[Server] {
        self.mcp.as_ref().map_or(&[], |mcp| mcp.servers())
    }

    pub fn mcp_needs_auth(&self) -> &[String] {
        self.mcp.as_ref().map_or(&[], |mcp| mcp.needs_auth())
    }

    fn call_mcp(&mut self, call: &ToolUse) -> Result<CallResult, String> {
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
        client.call(&server, &tool, call)
    }

    pub(super) fn run_mcp(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        model: &str,
        announcements: &mut Vec<Message>,
    ) -> (ToolResult, Report) {
        let reply = self.call_mcp(call);
        // A list change taken up during the call is announced after its result
        // (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1]).
        let added = self.mcp.as_mut().map(|mcp| mcp.take_added());
        if let Some(announcement) = added
            .filter(|added| !added.is_empty())
            .and_then(|added| self.add_mcp_tools(&added, model))
        {
            announcements.push(Message::System(announcement));
        }
        let reply = reply.and_then(|reply| Ok((text(&reply.content)?, reply)));
        let plain_error = reply.as_ref().is_ok_and(|(_, reply)| reply.plain_error);
        let (text, error, blocks) = match reply {
            Ok((text, reply)) => {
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
            Err(message) => (
                format!("<tool_use_error>{message}</tool_use_error>"),
                Some(true),
                None,
            ),
        };
        (
            ToolResult::ran(&call.id, text, error),
            Report::Mcp {
                grant,
                blocks,
                plain_error,
            },
        )
    }
}
