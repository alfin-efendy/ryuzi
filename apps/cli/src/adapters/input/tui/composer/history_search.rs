//! The history search Ctrl+R opens over the prompt history, the draft Ctrl+S stashes, and the
//! edits Ctrl+_ undoes (fixtures/terminal/composer-history-search-120x40.json,
//! composer-history-search-keys-120x40.json, composer-stash-replacement-120x40.json and
//! composer-undo-steps-120x40.json).

use super::super::view::cut;
use super::super::wrap;
use super::*;

/// How long the notice of a draft brought back after a submit shows (chunk-7efwbsvy.js,
/// `stash-restored`, `timeoutMs:5000`).
const RESTORED_NOTICE: Duration = Duration::from_secs(5);
/// Edits less than this long after the last kept draft are one undo step (chunk-7efwbsvy.js,
/// `debounceMs:1000`).
const UNDO_STEP: Duration = Duration::from_secs(1);
/// At most this many drafts are kept to undo to (chunk-7efwbsvy.js, `maxBufferSize:50`).
const UNDO_KEPT: usize = 50;
/// The rows of the list, and of the preview box beside it.
const LIST_ROWS: usize = 8;
/// The preview's lines inside the box (chunk-7efwbsvy.js, `IEo`).
const PREVIEW_LINES: usize = 6;
/// The cells the age takes before the space and the prompt (chunk-7efwbsvy.js, `eut`).
const AGE_CELLS: usize = 8;
/// The query is cut to this many cells in the notice that nothing matches (chunk-7efwbsvy.js,
/// `BEo`).
const QUERY_SHOWN: usize = 40;

/// What the search lists: the order in which Ctrl+S goes through them. Every scope lists this
/// launch's history, which all comes from one Session in one project.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Scope {
    #[default]
    Everywhere,
    Session,
    Project,
}

impl Scope {
    fn name(self) -> &'static str {
        match self {
            Scope::Everywhere => "everywhere",
            Scope::Session => "session",
            Scope::Project => "project",
        }
    }

    fn next(self) -> Scope {
        match self {
            Scope::Everywhere => Scope::Session,
            Scope::Session => Scope::Project,
            Scope::Project => Scope::Everywhere,
        }
    }
}

/// The open search: its query, its scope and the selected match, counted from the newest.
#[derive(Debug, Default)]
pub(super) struct Search {
    query: String,
    scope: Scope,
    selected: usize,
}

/// Whether the characters of `query` appear in `text` in order.
fn in_order(text: &str, query: &str) -> bool {
    let mut rest = text.chars();
    query.chars().all(|wanted| rest.any(|c| c == wanted))
}

/// How long ago `at` was, as the list shows it. Only seconds are recorded; the longer units
/// are Ryuzi's.
fn age(now: Instant, at: Instant) -> String {
    let seconds = now.saturating_duration_since(at).as_secs();
    match seconds {
        0..60 => format!("{seconds}s ago"),
        60..3600 => format!("{}m ago", seconds / 60),
        3600..86400 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86400),
    }
}

impl Composer {
    /// Whether the history search is open: it then has the keys.
    pub(in super::super) fn searching(&self) -> bool {
        self.search.is_some()
    }

    /// Ctrl+R: the search, with the draft as its query and the newest match selected.
    pub(in super::super) fn open_search(&mut self) {
        self.search = Some(Search {
            query: self.draft.text(),
            ..Search::default()
        });
    }

    /// The history entries the query matches, newest first: those that hold it, then those
    /// that hold its characters in order.
    fn search_matches(&self) -> Vec<usize> {
        let query = self
            .search
            .as_ref()
            .map_or(String::new(), |search| search.query.trim().to_lowercase());
        let newest_first = (0..self.history.len()).rev();
        if query.is_empty() {
            return newest_first.collect();
        }
        let (mut found, mut near) = (Vec::new(), Vec::new());
        for at in newest_first {
            let text = self.history[at].text().to_lowercase();
            if text.contains(&query) {
                found.push(at);
            } else if in_order(&text, &query) {
                near.push(at);
            }
        }
        found.extend(near);
        found
    }

    /// Ctrl+R or Up in the search: the next older match.
    pub(in super::super) fn search_older(&mut self) {
        let count = self.search_matches().len();
        if let Some(search) = &mut self.search {
            search.selected = (search.selected + 1).min(count.saturating_sub(1));
        }
    }

    /// Ctrl+S in the search: the next scope, with the newest match selected.
    pub(in super::super) fn search_scope(&mut self) {
        if let Some(search) = &mut self.search {
            search.scope = search.scope.next();
            search.selected = 0;
        }
    }

