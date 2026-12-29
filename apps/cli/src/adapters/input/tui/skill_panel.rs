//! Read-only /skills list (fixtures/discovery/skills-120x40.json and
//! fixtures/extensions/skills-panel-120x40.json).

use super::{view, wrap, Key};
use crate::adapters::output::safe_mode::{self, By};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub source: String,
    pub text: String,
}

pub struct Panel {
    entries: Vec<(String, String)>,
    name_width: usize,
    selected: usize,
}

impl Panel {
    pub fn new(skills: Vec<Skill>) -> Self {
        let name_width = skills
            .iter()
            .map(|s| wrap::cells(&s.name))
            .max()
            .unwrap_or(0);
        let entries = skills
            .into_iter()
            .map(|skill| {
                let meta = format!("{} · {} tokens", skill.source, estimate(&skill.text));
                (skill.name, meta)
            })
            .collect();
        Self {
            entries,
            name_width,
            selected: 0,
        }
    }

    /// Returns true when the panel should close.
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down if self.selected + 1 < self.entries.len() => self.selected += 1,
            Key::Esc | Key::CtrlC => return true,
            _ => {}
        }
        false
    }

    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        if let Some(by) = safe_mode::by().filter(|_| self.entries.is_empty()) {
            return safe_mode_rows(by, width);
        }
        let count = self.entries.len();
        // chunk-0qyk3mjm.js O(n.length,"skill"), chunk-wpg1dt0m.js function O.
        let noun = if count == 1 { "skill" } else { "skills" };
        let mut rows = vec![
            "▔".repeat(width),
            "  Skills".into(),
            format!("  {count} {noun}"),
        ];
        let padding = height >= 7;
        if padding {
            rows.push(String::new());
        }
        let room = height.saturating_sub(if padding { 6 } else { 4 }).max(1);
        let first = (self.selected + 1).saturating_sub(room);
        for (index, (name, meta)) in self.entries.iter().enumerate().skip(first).take(room) {
            let mark = if index == self.selected { "❯" } else { " " };
            let gap = " ".repeat(self.name_width.min(width).saturating_sub(wrap::cells(name)) + 3);
            rows.push(format!("  {mark} ✔ {name}{gap}{meta}"));
        }
        if padding {
            rows.push(String::new());
        }
        rows.push("  ↑/↓ to navigate · Esc to close".into());
        rows.iter().map(|row| view::cut(row, width)).collect()
    }
}

/// The panel in safe mode, which loads no skill to list
/// (fixtures/settings/safe-mode-120x40.json, skills).
fn safe_mode_rows(by: By, width: usize) -> Vec<String> {
    let way = by.way_out();
    let rows = [
        "▔".repeat(width),
        "  Skills".into(),
        String::new(),
        "  No skills yet".into(),
        format!("  Custom skills are off in safe mode · {way} to load them"),
        String::new(),
        "  Esc to close".into(),
    ];
    rows.iter().map(|row| view::cut(row, width)).collect()
}

// modules/chunk-0qyk3mjm.js Fae(Xrn(h,S)). Xrn and bAa (chunk-apeq4vjx.js)
// join nonempty name, description and whenToUse (the catalog has the first two).
// gc and M (chunk-qj361kxn.js) round JS string length divided by the fixture
// Model's 3 (chunk-48dbct1s.js tv). Fae, ir and Ff (chunk-k1v8mcjf.js)
// round to tens and abbreviate thousands.
fn estimate(text: &str) -> String {
    let tokens = (text.encode_utf16().count() + 1) / 3;
    if tokens < 20 {
        return "< 20".into();
    }
    let rounded = (tokens + 5) / 10 * 10;
    if rounded < 1000 {
        return format!("~{rounded}");
    }
    let tenths = (rounded + 50) / 100;
    format!("~{}.{}k", tenths / 10, tenths % 10).replace(".0", "")
}
