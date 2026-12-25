//! The end of a Session that works in a worktree: what the worktree holds, whether the person is
//! asked about it, and the texts (fixtures/background/worktree-shell-120x40.json; F12 R58). The
//! words are the reference's; those the recording does not have are from its source
//! (chunk-7efwbsvy.js, by static reading).

use super::{counted, quoted, Session};

/// What a worktree's HEAD is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    /// The branch the Session made.
    Own,
    /// Another branch; whether that one has commits the worktree did not start with.
    Other {
        branch: String,
        ahead: bool,
    },
    Detached,
}

/// What a worktree holds that its removal would delete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// Changed files, and new ones outside a new folder.
    pub files: usize,
    /// New folders, whatever they hold.
    pub folders: usize,
    /// The commits since the worktree's start that only the Session's branch or a detached HEAD
    /// holds.
    pub commits: usize,
    pub head: Head,
}

impl Standing {
    /// Whether files are lost that no commit has.
    pub fn uncommitted(&self) -> bool {
        self.files + self.folders > 0
    }

    /// Whether a person who was told `told` was told of everything here.
    pub fn within(&self, told: &Standing) -> bool {
        self.files <= told.files
            && self.folders <= told.folders
            && self.commits <= told.commits
            && self.head == told.head
    }
}

/// What git and the folder say of a worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    /// The folder is gone.
    Gone,
    /// The changes or the commits cannot be counted.
    Unknown,
    Holds(Standing),
}

/// What becomes of the worktree when the person leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leaving {
    /// The Session did not make it: it stays as it is.
    Left,
    Gone,
    /// Nothing is lost with it: it goes without a question.
    Remove(Standing),
    Ask(Question),
}

/// The question whether to keep the worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// What would be lost.
    pub about: String,
    /// What Keep and Remove do.
    pub keep: String,
    pub remove: String,
    /// What the question told of; None when it could not be counted.
    pub told: Option<Standing>,
}

/// What becomes of the worktree of `session`, which holds what `see` finds, when the person
/// leaves the Session, whose name is `named`.
pub fn leaving(session: &Session, see: impl FnOnce() -> Seen, named: Option<&str>) -> Leaving {
    if session.started_at().is_none() {
        return Leaving::Left;
    }
    let told = match see() {
        Seen::Gone => return Leaving::Gone,
        Seen::Unknown => None,
        Seen::Holds(standing) => Some(standing),
    };
    let lost = |standing: &Standing| standing.uncommitted() || standing.commits > 0;
    match told {
        // Another branch with commits of its own is kept, but the person may not expect it there.
        Some(standing)
            if !lost(&standing)
                && named.is_none()
                && !matches!(standing.head, Head::Other { ahead: true, .. }) =>
        {
            Leaving::Remove(standing)
        }
        told => Leaving::Ask(Question {
            about: about(session, told.as_ref(), named),
            keep: format!("Stays at {}", session.path.display()),
            remove: remove_does(session, told.as_ref()),
            told,
        }),
    }
}

/// The branch the Session made, as its texts name it.
fn own(session: &Session) -> &str {
    session.branch.as_deref().unwrap_or_default()
}

/// What the question says would be lost.
fn about(session: &Session, told: Option<&Standing>, named: Option<&str>) -> String {
    let own = own(session);
    let Some(standing) = told else {
        return format!(
            "You have uncommitted files that could not be counted (git could not check the \
             worktree's config or read a checkout there), and the branch {own} may hold commits \
             that could not be counted. The branch will be deleted if you remove."
        );
    };
    let mut parts = Vec::new();
    if standing.files > 0 {
        let files = counted(standing.files, "uncommitted file", "uncommitted files");
        parts.push(files);
    }
    if standing.folders > 0 {
        let folders = counted(standing.folders, "new folder", "new folders");
        parts.push(match standing.files {
            0 => format!("{folders} of uncommitted files"),
            _ => folders,
        });
    }
    let commits = (standing.commits > 0).then(|| {
        let on = match &standing.head {
            Head::Own => String::new(),
            Head::Other { branch, .. } => format!(" that branch {branch} doesn't have"),
            Head::Detached => " or at the detached HEAD".to_owned(),
        };
        let commits = counted(standing.commits, "commit", "commits");
        format!("{commits} on {own}{on}")
    });
    let mut text = match (parts.is_empty(), commits, named) {
        (false, Some(commits), _) => format!(
            "You have {} and {commits}. All will be lost if you remove.",
            parts.join(", ")
        ),
        (false, None, _) => format!(
            "You have {}. These will be lost if you remove the worktree.",
            parts.join(" and ")
        ),
        (true, Some(commits), _) => {
            let goes = match (&standing.head, standing.commits) {
                (Head::Own, _) => "The branch will be deleted".to_owned(),
                (Head::Other { .. }, _) => format!("Branch {own} will be deleted"),
                (Head::Detached, 1) => "It may be lost".to_owned(),
                (Head::Detached, _) => "They may be lost".to_owned(),
            };
            format!("You have {commits}. {goes} if you remove the worktree.")
        }
        (true, None, Some(name)) => format!(
            "This session was named \"{name}\". Keep the worktree to resume it later, or remove \
             it to clean up."
        ),
        (true, None, None) => "You are working in a worktree. Keep it to continue working there, \
                               or remove it to clean up."
            .to_owned(),
    };
    if let Head::Other { branch, .. } = &standing.head {
        text.push_str(&format!(
            " The worktree is now on branch {branch}, which is kept either way."
        ));
    }
    text
}

