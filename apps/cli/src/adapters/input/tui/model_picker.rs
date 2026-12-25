//! The /model panel. All choices and effort values come from the caller.
use std::{cell::Cell, ops::Range};

use super::{
    combo_builder::{Action, Builder, Choices},
    keys::Key,
    option_clicks::Options,
    wrap,
};
use crate::adapters::input::combos::{self, Stale};
use crate::application::combo::Combo;

/// The options a click reads on the rows that page a long list.
pub(super) const MORE_ABOVE: usize = usize::MAX;
pub(super) const MORE_BELOW: usize = usize::MAX - 1;

/// The Models a list shows at once, at most (chunk-7efwbsvy.js `visibleOptionCount`;
/// fixtures/terminal/dialog-option-clicks-120x40.json, `modellong`).
const PAGE: usize = 10;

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
    /// The first shown Model, by its place among the listed ones. The list moves only when the
    /// focus leaves it or a click pages it, so a frame keeps where the last one stood.
    top: Cell<usize>,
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
            top: Cell::new(0),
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
        self.top = old.top;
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
        let (mut rows, footer) = self.frame(width, plain_rule);
        let list = self.list(width);
        let room = height.saturating_sub(rows.len() + footer.len() + 1).max(1);
        // Paging the whole panel by keys or the wheel shows every Model.
        let page = (height != usize::MAX && !list.fits(room)).then(|| {
            let page = list.page(self.top.get(), page_room(room, &rows));
            self.top.set(page.top);
            page
        });
        let (lines, above, below) = match &page {
            Some(page) => (page.lines.clone(), page.top, list.models.len() - page.end),
            None => (0..list.entries.len(), 0, 0),
        };
        if above > 0 {
            // The row above stands on the blank one over the list, unless the filter is there.
            if !rows[3].is_empty() {
                rows.push(String::new());
            }
            let at = rows.len() - 1;
            rows[at] = more(options, at, '↑', above, MORE_ABOVE);
        }
        for (entry, model) in &list.options {
            let shown = entry.start.max(lines.start)..entry.end.min(lines.end);
            if !shown.is_empty() {
                let at =
                    rows.len() + shown.start - lines.start..rows.len() + shown.end - lines.start;
                options.add_padded(at, width, 2, *model);
            }
        }
        rows.extend_from_slice(&list.entries[lines]);
        if page.is_some() {
            // With nothing below, the row keeps its line.
            let row = match below {
                0 => String::new(),
                hidden => more(options, rows.len(), '↓', hidden, MORE_BELOW),
            };
            rows.push(row);
        }
        rows.extend(footer);
        rows
    }

    /// Pages the list as a click on the row above it (`MORE_ABOVE`) or below it does, on a screen
    /// `width` columns wide and `height` rows high (chunk-yvcsrpsf.js `scroll-viewport`): the
    /// focus stays on a Model the new page shows, and else moves to its nearest one.
    pub fn page(&mut self, more: usize, width: usize, height: usize) {
        let (rows, footer) = self.frame(width, false);
        let list = self.list(width);
        let room = height.saturating_sub(rows.len() + footer.len() + 1).max(1);
        let room = page_room(room, &rows);
        // The frame that drew the clicked row left the page it stands on.
        let old = list.page(self.top.get(), room);
        let shown = (old.end - old.top).max(1);
        let top = if more == MORE_BELOW {
            (old.top + shown).min(list.last_top(room))
        } else {
            let mut top = old.top.saturating_sub(shown);
            // The page before reaches the first Model this one showed.
            while top < old.top && list.end(top, room) < old.top {
                top += 1;
            }
            top
        };
        let last = list.end(top, room).saturating_sub(1).max(top);
        let focus = list.focus.unwrap_or(list.models.len()).clamp(top, last);
        if let Some(&(_, model)) = list.models.get(focus) {
            self.focus = model;
        }
        self.top.set(top);
        self.message = None;
        self.expanded |= self.level() == Some("max");
    }

    /// The panel's rows above its list and below it.
    fn frame(&self, width: usize, plain_rule: bool) -> (Vec<String>, Vec<String>) {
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
        (rows, footer)
    }

    /// The list's rows at `width` columns, and the Models and options among them.
    fn list(&self, width: usize) -> List {
        let mut heading = "";
        let mut number = 0;
        let mut entries = Vec::new();
        let mut options = Vec::new();
        let mut models = Vec::new();
        let mut focus = None;
        let mut builder = false;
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
            // The row that opens the Combo builder is an option but no Model.
            let opens_builder = model.selector.as_deref() == Some("combo::");
            if i == self.focus {
                match opens_builder {
                    true => builder = true,
                    false => focus = Some(models.len()),
                }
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
            if !opens_builder {
                models.push((start..entries.len(), i));
            }
            options.push((start..entries.len(), i));
        }
        if entries.is_empty() {
            entries.push("  No matches.".into());
        }
        List {
            entries,
            options,
            models,
            focus,
            builder,
        }
    }
}

