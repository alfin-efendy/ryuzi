//! The uncommitted changes of a repository as the diff panel shows them (F08 R44): the files that
//! differ from the last commit, staged or not, and those git does not know yet
//! (tests/fixtures/terminal/diff-panel-120x40.json).
//!
//! git runs as it does for a command's files ([`super`]): in a git directory of Ryuzi's own, over a
//! copy of the index, so nothing the repository's configuration names is started and nothing is
//! written to the repository.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use super::super::super::{files, temporary};
use super::super::unattended::{self, Unfinished};
use super::{index, Layout, Own, Stopped};
use crate::domain::patch::{Hunk, Kind, Line};
use crate::domain::working_diff::{
    cut, Body, ChangedFile, Changes, Placed, WorkingDiff, MOST_BYTES, MOST_CHANGED, MOST_LISTED,
};

/// How long one git may take, and all of them.
const LIMIT: Duration = Duration::from_secs(5);
const WHOLE: Duration = Duration::from_secs(15);
/// The most git may print of the names of the files, and of the changes of all of them at once.
const MOST_NAMED: usize = 20_000_000;
const MOST_TOGETHER: usize = 8_000_000;
/// Of how many new files the time they were written is looked at, to list the latest.
const MOST_LOOKED_AT: usize = 500;

/// How git is asked for changes: with no program of the repository's.
const DIFF: [&str; 7] = [
    "--literal-pathspecs",
    "-c",
    "core.quotePath=false",
    "diff",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
];

/// Whether `folder` is in a repository.
pub fn in_repository(folder: &Path) -> bool {
    files::repository_root(folder).is_some()
}

/// The uncommitted changes of the repository around `folder`, unless `stopped` ends it early. Of
/// more new files than are listed, those written after `since` come first. It waits for git: never
/// on the thread that draws.
pub fn working_diff(
    folder: &Path,
    since: Option<SystemTime>,
    stopped: &(dyn Fn() -> bool + Sync),
) -> WorkingDiff {
    let started = Instant::now();
    let late = || stopped() || started.elapsed() > WHOLE;
    let Some(root) = files::repository_root(folder) else {
        return WorkingDiff::Unavailable(None);
    };
    let changes =
        temporary::directory().and_then(|temporary| read(&root, &temporary, since, &late));
    changes.unwrap_or(WorkingDiff::Unavailable(Some(root)))
}

/// The changes of the repository at `root`; `temporary` holds Ryuzi's own git directory meanwhile.
fn read(
    root: &Path,
    temporary: &Path,
    since: Option<SystemTime>,
    stopped: Stopped<'_>,
) -> Option<WorkingDiff> {
    let layout = Layout::read(root, temporary, stopped)?;
    if layout.under_way() {
        return Some(WorkingDiff::Merging(root.to_owned()));
    }
    let own = Own::create(&layout, temporary, "* -filter\n")?;
    let copy = own.copy("index", &index(&layout)?, &layout)?;
    let ask = |args: &[&str], most: usize| {
        let command = layout.command(&own.0, &copy, args);
        let output = unattended::run_alone(command, LIMIT, most, stopped)?;
        match output.status.success() {
            true => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
            false => Err(Unfinished::Failed(std::io::Error::other("git failed"))),
        }
    };
    let committed = layout.commit.is_some();
    let base = match layout.commit.clone() {
        Some(commit) => commit,
        // The tree without a file.
        None => ask(&["hash-object", "-t", "tree", "--stdin"], MOST_NAMED).ok()?,
    };
    let base = base.trim();

    let args = [
        &DIFF[..],
        &[
            "-M",
            "--ignore-submodules=dirty",
            "--numstat",
            "-z",
            base,
            "--",
        ],
    ];
    let mut listed = counted(&ask(&args.concat(), MOST_NAMED).ok()?)?;
    let mut changes = Changes {
        root: root.to_owned(),
        committed,
        files: listed.len(),
        added: listed.iter().map(|file| file.added).sum(),
        removed: listed.iter().map(|file| file.removed).sum(),
        listed: Vec::new(),
    };
    let few = listed.len() <= MOST_CHANGED;
    listed.truncate(MOST_LISTED);
    // Before the first commit only what was added is shown (the `diff-no-commit` case).
    if committed {
        let others = ["ls-files", "-z", "--others", "--exclude-standard"];
        let others = ask(&others, MOST_NAMED).ok()?;
        let ours = |path: &str| {
            let ours = layout.ours.as_deref();
            ours.is_some_and(|ours| path.starts_with(ours))
        };
        let others = others.split('\0');
        let mut others: Vec<&str> = others
            .filter(|path| !path.is_empty() && !ours(path))
            .collect();
        changes.files += others.len();
        let room = MOST_LISTED.saturating_sub(listed.len());
        if let Some(since) = since.filter(|_| others.len() > room) {
            let looked = others.len().min(MOST_LOOKED_AT);
            others[..looked]
                .sort_by_cached_key(|path| written(&root.join(path)).is_none_or(|at| at < since));
        }
        listed.extend(others.into_iter().take(room).map(|path| ChangedFile {
            path: path.to_owned(),
            before: None,
            added: 0,
            removed: 0,
            body: Body::Untracked,
            modified: None,
        }));
        if few {
            read_lines(&mut listed, base, ask);
        }
    }
    if few {
        listed.sort_by(|one, other| one.path.cmp(&other.path));
        for file in &mut listed {
            file.modified = written(&root.join(&file.path));
        }
        changes.listed = listed;
    }
    Some(WorkingDiff::Read(changes))
}

/// When the file at `path` was last written.
fn written(path: &Path) -> Option<SystemTime> {
    std::fs::symlink_metadata(path).ok()?.modified().ok()
}

