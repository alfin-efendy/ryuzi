//! The git worktree a Session works in with `-w, --worktree [name]`, made with git as the
//! comparator makes it (fixtures/background/worktree-print.json and worktree-settings-print.json;
//! the commands by static reading of chunk-nxp9v23a.js): under `.ryuzi/worktrees` of the
//! repository, on branch `worktree-<folder>` reset to its base, with the `worktree` settings
//! applied, its base commit recorded and a git lock for the Session's process (ADR 0087). The
//! same worktree for EnterWorktree, and what ExitWorktree needs of git: the worktrees git lists,
//! a lock taken off, what removal would discard and the removal itself
//! (fixtures/background/worktree-tools-print.json).

use std::fs;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR_STR};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::adapters::output::files;
use crate::domain::worktree::{self, Settings};

/// Why no worktree was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The working directory is in no git repository.
    NotARepository,
    /// The worktree could not be made; the reason, in the comparator's words where it has them.
    Creating(String),
}

/// A FETCH_HEAD younger than this means origin was fetched recently enough (chunk-nxp9v23a.js,
/// 86400000 ms, by static reading).
const FETCHED_LATELY: Duration = Duration::from_secs(86_400);

/// Makes the worktree for the Session of process `pid` in the repository that holds `working`,
/// named `name` or a generated name, and returns its folder.
pub fn create(
    working: &Path,
    name: Option<&str>,
    settings: &Settings,
    pid: u32,
) -> Result<PathBuf, Refusal> {
    let root = files::repository_root(working).ok_or(Refusal::NotARepository)?;
    let name = match name {
        Some(name) => {
            if let Some(refusal) = worktree::refusal(name) {
                return Err(Refusal::Creating(refusal));
            }
            name.to_owned()
        }
        None => worktree::generated_name(random()),
    };
    let program = files::find_on_path(if cfg!(windows) { "git.exe" } else { "git" })
        .ok_or_else(|| Refusal::Creating("git was not found on PATH".into()))?;
    let git = Git { program, root };
    let path = git
        .root
        .join(".ryuzi")
        .join("worktrees")
        .join(worktree::folder(&name));
    let base = git.base(settings.base_ref_head)?;
    let sparse = !settings.sparse_paths.is_empty();
    fs::create_dir_all(path.parent().unwrap())
        .map_err(|error| Refusal::Creating(format!("Failed to create worktree: {error}")))?;
    let branch = worktree::branch(&name);
    let target = path.to_string_lossy().into_owned();
    let commit = format!("{base}^{{commit}}");
    let mut add = vec!["worktree", "add"];
    if sparse {
        add.push("--no-checkout");
    }
    add.extend(["--no-track", "-B", &branch, &target, &commit]);
    git.run(&git.root, &add)
        .map_err(|error| Refusal::Creating(format!("Failed to create worktree: {error}")))?;
    if sparse {
        git.sparse(&path, &settings.sparse_paths)?;
    }
    git.link(&path, &settings.symlink_directories);
    if let Ok(file) = git.run(&path, &["rev-parse", "--git-path", worktree::BASE_FILE]) {
        let _ = fs::write(path.join(file.trim()), &base);
    }
    let reason = worktree::lock_reason(&name, pid);
    let _ = git.run(
        &git.root,
        &["worktree", "lock", "--reason", &reason, &target],
    );
    Ok(path)
}

/// Makes the worktree EnterWorktree asks for, as [`create`] makes `-w`'s, and names what it
/// made: its folder, branch, the main checkout and the commit it started at.
pub fn make(
    working: &Path,
    name: Option<&str>,
    settings: &Settings,
    pid: u32,
) -> Result<worktree::Made, worktree::Unmade> {
    let path = create(working, name, settings, pid).map_err(|refusal| match refusal {
        Refusal::NotARepository => worktree::Unmade::NotARepository,
        Refusal::Creating(detail) => worktree::Unmade::Failed(detail),
    })?;
    let git =
        Git::here(&path).ok_or_else(|| worktree::Unmade::Failed("git was not found".into()))?;
    let folder = path.file_name().unwrap_or_default().to_string_lossy();
    let base = git
        .run(&path, &["rev-parse", "HEAD"])
        .map(|sha| sha.trim().to_owned())
        .unwrap_or_default();
    Ok(worktree::Made {
        branch: format!("worktree-{folder}"),
        repository: git.root,
        path,
        base,
    })
}