    /// Esc or Ctrl+C in the search: it closes and the draft stays as it was.
    pub(in super::super) fn search_cancel(&mut self) {
        self.search = None;
    }

    /// Enter or Tab in the search: the selected prompt is the draft, the cursor at its end, and
    /// nothing is sent. With no match the search stays open.
    pub(in super::super) fn search_accept(&mut self, now: Instant) {
        let selected = self.search.as_ref().map_or(0, |search| search.selected);
        let Some(&at) = self.search_matches().get(selected) else {
            return;
        };
        let lines = self.draft.lines();
        self.search = None;
        self.draft = self.history[at].snapshot(false, false);
        self.edited_by_key(lines, now);
    }

    /// A key or a paste while the search is open: Up and Down move the selection, text and
    /// Backspace change the query, Tab uses the selected prompt and Esc closes the search.
    /// Other keys do nothing.
    pub(in super::super) fn search_input(&mut self, input: Input, now: Instant) {
        let query = match input {
            Input::Key(Key::Up) => return self.search_older(),
            Input::Key(Key::Tab) => return self.search_accept(now),
            Input::Key(Key::Esc) => return self.search_cancel(),
            Input::Key(Key::Down) => {
                if let Some(search) = &mut self.search {
                    search.selected = search.selected.saturating_sub(1);
                }
                return;
            }
            Input::Key(Key::Char(c)) => Some(c.to_string()),
            Input::Key(Key::Backspace) => None,
            Input::Paste(text) => Some(text.replace(['\r', '\n'], " ")),
            Input::Key(_) => return,
        };
        if let Some(search) = &mut self.search {
            match query {
                Some(text) => search.query.push_str(&text),
                None => {
                    search.query.pop();
                }
            }
            search.selected = 0;
        }
    }

    /// The search's rows at `width` and `now`, which take the place of the draft and its footer,
    /// and its cursor as its row and column: a rule, the title with the scope, the list of
    /// matches beside the preview of the selected one (the oldest highest, the newest on the
    /// last row), the query, a blank row and the keys.
    pub fn search_rows(&self, width: usize, now: Instant) -> Option<(Vec<String>, (usize, usize))> {
        let search = self.search.as_ref()?;
        let matches = self.search_matches();
        let mut rows = vec![
            "─".repeat(width),
            format!("  Search prompts · {}", search.scope.name()),
        ];
        let query = search.query.trim();
        let hint = if matches.is_empty() {
            rows.push(match query.is_empty() {
                true => "  No prompts yet".to_owned(),
                false => format!("  No prompts match \"{}\"", cut(query, QUERY_SHOWN)),
            });
            rows.extend(std::iter::repeat_n(String::new(), LIST_ROWS - 1));
            "  ctrl+s to change scope · Esc to cancel"
        } else {
            rows.extend(self.search_list(&matches, search.selected, width, now));
            "  ↑/↓ to navigate · ctrl+s to change scope · Enter to use · Esc to cancel"
        };
        let shown = match search.query.is_empty() {
            true => "Filter history…",
            false => search.query.as_str(),
        };
        rows.push(format!("  ⌕ {shown}"));
        rows.push(String::new());
        rows.push(hint.to_owned());
        let cursor = (LIST_ROWS + 2, 4 + wrap::cells(&search.query));
        Some((rows, cursor))
    }

    /// The list's rows beside the preview box, which ends two cells before the right edge.
    fn search_list(
        &self,
        matches: &[usize],
        selected: usize,
        width: usize,
        now: Instant,
    ) -> Vec<String> {
        let selected = selected.min(matches.len() - 1);
        let first = selected.saturating_sub(LIST_ROWS - 1);
        let shown = &matches[first..matches.len().min(first + LIST_ROWS)];
        // Half the width less six, less the age and its space (chunk-7efwbsvy.js, `Gt`).
        let room = ((width.saturating_sub(6)) / 2)
            .saturating_sub(AGE_CELLS + 1)
            .max(20);
        let labels: Vec<String> = shown
            .iter()
            .map(|&at| {
                let text = self.history[at].text();
                let line = text.lines().next().unwrap_or_default();
                let age = age(now, self.history_at[at]);
                let pad = AGE_CELLS.saturating_sub(wrap::cells(&age));
                format!("{age}{} {}", " ".repeat(pad), cut(line, room))
            })
            .collect();
        let left = 4 + labels.iter().map(|l| wrap::cells(l)).max().unwrap_or(0) + 2;
        let inner = width.saturating_sub(left + 4);
        let preview: Vec<String> = self.history[matches[selected]]
            .text()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .take(PREVIEW_LINES)
            .map(|line| cut(&format!(" {line}"), inner))
            .collect();
        (0..LIST_ROWS)
            .map(|row| {
                // The newest shown match is on the last row.
                let index = (LIST_ROWS - 1 - row) + first;
                let label = match index.checked_sub(first).and_then(|at| labels.get(at)) {
                    Some(label) => {
                        let marker = if index == selected { "❯" } else { " " };
                        format!("  {marker} {label}")
                    }
                    None => String::new(),
                };
                let pad = left.saturating_sub(wrap::cells(&label));
                let boxed = match row {
                    0 => format!("╭{}╮", "─".repeat(inner)),
                    _ if row == LIST_ROWS - 1 => format!("╰{}╯", "─".repeat(inner)),
                    _ => {
                        let line = preview.get(row - 1).map_or("", String::as_str);
                        let fill = inner.saturating_sub(wrap::cells(line));
                        format!("│{line}{}│", " ".repeat(fill))
                    }
                };
                format!("{label}{}{boxed}", " ".repeat(pad))
            })
            .collect()
    }