impl Layout {
    /// Whether a merge, a rebase, a cherry-pick or a revert is not finished.
    fn under_way(&self) -> bool {
        let Some(git) = self.index.parent() else {
            return false;
        };
        let steps = ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"];
        steps.iter().any(|name| git.join(name).is_file())
            || git.join("rebase-merge").is_dir()
            || git.join("rebase-apply").join("rebasing").is_file()
    }
}

/// The files of `git diff --numstat -z`, with no lines yet.
fn counted(told: &str) -> Option<Vec<ChangedFile>> {
    let mut files = Vec::new();
    let mut words = told.split('\0');
    while let Some(word) = words.next().filter(|word| !word.is_empty()) {
        // `<added>\t<removed>\t<path>`; a renamed file's two paths follow on their own.
        let mut parts = word.splitn(3, '\t');
        let (added, removed, path) = (parts.next()?, parts.next()?, parts.next()?);
        let (before, path) = match path {
            "" => (Some(words.next()?.to_owned()), words.next()?),
            path => (None, path),
        };
        let binary = added == "-";
        files.push(ChangedFile {
            path: path.to_owned(),
            before,
            added: added.parse().unwrap_or(0),
            removed: removed.parse().unwrap_or(0),
            body: if binary { Body::Binary } else { Body::Empty },
            modified: None,
        });
    }
    Some(files)
}

/// Reads the lines of the text files among `files` that kept their name.
fn read_lines(
    files: &mut [ChangedFile],
    base: &str,
    ask: impl Fn(&[&str], usize) -> Result<String, Unfinished>,
) {
    let wanted = |file: &ChangedFile| {
        file.body == Body::Empty && file.before.is_none() && file.added + file.removed > 0
    };
    let patch = |paths: &[&str], most: usize| {
        let args = [
            "--no-renames",
            "--ignore-submodules=dirty",
            "--submodule=short",
            base,
            "--",
        ];
        ask(&[&DIFF[..], &args, paths].concat(), most)
    };
    let paths: Vec<String> = (files.iter())
        .filter(|file| wanted(file))
        .map(|file| file.path.clone())
        .collect();
    if paths.is_empty() {
        return;
    }
    let all: Vec<&str> = paths.iter().map(String::as_str).collect();
    let mut bodies: HashMap<&str, Body> = HashMap::new();
    match patch(&all, MOST_TOGETHER) {
        Ok(told) => bodies.extend(all.iter().copied().zip(bodies_of(&told, &all))),
        // Too much together: one by one.
        Err(Unfinished::Overflowed) => {
            for path in all.iter().copied() {
                let body = match patch(&[path], MOST_BYTES) {
                    Ok(told) => bodies_of(&told, &[path]).remove(0),
                    Err(Unfinished::Overflowed) => Body::Large,
                    Err(_) => Body::Unavailable,
                };
                bodies.insert(path, body);
            }
        }
        Err(_) => {}
    }
    for file in files.iter_mut().filter(|file| wanted(file)) {
        file.body = (bodies.remove(file.path.as_str())).unwrap_or(Body::Unavailable);
    }
}

/// What the patch `told` says of each of `paths`.
fn bodies_of(told: &str, paths: &[&str]) -> Vec<Body> {
    let mut found: HashMap<&str, &str> = HashMap::new();
    let mut starts: Vec<usize> = told
        .match_indices("\ndiff --git ")
        .map(|(at, _)| at + 1)
        .collect();
    if told.starts_with("diff --git ") {
        starts.insert(0, 0);
    }
    let ends = starts.iter().skip(1).copied().chain([told.len()]);
    for (start, end) in starts.iter().copied().zip(ends) {
        let patch = &told[start..end];
        // The names stand before the first hunk. A tab ends one with a space in it.
        let head = patch.find("\n@@ ").map_or(patch, |at| &patch[..at]);
        let named = |mark: &str| {
            let line = head.lines().find_map(|line| line.strip_prefix(mark))?;
            Some(line.trim_end_matches('\t'))
        };
        if let Some(path) = named("+++ b/").or_else(|| named("--- a/")) {
            found.insert(path, patch);
        }
    }
    let body = |path: &&str| match found.get(path) {
        None => Body::Unavailable,
        Some(patch) if patch.len() > MOST_BYTES => Body::Large,
        Some(patch) => {
            let (hunks, cut) = cut(hunks_of(patch));
            Body::Lines { hunks, cut }
        }
    };
    paths.iter().map(body).collect()
}

/// The hunks of a file's `patch`.
fn hunks_of(patch: &str) -> Vec<Placed> {
    let mut hunks: Vec<Placed> = Vec::new();
    for line in patch.split_inclusive('\n') {
        let line = line.strip_suffix('\n').unwrap_or(line);
        // `@@ -<start>,<count> +<start>,<count> @@ <section>`
        if let Some(places) = line.strip_prefix("@@ -") {
            let start = |place: &str| place.split([',', ' ']).next()?.parse().ok();
            let starts =
                (places.split_once(" +")).and_then(|(old, new)| Some((start(old)?, start(new)?)));
            if let Some((old_start, new_start)) = starts {
                let lines = Vec::new();
                hunks.push(Placed {
                    new_start,
                    hunk: Hunk { old_start, lines },
                });
            }
            continue;
        }
        let kind = match line.as_bytes().first() {
            Some(b' ') => Kind::Context,
            Some(b'+') => Kind::Added,
            Some(b'-') => Kind::Removed,
            // `\ No newline at end of file`
            _ => continue,
        };
        if let Some(placed) = hunks.last_mut() {
            let text = line[1..]
                .strip_suffix('\r')
                .unwrap_or(&line[1..])
                .to_owned();
            placed.hunk.lines.push(Line { kind, text });
        }
    }
    hunks
}

#[cfg(test)]
mod tests;
