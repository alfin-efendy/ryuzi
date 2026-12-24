//! What `rm` does with the worktree a job records: what git knows of it, what keeps it and how it
//! is removed (chunk-yw9syv6a.js `uMe`, chunk-nxp9v23a.js `removeAgentWorktree` and `Igc`, by
//! static reading; bg-worktree-permission.json and remove-dirty-sibling-120x40.json).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf, MAIN_SEPARATOR_STR};

use super::{Git, Listed};
use crate::adapters::output::tools::canonical_path;
use crate::domain::removal::{self, Consent, Kept, Next, Pin, Removed, Siblings, Unpushed};
use crate::domain::worktree;

/// Why git's words about a failed removal are shown, at most (`Ql`, head 40 and tail 100).
const HEAD_SHOWN: usize = 40;
const TAIL_SHOWN: usize = 100;

/// The worktree a job records, in the repository that holds the job's Workspace.
pub struct Recorded {
    git: Git,
    /// The folder as the job records it.
    path: PathBuf,
    /// Its real folder, while something is there.
    real: Option<PathBuf>,
    /// What `git worktree list` shows of it.
    listed: Option<Listed>,
}

/// What `git status` lists in the worktree.
struct Status {
    dirty: bool,
    /// Changes to tracked files, a submodule's included.
    tracked: bool,
}

impl Recorded {
    pub fn find(workspace: &Path, path: &Path) -> Result<Recorded, String> {
        let git = Git::here(workspace).ok_or("git couldn't read the repository")?;
        let listed = git
            .linked()?
            .into_iter()
            .find(|entry| same_folder(&entry.path, path));
        Ok(Recorded {
            git,
            path: path.to_owned(),
            real: canonical_path(path),
            listed,
        })
    }

    /// The reason of the lock git holds on it.
    pub fn lock(&self) -> Option<&str> {
        self.listed.as_ref()?.lock.as_deref()
    }

    /// Removes the worktree and `branch`, the branch the job records, unless its files or its
    /// commits keep it, or `siblings`, the other finished jobs, withhold what it would discard.
    /// The caller has seen to its lock, the running jobs and the live Sessions.
    pub fn remove(
        &self,
        branch: Option<&str>,
        consent: &Consent,
        siblings: Siblings,
    ) -> Result<Removed, Kept> {
        let recorded = self.path.to_string_lossy().into_owned();
        let Some(real) = &self.real else {
            // The folder is gone: git forgets it, and its branch stays.
            if let Some(listed) = &self.listed {
                self.unlock(listed);
                let target = listed.path.to_string_lossy();
                let remove = ["worktree", "remove", "--force", &target];
                let _ = self.git.run(&self.git.root, &remove);
            }
            return Ok(Removed::Worktree(recorded));
        };
        let id = worktree_id(real);
        let forced = consent.force.as_deref() == Some(id.as_str()) && self.direct(real);
        let Some(listed) = &self.listed else {
            return self.unlisted(branch, &id, forced, siblings);
        };
        if !self.direct(real) {
            return Err(by_hand(
                "it isn't a folder of this repository's .ryuzi/worktrees",
            ));
        }
        let Some(status) = self.status() else {
            return Err(by_hand(
                "git couldn't check it for uncommitted changes (git status failed there)",
            ));
        };
        let head = self.head();
        let discard = consent
            .discard
            .as_ref()
            .filter(|pin| pin.worktree == id && head.as_deref() == Some(pin.head.as_str()));
        // Only a forced removal asked for with no change to a tracked file is one.
        let forced = forced && !status.tracked;
        let unpushed = || self.unpushed().map(Box::new);
        if discard.is_some() || forced {
            match siblings {
                Siblings::Claim if discard.is_some() => {
                    return Err(Kept::UnpushedShared(unpushed()))
                }
                Siblings::Claim => return Err(Kept::Shared),
                Siblings::Unreadable => return Err(Kept::Unreadable),
                Siblings::None => {}
            }
        }
        if status.dirty && !(consent.confirmed || forced || discard.is_some()) {
            return Err(Kept::Dirty);
        }
        if discard.is_none() && !self.pushed() {
            return Err(match siblings {
                Siblings::Claim => Kept::UnpushedShared(unpushed()),
                _ => Kept::Unpushed {
                    unpushed: unpushed(),
                    offer: head.map(|head| Pin { head, worktree: id }),
                },
            });
        }
        let checked_out = self
            .git
            .run(&self.path, &["symbolic-ref", "--quiet", "--short", "HEAD"])
            .ok()
            .map(|name| name.trim().to_owned());
        let removed = || {
            self.delete_branch(branch, checked_out.as_deref(), head.as_deref());
            Ok(Removed::Worktree(recorded.clone()))
        };
        self.unlock(listed);
        if !unlink_links(&self.path) {
            return Err(by_hand(UNREMOVABLE_LINK));
        }
        let link = fs::read(self.path.join(".git")).ok();
        let target = self.path.to_string_lossy();
        let mut remove = vec!["worktree", "remove", "--force"];
        if forced {
            remove.push("--force");
        }
        remove.push(&target);
        let error = match self.git.run(&self.git.root, &remove) {
            Ok(_) => return removed(),
            Err(error) => error,
        };
        if fs::symlink_metadata(&self.path).is_err() {
            return removed();
        }
        restore(&self.path, link);
        let failed = |why: String, retry: bool| {
            let next = match (status.tracked, siblings) {
                (true, _) => Next::Tracked,
                (false, Siblings::Claim) => Next::Shared,
                (false, _) => Next::Force {
                    worktree: worktree_id(real),
                    discard: discard.cloned(),
                    retry,
                },
            };
            Err(Kept::Failed { why, next })
        };
        if forced {
            return match delete(&self.path) {
                Ok(()) => Ok(self.forced(checked_out.as_deref().or(branch))),
                Err(why) => failed(why, true),
            };
        }
        let git_said = format!("git couldn't remove it ({})", shown(&error));
        let still_listed = self
            .git
            .linked()
            .is_ok_and(|linked| (linked.iter()).any(|entry| same_folder(&entry.path, &self.path)));
        if still_listed || !self.dropped() {
            return failed(git_said, false);
        }
        // git gave up its registration and left files: they are deleted here.
        match delete(&self.path) {
            Ok(()) => removed(),
            Err(why) => failed(
                format!(
                    "git gave up its registration but couldn't delete the directory ({}); Ryuzi \
                     then tried, and {why}",
                    shown(&error)
                ),
                true,
            ),
        }
    }