    /// Ctrl+S: a draft with text is stashed in place of an earlier one and the draft is empty;
    /// on an empty draft the stashed one comes back (chunk-7efwbsvy.js, `chat:stash`). Both
    /// forget the undo steps.
    pub(in super::super) fn stash(&mut self, now: Instant) {
        let lines = self.draft.lines();
        if self.draft.text().trim().is_empty() {
            let Some(stashed) = self.stashed.take() else {
                return;
            };
            self.draft = stashed;
        } else {
            self.stashed = Some(std::mem::take(&mut self.draft));
        }
        self.forget_undo();
        self.edited_by_key(lines, now);
    }

    /// After a submit that emptied the draft, the stashed draft comes back with its notice.
    pub(super) fn restore_stash(&mut self, now: Instant) {
        if !self.draft.is_empty() {
            return;
        }
        if let Some(stashed) = self.stashed.take() {
            self.draft = stashed;
            self.post_key_notice("draft restored", now, RESTORED_NOTICE);
        }
    }

    /// The notice row's mark while a draft is stashed, after any other notice.
    pub(super) fn with_stash_mark(&self, notice: Option<String>) -> Option<String> {
        match (&self.stashed, notice) {
            (None, notice) => notice,
            (Some(_), Some(notice)) => Some(format!("{notice} · draft stashed")),
            (Some(_), None) => Some("draft stashed".into()),
        }
    }

    /// Keeps `before`, the draft before an edit at `now`, as an undo step, unless the last step
    /// was kept less than [`UNDO_STEP`] ago and the edit is no step of its `own`, or the last step
    /// holds the same text.
    pub(super) fn keep_undo(&mut self, before: Draft, now: Instant, own: bool) {
        self.take_pending_undo(now);
        if !own
            && self
                .undo_kept
                .is_some_and(|kept| now.saturating_duration_since(kept) < UNDO_STEP)
        {
            if self.vim.is_some() {
                self.undo_pending = Some((now + UNDO_STEP, before));
            }
            return;
        }
        self.push_undo(before, now);
    }

    /// FIe cancels a pending step on the next edit or undo. If its timer already elapsed,
    /// keep it first. Only these operations observe the stack, so no timer wake is needed.
    fn take_pending_undo(&mut self, now: Instant) {
        if let Some((due, before)) = self.undo_pending.take() {
            if now >= due {
                self.push_undo(before, due);
            }
        }
    }

    fn push_undo(&mut self, before: Draft, now: Instant) {
        self.undo_kept = Some(now);
        if self
            .undo
            .last()
            .is_some_and(|last| last.text() == before.text())
        {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > UNDO_KEPT {
            self.undo.remove(0);
        }
    }

    pub(super) fn forget_undo(&mut self) {
        self.undo.clear();
        self.undo_kept = None;
        self.undo_pending = None;
    }

    /// Ctrl+_: the draft as it was before the last undo step. There is nothing to redo.
    pub(in super::super) fn undo(&mut self, now: Instant) {
        self.take_pending_undo(now);
        let Some(previous) = self.undo.pop() else {
            return;
        };
        let lines = self.draft.lines();
        self.draft = previous;
        self.vim_rest_after_undo();
        self.edited_by_key(lines, now);
    }

    /// The draft was replaced outside an edit of its own: the list and hints follow it.
    fn edited_by_key(&mut self, lines: usize, now: Instant) {
        self.replaced_prompt = None;
        self.dismissed = false;
        self.browsing = None;
        self.refresh(true, now);
        self.update_hints(lines, now);
    }
}
