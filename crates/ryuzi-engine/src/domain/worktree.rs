//! The names of the git worktree a Session works in with `-w, --worktree [name]` (ADR 0087;
//! fixtures/background/worktree-print.json): the check of a given name, the folder and branch it
//! gives, the reason of the git lock, a generated name, and the `worktree` settings that shape a
//! new worktree (fixtures/background/worktree-settings-print.json). EnterWorktree and
//! ExitWorktree move a Session into such a worktree and back: their inputs, the worktree the
//! Session is in, and their texts (fixtures/background/worktree-tools-print.json).

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub mod leaving;
pub mod resuming;

/// The most characters a name may have (chunk-w5hzhzjk.js, by static reading).
pub const NAME_MOST: usize = 64;

/// The file in the worktree's git directory that holds the commit it was made from (ADR 0087).
pub const BASE_FILE: &str = "RYUZI_BASE";

/// The repository configuration key that records that Ryuzi turned on git's per-worktree
/// configuration for a sparse checkout (ADR 0087).
pub const CONFIG_MARK: &str = "ryuzi.enabledWorktreeConfigExtension";

/// The `worktree` settings that shape a new worktree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// `symlinkDirectories`: folders of the main checkout linked into the worktree.
    pub symlink_directories: Vec<String>,
    /// `sparsePaths`: the only paths checked out, through a cone-mode sparse checkout.
    pub sparse_paths: Vec<String>,
    /// `baseRef` is `head`: the branch starts at the local HEAD instead of origin's default
    /// branch.
    pub base_ref_head: bool,
}

/// Why `name` cannot name a worktree, in the comparator's words, or `None` when it can: at most
/// 64 characters, and each `/`-separated segment neither `.` nor `..`, not `.git` and made of
/// letters, digits, dots, underscores and dashes (worktree-print.json, the backslash case;
/// chunk-w5hzhzjk.js for the others, by static reading).
pub fn refusal(name: &str) -> Option<String> {
    let length = name.chars().count();
    if length > NAME_MOST {
        return Some(format!(
            "Invalid worktree name: must be {NAME_MOST} characters or fewer (got {length})"
        ));
    }
    for segment in name.split('/') {
        if segment == "." || segment == ".." {
            return Some(format!(
                "Invalid worktree name \"{name}\": must not contain \".\" or \"..\" path segments"
            ));
        }
        if segment.to_ascii_lowercase().trim_end_matches('.') == ".git" {
            return Some(format!(
                "Invalid worktree name \"{name}\": \"{segment}\" is a reserved git directory name"
            ));
        }
        let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        if segment.is_empty() || !segment.chars().all(allowed) {
            return Some(format!(
                "Invalid worktree name \"{name}\": each \"/\"-separated segment must be non-empty \
                 and contain only letters, digits, dots, underscores, and dashes"
            ));
        }
    }
    None
}

/// The worktree's folder under `.ryuzi/worktrees`: the name with each `/` as `+`.
pub fn folder(name: &str) -> String {
    name.replace('/', "+")
}

/// The name of the worktree in the folder at `path`.
pub fn name(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_string_lossy().replace('+', "/"))
}

/// The branch the worktree is made on: `worktree-` and the folder.
pub fn branch(name: &str) -> String {
    format!("worktree-{}", folder(name))
}

/// The reason of the git lock the Session holds on its worktree: the name as given (ADR 0087).
pub fn lock_reason(name: &str, pid: u32) -> String {
    format!("ryuzi session {name} (pid {pid})")
}

/// The name of the worktree an Agent call with isolation "worktree" makes for its sub-agent
/// `id` (fixtures/background/subagent-worktree-print.json; chunk-w5hzhzjk.js, `hYn`).
pub fn agent_name(id: &str) -> String {
    format!("agent-{id}")
}

