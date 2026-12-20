//! Interactive stdio servers (fixtures/protocols/mcp-panel-reconnect-and-disable-120x40.json).
use super::{view, wrap, Key};
use crate::adapters::output::{mcp, peers, profile};
use std::path::{Path, PathBuf};

pub struct Server {
    pub name: String,
    pub tools: Vec<String>,
}

struct Listed {
    server: Server,
    index: usize,
    source: &'static str,
    command: String,
    shadowed_user: Option<String>,
    disabled: bool,
}

pub struct Panel {
    servers: Vec<Listed>,
    workspace: PathBuf,
    state: Option<PathBuf>,
    reconnect: Option<(mcp::Startup, mcp::Shutdown)>,
    selected: usize,
    menu: usize,
    tool: usize,
    view: View,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    List,
    Details,
    Tools,
}

impl Panel {
    pub(super) fn dismissal(&self) -> Option<super::cancellation::Dismiss> {
        use super::cancellation::Dismiss::*;
        self.reconnect
            .is_none()
            .then_some(if self.view == View::List { Close } else { Back })
    }

    pub fn open(started: &[mcp::StartedServer], workspace: &Path, state: Option<PathBuf>) -> Self {
        let mut panel = Self::new(
            started
                .iter()
                .map(|s| Server {
                    name: s.name.clone(),
                    tools: s.tools.clone(),
                })
                .collect(),
        );
        panel.workspace = workspace.to_owned();
        panel.state = state;
        for (entry, server) in panel.servers.iter_mut().zip(started) {
            entry.disabled = server.disabled;
            entry.source = server.source;
            entry.shadowed_user.clone_from(&server.shadowed_user);
            if server.source != "dynamic" {
                if let Some(config) = server.config() {
                    entry.command = line(&config.command_line());
                }
            }
        }
        // Display order only (ms-three-120x40). Keep the startup index for actions.
        panel.servers.sort_by_key(|entry| match entry.source {
            "project" => 0,
            "local" => 1,
            "user" => 2,
            _ => 3,
        });
        panel
    }

    pub fn new(servers: Vec<Server>) -> Self {
        Self {
            workspace: PathBuf::new(),
            state: None,
            reconnect: None,
            servers: servers
                .into_iter()
                .enumerate()
                .map(|(index, server)| Listed {
                    server,
                    index,
                    source: "dynamic",
                    command: String::new(),
                    shadowed_user: None,
                    disabled: false,
                })
                .collect(),
            selected: 0,
            menu: 0,
            tool: 0,
            view: View::List,
        }
    }

    pub fn handle(&mut self, key: Key, started: &mut [mcp::StartedServer]) -> Result<bool, String> {
        if self.reconnect.is_some() {
            if matches!(key, Key::Esc | Key::CtrlC) {
                self.reconnect = None;
            }
            return Ok(false);
        }
        if self.view == View::Details && key == Key::Enter && matches!(self.menu, 1 | 2) {
            let entry = &mut self.servers[self.selected];
            let server = &mut started[entry.index];
            if server.source != "dynamic" {
                return Ok(false);
            }
            if self.menu == 1 {
                self.reconnect = server.reconnect(&self.workspace);
            } else {
                let state = self
                    .state
                    .as_deref()
                    .ok_or("No profile directory for .ryuzi.json")?;
                peers::disable(state, &self.workspace, &server.name)?;
                server.disable();
                entry.disabled = true;
                self.view = View::List;
            }
            return Ok(false);
        }
        Ok(self.key(key))
    }

    pub fn poll(&mut self, started: &mut [mcp::StartedServer]) -> Option<String> {
        let (client, notices) = self.reconnect.as_mut()?.0.poll()?;
        let (_, shutdown) = self.reconnect.take()?;
        let server = &mut started[self.servers[self.selected].index];
        Some(if server.replace(client, shutdown) {
            format!("Reconnected to {}.", line(&server.name))
        } else {
            notices.join("\n")
        })
    }

    /// True when the list closes. Esc and Ctrl+C go back one level at a time.
    pub fn key(&mut self, key: Key) -> bool {
        match (self.view, key) {
            (View::List, Key::Esc | Key::CtrlC) => return true,
            (View::List, Key::Up) => self.selected = self.selected.saturating_sub(1),
            (View::List, Key::Down) if self.selected + 1 < self.servers.len() => self.selected += 1,
            (View::List, Key::Enter)
                if self
                    .servers
                    .get(self.selected)
                    .is_some_and(|entry| !entry.disabled) =>
            {
                self.menu = 0;
                self.tool = 0;
                self.view = View::Details;
            }
            (View::Details, Key::Esc | Key::CtrlC) => self.view = View::List,
            (View::Details, Key::Up) => self.menu = self.menu.saturating_sub(1),
            (View::Details, Key::Down) if self.menu < 3 => self.menu += 1,
            (View::Details, Key::Enter) if self.menu == 0 => {
                self.tool = 0;
                self.view = View::Tools;
            }
            (View::Details, Key::Enter) => self.view = View::List,
            (View::Tools, Key::Esc | Key::CtrlC) => self.view = View::Details,
            (View::Tools, Key::Up) => self.tool = self.tool.saturating_sub(1),
            (View::Tools, Key::Down) if self.tool + 1 < self.tools().len() => self.tool += 1,
            _ => (),
        }
        false
    }

