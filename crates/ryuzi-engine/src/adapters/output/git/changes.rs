//! What a shell command changes in the files of the repository around its folder (F08 R6), told
//! from the state of the files before it and after it. One `git status` at each of the two says
//! which files differ from the index, which it does not know, and how the index differs from a
//! commit that both are compared with. The contents of the files that differed before are held
//! meanwhile, and those of the others are the index's.
//!
//! git runs with a git directory of Ryuzi's own beside the repository's index and objects, so that
//! no filter, hook, monitor, pager or diff program that the repository's configuration names is
//! started, and it writes nothing to the repository: the index is read from a copy, which git may
//! refresh. The comparator keeps such a directory too (chunk-apeq4vjx.js; by static reading), and
//! compares two trees it writes there.
//!
//! What a command waits for has one limit before it and one after it ([`LIMIT`]), whatever is read
//! in it, and Esc ends it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::env;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant, SystemTime};

use super::super::files;
use super::unattended::{self, Unfinished};
use crate::domain::patch;
use crate::domain::shell_diff::{
    Change, FileDiff, ShellDiff, MOST_CHARS, MOST_FILES, MOST_LINES, MOST_NAMES,
};

pub mod working;

/// How long the files may be read before a command, and after it, each as a whole. Longer than
/// that a command is not kept waiting: it has no diff then.
const LIMIT: Duration = Duration::from_secs(2);
/// How long files are read to show their lines. Those after it are counted.
const SHOWING: Duration = Duration::from_secs(1);
/// After so many reads that did not end in time a repository is left alone.
const MOST_LATE: u32 = 2;
/// The most git may print of the files that differ.
const MOST_LISTED: usize = 64_000_000;
/// The largest file whose lines are compared, and how much of the files that differed before a
/// command is held.
const MOST_FILE: u64 = 1_000_000;
const MOST_HELD: u64 = 32_000_000;
const MOST_HELD_FILES: usize = 2_000;
/// How many contents of the index are asked for at once, first and at most, and how many bytes
/// they may have together.
const ROUND: usize = 12;
const MOST_ROUND: usize = 768;
const MOST_ASKED: usize = 16_000_000;

/// The settings that decide how a file on the disk compares with the index, and which files are
/// left out. None of them names a program.
const TOLD: &str = r"^core\.(ignorecase|symlinks|filemode|sparsecheckout|precomposeunicode|longpaths|autocrlf|eol|checkstat|trustctime|excludesfile)$";

/// The start of the name of a git directory of Ryuzi's own.
const OWN: &str = "bash-diff-";
/// How old one is that a killed process left behind: no command runs so long.
const LEFT_BEHIND: Duration = Duration::from_secs(24 * 60 * 60);
/// What stands for the commit when there is none.
const NO_COMMIT: &str = "ref: refs/heads/none";

/// The repositories commands ran in.
#[derive(Default)]
pub(in crate::adapters::output) struct Repositories {
    known: HashMap<PathBuf, Known>,
}

#[derive(Default)]
struct Known {
    /// None until it was read; `Some(None)` for a repository git does not read.
    layout: Option<Option<Arc<Layout>>>,
    late: u32,
    /// What the files held that differed before the last command. One that kept its size and time
    /// is not read again.
    held: Arc<BTreeMap<Name, Held>>,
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
    /// The commit the index is compared with: the last one when this was read. Any other would do,
    /// but the more the index differs from it, the more git has to tell.
    commit: Option<String>,
    /// Whether git could not read that commit, as in a clone without all objects.
    unread: AtomicBool,
    /// How the names of Ryuzi's own temporary files start when they lie in the repository.
    ours: Option<Name>,
}

/// Whether the command is no longer wanted, or there is no time left.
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

/// What git says of the files of a repository.
#[derive(Default)]
struct Status {
    /// The files that differ from the index and those git does not know, each with whether it is
    /// gone from the disk.
    differing: BTreeMap<Name, bool>,
    /// The objects of the files that differ from the index or in the index.
    tracked: HashMap<Name, Objects>,
}