    /// A folder git no longer lists: left where it is, unless its own `.git` still names the
    /// registration git dropped, the way a removal that failed partway leaves it.
    fn unlisted(
        &self,
        branch: Option<&str>,
        id: &str,
        forced: bool,
        siblings: Siblings,
    ) -> Result<Removed, Kept> {
        if !self.dropped() {
            return Ok(Removed::LeftInPlace(
                self.path.to_string_lossy().into_owned(),
            ));
        }
        match siblings {
            Siblings::Claim => return Err(Kept::Shared),
            Siblings::Unreadable => return Err(Kept::Unreadable),
            Siblings::None => {}
        }
        // No commit can be checked here any more, and the branch is kept: no discard is needed.
        let next = |retry| match self.real.as_deref().is_some_and(|real| self.direct(real)) {
            true => Next::Force {
                worktree: id.to_owned(),
                discard: None,
                retry,
            },
            false => Next::ByHand,
        };
        if !forced {
            return Err(Kept::Failed {
                why: "git no longer has it registered as a worktree (its own .git still points \
                      at that repository, the way a removal that failed partway leaves it), so \
                      nothing can check its files any more"
                    .into(),
                next: next(false),
            });
        }
        match delete(&self.path) {
            Ok(()) => Ok(self.forced(branch)),
            Err(why) => Err(Kept::Failed {
                why,
                next: next(true),
            }),
        }
    }

    /// The result of a removal git could not carry out and Ryuzi forced: `branch` is left, when
    /// the repository has it.
    fn forced(&self, branch: Option<&str>) -> Removed {
        let branch = branch.filter(|branch| {
            let reference = format!("refs/heads/{branch}");
            let verify = ["rev-parse", "--verify", "--quiet", &reference];
            self.git.run(&self.git.root, &verify).is_ok()
        });
        Removed::Forced {
            path: self.path.to_string_lossy().into_owned(),
            branch: branch.map(str::to_owned),
        }
    }

    /// Deletes `branch` when it is the one the worktree had checked out, at the commit seen. git
    /// keeps one that another worktree has checked out too (`q6s`).
    fn delete_branch(&self, branch: Option<&str>, checked_out: Option<&str>, head: Option<&str>) {
        let (Some(branch), Some(head)) = (branch, head) else {
            return;
        };
        let reference = format!("refs/heads/{branch}");
        let verify = ["rev-parse", "--verify", "--quiet", &reference];
        let at = self.git.run(&self.git.root, &verify);
        if checked_out == Some(branch) && at.is_ok_and(|at| at.trim() == head) {
            let delete = ["branch", "-D", "--end-of-options", branch];
            let _ = self.git.run(&self.git.root, &delete);
        }
    }