/// Whether `name` is one that Ryuzi gives the worktree of an agent, and nothing else: that of
/// [`agent_name`] for a sub-agent's ID, `a` and 16 hexadecimal digits, or for an agent of a
/// workflow the ID of its run, `wf_` and 8 and 3 hexadecimal digits, and the agent's number.
pub fn is_agents(name: &str) -> bool {
    let digits = |text: &str, count: usize| {
        let hexadecimal = |c| matches!(c, b'0'..=b'9' | b'a'..=b'f');
        text.len() == count && text.bytes().all(hexadecimal)
    };
    if let Some(id) = name.strip_prefix("agent-a") {
        return digits(id, 16);
    }
    let Some(run) = name.strip_prefix("wf_") else {
        return false;
    };
    match run.split('-').collect::<Vec<_>>()[..] {
        [run, more, agent] => {
            let number = !agent.is_empty() && agent.bytes().all(|c| c.is_ascii_digit());
            digits(run, 8) && digits(more, 3) && number
        }
        _ => false,
    }
}

/// The reason of the git lock a sub-agent holds on the worktree made for it while it runs
/// (subagent-worktree-print.json, fg-lock; ADR 0087 as amended).
pub fn agent_lock_reason(name: &str, pid: u32) -> String {
    format!("ryuzi agent {name} (pid {pid})")
}

/// The process whose sub-agent holds the worktree `name` with a lock of the reason `reason`, or
/// none when the lock is no such lock.
pub fn agent_lock_owner(name: &str, reason: &str) -> Option<u32> {
    let pid = reason.strip_prefix(&format!("ryuzi agent {name} (pid "))?;
    pid.strip_suffix(')')?.parse().ok()
}

const ADJECTIVES: [&str; 16] = [
    "amber", "bold", "brisk", "calm", "clever", "gentle", "golden", "happy", "lively", "lucky",
    "mellow", "quiet", "rapid", "silver", "sunny", "witty",
];
const GERUNDS: [&str; 16] = [
    "building", "climbing", "drawing", "drifting", "folding", "gliding", "humming", "jumping",
    "mixing", "painting", "reading", "rolling", "sailing", "singing", "spinning", "weaving",
];
const NOUNS: [&str; 16] = [
    "acorn", "badger", "canyon", "comet", "falcon", "harbor", "lantern", "meadow", "otter",
    "pebble", "pine", "river", "robin", "summit", "walnut", "willow",
];

/// A name for a worktree `-w` was given none for: adjective, gerund and noun joined by dashes,
/// picked by `random`'s three numbers (worktree-print.json, the unnamed case: the form only).
pub fn generated_name(random: [u32; 3]) -> String {
    let pick = |words: &[&'static str; 16], n: u32| words[n as usize % words.len()];
    format!(
        "{}-{}-{}",
        pick(&ADJECTIVES, random[0]),
        pick(&GERUNDS, random[1]),
        pick(&NOUNS, random[2])
    )
}

/// What an EnterWorktree call asks for: a new worktree, named or not, or a move into the
/// existing worktree at a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Enter {
    New(Option<String>),
    Existing(String),
}

/// What an ExitWorktree call asks for: whether to remove the worktree, and whether its work may
/// be discarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    pub remove: bool,
    pub discard: bool,
}

/// The input error of a schema check, as the comparator writes it
/// (fixtures/background/worktree-tools-print.json, name-space, name-65 and name-and-path).
fn input_error(issue: Value) -> String {
    let text = serde_json::to_string_pretty(&Value::Array(vec![issue])).unwrap();
    format!("InputValidationError: {text}")
}

/// EnterWorktree's input: a `name` the name check takes, or a `path`, not both. The texts of a
/// refused name and of both are the comparator's; any other wrong input is `Err(None)`.
pub fn enter_input(input: &Map<String, Value>) -> Result<Enter, Option<String>> {
    if input.keys().any(|key| key != "name" && key != "path") {
        return Err(None);
    }
    let text = |key: &str| match input.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(None),
    };
    let (name, path) = (text("name")?, text("path")?);
    if let Some(refused) = name.as_deref().and_then(refusal) {
        let issue = json!({"code": "custom", "message": refused, "path": ["name"]});
        return Err(Some(input_error(issue)));
    }
    match (name, path) {
        (Some(_), Some(_)) => {
            let message = "Provide at most one of `name` or `path`, not both.";
            let issue = json!({"code": "custom", "path": [], "message": message});
            Err(Some(input_error(issue)))
        }
        (name, None) => Ok(Enter::New(name)),
        (None, Some(path)) => Ok(Enter::Existing(path)),
    }
}

