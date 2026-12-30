//! What the diff panel shows (F08 R44): the uncommitted changes of a repository, and the files a
//! Turn changed (tests/fixtures/terminal/diff-panel-120x40.json).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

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
    /// A merge, a rebase, a cherry-pick or a revert is under way in the repository with this root:
    /// its files are not told apart from the person's own (the `diff-merge` case).
    Merging(PathBuf),
    /// git gave no answer about the repository with this root, or not in time; None outside one.
    Unavailable(Option<PathBuf>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// The repository's root, which the paths of the files start from.
    pub root: PathBuf,
    /// Whether the repository has a commit to compare with.
    pub committed: bool,
    /// How many files changed, and how many lines of those no Read rule hides, those not listed
    /// included.
    pub files: usize,
    pub added: usize,
    pub removed: usize,
    /// At most [`MOST_LISTED`] files, in the order of their names; none past [`MOST_CHANGED`].
    pub listed: Vec<ChangedFile>,
    /// The files not listed, without their lines, as far as they were looked at.
    pub unlisted: Vec<ChangedFile>,
    /// The files that a Read rule hides, without their lines.
    pub denied: Vec<ChangedFile>,
}

impl Changes {
    /// Takes the files out that `denied` says a Read rule hides, and their lines from the counts.
    pub fn withhold(&mut self, denied: impl Fn(&Path) -> bool) {
        let root = &self.root;
        let hides = |file: &ChangedFile| file.places(root).any(|place| denied(&place));
        let (hidden, listed) = std::mem::take(&mut self.listed)
            .into_iter()
            .partition(hides);
        self.listed = listed;
        // Nothing is shown of a file that is not listed but its lines among the others'.
        let counts = |file: &ChangedFile| file.added + file.removed > 0;
        let (more, unlisted) = (std::mem::take(&mut self.unlisted).into_iter())
            .partition(|file| counts(file) && hides(file));
        self.unlisted = unlisted;
        for mut file in [hidden, more].concat() {
            self.added = self.added.saturating_sub(file.added);
            self.removed = self.removed.saturating_sub(file.removed);
            file.body = Body::Empty;
            self.denied.push(file);
        }
    }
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
    /// When it was last written; None for a file that is gone, and for a Turn's.
    pub modified: Option<SystemTime>,
}

impl ChangedFile {
    /// Where it stands under `root`, and stood before it was renamed: its lines are of both.
    pub fn places<'a>(&'a self, root: &'a Path) -> impl Iterator<Item = PathBuf> + 'a {
        let names = [Some(&self.path), self.before.as_ref()];
        names.into_iter().flatten().map(|name| root.join(name))
    }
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

/// What a file tool changed in a file, as much of it as is shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edited {
    pub added: usize,
    pub removed: usize,
    pub hunks: Vec<Placed>,
    /// Whether lines after [`MOST_LINES`] of them are left out.
    pub cut: bool,
    /// The file it changed, where that is known and not only the path the tool was given.
    pub file: Option<PathBuf>,
}

impl Edited {
    pub fn new(hunks: &[Hunk]) -> Self {
        let (added, removed) = patch::counts(hunks);
        let mut lines = 0;
        let enough = hunks.iter().take_while(|hunk| {
            let room = lines <= MOST_LINES;
            lines += hunk.lines.len();
            room
        });
        let enough = enough.count();
        let (hunks, cut) = cut(placed(hunks[..enough].to_vec()));
        Self {
            added,
            removed,
            hunks,
            cut,
            file: None,
        }
    }

    /// Of a new file with the text `text`.
    pub fn created(text: &str) -> Self {
        let lines = text.split_inclusive('\n');
        let shown: usize = lines.clone().take(MOST_LINES + 1).map(str::len).sum();
        Self {
            added: lines.count(),
            ..Self::new(&patch::hunks("", &text[..shown]))
        }
    }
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
        placed.hunk.lines.shrink_to_fit();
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

    /// The files that are not listed are only known by their lines among the others'.
    #[test]
    fn a_hidden_files_lines_leave_the_counts() {
        let file = |path: &str, before: Option<&str>, added| ChangedFile {
            path: path.into(),
            before: before.map(str::to_owned),
            added,
            removed: 1,
            body: Body::Untracked,
            modified: None,
        };
        let mut changes = Changes {
            root: "root".into(),
            files: 5,
            added: 31,
            removed: 5,
            listed: vec![file("a", None, 1), file("b", Some("secret/b"), 2)],
            unlisted: vec![file("c", None, 4), file("secret/d", None, 8)],
            ..Changes::default()
        };
        changes.withhold(|path| path.starts_with("root/secret"));
        assert_eq!((changes.files, changes.added, changes.removed), (5, 21, 3));
        let names =
            |files: &[ChangedFile]| files.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
        assert_eq!(names(&changes.listed), ["a"]);
        assert_eq!(names(&changes.unlisted), ["c"]);
        assert_eq!(names(&changes.denied), ["b", "secret/d"]);
        assert!(changes.denied.iter().all(|file| file.body == Body::Empty));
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

    /// A new file's lines are not compared, and what is kept is what comparing them would keep.
    #[test]
    fn what_a_tool_changed_is_kept_as_far_as_it_is_shown() {
        for count in [0, 1, 400, 401, 5000] {
            let text = numbered(count);
            let whole = placed(hunks("", &text));
            let (first, was_cut) = cut(whole.clone());
            let kept = Edited::created(&text);
            assert_eq!((kept.added, kept.removed), (count, 0));
            assert_eq!((&kept.hunks, kept.cut), (&first, was_cut), "{count}");
            let same: Vec<Hunk> = whole.into_iter().map(|placed| placed.hunk).collect();
            assert_eq!(kept, Edited::new(&same));
        }
        let old = numbered(3000);
        let new = old.replace("0\n", "0 changed\n");
        let changes = hunks(&old, &new);
        let kept = Edited::new(&changes);
        assert_eq!((kept.added, kept.removed, kept.cut), (300, 300, true));
        assert_eq!(kept.hunks, cut(placed(changes)).0);
        assert_eq!(Edited::created("no line end").added, 1);
    }

    #[test]
    fn at_most_four_hundred_lines_are_kept() {
        let (kept, was_cut) = cut(placed(hunks("", &numbered(400))));
        assert_eq!((kept[0].hunk.lines.len(), was_cut), (400, false));
        let (kept, was_cut) = cut(placed(hunks("", &numbered(401))));
        assert_eq!((kept[0].hunk.lines.len(), was_cut), (400, true));
    }
}
