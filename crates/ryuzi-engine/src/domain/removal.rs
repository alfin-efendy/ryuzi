//! What `rm <id>` says (fixtures/background/rm-piped.json, bg-worktree-permission.json and
//! remove-dirty-sibling-120x40.json), and why it keeps a job with its worktree (the words by static
//! reading of chunk-06334fgv.js `DFs`, the checks of chunk-yw9syv6a.js `uMe`).

use super::worktree::quoted;

/// What `--discard-unpushed <commit>@<worktree-id>` names: the commit and the worktree an earlier
/// refusal showed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub head: String,
    pub worktree: String,
}

/// The consents a removal was given: `rm`'s two, each with a value an earlier refusal showed,
/// and the agent view's.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Consent {
    /// `--discard-unpushed`.
    pub discard: Option<Pin>,
    /// `--force-remove-worktree <worktree-id>`.
    pub force: Option<String>,
    /// The removal the agent view's second Ctrl+X confirms, which discards uncommitted changes
    /// (remove-dirty-sibling-120x40.json; chunk-yw9syv6a.js `uMe`, `force`). The view's keys
    /// are F02's.
    pub confirmed: bool,
}

/// The process a lock of Ryuzi's names: `ryuzi session <name> (pid N)` of a Session, or
/// `ryuzi agent <name> (pid N)` of a sub-agent (ADR 0087).
pub fn lock_pid(reason: &str) -> Option<u32> {
    let rest =
        (reason.strip_prefix("ryuzi session ")).or_else(|| reason.strip_prefix("ryuzi agent "))?;
    let (_, pid) = rest.strip_suffix(')')?.rsplit_once(" (pid ")?;
    pid.parse().ok()
}

/// Whether `value` is a worktree id: 32 lowercase hexadecimal digits (chunk-yw9syv6a.js `$Fs`).
pub fn is_worktree_id(value: &str) -> bool {
    hexadecimal(value) && value.len() == 32
}

/// Whether `value` is a whole commit id (chunk-yx01g0pp.js `B0`).
pub fn is_commit(value: &str) -> bool {
    hexadecimal(value) && matches!(value.len(), 40 | 64)
}

fn hexadecimal(value: &str) -> bool {
    value
        .bytes()
        .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// The most commits that are counted (chunk-yw9syv6a.js `Ur`).
pub const COUNTED: usize = 1000;

/// The commits of a worktree that are on no remote, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpushed {
    pub count: usize,
    pub branch: Option<String>,
    pub head: String,
    pub subject: String,
}

impl Unpushed {
    /// `2 unpushed commits on topic: 0123456 subject and 1 more.` (`u0l`).
    fn said(&self) -> String {
        let plus = if self.count >= COUNTED { "+" } else { "" };
        let commits = if self.count == 1 { "commit" } else { "commits" };
        let branch = self.branch.as_deref().unwrap_or("detached HEAD");
        let short = self.head.get(..7).unwrap_or(&self.head);
        let more = match self.count {
            0 | 1 => String::new(),
            count => format!(" and {}{plus} more", count - 1),
        };
        format!(
            "{}{plus} unpushed {commits} on {branch}: {short} {}{more}.",
            self.count, self.subject
        )
    }
}

/// Why `rm` keeps a job and its worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// Uncommitted changes.
    Dirty,
    /// Commits on no remote, and the discard it offers.
    Unpushed {
        unpushed: Option<Box<Unpushed>>,
        offer: Option<Pin>,
    },
    /// The job of this id, which runs, records the worktree too.
    InUse(String),
    /// The same commits, but another finished job records the worktree too: no discard is offered.
    UnpushedShared(Option<Box<Unpushed>>),
    /// Another job records the worktree too, and the removal would discard something of it.
    Shared,
    /// Whether another job records the worktree could not be told.
    Unreadable,
    /// A lock not ours to release, and the running process it names when it is Ryuzi's.
    LiveLock(Option<u32>),
    /// A live Session, so described, works inside it.
    Occupied(String),
    /// It could not be removed, for `why`, and what can be done then.
    Failed { why: String, next: Next },
}

/// What the profile's other finished jobs say of a worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Siblings {
    /// None records it.
    None,
    /// One records it too.
    Claim,
    /// One could not be read.
    Unreadable,
}

/// What follows a removal that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// The forced removal of this worktree id, with the discard already given; `retry` once
    /// Ryuzi's own deletion of the folder failed.
    Force {
        worktree: String,
        discard: Option<Pin>,
        retry: bool,
    },
    /// Another job that records the worktree withholds the forced removal.
    Shared,
    /// Uncommitted changes to tracked files withhold the forced removal.
    Tracked,
    /// Only by hand.
    ByHand,
}

