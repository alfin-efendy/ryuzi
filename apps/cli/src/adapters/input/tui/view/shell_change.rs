//! A command that changed files, with the diff of each under its own row
//! (tests/fixtures/terminal/bash-file-diff-120x40.json).

use std::path::{Path, PathBuf};

use super::super::conversation::{diff_rows, DIFF_INDENT};
use super::super::highlight::edit::cut_hunks;
use super::{expanded_call, result_rows, Laid, RESULT_INDENT};
use crate::domain::patch::counts;
use crate::domain::shell_diff::{Change, FileDiff, ShellDiff};

/// The lines of a file, the names of further files and the lines of the output that show until
/// the detailed transcript shows them all.
const LINES: usize = 40;
const NAMES: usize = 3;
const OUTPUT: usize = 3;

const EXPAND: &str = "(ctrl+o to expand)";
const UNSHOWN: &str = "(binary, mode only, too large, or hidden by a Read rule)";
const SKIPPED: &str = "(file diff skipped for this git command)";
const UNAVAILABLE: &str = "(file diff unavailable for this command)";
const STEP: &str = "(a git step in this command can move the working tree, so these may be its \
                    changes, not edits)";
const NOTE: &str = "(files that changed while this command ran, by the command or by another \
                    process; a convenience view, not a review or audit of the command)";

/// A Bash call that ran, and what it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellChange {
    /// The call's row in full, `● Bash(…)`, and what it printed.
    pub title: String,
    pub result: Vec<String>,
    pub diff: ShellDiff,
    /// The Workspace, which the files are named from.
    pub root: Option<PathBuf>,
    /// Whether the command has a git step that moves the working tree: its files are then only
    /// named.
    pub step: bool,
    /// Whether it is the first of the transcript, which says what the rows are.
    pub first: bool,
}

impl ShellChange {
    /// `path` as the rows name it: whole in the `detailed` transcript.
    fn named<'a>(&'a self, path: &'a str, detailed: bool) -> &'a str {
        let root = self.root.as_deref().filter(|_| !detailed);
        root.and_then(|root| Path::new(path).strip_prefix(root).ok()?.to_str())
            .unwrap_or(path)
    }

    /// A file's own row: `Updated a.txt +1 -1`.
    fn header(&self, file: &FileDiff, detailed: bool) -> String {
        let (added, removed) = counts(&file.hunks);
        let mut row = match file.change {
            Change::Updated => "Updated ".to_owned(),
            Change::Created => "Created ".to_owned(),
            Change::Deleted => "Deleted ".to_owned(),
        };
        row.push_str(self.named(&file.path, detailed));
        for (sign, count) in [('+', added), ('-', removed)] {
            if count > 0 {
                row.push_str(&format!(" {sign}{count}"));
            }
        }
        row
    }

    /// The blocks of its result after what it printed: the first line of each and the rows under
    /// it. `lines` draws a file's lines.
    fn blocks(
        &self,
        detailed: bool,
        lines: impl Fn(&FileDiff) -> Vec<String>,
    ) -> Vec<(String, Vec<String>)> {
        let mut blocks = Vec::new();
        for file in &self.diff.files {
            let rows = match self.step && !detailed {
                true => Vec::new(),
                false => lines(file),
            };
            blocks.push((self.header(file, detailed), rows));
        }
        if self.diff.more > 0 {
            let count = self.diff.more;
            let noun = if count == 1 { "file" } else { "files" };
            let head = match self.diff.files.is_empty() {
                true => format!("{count} {noun} changed {UNSHOWN}"),
                false => format!("… +{count} {noun} changed"),
            };
            let shown = |name: &&String| !self.diff.files.iter().any(|file| file.path == **name);
            let names = self.diff.changed.iter().filter(shown);
            let most = if detailed { usize::MAX } else { NAMES };
            let names = names.take(most).map(|name| self.named(name, detailed));
            blocks.push((head, names.map(str::to_owned).collect()));
        }
        blocks
    }

