//! The peer's answers, independent of stdin, stdout and the log.
//!
//! [`Peer::handle`] takes one received line and returns what to do: lines to
//! write and, for the `exit` fault, the status to exit with.

use std::path::PathBuf;

use serde_json::{json, Value};

/// A tool the peer offers in `tools/list`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// `echo {text}` answers `echo: <text>`.
    Echo,
    /// `approve {tool_name, input, tool_use_id}` answers a permission
    /// decision as one text block, the shape a permission prompt tool returns.
    Approve,
}

impl Tool {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "echo" => Ok(Self::Echo),
            "approve" => Ok(Self::Approve),
            _ => Err(format!("unknown tool '{name}' (expected echo or approve)")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Echo => "echo",
            Self::Approve => "approve",
        }
    }

    fn definition(self) -> Value {
        match self {
            Self::Echo => json!({
                "name": "echo",
                "description": "Echo the given text.",
                "inputSchema": {
                    "type": "object",
                    "properties": {"text": {"type": "string", "description": "Text to echo"}},
                    "required": ["text"]
                }
            }),
            Self::Approve => json!({
                "name": "approve",
                "description": "Answer a permission request.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "tool_name": {"type": "string"},
                        "input": {"type": "object"},
                        "tool_use_id": {"type": "string"}
                    },
                    "required": ["tool_name", "input"]
                }
            }),
        }
    }
}

/// What the `approve` tool answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// `{"behavior":"allow","updatedInput":<the input it was given>}`.
    Allow,
    /// `{"behavior":"deny","message":"Denied by mcp-peer."}`.
    Deny,
    /// A text block that is not JSON.
    Invalid,
}

impl Decision {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "allow" => Ok(Self::Allow),
            "deny" => Ok(Self::Deny),
            "invalid" => Ok(Self::Invalid),
            _ => Err(format!(
                "unknown decision '{value}' (expected allow, deny or invalid)"
            )),
        }
    }
}

/// How one `tools/call` is answered instead of the normal result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A line that is not JSON, then the normal result.
    Malformed,
    /// A line that is not JSON, and no result.
    MalformedOnly,
    /// A JSON-RPC error response (-32603).
    Error,
    /// A result with `isError: true`.
    ToolError,
    /// Exit with status 3 without answering.
    Exit,
    /// No answer; keep reading.
    Hang,
    /// The normal result, this many milliseconds late.
    Slow(u64),
    /// Stdio only: the normal result, right after the next call's answer.
    After,
    /// The normal result at once, whatever `hold` says.
    Free,
    /// HTTP only: this status instead of an answer.
    Status(u16),
    /// HTTP only: 404 for an expired session, which is forgotten.
    Expire,
    /// HTTP only: close the connection without an answer.
    Drop,
}

impl Fault {
    pub fn parse(value: &str) -> Result<Self, String> {
        if let Some(ms) = value.strip_prefix("slow:") {
            return ms
                .parse()
                .map(Self::Slow)
                .map_err(|_| format!("slow:MS needs milliseconds, got '{ms}'"));
        }
        if let Some(code) = value.strip_prefix("status:") {
            return code
                .parse()
                .ok()
                .filter(|code| (100..=599).contains(code))
                .map(Self::Status)
                .ok_or_else(|| format!("status:CODE needs an HTTP status, got '{code}'"));
        }
        match value {
            "malformed" => Ok(Self::Malformed),
            "malformed-only" => Ok(Self::MalformedOnly),
            "error" => Ok(Self::Error),
            "tool-error" => Ok(Self::ToolError),
            "exit" => Ok(Self::Exit),
            "hang" => Ok(Self::Hang),
            "after" => Ok(Self::After),
            "free" => Ok(Self::Free),
            "expire" => Ok(Self::Expire),
            "drop" => Ok(Self::Drop),
            _ => Err(format!(
                "unknown fault '{value}' (expected malformed, malformed-only, error, tool-error, exit, hang, slow:MS, after, free, status:CODE, expire or drop)"
            )),
        }
    }

    /// Whether the fault needs an HTTP transport.
    pub fn http_only(self) -> bool {
        matches!(self, Self::Status(_) | Self::Expire | Self::Drop)
    }
}

/// The exit status of the `exit` fault.
pub const FAULT_EXIT_STATUS: i32 = 3;