    pub fn rows(&self, width: usize, _height: usize) -> Vec<String> {
        let rows = match self.view {
            View::List => self.list(width),
            View::Details => self.details(width),
            View::Tools => self.tools_view(width),
        };
        rows.into_iter().map(|row| view::cut(&row, width)).collect()
    }

    fn tools(&self) -> &[String] {
        self.servers
            .get(self.selected)
            .map_or(&[], |entry| entry.server.tools.as_slice())
    }

    fn location(&self, source: &str) -> String {
        match source {
            "user" | "local" => self
                .state
                .as_deref()
                .map(|p| line(&p.to_string_lossy()))
                .unwrap_or_default(),
            "project" => line(&self.workspace.join(".mcp.json").to_string_lossy()),
            _ => "Dynamically configured".into(),
        }
    }

    fn project(&self) -> String {
        format!(
            "[project: {}]",
            line(&profile::project_key(&self.workspace))
        )
    }

    fn heading(&self, source: &str) -> String {
        let path = self.location(source);
        match source {
            "project" => format!("    Project MCPs ({path})"),
            "local" => format!("    Local MCPs ({path} {})", self.project()),
            "user" => format!("    User MCPs ({path})"),
            "plugin" => "    Plugin MCPs (/plugin to manage)".into(),
            _ => "    Other MCPs".into(),
        }
    }

    fn diagnostics(&self, width: usize, rows: &mut Vec<String>) {
        for entry in &self.servers {
            let Some(user) = &entry.shadowed_user else {
                continue;
            };
            let name = line(&entry.server.name);
            rows.extend([
                String::new(),
                "  MCP config diagnostics ⚠".into(),
                String::new(),
                "  [Conflicting scopes]".into(),
            ]);
            rows.push(format!(
                "  ├ Server \"{name}\" is defined in multiple scopes with different endpoints: user"
            ));
            for endpoint in [
                format!("({}), local", line(user)),
                format!("({}).", entry.command),
            ] {
                rows.extend(
                    wrap::words(&endpoint, width.saturating_sub(6))
                        .into_iter()
                        .map(|row| format!("    {row}")),
                );
            }
            let help = format!(
                "Keep the correct endpoint and remove the others: `ryuzi mcp remove {name} -s user` or `ryuzi mcp remove {name} -s local`"
            );
            for (i, part) in wrap::words(&help, width.saturating_sub(6))
                .iter()
                .enumerate()
            {
                let prefix = if i == 0 { "  └ " } else { "    " };
                rows.push(format!("{prefix}{part}"));
            }
            rows.push(String::new());
        }
    }

    fn list(&self, width: usize) -> Vec<String> {
        let count = self.servers.len();
        let noun = if count == 1 { "server" } else { "servers" };
        let mut rows = vec!["▔".repeat(width)];
        self.diagnostics(width, &mut rows);
        rows.extend([
            "  MCP servers".into(),
            format!("  {count} {noun}"),
            String::new(),
        ]);
        if !self.servers.is_empty() {
            let longest = self
                .servers
                .iter()
                .map(|s| wrap::cells(&s.server.name))
                .max()
                .unwrap_or(0)
                .min(width);
            for (index, entry) in self.servers.iter().enumerate() {
                if index == 0 || self.servers[index - 1].source != entry.source {
                    if index != 0 {
                        rows.push(String::new());
                    }
                    rows.push(view::cut(
                        &self.heading(entry.source),
                        width.saturating_sub(2),
                    ));
                }
                let server = &entry.server;
                let marker = if index == self.selected {
                    "  ❯ "
                } else {
                    "    "
                };
                if entry.disabled {
                    rows.push(format!("{marker}◯ {}", line(&server.name)));
                    continue;
                }
                let count = server.tools.len();
                let noun = if count == 1 { "tool" } else { "tools" };
                let pad = " ".repeat(longest.saturating_sub(wrap::cells(&server.name)));
                rows.push(format!(
                    "{marker}✔ {}{pad}   {count} {noun}",
                    line(&server.name)
                ));
            }
        }
        // One blank after the list, the comparator's documentation row not drawn, and a
        // blank before the hint.
        rows.extend([String::new(), String::new(), String::new()]);
        rows.push(
            if count > 1 {
                "  ↑/↓ to navigate · Enter to view · Esc to close"
            } else {
                "  Enter to view · Esc to close"
            }
            .into(),
        );
        rows
    }