/// What the commit and the index hold of a file.
struct Objects {
    commit: Option<String>,
    index: Option<String>,
}

/// The files before a command ran.
pub(in crate::adapters::output) struct Before {
    layout: Arc<Layout>,
    /// Ryuzi's own git directory, removed with this.
    own: Own,
    index: Vec<u8>,
    status: Status,
    held: Arc<BTreeMap<Name, Held>>,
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
        let start = Instant::now();
        let over = || stopped() || start.elapsed() > LIMIT;
        let known = self.known.entry(root.clone()).or_default();
        if known.late >= MOST_LATE {
            return None;
        }
        if known.layout.is_none() {
            let layout = Layout::read(&root, temporary, &over);
            // One that was not read to its end says nothing of the repository.
            if layout.is_some() || !over() {
                known.layout = Some(layout.map(Arc::new));
            }
        }
        let before = match &known.layout {
            Some(layout) => Before::read(layout.clone()?, temporary, &known.held, &over),
            None => None,
        };
        match &before {
            Some(before) => known.held = before.held.clone(),
            None => known.late += u32::from(!stopped()),
        }
        Some(before)
    }

    /// What changed since `before`.
    pub(in crate::adapters::output) fn since(
        &mut self,
        before: &Before,
        stopped: Stopped<'_>,
    ) -> ShellDiff {
        let start = Instant::now();
        let over = || stopped() || start.elapsed() > LIMIT;
        before.changes(&over).unwrap_or_else(|| {
            if let Some(known) = self.known.get_mut(&before.layout.root) {
                known.late += u32::from(!stopped());
            }
            ShellDiff::unavailable()
        })
    }
}