#[derive(Clone, Debug)]
pub struct Options {
    pub name: String,
    pub server_version: String,
    /// The protocolVersion to answer; `None` echoes the client's.
    pub protocol_version: Option<String>,
    pub tools: Vec<Tool>,
    pub stall_list: bool,
    pub list_names: Option<String>,
    pub delay_list: bool,
    pub echo_title: Option<String>,
    /// What the server says of its tools when it is initialized.
    pub instructions: Option<String>,
    pub echo_description: Option<String>,
    /// Says of every listed tool that it only reads: `annotations.readOnlyHint`.
    pub read_only: bool,
    pub decision: Decision,
    /// (call number counted from 1, fault) pairs.
    pub faults: Vec<(u64, Fault)>,
    /// Answer no `tools/call` before this file exists.
    pub hold: Option<PathBuf>,
    /// `capabilities.tools.listChanged` in the `initialize` result.
    pub list_changed: bool,
    /// Offer MCP Tasks: `capabilities.tasks` for `tools/call` in the `initialize` result, and
    /// `execution.taskSupport` `optional` on every listed tool. The peer never creates a Task.
    pub declare_tasks: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            name: "mcp-peer".to_owned(),
            server_version: env!("CARGO_PKG_VERSION").to_owned(),
            protocol_version: None,
            tools: vec![Tool::Echo],
            stall_list: false,
            list_names: None,
            delay_list: false,
            echo_title: None,
            instructions: None,
            echo_description: None,
            read_only: false,
            decision: Decision::Allow,
            faults: Vec::new(),
            hold: None,
            list_changed: false,
            declare_tasks: false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Action {
    /// Write this line, then LF, to stdout (over HTTP: answer with it).
    Send(String),
    /// Exit with this status without writing anything else.
    Exit(i32),
    /// Wait this many milliseconds before the next action.
    Delay(u64),
    /// Wait until this file exists before the next action.
    Hold(PathBuf),
    /// HTTP only: answer the request with this status and no JSON-RPC answer.
    Status(u16),
    /// HTTP only: forget the request's session and answer 404.
    Expire,
    /// HTTP only: close the connection without an answer.
    Drop,
}

/// How a received line was read.
#[derive(Debug, PartialEq)]
pub enum Received {
    Message(Value),
    /// The line is not JSON; the parser's message.
    Unparsed(String),
}

pub struct Peer {
    options: Options,
    calls: u64,
    /// The answer that the `after` fault keeps for the next call.
    late: Option<Action>,
}

impl Peer {
    pub fn new(options: Options) -> Self {
        Self {
            options,
            calls: 0,
            late: None,
        }
    }

    /// The `tools/call` requests handled so far.
    pub fn calls(&self) -> u64 {
        self.calls
    }

    /// Replaces the tools that `tools/list` offers from now on.
    pub fn set_tools(&mut self, tools: Vec<Tool>) {
        self.options.tools = tools;
    }

    /// Handles one received line (without its line ending).
    pub fn handle(&mut self, line: &str) -> (Received, Vec<Action>) {
        let value: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(error) => return (Received::Unparsed(error.to_string()), Vec::new()),
        };
        let actions = self.answer(&value);
        (Received::Message(value), actions)
    }

