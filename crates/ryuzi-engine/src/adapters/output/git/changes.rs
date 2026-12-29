//! What a shell command changes in the files of the repository around its folder (F08 R6), told
//! from the state of the files before it and after it. git says which files differ from the index
//! and which it does not know, at each of the two; the contents of those that differed before are
//! held meanwhile, and those of the others are the index's.
//!
//! git runs with a git directory of Ryuzi's own beside the repository's index and objects, so that
//! no filter, hook, monitor, pager or diff program that the repository's configuration names is
//! started, and it writes nothing to the repository: the index is read from a copy. The
//! comparator keeps such a directory too (chunk-apeq4vjx.js; by static reading), and compares two
//! trees it writes there.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::super::files;
use super::unattended::{self, Unfinished};
use crate::domain::patch;
use crate::domain::shell_diff::{
    Change, FileDiff, ShellDiff, MOST_CHARS, MOST_FILES, MOST_LINES, MOST_NAMES,
};

pub mod working;

/// How long the files may be read before a command, and after it. Longer than that a command is
/// not kept waiting: it has no diff then.
const LIMIT: Duration = Duration::from_secs(2);
/// After so many reads that did not end in time a repository is left alone.
const MOST_LATE: u32 = 2;
/// The most git may print of the files that differ, and of the index.
const MOST_LISTED: usize = 5_000_000;
const MOST_INDEXED: usize = 64_000_000;
/// The largest file whose lines are compared, and how much of the files that differed before a
/// command is held.
const MOST_FILE: u64 = 1_000_000;
const MOST_HELD: u64 = 32_000_000;
const MOST_HELD_FILES: usize = 2_000;
/// How many contents of the index are asked for at once.
const ROUND: usize = 12;

/// The settings of the repository that decide how a file on the disk compares with the index.
/// None of them names a program.
const TOLD: &str = r"^core\.(ignorecase|symlinks|filemode|precomposeunicode|longpaths|autocrlf|eol|checkstat|trustctime)$";

/// The repositories commands ran in.
#[derive(Default)]
pub(in crate::adapters::output) struct Repositories {
    known: HashMap<PathBuf, Known>,
}

struct Known {
    layout: Option<Arc<Layout>>,
    late: u32,
}

/// Where a repository keeps what git needs to compare its files.
struct Layout {
    git: PathBuf,
    root: PathBuf,
    index: PathBuf,
    objects: PathBuf,
    exclude: PathBuf,
    /// The configuration of Ryuzi's own git directory.
    config: String,
}

/// Whether the command is no longer wanted.
type Stopped<'a> = &'a (dyn Fn() -> bool + Sync);

/// A path in the repository, with `/` between its parts.
type Name = String;

/// What the disk holds of a file: its content unless that is too much to hold.
#[derive(Clone)]
struct Held {
    stamp: Option<(u64, SystemTime)>,
    content: Content,
}

#[derive(Clone)]
enum Content {
    /// There is no such file.
    Missing,
    Bytes(Arc<[u8]>),
    /// Too large to compare its lines, or not a file.
    Unread,
}

/// The files before a command ran.
pub(in crate::adapters::output) struct Before {
    layout: Arc<Layout>,
    /// Ryuzi's own git directory, removed with this.
    own: Own,
    temporary: PathBuf,
    index: Vec<u8>,
    differing: BTreeMap<Name, Held>,
}

impl Repositories {
    /// The state of the files around `cwd` before a command: none outside a repository, without
    /// git and in a repository that was too slow before, and no [`Before`] when it could not be read
    /// in time. `stopped` ends it early.
    pub(in crate::adapters::output) fn before(
        &mut self,
        cwd: &Path,
        temporary: &Path,
        stopped: Stopped<'_>,
    ) -> Option<Option<Before>> {
        let root = files::repository_root(cwd)?;
        let known = self.known.entry(root.clone()).or_insert_with(|| Known {
            layout: Layout::read(&root, stopped).map(Arc::new),
            late: 0,
        });
        if known.late >= MOST_LATE {
            return None;
        }
        let layout = known.layout.clone()?;
        let before = Before::read(layout, temporary, stopped);
        if before.is_none() && !stopped() {
            known.late += 1;
        }
        Some(before)
    }

    /// What changed since `before`.
    pub(in crate::adapters::output) fn since(
        &mut self,
        before: &Before,
        stopped: Stopped<'_>,
    ) -> ShellDiff {
        before.changes(stopped).unwrap_or_else(|| {
            if let Some(known) = self.known.get_mut(&before.layout.root) {
                known.late += u32::from(!stopped());
            }
            ShellDiff::unavailable()
        })
    }
}