/// ExitWorktree's input: `action` `keep` or `remove`, and `discard_changes` a boolean if given.
pub fn exit_input(input: &Map<String, Value>) -> Option<Exit> {
    if input
        .keys()
        .any(|key| key != "action" && key != "discard_changes")
    {
        return None;
    }
    let remove = match input.get("action")?.as_str()? {
        "keep" => false,
        "remove" => true,
        _ => return None,
    };
    let discard = match input.get("discard_changes") {
        None => false,
        Some(value) => value.as_bool()?,
    };
    Some(Exit { remove, discard })
}

/// The worktree a Session is in after EnterWorktree or -w: the working directory it left first, the
/// worktree's folder and branch, the main checkout of its repository, and, for a worktree the
/// Session made or was launched into, the commit it started at. Only a worktree with that commit
/// is the Session's own: ExitWorktree removes no other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub original: PathBuf,
    pub path: PathBuf,
    pub branch: Option<String>,
    pub repository: PathBuf,
    /// A lock taken by this process, including at launch with -w, or left by an earlier process of
    /// a resumed Session.
    pub lock: Option<String>,
    /// EnterWorktree gives removal rights for a fresh branch and directory, and a launch with -w
    /// for the worktree it names (fixtures/background/worktree-resume-print.json, print-w-exit).
    pub made_from: Option<String>,
}

impl Session {
    /// Whether the worktree is the Session's own.
    pub fn owned(&self) -> bool {
        self.made_from.is_some()
    }
}

/// A worktree created with its branch, git lock and starting commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub path: PathBuf,
    pub branch: String,
    pub repository: PathBuf,
    pub base: String,
    pub lock: String,
}

impl Made {
    pub(crate) fn entered(self, original: PathBuf) -> Session {
        Session {
            original,
            path: self.path,
            branch: Some(self.branch),
            repository: self.repository,
            lock: Some(self.lock),
            made_from: Some(self.base),
        }
    }
}

/// Why EnterWorktree made no worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unmade {
    NotARepository,
    /// git's reason, in the comparator's words where it has them.
    Failed(String),
}

/// Why a worktree removal did not finish. ExitWorktree brings the Session back in both cases and
/// the call succeeds, as the comparator's does. With `Worktree` the worktree stays
/// ([`not_removed`]); with `Branch` the directory is already gone, only the branch stays, and the
/// comparator counts that as removed ([`removed`]).
#[derive(Debug)]
pub enum RemovalError {
    Worktree(String),
    Branch(String),
}

/// A worktree `git worktree list` shows: its folder, its branch, the main checkout of its
/// repository, and whether it lies under that checkout's `.ryuzi/worktrees` (ADR 0087).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub repository: PathBuf,
    pub managed: bool,
    /// Whether it is the folder it was asked for from.
    pub current: bool,
    /// The lock of another Ryuzi process that still runs.
    pub held: Option<String>,
}

/// What removing a worktree would discard: its uncommitted files and the commits its branch has
/// that its starting commit lacks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Changes {
    pub files: usize,
    pub commits: usize,
}

impl Changes {
    pub fn any(&self) -> bool {
        self.files > 0 || self.commits > 0
    }
}

fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The path or branch as the comparator quotes it in a result.
pub(super) fn quoted(text: &str) -> String {
    format!("\u{201c}{text}\u{201d}")
}

/// What the session is told after it moved into a worktree. Ryuzi's own words (ADR 0025).
const IN_WORKTREE: &str = "The session now works in this worktree. Leave it with ExitWorktree \
                           before the session ends; otherwise the user is asked at the end of the \
                           session whether to keep it.";

/// EnterWorktree's result for a worktree it made: the comparator's sentence, then Ryuzi's
/// guidance (fixtures/background/worktree-tools-print.json, enter-named).
pub fn created(path: &Path, branch: &str) -> String {
    format!(
        "Created worktree at {} on branch {}. {IN_WORKTREE}",
        quoted(&path.display().to_string()),
        quoted(branch)
    )
}

/// EnterWorktree's result for a worktree that existed (already-and-switch).
pub fn entered(path: &Path, branch: Option<&str>) -> String {
    let on = branch.map_or_else(String::new, |b| format!(" on branch {}", quoted(b)));
    format!(
        "Entered worktree at {}{on}. {IN_WORKTREE}",
        quoted(&path.display().to_string())
    )
}

