//! What a shell command changed in the files of its repository, as the Bash tool shows it and as
//! its records keep it (F08 R6; fixtures/extensions/bash-file-diff-print.json and
//! fixtures/terminal/bash-file-diff-120x40.json).

use serde_json::{json, Value};

use super::patch::{Hunk, Kind, Line};
use super::permission::split_command;

/// The files whose lines a diff keeps at most, and the lines and characters of those.
pub const MOST_FILES: usize = 5;
pub const MOST_LINES: usize = 400;
pub const MOST_CHARS: usize = 64_000;
/// The changed files a diff names at most.
pub const MOST_NAMES: usize = 200;

/// What became of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Updated,
    Created,
    Deleted,
}

/// A changed file with its changed lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub change: Change,
    pub hunks: Vec<Hunk>,
}

/// What a command changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellDiff {
    /// The first files whose lines can be shown.
    pub files: Vec<FileDiff>,
    /// How many files changed beside those.
    pub more: usize,
    /// The names of all changed files, up to [`MOST_NAMES`], and of those the command made and
    /// removed.
    pub changed: Vec<String>,
    pub created: Vec<String>,
    pub deleted: Vec<String>,
    /// The command only moves the working tree to another state of the repository
    /// ([`moves_only`]): its files are not compared.
    pub skipped: bool,
    /// The files could not be compared, as in the time there is for it.
    pub unavailable: bool,
}

impl ShellDiff {
    pub fn skipped() -> Self {
        Self {
            skipped: true,
            ..Self::default()
        }
    }

    pub fn unavailable() -> Self {
        Self {
            unavailable: true,
            ..Self::default()
        }
    }

    /// Whether there is nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.more == 0 && !self.skipped && !self.unavailable
    }

    /// Leaves out the lines of the files `hidden` names, which then count as further files.
    pub fn hide(&mut self, hidden: impl Fn(&str) -> bool) {
        let shown = self.files.len();
        self.files.retain(|file| !hidden(&file.path));
        self.more += shown - self.files.len();
    }

    /// The diff as a tool use result and a hook's input hold it: `bashEditDiff`.
    pub fn record(&self) -> Value {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|file| {
                let mut entry = json!({
                    "filePath": file.path,
                    "hunks": git_hunks(&file.hunks),
                });
                match file.change {
                    Change::Updated => {}
                    Change::Created => entry["created"] = json!(true),
                    Change::Deleted => entry["deleted"] = json!(true),
                }
                entry
            })
            .collect();
        let mut record = json!({"files": files, "moreFiles": self.more});
        for (member, names) in [
            ("changedFiles", &self.changed),
            ("createdFiles", &self.created),
            ("deletedFiles", &self.deleted),
        ] {
            if !names.is_empty() {
                record[member] = json!(names);
            }
        }
        for (member, said) in [("skipped", self.skipped), ("unavailable", self.unavailable)] {
            if said {
                record[member] = json!(true);
            }
        }
        record
    }

    /// The diff a [`ShellDiff::record`] holds, or none for another value.
    pub fn from_record(record: &Value) -> Option<Self> {
        let names = |member: &str| -> Vec<String> {
            let names = record[member].as_array().into_iter().flatten();
            names.filter_map(Value::as_str).map(str::to_owned).collect()
        };
        let files = record["files"].as_array()?.iter().filter_map(|file| {
            Some(FileDiff {
                path: file["filePath"].as_str()?.to_owned(),
                change: match (file["created"].as_bool(), file["deleted"].as_bool()) {
                    (Some(true), _) => Change::Created,
                    (_, Some(true)) => Change::Deleted,
                    _ => Change::Updated,
                },
                hunks: hunks_of(&file["hunks"])?,
            })
        });
        Some(Self {
            files: files.collect(),
            more: usize::try_from(record["moreFiles"].as_u64()?).ok()?,
            changed: names("changedFiles"),
            created: names("createdFiles"),
            deleted: names("deletedFiles"),
            skipped: record["skipped"] == json!(true),
            unavailable: record["unavailable"] == json!(true),
        })
    }
}

/// `hunks` as a record's `structuredPatch` holds them.
pub fn structured(hunks: &[Hunk]) -> Vec<Value> {
    let (mut added, mut removed) = (0, 0);
    let mut patch = Vec::new();
    for hunk in hunks {
        let new_start = hunk.old_start + added - removed;
        let count = |kind| hunk.lines.iter().filter(|line| line.kind != kind).count();
        let (old_lines, new_lines) = (count(Kind::Added), count(Kind::Removed));
        let lines: Vec<String> = hunk
            .lines
            .iter()
            .map(|line| {
                let sign = match line.kind {
                    Kind::Added => '+',
                    Kind::Removed => '-',
                    Kind::Context => ' ',
                };
                format!("{sign}{}", line.text)
            })
            .collect();
        patch.push(json!({
            "oldStart":hunk.old_start,"oldLines":old_lines,
            "newStart":new_start,"newLines":new_lines,"lines":lines
        }));
        added += new_lines;
        removed += old_lines;
    }
    patch
}

/// `hunks` as git numbers them: a side without a line starts at the line before.
fn git_hunks(hunks: &[Hunk]) -> Vec<Value> {
    let mut patch = structured(hunks);
    for hunk in &mut patch {
        for (start, lines) in [("oldStart", "oldLines"), ("newStart", "newLines")] {
            if hunk[lines] == json!(0) {
                hunk[start] = json!(hunk[start].as_u64().unwrap_or_default().saturating_sub(1));
            }
        }
    }
    patch
}