    /// The words under the files, `plain` without a key to press.
    fn notes(&self, detailed: bool, plain: bool) -> Vec<String> {
        let mut notes = Vec::new();
        if self.diff.skipped {
            notes.push(SKIPPED.to_owned());
        }
        if self.diff.unavailable {
            notes.push(UNAVAILABLE.to_owned());
        }
        let changed = !self.diff.files.is_empty();
        if self.step && (changed || self.diff.more > 0) {
            notes.push(match detailed || plain {
                true => STEP.to_owned(),
                false => format!("{STEP} {EXPAND}"),
            });
        }
        if changed && (detailed || self.first && !self.step) {
            notes.push(NOTE.to_owned());
        }
        notes
    }

    /// The rows of the call on a screen `width` cells wide. Only the `classic` transcript names
    /// the key that shows the rest.
    pub(super) fn laid(&self, width: usize, detailed: bool, classic: bool, apart: bool) -> Laid {
        let most = (!detailed).then_some(OUTPUT);
        let mut laid = expanded_call(&self.title, &self.result, width, most, apart);
        let lines = |file: &FileDiff| {
            let mut rows = diff_rows(&cut_hunks(&file.hunks), DIFF_INDENT, None);
            let rest = rows.len().saturating_sub(LINES);
            if rest > 0 && !detailed {
                rows.truncate(LINES);
                let noun = if rest == 1 { "line" } else { "lines" };
                let hint = if classic {
                    format!(" {EXPAND}")
                } else {
                    String::new()
                };
                rows.push(format!("     … +{rest} {noun}{hint}"));
            }
            rows
        };
        let blocks = self.blocks(detailed, lines);
        // The words around a diff end twelve cells before the edge, as an Edit's rows do: the
        // recording wraps them after 107 cells and before 113 (setting t1, git t3).
        let column = width.saturating_sub(12) + RESULT_INDENT;
        let files = self.diff.files.len();
        for (index, (head, rows)) in blocks.into_iter().enumerate() {
            laid.append(result_rows(&[head], column));
            for row in rows {
                match index < files {
                    true => laid.push(row),
                    false => laid.push(format!("     {row}")),
                }
            }
        }
        for note in self.notes(detailed, !classic) {
            laid.append(result_rows(&[note], column));
        }
        laid
    }

    /// The lines the screen-reader mode reads after the call's own. `signed` reads a diff's row.
    /// It numbers a new file's lines from 0 (the `reader` case).
    pub fn read(&self, detailed: bool, signed: impl Fn(&str) -> String) -> Vec<String> {
        let lines = |file: &FileDiff| {
            let mut hunks = cut_hunks(&file.hunks);
            if file.change == Change::Created {
                hunks.iter_mut().for_each(|hunk| hunk.old_start = 0);
            }
            let mut rows: Vec<String> = diff_rows(&hunks, 0, None)
                .iter()
                .map(|row| signed(row))
                .collect();
            let rest = rows.len().saturating_sub(LINES);
            if rest > 0 && !detailed {
                rows.truncate(LINES);
                let noun = if rest == 1 { "line" } else { "lines" };
                rows.push(format!("… +{rest} {noun} {EXPAND}"));
            }
            rows
        };
        let mut read: Vec<String> = Vec::new();
        for (head, rows) in self.blocks(detailed, lines) {
            read.push(head);
            read.extend(rows);
        }
        read.extend(self.notes(detailed, false));
        read
    }

    /// Whether the detailed transcript shows more of it than a new row's kind.
    pub(super) fn expandable(&self) -> bool {
        let long = |file: &FileDiff| {
            file.hunks
                .iter()
                .map(|hunk| hunk.lines.len())
                .sum::<usize>()
                > LINES
        };
        self.result.len() > OUTPUT
            || self.diff.more > NAMES
            || self.diff.files.iter().any(|file| self.step || long(file))
    }
}