    fn unlock(&self, listed: &Listed) {
        if listed.lock.is_some() {
            let _ = self.git.unlock(&listed.path);
        }
    }

    /// Whether `real` is a folder of the repository's `.ryuzi/worktrees` itself.
    fn direct(&self, real: &Path) -> bool {
        let folder = self.git.root.join(".ryuzi").join("worktrees");
        match (canonical_path(&self.git.root), real.file_name()) {
            (Some(root), Some(name)) => {
                real == root.join(".ryuzi").join("worktrees").join(name)
                    && canonical_path(&folder).is_some()
            }
            _ => false,
        }
    }

    /// Whether the folder's `.git` still names a registration of this repository that is gone
    /// (`worktreeDeregisteredByRemoval`).
    fn dropped(&self) -> bool {
        let Ok(link) = fs::read_to_string(self.path.join(".git")) else {
            return false;
        };
        let Some(named) = link.trim().strip_prefix("gitdir: ") else {
            return false;
        };
        let named = self.path.join(named.replace('/', MAIN_SEPARATOR_STR));
        let common = self.git.run(
            &self.git.root,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        );
        let Ok(common) = common else {
            return false;
        };
        let registrations = Path::new(common.trim()).join("worktrees");
        !named.exists()
            && named
                .parent()
                .is_some_and(|parent| same_folder(parent, &registrations))
    }

    fn status(&self) -> Option<Status> {
        let status = [
            "status",
            "--porcelain",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ];
        let listed = self.git.run(&self.path, &status).ok()?;
        Some(Status {
            dirty: !listed.trim().is_empty(),
            tracked: listed
                .lines()
                .any(|line| !line.is_empty() && !line.starts_with("??")),
        })
    }

    fn head(&self) -> Option<String> {
        let head = self.git.run(&self.path, &["rev-parse", "HEAD"]).ok()?;
        let head = head.trim();
        removal::is_commit(head).then(|| head.to_owned())
    }

    /// Whether no commit would be lost (`Igc`): every commit of HEAD is on a remote, or on the
    /// local default branch of the main checkout that has it checked out, or HEAD is still the
    /// commit the worktree was made from, or its changes were merged.
    fn pushed(&self) -> bool {
        let none = |more: &[&str]| {
            let mut args = vec!["rev-list", "--max-count=1", "HEAD", "--not", "--remotes"];
            args.extend(more);
            (self.git.run(&self.path, &args)).is_ok_and(|listed| listed.trim().is_empty())
        };
        if none(&[]) {
            return true;
        }
        let default = self.default_branch();
        if let Some(default) = &default {
            let current = ["symbolic-ref", "--quiet", "--short", "HEAD"];
            let current = self.git.run(&self.git.root, &current);
            if current.is_ok_and(|name| name.trim() == default)
                && none(&[&format!("refs/heads/{default}")])
            {
                return true;
            }
        }
        let base = self
            .git
            .run(
                &self.path,
                &["rev-parse", "--git-path", worktree::BASE_FILE],
            )
            .ok()
            .and_then(|file| fs::read_to_string(self.path.join(file.trim())).ok());
        base.is_some_and(|base| self.head().as_deref() == Some(base.trim()))
            || default.is_some_and(|default| self.merged(&default))
    }

    /// Whether the branch's upstream is gone and origin's branch `default` has every change of its
    /// commits, in commits of its own (`Zn`): a merged branch that was deleted there.
    fn merged(&self, default: &str) -> bool {
        let run = |args: &[&str]| self.git.run(&self.path, args).ok();
        let Some(branch) = run(&["symbolic-ref", "--quiet", "HEAD"]) else {
            return false;
        };
        let track = "--format=%(upstream:track,nobracket)";
        let track = run(&["for-each-ref", track, branch.trim()]);
        let range = format!("refs/remotes/origin/{default}...HEAD");
        let missing = [
            "rev-list",
            "--cherry-pick",
            "--right-only",
            "--no-merges",
            "--max-count=1",
            &range,
            "--",
        ];
        track.is_some_and(|track| track.trim() == "gone")
            && run(&missing).is_some_and(|missing| missing.trim().is_empty())
    }

    /// The default branch of `origin`: what its HEAD names, else `main` or `master`.
    fn default_branch(&self) -> Option<String> {
        let head = ["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"];
        let named = (self.git.run(&self.git.root, &head).ok()).and_then(|head| {
            let name = head.trim().strip_prefix("refs/remotes/origin/")?;
            (!name.is_empty()).then(|| name.to_owned())
        });
        named.or_else(|| {
            (["main", "master"].into_iter())
                .find(|name| {
                    let reference = format!("refs/remotes/origin/{name}");
                    let verify = ["rev-parse", "--verify", "--quiet", &reference];
                    self.git.run(&self.git.root, &verify).is_ok()
                })
                .map(str::to_owned)
        })
    }