impl Layout {
    fn read(root: &Path, temporary: &Path, stopped: Stopped<'_>) -> Option<Self> {
        let git = files::find_on_path("git.exe").or_else(|| files::find_on_path("git"))?;
        let ask = |args: &[&str]| {
            let mut command = unattended::command(&git, root, args);
            // A person's own settings count, but not a variable that names another repository.
            without_variables(&mut command, |name| name.starts_with("GIT_CONFIG_"));
            let output = unattended::run_alone(command, LIMIT, MOST_LISTED, stopped).ok()?;
            Some((output.status.success(), output.stdout))
        };
        let (places, settings) = std::thread::scope(|scope| {
            let settings = scope.spawn(|| ask(&["config", "-z", "--get-regexp", TOLD]));
            let places = ask(&[
                "rev-parse",
                "--show-object-format",
                "--absolute-git-dir",
                "--git-common-dir",
                "--revs-only",
                "HEAD",
            ]);
            (places, settings.join().ok().flatten())
        });
        // It fails for a repository of another owner, which git does not trust.
        let (_, told) = places.filter(|(known, _)| *known)?;
        let told = String::from_utf8(told).ok()?;
        let mut told = told.lines();
        let (format, own, shared) = (told.next()?, told.next()?, told.next()?);
        let own = PathBuf::from(own);
        let shared = root.join(shared);
        // Reads each folder of the disk once, where git knows how to.
        let mut config = String::from("[core]\n\tbare = false\n\tfscache = true\n");
        for entry in String::from_utf8_lossy(&settings?.1).split_terminator('\0') {
            // A name without a value says that it is so.
            let (name, value) = entry.split_once('\n').unwrap_or((entry, "true"));
            let name = name.strip_prefix("core.").unwrap_or(name);
            let value = value.replace('\\', "\\\\").replace('"', "\\\"");
            let value = value.replace('\n', "\\n");
            config.push_str(&format!("\t{name} = \"{value}\"\n"));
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
            git: itself(git),
            config,
            commit: told.next().map(str::to_owned),
            unread: AtomicBool::new(false),
            ours: ours(root, temporary),
        })
    }

    /// git for `args` over the index file `index`, with the git directory `own` in the place of
    /// the repository's.
    fn command(&self, own: &Path, index: &Path, args: &[&str]) -> Command {
        let mut command = unattended::command(&self.git, &self.root, args);
        without_variables(&mut command, |_| false);
        command
            .env("GIT_DIR", own)
            .env("GIT_WORK_TREE", &self.root)
            .env("GIT_INDEX_FILE", index)
            .env("GIT_OBJECT_DIRECTORY", &self.objects)
            .env("GIT_CONFIG_GLOBAL", own.join("none"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_COUNT", "0")
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_NO_REPLACE_OBJECTS", "1");
        command
    }

    /// The files that differ from `index`, a copy in `own`.
    fn status(&self, own: &Own, index: &Path, stopped: Stopped<'_>) -> Option<Status> {
        const ARGS: [&str; 7] = [
            "status",
            "--porcelain=v2",
            "-z",
            "--untracked-files=all",
            "--ignored=no",
            "--no-renames",
            "--ignore-submodules=all",
        ];
        let command = self.command(&own.0, index, &ARGS);
        let output = unattended::run_alone(command, LIMIT, MOST_LISTED, stopped).ok()?;
        let told = output.status.success().then_some(output.stdout)?;
        Status::read(&told, self.ours.as_deref())
    }

    /// What of `objects` can be read, asked for with the git directory `own`.
    fn contents(
        &self,
        own: &Path,
        objects: &[&str],
        stopped: Stopped<'_>,
    ) -> Option<HashMap<String, Content>> {
        if objects.is_empty() {
            return Some(HashMap::new());
        }
        let list = own.join("objects.txt");
        fs::write(&list, objects.join("\n") + "\n").ok()?;
        let mut command = self.command(own, &own.join("index"), &["cat-file", "--batch"]);
        command.stdin(fs::File::open(&list).ok()?);
        match unattended::run_alone(command, LIMIT, MOST_ASKED, stopped) {
            Ok(output) if output.status.success() => batch(&output.stdout),
            // Too much together.
            Err(Unfinished::Overflowed) => match objects {
                [object] => Some(HashMap::from([((*object).to_owned(), Content::Unread)])),
                objects => {
                    let (some, others) = objects.split_at(objects.len() / 2);
                    let mut contents = self.contents(own, some, stopped)?;
                    contents.extend(self.contents(own, others, stopped)?);
                    Some(contents)
                }
            },
            _ => None,
        }
    }

    fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
        let found = fs::symlink_metadata(path).ok()?;
        Some((found.len(), found.modified().ok()?))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root
            .join(name.replace('/', std::path::MAIN_SEPARATOR_STR))
    }
}

impl Status {
    /// Reads what `git status --porcelain=v2 -z` told, without the files whose names start with
    /// `ours`. A name that is not UTF-8 is left out: nothing here could show it.
    fn read(told: &[u8], ours: Option<&str>) -> Option<Self> {
        let mut status = Self::default();
        for entry in told.split(|c| *c == 0).filter(|entry| !entry.is_empty()) {
            let Ok(entry) = std::str::from_utf8(entry) else {
                continue;
            };
            let (kind, rest) = entry.split_once(' ')?;
            let count = match kind {
                // `<states> <sub> <mode> <mode> <mode> <commit> <index> <path>`
                "1" => 8,
                // `<states> <sub> <mode> <mode> <mode> <mode> <base> <ours> <theirs> <path>`
                "u" => 10,
                "?" => 1,
                _ => return None,
            };
            let words: Vec<&str> = rest.splitn(count, ' ').collect();
            let name = *words.last().filter(|_| words.len() == count)?;
            if ours.is_some_and(|ours| name.starts_with(ours)) {
                continue;
            }
            if kind == "?" {
                // A folder is another repository's.
                if !name.ends_with('/') {
                    status.differing.insert(name.to_owned(), false);
                }
                continue;
            }
            // A submodule is no file.
            if words[2..count - 3].contains(&"160000") {
                continue;
            }
            let known = |object: &str| {
                let known = object.bytes().any(|c| c != b'0');
                known.then(|| object.to_owned())
            };
            let objects = match kind {
                "1" => Objects {
                    commit: known(words[5]),
                    index: known(words[6]),
                },
                _ => Objects {
                    commit: known(words[7]),
                    index: None,
                },
            };
            let gone = match kind {
                "1" => words[0].ends_with('D'),
                _ => words[5] == "000000",
            };
            if kind == "u" || !words[0].ends_with('.') {
                status.differing.insert(name.to_owned(), gone);
            }
            status.tracked.insert(name.to_owned(), objects);
        }
        Some(status)
    }

