//! The /model panel. All choices and effort values come from the caller.
use super::{keys::Key, wrap};

pub(super) const MAX_WARNING: &str = "May use excessive tokens resulting in long response times or overthinking. Use sparingly for the hardest tasks.";

pub(super) struct Model {
    pub selector: String,
    pub label: String,
    pub description: String,
    pub levels: Vec<String>,
    pub current: Option<String>,
    pub default: Option<String>,
}

pub(super) enum Decision {
    Cancel,
    Choose(String, Option<String>),
}

pub(super) struct Picker {
    models: Vec<Model>,
    active: Option<usize>,
    focus: usize,
    adjusted: Option<String>,
    expanded: bool,
}

impl Picker {
    pub fn new(models: Vec<Model>, active: Option<usize>) -> Self {
        let focus = active.unwrap_or(0);
        let mut picker = Self {
            models,
            active,
            focus,
            adjusted: None,
            expanded: false,
        };
        picker.expanded = picker.level() == Some("max");
        picker
    }

    fn adjustment(&self) -> Option<&String> {
        let model = self.models.get(self.focus)?;
        self.adjusted
            .as_ref()
            .filter(|level| model.levels.contains(level))
    }

    fn level(&self) -> Option<&str> {
        let model = self.models.get(self.focus)?;
        self.adjustment()
            .or(model.current.as_ref())
            .map(String::as_str)
    }

    pub fn key(&mut self, key: Key) -> Option<Decision> {
        if key == Key::Esc {
            return Some(Decision::Cancel);
        }
        let model = self.models.get(self.focus)?;
        let count = self.models.len();
        match key {
            Key::Up => self.focus = (self.focus + count - 1) % count,
            Key::Down => self.focus = (self.focus + 1) % count,
            Key::Left | Key::Right => {
                let index = self
                    .level()
                    .and_then(|level| model.levels.iter().position(|v| v == level));
                let next = match (index, key) {
                    (None, _) => 0,
                    (Some(i), Key::Left) => i.saturating_sub(1),
                    (Some(i), _) => i + 1,
                };
                if Some(next) != index {
                    self.adjusted = Some(model.levels.get(next)?.clone());
                }
            }
            Key::Enter => {
                return Some(Decision::Choose(
                    model.selector.clone(),
                    self.adjustment().cloned(),
                ))
            }
            _ => return None,
        }
        // Once Max makes room for its warning the panel keeps that height until closed.
        self.expanded |= self.level() == Some("max");
        None
    }

    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let mut rows = vec![
            "▔".repeat(width),
            "  Select model".into(),
            "  Your pick is the default for new sessions. For other models, use --model.".into(),
            String::new(),
        ];
        let mut footer = vec![String::new()];
        if let Some(model) = self.models.get(self.focus) {
            if !model.levels.is_empty() {
                let level = self.level();
                let mut line = match level {
                    Some(level) => {
                        let (icon, label) = display(level);
                        format!("  {icon}{label} effort")
                    }
                    None => "  Effort".into(),
                };
                if level.is_some() && level == model.default.as_deref() {
                    line.push_str(" (default)");
                }
                footer.push(format!("{line} ←/→ to adjust"));
                if self.expanded {
                    footer.push(if level == Some("max") {
                        format!("  {MAX_WARNING}")
                    } else {
                        String::new()
                    });
                }
                footer.push(String::new());
            }
            footer.push("  ↑/↓ to navigate · Enter to save · Esc to cancel".into());
        } else {
            rows.push("  No models listed.".into());
            footer.push("  Esc to cancel".into());
        }

        let labels: Vec<_> = self
            .models
            .iter()
            .enumerate()
            .map(|(i, model)| {
                let mark = if self.focus == i { "❯" } else { " " };
                let tick = if self.active == Some(i) { " ✔" } else { "" };
                format!("  {mark} {}. {}{tick}", i + 1, model.label)
            })
            .collect();
        let column = labels.iter().map(|s| wrap::cells(s)).max().unwrap_or(0) + 2;
        let mut entries = Vec::new();
        let mut focus = 0;
        for (i, (mut label, model)) in labels.into_iter().zip(&self.models).enumerate() {
            if i == self.focus {
                focus = entries.len();
            }
            if column >= width || model.description.is_empty() {
                entries.push(label);
                continue;
            }
            label.push_str(&" ".repeat(column - wrap::cells(&label)));
            for part in wrap::words(&model.description, width - column) {
                entries.push(format!("{label}{part}"));
                label = " ".repeat(column);
            }
        }
        let room = height.saturating_sub(rows.len() + footer.len() + 1).max(1);
        let first = focus
            .saturating_sub(room / 2)
            .min(entries.len().saturating_sub(room));
        rows.extend(entries.into_iter().skip(first).take(room));
        rows.extend(footer);
        rows
    }
}

pub(super) fn display(level: &str) -> (&'static str, &str) {
    match level {
        "low" => ("○ ", "Low"),
        "medium" => ("◐ ", "Medium"),
        "high" => ("● ", "High"),
        "xhigh" => ("◉ ", "xHigh"),
        "max" => ("◈ ", "Max"),
        other => ("", other),
    }
}

/// The effort notice after `/effort`, after the model picker and at launch.
pub(super) fn notice(level: &str) -> String {
    let (icon, _) = display(level);
    format!("{icon}{level} · /effort")
}
