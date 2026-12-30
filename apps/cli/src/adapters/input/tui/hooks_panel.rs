//! Read-only /hooks list and detail (fixtures/extensions/hooks-panel-120x40.json
//! and project-hooks-and-command-detail-120x40.json).
use super::{view, wrap, Key};
use crate::adapters::output::safe_mode::{self, By};
use crate::adapters::output::settings::hooks::{Hook, Source, EVENTS};
use crate::adapters::output::settings::{LOCAL_FILE, PROJECT_FILE};
use crate::domain::plugin::Scope;

pub struct Panel {
    hooks: Vec<Hook>,
    selected: usize,
    pub(super) detail: bool,
}

impl Panel {
    pub fn new(mut hooks: Vec<Hook>) -> Self {
        hooks.sort_by_key(|hook| EVENTS.iter().position(|&event| event == hook.event));
        Self {
            hooks,
            selected: 0,
            detail: false,
        }
    }

    /// True when the list closes. Only hook rows have positions.
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Esc | Key::CtrlC if self.detail => self.detail = false,
            Key::Esc | Key::CtrlC => return true,
            _ if self.detail => (),
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down if self.selected + 1 < self.hooks.len() => self.selected += 1,
            Key::Enter if !self.hooks.is_empty() => self.detail = true,
            _ => (),
        }
        false
    }

    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        if self.detail {
            return detail(&self.hooks[self.selected], width);
        }
        let groups = self.hooks.chunk_by(|a, b| a.event == b.event);
        let count = self.hooks.len();
        let events = groups.clone().count();
        let summary = if count == 0 {
            "  no hooks yet".into()
        } else {
            let plural = |n| if n == 1 { "" } else { "s" };
            format!(
                "  {count} hook{} on {events} event{}",
                plural(count),
                plural(events)
            )
        };
        let mut rows = vec!["▔".repeat(width), "  Hooks".into(), summary, String::new()];
        if let Some(by) = safe_mode::by() {
            rows.extend(safe_mode_rows(by, width));
            rows.push(String::new());
        }
        let notice = format!(
            "This menu is read-only. To add or change a hook, edit settings.json or ask {}.",
            view::PRODUCT
        );
        rows.extend(
            wrap::words(&notice, width.saturating_sub(4))
                .into_iter()
                .map(|line| format!("  {line}")),
        );
        rows.push(String::new());

        // Both recordings leave three spaces before the metadata. The second
        // replaces everything past the 49th cell of a long command with '…'.
        let labels: Vec<_> = self
            .hooks
            .iter()
            .map(|hook| {
                let source = match hook.source {
                    Source::Settings(Scope::User) => "User",
                    Source::Settings(Scope::Project) => "Project",
                    Source::Settings(Scope::Local) => "Local",
                    Source::Plugin(_) => "Plugin",
                };
                let command = view::cut(&line(&hook.text), 50);
                format!("[{source}] {command}")
            })
            .collect();
        let column = labels
            .iter()
            .map(|label| wrap::cells(label))
            .max()
            .unwrap_or(0);
        let mut list = Vec::new();
        let mut index = 0;
        let mut focus = 0;
        for group in groups {
            let event = &group[0].event;
            let summary = match event.as_str() {
                "PreToolUse" => "  before tool execution",
                "PostToolUse" => "  after tool execution",
                "UserPromptSubmit" => "  when the user submits a prompt",
                "SessionStart" => "  when a new session is started",
                _ => "",
            };
            list.push(format!("    {event}{summary}"));
            for hook in group {
                let marker = if index == self.selected {
                    focus = list.len();
                    "  ❯ "
                } else {
                    "    "
                };
                let label = &labels[index];
                let pad = " ".repeat(column - wrap::cells(label) + 3);
                let mut meta = Vec::new();
                if let Source::Plugin(name) = &hook.source {
                    meta.push(line(name));
                }
                if let Some(matcher) = hook.matcher.as_deref().filter(|m| !m.is_empty()) {
                    meta.push(line(matcher));
                }
                meta.push(hook.kind.into());
                list.push(format!("{marker}{label}{pad}{}", meta.join(" · ")));
                index += 1;
            }
            list.push(String::new());
        }
        list.push("    All events".into());
        let room = height.saturating_sub(rows.len() + 2);
        let start = (focus + 1).saturating_sub(room);
        rows.extend(
            list.into_iter()
                .skip(start)
                .take(room)
                .map(|row| view::cut(&row, width)),
        );
        rows.push(String::new());
        rows.push("  ↑/↓ to navigate · Enter to view · Esc to close".into());
        rows
    }
}

fn line(text: &str) -> String {
    text.replace(char::is_control, " ")
}

fn detail(hook: &Hook, width: usize) -> Vec<String> {
    let (title, field) = match hook.kind {
        "command" => ("Command", "Command"),
        "prompt" => ("Prompt", "Prompt"),
        "agent" => ("Agent", "Prompt"),
        "http" => ("HTTP", "URL"),
        "mcp_tool" => ("MCP tool", "MCP tool"),
        _ => ("Script", "Script"),
    };
    let mut event = hook.event.clone();
    if let Some(matcher) = hook.matcher.as_deref().filter(|m| !m.is_empty()) {
        event.push_str(&format!(" · {}", line(matcher)));
    } else if matches!(
        event.as_str(),
        "PreToolUse" | "PostToolUse" | "SessionStart"
    ) {
        event.push_str(" · matches everything");
    }
    let mut rows = vec![
        "▔".repeat(width),
        format!("  {title} hook"),
        format!("  {event}"),
        String::new(),
    ];
    let hint = match &hook.source {
        Source::Settings(scope) => {
            let (source, path) = match scope {
                Scope::User => ("User", "~/.ryuzi/settings.json"),
                Scope::Project => ("Project", PROJECT_FILE),
                Scope::Local => ("Local", LOCAL_FILE),
            };
            rows.push(format!("  Source:  {source} settings ({path})"));
            format!(
                "  To change or remove this hook, edit {path} or ask {}.",
                view::PRODUCT
            )
        }
        Source::Plugin(name) => {
            let name = line(name);
            rows.push("  Source:  Plugin hooks (~/.ryuzi/plugins/*/hooks/hooks.json)".into());
            rows.push(format!("  Plugin:  {name}"));
            format!("  This hook comes from the {name} plugin and stops running when that plugin is off (/plugin).")
        }
    };
    let rule = format!("  {}", "╌".repeat(width.saturating_sub(4)));
    rows.extend([String::new(), format!("  {field}"), rule.clone()]);
    for part in hook.text.split('\n') {
        rows.extend(
            wrap::hard(&line(part), width.saturating_sub(6))
                .into_iter()
                .map(|text| format!("   {text}")),
        );
    }
    rows.extend([
        rule,
        String::new(),
        hint,
        String::new(),
        "  Esc to go back".into(),
    ]);
    rows
}

/// What safe mode says of the hooks the panel lists, which it does not run
/// (fixtures/settings/safe-mode-120x40.json, hooks).
fn safe_mode_rows(by: By, width: usize) -> Vec<String> {
    let more = format!(
        "Settings edits save but don't load until safe mode is off. {} to leave safe mode.",
        by.way_out_first()
    );
    let mut rows = vec!["  ⚠ Safe mode: hooks from settings files won't run this session.".into()];
    let more = wrap::words(&more, width.saturating_sub(4).max(1));
    rows.extend(more.into_iter().map(|row| format!("    {row}")));
    rows
}