/// The worktree at `path`, resolved from `working`, as `git worktree list` of the repository that
/// holds `working` shows it; None when it shows none there.
pub fn find(working: &Path, path: &Path) -> Option<worktree::Found> {
    let git = Git::here(working)?;
    let wanted = working.join(path);
    let listed = git
        .run(&git.root, &["worktree", "list", "--porcelain"])
        .ok()?;
    let managed = git.root.join(".ryuzi").join("worktrees");
    listed.split("\n\n").find_map(|entry| {
        let mut lines = entry.lines();
        let folder = PathBuf::from(lines.next()?.strip_prefix("worktree ")?);
        let folder = PathBuf::from(folder.to_string_lossy().replace('/', MAIN_SEPARATOR_STR));
        if !same(&folder, &wanted) {
            return None;
        }
        let branch = lines
            .find_map(|line| line.strip_prefix("branch refs/heads/"))
            .map(str::to_owned);
        Some(worktree::Found {
            managed: folder.parent().is_some_and(|parent| same(parent, &managed)),
            path: folder,
            branch,
            repository: git.root.clone(),
        })
    })
}

/// Whether two paths name the same folder, by their real paths, or as written when one is
/// missing; letters compared without case on Windows.
fn same(a: &Path, b: &Path) -> bool {
    let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let text = |p: PathBuf| {
        let text = p.to_string_lossy().trim_end_matches(['\\', '/']).to_owned();
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text
        }
    };
    text(real(a)) == text(real(b))
}

/// Takes the Session's git lock off the worktree at `path` of the main checkout `repository`.
pub fn unlock(repository: &Path, path: &Path) {
    if let Some(git) = Git::at(repository) {
        let _ = git.run(repository, &["worktree", "unlock", &path.to_string_lossy()]);
    }
}

/// What removing the worktree at `path` would discard: the files `git status` lists and the
/// commits since `base`. None when git cannot tell.
pub fn changes(path: &Path, base: &str) -> Option<worktree::Changes> {
    let git = Git::here(path)?;
    let status = git.run(path, &["status", "--porcelain"]).ok()?;
    let range = format!("{base}..HEAD");
    let commits = match base.is_empty() {
        true => 0,
        false => git
            .run(path, &["rev-list", "--count", &range])
            .ok()?
            .trim()
            .parse()
            .ok()?,
    };
    Some(worktree::Changes {
        files: status.lines().filter(|line| !line.is_empty()).count(),
        commits,
    })
}

/// Removes the worktree the Session made at `path` of the main checkout `repository`, with
/// whatever it holds, and then its branch.
pub fn remove(repository: &Path, path: &Path, branch: Option<&str>) -> Result<(), String> {
    let git = Git::at(repository).ok_or("git was not found on PATH")?;
    let target = path.to_string_lossy();
    let _ = git.run(repository, &["worktree", "unlock", &target]);
    git.run(repository, &["worktree", "remove", "--force", &target])?;
    if let Some(branch) = branch {
        let _ = git.run(repository, &["branch", "-D", branch]);
    }
    Ok(())
}

/// Three random numbers for a generated name.
fn random() -> [u32; 3] {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 12];
    let _ = SystemRandom::new().fill(&mut bytes);
    let word = |n: usize| u32::from_le_bytes(bytes[n * 4..n * 4 + 4].try_into().unwrap());
    [word(0), word(1), word(2)]
}

struct Git {
    program: PathBuf,
    root: PathBuf,
}

impl Git {
    /// git, for the main checkout `root`.
    fn at(root: &Path) -> Option<Git> {
        let program = files::find_on_path(if cfg!(windows) { "git.exe" } else { "git" })?;
        Some(Git {
            program,
            root: root.to_path_buf(),
        })
    }

    /// git, for the main checkout of the repository that holds `dir`, also from one of its
    /// worktrees: the folder that holds its common git directory.
    fn here(dir: &Path) -> Option<Git> {
        let mut git = Git::at(dir)?;
        let common = git
            .run(
                dir,
                &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            )
            .ok()?;
        let common = PathBuf::from(common.trim().replace('/', MAIN_SEPARATOR_STR));
        git.root = common.parent()?.to_path_buf();
        Some(git)
    }