impl Kept {
    /// The two lines under `kept <id> — …`: what is so, and what to do.
    fn lines(&self, id: &str) -> [String; 2] {
        let again = format!("run 'ryuzi rm {id}' again");
        let stays = "The session stays until the directory is gone.";
        match self {
            Kept::Dirty => [
                "The worktree has uncommitted changes. Deleting it would lose them.".into(),
                format!(
                    "commit or stash them and {again}, or remove the session from 'ryuzi agents' \
                     (ctrl+x twice) to discard them"
                ),
            ],
            Kept::Unpushed { unpushed, offer } => {
                let count = unpushed.as_ref().map_or(2, |unpushed| unpushed.count);
                let (they, them, exist) = match count {
                    1 => ("it", "it", "It exists"),
                    _ => ("they", "them", "They exist"),
                };
                let said = unpushed
                    .as_deref()
                    .map_or("The worktree has unpushed commits.".into(), Unpushed::said);
                let lose = if count == 1 { they } else { them };
                let next = match offer {
                    Some(pin) => format!(
                        "push {them} and {again}, or discard the worktree and its commits: ryuzi \
                         rm {id} --discard-unpushed {}@{}",
                        pin.head, pin.worktree
                    ),
                    None => format!("push {them}, then {again}"),
                };
                [
                    format!(
                        "{said} {exist} on no remote, so deleting the worktree would lose {lose}."
                    ),
                    next,
                ]
            }
            Kept::UnpushedShared(unpushed) => {
                let count = unpushed.as_ref().map_or(2, |unpushed| unpushed.count);
                let (they, them, exist) = match count {
                    1 => ("it", "it", "It exists"),
                    _ => ("they", "them", "They exist"),
                };
                let said = unpushed
                    .as_deref()
                    .map_or("The worktree has unpushed commits.".into(), Unpushed::said);
                [
                    format!(
                        "{said} {exist} on no remote, and another finished session also records \
                         this worktree, so {they} may be that session's work."
                    ),
                    format!("push {them} first, then {again}"),
                ]
            }
            Kept::InUse(job) => [
                format!(
                    "Another running background session ({job}) claims this worktree, so it isn't \
                     this session's to remove."
                ),
                format!("stop that session ('ryuzi stop {job}') or wait for it to finish, then {again}"),
            ],
            Kept::Shared => [
                "Another session's record also names this directory. The files in it may be that \
                 session's only output, so they aren't deleted on this session's behalf."
                    .into(),
                format!("if you don't need what's in it, remove the directory yourself, then {again}"),
            ],
            Kept::Unreadable => [
                "Couldn't verify that no other session's record names this directory (a session \
                 record, or the directory itself, couldn't be read)."
                    .into(),
                format!(
                    "{again}; if it keeps failing, check that ~/.ryuzi/jobs and the worktree's \
                     parent are readable"
                ),
            ],
            Kept::LiveLock(Some(pid)) => [
                format!(
                    "A Ryuzi lock on the worktree names a process that is still running (pid {pid})."
                ),
                format!(
                    "exit that session, or run 'git worktree unlock' on the worktree if the \
                     process is unrelated, then {again}"
                ),
            ],
            Kept::LiveLock(None) => [
                "The worktree is locked with 'git worktree lock' by something other than Ryuzi."
                    .into(),
                format!("if the lock is stale, run 'git worktree unlock' on it, then {again}"),
            ],
            Kept::Occupied(session) => [
                format!(
                    "A live Ryuzi session ({session}) is using the worktree as its working \
                     directory."
                ),
                format!(
                    "exit that session ('ryuzi stop <id>' if it runs in the background), then \
                     {again}"
                ),
            ],
            Kept::Failed { why, next } => {
                let mut why = why.clone();
                if let Some(first) = why.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                match next {
                    Next::Force {
                        worktree,
                        discard,
                        retry,
                    } => {
                        let discard = discard.as_ref().map_or_else(String::new, |pin| {
                            format!(" --discard-unpushed {}@{}", pin.head, pin.worktree)
                        });
                        let first = match retry {
                            true => {
                                "close anything using the directory or fix its permissions, then \
                                 retry"
                            }
                            false => {
                                "close anything still using the directory, then delete it anyway"
                            }
                        };
                        [
                            format!("Worktree not removed. {why}. {stays}"),
                            format!(
                                "{first}: ryuzi rm {id} --force-remove-worktree {worktree}{discard}"
                            ),
                        ]
                    }
                    Next::Tracked => [
                        format!(
                            "Worktree not removed. {why}. It also has uncommitted changes to \
                             tracked files, so Ryuzi won't delete the directory by force. {stays}"
                        ),
                        format!(
                            "commit or stash its uncommitted changes (or remove the directory \
                             yourself), then {again}"
                        ),
                    ],
                    Next::Shared => [
                        format!(
                            "Worktree not removed. {why}. Another session's record names the same \
                             worktree, so Ryuzi won't delete the directory by force. {stays}"
                        ),
                        format!(
                            "remove the directory yourself once neither session needs it, then \
                             {again}"
                        ),
                    ],
                    Next::ByHand => [
                        format!("Worktree not removed. {why}. {stays}"),
                        format!(
                            "remove the directory yourself if you don't need it, then {again}"
                        ),
                    ],
                }
            }
        }
    }
}

