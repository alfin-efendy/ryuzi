//! Where a background Session's Edit, Write and NotebookEdit may write (F12 R54; ADR 0089;
//! fixtures/background/bg-isolation-piped.json): not the shared checkout until the Session works
//! in a git worktree, and of its repository only that worktree once it has one. The first sentence
//! of a refusal is the comparator's; the rest is Ryuzi's own wording (ADR 0025, ADR 0079).

use std::path::{Path, PathBuf};

use super::background;
use super::permission::same_path;

/// What holds a background Session's writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Isolation {
    /// The short id of the Session's job, which names the worktree the Session made, and the id
    /// of the Session it was launched for.
    pub job: (String, String),
    /// Whether the shared checkout is closed to writes until the Session works in a worktree:
    /// the `worktree.bgIsolation` setting, unless a shell handed the Session over.
    pub required: bool,
    /// The worktree the Session works in and the main checkout of its repository.
    pub fence: Option<(PathBuf, PathBuf)>,
}

/// Where a path lies among git checkouts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    /// The path, its links followed as far as it exists.
    pub path: PathBuf,
    /// The root of the checkout that holds it: the main one or a linked worktree, never a
    /// submodule's.
    pub root: Option<PathBuf>,
    /// Whether `root` is a linked worktree.
    pub linked: bool,
}

impl Place {
    fn within(&self, dir: &Path) -> bool {
        self.path.ancestors().any(|folder| same_path(folder, dir))
    }
}

/// The fence of a process that started in `cwd`, when that is the worktree `named` by its job: a
/// restarted Session runs there (ADR 0089). A launch in any other worktree has none.
pub fn launched_in(cwd: &Place, named: Option<&Place>) -> Option<(PathBuf, PathBuf)> {
    fence_of(cwd).filter(|(tree, _)| named.is_some_and(|named| same_path(tree, &named.path)))
}

/// The worktree under a repository's `.ryuzi/worktrees` that holds `cwd`, and the repository's
/// main checkout.
pub fn fence_of(cwd: &Place) -> Option<(PathBuf, PathBuf)> {
    let root = cwd.root.as_deref().filter(|_| cwd.linked)?;
    let checkout = background::above_worktrees(root.to_str()?)?;
    Some((root.to_path_buf(), checkout.into()))
}

/// Why a write is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    /// The conversation works in a worktree, and the target is elsewhere in the same repository.
    Outside,
    /// The Session has not moved into a worktree yet.
    Session,
    /// The same, for a sub-agent's write.
    Subagent,
}

/// Why a write to `target` by a conversation working in `cwd` is closed, `child` for a
/// sub-agent's. `fence` is the worktree the conversation is held to, its own or the Session's, and
/// its repository's main checkout, links followed; `required` closes the shared checkout while
/// there is none.
pub fn closed(
    cwd: &Place,
    target: &Place,
    fence: Option<(&Path, &Path)>,
    required: bool,
    child: bool,
) -> Option<Closed> {
    if let Some((tree, checkout)) = fence {
        if target.within(checkout) && !target.within(tree) {
            return Some(Closed::Outside);
        }
    }
    // Only a launch in a repository's main checkout has a shared checkout to keep clean, and a
    // linked worktree anywhere is a place of its own.
    let shared = cwd.root.is_some() && !cwd.linked;
    (required && shared && !target.linked && target.within(&cwd.path)).then_some(match child {
        true => Closed::Subagent,
        false => Closed::Session,
    })
}

