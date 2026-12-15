//! The /effort slider. Only Enter commits the provisional position.
use super::keys::Key;
use super::model_picker::{display, MAX_WARNING};
use super::wrap;

pub(super) struct Panel {
    levels: Vec<String>,
    initial: Option<usize>,
    position: usize,
}

pub(super) enum Decision {
    Cancel,
    Apply(String, Option<String>),
}

impl Panel {
    pub fn new(levels: Vec<String>, current: Option<&str>, default: Option<&str>) -> Self {
        let find = |level: &str| levels.iter().position(|v| v == level);
        let initial = current.and_then(find).or_else(|| default.and_then(find));
        Self {
            levels,
            initial,
            position: initial.unwrap_or(0),
        }
    }

    pub fn key(&mut self, key: Key) -> Option<Decision> {
        match key {
            Key::Left => self.position = self.position.saturating_sub(1),
            Key::Right if self.position + 1 < self.levels.len() => self.position += 1,
            Key::Esc => return Some(Decision::Cancel),
            Key::Enter => {
                let level = &self.levels[self.position];
                let notice = (self.initial != Some(self.position)).then(|| {
                    let (icon, _) = display(level);
                    format!("{icon}{level} · /effort")
                });
                return Some(Decision::Apply(level.clone(), notice));
            }
            _ => {}
        }
        None
    }

    pub fn rows(&self, width: usize) -> Vec<String> {
        // Without the Ultracode column the 42-cell track is centered by itself.
        // Space the stops between the centers of the two outer labels.
        let last = self.levels.len() - 1;
        let left = (self.levels[0].len() - 1) / 2;
        let right = self.levels[last].len() / 2;
        let spacing = self.levels.iter().map(String::len).max().unwrap() + 1;
        let track = 42.max(left + last * spacing + right + 1);
        let span = track - left - right - 1;
        let stop = |i: usize| {
            (i * span)
                .checked_div(last)
                .map_or(track / 2, |offset| left + offset)
        };
        let pad = " ".repeat(width.saturating_sub(track) / 2);
        let mut labels = String::new();
        for (i, level) in self.levels.iter().enumerate() {
            let label = display(level).1.to_ascii_lowercase();
            let start = stop(i) - (label.len() - 1) / 2;
            labels.push_str(&" ".repeat(start - labels.len()));
            labels.push_str(&label);
        }
        let marker = stop(self.position);
        let mut rows = vec![
            "▔".repeat(width),
            "  Effort".into(),
            String::new(),
            format!("{pad}Faster{}Smarter", " ".repeat(track - 13)),
            format!(
                "{pad}{}▲{}",
                "─".repeat(marker),
                "─".repeat(track - marker - 1)
            ),
            format!("{pad}{labels}"),
        ];
        if self.levels[self.position] == "max" {
            for line in wrap::words(MAX_WARNING, width) {
                let indent = width.saturating_sub(line.len()).div_ceil(2);
                rows.push(format!("{}{line}", " ".repeat(indent)));
            }
        }
        rows.push(String::new());
        rows.push("  ←/→ to adjust · Enter to use this session only · Esc to cancel".into());
        rows
    }
}