impl Layout {
    fn read(root: &Path, stopped: Stopped<'_>) -> Option<Self> {
        let git = files::find_on_path("git.exe").or_else(|| files::find_on_path("git"))?;
        let ask = |args: &[&str]| {
            let command = unattended::command(&git, root, args);
            let output = unattended::run_at_once(command, LIMIT, stopped).ok()?;
            Some((output.status.success(), output.stdout))
        };
        // It fails for a repository of another owner, which git does not trust.
        let (known, told) = ask(&[
            "rev-parse",
            "--show-object-format",
            "--absolute-git-dir",
            "--git-common-dir",
        ])?;
        if !known {
            return None;
        }
        let told = String::from_utf8(told).ok()?;
        let mut told = told.lines();
        let (format, own, shared) = (told.next()?, told.next()?, told.next()?);
        let own = PathBuf::from(own);
        let shared = root.join(shared);
        let mut config = String::from("[core]\n\tbare = false\n");
        let mut set = |name: &str, value: &str| {
            let value = value.replace('\\', "\\\\").replace('"', "\\\"");
            config.push_str(&format!("\t{name} = \"{value}\"\n"));
        };
        let settings = [
            &["config", "-z", "--get-regexp", TOLD][..],
            &[
                "config",
                "-z",
                "--type=path",
                "--get-regexp",
                r"^core\.excludesfile$",
            ],
        ];
        for args in settings {
            let (_, told) = ask(args)?;
            for entry in String::from_utf8_lossy(&told).split('\0') {
                if let Some((name, value)) = entry.split_once('\n') {
                    set(name.strip_prefix("core.").unwrap_or(name), value);
                }
            }
        }
        if format != "sha1" {
            config = format!(
                "[extensions]\n\tobjectformat = {format}\n{config}\trepositoryformatversion = 1\n"
            );
        }
        Some(Self {
            root: root.to_path_buf(),
            index: own.join("index"),
            objects: shared.join("objects"),
            exclude: shared.join("info").join("exclude"),
            git,
            config,
        })
    }

