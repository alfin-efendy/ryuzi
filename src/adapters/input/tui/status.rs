//! Shared `/status` and `/usage` panel. The frame and navigation follow the comparator's recording
//! (fixtures/access/status-and-logout-interactive-120x40.json and
//! fixtures/settings/status-config-and-cost-120x40.json); the rows are Ryuzi's applicable ones
//! plus the Provider/account, Model or Combo and tool-server summaries (DECISIONS.md section 4).

use std::cell::Cell;
use std::path::Path;

use super::keys::Key;
use super::wrap;

const TABS: &str = "  Settings  Status   Config   Usage   Stats";
const HINT: &str = "  ←/→ to switch · Esc to close";
const UNAVAILABLE: &str = "  Not available in this build yet.";
const VALUE_COLUMN: usize = 30;

/// The rows the Status tab shows, read once when the panel opens. Nothing here changes the
/// Session or sends anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub version: String,
    pub session_name: String,
    pub session_id: String,
    pub session_kind: String,
    pub cwd: String,
    /// The environment variable's name, never its value.
    pub api_key: Option<String>,
    pub provider_account: Option<String>,
    pub model: Option<String>,
    pub combo: Option<String>,
    pub setting_sources: Vec<String>,
    pub mcp_servers: Vec<String>,
    pub warnings: Vec<String>,
    /// Session rows captured when the panel opens.
    pub usage: Vec<String>,
}

impl Snapshot {
    pub fn empty() -> Snapshot {
        Snapshot {
            version: super::view::VERSION.to_owned(),
            session_name: "/rename to add a name".into(),
            session_id: String::new(),
            session_kind: "interactive".into(),
            cwd: String::new(),
            api_key: None,
            provider_account: None,
            model: None,
            combo: None,
            setting_sources: Vec::new(),
            mcp_servers: Vec::new(),
            warnings: Vec::new(),
            usage: Vec::new(),
        }
    }
}

/// The settings files that contribute to this launch, in the order the comparator lists them.
pub fn settings_sources(workspace: &Path, data_dir: Option<&Path>) -> Vec<String> {
    let user = data_dir.map(|dir| dir.join("settings.json"));
    let project = workspace.join(".ryuzi").join("settings.json");
    let local = workspace.join(".ryuzi").join("settings.local.json");
    [
        (user, "User settings"),
        (Some(project), "Shared project settings"),
        (Some(local), "Project local settings"),
    ]
    .into_iter()
    .filter_map(|(file, label)| {
        let file = file?;
        let bytes = std::fs::read(file).ok()?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        value.is_object().then(|| label.to_owned())
    })
    .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Status,
    Config,
    Usage,
    Stats,
}

impl Tab {
    fn next(self) -> Tab {
        match self {
            Tab::Status => Tab::Config,
            Tab::Config => Tab::Usage,
            Tab::Usage => Tab::Stats,
            Tab::Stats => Tab::Status,
        }
    }

    fn previous(self) -> Tab {
        match self {
            Tab::Status => Tab::Stats,
            Tab::Config => Tab::Status,
            Tab::Usage => Tab::Config,
            Tab::Stats => Tab::Usage,
        }
    }
}

pub struct Panel {
    snapshot: Snapshot,
    pub(super) tab: Tab,
    scroll: usize,
    max_scroll: Cell<usize>,
    viewport: Cell<usize>,
}

impl Panel {
    pub fn new(snapshot: Snapshot, tab: Tab) -> Panel {
        Panel {
            snapshot,
            tab,
            scroll: 0,
            max_scroll: Cell::new(0),
            viewport: Cell::new(0),
        }
    }

    /// True closes the panel. Left, Right, Tab and Shift+Tab move between tabs; Up and Down
    /// scroll the open tab's body; unlisted keys do nothing.
    pub fn key(&mut self, key: Key) -> bool {
        if let Some(next) = key.scroll(self.scroll, self.viewport.get(), self.max_scroll.get()) {
            self.scroll = next;
            return false;
        }
        let previous = self.tab;
        match key {
            Key::Esc => return true,
            Key::Left | Key::BackTab => self.tab = self.tab.previous(),
            Key::Right | Key::Tab => self.tab = self.tab.next(),
            Key::Up => self.scroll = self.scroll.saturating_sub(1),
            Key::Down => self.scroll = (self.scroll + 1).min(self.max_scroll.get()),
            _ => {}
        }
        if self.tab != previous {
            self.scroll = 0;
        }
        false
    }