/// The refusal of a second new worktree: the comparator's first sentence, then Ryuzi's words.
pub const ALREADY: &str = "Already in a worktree session. To move into another worktree that \
                           exists, give its `path`; to make a new one, leave this one with \
                           ExitWorktree first.";

/// The failure outside a git repository: the comparator's first sentence, then Ryuzi's words.
pub const NOT_A_REPOSITORY: &str = "Cannot create a worktree: not in a git repository and no \
                                    WorktreeCreate hooks are configured. Outside git, a worktree \
                                    needs WorktreeCreate and WorktreeRemove hooks in the settings.";

/// The question a move into a folder that is not one of the repository's worktrees under
/// `.ryuzi/worktrees` puts, which print mode refuses with this text (switch-unknown).
pub fn question(path: &Path) -> String {
    format!(
        "Enter the worktree at \"{}\"? This moves the session's working directory and write \
         access there, and loads project configuration (AGENTS.md, settings) from that location.",
        path.display()
    )
}

/// The reason print mode reports for that question (switch-unknown, system/permission_denied).
pub fn question_reason(path: &str) -> String {
    format!(
        "permission-root relocation to \"{path}\" \u{2014} a model-supplied worktree outside \
         .ryuzi/worktrees/"
    )
}

/// The failure of a move into a folder that is no worktree of the repository at `repository`,
/// after the person agreed to it (worktree-shell-120x40.json, path-outside).
pub fn unregistered(path: &Path, repository: &Path) -> String {
    format!(
        "Cannot enter worktree: {} is not a registered worktree of {root}. Run 'git -C {root} \
         worktree list' to see registered worktrees.",
        path.display(),
        root = repository.display()
    )
}

/// The same for the repository's main checkout (path-main).
pub fn main_checkout(path: &Path) -> String {
    format!(
        "Cannot enter worktree: {} is the main working tree, not a linked worktree.",
        path.display()
    )
}

/// Why the Session does not enter the worktree `found`, which the call names `path`, whatever the
/// person agreed to: it works there, it is `in_worktree` and this one is not under
/// `.ryuzi/worktrees`, or another process holds it (path-self, path-registered-in, path-locked).
pub fn closed(found: &Found, path: &Path, in_worktree: bool) -> Option<String> {
    let why = if found.current {
        "is the current working directory.".to_owned()
    } else if in_worktree && !found.managed {
        let trees = found.repository.join(".ryuzi").join("worktrees");
        format!(
            "is not under {}. Switching from this session is limited to worktrees managed by \
             Ryuzi (created under .ryuzi/worktrees/ of this repository).",
            trees.display()
        )
    } else {
        let lock = found.held.as_deref()?;
        format!(
            "belongs to another running Ryuzi session (locked: {}). Wait for that session to \
             finish or choose a different worktree.",
            quoted(lock)
        )
    };
    Some(format!("Cannot enter worktree: {} {why}", path.display()))
}

/// ExitWorktree with no worktree entered: the comparator's first sentence, then Ryuzi's words.
pub const NOTHING_TO_EXIT: &str = "No-op: there is no active EnterWorktree session to exit. \
                                   ExitWorktree only acts on a worktree that EnterWorktree made \
                                   or entered in this session; worktrees made by hand or in an \
                                   earlier session are never touched. Nothing on disk changed.";

/// What removal would discard (exit-remove-dirty, exit-remove-commit): the uncommitted files,
/// then the commits on the branch.
pub fn at_stake(changes: Changes, branch: Option<&str>) -> String {
    let mut parts = Vec::new();
    if changes.files > 0 {
        parts.push(format!(
            "{} uncommitted {}",
            changes.files,
            if changes.files == 1 { "file" } else { "files" }
        ));
    }
    if changes.commits > 0 {
        let on = branch.map_or_else(
            || " on the worktree's current branch".to_owned(),
            |b| format!(" on {}", quoted(b)),
        );
        parts.push(format!(
            "{}{on}",
            counted(changes.commits, "commit", "commits")
        ));
    }
    format!(
        "Worktree has {}. Removing will discard this work permanently.",
        parts.join(" and ")
    )
}