    /// git for `args` over the index file `index`, with the git directory `own` in the place of
    /// the repository's.
    fn command(&self, own: &Path, index: &Path, args: &[&str]) -> Command {
        let mut command = unattended::command(&self.git, &self.root, args);
        command
            .env("GIT_DIR", own)
            .env("GIT_WORK_TREE", &self.root)
            .env("GIT_INDEX_FILE", index)
            .env("GIT_OBJECT_DIRECTORY", &self.objects)
            .env("GIT_CONFIG_GLOBAL", own.join("none"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env_remove("GIT_CONFIG_PARAMETERS")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_NAMESPACE")
            .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
            .env_remove("GIT_EXTERNAL_DIFF");
        command
    }

    /// The files that differ from `index`, each with the object of the index it differs from, or
    /// none for one git does not know.
    fn differing(
        &self,
        own: &Path,
        index: &Path,
        stopped: Stopped<'_>,
    ) -> Option<BTreeMap<Name, Option<String>>> {
        const TRACKED: [&str; 9] = [
            "diff",
            "--raw",
            "-z",
            "--no-abbrev",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--ignore-submodules=all",
        ];
        const OTHERS: [&str; 4] = ["ls-files", "-z", "--others", "--exclude-standard"];
        let ask = |args: &[&str]| self.output(self.command(own, index, args), MOST_LISTED, stopped);
        let (tracked, others) = std::thread::scope(|scope| {
            let others = scope.spawn(|| ask(&OTHERS));
            (ask(&TRACKED), others.join().ok().flatten())
        });
        let mut found = BTreeMap::new();
        let tracked = String::from_utf8(tracked?).ok()?;
        let mut words = tracked.split('\0');
        while let (Some(entry), Some(path)) = (words.next(), words.next()) {
            // `:<mode> <mode> <object> <object> <status>`; a submodule is no file.
            let mut entry = entry.trim_start_matches(':').split(' ');
            let mode = entry.next()?;
            let object = entry.nth(1)?;
            if mode == "160000" {
                continue;
            }
            let known = object.bytes().any(|c| c != b'0').then(|| object.to_owned());
            let said = found.entry(path.to_owned()).or_insert(None);
            *said = known.or(said.take());
        }
        for path in String::from_utf8(others?).ok()?.split('\0') {
            // A folder is another repository's.
            if !path.is_empty() && !path.ends_with('/') {
                found.entry(path.to_owned()).or_insert(None);
            }
        }
        Some(found)
    }

    /// The objects of all files in `index`.
    fn indexed(
        &self,
        own: &Path,
        index: &Path,
        stopped: Stopped<'_>,
    ) -> Option<HashMap<Name, String>> {
        let args = ["ls-files", "-z", "--stage"];
        let listed = self.output(self.command(own, index, &args), MOST_INDEXED, stopped)?;
        let listed = String::from_utf8(listed).ok()?;
        let entries = listed.split('\0').filter_map(|entry| {
            // `<mode> <object> <stage>\t<path>`
            let (entry, path) = entry.split_once('\t')?;
            let mut entry = entry.split(' ');
            (entry.next()? != "160000").then_some((path.to_owned(), entry.next()?.to_owned()))
        });
        Some(entries.collect())
    }

    /// What of `objects` can be read: those too large together are left out.
    fn contents(
        &self,
        own: &Path,
        objects: &BTreeSet<&str>,
        stopped: Stopped<'_>,
    ) -> Option<HashMap<String, Content>> {
        if objects.is_empty() {
            return Some(HashMap::new());
        }
        let most = MOST_FILE as usize * 4;
        let ask = |objects: &BTreeSet<&str>| -> Result<HashMap<String, Content>, bool> {
            let list = own.join("objects.txt");
            let mut lines = objects.iter().copied().collect::<Vec<_>>().join("\n");
            lines.push('\n');
            let input = fs::write(&list, lines).and_then(|()| fs::File::open(&list));
            let mut command = self.command(own, &self.index, &["cat-file", "--batch"]);
            command.stdin(input.map_err(|_| false)?);
            match unattended::run_capped(command, LIMIT, most, stopped) {
                Ok(output) if output.status.success() => batch(&output.stdout).ok_or(false),
                Err(Unfinished::Overflowed) => Err(true),
                _ => Err(false),
            }
        };
        match ask(objects) {
            Ok(contents) => Some(contents),
            // Too much together: one by one.
            Err(true) => objects
                .iter()
                .map(|object| match ask(&BTreeSet::from([*object])) {
                    Ok(contents) => contents.into_iter().next(),
                    Err(true) => Some(((*object).to_owned(), Content::Unread)),
                    Err(false) => None,
                })
                .collect(),
            Err(false) => None,
        }
    }

    fn output(&self, command: Command, most: usize, stopped: Stopped<'_>) -> Option<Vec<u8>> {
        let output = unattended::run_capped(command, LIMIT, most, stopped).ok()?;
        output.status.success().then_some(output.stdout)
    }

    fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
        let found = fs::symlink_metadata(path).ok()?;
        Some((found.len(), found.modified().ok()?))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root
            .join(name.replace('/', std::path::MAIN_SEPARATOR_STR))
    }

    /// What the disk holds at `name` now, its content while `room` has place for it.
    fn held(&self, name: &str, room: &mut u64) -> Held {
        let path = self.file(name);
        let Ok(found) = fs::symlink_metadata(&path) else {
            return Held {
                stamp: None,
                content: Content::Missing,
            };
        };
        let stamp = found.modified().ok().map(|at| (found.len(), at));
        let fits = found.is_file() && found.len() <= MOST_FILE.min(*room);
        let content = match fits.then(|| fs::read(&path)).and_then(Result::ok) {
            Some(bytes) => {
                *room -= found.len();
                Content::Bytes(bytes.into())
            }
            None => Content::Unread,
        };
        Held { stamp, content }
    }
}

/// The contents `git cat-file --batch` printed.
fn batch(mut printed: &[u8]) -> Option<HashMap<String, Content>> {
    let mut contents = HashMap::new();
    while !printed.is_empty() {
        let end = printed.iter().position(|c| *c == b'\n')?;
        let head = std::str::from_utf8(&printed[..end]).ok()?;
        printed = &printed[end + 1..];
        let mut head = head.split(' ');
        let object = head.next()?.to_owned();
        let content = match (head.next()?, head.next()) {
            (_, Some(size)) => {
                let size: usize = size.parse().ok()?;
                let content = Content::Bytes(printed.get(..size)?.into());
                printed = printed.get(size + 1..)?;
                content
            }
            // `<object> missing`: a clone without all objects.
            _ => Content::Unread,
        };
        contents.insert(object, content);
    }
    Some(contents)
}

/// A git directory of Ryuzi's own, whose attributes take the place of the repository's.
struct Own(PathBuf);

impl Own {
    fn create(layout: &Layout, temporary: &Path, attributes: &str) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!(
            "bash-diff-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let own = Self(temporary.join(name));
        fs::create_dir_all(temporary).ok()?;
        fs::create_dir(&own.0).ok()?;
        for folder in ["info", "refs", "objects"] {
            fs::create_dir(own.0.join(folder)).ok()?;
        }
        let write = |name: &str, text: &str| fs::write(own.0.join(name), text).ok();
        write("HEAD", "ref: refs/heads/none\n")?;
        write("config", &layout.config)?;
        write("info/attributes", attributes)?;
        if let Ok(exclude) = fs::read(&layout.exclude) {
            fs::write(own.0.join("info/exclude"), exclude).ok()?;
        }
        Some(own)
    }