    /// The selected tab's label in inverse video, as its screen row's first column and cells.
    /// The row is the panel's second row, which the frame places under its top rule.
    pub fn inverse(&self) -> (usize, usize, usize) {
        match self.tab {
            Tab::Status => (1, 11, 8),
            Tab::Config => (1, 20, 8),
            Tab::Usage => (1, 29, 7),
            Tab::Stats => (1, 37, 7),
        }
    }

    /// The panel's rows on a screen `width` columns wide and `height` rows high, padded to the
    /// frame's height; an overflowing body scrolls between the fixed strip and hint.
    pub fn rows(
        &self,
        width: usize,
        height: usize,
        plans: Vec<String>,
        action: Option<&str>,
    ) -> Vec<String> {
        let mut body = self.body(width);
        body.extend(plans);
        let hint = match action {
            Some(action) => format!("  ←/→ to switch · {action} · Esc to close"),
            None => HINT.to_owned(),
        };
        let hints = wrap::hard(&hint, width);
        let total = height.saturating_sub(2).max(1);
        let viewport = total.saturating_sub(4 + hints.len()).max(1);
        let max_scroll = body.len().saturating_sub(viewport);
        self.max_scroll.set(max_scroll);
        self.viewport.set(viewport);
        let start = self.scroll.min(max_scroll);
        let mut rows = vec!["▔".repeat(width), TABS.to_owned(), String::new()];
        rows.extend(body.into_iter().skip(start).take(viewport));
        rows.push(String::new());
        rows.extend(hints);
        if rows.len() < total {
            rows.resize(total, String::new());
        } else {
            rows.truncate(total);
        }
        rows
    }

    fn body(&self, width: usize) -> Vec<String> {
        match self.tab {
            Tab::Status => self.status_rows(width),
            Tab::Config | Tab::Stats => wrap::hard(UNAVAILABLE, width),
            Tab::Usage => self
                .snapshot
                .usage
                .iter()
                .flat_map(|line| wrap::hard(line, width))
                .collect(),
        }
    }

    fn status_rows(&self, width: usize) -> Vec<String> {
        let snapshot = &self.snapshot;
        let mut rows = Vec::new();
        field(&mut rows, width, "Version", &snapshot.version);
        field(&mut rows, width, "Session name", &snapshot.session_name);
        field(&mut rows, width, "Session ID", &snapshot.session_id);
        field(&mut rows, width, "Session kind", &snapshot.session_kind);
        field(&mut rows, width, "cwd", &snapshot.cwd);
        if let Some(api_key) = &snapshot.api_key {
            field(&mut rows, width, "API key", api_key);
        }
        field(
            &mut rows,
            width,
            "Provider / account",
            snapshot.provider_account.as_deref().unwrap_or("none"),
        );
        if let Some(combo) = &snapshot.combo {
            field(&mut rows, width, "Combo", combo);
        } else {
            field(
                &mut rows,
                width,
                "Model",
                snapshot.model.as_deref().unwrap_or("none"),
            );
        }
        let sources = if snapshot.setting_sources.is_empty() {
            "none".to_owned()
        } else {
            snapshot.setting_sources.join(", ")
        };
        field(&mut rows, width, "Setting sources", &sources);
        let servers = if snapshot.mcp_servers.is_empty() {
            "none".to_owned()
        } else {
            snapshot.mcp_servers.join(", ")
        };
        field(&mut rows, width, "MCP servers", &servers);
        rows.push("  System diagnostics".to_owned());
        for warning in &snapshot.warnings {
            warning_row(&mut rows, width, warning);
        }
        rows
    }
}

fn field(rows: &mut Vec<String>, width: usize, label: &str, value: &str) {
    let prefix = format!("  {label}:");
    let cells = wrap::cells(&prefix);
    let pad = " ".repeat(VALUE_COLUMN.saturating_sub(cells).max(1));
    let room = width.saturating_sub(VALUE_COLUMN + 2).max(1);
    for (index, part) in wrap::hard(value, room).into_iter().enumerate() {
        if index == 0 {
            rows.push(format!("{prefix}{pad}{part}"));
        } else {
            rows.push(format!("{}{part}", " ".repeat(VALUE_COLUMN)));
        }
    }
}

fn warning_row(rows: &mut Vec<String>, width: usize, warning: &str) {
    let text = format!("⚠ {warning}");
    let room = width.saturating_sub(4).max(1);
    for (index, part) in wrap::hard(&text, room).into_iter().enumerate() {
        if index == 0 {
            rows.push(format!("  {part}"));
        } else {
            rows.push(format!("    {part}"));
        }
    }
}
