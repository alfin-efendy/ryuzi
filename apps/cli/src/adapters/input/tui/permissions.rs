//! The /permissions panel and the /add-dir dialogs, drawn in the composer's place
//! (fixtures/settings/permissions-panel-120x40.json, permissions-panel-flows-120x40.json and
//! add-dir-120x40-and-print.json), in the comparator's words with Ryuzi's name and project
//! directory (ADR 0001, ADR 0005), re-wrapped by ADR 0003's rule. A Ryuzi session is always in
//! the comparator's auto-mode-unavailable state (ADR 0025, ADR 0041): the tab row has no Auto mode
//! tab, and Allow's description is that state's (evidence 1584c57c-c06a-4cd3-a62a-4ed1bdb9b278).

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::keys::Key;
use super::option_clicks::{Clicked, Options, SETTLE};
use super::view::{shown_workspace, PRODUCT};
use super::wrap;
use crate::application::policy::{Editor, NotSaved};
use crate::application::tools::{Folder, TOOLS};
use crate::domain::permission::{Kind, McpServer, Rule, Source};

/// The Session as the panel reads it.
pub trait View {
    /// The `kind` rules in effect, each with its source.
    fn rules(&self, kind: Kind) -> Vec<(Rule, Source)>;
    fn mcp_server(&self, _name: &str) -> Option<McpServer<'static>> {
        None
    }
    /// The working directories, the project root first.
    fn working(&self) -> Vec<PathBuf>;
    /// What a typed path names.
    fn folder(&self, entry: &str) -> Folder;
    /// The home directory, which a settings file's path is shown from.
    fn home(&self) -> Option<PathBuf>;
}

/// The Session as the panel changes it: each change applies at once, then is saved where it
/// belongs, and says where it could not be saved.
pub trait Host: View {
    /// Matching directories for the path form, as absolute paths.
    fn directory_completions(&self, entry: &str) -> Vec<PathBuf>;
    /// Applies a `kind` rule from `source` and saves it in the file of `source`, if it has one.
    fn add_rule(&mut self, kind: Kind, rule: &Rule, source: Source) -> Result<(), NotSaved>;
    /// Stops applying a `kind` rule and removes it from the file of `source`, if it has one.
    fn delete_rule(&mut self, kind: Kind, rule: &Rule, source: Source) -> Result<(), NotSaved>;
    /// Makes `folder` a working directory of the Session.
    fn add_directory(&mut self, folder: &Path);
    /// Saves `folder` in the local settings file.
    fn remember_directory(&mut self, folder: &Path) -> Result<(), NotSaved>;
    /// Removes `folder` from the Session's working directories.
    fn remove_directory(&mut self, folder: &Path);
}

impl View for Editor {
    fn mcp_server(&self, name: &str) -> Option<McpServer<'static>> {
        Editor::mcp_server(self, name)
    }

    fn rules(&self, kind: Kind) -> Vec<(Rule, Source)> {
        Editor::rules(self, kind)
    }

    fn working(&self) -> Vec<PathBuf> {
        Editor::working(self)
    }

    fn folder(&self, entry: &str) -> Folder {
        Editor::folder(self, entry)
    }

    fn home(&self) -> Option<PathBuf> {
        Editor::home(self)
    }
}

/// The panel's tabs, in the comparator's order without its Auto mode tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Recent,
    Rules(Kind),
    Workspace,
}

const TABS: [Tab; 5] = [
    Tab::Recent,
    Tab::Rules(Kind::Allow),
    Tab::Rules(Kind::Ask),
    Tab::Rules(Kind::Deny),
    Tab::Workspace,
];

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Recent => "Recently blocked",
            Tab::Rules(Kind::Allow) => "Allow",
            Tab::Rules(Kind::Ask) => "Ask",
            Tab::Rules(Kind::Deny) => "Deny",
            Tab::Workspace => "Workspace",
        }
    }
}

/// Where the keys go on a tab's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    /// The search field, the tab row's focus (the first state of the panel, also on tabs without
    /// a search): `searching` once text was typed or '/' was pressed.
    Field {
        searching: bool,
    },
    List,
}

/// What the panel shows besides the tab's list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    List,
    /// The rule form, with the error its last Enter earned until the input changes.
    AddRule {
        input: String,
        error: Option<String>,
    },
    Destination {
        rule: Rule,
        focus: usize,
    },
    Delete {
        rule: Rule,
        source: Source,
        focus: usize,
    },
    AddDirectory(DirectoryForm),
    Trust {
        folder: PathBuf,
        focus: usize,
    },
    Remove {
        folder: PathBuf,
        focus: usize,
    },
}

/// The destinations a new rule can be saved in, in the comparator's order, with their labels.
const DESTINATIONS: [(Source, &str, &str); 3] = [
    (
        Source::Local,
        "Project settings (local)",
        r"Saved in .ryuzi\settings.local.json",
    ),
    (
        Source::Project,
        "Project settings",
        r"Checked in at .ryuzi\settings.json",
    ),
    (
        Source::User,
        "User settings",
        "Saved in ~/.ryuzi/settings.json",
    ),
];

const UPPER_RULE: char = '▔';
const DIRECTORY_PLACEHOLDER: &str = "../other-project";
/// The panel's question that trusts a directory takes no click this long (chunk-5evxgd5d.js `Fpe`;
/// fixtures/terminal/permissions-answer-clicks-120x40.json, the t-at cases).
const TRUST_SETTLE: Duration = Duration::from_millis(500);

/// The /permissions panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permissions {
    tab: usize,
    focus: Focus,
    query: String,
    /// The marked item of the tab's list as shown.
    selected: usize,
    step: Step,
    /// A result row for each change made, in order.
    changes: Vec<String>,
}

impl Default for Permissions {
    fn default() -> Permissions {
        Permissions::new()
    }
}