    /// The object the index held of the file `name`. A file that this does not name is in the
    /// index as in the commit, which `other` names when the file differs from it there.
    fn indexed<'a>(&'a self, name: &str, other: &'a Self) -> Option<&'a str> {
        match (self.tracked.get(name), other.tracked.get(name)) {
            (Some(objects), _) => objects.index.as_deref(),
            (None, Some(objects)) => objects.commit.as_deref(),
            (None, None) => None,
        }
    }
}

/// Takes from `command` the variables for git that Ryuzi was started with, which could name another
/// repository, a program or a file to write to, but for those that `kept` names.
fn without_variables(command: &mut Command, kept: impl Fn(&str) -> bool) {
    // Where git's own programs are, and what an unattended git was given.
    const LEFT: [&str; 3] = ["GIT_EXEC_PATH", "GIT_TERMINAL_PROMPT", "GIT_ASKPASS"];
    for (name, _) in env::vars_os() {
        let told = name.to_string_lossy().to_ascii_uppercase();
        if told.starts_with("GIT_") && !LEFT.contains(&told.as_str()) && !kept(&told) {
            command.env_remove(name);
        }
    }
}

/// git itself in the place of `cmd\git.exe` or `bin\git.exe`, one of which Git for Windows puts on
/// the PATH. Those start the other as a second process, with variables for the programs git
/// starts, and none is started here.
fn itself(git: PathBuf) -> PathBuf {
    let folder = git.parent().filter(|_| cfg!(windows));
    let home = folder.and_then(Path::parent);
    let found = home.and_then(|home| {
        let kinds = ["mingw64", "clangarm64", "mingw32"].into_iter();
        let mut found = kinds.map(|kind| home.join(kind).join("bin").join("git.exe"));
        found.find(|git| git.is_file())
    });
    found.unwrap_or(git)
}

/// How the names of the files in `temporary` start in the repository at `root`, if it lies there.
fn ours(root: &Path, temporary: &Path) -> Option<Name> {
    fs::create_dir_all(temporary).ok()?;
    let (root, temporary) = (root.canonicalize().ok()?, temporary.canonicalize().ok()?);
    let mut name = String::new();
    for part in temporary.strip_prefix(&root).ok()?.components() {
        name.push_str(part.as_os_str().to_str()?);
        name.push('/');
    }
    Some(match name.is_empty() {
        true => OWN.to_owned(),
        false => name,
    })
}

impl Held {
    /// What the disk holds at `path` now, its content while `room` has place for it. A file that
    /// is as it was when `known` was read is not read again.
    fn read(path: &Path, room: &mut u64, known: Option<&Self>) -> Self {
        let Ok(found) = fs::symlink_metadata(path) else {
            return Self {
                stamp: None,
                content: Content::Missing,
            };
        };
        let stamp = found.modified().ok().map(|at| (found.len(), at));
        let fits = found.is_file() && found.len() <= MOST_FILE.min(*room);
        let known = known.filter(|known| stamp.is_some() && known.stamp == stamp);
        let content = match known.map(|known| &known.content) {
            Some(Content::Bytes(bytes)) if fits => Some(bytes.clone()),
            _ if fits => fs::read(path).ok().map(Arc::from),
            _ => None,
        };
        if content.is_some() {
            *room -= found.len();
        }
        Self {
            stamp,
            content: content.map_or(Content::Unread, Content::Bytes),
        }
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
                let bytes = printed.get(..size)?;
                printed = printed.get(size + 1..)?;
                match size as u64 <= MOST_FILE {
                    true => Content::Bytes(bytes.into()),
                    false => Content::Unread,
                }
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
        static SWEPT: Once = Once::new();
        SWEPT.call_once(|| {
            let temporary = temporary.to_path_buf();
            std::thread::spawn(move || sweep(&temporary));
        });
        fs::create_dir_all(temporary).ok()?;
        let own = Self::folder(temporary)?;
        for folder in ["info", "refs", "objects"] {
            fs::create_dir(own.0.join(folder)).ok()?;
        }
        let write = |name: &str, text: &str| fs::write(own.0.join(name), text).ok();
        let commit = layout.commit.as_deref();
        let commit = commit.filter(|_| !layout.unread.load(Ordering::Relaxed));
        write("HEAD", &format!("{}\n", commit.unwrap_or(NO_COMMIT)))?;
        write("config", &layout.config)?;
        write("info/attributes", attributes)?;
        if let Ok(exclude) = read_file(&layout.exclude) {
            fs::write(own.0.join("info/exclude"), exclude).ok()?;
        }
        Some(own)
    }

