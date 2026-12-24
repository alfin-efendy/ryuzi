//! The /model panel. All choices and effort values come from the caller.
use super::{
    combo_builder::{Action, Builder, Choices},
    keys::Key,
    option_clicks::Options,
    wrap,
};
use crate::adapters::input::combos::{self, Stale};
use crate::application::combo::Combo;

pub(super) const NOT_LOADED: &str = "Catalog not loaded · r to reload";
pub(super) const MAX_WARNING: &str = "May use excessive tokens resulting in long response times or overthinking. Use sparingly for the hardest tasks.";

#[derive(Clone, Default)]
pub(super) struct Model {
    pub heading: String,
    pub selector: Option<String>,
    pub label: String,
    pub description: String,
    pub blocked: bool,
    pub levels: Vec<String>,
    pub current: Option<String>,
    pub default: Option<String>,
}

pub(super) enum Decision {
    Cancel,
    Reload,
    Changed(Action),
    Choose {
        selector: String,
        effort: Option<String>,
        save: bool,
    },
}

pub(super) struct Picker {
    combos: Box<Choices>,
    builder: Option<Box<Builder>>,
    models: Vec<Model>,
    active: Option<usize>,
    focus: usize,
    adjusted: Option<String>,
    expanded: bool,
    filter: String,
    editing_filter: bool,
    pub loading: bool,
    pub message: Option<String>,
}

impl Picker {
    pub(super) fn on_list(&self) -> bool {
        self.builder.is_none() && !self.loading && !self.editing_filter
    }

    pub fn new(models: Vec<Model>, combos: Choices, active: Option<usize>) -> Self {
        let mut picker = Self {
            combos: Box::new(combos),
            builder: None,
            models,
            active,
            focus: active.unwrap_or(0),
            adjusted: None,
            expanded: false,
            filter: String::new(),
            editing_filter: false,
            loading: false,
            message: None,
        };
        picker.refocus();
        picker
    }

    fn matches(&self, model: &Model) -> bool {
        if self.filter.is_empty() {
            return true;
        }
        let query = self.filter.to_lowercase();
        model.label.to_lowercase().contains(&query)
            || model.heading.to_lowercase().contains(&query)
            || model
                .selector
                .as_ref()
                .is_some_and(|s| s.to_lowercase().contains(&query))
    }