impl Permissions {
    pub(super) fn editing(&self) -> bool {
        matches!(self.step, Step::AddRule { .. } | Step::AddDirectory(_))
    }

    pub(super) fn dismissal(&self) -> Option<super::cancellation::Dismiss> {
        use super::cancellation::Dismiss::*;
        match self.step {
            Step::List => Some(Close),
            Step::Destination { .. } | Step::Delete { .. } | Step::Remove { .. } => Some(Cancel),
            _ => None,
        }
    }

    /// The panel as /permissions opens it: on Allow, focus in its search field.
    pub fn new() -> Permissions {
        Permissions {
            tab: 1,
            focus: Focus::Field { searching: false },
            query: String::new(),
            selected: 0,
            step: Step::List,
            changes: Vec::new(),
        }
    }

    fn tab(&self) -> Tab {
        TABS[self.tab]
    }

    /// The items of the tab's list as shown: on a rules tab 'Add a new rule…' and its rules
    /// sorted by their text in lower case, as the comparator sorts them (static reading of its
    /// bundle, chunk-tghfrfc6.js; it compares with the locale's order, which for the measured
    /// rules is this one), or the rules that hold the search text; on Workspace 'Add directory…'
    /// and the working directories besides the project root.
    fn items(&self, host: &dyn View) -> Vec<Item> {
        match self.tab() {
            Tab::Recent => Vec::new(),
            Tab::Rules(kind) => {
                let mut rules = host.rules(kind);
                rules.sort_by_cached_key(|(rule, _)| rule.text().to_lowercase());
                let query = self.query.to_lowercase();
                let found = rules
                    .into_iter()
                    .filter(|(rule, _)| rule.text().to_lowercase().contains(&query))
                    .map(|(rule, source)| Item::Rule(rule, source));
                match self.query.is_empty() {
                    true => std::iter::once(Item::AddRule).chain(found).collect(),
                    false => found.collect(),
                }
            }
            Tab::Workspace => std::iter::once(Item::AddDirectory)
                .chain(host.working().into_iter().skip(1).map(Item::Folder))
                .collect(),
        }
    }

    /// Takes `key`; the result rows when the panel closes.
    pub fn key(&mut self, key: Key, host: &mut dyn Host) -> Option<Vec<String>> {
        let kind = match self.tab() {
            Tab::Rules(kind) => kind,
            _ => Kind::Allow,
        };
        match std::mem::replace(&mut self.step, Step::List) {
            Step::List => return self.list_key(key, host),
            Step::AddRule { mut input, error } => match key {
                Key::Char(c) => {
                    input.push(c);
                    self.step = Step::AddRule { input, error: None };
                }
                Key::Backspace => {
                    input.pop();
                    self.step = Step::AddRule { input, error: None };
                }
                Key::Enter => match validated(&input, kind) {
                    Ok(rule) => self.step = Step::Destination { rule, focus: 0 },
                    Err(error) => {
                        self.step = Step::AddRule {
                            input,
                            error: Some(error),
                        }
                    }
                },
                Key::Esc => self.back_to_list(0),
                _ => self.step = Step::AddRule { input, error },
            },
            Step::Destination { rule, focus } => match key {
                Key::Up => {
                    self.step = Step::Destination {
                        rule,
                        focus: focus.saturating_sub(1),
                    }
                }
                Key::Down => {
                    self.step = Step::Destination {
                        rule,
                        focus: (focus + 1).min(DESTINATIONS.len() - 1),
                    }
                }
                Key::Enter => {
                    let (source, _, _) = DESTINATIONS[focus];
                    let saved = host.add_rule(kind, &rule, source);
                    self.changes
                        .push(format!("Added {} rule {}", kind.name(), rule.text()));
                    if let Some(rows) = rule_warning(host, kind, &rule, source) {
                        self.changes.extend(rows);
                    }
                    let home = host.home();
                    let warning = |error: NotSaved| not_saved(&error, home.as_deref());
                    self.changes.extend(saved.err().map(warning));
                    self.back_to_list(0);
                }
                Key::Esc => self.back_to_list(0),
                _ => self.step = Step::Destination { rule, focus },
            },
            Step::Delete {
                rule,
                source,
                focus,
            } => match key {
                Key::Up | Key::Down => {
                    let focus = usize::from(key == Key::Down);
                    self.step = Step::Delete {
                        rule,
                        source,
                        focus,
                    };
                }
                Key::Enter if focus == 0 => {
                    let saved = host.delete_rule(kind, &rule, source);
                    self.changes
                        .push(format!("Deleted {} rule {}", kind.name(), rule.text()));
                    let home = host.home();
                    let warning = |error: NotSaved| not_saved(&error, home.as_deref());
                    self.changes.extend(saved.err().map(warning));
                    let last = self.items(host).len().saturating_sub(1);
                    self.back_to_list(self.selected.min(last));
                }
                Key::Enter | Key::Esc => self.back_to_list(0),
                _ => {
                    self.step = Step::Delete {
                        rule,
                        source,
                        focus,
                    }
                }
            },
            Step::AddDirectory(_) if key == Key::Esc => self.back_to_list(0),
            Step::AddDirectory(mut form) => {
                self.step = match form.key(key, host) {
                    Some(folder) => Step::Trust { folder, focus: 0 },
                    None => Step::AddDirectory(form),
                };
            }
            Step::Trust { folder, focus } => match key {
                Key::Up | Key::Down => {
                    self.step = Step::Trust {
                        folder,
                        focus: usize::from(key == Key::Down),
                    }
                }
                Key::Enter if focus == 1 => {
                    host.add_directory(&folder);
                    self.changes.push(format!(
                        "Added directory {} to workspace for this session",
                        folder.display()
                    ));
                    self.back_to_list(0);
                }
                Key::Enter | Key::Esc => self.back_to_list(0),
                _ => self.step = Step::Trust { folder, focus },
            },
            Step::Remove { folder, focus } => match key {
                Key::Up | Key::Down => {
                    self.step = Step::Remove {
                        folder,
                        focus: usize::from(key == Key::Down),
                    }
                }
                Key::Enter if focus == 0 => {
                    host.remove_directory(&folder);
                    self.changes.push(format!(
                        "Removed directory {} from workspace",
                        folder.display()
                    ));
                    self.back_to_list(0);
                }
                // The tab marks the folder it asked about for as long as it lists it
                // (chunk-tghfrfc6.js; fixtures/terminal/permissions-answer-clicks-120x40.json,
                // r-yes-enter and r-no-enter).
                Key::Enter | Key::Esc => self.back_to_list(self.selected),
                _ => self.step = Step::Remove { folder, focus },
            },
        }
        None
    }

