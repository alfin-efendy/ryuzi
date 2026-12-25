//! A Session that ended in a worktree goes on there when it is resumed (F12 R56 and R58;
//! fixtures/background/worktree-resume-print.json and worktree-resume-120x40.json): what its
//! journal keeps of the worktree, whether the folder it names is entered, and the texts when it
//! is not. The words are the reference's.

use std::path::{Path, PathBuf};

use super::{moved_in, moved_out, Session, MOVED_OUT};
use crate::domain::session::Message;

/// What the journal keeps of the worktree a Session is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stay {
    /// The working directory the Session goes back to when it leaves the worktree.
    pub original: PathBuf,
    pub path: PathBuf,
    pub branch: Option<String>,
    /// The commit the worktree started at, when it is the Session's own.
    pub made_from: Option<String>,
}

impl From<&Session> for Stay {
    fn from(session: &Session) -> Stay {
        Stay {
            original: session.original.clone(),
            path: session.path.clone(),
            branch: session.branch.clone(),
            made_from: session.made_from.clone(),
        }
    }
}

/// What the disk and git say of the folder a journal names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Gone,
    /// A link leads to it, or git does not say what it is.
    Unverified,
    /// Commands there would write to the checkout at this folder instead.
    Elsewhere(PathBuf),
    /// It is the main checkout the launch is in.
    LaunchCheckout,
    /// A folder outside every checkout.
    Plain,
    /// A checkout of the repository whose main one is at `repository`.
    Checkout {
        repository: PathBuf,
        /// The lock an ended process left on it.
        left: Option<String>,
    },
}

/// Where a resumed Session starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    In(Session),
    Out(Out),
}

/// Why a resumed Session does not go back to the worktree at `path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Out {
    pub path: PathBuf,
    why: Why,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Why {
    Gone,
    Unverified,
    /// Why the Session's work would not be apart there.
    Refused(String),
}

/// Where the Session of `stay` starts, by what its folder is.
pub fn start(stay: Stay, place: Place) -> Start {
    let path = stay.path;
    let why = match place {
        Place::Gone => Why::Gone,
        Place::Unverified => Why::Unverified,
        Place::Elsewhere(root) => Why::Refused(format!(
            "git resolves its working tree to {} (a core.worktree redirect, or a checkout \
             discovered above it), so commands run there would write outside the worktree. \
             Remove the redirect, restore the worktree's own .git, or recreate the worktree, \
             then retry.",
            root.to_string_lossy().replace('\\', "/")
        )),
        Place::LaunchCheckout => Why::Refused(
            "it is the checkout this session launched from. An honest launch-from-inside and a \
             forged record are indistinguishable here, so both are refused \u{2014} launch from \
             the parent checkout to enter or resume this worktree."
                .into(),
        ),
        Place::Plain => {
            return Start::In(Session {
                original: stay.original,
                repository: path.clone(),
                path,
                branch: None,
                lock: None,
                made_from: None,
            });
        }
        Place::Checkout { repository, left } => {
            // A journal gives no right to a branch that does not carry the worktree's name.
            let own = made_on(&path);
            let made_from = stay.made_from.filter(|_| stay.branch == own);
            return Start::In(Session {
                original: stay.original,
                path,
                branch: stay.branch,
                repository,
                lock: left.filter(|_| made_from.is_some()),
                made_from,
            });
        }
    };
    Start::Out(Out { path, why })
}

/// The branch a worktree at `path` is made on.
pub fn made_on(path: &Path) -> Option<String> {
    let folder = path.file_name()?.to_string_lossy();
    Some(super::branch(&folder))
}

/// Whether `reason` is a Session's lock on the worktree in the folder `folder`.
pub fn locks(folder: &str, reason: &str) -> bool {
    let held = reason.strip_prefix("ryuzi session ");
    let name = held.and_then(|held| held.rsplit_once(" (pid "));
    name.is_some_and(|(name, _)| super::folder(name) == folder)
}

/// Why `-w` enters no worktree at `shown`, a folder of the repository that is a link
/// (print-w-exists-link).
pub fn link_in_place(shown: &Path) -> String {
    format!(
        "Cannot create worktree: {} in the repository is a symlink. A repository-committed \
         symlink at .ryuzi, .ryuzi/worktrees, or .ryuzi/worktrees/<name> could redirect worktree \
         creation outside the repository. Remove the symlink and retry.",
        shown.display()
    )
}