    fn answer(&mut self, value: &Value) -> Vec<Action> {
        let Some(message) = value.as_object() else {
            return vec![send(error_response(
                &Value::Null,
                -32600,
                "Invalid Request",
            ))];
        };
        let (Some(method), Some(id)) = (
            message.get("method").and_then(Value::as_str),
            message.get("id"),
        ) else {
            // A notification, or a response to a request the peer never sends.
            return Vec::new();
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        match method {
            "initialize" => vec![send(result(id, self.initialize(&params)))],
            "ping" => vec![send(result(id, json!({})))],
            "tools/list" if self.options.stall_list => vec![Action::Delay(60_000)],
            "tools/list" => {
                let mut tools: Vec<Value> =
                    self.options.tools.iter().map(|t| t.definition()).collect();
                if let Some(names) = &self.options.list_names {
                    tools = names
                        .split(',')
                        .map(|name| {
                            let mut tool = Tool::Echo.definition();
                            tool["name"] = json!(name);
                            tool
                        })
                        .collect();
                }
                if self.options.declare_tasks {
                    for tool in &mut tools {
                        tool["execution"] = json!({"taskSupport": "optional"});
                    }
                }
                if self.options.read_only {
                    for tool in &mut tools {
                        tool["annotations"] = json!({"readOnlyHint": true});
                    }
                }
                for tool in tools.iter_mut().filter(|tool| tool["name"] == "echo") {
                    if let Some(title) = &self.options.echo_title {
                        tool["title"] = json!(title);
                    }
                    if let Some(description) = &self.options.echo_description {
                        tool["description"] = json!(description);
                    }
                }
                let reply = send(result(id, json!({ "tools": tools })));
                if self.options.delay_list {
                    vec![Action::Delay(3000), reply]
                } else {
                    vec![reply]
                }
            }
            "tools/call" => self.call(id, &params),
            _ => vec![send(error_response(
                id,
                -32601,
                &format!("Method not found: {method}"),
            ))],
        }
    }

    fn initialize(&self, params: &Value) -> Value {
        let version = self
            .options
            .protocol_version
            .clone()
            .or_else(|| params["protocolVersion"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "2025-06-18".to_owned());
        let mut capabilities = json!({"tools": {"listChanged": self.options.list_changed}});
        if self.options.declare_tasks {
            capabilities["tasks"] =
                json!({"list": {}, "cancel": {}, "requests": {"tools": {"call": {}}}});
        }
        let mut answer = json!({
            "protocolVersion": version,
            "capabilities": capabilities,
            "serverInfo": {"name": self.options.name, "version": self.options.server_version}
        });
        if let Some(instructions) = &self.options.instructions {
            answer["instructions"] = json!(instructions);
        }
        answer
    }

    fn call(&mut self, id: &Value, params: &Value) -> Vec<Action> {
        let late = self.late.take();
        let mut actions = self.call_answer(id, params);
        actions.extend(late);
        if let Some(file) = &self.options.hold {
            if self.fault() != Some(Fault::Free) {
                actions.insert(0, Action::Hold(file.clone()));
            }
        }
        actions
    }

    /// The fault of the last call.
    fn fault(&self) -> Option<Fault> {
        let mut faults = self.options.faults.iter();
        faults.find(|(n, _)| *n == self.calls).map(|(_, f)| *f)
    }

    fn call_answer(&mut self, id: &Value, params: &Value) -> Vec<Action> {
        self.calls += 1;
        let fault = self.fault();
        let normal = || match self.tool_result(params) {
            Ok(value) => result(id, value),
            Err(message) => error_response(id, -32602, &message),
        };
        match fault {
            None | Some(Fault::Free) => vec![send(normal())],
            Some(Fault::Malformed) => vec![Action::Send(malformed(id)), send(normal())],
            Some(Fault::MalformedOnly) => vec![Action::Send(malformed(id))],
            Some(Fault::Error) => vec![send(error_response(id, -32603, "mcp-peer fault"))],
            Some(Fault::ToolError) => vec![send(result(
                id,
                json!({"content": [{"type": "text", "text": "mcp-peer tool error"}], "isError": true}),
            ))],
            Some(Fault::Exit) => vec![Action::Exit(FAULT_EXIT_STATUS)],
            Some(Fault::Hang) => Vec::new(),
            Some(Fault::Slow(ms)) => vec![Action::Delay(ms), send(normal())],
            Some(Fault::After) => {
                self.late = Some(send(normal()));
                Vec::new()
            }
            Some(Fault::Status(code)) => vec![Action::Status(code)],
            Some(Fault::Expire) => vec![Action::Expire],
            Some(Fault::Drop) => vec![Action::Drop],
        }
    }

    fn tool_result(&self, params: &Value) -> Result<Value, String> {
        let name = params["name"].as_str().unwrap_or_default();
        let tool = match &self.options.list_names {
            Some(names) => names.split(',').any(|n| n == name).then_some(Tool::Echo),
            None => self
                .options
                .tools
                .iter()
                .copied()
                .find(|t| t.name() == name),
        }
        .ok_or_else(|| format!("Unknown tool: {name}"))?;
        let arguments = &params["arguments"];
        let text = match tool {
            Tool::Echo => format!("echo: {}", arguments["text"].as_str().unwrap_or_default()),
            Tool::Approve => match self.options.decision {
                Decision::Allow => {
                    let input = match &arguments["input"] {
                        Value::Null => json!({}),
                        input => input.clone(),
                    };
                    json!({"behavior": "allow", "updatedInput": input}).to_string()
                }
                Decision::Deny => {
                    json!({"behavior": "deny", "message": "Denied by mcp-peer."}).to_string()
                }
                Decision::Invalid => "not a permission result".to_owned(),
            },
        };
        Ok(json!({"content": [{"type": "text", "text": text}]}))
    }
}

fn send(message: Value) -> Action {
    Action::Send(message.to_string())
}

fn result(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error_response(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// A truncated response for this request: valid JSON up to the cut, then LF.
fn malformed(id: &Value) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"content":["#)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(options: Options) -> Peer {
        Peer::new(options)
    }

    fn sent(actions: &[Action]) -> Vec<Value> {
        actions
            .iter()
            .map(|a| match a {
                Action::Send(line) => serde_json::from_str(line).expect("a JSON line"),
                other => panic!("unexpected action {other:?}"),
            })
            .collect()
    }

    fn call_line(id: u64, name: &str, arguments: Value) -> String {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
               "params": {"name": name, "arguments": arguments}})
        .to_string()
    }

    #[test]
    fn initialize_echoes_the_client_version_unless_one_is_set() {
        let line = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"c","version":"1"}}}"#;
        let (received, actions) = peer(Options::default()).handle(line);
        assert!(matches!(received, Received::Message(_)));
        let reply = &sent(&actions)[0];
        assert_eq!(reply["id"], 0);
        assert_eq!(reply["result"]["protocolVersion"], "2025-11-25");
        assert_eq!(
            reply["result"]["capabilities"],
            json!({"tools": {"listChanged": false}})
        );
        assert_eq!(reply["result"]["serverInfo"]["name"], "mcp-peer");
        let set = Options {
            protocol_version: Some("2024-11-05".to_owned()),
            ..Options::default()
        };
        let reply = &sent(&peer(set).handle(line).1)[0];
        assert_eq!(reply["result"]["protocolVersion"], "2024-11-05");
        let declared = Options {
            list_changed: true,
            ..Options::default()
        };
        let reply = &sent(&peer(declared).handle(line).1)[0];
        assert_eq!(
            reply["result"]["capabilities"],
            json!({"tools": {"listChanged": true}})
        );
    }

    #[test]
    fn replies_keep_the_key_order_they_are_written_in() {
        let (_, actions) =
            peer(Options::default()).handle(r#"{"jsonrpc":"2.0","id":"a","method":"ping"}"#);
        assert_eq!(
            actions,
            [Action::Send(
                r#"{"jsonrpc":"2.0","id":"a","result":{}}"#.to_owned()
            )]
        );
    }

    #[test]
    fn tools_list_offers_the_configured_tools_in_order() {
        let options = Options {
            tools: vec![Tool::Approve, Tool::Echo],
            ..Options::default()
        };
        let (_, actions) =
            peer(options).handle(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        let names: Vec<String> = sent(&actions)[0]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["approve", "echo"]);
    }

    #[test]
    fn echo_answers_with_its_text() {
        let (_, actions) =
            peer(Options::default()).handle(&call_line(2, "echo", json!({"text": "hi"})));
        assert_eq!(
            sent(&actions)[0]["result"],
            json!({"content": [{"type": "text", "text": "echo: hi"}]})
        );
    }

    #[test]
    fn approve_answers_each_decision_as_one_text_block() {
        let args =
            json!({"tool_name": "Bash", "input": {"command": "mkdir m"}, "tool_use_id": "t1"});
        let text = |decision| {
            let options = Options {
                tools: vec![Tool::Approve],
                decision,
                ..Options::default()
            };
            let reply = &sent(
                &peer(options)
                    .handle(&call_line(3, "approve", args.clone()))
                    .1,
            )[0];
            reply["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            text(Decision::Allow),
            r#"{"behavior":"allow","updatedInput":{"command":"mkdir m"}}"#
        );
        assert_eq!(
            text(Decision::Deny),
            r#"{"behavior":"deny","message":"Denied by mcp-peer."}"#
        );
        assert_eq!(text(Decision::Invalid), "not a permission result");
    }

    #[test]
    fn faults_apply_to_their_call_number_only() {
        let options = Options {
            faults: vec![(1, Fault::Malformed), (2, Fault::Error), (3, Fault::Exit)],
            ..Options::default()
        };
        let mut p = peer(options);
        let (_, first) = p.handle(&call_line(5, "echo", json!({"text": "a"})));
        assert_eq!(first.len(), 2);
        assert_eq!(
            first[0],
            Action::Send(r#"{"jsonrpc":"2.0","id":5,"result":{"content":["#.to_owned())
        );
        assert!(serde_json::from_str::<Value>(match &first[0] {
            Action::Send(line) => line,
            _ => unreachable!(),
        })
        .is_err());
        assert_eq!(
            sent(&first[1..])[0]["result"]["content"][0]["text"],
            "echo: a"
        );
        let (_, second) = p.handle(&call_line(6, "echo", json!({"text": "b"})));
        assert_eq!(
            sent(&second)[0]["error"],
            json!({"code": -32603, "message": "mcp-peer fault"})
        );
        let (_, third) = p.handle(&call_line(7, "echo", json!({"text": "c"})));
        assert_eq!(third, [Action::Exit(FAULT_EXIT_STATUS)]);
        let (_, fourth) = p.handle(&call_line(8, "echo", json!({"text": "d"})));
        assert_eq!(sent(&fourth)[0]["result"]["content"][0]["text"], "echo: d");
    }

    #[test]
    fn other_faults_answer_nothing_or_a_tool_error() {
        let options = Options {
            faults: vec![
                (1, Fault::MalformedOnly),
                (2, Fault::Hang),
                (3, Fault::ToolError),
            ],
            ..Options::default()
        };
        let mut p = peer(options);
        let (_, first) = p.handle(&call_line(1, "echo", json!({"text": "a"})));
        assert_eq!(first.len(), 1);
        let (_, second) = p.handle(&call_line(2, "echo", json!({"text": "a"})));
        assert!(second.is_empty());
        let (_, third) = p.handle(&call_line(3, "echo", json!({"text": "a"})));
        assert_eq!(sent(&third)[0]["result"]["isError"], true);
    }

    #[test]
    fn an_answer_kept_for_the_next_call_follows_its_own() {
        let options = Options {
            faults: vec![(1, Fault::After)],
            ..Options::default()
        };
        let mut p = peer(options);
        let (_, first) = p.handle(&call_line(1, "echo", json!({"text": "a"})));
        assert!(first.is_empty());
        let (_, second) = p.handle(&call_line(2, "echo", json!({"text": "b"})));
        let answers = sent(&second);
        assert_eq!(answers.len(), 2);
        for (answer, id, text) in [(&answers[0], 2, "echo: b"), (&answers[1], 1, "echo: a")] {
            assert_eq!(answer["id"], id);
            assert_eq!(answer["result"]["content"][0]["text"], text);
        }
        let (_, third) = p.handle(&call_line(3, "echo", json!({"text": "c"})));
        assert_eq!(third.len(), 1);
    }

    #[test]
    fn transport_faults_become_their_actions() {
        let options = Options {
            faults: vec![
                (1, Fault::Slow(250)),
                (2, Fault::Status(500)),
                (3, Fault::Expire),
                (4, Fault::Drop),
            ],
            ..Options::default()
        };
        let mut p = peer(options);
        let (_, first) = p.handle(&call_line(1, "echo", json!({"text": "a"})));
        assert_eq!(first[0], Action::Delay(250));
        assert_eq!(
            sent(&first[1..])[0]["result"]["content"][0]["text"],
            "echo: a"
        );
        let (_, second) = p.handle(&call_line(2, "echo", json!({"text": "a"})));
        assert_eq!(second, [Action::Status(500)]);
        let (_, third) = p.handle(&call_line(3, "echo", json!({"text": "a"})));
        assert_eq!(third, [Action::Expire]);
        let (_, fourth) = p.handle(&call_line(4, "echo", json!({"text": "a"})));
        assert_eq!(fourth, [Action::Drop]);
        assert_eq!(p.calls(), 4);
    }

    #[test]
    fn set_tools_changes_the_next_list() {
        let mut p = peer(Options::default());
        p.set_tools(vec![Tool::Echo, Tool::Approve]);
        let (_, actions) = p.handle(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        assert_eq!(
            sent(&actions)[0]["result"]["tools"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn unknown_methods_and_tools_get_errors_and_notifications_get_nothing() {
        let mut p = peer(Options::default());
        let (_, actions) = p.handle(r#"{"jsonrpc":"2.0","id":0,"method":"server/discover"}"#);
        assert_eq!(
            sent(&actions)[0]["error"],
            json!({"code": -32601, "message": "Method not found: server/discover"})
        );
        let (_, actions) = p.handle(&call_line(1, "nope", json!({})));
        assert_eq!(sent(&actions)[0]["error"]["code"], -32602);
        let (_, actions) = p.handle(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        assert!(actions.is_empty());
        let (_, actions) = p.handle(r#"{"jsonrpc":"2.0","id":9,"result":{}}"#);
        assert!(actions.is_empty());
    }

    #[test]
    fn lines_that_are_not_json_or_not_objects() {
        let mut p = peer(Options::default());
        let (received, actions) = p.handle("{not json");
        assert!(matches!(received, Received::Unparsed(_)));
        assert!(actions.is_empty());
        let (_, actions) = p.handle("[1,2]");
        assert_eq!(
            sent(&actions)[0],
            json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32600, "message": "Invalid Request"}})
        );
    }

    #[test]
    fn names_parse_and_unknown_names_are_refused() {
        assert_eq!(Tool::parse("approve"), Ok(Tool::Approve));
        assert!(Tool::parse("Echo").is_err());
        assert_eq!(Decision::parse("invalid"), Ok(Decision::Invalid));
        assert!(Decision::parse("ask").is_err());
        assert_eq!(Fault::parse("malformed-only"), Ok(Fault::MalformedOnly));
        assert!(Fault::parse("crash").is_err());
        assert_eq!(Fault::parse("slow:1500"), Ok(Fault::Slow(1500)));
        assert_eq!(Fault::parse("status:404"), Ok(Fault::Status(404)));
        assert_eq!(Fault::parse("expire"), Ok(Fault::Expire));
        assert_eq!(Fault::parse("drop"), Ok(Fault::Drop));
        assert!(Fault::parse("slow:soon").is_err());
        assert!(Fault::parse("status:99").is_err());
        assert!(Fault::parse("status:600").is_err());
        assert!(Fault::Status(500).http_only());
        assert!(!Fault::Slow(1).http_only());
    }

    #[test]
    fn declared_tasks_are_offered_for_tools_call_and_on_every_tool() {
        let options = Options {
            declare_tasks: true,
            tools: vec![Tool::Echo, Tool::Approve],
            ..Options::default()
        };
        let mut p = peer(options);
        let line = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#;
        let reply = &sent(&p.handle(line).1)[0];
        assert_eq!(
            reply["result"]["capabilities"],
            json!({"tools": {"listChanged": false},
                   "tasks": {"list": {}, "cancel": {}, "requests": {"tools": {"call": {}}}}})
        );
        let (_, actions) = p.handle(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        for tool in sent(&actions)[0]["result"]["tools"].as_array().unwrap() {
            assert_eq!(tool["execution"], json!({"taskSupport": "optional"}));
        }
        let (_, actions) =
            peer(Options::default()).handle(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        assert!(sent(&actions)[0]["result"]["tools"][0]
            .get("execution")
            .is_none());
    }

    #[test]
    fn a_held_call_waits_for_its_file_before_any_answer() {
        let options = Options {
            hold: Some("release".into()),
            faults: vec![(2, Fault::ToolError), (3, Fault::Free)],
            ..Options::default()
        };
        let mut p = peer(options);
        for (id, text) in [(1, "echo: a"), (2, "mcp-peer tool error")] {
            let (_, actions) = p.handle(&call_line(id, "echo", json!({"text": "a"})));
            assert_eq!(actions[0], Action::Hold("release".into()));
            let reply = &sent(&actions[1..])[0];
            assert_eq!(reply["result"]["content"][0]["text"], text);
        }
        let (_, free) = p.handle(&call_line(3, "echo", json!({"text": "b"})));
        assert_eq!(sent(&free)[0]["result"]["content"][0]["text"], "echo: b");
    }
}
