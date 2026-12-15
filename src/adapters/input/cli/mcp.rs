//! The offline forms in fixtures/protocols/mcp-cli-*.json. A stdio command and its
//! arguments are data, even when they look like options of the root command.

use std::env;

use serde_json::{json, Map, Value};

use super::{refused, Invocation, UsageError};
use crate::adapters::output::peers::{self, Scope};
use crate::adapters::output::profile;

pub enum Command {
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