/// The hunks a record holds, in either numbering.
pub fn hunks_of(record: &Value) -> Option<Vec<Hunk>> {
    let hunk = |hunk: &Value| {
        let start = usize::try_from(hunk["oldStart"].as_u64()?).ok()?;
        let lines = hunk["lines"].as_array()?.iter().filter_map(|line| {
            let line = line.as_str()?;
            let kind = match line.as_bytes().first()? {
                b'+' => Kind::Added,
                b'-' => Kind::Removed,
                b' ' => Kind::Context,
                _ => return None,
            };
            Some(Line {
                kind,
                text: line[1..].to_owned(),
            })
        });
        Some(Hunk {
            old_start: start.max(1),
            lines: lines.collect(),
        })
    };
    record.as_array()?.iter().map(hunk).collect()
}

/// The git commands that move the working tree to another state of the repository.
const MOVING: [&str; 11] = [
    "checkout",
    "switch",
    "stash",
    "pull",
    "merge",
    "rebase",
    "reset",
    "restore",
    "clean",
    "cherry-pick",
    "revert",
];

/// Whether a part of `command` is a git command that moves the working tree, whose changes are
/// then not told from edits.
pub fn moves_tree(command: &str) -> bool {
    split_command(command).iter().any(|part| {
        let mut words = part.split_whitespace().peekable();
        words.next_if_eq(&"sudo");
        if !matches!(words.next(), Some("git" | "git.exe")) {
            return false;
        }
        // The options before git's own command, two of which take a word.
        while let Some(option) = words.next_if(|word| word.starts_with('-')) {
            if matches!(option, "-C" | "-c") {
                words.next();
            }
        }
        words.next().is_some_and(|word| MOVING.contains(&word))
    })
}

/// Whether `command` is one such git command with plain words after it and nothing else: its files
/// are not compared (fixtures/terminal/bash-file-diff-120x40.json, the `git-steps` case). One with
/// an option is, as `git stash -q` of the `setting` case.
pub fn moves_only(command: &str) -> bool {
    let command = command.trim_matches([' ', '\t', '\n']);
    let mut words = command.split([' ', '\t']).filter(|word| !word.is_empty());
    let mut first = words.next();
    if first == Some("sudo") {
        first = words.next();
    }
    if first != Some("git") || !words.next().is_some_and(|word| MOVING.contains(&word)) {
        return false;
    }
    let rest: Vec<&str> = words.collect();
    let plain = |c: char| c.is_ascii_alphanumeric() || "._/@~^".contains(c);
    rest.len() <= 16
        && rest
            .iter()
            .all(|word| word.starts_with(plain) && word.chars().all(|c| plain(c) || c == '-'))
}

#[cfg(test)]
mod tests {
    use super::super::patch::hunks;
    use super::*;

    fn diff() -> ShellDiff {
        let file = |path: &str, change, old, new| FileDiff {
            path: path.to_owned(),
            change,
            hunks: hunks(old, new),
        };
        ShellDiff {
            files: vec![
                file(r"C:\w\a.txt", Change::Updated, "1\n2\n3\n", "1\ntwo\n3\n"),
                file(r"C:\w\gone.txt", Change::Deleted, "bye\n", ""),
                file(r"C:\w\new.txt", Change::Created, "", "hello\n"),
            ],
            more: 1,
            changed: vec![r"C:\w\a.txt".into()],
            created: vec![r"C:\w\new.txt".into()],
            ..ShellDiff::default()
        }
    }

    /// The numbers of a created and of a removed file are git's
    /// (fixtures/extensions/bash-file-diff-print.json, setting).
    #[test]
    fn a_record_numbers_its_hunks_as_git_and_reads_back() {
        let record = diff().record();
        let at = |file: usize, member: &str| record["files"][file]["hunks"][0][member].clone();
        assert_eq!((at(1, "oldStart"), at(1, "newStart")), (json!(1), json!(0)));
        assert_eq!((at(2, "oldStart"), at(2, "newStart")), (json!(0), json!(1)));
        assert_eq!(record["files"][1]["deleted"], json!(true));
        assert!(record.get("deletedFiles").is_none());
        assert_eq!(ShellDiff::from_record(&record), Some(diff()));
        assert_eq!(ShellDiff::from_record(&json!({"stdout": ""})), None);
    }

    #[test]
    fn a_hidden_file_counts_as_a_further_one() {
        let mut diff = diff();
        diff.hide(|path| path.ends_with("gone.txt"));
        assert_eq!((diff.files.len(), diff.more), (2, 2));
        assert_eq!(diff.changed.len(), 1);
    }

    #[test]
    fn a_git_command_that_moves_the_tree_is_told_from_one_that_does_more() {
        for command in [
            "git checkout topic",
            " git stash",
            "sudo git merge a/b-c",
            "git restore a.txt",
        ] {
            assert!(moves_only(command) && moves_tree(command), "{command}");
        }
        for command in [
            "git stash -q",
            "git checkout . && echo y >> a.txt",
            "git -C sub reset --hard",
        ] {
            assert!(!moves_only(command) && moves_tree(command), "{command}");
        }
        for command in ["git status", "echo git checkout", "git commit -m stash"] {
            assert!(!moves_only(command) && !moves_tree(command), "{command}");
        }
    }
}