    /// A new folder in `temporary` that only this person reads.
    fn folder(temporary: &Path) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // A process that was killed may have had this one's number, and left its folders.
        for _ in 0..1000 {
            let next = NEXT.fetch_add(1, Ordering::Relaxed);
            let folder = temporary.join(format!("{OWN}{}-{next}", std::process::id()));
            #[cfg(unix)]
            let made = {
                use std::os::unix::fs::DirBuilderExt;
                fs::DirBuilder::new().mode(0o700).create(&folder)
            };
            #[cfg(not(unix))]
            let made = fs::create_dir(&folder);
            match made {
                Ok(()) => return Some(Self(folder)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(_) => return None,
            }
        }
        None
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
        self.copy_shared(bytes, layout)?;
        Some(copy)
    }

    /// Copies the files beside the repository's index that hold a part of it: a split index names
    /// one by its hash, after the word `link`.
    fn copy_shared(&self, index: &[u8], layout: &Layout) -> Option<()> {
        let Ok(folder) = fs::read_dir(layout.index.parent()?) else {
            return Some(());
        };
        for entry in folder.flatten() {
            let name = entry.file_name();
            let Some(hash) = name
                .to_str()
                .and_then(|name| name.strip_prefix("sharedindex."))
            else {
                continue;
            };
            let digits = hash.as_bytes().chunks(2);
            let hash =
                digits.map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
            let Some(hash) = hash
                .collect::<Option<Vec<u8>>>()
                .filter(|hash| hash.len() >= 20)
            else {
                continue;
            };
            let named = index.windows(hash.len()).any(|bytes| bytes == hash);
            if named && entry.path().is_file() {
                fs::copy(entry.path(), self.0.join(&name)).ok()?;
            }
        }
        Some(())
    }

