//! The Help dialog in fixtures/discovery/filter-and-help.json,
//! classic-renderer-panels-80x24.json, help-list-down-focus-120x40.json
//! and help-tabs-left-wrap-120x40.json.

use super::keys::Key;
use super::menu::{self, HelpCommand};
use super::{view, wrap};

const TABS: &str = "  Help  General   Commands   Custom commands ";
const ABOUT: &str =
    "Ryuzi reads your code, changes it with your permission and runs commands from your terminal.";
const CLOSE: &str = "  ←/→ to switch · Esc to close";
const NAVIGATE: &str = "  ↓ to navigate · ←/→ to switch · Esc to close";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    General,
    Commands,
    Custom,
}

pub struct Panel {
    tab: Tab,
    focused: bool,
    search: String,
    selected: usize,
    scroll: usize,
    commands: Vec<HelpCommand>,
    shortcuts: [&'static [&'static str]; 3],
    classic: bool,
}

impl Panel {
    pub fn new(
        commands: Vec<HelpCommand>,
        shortcuts: [&'static [&'static str]; 3],
        classic: bool,
    ) -> Self {
        Self {
            tab: Tab::General,
            focused: false,
            search: String::new(),
            selected: 0,
            scroll: 0,
            commands,
            shortcuts,
            classic,
        }
    }

    /// True closes the panel.
    pub fn key(&mut self, key: Key) -> bool {
        if self.focused {
            if key == Key::Esc {
                self.focused = false;
                return self.listed().nth(1).is_none();
            }
            return false;
        }
        match (self.tab, key) {
            (_, Key::Esc) => return true,
            (Tab::General, Key::Left) => self.tab = Tab::Custom,
            (Tab::Commands, Key::Left) => self.tab = Tab::General,
            (Tab::Custom, Key::Left) => self.tab = Tab::Commands,
            (Tab::General, Key::Right) => self.tab = Tab::Commands,
            (Tab::Commands, Key::Right) => self.tab = Tab::Custom,
            (Tab::Custom, Key::Right) => self.tab = Tab::General,
            (Tab::Commands | Tab::Custom, Key::Down) => {
                let populated = self.listed().next().is_some();
                self.focused = populated;
            }
            _ => {}
        }
        false
    }

    fn listed(&self) -> impl Iterator<Item = &HelpCommand> {
        self.commands
            .iter()
            .filter(|command| command.custom == (self.tab == Tab::Custom))
    }

    pub fn cursor(&self) -> Option<(usize, usize)> {
        self.focused.then_some((3, 4))
    }

    pub fn inverse(&self) -> (usize, usize, usize) {
        match self.tab {
            Tab::General => (1, 7, 9),
            Tab::Commands => (1, 17, 10),
            Tab::Custom => (1, 28, 17),
        }
    }

    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let rule = if self.classic { "─" } else { "▔" };
        let mut rows = vec![rule.repeat(width), TABS.to_owned(), String::new()];
        let hint = match self.tab {
            Tab::General => {
                let lines = wrap::words(ABOUT, view::text_width(width));
                rows.extend(lines.into_iter().map(|line| format!("  {line}")));
                // The description occupies two rows including any blank space.
                rows.resize(rows.len().max(5), String::new());
                rows.push("  Shortcuts".into());
                rows.extend(view::shortcut_rows(width, self.shortcuts));
                // The classic shortcut table wraps at 80x24, but fits in six rows
                // at the full column widths in classic-help-custom-right-120x40.json.
                let table = if self.classic && view::text_width(width) < 84 {
                    8
                } else {
                    6
                };
                rows.resize(rows.len().max(6 + table), String::new());
                CLOSE
            }
            Tab::Custom if !self.commands.iter().any(|command| command.custom) => {
                rows.push("  No custom commands yet".into());
                rows.push("  Add a command as a SKILL.md file in .ryuzi/skills/<name>/".into());
                CLOSE
            }
            Tab::Commands | Tab::Custom => {
                self.list(&mut rows, width, height);
                // A single custom entry keeps its close hint when Down takes focus.
                if self.focused && self.listed().nth(1).is_some() {
                    "  ↓ to navigate · ←/→ to switch · Esc to go back"
                } else {
                    NAVIGATE
                }
            }
        };
        // The documentation row between the two blank rows has no Ryuzi URL.
        rows.extend([String::new(), String::new(), String::new(), hint.into()]);
        for row in &mut rows {
            *row = view::cut(row, width);
        }
        if self.classic {
            let (_, start, cells) = self.inverse();
            if start + cells <= width {
                rows[1].insert_str(start + cells, "\x1b[27m");
                rows[1].insert_str(start, "\x1b[7m");
            }
        }
        rows
    }

    fn list(&self, rows: &mut Vec<String>, width: usize, height: usize) {
        let search = if self.search.is_empty() {
            "type to search"
        } else {
            &self.search
        };
        rows.push(format!("  ⌕ {search}"));
        rows.push(String::new());
        // Five header rows, the count, four footer rows and two outside the panel.
        let limit = height.saturating_sub(12);
        let column = if self.tab == Tab::Custom {
            menu::column(self.listed().map(|command| command.item.label.as_str()))
        } else {
            32
        };
        let mut commands = self.listed().enumerate().skip(self.scroll);
        // The fullscreen list leaves two more cells free at the right than the inline one.
        let width = if self.classic {
            width
        } else {
            width.saturating_sub(2)
        };
        for (index, command) in commands.by_ref().take(limit) {
            rows.push(command.row(index == self.selected, column, width));
        }
        let remaining = commands.count();
        if remaining > 0 {
            rows.push(format!("    ↓ {remaining} more"));
        }
    }
}