/// The refusal of a removal that would discard work, without `discard_changes`: the
/// comparator's sentences, then Ryuzi's words.
pub fn unconfirmed(changes: Changes, branch: Option<&str>) -> String {
    format!(
        "{} Ask the user first; then call again with discard_changes: true, or call with \
         action: \"keep\" to keep the worktree.",
        at_stake(changes, branch)
    )
}

/// An unreadable status or commit range cannot establish that removal is safe
/// (chunk-706v46py.js, Bn).
pub fn unverified(path: &Path) -> String {
    format!(
        "Could not verify worktree state at {}. Check the worktree before removing it, or use \
         action: \"keep\" to leave it on disk.",
        quoted(&path.display().to_string())
    )
}

/// The refusal of a removal of a worktree the Session did not make (switch-remove): the
/// comparator's words up to the path, then Ryuzi's.
pub fn not_owner(path: &Path, original: &Path) -> String {
    format!(
        "This session is not the owner of the worktree at {}: the session entered a worktree it \
         did not make, so ExitWorktree will not remove it. Call ExitWorktree with action: \
         \"keep\" to return to {}. If no other session uses the worktree, `git worktree remove` \
         removes it; git refuses while another session's lock is on it.",
        quoted(&path.display().to_string()),
        quoted(&original.display().to_string())
    )
}

/// ExitWorktree's result for `keep` (exit-keep).
pub fn kept(path: &Path, branch: Option<&str>, original: &Path) -> String {
    let on = branch.map_or_else(String::new, |b| format!(" on branch {}", quoted(b)));
    format!(
        "Exited worktree. Your work is preserved at {}{on}. Session is now back in {}.",
        quoted(&path.display().to_string()),
        quoted(&original.display().to_string())
    )
}

/// The worktree, its branch and the folder the Session is back in, which a result above names when
/// the Session entered a worktree or left one that is kept.
pub fn named(result: &str) -> Option<(&str, Option<&str>, Option<&str>)> {
    fn name(text: &str) -> Option<(&str, &str)> {
        text.strip_prefix('\u{201c}')?.split_once('\u{201d}')
    }
    let starts = [
        "Created worktree at ",
        "Entered worktree at ",
        "Exited worktree. Your work is preserved at ",
    ];
    let mut rests = starts.iter().filter_map(|start| result.strip_prefix(start));
    let (path, rest) = name(rests.next()?)?;
    let branch = rest.strip_prefix(" on branch ").and_then(name);
    let back = rest.split_once("Session is now back in ");
    let back = back.and_then(|(_, rest)| name(rest));
    Some((
        path,
        branch.map(|(name, _)| name),
        back.map(|(name, _)| name),
    ))
}

/// ExitWorktree's result for `remove` (exit-remove, exit-remove-discard): what was discarded,
/// the commits first (chunk-706v46py.js, by static reading).
pub fn removed(path: &Path, discarded: Changes, original: &Path) -> String {
    let mut parts = Vec::new();
    if discarded.commits > 0 {
        parts.push(counted(discarded.commits, "commit", "commits"));
    }
    if discarded.files > 0 {
        parts.push(format!(
            "{} uncommitted {}",
            discarded.files,
            if discarded.files == 1 {
                "file"
            } else {
                "files"
            }
        ));
    }
    let discarded = match parts.is_empty() {
        true => String::new(),
        false => format!(" Discarded {}.", parts.join(" and ")),
    };
    format!(
        "Exited and removed worktree at {}.{discarded} Session is now back in {}.",
        quoted(&path.display().to_string()),
        quoted(&original.display().to_string())
    )
}

/// ExitWorktree's result for `remove` when the worktree could not be removed and stays: the
/// Session is back in `original` all the same (chunk-706v46py.js, "could not remove it", by static
/// reading). The comparator adds the reason it recorded, a line about another session running in
/// the worktree, and other words for an original directory that now leads elsewhere; Ryuzi has
/// none of these facts there, and git's own reason is not in it, as it is not in the comparator's.
pub fn not_removed(path: &Path, original: &Path) -> String {
    format!(
        "Exited worktree but could not remove it. It is kept at {}. Session is now back in {}.",
        quoted(&path.display().to_string()),
        quoted(&original.display().to_string())
    )
}