    fn details(&self, width: usize) -> Vec<String> {
        let Some(entry) = self.servers.get(self.selected) else {
            return self.list(width);
        };
        let server = &entry.server;
        let count = server.tools.len();
        let noun = if count == 1 { "tool" } else { "tools" };
        let choice = |index: usize| {
            if self.menu == index {
                "  ❯ "
            } else {
                "    "
            }
        };
        let mut rows = vec![
            "▔".repeat(width),
            format!("  {}", line(&server.name)),
            "  MCP server".into(),
            String::new(),
            "  Status:           ✔ connected".into(),
        ];
        if !entry.command.is_empty() {
            for (i, part) in wrap::words(&entry.command, width.saturating_sub(22))
                .iter()
                .enumerate()
            {
                let label = if i == 0 { "Command:" } else { "" };
                rows.push(format!("  {label:18}{part}"));
            }
        }
        rows.push(format!(
            "  Config location:  {}",
            self.location(entry.source)
        ));
        if entry.source == "local" {
            rows.push(format!("                    {}", self.project()));
        }
        rows.extend([
            format!("  Capabilities:     {count} {noun}"),
            String::new(),
            format!("{}View tools", choice(0)),
            format!("{}Reconnect", choice(1)),
            format!("{}Disable in this project", choice(2)),
            format!("{}Back", choice(3)),
            String::new(),
            "  ↑/↓ to navigate · Enter to select · Esc to go back".into(),
        ]);
        rows
    }

    fn tools_view(&self, width: usize) -> Vec<String> {
        let Some(entry) = self.servers.get(self.selected) else {
            return self.list(width);
        };
        let server = &entry.server;
        let count = server.tools.len();
        let noun = if count == 1 { "tool" } else { "tools" };
        let mut rows = vec![
            "▔".repeat(width),
            format!("  Tools for {}", line(&server.name)),
            format!("  {count} {noun}"),
            String::new(),
        ];
        for (index, tool) in server.tools.iter().enumerate() {
            let marker = if index == self.tool { "  ❯ " } else { "    " };
            rows.push(format!("{marker}{}", line(tool)));
        }
        rows.push(String::new());
        rows.push("  ↑/↓ to navigate · Esc to go back".into());
        rows
    }
}

fn line(text: &str) -> String {
    text.replace(char::is_control, " ")
}

#[cfg(test)]
mod tests {
    use super::super::wrap;
    use super::*;

    fn long_panel() -> Panel {
        Panel::new(vec![Server {
            name: "probe-with-a-very-long-server-name-that-would-run-past-the-screen-edge".into(),
            tools: vec![
                "echo".into(),
                "a-tool-whose-name-is-also-far-longer-than-eighty-columns-at-once-and-keeps-going"
                    .into(),
            ],
        }])
    }

    fn assert_fits(rows: &[String], width: usize) {
        for (index, row) in rows.iter().enumerate() {
            assert!(
                wrap::cells(row) <= width,
                "row {index} is {} cells wide, screen {width}: {row:?}",
                wrap::cells(row)
            );
        }
    }

    #[test]
    fn the_list_fits_at_80_columns_with_a_long_name() {
        let rows = long_panel().rows(80, 24);
        assert_fits(&rows, 80);
        assert!(rows.iter().any(|row| row.contains("MCP servers")));
        assert!(rows.iter().any(|row| row.contains("1 server")));
    }

    #[test]
    fn the_details_fit_at_80_columns_with_a_long_name() {
        let mut panel = long_panel();
        panel.key(Key::Enter);
        let rows = panel.rows(80, 24);
        assert_fits(&rows, 80);
        assert!(rows.iter().any(|row| row.contains("MCP server")));
        assert!(rows.iter().any(|row| row.contains("View tools")));
        assert!(rows.iter().any(|row| row.contains("Back")));
    }

    #[test]
    fn the_tools_view_fits_at_80_columns_with_a_long_name() {
        let mut panel = long_panel();
        panel.key(Key::Enter);
        panel.key(Key::Enter);
        let rows = panel.rows(80, 24);
        assert_fits(&rows, 80);
        assert!(rows.iter().any(|row| row.contains("Tools for")));
        assert!(rows.iter().any(|row| row.contains("2 tools")));
        assert!(rows
            .last()
            .is_some_and(|row| row == "  ↑/↓ to navigate · Esc to go back"));
    }

    #[test]
    fn escape_goes_back_one_level_at_a_time() {
        let mut panel = long_panel();
        panel.key(Key::Enter);
        panel.key(Key::Enter);
        assert!(!panel.key(Key::Esc));
        assert!(panel.rows(120, 40)[1].contains("probe-with"));
        assert!(!panel.key(Key::CtrlC));
        assert!(panel.rows(120, 40)[1].contains("MCP servers"));
        assert!(panel.key(Key::Esc));
    }
}