/// Why `-w` neither makes the worktree `name` at `path` nor enters what is there, with what git
/// said (print-w-exists-plain).
pub fn not_reusable(name: &str, path: &Path, said: &str) -> String {
    format!(
        "worktree \"{name}\" already exists at {} but cannot be reused ({said}). Remove that \
         directory (with `git worktree remove` if it's a registered worktree, or by deleting it \
         if it's a stray directory) or pass a different --worktree name.",
        path.display()
    )
}

impl Out {
    /// Whether the Session is in no worktree from now on. A folder that could not be verified is
    /// tried again at the next resume.
    pub fn clears(&self) -> bool {
        self.why != Why::Unverified
    }

    /// Whether print mode ends without sending anything. It goes on without a worktree that is
    /// gone, but not beside one it does not enter.
    pub fn ends_print(&self) -> bool {
        self.why != Why::Gone
    }

    /// What print mode says on stderr (print-gone, print-plain, print-link-out).
    pub fn in_print(&self) -> String {
        let path = self.path.display();
        match &self.why {
            Why::Gone => format!(
                "Notice: the worktree {path} for this session no longer exists; continuing in \
                 the current directory without worktree isolation. The worktree binding has been \
                 cleared."
            ),
            Why::Unverified => format!(
                "Error: could not verify worktree {path} for this resume, so the resume was \
                 aborted rather than continuing without isolation. This is usually transient \
                 \u{2014} the worktree binding is kept; re-run the command to retry."
            ),
            Why::Refused(why) => format!(
                "Error: cannot resume into worktree {path}: Refusing to use {path} as an \
                 isolation worktree: {why} This session was not started. The worktree binding \
                 has been cleared; re-running will continue in the current directory without \
                 worktree isolation."
            ),
        }
    }

    /// What the shell says under the conversation (worktree-resume-120x40.json, cut-gone,
    /// cut-plain and cut-link).
    pub fn in_shell(&self) -> String {
        let path = self.path.display();
        match &self.why {
            Why::Gone => format!(
                "Your worktree {path} no longer exists, so this session is working in the \
                 current directory without worktree isolation. The worktree binding has been \
                 cleared."
            ),
            Why::Unverified => format!(
                "Could not verify your worktree {path} this time, so this session is working in \
                 the current directory without worktree isolation. The worktree binding is kept \
                 and a later --resume will retry it. If this keeps happening, the worktree's git \
                 metadata may need repair."
            ),
            Why::Refused(why) => format!(
                "Did not re-enter your worktree {path}: Refusing to use {path} as an isolation \
                 worktree: {why} This session's worktree binding has been cleared; you are \
                 working in the current directory without worktree isolation."
            ),
        }
    }
}

const UPDATE: &str = "# Environment update\n - Primary working directory: ";

/// Whether `message` is an environment update.
pub fn is_update(message: &Message) -> bool {
    matches!(message, Message::System(text) if text.starts_with(UPDATE))
}

/// The environment update for a Session that is opened again in `now`, in the worktree
/// `entered` if it is in one: where the history last put the Model in another worktree, it is
/// told of the move (print-gone, print-fork, print-changed-far, print-changed-plain). The first
/// message names `now` in any case.
pub fn update(history: &[Message], now: &Path, entered: Option<&Session>) -> Option<String> {
    let told = history.iter().rev().find_map(|message| match message {
        Message::System(text) => text.strip_prefix(UPDATE),
        _ => None,
    })?;
    let line = told.lines().next()?;
    let was = line
        .rsplit_once(" (was ")
        .map_or(line, |(folder, _)| folder);
    let was = Path::new(was);
    if told.ends_with(MOVED_OUT) || was == now {
        return None;
    }
    Some(match entered {
        Some(entered) if entered.repository == entered.path && entered.branch.is_none() => format!(
            "{}\n - Is a git repository: false (was true)",
            moved_in(now, was, false)
        ),
        Some(_) => moved_in(now, was, false),
        None => moved_out(now, was),
    })
}