/// Ryuzi's guidance for working in a worktree, as lines of an environment message: run commands
/// there, and keep away from the stash stack all checkouts share (ADR 0025).
pub const IN_WORKTREE_LINES: &str = " - This folder is a git worktree, a separate checkout of the \
     same repository. Run every command here; do not `cd` back to the main checkout.\n - The main \
     checkout and every worktree share one git stash stack, and other sessions may change it at \
     any time. Never run a bare `git stash` or `git stash pop`: another session's entry could \
     come back instead of yours. Set work aside in a temporary commit instead. If a stash cannot \
     be avoided, use `git stash push -u -m \"<unique-tag>\"`, note its SHA at once from `git \
     stash list --format='%H %gs'`, bring it back with `git stash apply <sha>` rather than pop, \
     and drop the entry afterwards, after finding its current `stash@{n}` by the tag.";

/// The environment update the next request carries after the session moved from `from` into
/// the worktree at `to`: the comparator's line, and, coming from outside every worktree, Ryuzi's
/// guidance for working in one (enter-named; already-and-switch for a move between worktrees).
pub fn moved_in(to: &Path, from: &Path, first: bool) -> String {
    let mut text = format!(
        "# Environment update\n - Primary working directory: {} (was {})",
        to.display(),
        from.display()
    );
    if first {
        text.push('\n');
        text.push_str(IN_WORKTREE_LINES);
    }
    text
}

/// What follows the directive of a fork in a worktree of its own at `folder`, whose conversation
/// works in `from`: Ryuzi's words for the facts of the comparator's note (ADR 0025;
/// fixtures/background/agent-shell-offer-120x40.json, fork-worktree).
pub fn fork_note(folder: &Path, from: &Path) -> String {
    let (folder, from) = (folder.display(), from.display());
    format!(
        "The conversation above works in {from}. You work in a git worktree of your own, {folder}: \
         a separate checkout of the same repository. A path of the conversation names a file in \
         {from}; use the file at the same place in your worktree instead. Read a file again \
         before you edit it, since the conversation may have changed its own copy. What you \
         change stays in your worktree and leaves {from} as it is."
    )
}

/// The environment update that moves a fork from `from` into its worktree at `folder`: the
/// comparator's lines with Ryuzi's guidance for working in one (fork-worktree there).
pub fn fork_moved_in(folder: &Path, from: &Path) -> String {
    format!(
        "{}\n - Additional working directories added:\n  - {}",
        moved_in(folder, from, true),
        folder.display()
    )
}

/// A sub-agent's EnterWorktree without `path`: the comparator's first sentence, then Ryuzi's
/// words (fixtures/background/subagent-worktree-print.json, child-enter and plain-child-enter).
/// The comparator goes on to point at a `path` switch or an Agent `cwd`, which its own sub-agents
/// cannot use (child-switch, plain-child-switch; cwd-iso): Ryuzi's words do not.
pub const CHILD_CREATE: &str = "EnterWorktree cannot create a worktree from a subagent with a cwd \
     override (isolation: \"worktree\" or explicit cwd) \u{2014} it would mutate the parent \
     session's process-wide working directory. A sub-agent keeps the working directory its Agent \
     call gave it: do the task there, and say in your answer what should happen elsewhere.";

/// A sub-agent's ExitWorktree: the comparator's first sentence, then Ryuzi's words
/// (child-enter, plain-child-switch).
pub const CHILD_EXIT: &str = "ExitWorktree cannot be called from a subagent with a cwd override \
     (isolation: \"worktree\" or explicit cwd) \u{2014} it would mutate the parent session's \
     process-wide working directory. A sub-agent stays in the working directory its Agent call \
     gave it; to move within that folder, use `cd` in Bash.";

/// A sub-agent's EnterWorktree `path` while its working directory `cwd` is the repository's main
/// checkout: the comparator's sentence (plain-child-switch).
pub fn child_at_root(cwd: &Path) -> String {
    format!(
        "Cannot enter worktree: the current working directory {} is the repository root, not an \
         isolated worktree \u{2014} switching is only available to sessions whose working \
         directory is inside a worktree of this repository.",
        cwd.display()
    )
}