    /// Returns to the tab's list, focused, with `selected` marked.
    fn back_to_list(&mut self, selected: usize) {
        self.step = Step::List;
        self.focus = Focus::List;
        self.selected = selected;
    }

    /// Goes to the tab `by` places on, wrapping, with its first item marked. The focus stays
    /// where it was, in the tab row's search field or in the list, as the comparator's tabs keep
    /// it (evidence aee0dd99-94c1-454d-9b45-46b9230430c2, c-tabs: Right from a focused Allow list
    /// opens Ask with its list focused), except that it returns to the field when it leaves
    /// Recently blocked, whose empty text hands the focus to the tab row (c-tabs, rb-left and
    /// allow-right; static reading of its bundle, chunk-tghfrfc6.js).
    fn switch(&mut self, by: usize) {
        if self.tab() == Tab::Recent || self.focus != Focus::List {
            self.focus = Focus::Field { searching: false };
        }
        self.tab = (self.tab + by) % TABS.len();
        self.query.clear();
        self.selected = 0;
    }

    /// A key on the tab's list or in its search field.
    fn list_key(&mut self, key: Key, host: &dyn View) -> Option<Vec<String>> {
        let items = self.items(host);
        let searches = matches!(self.tab(), Tab::Rules(_));
        let key = if self.focus == (Focus::Field { searching: true }) {
            key.search_key()
        } else {
            key
        };
        match (self.focus, key) {
            (_, Key::Tab | Key::Right) if self.switches() => self.switch(1),
            (_, Key::Left) if self.switches() => self.switch(TABS.len() - 1),
            (Focus::Field { searching }, Key::Esc) => {
                if !self.query.is_empty() {
                    // The focused rule stays focused in the whole list.
                    let focused = items.get(self.selected).cloned();
                    self.query.clear();
                    let all = self.items(host);
                    self.selected = focused
                        .and_then(|item| all.iter().position(|known| *known == item))
                        .unwrap_or(0);
                } else if searching {
                    self.focus = Focus::List;
                } else {
                    return Some(std::mem::take(&mut self.changes));
                }
            }
            (Focus::Field { searching: true }, Key::Enter) => self.focus = Focus::List,
            (Focus::Field { .. }, Key::Down) if !items.is_empty() => {
                self.focus = Focus::List;
                self.selected = self.selected.min(items.len() - 1);
            }
            (Focus::Field { .. }, Key::Char('/')) if searches && self.query.is_empty() => {
                self.focus = Focus::Field { searching: true };
            }
            (Focus::Field { .. }, Key::Char(c)) if searches => {
                self.query.push(c);
                self.focus = Focus::Field { searching: true };
                self.selected = 0;
            }
            (Focus::Field { .. }, Key::Backspace) if searches => {
                self.query.pop();
                self.selected = 0;
            }
            (Focus::Field { .. }, Key::MetaBackspace) if searches => {
                self.query
                    .truncate(super::draft::previous_word_start(&self.query));
                self.selected = 0;
            }
            (Focus::List, Key::Up) => self.selected = self.selected.saturating_sub(1),
            (Focus::List, Key::Down) => {
                self.selected = (self.selected + 1).min(items.len().saturating_sub(1))
            }
            (Focus::List, Key::Char('/')) if searches => {
                self.focus = Focus::Field { searching: true };
            }
            (Focus::List, Key::Enter) => match items.get(self.selected).cloned() {
                Some(Item::AddRule) => {
                    self.step = Step::AddRule {
                        input: String::new(),
                        error: None,
                    }
                }
                Some(Item::Rule(rule, source)) => {
                    self.step = Step::Delete {
                        rule,
                        source,
                        focus: 1,
                    }
                }
                Some(Item::AddDirectory) => {
                    self.step = Step::AddDirectory(DirectoryForm::default())
                }
                Some(Item::Folder(folder)) => self.step = Step::Remove { folder, focus: 1 },
                None => {}
            },
            (_, Key::Esc | Key::CtrlC) => return Some(std::mem::take(&mut self.changes)),
            _ => {}
        }
        None
    }

    /// Whether Left, Right and Tab switch tabs: not while a search is typed.
    fn switches(&self) -> bool {
        self.focus == Focus::List || self.focus == Focus::Field { searching: false }
    }

    /// Which question with answers to click is shown.
    pub fn question(&self) -> Option<usize> {
        match self.step {
            Step::Destination { .. } => Some(0),
            Step::Delete { .. } => Some(1),
            Step::Trust { .. } => Some(2),
            Step::Remove { .. } => Some(3),
            Step::List | Step::AddRule { .. } | Step::AddDirectory(_) => None,
        }
    }

    /// Whether the question that trusts a directory is open.
    pub fn trusting(&self) -> bool {
        matches!(self.step, Step::Trust { .. })
    }

    /// Whether the question that deletes a rule or removes a directory is open.
    pub fn confirming(&self) -> bool {
        matches!(self.step, Step::Delete { .. } | Step::Remove { .. })
    }