/// What `rm` prints on stdout when it keeps the job `id` with the worktree at `path`.
pub fn kept(id: &str, path: &str, reason: &Kept) -> String {
    let [first, second] = reason.lines(id);
    format!(
        "kept {id} — its worktree is still at {}\n  {first}\n  {second}\n",
        quoted(path)
    )
}

/// What became of the worktree of a removed job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removed {
    /// The job records no worktree.
    Job,
    /// The worktree at this path, as the job records it, was removed.
    Worktree(String),
    /// git no longer lists the folder, so it is left.
    LeftInPlace(String),
    /// git could not remove the folder, which was deleted by force; its branch is left.
    Forced {
        path: String,
        branch: Option<String>,
    },
}

/// What `rm` prints on stdout once the job `id` is removed.
pub fn removed(id: &str, what: &Removed) -> String {
    let lines = match what {
        Removed::Job => String::new(),
        Removed::Worktree(path) => format!("\n  worktree: {}", quoted(path)),
        Removed::LeftInPlace(path) => format!(
            "\n  worktree directory left at {} (git no longer recognized it)",
            quoted(path)
        ),
        Removed::Forced { path, branch } => {
            let left = branch.as_ref().map_or_else(String::new, |branch| {
                format!("\n  branch {} was left in the repository", quoted(branch))
            });
            format!(
                "\n  worktree directory deleted by force: {}{left}",
                quoted(path)
            )
        }
    };
    format!("removed {id}{lines}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "0123456789abcdef0123456789abcdef";
    const HEAD: &str = "89abcdef0123456789abcdef0123456789abcdef";

    /// bg-worktree-permission.json `expected.rmDirty` and `expected.rmClean`, with Ryuzi's names.
    #[test]
    fn a_dirty_worktree_is_kept_in_the_recorded_words() {
        assert_eq!(
            kept("0c12c12c", r"D:\r\.ryuzi\worktrees\w", &Kept::Dirty),
            "kept 0c12c12c — its worktree is still at “D:\\r\\.ryuzi\\worktrees\\w”\n  The worktree has uncommitted changes. Deleting it would lose them.\n  commit or stash them and run 'ryuzi rm 0c12c12c' again, or remove the session from 'ryuzi agents' (ctrl+x twice) to discard them\n"
        );
        assert_eq!(
            removed("0c12c12c", &Removed::Worktree(r"D:\w".into())),
            "removed 0c12c12c\n  worktree: “D:\\w”\n"
        );
        assert_eq!(removed("0c12c12c", &Removed::Job), "removed 0c12c12c\n");
    }

    /// chunk-06334fgv.js `DFs`, `unpushed`: the newest commit and how many more, and the discard
    /// pinned to that commit and that worktree.
    #[test]
    fn unpushed_commits_are_named_with_the_discard_they_offer() {
        let pin = Pin {
            head: HEAD.into(),
            worktree: DIGEST.into(),
        };
        let mut unpushed = Unpushed {
            count: 2,
            branch: Some("worktree-w".into()),
            head: HEAD.into(),
            subject: "add work".into(),
        };
        let lines = |unpushed: &Unpushed, offer: Option<Pin>| {
            Kept::Unpushed {
                unpushed: Some(Box::new(unpushed.clone())),
                offer,
            }
            .lines("0c12c12c")
        };
        assert_eq!(
            lines(&unpushed, Some(pin)),
            [
                "2 unpushed commits on worktree-w: 89abcde add work and 1 more. They exist on no remote, so deleting the worktree would lose them.".to_owned(),
                format!("push them and run 'ryuzi rm 0c12c12c' again, or discard the worktree and its commits: ryuzi rm 0c12c12c --discard-unpushed {HEAD}@{DIGEST}"),
            ]
        );
        unpushed.count = 1;
        unpushed.branch = None;
        assert_eq!(
            lines(&unpushed, None),
            [
                "1 unpushed commit on detached HEAD: 89abcde add work. It exists on no remote, so deleting the worktree would lose it.".to_owned(),
                "push it, then run 'ryuzi rm 0c12c12c' again".to_owned(),
            ]
        );
        unpushed.count = COUNTED;
        assert!(lines(&unpushed, None)[0].starts_with("1000+ unpushed commits"));
    }

    /// chunk-06334fgv.js `DFs`, `remove_failed`: the forced removal with the discard already
    /// given, or why it is withheld.
    #[test]
    fn a_failed_removal_offers_the_forced_one_unless_tracked_files_changed() {
        let failed = |next| {
            Kept::Failed {
                why: "git couldn't remove it (busy)".into(),
                next,
            }
            .lines("0c12c12c")
        };
        let force = |retry| Next::Force {
            worktree: DIGEST.into(),
            discard: Some(Pin {
                head: HEAD.into(),
                worktree: DIGEST.into(),
            }),
            retry,
        };
        let [first, second] = failed(force(false));
        let [_, again] = failed(force(true));
        assert_eq!(
            again,
            format!("close anything using the directory or fix its permissions, then retry: ryuzi rm 0c12c12c --force-remove-worktree {DIGEST} --discard-unpushed {HEAD}@{DIGEST}")
        );
        assert_eq!(
            first,
            "Worktree not removed. Git couldn't remove it (busy). The session stays until the directory is gone."
        );
        assert_eq!(
            second,
            format!("close anything still using the directory, then delete it anyway: ryuzi rm 0c12c12c --force-remove-worktree {DIGEST} --discard-unpushed {HEAD}@{DIGEST}")
        );
        assert!(failed(Next::Tracked)[0].contains("uncommitted changes to tracked files"));
        assert_eq!(
            removed(
                "0c12c12c",
                &Removed::Forced {
                    path: r"D:\w".into(),
                    branch: Some("worktree-w".into())
                }
            ),
            "removed 0c12c12c\n  worktree directory deleted by force: “D:\\w”\n  branch “worktree-w” was left in the repository\n"
        );
    }

    /// chunk-06334fgv.js `DFs`, `unpushed_shared` and `forceRemoveWithheld` `shared_record`: what
    /// another finished job records too is neither discarded nor forced.
    #[test]
    fn a_worktree_another_job_records_is_offered_no_discard_and_no_force() {
        let unpushed = Unpushed {
            count: 1,
            branch: Some("worktree-w".into()),
            head: HEAD.into(),
            subject: "add work".into(),
        };
        assert_eq!(
            Kept::UnpushedShared(Some(Box::new(unpushed))).lines("0c12c12c"),
            [
                "1 unpushed commit on worktree-w: 89abcde add work. It exists on no remote, and another finished session also records this worktree, so it may be that session's work.",
                "push it first, then run 'ryuzi rm 0c12c12c' again",
            ]
        );
        let failed = Kept::Failed {
            why: "git couldn't remove it (busy)".into(),
            next: Next::Shared,
        };
        assert_eq!(
            failed.lines("0c12c12c"),
            [
                "Worktree not removed. Git couldn't remove it (busy). Another session's record names the same worktree, so Ryuzi won't delete the directory by force. The session stays until the directory is gone.",
                "remove the directory yourself once neither session needs it, then run 'ryuzi rm 0c12c12c' again",
            ]
        );
    }

    #[test]
    fn only_ryuzis_locks_name_a_process() {
        assert_eq!(lock_pid("ryuzi session c12wt (pid 41)"), Some(41));
        assert_eq!(lock_pid("ryuzi agent agent-a1 (pid 7)"), Some(7));
        assert_eq!(lock_pid("kept by hand (pid 41)"), None);
        assert_eq!(lock_pid("ryuzi session c12wt"), None);
    }

    #[test]
    fn the_ids_of_a_pin_are_whole_lowercase_hexadecimal() {
        assert!(is_worktree_id(DIGEST) && is_commit(HEAD));
        assert!(is_commit(&"a".repeat(64)));
        for wrong in ["", "0123", &DIGEST.to_uppercase(), &"g".repeat(32)] {
            assert!(!is_worktree_id(wrong) && !is_commit(wrong), "{wrong}");
        }
    }
}