    fn choices(&self) -> impl Iterator<Item = usize> + '_ {
        self.models
            .iter()
            .enumerate()
            .filter_map(|(i, m)| (m.selector.is_some() && self.matches(m)).then_some(i))
    }

    fn refocus(&mut self) {
        if !self.choices().any(|i| i == self.focus) {
            let first = self.choices().next();
            self.focus = first.unwrap_or(self.models.len());
        }
        self.expanded |= self.level() == Some("max");
    }

    pub fn focus_provider(&mut self, provider: &str) {
        let prefix = format!("{provider}::");
        if let Some(i) = self
            .models
            .iter()
            .position(|m| m.selector.as_ref().is_some_and(|s| s.starts_with(&prefix)))
        {
            self.focus = i;
            self.refocus();
        }
    }

    pub fn combo_changed(&mut self, action: Action, active: Option<&str>) {
        match action {
            Action::Stale(reason) => {
                self.message = Some(match reason {
                    Stale::Gone => "Combo no longer exists.".into(),
                    Stale::Changed => "Combo changed in another session. Open it again.".into(),
                });
            }
            Action::Saved(name) => {
                let selector = format!("combo::{name}");
                if let Some(index) = self
                    .models
                    .iter()
                    .position(|m| m.selector.as_ref() == Some(&selector))
                {
                    self.focus = index;
                }
            }
            Action::Removed(name) if active == Some(&name) => {
                self.message = Some(format!(
                    "Removed {name}. This Session keeps its route until you choose again."
                ));
            }
            _ => {}
        }
    }

    pub fn restore(&mut self, old: Self) {
        self.filter = old.filter;
        self.editing_filter = old.editing_filter;
        self.builder = old.builder;
        self.message = old.message;
        if let Some(row) = old.models.get(old.focus) {
            if let Some(i) = self.models.iter().position(|m| m.selector == row.selector) {
                self.focus = i;
                self.adjusted = old.adjusted;
            }
        }
        self.expanded |= old.expanded;
        self.refocus();
    }

    pub fn paste(&mut self, text: &str) {
        if let Some(builder) = &mut self.builder {
            return builder.paste(text);
        }
        if self.editing_filter {
            self.filter.extend(text.chars().filter(|c| !c.is_control()));
            self.refocus();
        }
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
        if let Some(builder) = &mut self.builder {
            match builder.key(key) {
                Action::Stay => {}
                Action::Back => self.builder = None,
                action => return Some(Decision::Changed(action)),
            }
            return None;
        }
        self.message = None;
        if self.editing_filter {
            let filter = &mut self.filter;
            match key.search_key() {
                Key::Esc => {
                    filter.clear();
                    self.editing_filter = false;
                }
                Key::Backspace => {
                    filter.pop();
                }
                Key::MetaBackspace => filter.truncate(super::draft::previous_word_start(filter)),
                Key::Char(c) if !c.is_control() => filter.push(c),
                // Keep the picker's Enter-to-save action. Modified Return goes
                // to search first (chunk-7efwbsvy.js Qs and pCr).
                Key::Enter if key == Key::Enter || filter.is_empty() => {
                    return self.navigate(Key::Enter)
                }
                Key::Enter if self.focus < self.models.len() => self.editing_filter = false,
                Key::Up | Key::Down | Key::Left | Key::Right => return self.navigate(key),
                _ => return None,
            }
            self.refocus();
            return None;
        }
        match key.folded_digit() {
            Key::Esc | Key::CtrlC => return Some(Decision::Cancel),
            Key::Char('/') => self.editing_filter = true,
            Key::Char('r') => return Some(Decision::Reload),
            Key::Char(c @ '1'..='9') => {
                let index = self.choices().nth(c as usize - '1' as usize)?;
                self.focus = index;
                return self.navigate(Key::Enter);
            }
            _ => return self.navigate(key),
        }
        None
    }

    // Use the definition checked by navigate, even if settings change during selection.
    pub fn combo(&self, name: &str) -> Option<&Combo> {
        self.combos.get(name)
    }

    fn navigate(&mut self, key: Key) -> Option<Decision> {
        let model = self.models.get(self.focus)?;
        if let Some(name) = model.selector.as_deref()?.strip_prefix("combo::") {
            if !name.is_empty() && matches!(key, Key::Enter | Key::Char('s' | 'e' | 'd')) {
                let Ok(saved) = combos::read() else {
                    self.message = Some("Could not read Combos. Check user settings.".into());
                    return None;
                };
                if let Some(reason) = Stale::check(self.combo(name)?, &saved) {
                    return Some(Decision::Changed(Action::Stale(reason)));
                }
            }
            match key {
                Key::Enter if name.is_empty() => {
                    self.builder = Some(Box::new(self.combos.open(name, false)))
                }
                Key::Char('e' | 'd') if !name.is_empty() => {
                    self.builder = Some(Box::new(self.combos.open(name, key == Key::Char('d'))))
                }
                Key::Enter | Key::Char('s') if model.blocked || name.is_empty() => return None,
                _ => {}
            }
            if self.builder.is_some() {
                return None;
            }
        }
        match key {
            Key::Up | Key::Down => {
                let choices: Vec<_> = self.choices().collect();
                let i = choices.iter().position(|&i| i == self.focus)?;
                let offset = if key == Key::Up { choices.len() - 1 } else { 1 };
                self.focus = choices[(i + offset) % choices.len()];
            }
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
            Key::Enter | Key::Char('s') => {
                return Some(Decision::Choose {
                    selector: model.selector.clone()?,
                    effort: self.adjustment().cloned(),
                    save: key == Key::Enter,
                })
            }
            _ => return None,
        }
        // Once Max makes room for its warning the panel keeps that height until closed.
        self.expanded |= self.level() == Some("max");
        None
    }

    /// Whether the Combo builder stands in the list's place.
    pub fn building(&self) -> bool {
        self.builder.is_some()
    }

    /// Gives the Model at `index` of the picker's Models the focus.
    pub fn focus_on(&mut self, index: usize) {
        self.focus = index;
    }

    pub fn rows(&self, width: usize, height: usize, plain_rule: bool) -> Vec<String> {
        self.rows_in(width, height, plain_rule, &mut Options::default())
    }

    /// [`rows`](Self::rows), recording in `options` the cells of each shown Model, by its place
    /// among the picker's Models: every row it wraps to
    /// (fixtures/terminal/dialog-option-clicks-120x40.json, the model cases).
    pub fn rows_in(
        &self,
        width: usize,
        height: usize,
        plain_rule: bool,
        options: &mut Options,
    ) -> Vec<String> {
        if let Some(builder) = &self.builder {
            return builder.rows(width, height);
        }
        let mut rows = vec![
            if plain_rule { "─" } else { "▔" }.repeat(width),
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
        }
        if self.loading {
            footer.push("  Reloading catalogs…".into());
        }
        if self.editing_filter {
            rows[3] = format!("  Filter  {}▏", self.filter);
            footer.push("  ↑/↓ to navigate · Enter to save · Esc to clear filter".into());
        } else {
            if !self.filter.is_empty() {
                rows[3] = format!("  Filter  {}", self.filter);
            }
            if let Some(message) = &self.message {
                footer.push(format!("  {message}"));
            }
            let max = if self.level() == Some("max") {
                " · Max is for this session only"
            } else {
                ""
            };
            let edit = if self
                .models
                .get(self.focus)
                .is_some_and(|m| m.heading == "Combos" && !m.description.is_empty())
            {
                " · e to edit · d to remove"
            } else {
                ""
            };
            footer.push(format!("  / to filter · r to reload catalogs{max}{edit}"));
            footer.push(
                "  ↑/↓ to navigate · s to use this session only · Enter to save · Esc to cancel"
                    .into(),
            );
        }
        let mut heading = "";
        let mut number = 0;
        let mut entries = Vec::new();
        let mut models = Vec::new();
        let mut focus = 0;
        for (i, model) in self
            .models
            .iter()
            .enumerate()
            .filter(|(_, m)| self.matches(m))
        {
            if heading != model.heading {
                heading = &model.heading;
                entries.push(format!("  {heading}"));
            }
            if model.selector.is_none() {
                if !self.loading || model.label != NOT_LOADED {
                    entries.push(format!("    {}", model.label));
                }
                continue;
            }
            if i == self.focus {
                focus = entries.len();
            }
            number += 1;
            let mark = if self.focus == i { "❯" } else { " " };
            let tick = if self.active == Some(i) { " ✔" } else { "" };
            let label = format!("  {mark} {number}. {}{tick}", model.label);
            let column = wrap::cells(&label) + 2;
            let start = entries.len();
            if column >= width || model.description.is_empty() {
                entries.extend(wrap::graphemes(&label, width.max(1)));
                if model.heading == "Combos" && !model.description.is_empty() {
                    entries.extend(wrap::words(&model.description, width));
                }
            } else {
                let mut prefix = format!("{label}  ");
                for part in wrap::words(&model.description, width - column) {
                    entries.push(format!("{prefix}{part}"));
                    prefix = " ".repeat(column);
                }
            }
            models.push((start..entries.len(), i));
        }
        if entries.is_empty() {
            entries.push("  No matches.".into());
        }
        let room = height.saturating_sub(rows.len() + footer.len() + 1).max(1);
        let first = focus
            .saturating_sub(room / 2)
            .min(entries.len().saturating_sub(room));
        for (entry, model) in models {
            let shown = entry.start.max(first)..entry.end.min(first.saturating_add(room));
            if !shown.is_empty() {
                let at = rows.len() + shown.start - first..rows.len() + shown.end - first;
                options.add_padded(at, width, 2, model);
            }
        }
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