    /// The commits of HEAD on no remote, as the refusal names them (`Mt`).
    fn unpushed(&self) -> Option<Unpushed> {
        let limit = format!("--max-count={}", removal::COUNTED);
        let log = [
            "log",
            "--no-show-signature",
            &limit,
            "--format=%H%x00%s",
            "HEAD",
            "--not",
            "--remotes",
            "--",
        ];
        let listed = self.git.run(&self.path, &log).ok()?;
        let (head, subject) = listed.lines().next()?.split_once('\0')?;
        let branch = ["symbolic-ref", "--quiet", "--short", "HEAD"];
        Some(Unpushed {
            count: listed.lines().count(),
            branch: (self.git.run(&self.path, &branch).ok()).map(|name| name.trim().to_owned()),
            head: head.to_owned(),
            subject: subject.to_owned(),
        })
    }
}

fn by_hand(why: &str) -> Kept {
    Kept::Failed {
        why: why.to_owned(),
        next: Next::ByHand,
    }
}

/// The id a refusal names a worktree by: of its real folder (`so`).
fn worktree_id(real: &Path) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, real.to_string_lossy().as_bytes());
    digest.as_ref()[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Deletes the folder `path` and what is below it, following no link.
fn delete(path: &Path) -> Result<(), String> {
    let link = fs::read(path.join(".git")).ok();
    fs::remove_dir_all(path).map_err(|error| {
        restore(path, link);
        format!("the directory could not be deleted ({})", error.kind())
    })
}

/// Puts the `.git` file `link` back in a worktree that a removal deleted in part (`yn`): it alone
/// shows whose folder that is, so the next removal can go on.
fn restore(path: &Path, link: Option<Vec<u8>>) {
    let folder = fs::symlink_metadata(path).is_ok_and(|entry| entry.is_dir());
    if let Some(link) = link.filter(|_| folder) {
        let mut new = fs::OpenOptions::new();
        if let Ok(mut file) = new.write(true).create_new(true).open(path.join(".git")) {
            let _ = file.write_all(&link);
        }
    }
}

/// Why a removal is refused when a link below the worktree could not be taken away (`l3t`).
pub(super) const UNREMOVABLE_LINK: &str = "unremovable reparse point in the worktree";

/// On Windows, removes the links below `folder` and leaves what they lead to (`l3t`): git takes a
/// junction for a folder of the worktree and deletes the files behind it. Whether none is left.
/// The removals of ExitWorktree, of an agent's worktree and of a job's worktree run it before git
/// does, as the reference's do (chunk-nxp9v23a.js `Ai`, `jSe` and `Sr`, by static reading).
pub(super) fn unlink_links(folder: &Path) -> bool {
    if !cfg!(windows) {
        return true;
    }
    let Ok(mut entries) = fs::read_dir(folder) else {
        return false;
    };
    entries.all(|entry| {
        let Ok((path, kind)) = entry.and_then(|entry| Ok((entry.path(), entry.file_type()?)))
        else {
            return false;
        };
        if kind.is_symlink() {
            return (fs::remove_dir(&path).or_else(|_| fs::remove_file(&path))).is_ok();
        }
        !kind.is_dir() || unlink_links(&path)
    })
}

/// git's words without its `fatal:`, cut in the middle when they are long.
fn shown(error: &str) -> String {
    let error = error.trim();
    let error = ["fatal:", "error:", "warning:"]
        .iter()
        .find_map(|prefix| error.strip_prefix(prefix))
        .unwrap_or(error);
    let line: Vec<char> = error
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect();
    if line.len() <= HEAD_SHOWN + TAIL_SHOWN {
        return line.into_iter().collect();
    }
    let head: String = line[..HEAD_SHOWN].iter().collect();
    let tail: String = line[line.len() - TAIL_SHOWN..].iter().collect();
    format!("{head}…{tail}")
}

/// Whether `one` and `other` name the same folder, also when it is gone: git and a job may
/// spell it with other separators or letter case.
fn same_folder(one: &Path, other: &Path) -> bool {
    let spelled = |path: &Path| {
        let real = canonical_path(path).or_else(|| {
            let parent = canonical_path(path.parent()?)?;
            Some(parent.join(path.file_name()?))
        });
        let text = real.unwrap_or_else(|| path.to_owned());
        let text = text.to_string_lossy().replace('/', MAIN_SEPARATOR_STR);
        match cfg!(windows) {
            true => text.to_lowercase(),
            false => text,
        }
    };
    spelled(one) == spelled(other)
}
