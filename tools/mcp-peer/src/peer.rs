//! The peer's answers, independent of stdin, stdout and the log.
//!
//! [`Peer::handle`] takes one received line and returns what to do: lines to
//! write and, for the `exit` fault, the status to exit with.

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
}

impl Fault {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "malformed" => Ok(Self::Malformed),
            "malformed-only" => Ok(Self::MalformedOnly),
            "error" => Ok(Self::Error),
            "tool-error" => Ok(Self::ToolError),
            "exit" => Ok(Self::Exit),
            "hang" => Ok(Self::Hang),
            _ => Err(format!(
                "unknown fault '{value}' (expected malformed, malformed-only, error, tool-error, exit or hang)"
            )),
        }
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
    pub decision: Decision,
    /// (call number counted from 1, fault) pairs.
    pub faults: Vec<(u64, Fault)>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            name: "mcp-peer".to_owned(),
            server_version: env!("CARGO_PKG_VERSION").to_owned(),
            protocol_version: None,
            tools: vec![Tool::Echo],
            decision: Decision::Allow,
            faults: Vec::new(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Action {
    /// Write this line, then LF, to stdout.
    Send(String),
    /// Exit with this status without writing anything else.
    Exit(i32),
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
}

impl Peer {
    pub fn new(options: Options) -> Self {
        Self { options, calls: 0 }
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
            "tools/list" => {
                let tools: Vec<Value> = self.options.tools.iter().map(|t| t.definition()).collect();
                vec![send(result(id, json!({ "tools": tools })))]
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
        json!({
            "protocolVersion": version,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": self.options.name, "version": self.options.server_version}
        })
    }

    fn call(&mut self, id: &Value, params: &Value) -> Vec<Action> {
        self.calls += 1;
        let fault = self
            .options
            .faults
            .iter()
            .find(|(n, _)| *n == self.calls)
            .map(|(_, f)| *f);
        let normal = || match self.tool_result(params) {
            Ok(value) => result(id, value),
            Err(message) => error_response(id, -32602, &message),
        };
        match fault {
            None => vec![send(normal())],
            Some(Fault::Malformed) => vec![Action::Send(malformed(id)), send(normal())],
            Some(Fault::MalformedOnly) => vec![Action::Send(malformed(id))],
            Some(Fault::Error) => vec![send(error_response(id, -32603, "mcp-peer fault"))],
            Some(Fault::ToolError) => vec![send(result(
                id,
                json!({"content": [{"type": "text", "text": "mcp-peer tool error"}], "isError": true}),
            ))],
            Some(Fault::Exit) => vec![Action::Exit(FAULT_EXIT_STATUS)],
            Some(Fault::Hang) => Vec::new(),
        }
    }

    fn tool_result(&self, params: &Value) -> Result<Value, String> {
        let name = params["name"].as_str().unwrap_or_default();
        let tool = self
            .options
            .tools
            .iter()
            .copied()
            .find(|t| t.name() == name)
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
                Action::Exit(code) => panic!("unexpected exit {code}"),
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
            Action::Exit(_) => unreachable!(),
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
    }
}