    /// How long after its first frame the shown question takes no click, and what such a click is.
    pub fn settle(&self) -> (Duration, Clicked) {
        match self.step {
            // Its answers are disabled for that time and leave the click alone, which then counts
            // towards a double click (chunk-mj5w9p1s.js `Ba`).
            Step::Trust { .. } => (TRUST_SETTLE, Clicked::Nothing),
            _ => (SETTLE, Clicked::Stray),
        }
    }

    pub fn focus_on(&mut self, option: usize) {
        match &mut self.step {
            Step::Destination { focus, .. }
            | Step::Delete { focus, .. }
            | Step::Trust { focus, .. }
            | Step::Remove { focus, .. } => *focus = option,
            Step::List | Step::AddRule { .. } | Step::AddDirectory(_) => {}
        }
    }

    /// The panel's rows on a screen `width` columns wide, from its rule to its footer.
    pub fn rows(&self, width: usize, host: &dyn View) -> Vec<String> {
        self.rows_in(width, host, &mut Options::default())
    }

    /// The panel's rows, and in `options` the cells of the shown question's answers.
    pub fn rows_in(&self, width: usize, host: &dyn View, options: &mut Options) -> Vec<String> {
        let mut rows = vec![UPPER_RULE.to_string().repeat(width)];
        let kind = match self.tab() {
            Tab::Rules(kind) => kind,
            _ => Kind::Allow,
        };
        match &self.step {
            Step::List => rows.extend(self.list_rows(width, host)),
            Step::AddRule { input, error } => {
                rows.extend([
                    format!("  Add {} permission rule", kind.name()),
                    String::new(),
                ]);
                rows.extend(indented(
                    "Permission rules are a tool name, optionally followed by a specifier in \
                     parentheses.",
                    width,
                    2,
                ));
                rows.extend([String::new(), "  Rule".to_owned(), format!("  > {input}")]);
                match error {
                    Some(error) => rows.extend(error_rows(error, width)),
                    None => rows.push("  e.g., WebFetch or Bash(ls *)".to_owned()),
                }
                rows.extend([
                    String::new(),
                    "  Enter to continue · Esc to cancel".to_owned(),
                ]);
            }
            Step::Destination { rule, focus } => {
                rows.extend([
                    format!("  Add {} permission rule", kind.name()),
                    String::new(),
                    format!("    {}", rule.text()),
                ]);
                rows.extend(description(rule).map(|text| format!("    {text}")));
                rows.extend([
                    String::new(),
                    "  Where should this rule be saved?".to_owned(),
                ]);
                let label = DESTINATIONS.iter().map(|(_, label, _)| label.len()).max();
                for (index, (_, name, file)) in DESTINATIONS.iter().enumerate() {
                    let pad = label.unwrap_or(0) + 2;
                    let row = format!(
                        "  {} {}. {name:<pad$}{file}",
                        marker(index == *focus),
                        index + 1
                    );
                    options.draw(&mut rows, row, width, 2, index);
                }
                rows.extend([
                    String::new(),
                    "  ↑/↓ to navigate · Enter to select · Esc to cancel".to_owned(),
                ]);
            }
            Step::Delete {
                rule,
                source,
                focus,
            } => {
                rows.extend([
                    format!("  Delete {} rule?", kind.name()),
                    String::new(),
                    format!("    {}", rule.text()),
                ]);
                rows.extend(description(rule).map(|text| format!("    {text}")));
                rows.extend([
                    format!("    {}", source_line(*source)),
                    String::new(),
                    format!("  {PRODUCT} stops applying this rule."),
                ]);
                yes_no(&mut rows, width, *focus, "Yes, delete", options);
            }
            Step::AddDirectory(form) => rows.extend(directory_form(width, form)),
            Step::Trust { folder, focus } => {
                trust_question(&mut rows, width, folder, *focus, options);
            }
            Step::Remove { folder, focus } => {
                rows.extend([
                    "  Remove directory from workspace?".to_owned(),
                    String::new(),
                    format!("    {}", folder.display()),
                    String::new(),
                    format!("  {PRODUCT} will no longer have access to files in this directory."),
                ]);
                yes_no(&mut rows, width, *focus, "Yes, remove", options);
            }
        }
        #[cfg(test)]
        if self.question().is_some() {
            super::option_clicks::row_below(&mut rows);
        }
        rows
    }

    /// A tab's rows below the rule: the tab row, its description and its list or text.
    fn list_rows(&self, width: usize, host: &dyn View) -> Vec<String> {
        let (tabs, _) = tab_row();
        let mut rows = vec![tabs, String::new()];
        let items = self.items(host);
        let mark = |rows: &mut Vec<String>| {
            for (index, item) in items.iter().enumerate() {
                rows.push(format!(
                    "  {} {}",
                    marker(index == self.selected),
                    item.text()
                ));
            }
        };
        let footer = match self.tab() {
            Tab::Recent => {
                rows.push(
                    "  No recent blocks. Commands auto mode blocks will appear here.".to_owned(),
                );
                "←/→ to switch · Esc to close".to_owned()
            }
            Tab::Rules(kind) => {
                rows.extend(indented(&rules_description(kind), width, 2));
                rows.push(String::new());
                let search = match self.query.is_empty() {
                    true => "type to search",
                    false => &self.query,
                };
                rows.extend([format!("  ⌕ {search}"), String::new()]);
                mark(&mut rows);
                match self.focus {
                    // A search no rule matches says so (evidence
                    // 2536c73b-9e09-4414-b880-6b397057026d).
                    Focus::Field { .. } if !self.query.is_empty() && items.is_empty() => {
                        rows.push(format!("  No rules match \"{}\"", self.query));
                        "Esc to clear".to_owned()
                    }
                    Focus::Field { .. } if !self.query.is_empty() => {
                        "↓ to navigate · Esc to clear".to_owned()
                    }
                    Focus::Field { searching: true } => "↓ to navigate · Esc to go back".to_owned(),
                    Focus::Field { searching: false } => {
                        "↓ to navigate · ←/→ to switch · / to search · Esc to close".to_owned()
                    }
                    Focus::List => format!(
                        "{}←/→ to switch · / to search · Enter to select · Esc to close",
                        navigate(items.len())
                    ),
                }
            }
            Tab::Workspace => {
                let description = format!(
                    "{PRODUCT} can read files in the workspace, and make edits when auto-accept \
                     edits is on."
                );
                rows.extend(indented(&description, width, 2));
                rows.push(String::new());
                let working = host.working();
                let root = working.first().map(|root| root.display().to_string());
                rows.extend([
                    format!("  Started in:  {}", root.unwrap_or_default()),
                    String::new(),
                ]);
                mark(&mut rows);
                match self.focus {
                    Focus::Field { .. } => {
                        "↓ to navigate · ←/→ to switch · Esc to close".to_owned()
                    }
                    Focus::List => format!(
                        "{}←/→ to switch · Enter to select · Esc to close",
                        navigate(items.len())
                    ),
                }
            }
        };
        rows.extend([String::new(), format!("  {footer}")]);
        rows
    }

