//! Read-only /mcp panel for connected stdio servers (fixtures/protocols/
//! mcp-panel-connected-120x40.json and mcp-panel-authenticate-120x40.json steps[2].rows).
use super::{view, Key};

pub struct Server {
    pub name: String,
    pub tools: Vec<String>,
}

pub struct Panel {
    servers: Vec<Server>,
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
    pub fn new(servers: Vec<Server>) -> Self {
        Self {
            servers,
            selected: 0,
            menu: 0,
            tool: 0,
            view: View::List,
        }
    }

    /// True when the list closes. Esc and Ctrl+C go back one level at a time.
    pub fn key(&mut self, key: Key) -> bool {
        match (self.view, key) {
            (View::List, Key::Esc | Key::CtrlC) => return true,
            (View::List, Key::Up) => self.selected = self.selected.saturating_sub(1),
            (View::List, Key::Down) if self.selected + 1 < self.servers.len() => self.selected += 1,
            (View::List, Key::Enter) if !self.servers.is_empty() => {
                self.menu = 0;
                self.tool = 0;
                self.view = View::Details;
            }
            (View::Details, Key::Esc | Key::CtrlC) => self.view = View::List,
            (View::Details, Key::Up) => self.menu = self.menu.saturating_sub(1),
            (View::Details, Key::Down) if self.menu == 0 => self.menu = 1,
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
            .map_or(&[], |server| server.tools.as_slice())
    }

    fn list(&self, width: usize) -> Vec<String> {
        let count = self.servers.len();
        let noun = if count == 1 { "server" } else { "servers" };
        let mut rows = vec![
            "▔".repeat(width),
            "  MCP servers".into(),
            format!("  {count} {noun}"),
            String::new(),
        ];
        if !self.servers.is_empty() {
            rows.push("    Other MCPs".into());
            for (index, server) in self.servers.iter().enumerate() {
                let marker = if index == self.selected {
                    "  ❯ "
                } else {
                    "    "
                };
                let count = server.tools.len();
                let noun = if count == 1 { "tool" } else { "tools" };
                rows.push(format!("{marker}✔ {}   {count} {noun}", line(&server.name)));
            }
        }
        // One blank after the list, the comparator's documentation row not drawn, and a
        // blank before the hint.
        rows.extend([String::new(), String::new(), String::new()]);
        rows.push("  Enter to view · Esc to close".into());
        rows
    }

    fn details(&self, width: usize) -> Vec<String> {
        let Some(server) = self.servers.get(self.selected) else {
            return self.list(width);
        };
        let count = server.tools.len();
        let noun = if count == 1 { "tool" } else { "tools" };
        let choice = |index: usize| {
            if self.menu == index {
                "  ❯ "
            } else {
                "    "
            }
        };
        vec![
            "▔".repeat(width),
            format!("  {}", line(&server.name)),
            "  MCP server".into(),
            String::new(),
            "  Status:           ✔ connected".into(),
            "  Config location:  Dynamically configured".into(),
            format!("  Capabilities:     {count} {noun}"),
            String::new(),
            format!("{}View tools", choice(0)),
            format!("{}Back", choice(1)),
            String::new(),
            String::new(),
            String::new(),
            "  ↑/↓ to navigate · Enter to select · Esc to go back".into(),
        ]
    }

    fn tools_view(&self, width: usize) -> Vec<String> {
        let Some(server) = self.servers.get(self.selected) else {
            return self.list(width);
        };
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