/// What the refused call reads, `tree` being the worktree the Session, or the sub-agent with one
/// of its `own`, is held to.
pub fn refusal(closed: Closed, tree: Option<&Path>, own: bool) -> String {
    const DISABLE: &str = "To turn this guard off for the repository, set \
                           `\"worktree\": {\"bgIsolation\": \"none\"}` in .ryuzi/settings.json.";
    match closed {
        Closed::Outside => format!(
            "This {} is isolated in the worktree {}. Change the copy of this file in that \
             worktree, not the one in the shared checkout.",
            if own { "agent" } else { "session" },
            tree.map(|tree| tree.display().to_string())
                .unwrap_or_default()
        ),
        Closed::Session => format!(
            "This background session hasn't isolated its changes yet. EnterWorktree moves it \
             into a worktree of its own: call it first, then make this change to the file's copy \
             inside that worktree. A file inside any linked git worktree is accepted, and \
             EnterWorktree with `path` enters one you made yourself. ({DISABLE})"
        ),
        Closed::Subagent => format!(
            "This subagent's parent bg session hasn't isolated yet, so writes to the shared \
             checkout are blocked. Start this agent again with `isolation: \"worktree\"`, have \
             the parent call EnterWorktree before it starts the agent, or write to a file inside \
             a linked git worktree made for this task. ({DISABLE})"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(path: &str, root: Option<&str>, linked: bool) -> Place {
        Place {
            path: path.into(),
            root: root.map(PathBuf::from),
            linked,
        }
    }

    fn main(path: &str) -> Place {
        place(path, Some("/repo"), false)
    }

    fn tree(path: &str) -> Place {
        place(path, Some("/repo/.ryuzi/worktrees/w"), true)
    }

    #[test]
    fn the_shared_checkout_is_closed_until_the_session_has_a_worktree() {
        let cwd = main("/repo");
        let target = main("/repo/a.txt");
        assert_eq!(
            closed(&cwd, &target, None, true, false),
            Some(Closed::Session)
        );
        assert_eq!(
            closed(&cwd, &target, None, true, true),
            Some(Closed::Subagent)
        );
        assert_eq!(closed(&cwd, &target, None, false, false), None);
        // A worktree of the repository, and a folder outside the launch folder, are open.
        assert_eq!(
            closed(
                &cwd,
                &tree("/repo/.ryuzi/worktrees/w/a.txt"),
                None,
                true,
                false
            ),
            None
        );
        assert_eq!(
            closed(
                &cwd,
                &place("/elsewhere/a.txt", None, false),
                None,
                true,
                false
            ),
            None
        );
        // A launch in a linked worktree, or outside a repository, is not held.
        let linked = place("/linked", Some("/linked"), true);
        let inside = place("/linked/a.txt", Some("/linked"), true);
        assert_eq!(closed(&linked, &inside, None, true, false), None);
        let bare = place("/plain", None, false);
        let file = place("/plain/a.txt", None, false);
        assert_eq!(closed(&bare, &file, None, true, false), None);
    }

    #[test]
    fn a_process_started_in_a_session_worktree_is_fenced_to_it() {
        let cwd = tree("/repo/.ryuzi/worktrees/w/sub");
        let named = tree("/repo/.ryuzi/worktrees/w");
        assert_eq!(
            launched_in(&cwd, Some(&named)),
            Some(("/repo/.ryuzi/worktrees/w".into(), "/repo".into()))
        );
        assert_eq!(launched_in(&main("/repo"), Some(&named)), None);
        // A launch in a worktree that its job does not name.
        assert_eq!(launched_in(&cwd, None), None);
        let own = place("/linked", Some("/linked"), true);
        assert_eq!(launched_in(&own, Some(&own)), None);
    }

    #[test]
    fn a_session_in_a_worktree_keeps_the_rest_of_the_checkout_closed() {
        let fence = Some((Path::new("/repo/.ryuzi/worktrees/w"), Path::new("/repo")));
        let cwd = tree("/repo/.ryuzi/worktrees/w");
        let own = tree("/repo/.ryuzi/worktrees/w/a.txt");
        let other = place(
            "/repo/.ryuzi/worktrees/theirs/a.txt",
            Some("/repo/.ryuzi/worktrees/theirs"),
            true,
        );
        for required in [false, true] {
            assert_eq!(closed(&cwd, &own, fence, required, false), None);
            for target in [&main("/repo/a.txt"), &other] {
                assert_eq!(
                    closed(&cwd, target, fence, required, false),
                    Some(Closed::Outside)
                );
            }
        }
        // A sub-agent with its own worktree writes there alone, though it lies in the checkout.
        let theirs = place(
            "/repo/.ryuzi/worktrees/theirs",
            Some("/repo/.ryuzi/worktrees/theirs"),
            true,
        );
        let (held, checkout) = fence_of(&theirs).unwrap();
        let held = Some((held.as_path(), checkout.as_path()));
        assert_eq!(closed(&theirs, &other, held, true, true), None);
        for target in [&main("/repo/a.txt"), &own] {
            assert_eq!(
                closed(&theirs, target, held, false, true),
                Some(Closed::Outside)
            );
        }
        // Outside the repository nothing is fenced.
        let outside = place("/elsewhere/a.txt", None, false);
        assert_eq!(closed(&cwd, &outside, fence, true, false), None);
    }
}