    /// The cursor cell the panel draws, as its row from the panel's first and its column: after
    /// the text typed in a rule or directory form, and in the search field while it takes text
    /// (evidence 2536c73b-9e09-4414-b880-6b397057026d).
    pub fn cursor(&self, width: usize, host: &dyn View) -> Option<(usize, usize)> {
        let (field, typed) = match &self.step {
            Step::List if self.focus == (Focus::Field { searching: true }) => ("  ⌕ ", &self.query),
            Step::List => return None,
            Step::AddRule { input, .. } => ("  > ", input),
            Step::AddDirectory(form) => ("  > ", &form.input),
            _ => return None,
        };
        field_cursor(&self.rows(width, host), field, typed)
    }

    /// The cells of the active tab, drawn in inverse video, as (row, first column, cells) from
    /// the panel's first row.
    pub fn inverse(&self) -> Option<(usize, usize, usize)> {
        if self.step != Step::List {
            return None;
        }
        let (_, spans) = tab_row();
        let (column, cells) = spans[self.tab];
        Some((1, column, cells))
    }
}

/// An item of a tab's list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    AddRule,
    Rule(Rule, Source),
    AddDirectory,
    Folder(PathBuf),
}

impl Item {
    fn text(&self) -> String {
        match self {
            Item::AddRule => "Add a new rule…".to_owned(),
            Item::Rule(rule, _) => rule.text(),
            Item::AddDirectory => "Add directory…".to_owned(),
            Item::Folder(folder) => folder.display().to_string(),
        }
    }
}

/// The cell after `typed` in the row of `rows` that starts with `field`.
fn field_cursor(rows: &[String], field: &str, typed: &str) -> Option<(usize, usize)> {
    let row = rows.iter().position(|row| row.starts_with(field))?;
    Some((row, wrap::cells(field) + wrap::cells(typed)))
}

/// The tab row, and each tab's first column and cells, its label with a space on each side.
fn tab_row() -> (String, Vec<(usize, usize)>) {
    let mut row = "  Permissions ".to_owned();
    let mut spans = Vec::new();
    for (index, tab) in TABS.iter().enumerate() {
        if index > 0 {
            row.push(' ');
        }
        let label = format!(" {} ", tab.label());
        spans.push((row.chars().count(), label.chars().count()));
        row.push_str(&label);
    }
    (row.trim_end().to_owned(), spans)
}

fn rules_description(kind: Kind) -> String {
    match kind {
        Kind::Allow => format!("{PRODUCT} won't ask before using allowed tools."),
        Kind::Ask => {
            format!("{PRODUCT} will always ask for confirmation before using these tools.")
        }
        Kind::Deny => format!("{PRODUCT} will always reject requests to use denied tools."),
    }
}

/// The file tools an allow rule may give empty parentheses or `(*)`, which mean the tool alone
/// (static reading of the comparator's bundle, chunk-aybx9gr0.js).
const FILE_TOOLS: [&str; 5] = ["Read", "Edit", "Write", "Glob", "Grep"];

/// The `kind` rule `input` names, or why it is not one, in the comparator's words: a rule is
/// required, and must not be malformed, have empty parentheses (unless an allow rule of a file
/// tool), a tool name in lower case or an empty prefix before `:*` (the malformed rule measured,
/// fixtures/settings/permissions-panel-120x40.json; the rest by static reading of its bundle,
/// chunk-1xv6egbk.js, chunk-tghfrfc6.js and chunk-w5hzhzjk.js).
fn validated(input: &str, kind: Kind) -> Result<Rule, String> {
    let text = input.trim();
    if text.is_empty() {
        return Err("Rule is required".to_owned());
    }
    let call = text
        .split_once('(')
        .and_then(|(tool, rest)| Some((tool.trim(), rest.strip_suffix(')')?)));
    if let Some((tool, "")) = call {
        if tool.is_empty() {
            return Err(
                "Empty parentheses with no tool name. Specify a tool name before the parentheses"
                    .to_owned(),
            );
        }
        if kind != Kind::Allow || !FILE_TOOLS.contains(&tool) {
            return Err(format!(
                "Empty parentheses. Either specify a pattern or use just \"{tool}\" without \
                 parentheses"
            ));
        }
    }
    let Some(rule) = Rule::parse(text).filter(|rule| rule.valid_for(kind)) else {
        return Err(
            "Malformed Tool(content) rule. Rules take the form Tool or Tool(content) and \
                    must end at the closing \")\"; parentheses inside the content are literal"
                .to_owned(),
        );
    };
    if !rule.tool.contains('_') && rule.tool.starts_with(|c: char| c.is_lowercase()) {
        let capital = |text: &str| {
            let mut chars = text.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        };
        let known = TOOLS.iter().any(|tool| tool.name == capital(text));
        let suggestion = match known {
            true => format!("Use \"{}\"", capital(&rule.tool)),
            false => "Use a rule like Bash(ls *) or Edit(src/**)".to_owned(),
        };
        return Err(format!(
            "Tool names must start with uppercase. {suggestion}"
        ));
    }
    if rule.tool == "Bash" && rule.content.as_deref() == Some(":*") {
        return Err(
            "Prefix cannot be empty before :*. Specify a command prefix before :*".to_owned(),
        );
    }
    Ok(rule)
}

