//! What the diff panel shows (F08 R44): the uncommitted changes of a repository, and the files a
//! Turn changed (tests/fixtures/terminal/diff-panel-120x40.json).

use std::path::PathBuf;

use super::patch::{self, Hunk, Kind};

/// The files listed, and past how many changed files none are.
pub const MOST_LISTED: usize = 50;
pub const MOST_CHANGED: usize = 500;
/// The lines shown of one file, and the most bytes its diff may have.
pub const MOST_LINES: usize = 400;
pub const MOST_BYTES: usize = 1_000_000;

/// The uncommitted changes of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkingDiff {
    Read(Changes),
    /// A merge, a rebase, a cherry-pick or a revert is under way: its files are not told apart
    /// from the person's own (the `diff-merge` case).
    Merging,
    /// git gave no answer, or not in time.
    Unavailable,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// The repository's root, which the paths of the files start from.
    pub root: PathBuf,
    /// Whether the repository has a commit to compare with.
    pub committed: bool,
    /// How many files changed and how many lines, those not listed included.
    pub files: usize,
    pub added: usize,
    pub removed: usize,
    /// The first [`MOST_LISTED`] files, in the order of their names; none past [`MOST_CHANGED`].
    pub listed: Vec<ChangedFile>,
}

/// A file that changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// Its path from the repository's root, or for a Turn's file the one the tool was given.
    pub path: String,
    /// The path it had before it was renamed.
    pub before: Option<String>,
    pub added: usize,
    pub removed: usize,
    pub body: Body,
}

/// What a file's own view shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// Its changed lines, `cut` after [`MOST_LINES`] of them.
    Lines {
        hunks: Vec<Placed>,
        cut: bool,
    },
    /// git does not know it yet.
    Untracked,
    Binary,
    /// Its diff has more than [`MOST_BYTES`].
    Large,
    /// It has no changed lines to show: only its name or its mode changed, or there is no commit.
    Empty,
    /// git did not say how it changed.
    Unavailable,
}

/// A hunk with the line of the new text it starts at, as a unified diff counts it: the line
/// before it when the hunk has no new line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub new_start: usize,
    pub hunk: Hunk,
}

/// `hunks`, which follow each other in one text, with their places in the new text.
pub fn placed(hunks: Vec<Hunk>) -> Vec<Placed> {
    let mut moved = 0isize;
    hunks
        .into_iter()
        .map(|hunk| {
            let (added, removed) = patch::counts(std::slice::from_ref(&hunk));
            let new_start = (hunk.old_start as isize + moved).max(1) as usize;
            moved += added as isize - removed as isize;
            Placed { new_start, hunk }
        })
        .collect()
}

/// The first [`MOST_LINES`] lines of `hunks`, and whether that leaves any out.
pub fn cut(mut hunks: Vec<Placed>) -> (Vec<Placed>, bool) {
    let mut room = MOST_LINES;
    let mut cut = false;
    for placed in &mut hunks {
        cut |= placed.hunk.lines.len() > room;
        placed.hunk.lines.truncate(room);
        room -= placed.hunk.lines.len();
    }
    hunks.retain(|placed| !placed.hunk.lines.is_empty());
    (hunks, cut)
}

/// `hunks` as a unified diff without the names of the files, each hunk under the lines it starts
/// at, in at most `most` characters: none when it has more.
pub fn unified(hunks: &[Placed], most: usize) -> Option<String> {
    let mut text = String::new();
    for Placed { new_start, hunk } in hunks {
        text.push_str(&format!("@@ -{} +{new_start} @@\n", hunk.old_start));
        for line in &hunk.lines {
            text.push(match line.kind {
                Kind::Context => ' ',
                Kind::Removed => '-',
                Kind::Added => '+',
            });
            text.push_str(&line.text);
            text.push('\n');
            if text.len() > most {
                return None;
            }
        }
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::super::patch::hunks;
    use super::*;

    fn numbered(count: usize) -> String {
        (1..=count).map(|n| format!("line {n}\n")).collect()
    }

    #[test]
    fn a_later_hunk_starts_where_the_earlier_ones_moved_it() {
        let old = numbered(40);
        let new = old
            .replace("line 2\n", "line 2\nmore\nmore\n")
            .replace("line 30\n", "thirty\n");
        let placed = placed(hunks(&old, &new));
        let starts: Vec<_> = placed
            .iter()
            .map(|p| (p.hunk.old_start, p.new_start))
            .collect();
        assert_eq!(starts, [(1, 1), (27, 29)]);
        let text = unified(&placed, 10_000).unwrap();
        assert!(text.contains("@@ -27 +29 @@\n line 27\n line 28\n line 29\n-line 30\n+thirty\n"));
        assert_eq!(unified(&placed, 20), None);
    }

    #[test]
    fn at_most_four_hundred_lines_are_kept() {
        let (kept, was_cut) = cut(placed(hunks("", &numbered(400))));
        assert_eq!((kept[0].hunk.lines.len(), was_cut), (400, false));
        let (kept, was_cut) = cut(placed(hunks("", &numbered(401))));
        assert_eq!((kept[0].hunk.lines.len(), was_cut), (400, true));
    }
}