/// What the question says Remove does.
fn remove_does(session: &Session, told: Option<&Standing>) -> String {
    let own = own(session);
    let all = "All changes and commits will be lost.";
    let Some(standing) = told else {
        return all.to_owned();
    };
    let elsewhere = matches!(standing.head, Head::Other { .. });
    match (standing.uncommitted(), standing.commits > 0) {
        (false, false) => "Clean up the worktree directory.".to_owned(),
        _ if !elsewhere => all.to_owned(),
        (true, false) => "All uncommitted changes will be lost.".to_owned(),
        (false, true) => format!("Commits only on {own} will be lost."),
        (true, true) => format!("Uncommitted changes and commits only on {own} will be lost."),
    }
}

pub const TITLE: &str = "Exiting worktree session";
pub const KEEP: &str = "Keep worktree";
pub const REMOVE: &str = "Remove worktree";
/// Printed after the end, before a removal.
pub const REMOVING: &str = "Removing worktree\u{2026}";

/// Printed after the end: the person kept the worktree.
pub fn kept(session: &Session) -> String {
    let on = (session.branch.as_ref()).map_or_else(String::new, |b| format!(" on branch {b}"));
    let path = session.path.display();
    format!("Worktree kept. Your work is saved at {path}{on}")
}

/// Printed after a removal the person chose, who was told of `told`.
pub fn removed(session: &Session, told: Option<&Standing>) -> String {
    let own = own(session);
    let Some(standing) = told else {
        return format!(
            "Worktree and branch {own} removed. Any uncommitted changes were discarded."
        );
    };
    let commits = counted(standing.commits, "commit", "commits");
    let on = format!(" on {own}");
    match (standing.commits, standing.uncommitted()) {
        (0, false) => "Worktree removed.".to_owned(),
        (0, true) => "Worktree removed. Uncommitted changes were discarded.".to_owned(),
        (_, true) => {
            let on = match standing.head {
                Head::Other { .. } => &on,
                _ => "",
            };
            format!("Worktree removed. {commits}{on} and uncommitted changes were discarded.")
        }
        (n, false) => {
            let on = match standing.head {
                Head::Detached => "",
                _ => &on,
            };
            let were = if n == 1 { "was" } else { "were" };
            format!("Worktree removed. {commits}{on} {were} discarded.")
        }
    }
}

/// Printed after a removal without a question.
pub fn removed_unasked(head: &Head) -> String {
    match head {
        Head::Other { branch, .. } => format!("Worktree removed. Branch {branch} is kept."),
        _ => "Worktree removed (no changes)".to_owned(),
    }
}

/// Why a removal left the worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stays {
    /// It holds more than the person was told of.
    NewWork,
    /// git refused, or another owner holds it.
    Refused,
}

/// Printed when a removal left the worktree: where it is.
pub fn stays(session: &Session, why: Stays) -> String {
    let path = session.path.display().to_string();
    match why {
        Stays::NewWork => format!(
            "Worktree kept at {path}: it now holds new work. Check it, then remove the worktree."
        ),
        Stays::Refused => format!("Couldn't remove worktree. Kept at {}.", quoted(&path)),
    }
}

/// Printed after the end of a Session that entered a worktree it did not make.
pub fn returned(session: &Session) -> String {
    format!(
        "Returned to {} (worktree at {} left in place)",
        session.original.display(),
        session.path.display()
    )
}