    /// Runs git in `dir`: what it printed, or the first line of what it said on failure.
    fn run(&self, dir: &Path, args: &[&str]) -> Result<String, String> {
        let output = Command::new(&self.program)
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        let said = String::from_utf8_lossy(&output.stderr);
        Err(said.trim().to_owned())
    }

    /// The commit a new worktree starts at: the local HEAD with `baseRef: head`; otherwise
    /// origin's default branch, fetched unless FETCH_HEAD is less than a day old, or the local
    /// HEAD when origin cannot be fetched.
    fn base(&self, head: bool) -> Result<String, Refusal> {
        let resolve = |name: &str| {
            self.run(&self.root, &["rev-parse", "--verify", "--quiet", name])
                .ok()
                .map(|sha| sha.trim().to_owned())
                .filter(|sha| !sha.is_empty())
        };
        let local = || {
            resolve("HEAD").ok_or_else(|| {
                Refusal::Creating(
                    "Failed to resolve base branch \"HEAD\": git rev-parse returned no commit for \
                     HEAD"
                        .into(),
                )
            })
        };
        if head {
            return local();
        }
        let default = self
            .run(
                &self.root,
                &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
            )
            .ok()
            .and_then(|head| {
                let head = head.trim().strip_prefix("refs/remotes/origin/")?.to_owned();
                (!head.is_empty()).then_some(head)
            })
            .unwrap_or_else(|| "main".to_owned());
        let remote = format!("refs/remotes/origin/{default}");
        let fetch = || {
            self.run(
                &self.root,
                &["fetch", "--upload-pack=git-upload-pack", "origin", &default],
            )
        };
        match resolve(&remote) {
            Some(known) => {
                if !self.fetched_lately() && fetch().is_ok() {
                    return Ok(resolve(&remote).unwrap_or(known));
                }
                Ok(known)
            }
            None => match fetch() {
                Ok(_) => resolve(&remote).map_or_else(local, Ok),
                Err(_) => local(),
            },
        }
    }

    fn fetched_lately(&self) -> bool {
        let Ok(file) = self.run(&self.root, &["rev-parse", "--git-path", "FETCH_HEAD"]) else {
            return false;
        };
        let modified = fs::metadata(self.root.join(file.trim())).and_then(|meta| meta.modified());
        modified.is_ok_and(|at| {
            SystemTime::now()
                .duration_since(at)
                .is_ok_and(|age| age < FETCHED_LATELY)
        })
    }

    /// Checks out only `paths` in the worktree at `path`, in cone mode. When the repository had
    /// no per-worktree configuration, it records that Ryuzi's sparse checkout turned it on.
    fn sparse(&self, path: &Path, paths: &[String]) -> Result<(), Refusal> {
        let unset = self
            .run(
                &self.root,
                &["config", "--local", "--get", "extensions.worktreeConfig"],
            )
            .is_err();
        if unset {
            let _ = self.run(
                &self.root,
                &["config", "--local", worktree::CONFIG_MARK, "true"],
            );
        }
        let mut set = vec!["sparse-checkout", "set", "--cone", "--"];
        set.extend(paths.iter().map(String::as_str));
        self.run(path, &set).map_err(|error| {
            Refusal::Creating(format!("Failed to configure sparse-checkout: {error}"))
        })?;
        self.run(path, &["checkout", "--no-recurse-submodules", "HEAD"])
            .map_err(|error| {
                Refusal::Creating(format!("Failed to checkout sparse worktree: {error}"))
            })?;
        Ok(())
    }

    /// Links each of `folders` of the main checkout into the worktree at `path`. A folder named by
    /// an absolute path or through `..`, or missing in the main checkout, is skipped, as is one
    /// the link cannot be made for.
    fn link(&self, path: &Path, folders: &[String]) {
        for folder in folders {
            let relative = Path::new(folder);
            let outside = relative.is_absolute()
                || relative
                    .components()
                    .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir));
            let source = self.root.join(relative);
            if outside || !source.exists() {
                continue;
            }
            #[cfg(windows)]
            let _ = std::os::windows::fs::symlink_dir(&source, path.join(relative));
            #[cfg(unix)]
            let _ = std::os::unix::fs::symlink(&source, path.join(relative));
        }
    }
}