    /// When this was made: before the command started.
    fn age(&self) -> Option<SystemTime> {
        fs::metadata(self.0.join("info")).ok()?.modified().ok()
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Removes from `temporary` the git directories that killed processes left there long ago.
fn sweep(temporary: &Path) {
    let Ok(folder) = fs::read_dir(temporary) else {
        return;
    };
    for entry in folder.flatten() {
        let name = entry.file_name();
        let numbers = name.to_str().and_then(|name| name.strip_prefix(OWN));
        let numbers = numbers.and_then(|numbers| numbers.split_once('-'));
        let number = |text: &str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
        let named = numbers.is_some_and(|(one, other)| number(one) && number(other));
        let old = |found: fs::Metadata| {
            let age = found.modified().ok().and_then(|at| at.elapsed().ok());
            found.is_dir() && age.is_some_and(|age| age > LEFT_BEHIND)
        };
        if named && fs::symlink_metadata(entry.path()).is_ok_and(old) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// What the file at `path` holds. Nothing else that may stand there is read: a pipe never answers.
fn read_file(path: &Path) -> std::io::Result<Vec<u8>> {
    match fs::metadata(path)?.is_file() {
        true => fs::read(path),
        false => Err(ErrorKind::InvalidInput.into()),
    }
}

/// The index of a repository, empty before its first `git add`.
fn index(layout: &Layout) -> Option<Vec<u8>> {
    match read_file(&layout.index) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    }
}

/// A file the command may have changed.
struct Candidate {
    path: PathBuf,
    old: Old,
    /// Whether it is on the disk now.
    there: bool,
    sure: Sure,
}

enum Old {
    Held(Content),
    /// The index's object, whose content may stand on the disk with other line ends.
    Object(String),
}

/// Whether the file changed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sure {
    /// git compared it with what it held before.
    Yes,
    /// The index holds another object of it, so most likely.
    Nearly,
    /// Its contents must be compared.
    No,
}

impl Before {
    fn read(
        layout: Arc<Layout>,
        temporary: &Path,
        known: &BTreeMap<Name, Held>,
        stopped: Stopped<'_>,
    ) -> Option<Self> {
        let own = Own::create(&layout, temporary, "* -filter -diff\n")?;
        let index = index(&layout)?;
        let copy = own.copy("index", &index, &layout)?;
        let mut status = layout.status(&own, &copy, stopped);
        if status.is_none() && layout.commit.is_some() && !stopped() {
            fs::write(own.0.join("HEAD"), format!("{NO_COMMIT}\n")).ok()?;
            status = layout.status(&own, &copy, stopped);
            layout.unread.store(status.is_some(), Ordering::Relaxed);
        }
        let status = status?;
        let mut room = MOST_HELD;
        let mut held = BTreeMap::new();
        for (at, name) in status.differing.keys().enumerate() {
            if stopped() {
                return None;
            }
            if at == MOST_HELD_FILES {
                room = 0;
            }
            let file = Held::read(&layout.file(name), &mut room, known.get(name));
            held.insert(name.clone(), file);
        }
        Some(Self {
            layout,
            own,
            index,
            status,
            held: Arc::new(held),
        })
    }

    fn changes(&self, stopped: Stopped<'_>) -> Option<ShellDiff> {
        let layout = &*self.layout;
        let index = index(layout)?;
        let copy = match index == self.index {
            true => self.own.0.join("index"),
            false => self.own.copy("index-after", &index, layout)?,
        };
        let now = layout.status(&self.own, &copy, stopped)?;
        let before = &self.status;
        let mut names: BTreeSet<&Name> = self.held.keys().chain(now.differing.keys()).collect();
        let tracked = before.tracked.keys().chain(now.tracked.keys());
        names
            .extend(tracked.filter(|name| before.indexed(name, &now) != now.indexed(name, before)));
        // A file that a changed ignore rule brought to light was there before.
        let revealing = names
            .iter()
            .any(|name| name.rsplit('/').next() == Some(".gitignore"));
        let mut candidates = Vec::new();
        for name in names {
            if stopped() {
                return None;
            }
            let path = layout.file(name);
            let listed = now.differing.get(name).map(|gone| !gone);
            let held = self.held.get(name);
            let mut stamp = None;
            if held.is_some() || revealing || listed.is_none() {
                stamp = Layout::stamp(&path);
            }
            if held.is_some_and(|held| held.stamp.is_some() && held.stamp == stamp) {
                continue;
            }
            let object = before.indexed(name, &now);
            let old = match (held, object) {
                (Some(held), _) => Old::Held(held.content.clone()),
                (None, Some(object)) => Old::Object(object.to_owned()),
                (None, None) => Old::Held(Content::Missing),
            };
            let new = matches!(old, Old::Held(Content::Missing));
            let made = |at: SystemTime| self.own.age().is_none_or(|start| at >= start);
            if new && revealing && !stamp.is_some_and(|(_, at)| made(at)) {
                continue;
            }
            let kept = object == now.indexed(name, before);
            candidates.push(Candidate {
                path,
                there: listed.unwrap_or(stamp.is_some()),
                sure: match (&old, listed) {
                    (Old::Object(_), Some(_)) if kept => Sure::Yes,
                    (Old::Object(_), None) if now.indexed(name, before).is_some() => Sure::Nearly,
                    _ => Sure::No,
                },
                old,
            });
        }
        self.compare(&candidates, stopped)
    }

    /// The diff of `candidates`, the contents of the index read some at a time.
    fn compare(&self, candidates: &[Candidate], stopped: Stopped<'_>) -> Option<ShellDiff> {
        let start = Instant::now();
        let mut diff = ShellDiff::default();
        let (mut lines, mut total, mut room) = (0, 0, MOST_HELD);
        let (mut rest, mut round) = (candidates, ROUND);
        while !rest.is_empty() {
            let (some, others) = rest.split_at(round.min(rest.len()));
            (rest, round) = (others, (round * 4).min(MOST_ROUND));
            let shows = diff.files.len() < MOST_FILES && start.elapsed() < SHOWING;
            let objects: BTreeSet<&str> = some
                .iter()
                .filter_map(|candidate| match &candidate.old {
                    Old::Object(object) if shows || candidate.sure == Sure::No => {
                        Some(object.as_str())
                    }
                    _ => None,
                })
                .collect();
            let objects: Vec<&str> = objects.into_iter().collect();
            let contents = self.layout.contents(&self.own.0, &objects, stopped)?;
            for candidate in some {
                if stopped() {
                    return None;
                }
                let from_index = matches!(candidate.old, Old::Object(_));
                let old = match &candidate.old {
                    Old::Held(content) => content.clone(),
                    Old::Object(object) => contents.get(object).cloned().unwrap_or(Content::Unread),
                };
                let change = match (&old, candidate.there) {
                    (Content::Missing, false) => continue,
                    (Content::Missing, true) => Change::Created,
                    (_, false) => Change::Deleted,
                    (_, true) => Change::Updated,
                };
                let shows = shows && diff.files.len() < MOST_FILES;
                let compares = change == Change::Updated && candidate.sure == Sure::No;
                // The rest is only counted, and its contents are not read for that.
                let new = match candidate.there {
                    true if shows || compares => {
                        Held::read(&candidate.path, &mut room, None).content
                    }
                    true => Content::Unread,
                    false => Content::Missing,
                };
                let texts = (text(&old), text(&new));
                if let (Content::Bytes(old), Content::Bytes(new)) = (&old, &new) {
                    let ends_alone = || match &texts {
                        (Some(old), Some(new)) => from_index && same_lines(old, new),
                        _ => false,
                    };
                    if candidate.sure != Sure::Yes && (old == new || ends_alone()) {
                        continue;
                    }
                }
                total += 1;
                let path = candidate.path.to_string_lossy().into_owned();
                if diff.changed.len() < MOST_NAMES {
                    match change {
                        Change::Updated => {}
                        Change::Created => diff.created.push(path.clone()),
                        Change::Deleted => diff.deleted.push(path.clone()),
                    }
                    diff.changed.push(path.clone());
                }
                let (Some(old), Some(new), true) = (texts.0, texts.1, shows) else {
                    continue;
                };
                let whole = |text: &str| text.bytes().filter(|c| *c == b'\n').count();
                if change != Change::Updated && lines + whole(&old) + whole(&new) > MOST_LINES {
                    continue;
                }
                // git may change line ends between the index and the disk. When it did not, and
                // nothing else is another, they are the change.
                let mut hunks = Vec::new();
                if from_index {
                    let one_end = |text: &str| text.replace("\r\n", "\n");
                    hunks = patch::hunks(&one_end(&old), &one_end(&new));
                }
                if hunks.is_empty() {
                    hunks = patch::hunks(&old, &new);
                }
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
/// it by a zero byte near its start, for the pointer to a file that is kept elsewhere, and for one
/// that was not read.
fn text(content: &Content) -> Option<String> {
    const POINTER: &[u8] = b"version https://git-lfs.github.com/spec/";
    match content {
        Content::Missing => Some(String::new()),
        Content::Bytes(bytes)
            if !bytes.iter().take(8000).any(|c| *c == 0) && !bytes.starts_with(POINTER) =>
        {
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