/// A form's error rows: its first sentence after a cross, the rest wrapped four cells in, as the
/// comparator's text input shows an error (fixtures/settings/permissions-panel-120x40.json,
/// malformed rule).
fn error_rows(error: &str, width: usize) -> Vec<String> {
    let end = error
        .char_indices()
        .find(|&(at, c)| c == '\n' || (".!?".contains(c) && error[at + 1..].starts_with(' ')));
    let (first, rest) = match end {
        Some((at, '\n')) => (&error[..at], &error[at + 1..]),
        Some((at, _)) => (&error[..=at], &error[at + 2..]),
        None => (error, ""),
    };
    let mut rows = vec![format!("  ✘ {first}")];
    if !rest.is_empty() {
        rows.extend(indented(rest, width, 4));
    }
    rows
}

/// The warning for a specific allow rule (permissions-panel-flows-120x40.json, warningBlocked
/// and warningShadowed). A deny rule for the whole tool is looked for before an ask rule for the
/// whole tool (chunk-tghfrfc6.js, static reading). Only the three settings files have source
/// wording in the fixture, so a conflicting rule from another source gives no warning.
fn rule_warning(
    host: &dyn View,
    kind: Kind,
    rule: &Rule,
    destination: Source,
) -> Option<[String; 3]> {
    if kind != Kind::Allow {
        return None;
    }
    let server = match rule.tool.strip_prefix("mcp__") {
        Some(named) => match named.strip_suffix("__*") {
            Some(server) => Some(McpServer::Unique(server)),
            None => host.mcp_server(&rule.tool),
        },
        None if rule.content.is_none() => return None,
        None => None,
    };
    for (kind, effect, reason) in [
        (Kind::Deny, "blocked", "Blocked"),
        (Kind::Ask, "shadowed", "Shadowed"),
    ] {
        let Some((other, source)) = host
            .rules(kind)
            .into_iter()
            .find(|(other, _)| other.covers(&rule.tool, server, kind))
        else {
            continue;
        };
        let from = match source {
            Source::User | Source::Project | Source::Local => source_name(source),
            Source::CliArg | Source::Session | Source::Command => return None,
        };
        let conflict = format!("\"{}\" {} rule", other.tool, kind.name());
        let to = source_name(destination);
        return Some([
            format!("⚠ Warning: {} is {effect}", rule.text()),
            format!("  {reason} by {conflict} (from {from})"),
            format!(
                "  Fix: Remove the {conflict} from {from}, or remove the specific allow rule \
                 from {to}"
            ),
        ]);
    }
    None
}

/// The source of a rule or an unsaved change, as the comparator names it.
fn source_name(source: Source) -> &'static str {
    match source {
        Source::CliArg => "CLI argument",
        Source::User => "user settings",
        Source::Project => "shared project settings",
        Source::Local => "project local settings",
        Source::Session => "current session",
        Source::Command => "command configuration",
    }
}

/// The warning row of a change that applies to the Session but was not saved, which may stop
/// applying when the settings change or the Session ends (static reading of the comparator's
/// bundle, chunk-jr8btpsj.js), naming the file from `home` when it lies there, as the comparator
/// does (differential evidence 2adb76b0-bfb7-4a88-8dd0-b9692f18c668, c-notsaved).
pub(super) fn not_saved(not_saved: &NotSaved, home: Option<&Path>) -> String {
    let place = match &not_saved.file {
        Some(file) => shown_workspace(file, home),
        None => source_name(not_saved.source).to_owned(),
    };
    let mut row = format!(
        "⚠ Couldn't save this change to {place}, so it may stop applying when settings change or \
         {PRODUCT} restarts."
    );
    if not_saved.file.is_some() {
        row.push_str(&format!(
            " Check that the file holds valid JSON and that you can write to it and its folder, \
             then restart {PRODUCT} and make the change again."
        ));
    }
    row
}

/// The list footer's first hint, with more than one item to move between.
fn navigate(items: usize) -> &'static str {
    match items > 1 {
        true => "↑/↓ to navigate · ",
        false => "",
    }
}

fn marker(on: bool) -> char {
    match on {
        true => '❯',
        false => ' ',
    }
}

/// `text` word-wrapped `indent` cells in, leaving as many free at the right.
fn indented(text: &str, width: usize, indent: usize) -> Vec<String> {
    let pad = " ".repeat(indent);
    wrap::words(text, width.saturating_sub(2 * indent).max(1))
        .into_iter()
        .map(|row| format!("{pad}{row}"))
        .collect()
}

/// Draws a Yes and No pair with `focus` on Yes (0) or No (1), and the dialog footer, after a blank
/// row. `options` takes the cells of the two answers.
fn yes_no(rows: &mut Vec<String>, width: usize, focus: usize, yes: &str, options: &mut Options) {
    rows.push(String::new());
    for (option, answer) in [yes, "No, cancel"].into_iter().enumerate() {
        let row = format!("  {} {answer}", marker(focus == option));
        options.draw(rows, row, width, 2, option);
    }
    rows.extend([
        String::new(),
        "  Enter to confirm · Esc to cancel".to_owned(),
    ]);
}

/// What a rule covers, in the comparator's words (static reading of its bundle; 'The Bash
/// command …' and 'Any use of the … tool' measured).
fn description(rule: &Rule) -> Option<String> {
    match (rule.tool.as_str(), &rule.content) {
        ("Bash", None) => Some("Any Bash command".to_owned()),
        ("Bash", Some(content)) => match content
            .strip_suffix(":*")
            .or_else(|| content.strip_suffix(" *"))
        {
            Some(prefix) => Some(format!("Any Bash command starting with {prefix}")),
            None => Some(format!("The Bash command {content}")),
        },
        (tool, None) => Some(format!("Any use of the {tool} tool")),
        _ => None,
    }
}