    /// The copy `name` of the repository's index, `bytes`, as old as that is: git compares the
    /// times of the files with the index's own.
    fn copy(&self, name: &str, bytes: &[u8], layout: &Layout) -> Option<PathBuf> {
        let copy = self.0.join(name);
        // A repository has no index before its first `git add`.
        if bytes.is_empty() {
            return Some(copy);
        }
        let mut file = fs::File::create(&copy).ok()?;
        file.write_all(bytes).ok()?;
        if let Ok(at) = fs::metadata(&layout.index).and_then(|found| found.modified()) {
            file.set_modified(at).ok()?;
        }
        Some(copy)
    }

    /// When this was made: before the command started.
    fn age(&self) -> Option<SystemTime> {
        fs::metadata(self.0.join("HEAD")).ok()?.modified().ok()
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The index of a repository, empty before its first `git add`.
fn index(layout: &Layout) -> Option<Vec<u8>> {
    match fs::read(&layout.index) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    }
}

/// A file the command may have changed.
struct Candidate {
    name: Name,
    old: Old,
    new: Held,
}

enum Old {
    Held(Content),
    /// The index's object, whose content may stand on the disk with other line ends.
    Object(String),
}

impl Before {
    fn read(layout: Arc<Layout>, temporary: &Path, stopped: Stopped<'_>) -> Option<Self> {
        let own = Own::create(
            &layout,
            temporary,
            "* -filter -diff -ident -working-tree-encoding\n",
        )?;
        let index = index(&layout)?;
        let copy = own.copy("index", &index, &layout)?;
        let listed = layout.differing(&own.0, &copy, stopped)?;
        let mut room = MOST_HELD;
        let differing = listed
            .into_keys()
            .enumerate()
            .map(|(at, name)| {
                if at == MOST_HELD_FILES {
                    room = 0;
                }
                let held = layout.held(&name, &mut room);
                (name, held)
            })
            .collect();
        Some(Self {
            layout,
            own,
            temporary: temporary.to_path_buf(),
            index,
            differing,
        })
    }

    fn changes(&self, stopped: Stopped<'_>) -> Option<ShellDiff> {
        let layout = &*self.layout;
        let after = index(layout)?;
        let same = after == self.index;
        let copy = match same {
            true => self.own.0.join("index"),
            false => self.own.copy("index-after", &after, layout)?,
        };
        let listed = layout.differing(&self.own.0, &copy, stopped)?;
        let mut indexed = HashMap::new();
        let mut now = HashMap::new();
        match same {
            true => {
                for (name, object) in &listed {
                    if let Some(object) = object {
                        indexed.insert(name.clone(), object.clone());
                    }
                }
            }
            false => {
                indexed = layout.indexed(&self.own.0, &self.own.0.join("index"), stopped)?;
                now = layout.indexed(&self.own.0, &copy, stopped)?;
            }
        }
        let mut names: BTreeSet<&Name> = self.differing.keys().chain(listed.keys()).collect();
        if !same {
            let other = indexed
                .iter()
                .filter(|(name, object)| now.get(*name) != Some(object));
            names.extend(other.map(|(name, _)| name));
            names.extend(now.keys().filter(|name| !indexed.contains_key(*name)));
        }
        // A file that a changed ignore rule brought to light was there before.
        let revealing = names
            .iter()
            .any(|name| name.rsplit('/').next() == Some(".gitignore"));
        let mut room = MOST_HELD;
        let mut candidates = Vec::new();
        for name in names {
            let held = self.differing.get(name);
            let stamp = held.and_then(|held| held.stamp);
            let path = layout.file(name);
            // Ryuzi's own files, when its temporary folder lies in the repository.
            if path.starts_with(&self.temporary) {
                continue;
            }
            if stamp.is_some() && stamp == Layout::stamp(&path) {
                continue;
            }
            let new = layout.held(name, &mut room);
            let old = match (held, indexed.get(name)) {
                (Some(held), _) => Old::Held(held.content.clone()),
                (None, Some(object)) => Old::Object(object.clone()),
                (None, None) => Old::Held(Content::Missing),
            };
            let was = matches!(old, Old::Held(Content::Missing));
            let made = |at: SystemTime| self.own.age().is_none_or(|start| at >= start);
            if was && revealing && !new.stamp.is_some_and(|(_, at)| made(at)) {
                continue;
            }
            candidates.push(Candidate {
                name: name.clone(),
                old,
                new,
            });
        }
        self.compare(candidates, stopped)
    }