/// Printed when the worktree's folder is gone.
pub fn gone(session: &Session) -> String {
    let path = session.path.display();
    format!("Worktree at {path} is no longer accessible. Exiting")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const PATH: &str = "/r/ws/.ryuzi/worktrees/c12wt";

    fn session() -> Session {
        Session {
            original: PathBuf::from("/r/ws"),
            path: PathBuf::from(PATH),
            branch: Some("worktree-c12wt".into()),
            repository: PathBuf::from("/r/ws"),
            lock: Some("lock".into()),
            made_from: Some("base".into()),
            launched_from: None,
        }
    }

    fn holds(files: usize, folders: usize, commits: usize) -> Standing {
        Standing {
            files,
            folders,
            commits,
            head: Head::Own,
        }
    }

    fn other(files: usize, commits: usize, ahead: bool) -> Standing {
        let branch = "elsewhere".to_owned();
        Standing {
            head: Head::Other { branch, ahead },
            ..holds(files, 0, commits)
        }
    }

    fn detached(commits: usize) -> Standing {
        Standing {
            head: Head::Detached,
            ..holds(0, 0, commits)
        }
    }

    fn asked(seen: Seen, named: Option<&str>) -> Question {
        match leaving(&session(), || seen.clone(), named) {
            Leaving::Ask(question) => question,
            other => panic!("{seen:?}: {other:?}"),
        }
    }

    const ALL: &str = "All changes and commits will be lost.";
    const NONE: &str = "Clean up the worktree directory.";
    const ELSEWHERE: &str = " The worktree is now on branch elsewhere, which is kept either way.";

    /// What would be lost with one kind of work or two, as recorded.
    #[test]
    fn the_question_says_what_would_be_lost() {
        for (standing, about, remove) in [
            (
                holds(1, 0, 0),
                "You have 1 uncommitted file. These will be lost if you remove the worktree.",
                ALL,
            ),
            (
                holds(1, 1, 0),
                "You have 1 uncommitted file and 1 new folder. These will be lost if you remove \
                 the worktree.",
                ALL,
            ),
            (
                holds(0, 1, 0),
                "You have 1 new folder of uncommitted files. These will be lost if you remove \
                 the worktree.",
                ALL,
            ),
            (
                holds(0, 0, 1),
                "You have 1 commit on worktree-c12wt. The branch will be deleted if you remove \
                 the worktree.",
                ALL,
            ),
            (
                holds(2, 0, 2),
                "You have 2 uncommitted files and 2 commits on worktree-c12wt. All will be lost \
                 if you remove.",
                ALL,
            ),
            (
                detached(1),
                "You have 1 commit on worktree-c12wt or at the detached HEAD. It may be lost if \
                 you remove the worktree.",
                ALL,
            ),
            (
                other(0, 0, true),
                "You are working in a worktree. Keep it to continue working there, or remove it \
                 to clean up.",
                NONE,
            ),
        ] {
            assert_question(standing, about, remove);
        }
    }

    /// The words that are not recorded: plurals, three kinds of work, and work left on the
    /// Session's branch while the worktree is on another one.
    #[test]
    fn the_question_has_the_source_words_for_the_rest() {
        for (standing, about, remove) in [
            (
                holds(2, 2, 1),
                "You have 2 uncommitted files, 2 new folders and 1 commit on worktree-c12wt. All \
                 will be lost if you remove.",
                ALL,
            ),
            (
                detached(2),
                "You have 2 commits on worktree-c12wt or at the detached HEAD. They may be lost \
                 if you remove the worktree.",
                ALL,
            ),
            (
                other(1, 0, false),
                "You have 1 uncommitted file. These will be lost if you remove the worktree.",
                "All uncommitted changes will be lost.",
            ),
            (
                other(0, 1, false),
                "You have 1 commit on worktree-c12wt that branch elsewhere doesn't have. Branch \
                 worktree-c12wt will be deleted if you remove the worktree.",
                "Commits only on worktree-c12wt will be lost.",
            ),
            (
                other(1, 1, false),
                "You have 1 uncommitted file and 1 commit on worktree-c12wt that branch \
                 elsewhere doesn't have. All will be lost if you remove.",
                "Uncommitted changes and commits only on worktree-c12wt will be lost.",
            ),
        ] {
            assert_question(standing, about, remove);
        }
    }

    #[track_caller]
    fn assert_question(standing: Standing, about: &str, remove: &str) {
        let question = asked(Seen::Holds(standing.clone()), None);
        let elsewhere = match standing.head {
            Head::Other { .. } => ELSEWHERE,
            _ => "",
        };
        assert_eq!(question.about, format!("{about}{elsewhere}"));
        assert_eq!(question.remove, remove, "{standing:?}");
        assert_eq!(question.keep, format!("Stays at {PATH}"));
        assert_eq!(question.told, Some(standing));
    }

    /// Nothing to lose asks nothing, unless the Session has a name; what cannot be counted asks.
    #[test]
    fn a_worktree_with_nothing_to_lose_is_removed_unasked() {
        let session = session();
        for standing in [holds(0, 0, 0), detached(0), other(0, 0, false)] {
            let seen = Seen::Holds(standing.clone());
            assert_eq!(
                leaving(&session, || seen.clone(), None),
                Leaving::Remove(standing)
            );
            let named = asked(seen, Some("probe-name"));
            let about = "This session was named \"probe-name\". Keep the worktree to resume it \
                         later, or remove it to clean up.";
            assert!(named.about.starts_with(about), "{}", named.about);
            assert_eq!(named.remove, NONE);
        }
        let unknown = asked(Seen::Unknown, None);
        assert_eq!(unknown.told, None);
        assert_eq!(
            unknown.about,
            "You have uncommitted files that could not be counted (git could not check the \
             worktree's config or read a checkout there), and the branch worktree-c12wt may hold \
             commits that could not be counted. The branch will be deleted if you remove."
        );
        assert_eq!(unknown.remove, ALL);
        assert_eq!(leaving(&session, || Seen::Gone, None), Leaving::Gone);
    }

    /// A worktree the Session entered by `path` is not looked at; one of a launch with `-w` is the
    /// person's to have removed here, though not ExitWorktree's to remove.
    #[test]
    fn only_a_worktree_the_session_made_is_asked_about() {
        let entered = Session {
            made_from: None,
            ..session()
        };
        let see = || panic!("looked at");
        assert_eq!(leaving(&entered, see, Some("name")), Leaving::Left);
        let launched = Session {
            launched_from: Some("base".into()),
            ..entered
        };
        let dirty = || Seen::Holds(holds(1, 0, 0));
        assert!(matches!(leaving(&launched, dirty, None), Leaving::Ask(_)));
        assert!(!launched.owned());
    }

    #[test]
    fn a_removal_says_what_went() {
        let session = session();
        for (standing, text) in [
            (holds(1, 0, 0), "Uncommitted changes were discarded."),
            (holds(0, 0, 1), "1 commit on worktree-c12wt was discarded."),
            (
                holds(0, 0, 2),
                "2 commits on worktree-c12wt were discarded.",
            ),
            (
                holds(0, 1, 2),
                "2 commits and uncommitted changes were discarded.",
            ),
            (detached(1), "1 commit was discarded."),
            // By the source.
            (
                other(1, 1, false),
                "1 commit on worktree-c12wt and uncommitted changes were discarded.",
            ),
        ] {
            let said = removed(&session, Some(&standing));
            assert_eq!(said, format!("Worktree removed. {text}"));
        }
        let nothing = removed(&session, Some(&other(0, 0, true)));
        assert_eq!(nothing, "Worktree removed.");
        assert_eq!(removed_unasked(&Head::Own), "Worktree removed (no changes)");
        // By the source, as the next.
        let elsewhere = other(0, 0, false).head;
        assert_eq!(
            removed_unasked(&elsewhere),
            "Worktree removed. Branch elsewhere is kept."
        );
        assert_eq!(
            removed(&session, None),
            "Worktree and branch worktree-c12wt removed. Any uncommitted changes were discarded."
        );
    }

    #[test]
    fn a_worktree_that_stays_is_named_with_its_folder() {
        let session = session();
        assert_eq!(
            kept(&session),
            format!("Worktree kept. Your work is saved at {PATH} on branch worktree-c12wt")
        );
        assert_eq!(
            stays(&session, Stays::Refused),
            format!("Couldn't remove worktree. Kept at \u{201c}{PATH}\u{201d}.")
        );
        assert_eq!(
            returned(&session),
            format!("Returned to /r/ws (worktree at {PATH} left in place)")
        );
        // By the source, as the next.
        assert_eq!(
            stays(&session, Stays::NewWork),
            format!(
                "Worktree kept at {PATH}: it now holds new work. Check it, then remove the \
                 worktree."
            )
        );
        assert_eq!(
            gone(&session),
            format!("Worktree at {PATH} is no longer accessible. Exiting")
        );
    }

    #[test]
    fn work_the_question_did_not_name_is_new() {
        let told = holds(1, 0, 1);
        for (now, within) in [
            (holds(1, 0, 1), true),
            (holds(0, 0, 0), true),
            (holds(2, 0, 1), false),
            (holds(1, 1, 1), false),
            (holds(1, 0, 2), false),
            (other(1, 1, false), false),
        ] {
            assert_eq!(now.within(&told), within, "{now:?}");
        }
    }
}