fn source_line(source: Source) -> &'static str {
    match source {
        Source::CliArg => "From CLI argument",
        Source::User => "From user settings",
        Source::Project => "From shared project settings",
        Source::Local => "From project local settings",
        Source::Session => "From current session",
        Source::Command => "From command configuration",
    }
}

/// The path field shared by the Workspace tab and bare /add-dir. Enter checks the
/// typed text, even with a suggestion selected (chunk-edc31d1t.js, sTn).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct DirectoryForm {
    input: String,
    error: Option<String>,
    suggestions: Vec<PathBuf>,
    selected: usize,
}

impl DirectoryForm {
    fn key(&mut self, key: Key, host: &dyn Host) -> Option<PathBuf> {
        let count = self.suggestions.len();
        match key {
            Key::Char(c) => self.input.push(c),
            Key::Backspace => {
                self.input.pop();
            }
            Key::Tab if count > 0 => {
                self.input = format!("{}/", self.suggestions[self.selected].display());
            }
            Key::Up | Key::CtrlP if count > 0 => {
                self.selected = (self.selected + count - 1) % count;
                return None;
            }
            Key::Down | Key::CtrlN if count > 0 => {
                self.selected = (self.selected + 1) % count;
                return None;
            }
            Key::Enter if !self.input.trim().is_empty() => {
                match checked(self.input.trim(), host) {
                    Ok(folder) => return Some(folder),
                    Err(error) => self.error = Some(error),
                }
                return None;
            }
            _ => return None,
        }
        self.error = None;
        self.selected = 0;
        self.suggestions = host.directory_completions(&self.input);
        None
    }
}

fn directory_form(width: usize, form: &DirectoryForm) -> Vec<String> {
    let mut rows = vec!["  Add directory to workspace".to_owned(), String::new()];
    rows.extend(indented(&will_be_able(), width, 2));
    let shown = match form.input.is_empty() {
        true => DIRECTORY_PLACEHOLDER,
        false => &form.input,
    };
    rows.extend([
        String::new(),
        "  Directory path".to_owned(),
        format!("  > {shown}"),
    ]);
    if let Some(error) = &form.error {
        rows.extend(error_rows(error, width));
    }
    let hints = if form.suggestions.is_empty() {
        ""
    } else {
        let names: Vec<_> = form
            .suggestions
            .iter()
            .filter_map(|path| path.file_name()?.to_str())
            .collect();
        let longest = names
            .iter()
            .map(|name| wrap::cells(name))
            .max()
            .unwrap_or(0);
        for (i, name) in names.iter().enumerate() {
            let pointer = marker(i == form.selected);
            let pad = " ".repeat(longest - wrap::cells(name));
            rows.push(format!("  {pointer} {name}/{pad}   directory"));
        }
        "↑/↓ to navigate · Tab to complete · "
    };
    rows.push(String::new());
    rows.push(format!("  {hints}Enter to add · Esc to cancel"));
    rows
}

fn will_be_able() -> String {
    format!(
        "{PRODUCT} will be able to read files in this directory and make edits when auto-accept \
         edits is on."
    )
}

/// Draws the add-directory trust question in the panel's layout, after its rule: three cells in,
/// with `focus` 0 on 'No, leave it out'. `options` takes the cells of its two choices.
fn trust_question(
    rows: &mut Vec<String>,
    width: usize,
    folder: &Path,
    focus: usize,
    options: &mut Options,
) {
    rows.extend(["   Adding a new directory:".to_owned(), String::new()]);
    rows.extend(
        wrap::graphemes(&folder.to_string_lossy(), width.saturating_sub(6).max(1))
            .into_iter()
            .map(|row| format!("   {row}")),
    );
    rows.push(String::new());
    let question = "This session hasn't worked here before. Is this a directory you created or \
                    one you trust?";
    rows.extend(indented(question, width, 3));
    let able = format!(
        "{PRODUCT}'ll be able to read, edit, and execute files here. Its skills, commands, and \
         agents load and can run commands, and so can the git settings of its repository. Your \
         answer holds for this session. Starting {PRODUCT} in this directory and trusting it \
         there lasts, and covers its whole repository or everything below it."
    );
    rows.extend(indented(&able, width, 3));
    rows.extend([String::new(), "   Security guide".to_owned(), String::new()]);
    for (option, choice) in ["No, leave it out", "Yes, add it"].iter().enumerate() {
        let row = format!("   {} {choice}", marker(focus == option));
        options.draw(rows, row, width, 3, option);
    }
    rows.extend([
        String::new(),
        "   Enter to confirm · Esc to cancel".to_owned(),
    ]);
}

/// The /add-dir dialogs: the path form of a bare /add-dir, the trust question and the three
/// choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddDir {
    step: AddStep,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AddStep {
    Form(DirectoryForm),
    /// `typed`: the folder came from the path form, and Yes adds it for the Session at once.
    Trust {
        folder: PathBuf,
        focus: usize,
        typed: bool,
    },
    Choice {
        folder: PathBuf,
        focus: usize,
    },
}

impl AddDir {
    /// /add-dir with `path`: the path form when it is empty, the trust question for a folder that
    /// can be added, and otherwise why it cannot.
    pub fn start(path: &str, host: &dyn View) -> Result<AddDir, String> {
        if path.is_empty() {
            return Ok(AddDir {
                step: AddStep::Form(DirectoryForm::default()),
            });
        }
        let folder = checked(path, host)?;
        Ok(AddDir {
            step: AddStep::Trust {
                folder,
                focus: 0,
                typed: false,
            },
        })
    }

