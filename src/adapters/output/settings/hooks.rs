//! Read-only descriptions for /hooks. No command resolution or execution.
use std::fs;
use std::path::Path;

use serde_json::Value;

use super::{scope_file, user_settings_file_in, Scope};

// Hook event metadata order (chunk-j0xdkw92.js, "Before tool execution").
pub const EVENTS: &[&str] = &[
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PostToolBatch",
    "PermissionDenied",
    "Notification",
    "UserPromptSubmit",
    "UserPromptExpansion",
    "SessionStart",
    "Stop",
    "StopFailure",
    "Interrupt",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
    "PreModelSwitch",
    "PostModelSwitch",
    "SessionEnd",
    "PermissionRequest",
    "Setup",
    "TeammateIdle",
    "TaskCreated",
    "TaskCompleted",
    "Elicitation",
    "ElicitationResult",
    "ConfigChange",
    "InstructionsLoaded",
    "WorktreeCreate",
    "WorktreeRemove",
    "CwdChanged",
    "FileChanged",
    "DirectoryAdded",
    "MessageDisplay",
    "PreSkillShellCommand",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Settings(Scope),
    Plugin(String),
}

#[derive(Clone, Debug)]
pub struct Hook {
    pub event: String,
    pub source: Source,
    pub matcher: Option<String>,
    pub kind: &'static str,
    pub text: String,
}

pub fn read(workspace: &Path, data_dir: Option<&Path>) -> Vec<Hook> {
    let mut hooks = Vec::new();
    for (scope, file) in [
        (Scope::User, data_dir.map(user_settings_file_in)),
        (Scope::Project, scope_file(Scope::Project, workspace)),
        (Scope::Local, scope_file(Scope::Local, workspace)),
    ] {
        if let Some(settings) = file
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        {
            collect(&settings, Source::Settings(scope), &mut hooks);
        }
    }
    hooks
}

/// Settings and plugin hooks.json share the event → matcher → handler layout.
pub(crate) fn collect(settings: &Value, source: Source, out: &mut Vec<Hook>) {
    let Some(events) = settings.get("hooks").and_then(Value::as_object) else {
        return;
    };
    for (event, groups) in events {
        if !EVENTS.contains(&event.as_str()) {
            continue;
        }
        for group in groups.as_array().into_iter().flatten() {
            let matcher = match group.get("matcher") {
                Some(Value::String(text)) => Some(text.clone()),
                None => None,
                _ => continue,
            };
            let Some(handlers) = group.get("hooks").and_then(Value::as_array) else {
                continue;
            };
            for (kind, text) in handlers.iter().filter_map(description) {
                out.push(Hook {
                    event: event.clone(),
                    source: source.clone(),
                    matcher: matcher.clone(),
                    kind,
                    text,
                });
            }
        }
    }
}

// Display fields only (chunk-19h2agpx.js, "function DL(").
fn description(handler: &Value) -> Option<(&'static str, String)> {
    let field = |key: &str| handler.get(key)?.as_str();
    Some(match field("type")? {
        "command" => {
            let mut command = field("command")?.to_owned();
            if let Some(args) = handler.get("args") {
                for arg in args.as_array()? {
                    command.push(' ');
                    command.push_str(arg.as_str()?);
                }
            }
            ("command", command)
        }
        "prompt" => ("prompt", field("prompt")?.into()),
        "agent" => ("agent", field("prompt")?.into()),
        "http" => ("http", field("url")?.into()),
        "mcp_tool" => (
            "mcp_tool",
            format!("{}/{}", field("server")?, field("tool")?),
        ),
        "script" => match (handler.get("file"), handler.get("script")) {
            (Some(Value::String(file)), None) => ("script", file.clone()),
            (None, Some(Value::String(script))) => ("script", script.clone()),
            _ => return None,
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    #[test]
    fn all_settings_scopes() {
        let scratch = Scratch::new("hook-scopes");
        let project = scratch.0.join(".ryuzi");
        fs::create_dir(&project).unwrap();
        for (folder, file, name) in [
            (&scratch.0, "settings.json", "first"),
            (&project, "settings.json", "second"),
            (&project, "settings.local.json", "third"),
        ] {
            let settings = serde_json::json!({"hooks": {"PreToolUse": [{
                "matcher": "Bash", "hooks": [{"type": "command", "command": name}]
            }]}});
            fs::write(folder.join(file), settings.to_string()).unwrap();
        }
        let hooks = read(&scratch.0, Some(&scratch.0));
        assert_eq!(hooks.len(), 3);
        for (hook, (scope, name)) in hooks.iter().zip([
            (Scope::User, "first"),
            (Scope::Project, "second"),
            (Scope::Local, "third"),
        ]) {
            assert_eq!(hook.event, "PreToolUse");
            assert_eq!(hook.source, Source::Settings(scope));
            assert_eq!(hook.matcher.as_deref(), Some("Bash"));
            assert_eq!(hook.kind, "command");
            assert_eq!(hook.text, name);
        }
    }

    #[test]
    fn malformed_entries_do_not_hide_valid_siblings() {
        let scratch = Scratch::new("hook-parse");
        let file = scratch.0.join("settings.json");
        for input in ["{", "null", r#"{"hooks":[]}"#] {
            fs::write(&file, input).unwrap();
            assert!(read(&scratch.0, Some(&scratch.0)).is_empty());
        }
        fs::write(
            &file,
            r#"{"hooks":{
            "Unknown":[{"hooks":[{"type":"command","command":"skip"}]}],
            "SessionStart":{},
            "Stop":[null, {"matcher":3,"hooks":[{"type":"command","command":"skip"}]},
                {"hooks":[null, {"type":"command"}, {"command":"skip"},
                    {"type":"command","command":42}, {"type":"unknown","command":"skip"},
                    {"type":"command","command":"skip","args":[false]},
                    {"type":"command","command":"unresolved","args":["--one","two"]},
                    {"type":"prompt","prompt":"a prompt"}]}]
        }}"#,
        )
        .unwrap();
        let hooks = read(&scratch.0, Some(&scratch.0));
        assert_eq!(hooks.len(), 2);
        assert_eq!(hooks[0].text, "unresolved --one two");
        assert_eq!(hooks[0].matcher, None);
        assert_eq!(hooks[1].text, "a prompt");
    }
}
