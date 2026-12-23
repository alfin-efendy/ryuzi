//! The command of a named workflow (F12 R80; ticket 58): what it says of its workflow and the
//! prompt it sends, in Ryuzi's own words (ADR 0025, ADR 0079) with the facts the comparator's
//! carries (chunk-g2z69syr.js `m`; fixtures/background/workflow-commands-print.json).

use std::path::PathBuf;
use std::sync::Arc;

use super::command::{Command, Origin, PromptFile};

/// What a workflow's command says of it, from the literal `meta` of the definition a name runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedWorkflow {
    pub name: String,
    pub description: String,
    pub when_to_use: Option<String>,
    /// The phases' titles and details, in order.
    pub phases: Vec<(String, Option<String>)>,
}

impl NamedWorkflow {
    /// The command of this workflow, defined in the script at `file` (empty for a built-in one),
    /// listed with the commands of `origin`; `model` tells whether the Model may load it through
    /// the Skill tool, which the user's own submission does not depend on.
    pub fn command(self, origin: Origin, file: PathBuf, model: bool) -> Command {
        Command {
            name: self.name.clone(),
            description: self.description.clone(),
            aliases: Vec::new(),
            hint: None,
            origin,
            fullscreen_only: false,
            file: Some(PromptFile {
                path: file,
                skill: false,
                user_invocable: typed(&self.name),
                model_invocable: model,
                workflow: Some(Arc::new(self)),
            }),
        }
    }

    /// The prompt the command sends for `args`: the request to run the workflow, what its `meta`
    /// says of it, the call to make, its `args` left out where they are blank, and what to read
    /// before changing the script.
    pub fn prompt(&self, args: &str) -> String {
        let name = &self.name;
        let mut parts = vec![
            format!("Start the saved workflow \"{name}\" with the Workflow tool."),
            self.description.clone(),
        ];
        if let Some(when) = &self.when_to_use {
            parts.push(format!("When it applies: {when}"));
        }
        if !self.phases.is_empty() {
            let rows: Vec<String> = (self.phases.iter())
                .map(|(title, detail)| match detail {
                    Some(detail) => format!("- {title}: {detail}"),
                    None => format!("- {title}"),
                })
                .collect();
            parts.push(format!("Its phases, in order:\n{}", rows.join("\n")));
        }
        let quoted = |text: &str| serde_json::Value::from(text).to_string();
        let mut call = format!("\"name\": {}", quoted(name));
        if !args.trim().is_empty() {
            call.push_str(&format!(", \"args\": {}", quoted(args.trim())));
        }
        parts.push(format!("Call Workflow({{{call}}})."));
        parts.push(
            "If the user asks you to change it or to write a new script, first read what the \
             Workflow tool says about its scripts."
                .into(),
        );
        parts.join("\n\n")
    }
}

/// Whether the user can type `name` as a command: it holds no space, no '@' and no character
/// that does not show (chunk-apeq4vjx.js `d3r`).
fn typed(name: &str) -> bool {
    !name.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '@' | '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{2064}' | '\u{feff}')
    })
}