    /// Takes `key`; the result row once the dialogs end.
    pub fn key(&mut self, key: Key, host: &mut dyn Host) -> Option<String> {
        match &mut self.step {
            AddStep::Form(_) if key == Key::Esc => {
                return Some("Did not add a working directory.".to_owned())
            }
            AddStep::Form(form) => {
                if let Some(folder) = form.key(key, host) {
                    self.step = AddStep::Trust {
                        folder,
                        focus: 0,
                        typed: true,
                    };
                }
            }
            AddStep::Trust {
                folder,
                focus,
                typed,
            } => match key {
                Key::Up | Key::Down => *focus = usize::from(key == Key::Down),
                Key::Enter if *focus == 1 && *typed => return Some(added(host, folder, false)),
                Key::Enter if *focus == 1 => {
                    self.step = AddStep::Choice {
                        folder: folder.clone(),
                        focus: 0,
                    }
                }
                Key::Enter | Key::Esc => return Some(not_added(folder)),
                _ => {}
            },
            AddStep::Choice { folder, focus } => match key {
                Key::Up => *focus = focus.saturating_sub(1),
                Key::Down => *focus = (*focus + 1).min(2),
                Key::Enter if *focus < 2 => return Some(added(host, folder, *focus == 1)),
                Key::Enter | Key::Esc => return Some(not_added(folder)),
                _ => {}
            },
        }
        None
    }

    /// The cursor cell the path form draws after its typed text, as its row from the dialog's
    /// first and its column.
    pub fn cursor(&self, width: usize) -> Option<(usize, usize)> {
        match &self.step {
            AddStep::Form(form) => field_cursor(&self.rows(width), "  > ", &form.input),
            _ => None,
        }
    }

    /// Which question with choices to click is shown: the trust question or the choices after it.
    pub fn question(&self) -> Option<usize> {
        match self.step {
            AddStep::Form(_) => None,
            AddStep::Trust { .. } => Some(1),
            AddStep::Choice { .. } => Some(2),
        }
    }

    /// Whether the question that trusts the directory is open.
    pub fn trusting(&self) -> bool {
        matches!(self.step, AddStep::Trust { .. })
    }

    pub fn focus_on(&mut self, option: usize) {
        match &mut self.step {
            AddStep::Trust { focus, .. } | AddStep::Choice { focus, .. } => *focus = option,
            AddStep::Form(_) => {}
        }
    }

    /// The dialog's rows on a screen `width` columns wide, from its rule to its footer.
    pub fn rows(&self, width: usize) -> Vec<String> {
        self.rows_in(width, &mut Options::default())
    }

    /// The dialog's rows, and in `options` the cells of the shown question's choices.
    pub fn rows_in(&self, width: usize, options: &mut Options) -> Vec<String> {
        let mut rows = vec![UPPER_RULE.to_string().repeat(width)];
        match &self.step {
            AddStep::Form(form) => rows.extend(directory_form(width, form)),
            AddStep::Trust { folder, focus, .. } => {
                trust_question(&mut rows, width, folder, *focus, options);
            }
            AddStep::Choice { folder, focus } => {
                rows.extend([
                    "  Add directory to workspace".to_owned(),
                    String::new(),
                    format!("  {}", folder.display()),
                    String::new(),
                ]);
                rows.extend(indented(&will_be_able(), width, 2));
                rows.push(String::new());
                let choices = [
                    "Yes, for this session",
                    "Yes, and remember this directory",
                    "No",
                ];
                for (index, choice) in choices.iter().enumerate() {
                    let row = format!("  {} {}. {choice}", marker(index == *focus), index + 1);
                    options.draw(&mut rows, row, width, 2, index);
                }
                rows.extend([
                    String::new(),
                    "  Enter to confirm · Esc to cancel".to_owned(),
                ]);
            }
        }
        #[cfg(test)]
        super::option_clicks::row_below(&mut rows);
        rows
    }
}

/// The folder `path` names when it can be added, or the row that says why not
/// (fixtures/settings/add-dir-120x40-and-print.json, errors; a folder already added, or inside a
/// working directory, by static reading of the comparator's bundle, chunk-3q0hzbrw.js).
fn checked(path: &str, host: &dyn View) -> Result<PathBuf, String> {
    match host.folder(path) {
        Folder::New(folder) => Ok(folder),
        Folder::Missing(path) => Err(format!("Path {} was not found.", path.display())),
        Folder::File(path) => {
            let parent = path.parent().unwrap_or(&path).display().to_string();
            Err(format!(
                "{} is not a directory. Did you mean to add the parent directory {parent}?",
                path.display()
            ))
        }
        Folder::Working { path, root: true } => Err(format!(
            "{} is already the current working directory.",
            path.display()
        )),
        Folder::Working { path, root: false } => Err(format!(
            "{} is already added as a working directory.",
            path.display()
        )),
        Folder::Within {
            path,
            working,
            root,
        } => {
            let which = match root {
                true => "the current working directory",
                false => "the additional working directory",
            };
            Err(format!(
                "{} is already accessible within {which} {}.",
                path.display(),
                working.display()
            ))
        }
    }
}

/// Adds `folder` for the Session, and with `remember` to the local settings file too; a folder
/// the file did not take is still added, with the comparator's words (static reading of its
/// bundle, chunk-bj73c309.js).
fn added(host: &mut dyn Host, folder: &Path, remember: bool) -> String {
    host.add_directory(folder);
    let how = match remember.then(|| host.remember_directory(folder)) {
        Some(Err(not_saved)) => {
            return format!(
                "Added {} as a working directory. Couldn't save it to local settings: {}",
                folder.display(),
                not_saved.reason
            )
        }
        Some(Ok(())) => "and saved to local settings",
        None => "for this session",
    };
    format!(
        "Added {} as a working directory {how} · /permissions to manage",
        folder.display()
    )
}

fn not_added(folder: &Path) -> String {
    format!("Did not add {} as a working directory.", folder.display())
}