/// The rows of the list, and where its Models and options stand among them.
struct List {
    entries: Vec<String>,
    /// The rows of each option and its place among the picker's Models.
    options: Vec<(Range<usize>, usize)>,
    /// The options that are Models: all but the one that opens the Combo builder.
    models: Vec<(Range<usize>, usize)>,
    /// The focused Model's place in `models`.
    focus: Option<usize>,
    /// Whether the focus is on the Combo builder's row, after the last Model.
    builder: bool,
}

/// What a list that does not fit shows: the rows `lines`, holding the Models `top..end`.
struct Page {
    top: usize,
    end: usize,
    lines: Range<usize>,
}

impl List {
    fn fits(&self, room: usize) -> bool {
        self.models.len() <= PAGE && self.entries.len() <= room
    }

    /// The first row of the page that starts at the Model `top`: the headings and notes before
    /// a Model go with it.
    fn start(&self, top: usize) -> usize {
        let before = top.checked_sub(1).and_then(|i| self.models.get(i));
        before.map_or(0, |(rows, _)| rows.end)
    }

    /// The Model after the last one that fits `room` rows from `top`.
    fn end(&self, top: usize, room: usize) -> usize {
        let start = self.start(top);
        let fitting = (self.models.iter().skip(top).take(PAGE))
            .take_while(|(rows, _)| rows.end - start <= room)
            .count();
        // A Model taller than the room is shown cut.
        (top + fitting.max(1)).min(self.models.len())
    }

    /// The first Model of the last page.
    fn last_top(&self, room: usize) -> usize {
        let count = self.models.len();
        (0..count)
            .find(|&top| self.end(top, room) == count)
            .unwrap_or(0)
    }

    /// The page from `top`, moved as little as keeps the focus on it.
    fn page(&self, top: usize, room: usize) -> Page {
        let count = self.models.len();
        let mut top = top.min(self.last_top(room));
        if let Some(focus) = self.focus {
            top = top.min(focus);
            while focus >= self.end(top, room) {
                top += 1;
            }
        }
        if self.builder {
            // Its row follows the last Model: show the end of the list.
            top = self.last_top(room);
            while top + 1 < count && self.entries.len() - self.start(top) > room {
                top += 1;
            }
            let first = self.start(top).max(self.entries.len().saturating_sub(room));
            // No Model is shown where the rows after the last one take the whole room.
            top += (self.models[top..].iter())
                .take_while(|(rows, _)| rows.end <= first)
                .count();
            return Page {
                top,
                end: count,
                lines: first..self.entries.len(),
            };
        }
        let end = self.end(top, room);
        // The headings and notes over a Model leave it the rows it needs.
        let start = match self.models.get(top) {
            Some((rows, _)) => rows.end.saturating_sub(room).min(rows.start),
            None => 0,
        };
        let start = self.start(top).max(start);
        // What follows the last Model is shown as far as it fits.
        let last = match self.models.get(end.wrapping_sub(1)) {
            Some((rows, _)) if end < count => rows.end,
            _ => self.entries.len(),
        };
        Page {
            top,
            end,
            lines: start..last.min(start + room),
        }
    }
}

/// The rows a page of Models has in a list that does not fit `room` rows: the row below takes
/// one, and the row above one more when the filter stands on the blank one over the list.
fn page_room(room: usize, above: &[String]) -> usize {
    let taken = 1 + usize::from(!above[3].is_empty());
    room.saturating_sub(taken).max(1)
}

/// The row at `at` that counts `hidden` Models, recording the cells of its button: the words and
/// one column at each side (chunk-158yfgs5.js `mm`).
fn more(options: &mut Options, at: usize, arrow: char, hidden: usize, option: usize) -> String {
    let words = format!("{arrow} {hidden} more");
    options.add(at..at + 1, 3..5 + wrap::cells(&words), option);
    format!("    {words}")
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