/// A sub-agent's EnterWorktree `path` to the worktree `path` while it works in the worktree
/// `cwd`, its own or its session's: the comparator's first sentence, then Ryuzi's words with
/// both folders (child-switch, plain-child-in-wt).
pub fn child_elsewhere(path: &Path, cwd: &Path) -> String {
    format!(
        "Entering {} would not give this agent write access there, so the switch was not made. \
         This sub-agent writes only in the worktree {}, where it works; {} is another worktree. \
         Make the change in the copy under {} instead.",
        quoted(&path.display().to_string()),
        cwd.display(),
        path.display(),
        cwd.display()
    )
}

/// The environment update after ExitWorktree brought the session back to `to` from the worktree
/// at `from` (exit-keep).
pub fn moved_out(to: &Path, from: &Path) -> String {
    format!("{}{MOVED_OUT}", moved_in(to, from, false))
}

const MOVED_OUT: &str = "\n - The working directory is not a git worktree now.";

/// The environment update of a sub-agent that a message resumes at `to`, once its own worktree at
/// `from` was removed (fixtures/background/agent-shell-offer-120x40.json, resume-fork-clean).
/// When `to` is `linked`, a worktree too, it starts as that of a move between worktrees does
/// ([`moved_in`]).
pub fn agent_moved_out(to: &Path, from: &Path, linked: bool) -> String {
    let moved = match linked {
        true => moved_in(to, from, false),
        false => moved_out(to, from),
    };
    format!(
        "{moved}\n - Additional working directories removed:\n  - {}",
        from.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_checked_segment_by_segment() {
        assert_eq!(refusal("c12wt"), None);
        assert_eq!(refusal("feat/c12"), None);
        assert_eq!(refusal("a.b_c-d"), None);
        assert_eq!(
            refusal("feat\\c12").as_deref(),
            Some(
                "Invalid worktree name \"feat\\c12\": each \"/\"-separated segment must be \
                 non-empty and contain only letters, digits, dots, underscores, and dashes"
            )
        );
        assert!(refusal("feat//c12").unwrap().contains("must be non-empty"));
        assert!(refusal("a/../b")
            .unwrap()
            .contains("\".\" or \"..\" path segments"));
        assert!(refusal("x/.GIT.")
            .unwrap()
            .contains("\".GIT.\" is a reserved git directory name"));
    }

    /// Only the whole name as Ryuzi gives it to an agent's worktree counts: a person may give a
    /// worktree a name that is like one.
    #[test]
    fn an_agents_name_is_told_from_every_other() {
        let id = agent_name("a00000000000000ff");
        for name in [&id[..], "wf_1a2b3c4d-5e6-0", "wf_1a2b3c4d-5e6-12"] {
            assert!(is_agents(name), "{name}");
        }
        for name in [
            "",
            "mywork",
            "agent-mywork",
            "agent-a00000000000000f",
            "agent-a00000000000000fff",
            "agent-a00000000000000FF",
            "agent-b00000000000000ff",
            "agent-aworker-00000000000000ff",
            "agent-a00000000000000ff+x",
            "xagent-a00000000000000ff",
            "wf_1-1",
            "wf_1a2b3c4d-5e6",
            "wf_1a2b3c4d-5e6-",
            "wf_1a2b3c4d-5e6-1x",
            "wf_1a2b3c4d-5e6-1-1",
            "wf_1A2B3C4D-5e6-1",
        ] {
            assert!(!is_agents(name), "{name}");
        }
    }

    #[test]
    fn a_name_has_at_most_64_characters() {
        assert_eq!(refusal(&"a".repeat(64)), None);
        assert_eq!(
            refusal(&"a".repeat(65)).as_deref(),
            Some("Invalid worktree name: must be 64 characters or fewer (got 65)")
        );
    }

    #[test]
    fn folder_branch_and_lock_follow_the_name() {
        assert_eq!(folder("feat/c12"), "feat+c12");
        assert_eq!(branch("feat/c12"), "worktree-feat+c12");
        assert_eq!(lock_reason("feat/c12", 7), "ryuzi session feat/c12 (pid 7)");
    }

    /// subagent-worktree-print.json, fg-noop and fg-lock: `agent-<agentId>` on
    /// `worktree-agent-<agentId>`, locked for the sub-agent's process.
    #[test]
    fn an_agent_worktree_is_named_after_its_sub_agent() {
        let name = agent_name("a0123456789abcdef");
        assert_eq!(name, "agent-a0123456789abcdef");
        assert_eq!(refusal(&name), None);
        assert_eq!(branch(&name), "worktree-agent-a0123456789abcdef");
        assert_eq!(
            agent_lock_reason(&name, 7),
            "ryuzi agent agent-a0123456789abcdef (pid 7)"
        );
    }

    /// The guidance a move into a worktree adds is the one a sub-agent's worktree environment
    /// carries.
    #[test]
    fn the_first_move_in_carries_the_worktree_lines() {
        let text = moved_in(Path::new("w"), Path::new("o"), true);
        assert_eq!(
            text,
            format!("# Environment update\n - Primary working directory: w (was o)\n{IN_WORKTREE_LINES}")
        );
        assert!(IN_WORKTREE_LINES.contains("separate checkout of the same repository. Run every"));
        assert!(IN_WORKTREE_LINES.contains("`git stash list --format='%H %gs'`"));
    }

    #[test]
    fn a_generated_name_is_three_words() {
        let name = generated_name([1, 17, u32::MAX]);
        assert_eq!(name, "bold-climbing-willow");
        assert_eq!(refusal(&name), None);
    }

    fn input(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    /// worktree-tools-print.json, name-space and name-and-path; any other wrong input is the
    /// tool's plain input error.
    #[test]
    fn enter_takes_a_name_or_a_path() {
        assert_eq!(enter_input(&input(json!({}))), Ok(Enter::New(None)));
        assert_eq!(
            enter_input(&input(json!({"path": "p"}))),
            Ok(Enter::Existing("p".into()))
        );
        assert_eq!(
            enter_input(&input(json!({"name": "c12 wt"}))),
            Err(Some(
                "InputValidationError: [\n  {\n    \"code\": \"custom\",\n    \"message\": \
                 \"Invalid worktree name \\\"c12 wt\\\": each \\\"/\\\"-separated segment must be \
                 non-empty and contain only letters, digits, dots, underscores, and dashes\",\n    \
                 \"path\": [\n      \"name\"\n    ]\n  }\n]"
                    .into()
            ))
        );
        assert_eq!(
            enter_input(&input(json!({"name": "c12wt", "path": "p"}))),
            Err(Some(
                "InputValidationError: [\n  {\n    \"code\": \"custom\",\n    \"path\": [],\n    \
                 \"message\": \"Provide at most one of `name` or `path`, not both.\"\n  }\n]"
                    .into()
            ))
        );
        for wrong in [
            json!({"name": 5}),
            json!({"path": null}),
            json!({"other": "x"}),
        ] {
            assert_eq!(enter_input(&input(wrong)), Err(None));
        }
    }

    #[test]
    fn exit_takes_keep_or_remove() {
        let exit = |value| exit_input(&input(value));
        assert_eq!(
            exit(json!({"action": "keep"})),
            Some(Exit {
                remove: false,
                discard: false
            })
        );
        assert_eq!(
            exit(json!({"action": "remove", "discard_changes": true})),
            Some(Exit {
                remove: true,
                discard: true
            })
        );
        for wrong in [
            json!({}),
            json!({"action": "drop"}),
            json!({"action": "remove", "discard_changes": "yes"}),
            json!({"action": "keep", "other": 1}),
        ] {
            assert_eq!(exit(wrong), None);
        }
    }

    /// What removal would lose names the files before the commits; what it discarded names the
    /// commits first (chunk-706v46py.js, by static reading; one of each recorded).
    #[test]
    fn removal_counts_files_and_commits() {
        let both = Changes {
            files: 2,
            commits: 1,
        };
        assert_eq!(
            at_stake(both, Some("worktree-c12wt")),
            "Worktree has 2 uncommitted files and 1 commit on \u{201c}worktree-c12wt\u{201d}. \
             Removing will discard this work permanently."
        );
        assert_eq!(
            removed(Path::new("w"), both, Path::new("o")),
            "Exited and removed worktree at \u{201c}w\u{201d}. Discarded 1 commit and 2 \
             uncommitted files. Session is now back in \u{201c}o\u{201d}."
        );
        assert_eq!(
            removed(Path::new("w"), Changes::default(), Path::new("o")),
            "Exited and removed worktree at \u{201c}w\u{201d}. Session is now back in \
             \u{201c}o\u{201d}."
        );
    }
}
