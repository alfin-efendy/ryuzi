//! The offline forms in fixtures/protocols/mcp-cli-*.json. A stdio command and its
//! arguments are data, even when they look like options of the root command.

use std::env;

use serde_json::{json, Map, Value};

use super::{refused, Invocation, UsageError};
use crate::adapters::output::peers::{self, Scope};
use crate::adapters::output::profile;

pub enum Command {
    Serve,
    Add {
        name: String,
        scope: Scope,
        entry: Value,
        message: String,
    },
    Remove(String),
}

pub fn parse(command: &str, args: &[&str]) -> Result<Invocation, UsageError> {
    let operand = |s: &str| !s.is_empty() && !s.starts_with('-');
    if command == "remove" {
        return Ok(match args {
            [name] if operand(name) => Invocation::Mcp(Command::Remove(name.to_string())),
            _ => Invocation::Unsupported,
        });
    }

    let (transport, args) = match args {
        ["--transport", kind @ ("http" | "sse"), rest @ ..] => (Some(*kind), rest),
        _ => (None, args),
    };
    let (scope, args) = match args {
        ["--scope" | "-s", value, rest @ ..] => {
            let scope = match *value {
                "local" => Scope::Local,
                "user" => Scope::User,
                "project" => Scope::Project,
                _ => return Ok(Invocation::Unsupported),
            };
            (scope, rest)
        }
        _ => (Scope::Local, args),
    };
    let add = |name: &str, entry, description: String, headers: String| {
        Ok(Invocation::Mcp(Command::Add {
            name: name.to_owned(),
            scope,
            entry,
            message: format!("Added {description} to {} config\n{headers}", scope.name()),
        }))
    };
    match (transport, args) {
        // The variadic header option consumed both positional arguments.
        (Some(_), ["--header" | "-H", ..]) => refused("error: missing required argument 'name'"),
        (Some(kind), [name, url, rest @ ..]) if operand(name) && operand(url) => {
            let mut entry = json!({"type":kind,"url":url});
            let mut headers = String::new();
            if !rest.is_empty() {
                let ["--header" | "-H", values @ ..] = rest else {
                    return Ok(Invocation::Unsupported);
                };
                let mut fields = Map::new();
                for header in values {
                    let Some((key, value)) = header.split_once(':') else {
                        return Ok(Invocation::Unsupported);
                    };
                    if key.is_empty() {
                        return Ok(Invocation::Unsupported);
                    }
                    fields.insert(
                        key.to_owned(),
                        Value::String(value.strip_prefix(' ').unwrap_or(value).to_owned()),
                    );
                }
                if fields.is_empty() {
                    return Ok(Invocation::Unsupported);
                }
                entry["headers"] = Value::Object(fields);
                headers = format!("Headers: {:#}\n", entry["headers"]);
            }
            add(
                name,
                entry,
                format!(
                    "{} MCP server {name} with URL: {url}",
                    kind.to_ascii_uppercase()
                ),
                headers,
            )
        }
        (None, [name, "--", command, tail @ ..]) if operand(name) && !command.is_empty() => {
            let entry = json!({"type":"stdio","command":command,"args":tail,"env":{}});
            let line = args[2..].join(" ");
            add(
                name,
                entry,
                format!("stdio MCP server {name} with command: {line}"),
                String::new(),
            )
        }
        _ => Ok(Invocation::Unsupported),
    }
}

impl Command {
    pub fn run(self) -> Result<String, String> {
        let workspace = env::current_dir().map_err(|e| e.to_string())?;
        let (name, scope, entry, mut message) = match self {
            Self::Serve => return serve::run(&workspace),
            Self::Add {
                name,
                scope,
                entry,
                message,
            } => (name, scope, Some(entry), message),
            Self::Remove(name) => {
                let scope = peers::find(&workspace, &name)?;
                let message = format!(
                    "Removed MCP server \"{name}\" from {} config\n",
                    scope.name()
                );
                (name, scope, None, message)
            }
        };
        let file = peers::change(&workspace, scope, &name, entry)?;
        message += &format!("File modified: {}", file.display());
        if scope == Scope::Local {
            message += &format!(" [project: {}]", profile::project_key(&workspace));
        }
        message.push('\n');
        Ok(message)
    }
}

mod serve {
    //! The trusted stdio server in fixtures/protocols/mcp-serve-stdio.json.
    use std::io::{self, BufRead, Write};
    use std::path::Path;

    use serde_json::{json, Value};