    /// The diff of `candidates`, the contents of the index read a few at a time.
    fn compare(&self, candidates: Vec<Candidate>, stopped: Stopped<'_>) -> Option<ShellDiff> {
        let mut diff = ShellDiff::default();
        let (mut lines, mut total) = (0, 0);
        for round in candidates.chunks(ROUND) {
            let objects = round.iter().filter_map(|candidate| match &candidate.old {
                Old::Object(object) if diff.files.len() < MOST_FILES => Some(object.as_str()),
                _ => None,
            });
            let contents = self
                .layout
                .contents(&self.own.0, &objects.collect(), stopped)?;
            for Candidate { name, old, new } in round {
                let from_index = matches!(old, Old::Object(_));
                let old = match old {
                    Old::Held(content) => content.clone(),
                    Old::Object(object) => contents.get(object).cloned().unwrap_or(Content::Unread),
                };
                let change = match (&old, &new.content) {
                    (Content::Missing, Content::Missing) => continue,
                    (Content::Missing, _) => Change::Created,
                    (_, Content::Missing) => Change::Deleted,
                    _ => Change::Updated,
                };
                let texts = (text(&old), text(&new.content));
                if let (Content::Bytes(old), Content::Bytes(new)) = (&old, &new.content) {
                    let ends_alone = || match &texts {
                        (Some(old), Some(new)) => from_index && same_lines(old, new),
                        _ => false,
                    };
                    if old == new || ends_alone() {
                        continue;
                    }
                }
                total += 1;
                let path = self.layout.file(name).to_string_lossy().into_owned();
                if diff.changed.len() < MOST_NAMES {
                    match change {
                        Change::Updated => {}
                        Change::Created => diff.created.push(path.clone()),
                        Change::Deleted => diff.deleted.push(path.clone()),
                    }
                    diff.changed.push(path.clone());
                }
                let (Some(old), Some(new)) = texts else {
                    continue;
                };
                if diff.files.len() == MOST_FILES {
                    continue;
                }
                // The disk's line ends may be other ones than the index's.
                let hunks = match from_index {
                    true => patch::hunks(&old.replace("\r\n", "\n"), &new.replace("\r\n", "\n")),
                    false => patch::hunks(&old, &new),
                };
                let count: usize = hunks.iter().map(|hunk| hunk.lines.len()).sum();
                let chars = hunks.iter().flat_map(|hunk| &hunk.lines);
                let chars: usize = chars.map(|line| line.text.chars().count() + 1).sum();
                if hunks.is_empty() || lines + count > MOST_LINES || chars > MOST_CHARS {
                    continue;
                }
                lines += count;
                diff.files.push(FileDiff {
                    path,
                    change,
                    hunks,
                });
            }
        }
        diff.more = total - diff.files.len();
        Some(diff)
    }
}

/// The text of a content: empty for a file that is not there, none for a binary one, as git tells
/// it by a zero byte near its start, and for one that was not read.
fn text(content: &Content) -> Option<String> {
    match content {
        Content::Missing => Some(String::new()),
        Content::Bytes(bytes) if !bytes.iter().take(8000).any(|c| *c == 0) => {
            Some(String::from_utf8_lossy(bytes).into_owned())
        }
        _ => None,
    }
}

fn same_lines(old: &str, new: &str) -> bool {
    old.replace("\r\n", "\n") == new.replace("\r\n", "\n")
}

#[cfg(test)]
mod tests;