    use crate::adapters::output::{assembly::Disk, settings, tools::Local};
    use crate::application::assembly;
    use crate::application::session::{Opener, Reopen};
    use crate::application::tools::{Actions, TOOLS};
    use crate::domain::session::Entrypoint;
    use crate::identity;

    // Only the names and order were captured. Use Ryuzi's own definitions where
    // available and distinguish the inventory from permission to execute a call.
    const NAMES: [&str; 24] = [
        "Agent",
        "Bash",
        "Glob",
        "Grep",
        "Read",
        "Edit",
        "Write",
        "NotebookEdit",
        "WebFetch",
        "ReportFindings",
        "WebSearch",
        "TaskStop",
        "Skill",
        "EnterWorktree",
        "ExitWorktree",
        "SendMessage",
        "ListAgents",
        "Workflow",
        "CronCreate",
        "CronDelete",
        "CronList",
        "ScheduleWakeup",
        "Monitor",
        "ToolSearch",
    ];

    fn definition(name: &str) -> Value {
        let spec = TOOLS.iter().find(|tool| tool.name == name);
        let mut schema = spec.map_or_else(
            || json!({"type":"object","properties":{}}),
            |tool| serde_json::from_str(tool.schema).unwrap(),
        );
        schema["$schema"] = json!("https://json-schema.org/draft/2020-12/schema");
        schema["additionalProperties"] = json!(false);
        let description = if name == "Read" {
            schema["properties"]
                .as_object_mut()
                .unwrap()
                .retain(|k, _| k == "file_path");
            "Read a text file in the trusted workspace."
        } else {
            "Unavailable in this stdio server."
        };
        json!({"name":name,"description":description,"inputSchema":schema})
    }

    fn answer(actions: &mut Actions<Local>, request: Value, initialized: bool) -> Option<Value> {
        let id = request.get("id")?;
        let method = request["method"].as_str()?;
        let params = &request["params"];
        let error = |code: i32, message: &str| {
            Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}))
        };
        let result = match method {
            "initialize" => {
                let version = match params["protocolVersion"].as_str() {
                    Some("2024-11-05") => "2024-11-05",
                    _ => "2025-11-25",
                };
                json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":true}},
                    "serverInfo":{"name":identity::MCP_CLIENT_NAME,"version":identity::VERSION}})
            }
            "ping" => json!({}),
            "tools/list" => json!({"tools":NAMES.map(definition)}),
            "tools/call" if initialized => {
                let name = params["name"].as_str()?;
                if name != "Read" {
                    return error(-32603, &format!("Tool {name} not found"));
                }
                let args = params["arguments"].as_object()?;
                let result = args
                    .get("file_path")
                    .and_then(Value::as_str)
                    .filter(|_| args.len() == 1)
                    .and_then(|path| actions.mcp_read(Path::new(path)));
                let Some(file) = result else {
                    return error(-32603, "Read unavailable");
                };
                json!({"content":[{"type":"text","text":file.to_string()}]})
            }
            _ => return error(-32601, "Method not found"),
        };
        Some(json!({"result":result,"jsonrpc":"2.0","id":id}))
    }

    pub(super) fn run(workspace: &Path) -> Result<String, String> {
        if !crate::workspace_trusted() {
            return Err("ryuzi: unsupported invocation".into());
        }
        let settings = settings::read_tool_settings(workspace, false);
        let var = |name: &str| std::env::var(name).ok();
        // The server is no shell: no saved mode or bypass rule of the shell applies to it.
        let launch = Default::default();
        let grants = assembly::Grants {
            entrypoint: Entrypoint::Print,
            workspace,
            launch: &launch,
            approved: &[],
            trusted: true,
        };
        let mut actions = assembly::actions(
            &grants,
            &settings.sources,
            None,
            assembly::Opening::Launch(Opener::Print, &Reopen::New),
            true,
            Local::new(var, true),
            &Disk,
            &var,
        );
        let mut out = io::stdout().lock();
        let mut input = io::stdin().lock();
        let mut line = Vec::new();
        let mut initialized = false;
        loop {
            line.clear();
            match input.read_until(b'\n', &mut line) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => return Err(e.to_string()),
            }
            let Ok(request) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            let init = request["method"] == "initialize";
            if let Some(reply) = answer(&mut actions, request, initialized) {
                initialized |= init;
                writeln!(out, "{reply}")
                    .and_then(|()| out.flush())
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(String::new())
    }
}
