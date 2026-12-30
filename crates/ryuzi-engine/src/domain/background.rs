//! The decisions of a background Session's launch that need no I/O (ADR 0089): how a cold
//! background service starts, a Session's short id, the launch request a Client hands the service
//! and the durable job record the service keeps for it, what a crashed worker's Session is
//! restarted with, and what `agents --json` and `stop` make of the profile's jobs and
//! registrations.

mod carried;

use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::{json, Value};

pub use self::carried::{Carried, Notices, Rules};
use super::permission::Mode;

/// How the first `--bg` of a profile starts the background service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColdStart {
    /// A service that lives only while it serves background Sessions.
    Transient,
    /// Offer to install a persistent service first.
    Ask,
}

/// `RYUZI_DAEMON_COLD_START` when it is `transient` or `ask`, then the `daemonColdStart` setting,
/// then transient: the order of the reference's `Psi` (chunk-5kmbjrwz.js), in which any other
/// value of the variable is passed over and only a setting of `ask` asks.
pub fn cold_start(variable: Option<&str>, setting: Option<&str>) -> ColdStart {
    match (variable, setting) {
        (Some("transient"), _) => ColdStart::Transient,
        (Some("ask"), _) | (_, Some("ask")) => ColdStart::Ask,
        _ => ColdStart::Transient,
    }
}

/// The short id of the Session `session_id` names: its first 8 characters, which `--bg` prints
/// and the job's folder is named by (fixtures/background/bg-launch-piped.json, `shortId`).
pub fn short_id(session_id: &str) -> &str {
    session_id.get(..8).unwrap_or(session_id)
}

/// The detail of a job started without a prompt (chunk-fhsb242g.js).
pub const IDLE_DETAIL: &str = "(idle — send a prompt to start)";
/// What its job then waits for.
const FIRST_PROMPT: &str = "send a prompt to start";
/// The detail of a job whose Session is starting its first Turn.
const STARTING_DETAIL: &str = "starting…";

/// Where a launch request comes from (chunk-06334fgv.js, the dispatch's `source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `--bg` on the command line: the Client prints its block and exits before the Session's
    /// first request (fixtures/background/bg-launch-piped.json).
    Shell,
    /// A prompt the agent view dispatches: the view stays open, the Session runs at once and its
    /// job's detail is the prompt (fixtures/background/agent-view-dispatch-120x40.json).
    View,
    /// `/background` in a shell: the shell hands its conversation over as a copy, with its own
    /// launch options, and ends before the Session's first request
    /// (fixtures/background/slash-background-120x40.json).
    Slash,
    /// Left in a shell: it hands its conversation over as `/background` does, or starts a Session
    /// where it has none yet, and becomes the agent view
    /// (fixtures/background/agent-view-actions-120x40.json, `idle` and `empty`).
    Left,
}

impl Source {
    /// The request's name for the source, the reference's (`shell`, `fleet`).
    pub fn name(self) -> &'static str {
        match self {
            Source::Shell => "shell",
            Source::View => "fleet",
            Source::Slash => "slash",
            Source::Left => "left",
        }
    }

    /// Whether a shell hands its own Session over, with its launch options.
    pub fn hands_over(self) -> bool {
        matches!(self, Source::Slash | Source::Left)
    }
}

/// The conversation a `--bg --resume` Session takes: the one `from` names, continued under its
/// own id, or, as a `copy`, forked into the Session's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resumed {
    pub from: String,
    pub copy: bool,
}

/// A Client's request that the background service start a Session: its id, its Workspace, the
/// prompt of its first Turn, if any, the Session options it starts with, in order, where it
/// comes from and the conversation it takes, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub session_id: String,
    pub workspace: String,
    pub prompt: Option<String>,
    pub options: Vec<String>,
    /// When the Client made the request, in milliseconds since the epoch.
    pub created_at: u64,
    pub source: Source,
    pub resumed: Option<Resumed>,
    /// What a shell says of the conversation it hands over.
    pub handed: Option<Handed>,
    /// What goes along with it.
    pub carried: Option<Carried>,
}

/// What a shell says of the conversation it hands over: the prompt its job is named after and the
/// last reply, which is its job's detail while it waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handed {
    pub intent: String,
    pub reply: Option<String>,
}

/// The option of a handed-over Session whose Turn the shell left unanswered: its process asks
/// again (a `respawnFlags` entry of the reference's job).
pub const REPLY_ON_RESUME: &str = "--reply-on-resume";

/// The first option of a Session the agent view dispatched with options of its own: the rest are
/// the view's, which its process takes (agent-view-options-120x40.json, `forwardedFlags`).
pub const DISPATCHED: &str = "--dispatched";

/// The first option of a Session that `--bg` launched with options of its own, after the worktree
/// it asks for: the rest are the launch's, which its process takes
/// (bg-launch-options-piped.json, `sessionArgs`).
pub const LAUNCHED: &str = "--launched";

/// The option of a Session whose launch was in safe mode, by the option or by the variable: the
/// Session's process reads no variable of that launch, so its words alone keep it there, each
/// time it is started again (fixtures/settings/safe-mode-print.json, background).
pub const SAFE_MODE: &str = "--safe-mode";

/// Whether `word` marks the options after it as the agent view's or a `--bg` launch's.
pub fn is_mark(word: &str) -> bool {
    matches!(word, DISPATCHED | LAUNCHED)
}

impl Launch {
    pub fn short(&self) -> &str {
        short_id(&self.session_id)
    }

    /// The arguments the Session's process starts with: its id, its options and its prompt. A
    /// prompt that starts like an option, or that follows a `-w` without a name, follows `--`, so
    /// the Session's process takes it as the prompt and never as an option or a name.
    pub fn arguments(&self) -> Vec<String> {
        let mut arguments = vec!["--session-id".to_owned(), self.session_id.clone()];
        match &self.resumed {
            // A conversation that goes on under its own id (fixtures/background/bg-resume.json,
            // `expected.idle.sessionProcess` and `afterStop`).
            Some(Resumed { from, copy: false }) => {
                let mut arguments = vec!["--resume".to_owned(), from.clone()];
                if let Some(prompt) = &self.prompt {
                    arguments.extend(["--".to_owned(), prompt.clone()]);
                }
                return arguments;
            }
            // A copy (`expected.running.sessionProcess`).
            Some(Resumed { from, copy: true }) => {
                arguments.extend(["--fork-session", "--resume", from].map(str::to_owned));
            }
            None => {}
        }
        arguments.extend(self.options.iter().cloned());
        if let Some(prompt) = &self.prompt {
            let unnamed = (self.options.last()).is_some_and(|option| is_worktree_option(option));
            // A launch's options can take any words, so the prompt after them is always marked
            // off.
            if prompt.starts_with('-') || unnamed || self.has_launch_options() {
                arguments.push("--".to_owned());
            }
            arguments.push(prompt.clone());
        }
        arguments
    }

    /// Its options from their mark on, the agent view's or a `--bg` launch's. A worktree stands
    /// before the mark, for the Session makes it once.
    fn marked_options(&self) -> Option<&[String]> {
        let worktree = match &self.options[..] {
            [option, name, ..] if is_worktree_option(option) => 1 + usize::from(!is_mark(name)),
            _ => 0,
        };
        (self.options.get(worktree..))
            .filter(|words| words.first().is_some_and(|word| is_mark(word)))
    }

    /// Whether its options carry the mark of its own Client: the agent view's or `--bg`'s.
    pub fn marked(&self) -> bool {
        let mark = match self.source {
            Source::View => DISPATCHED,
            Source::Shell => LAUNCHED,
            Source::Slash | Source::Left => return false,
        };
        (self.marked_options()).is_some_and(|words| words[0] == mark)
    }

    /// Whether its options are those of a shell's, the agent view's or a `--bg` launch, which its
    /// job keeps.
    fn has_launch_options(&self) -> bool {
        self.source.hands_over() || self.marked_options().is_some()
    }

    /// Starts the Session anew under its id in its job `job`, for it has no conversation to go on
    /// with: with the marked options or the permission mode that the job keeps, and without
    /// a prompt of its own, with the one the job was started with and never sent
    /// (chunk-jf5bp8cv.js `Aqi`, `intent`). A shell's other launch options go with its
    /// conversation, or with a Session it left before any prompt, all but safe mode.
    pub fn start_anew(&mut self, job: &Value) {
        self.resumed = None;
        let kept = kept_options(job);
        let mode = matches!(kept.as_slice(), [option, _] if option == "--permission-mode");
        let unsaid = job["interactiveLineage"] == true && job["intent"] == "";
        let marked = job["respawnFlags"][0].as_str().is_some_and(is_mark);
        if marked || mode || unsaid {
            self.options = kept;
        } else if kept.iter().any(|option| option == SAFE_MODE) {
            self.options = [LAUNCHED, SAFE_MODE].map(str::to_owned).to_vec();
        }
        if self.prompt.is_none() {
            self.prompt = (job["intent"].as_str())
                .filter(|intent| !intent.is_empty())
                .map(str::to_owned);
        }
    }

    /// The request as the control pipe carries it.
    pub fn to_json(&self) -> Value {
        json!({
            "proto": 1,
            "short": self.short(),
            "sessionId": self.session_id,
            "cwd": self.workspace,
            "prompt": self.prompt,
            "options": self.options,
            "createdAt": self.created_at,
            "source": self.source.name(),
            "resume": self.resumed.as_ref().map(|resumed| json!({
                "from": resumed.from,
                "fork": resumed.copy,
            })),
            "handed": self.handed.as_ref().map(|handed| json!({
                "intent": handed.intent,
                "reply": handed.reply,
            })),
            "carried": self.carried.as_ref().map(Carried::to_json),
        })
    }

    /// The last `--permission-mode <mode>` among its options, if any.
    fn permission_mode_option(&self) -> Vec<String> {
        permission_mode_option(&self.options)
    }

    /// Starts it in the permission mode its job `job` keeps, which the person may have changed in
    /// the Session, in place of its own.
    pub fn take_kept_mode(&mut self, job: &Value) {
        let kept = permission_mode_option(&kept_options(job));
        let own = (self.options.iter()).rposition(|word| word == "--permission-mode");
        match (own, kept.last()) {
            (Some(at), Some(mode)) if at + 1 < self.options.len() => {
                self.options[at + 1].clone_from(mode);
            }
            _ => self.options.extend(kept),
        }
    }

    /// The arguments a crashed Session's process starts again with (chunk-dmyq58fg.js `gt`): with
    /// a journal, its conversation is resumed under the launch's permission mode and nothing is
    /// submitted again; without one, it starts as it was launched. `in_worktree` says that its
    /// worktree is made already, so it is not asked for again. Marked options stay.
    pub fn restart_arguments(&self, journaled: bool, in_worktree: bool) -> Vec<String> {
        let mode = self.permission_mode_option();
        if journaled {
            let mut arguments = vec!["--resume".to_owned(), self.session_id.clone()];
            arguments.extend(mode);
            return arguments;
        }
        if !in_worktree {
            return self.arguments();
        }
        let options = self.marked_options().map_or(mode, <[String]>::to_vec);
        let launched = Launch {
            options,
            ..self.clone()
        };
        launched.arguments()
    }

    /// Whether the service holds the acknowledged Session until the Client has exited: a `--bg`
    /// Client and a shell that hands its Session over exit before the first request; the agent
    /// view stays open.
    pub fn waits_for_client(&self) -> bool {
        matches!(self.source, Source::Shell | Source::Slash)
    }

    /// The request `value` carries, or why the service refuses it.
    pub fn from_json(value: &Value) -> Result<Launch, String> {
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        let session_id = text("sessionId").filter(|id| is_session_id(id));
        let Some(session_id) = session_id else {
            return Err("the request names no valid session id".into());
        };
        if value["proto"] != 1 || text("short").as_deref() != Some(short_id(&session_id)) {
            return Err("the request's protocol or short id does not match".into());
        }
        let workspace = text("cwd")
            .filter(|cwd| !cwd.is_empty())
            .ok_or("the request names no working directory")?;
        let prompt = match &value["prompt"] {
            Value::Null => None,
            Value::String(prompt) => Some(prompt.clone()),
            _ => return Err("the request's prompt is not text".into()),
        };
        let options = match value["options"].as_array() {
            Some(options) => options
                .iter()
                .map(|option| option.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or("the request's options are not text")?,
            None => return Err("the request has no options list".into()),
        };
        let source = match value["source"].as_str() {
            Some("fleet") => Source::View,
            Some("slash") => Source::Slash,
            Some("left") => Source::Left,
            _ => Source::Shell,
        };
        let resumed = match &value["resume"] {
            Value::Null => None,
            resume => {
                let from = (resume["from"].as_str())
                    .filter(|from| !from.is_empty() && !from.starts_with('-'));
                match (from, resume["fork"].as_bool()) {
                    (Some(from), Some(copy))
                        if (options.is_empty() || source.hands_over())
                            && (copy || from == session_id) =>
                    {
                        Some(Resumed {
                            from: from.to_owned(),
                            copy,
                        })
                    }
                    _ => return Err("the request names no conversation it can resume".into()),
                }
            }
        };
        let handed = value["handed"]["intent"].as_str().map(|intent| Handed {
            intent: intent.to_owned(),
            reply: value["handed"]["reply"].as_str().map(str::to_owned),
        });
        let carried = match &value["carried"] {
            Value::Null => None,
            carried => match Carried::from_json(carried).filter(|_| source.hands_over()) {
                Some(carried) => Some(carried),
                None => return Err("the request's state of a shell can't be read".into()),
            },
        };
        Ok(Launch {
            session_id,
            workspace,
            prompt,
            options,
            created_at: value["createdAt"].as_u64().unwrap_or_default(),
            source,
            resumed,
            handed,
            carried,
        })
    }

    /// The durable record of the job the service accepted at `now`: its id, its Session, its
    /// Workspace, its times and its state. A job without a prompt waits idle for one; one the agent
    /// view dispatched shows its prompt as its detail.
    pub fn job(&self, now: u64) -> Value {
        // The request to answer again is the last option: a value before it may read like it.
        let kept = match &self.options[..] {
            [kept @ .., last] if last == REPLY_ON_RESUME => kept,
            options => options,
        };
        let asks = kept.len() < self.options.len();
        let idle = self.prompt.is_none() && !asks;
        let handed = self.handed.as_ref();
        let detail = match (&self.prompt, self.source) {
            (Some(prompt), Source::View) => prompt.clone(),
            (None, _) if idle => match handed.and_then(|handed| handed.reply.as_deref()) {
                Some(reply) => shown(reply),
                None => IDLE_DETAIL.to_owned(),
            },
            _ => STARTING_DETAIL.to_owned(),
        };
        // The prompts that waited as a shell was left go along, but do not name its job.
        let intent = handed
            .map(|handed| handed.intent.as_str())
            .or(self.prompt.as_deref());
        let mut job = json!({
            "short": self.short(),
            "sessionId": self.session_id,
            "resumeSessionId": self.session_id,
            "daemonShort": self.short(),
            "cwd": self.workspace,
            "template": "bg",
            "backend": "daemon",
            "intent": intent.unwrap_or_default(),
            "name": null,
            "state": "working",
            "detail": detail,
            "tempo": if idle { "blocked" } else { "active" },
            "createdAt": self.created_at,
            "updatedAt": now,
        });
        // A handed-over Session and one with marked options keep them for when they are woken;
        // a launch without keeps its permission mode (respawn-piped.json `expected.fresh`).
        let mode = self.permission_mode_option();
        if let Some(options) = self.marked_options() {
            job["respawnFlags"] = options.into();
        } else if self.has_launch_options() {
            job["respawnFlags"] = kept.into();
        } else if !mode.is_empty() {
            job["respawnFlags"] = mode.into();
        }
        if self.source.hands_over() {
            job["interactiveLineage"] = true.into();
            if idle {
                job["needs"] = FIRST_PROMPT.into();
            }
        }
        job
    }
}

/// The last `--permission-mode <mode>` among `options`, if any.
fn permission_mode_option(options: &[String]) -> Vec<String> {
    (options.iter())
        .rposition(|word| word == "--permission-mode")
        .and_then(|at| options.get(at..at + 2))
        .map(<[String]>::to_vec)
        .unwrap_or_default()
}

/// The permission mode among the options `job` keeps, if any.
pub fn kept_mode(job: &Value) -> Option<String> {
    permission_mode_option(&kept_options(job)).pop()
}

/// Keeps `mode`, the one the person changed the Session of `job` to, as the last of the options
/// it starts with again, in place of an earlier one, the agent view's inherited one included
/// (background-wake-120x40.json `expected.mode`). A word that only reads like the option, as the
/// value of another one, is followed by no mode and stays.
pub fn keep_mode(job: &mut Value, mode: Mode) {
    let mut options = kept_options(job);
    while let Some(at) = options.windows(2).position(|pair| {
        matches!(
            &pair[0][..],
            "--permission-mode" | "--inherit-permission-mode"
        ) && Mode::parse(&pair[1]).is_some()
    }) {
        options.drain(at..at + 2);
    }
    options.extend(["--permission-mode", mode.name()].map(str::to_owned));
    job["respawnFlags"] = options.into();
}

/// The Session options a background launch hands to its Session's process
/// (fixtures/background/bg-worktree-permission.json, `expected.launch.sessionProcess`): `-w`,
/// `--worktree [name]`, a worktree named or not, and `--permission-mode <mode>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionOptions {
    pub worktree: Option<Option<String>>,
    pub mode: Option<Mode>,
}

/// Whether `word` asks for a worktree.
fn is_worktree_option(word: &str) -> bool {
    matches!(word, "-w" | "--worktree")
}

/// The Session options at the start of `words`, and how many words they take: `-w` or
/// `--worktree` takes the next word as its name unless it starts with `-`, and
/// `--permission-mode` takes a mode Ryuzi offers (ADR 0025: no auto mode). The first other word
/// ends them. A later option of the same kind replaces an earlier one.
pub fn leading_options(words: &[&str]) -> Result<(SessionOptions, usize), String> {
    let mut options = SessionOptions::default();
    let mut at = 0;
    while let Some(word) = words.get(at) {
        match *word {
            option if is_worktree_option(option) => {
                let name =
                    (words.get(at + 1)).filter(|name| !name.is_empty() && !name.starts_with('-'));
                options.worktree = Some(name.map(|name| (*name).to_owned()));
                at += 1 + usize::from(name.is_some());
            }
            "--permission-mode" => {
                let mode = (words.get(at + 1)).and_then(|mode| Mode::parse(mode));
                options.mode = Some(mode.ok_or("the permission mode is not one Ryuzi offers")?);
                at += 2;
            }
            _ => break,
        }
    }
    Ok((options, at))
}

/// The Session options `options` gives, when it holds nothing else.
pub fn session_options(options: &[String]) -> Result<SessionOptions, String> {
    let words: Vec<&str> = options.iter().map(String::as_str).collect();
    match leading_options(&words)? {
        (options, taken) if taken == words.len() => Ok(options),
        _ => Err("the request's options hold one a background Session does not take".into()),
    }
}

/// Whether `directory` is `filter` or lies below it, as `agents --cwd` keeps a Session
/// (chunk-2jcy6e18.js `u`): the relative path from `filter` to `directory` is neither absolute,
/// as it is on another drive, nor led by a `..` component. Both are Windows paths, compared
/// without regard to case or separator.
pub fn within(filter: &str, directory: &str) -> bool {
    let (filter_root, filter) = resolved(filter);
    let (root, directory) = resolved(directory);
    root == filter_root && directory.starts_with(&filter)
}

/// A Windows path's root and its components, as `path.win32.resolve` leaves them: either
/// separator, `.` dropped, `..` taking back the component before it, and the case folded, as
/// `path.win32.relative` compares them.
fn resolved(path: &str) -> (String, Vec<String>) {
    let path = path.replace('/', r"\").to_lowercase();
    let (root, rest) = match path.strip_prefix(r"\\") {
        // A share: `\\server\share` is the root.
        Some(share) => {
            let mut parts = share.splitn(3, '\\');
            let server = parts.next().unwrap_or_default();
            let name = parts.next().unwrap_or_default();
            (
                format!(r"\\{server}\{name}"),
                parts.next().unwrap_or_default().to_owned(),
            )
        }
        None => match path.split_once(':') {
            Some((drive, rest)) if drive.len() == 1 => (format!("{drive}:"), rest.to_owned()),
            _ => (String::new(), path),
        },
    };
    let mut components: Vec<String> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                components.pop();
            }
            part => components.push(part.to_owned()),
        }
    }
    (root, components)
}

/// Why `--bg --resume` starts a copy of a conversation instead of going on with it
/// (chunk-06334fgv.js `Cn` and `St`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyReason {
    /// The value is no whole Session id in lowercase.
    Unresolved,
    /// The conversation runs in the background.
    Running,
    /// Another process holds the conversation.
    OpenElsewhere,
    /// The job of its short id belongs to another Session.
    HandleTaken,
    /// The job of its short id has a record that cannot be read.
    Unreadable,
}

/// What `--bg --resume <value>` does with the conversation the value names.
#[derive(Debug, Clone, PartialEq)]
pub enum Resumption {
    /// It goes on under its own id, in the job it had, if it had one.
    Continue(Option<Value>),
    Copy(CopyReason),
}

/// What a profile holds of the conversation a Session id names.
#[derive(Debug, Default)]
pub struct Holding {
    /// The registrations of the profile's live processes.
    pub registrations: Vec<Value>,
    /// The record of the job its short id names, `Some(None)` when that cannot be read.
    pub job: Option<Option<Value>>,
    /// Whether a worker runs for that job.
    pub worker: bool,
    /// Whether a live process holds its journal for writing.
    pub writer: bool,
}

/// What `--bg --resume value` does, given what the profile holds of `value`, in the order of the
/// reference's checks (chunk-06334fgv.js `Cn`): the value, the processes registered for the
/// conversation, its short id's job, that job's worker and the journal's writer.
pub fn resumption(value: &str, holding: Holding) -> Resumption {
    use CopyReason::{HandleTaken, OpenElsewhere, Running, Unreadable, Unresolved};

    if !is_session_id(value) {
        return Resumption::Copy(Unresolved);
    }
    let mut holders = (holding.registrations.iter())
        .filter(|registration| registration["sessionId"] == value)
        // A shell that left its conversation to a job does not hold it (chunk-brsxhrk4.js `m$t`).
        .filter(|registration| {
            registration["kind"] != "interactive" || registration.get("parkedJobId").is_none()
        })
        .filter_map(|registration| registration["kind"].as_str())
        .peekable();
    if holders.peek().is_some() {
        let background = holders.any(|kind| matches!(kind, "bg" | "daemon-worker"));
        return Resumption::Copy(if background { Running } else { OpenElsewhere });
    }
    let job = match holding.job {
        Some(None) => return Resumption::Copy(Unreadable),
        Some(Some(job)) if job["sessionId"] != value => return Resumption::Copy(HandleTaken),
        job => job.flatten(),
    };
    if holding.worker {
        Resumption::Copy(Running)
    } else if holding.writer {
        Resumption::Copy(OpenElsewhere)
    } else {
        Resumption::Continue(job)
    }
}

/// Only 8 lowercase hexadecimal digits name a job (chunk-06334fgv.js `Fe`).
pub fn is_short(short: &str) -> bool {
    short.len() == 8
        && short
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// The short ids among `shorts` that start with `prefix`: the jobs `stop <id>` may mean.
pub fn matching<'a>(shorts: impl IntoIterator<Item = &'a str>, prefix: &str) -> Vec<String> {
    (shorts.into_iter())
        .filter(|short| is_short(short))
        .filter(|short| short.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

/// What `attach <id|name>` found for the text it was given (chunk-06334fgv.js `Fe`).
#[derive(Debug, PartialEq, Eq)]
pub enum Lookup {
    /// The job of this short id. A name match carries the lines that name it on stderr.
    Found {
        short: String,
        named: Option<String>,
    },
    /// Nothing or more than one job: the message for stderr, with its line ends.
    Refused(String),
}

/// How many ids a list of task-text matches shows (chunk-06334fgv.js `Bn`).
const LISTED: usize = 20;
/// How many finished matches the line of a name match shows (chunk-06334fgv.js `Mn`).
const ALSO_LISTED: usize = 3;
/// The widest a name or task text is shown (chunk-06334fgv.js `Gn`).
const SHOWN_WIDTH: usize = 32;

/// `text` as a lookup lists it (chunk-06334fgv.js `Ee`): without terminal escapes, its runs of
/// whitespace one space, and cut to 32 characters with an ellipsis.
fn listed_text(text: &str) -> String {
    if text.len() > 65_536 {
        return "…".into();
    }
    let text = shown(text);
    if text.len() > 4_096 {
        return "…".into();
    }
    match text.chars().count() > SHOWN_WIDTH {
        true => text.chars().take(SHOWN_WIDTH - 1).chain(['…']).collect(),
        false => text,
    }
}

/// How well the job `job` matches the lowercase `text` (chunk-06334fgv.js `WLo`): 3 for its
/// whole name, 2 for a part of its name, 1 for a part of its task text, 0 for none.
fn rank(job: &Value, text: &str) -> u8 {
    if text.is_empty() {
        return 0;
    }
    let name = job["name"].as_str().unwrap_or_default().to_lowercase();
    if name == text {
        return 3;
    }
    if name.contains(text) {
        return 2;
    }
    let intent = |key: &str| (job[key].as_str()).is_some_and(|t| t.to_lowercase().contains(text));
    u8::from(intent("displayIntent") || intent("intent"))
}

/// What a lookup shows of a job: its name, else its task text.
fn label(job: &Value) -> String {
    let label = ["name", "displayIntent", "intent"]
        .iter()
        .filter_map(|key| job[*key].as_str())
        .find(|text| !text.is_empty())
        .unwrap_or_default();
    listed_text(label)
}

/// `n` with `word`, in the plural unless it is one.
fn counted(n: usize, word: &str) -> String {
    match n {
        1 => word.to_owned(),
        _ => format!("{word}s"),
    }
}

/// The job that `text` names among `jobs` (their short ids and records), as `attach` and `logs`
/// look it up (chunk-06334fgv.js `Fe`): the one job whose id starts with `text`, else, when
/// `names` allows it and `text` cannot be the start of an id, the one job whose name holds it.
/// `extra` says words followed `text`; a name must then be the only argument. `program` is the
/// command's name in the messages.
pub fn lookup(
    jobs: &[(String, Value)],
    text: &str,
    names: bool,
    extra: bool,
    program: &str,
) -> Lookup {
    let jobs: Vec<&(String, Value)> = jobs.iter().filter(|(short, _)| is_short(short)).collect();
    let ids = matching(jobs.iter().map(|(short, _)| short.as_str()), text);
    if let [short] = ids.as_slice() {
        return Lookup::Found {
            short: short.clone(),
            named: None,
        };
    }
    let folded = text.trim().to_lowercase();
    let id_like = !folded.is_empty()
        && folded.len() <= 8
        && folded
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
    let by_name = names && !id_like;
    if by_name && !extra {
        let found: Vec<(&str, &Value, u8)> = (jobs.iter())
            .map(|(short, job)| (short.as_str(), job, rank(job, &folded)))
            .filter(|(_, _, rank)| *rank != 0)
            .collect();
        let named = found.iter().any(|(_, _, rank)| *rank >= 2);
        let kept: Vec<_> = (found.iter())
            .filter(|(_, job, rank)| *rank != 1 || !settled(job))
            .collect();
        if let ([(short, job, _)], true) = (kept.as_slice(), named) {
            let mut others: Vec<_> = (found.iter())
                .filter(|(other, _, _)| other != short)
                .collect();
            others.sort_by(|(a, x, _), (b, y, _)| {
                let at = |job: &Value| job["lastTerminalAt"].as_u64().unwrap_or(0);
                at(y).cmp(&at(x)).then(a.cmp(b))
            });
            let mut lines = format!("Session {short} · {}\n", label_of_name(job));
            if !others.is_empty() {
                lines += &format!(
                    "The task text of {} finished {} has '{}' too:\n",
                    others.len(),
                    counted(others.len(), "session"),
                    listed_text(text)
                );
                for (other, job, _) in others.iter().take(ALSO_LISTED) {
                    lines += &format!("  {other}  {}\n", label(job));
                }
                if others.len() > ALSO_LISTED {
                    lines += &format!("  … and {} more\n", others.len() - ALSO_LISTED);
                }
            }
            return Lookup::Found {
                short: (*short).to_owned(),
                named: Some(lines),
            };
        }
        if !found.is_empty() {
            let mut sorted = found.clone();
            sorted.sort_by(|(a, _, x), (b, _, y)| (*x == 1).cmp(&(*y == 1)).then(a.cmp(b)));
            let shown = listed_text(text);
            let mut message = match named {
                true => format!("{} sessions match '{shown}':\n", found.len()),
                false => format!(
                    "No session name matches '{shown}'.\nThe task text of {} {} has it:\n",
                    found.len(),
                    counted(found.len(), "session")
                ),
            };
            for (short, job, rank) in sorted.iter().take(LISTED) {
                let note = if named && *rank == 1 {
                    "  (task text)"
                } else {
                    ""
                };
                message += &format!("  {short}  {}{note}\n", label(job));
            }
            if sorted.len() > LISTED {
                message += &format!("  … and {} more\n", sorted.len() - LISTED);
            }
            message += match (named, found.iter().any(|(_, _, rank)| *rank == 2)) {
                (false, _) => "Use the id, or a session name.\n",
                (true, true) => "Use more of the name, or the id.\n",
                (true, false) => "Use the id.\n",
            };
            return Lookup::Refused(message);
        }
    }
    let hint = match (names, is_short(&folded), extra, by_name) {
        (false, _, _, _) | (_, true, _, _) => "",
        (_, _, true, _) => "A name must be the only argument. Put a name with spaces in quotes.\n",
        (_, _, _, true) => "",
        _ => "Text that can be the start of an id is not read as a name. Use more of the name.\n",
    };
    Lookup::Refused(match ids.is_empty() {
        true => format!(
            "No session matching '{text}'. Run '{program} agents' to list running sessions.\n{hint}"
        ),
        false => format!(
            "'{text}' matches more than one session: {}\n",
            ids.join(", ")
        ),
    })
}

/// The name of a job found by its name, as the lookup's line shows it.
fn label_of_name(job: &Value) -> String {
    listed_text(job["name"].as_str().unwrap_or_default())
}

/// The conversation the Session of `job` was last in, which a wake and a restart open: its own, or
/// the one /clear or /resume took it to (background-wake-120x40.json `expected.conversation`).
pub fn conversation(job: &Value) -> Option<&str> {
    match job.get("resumeSessionId") {
        Some(id) => id.as_str(),
        None => job["sessionId"].as_str(),
    }
}

/// Puts on `job` that its Session went on to `conversation`, with the `seal` that shows the
/// Session's own process says so. The job keeps its Session's id.
pub fn went_on_to(job: &mut Value, conversation: &str, seal: String) {
    job["resumeSessionId"] = conversation.into();
    job["resumeSeal"] = seal.into();
}

/// Whether the job `job` has ended and nothing runs for it (chunk-fhsb242g.js `Fu`).
pub fn settled(job: &Value) -> bool {
    matches!(job["state"].as_str(), Some("done" | "failed" | "stopped")) && job["tempo"] != "active"
}

/// `arguments` that start with `--resume <id>`, with the options the job `job` keeps between the
/// id and the prompt: a Session that goes on or is woken takes them again. Other arguments are
/// left as they are.
pub fn with_kept_options(mut arguments: Vec<String>, job: &Value) -> Vec<String> {
    if arguments.first().map(String::as_str) != Some("--resume") || arguments.len() < 2 {
        return arguments;
    }
    arguments.splice(2..2, kept_options(job));
    arguments
}

/// The launch options the job `job` keeps.
fn kept_options(job: &Value) -> Vec<String> {
    let kept = job["respawnFlags"].as_array().into_iter().flatten();
    kept.filter_map(|option| option.as_str().map(str::to_owned))
        .collect()
}

/// The job `job` once it is stopped at `now` (chunk-06334fgv.js, the stop handler's write, and
/// chunk-fhsb242g.js `Usn`): stopped and idle, with nothing it waited for, its first terminal
/// time kept and its last one `now`.
pub fn stopped(job: &Value, now: u64) -> Value {
    ended(job, "stopped", "stopped", now)
}

/// The job `job` once its Session is given up at `now` for `why` (chunk-ff125bag.js `ct`): failed
/// and idle, with the times of [`stopped`]. One that had ended without failing stays as it is,
/// unless its Workspace is no longer trusted.
pub fn failed(job: &Value, why: &str, now: u64) -> Value {
    if settled(job) && job["state"] != "failed" && why != UNTRUSTED {
        return job.clone();
    }
    ended(job, "failed", why, now)
}

/// Why a Session of an untrusted Workspace is not started. A Session given up for it is woken
/// once the Workspace is trusted (chunk-06334fgv.js, the failed job whose reason is `hIs`).
pub const UNTRUSTED: &str = "the Workspace is not trusted";

/// The longest reason `attach` tells (chunk-06334fgv.js `Dt`).
const REASON: usize = 200;

/// Why the Session of `job` was given up, as `attach` tells it, when it was.
pub fn failure(job: &Value) -> Option<String> {
    let why = (job["state"] == "failed").then(|| shown(job["detail"].as_str().unwrap_or("")))?;
    Some(match why.chars().count() > REASON {
        true => why.chars().take(REASON - 1).chain(['…']).collect(),
        false => why,
    })
}

fn ended(job: &Value, state: &str, detail: &str, now: u64) -> Value {
    let mut job = job.clone();
    if let Some(record) = job.as_object_mut() {
        for key in ["needs", "block", "inFlight"] {
            record.remove(key);
        }
        record.insert("state".into(), state.into());
        record.insert("detail".into(), detail.into());
        record.insert("tempo".into(), "idle".into());
        record.insert("updatedAt".into(), now.into());
        if record.get("firstTerminalAt").is_none_or(Value::is_null) {
            record.insert("firstTerminalAt".into(), now.into());
        }
        record.insert("lastTerminalAt".into(), now.into());
    }
    job
}

/// Whether the Session of `job` waits for its first prompt with no name, prompt or worktree of its
/// own. One a shell left so ends with the agent view it was left for
/// (agent-view-actions-120x40.json, `shell-ends`; chunk-d49htyb6.js, the fate `ends`).
pub fn unstarted(job: &Value) -> bool {
    let given = |key: &str| job[key].as_str().is_some_and(|text| !text.is_empty());
    let told = ["name", "displayIntent", "intent", "worktreePath"];
    !told.into_iter().any(given) && awaits_prompt(job)
}

/// Whether the Session of `job` waits for a prompt since it was launched or handed over.
pub fn awaits_prompt(job: &Value) -> bool {
    job["state"] == "working" && job["tempo"] == "blocked" && job["needs"] == FIRST_PROMPT
}

/// The job `job` once a Client woke its stopped Session at `now`: working again and idle at its
/// prompt, which waits for one, with its terminal times kept.
pub fn woken(job: &Value, now: u64) -> Value {
    let mut job = job.clone();
    job["state"] = "working".into();
    job["detail"] = IDLE_DETAIL.into();
    job["tempo"] = "idle".into();
    job["updatedAt"] = now.into();
    job
}

/// The job `job` once its Session's own conversation goes on at `now` (`--bg --resume`): woken,
/// and with a `prompt` busy with it, the prompt its detail and nothing left that it waited for
/// (chunk-yw9syv6a.js `YEn`).
pub fn continued(job: &Value, prompt: Option<&str>, now: u64) -> Value {
    let mut job = woken(job, now);
    if conversation(&job) != job["sessionId"].as_str() {
        job["resumeSessionId"] = job["sessionId"].clone();
    }
    if let Some(prompt) = prompt {
        job["detail"] = shown(prompt).into();
        job["tempo"] = "active".into();
        if let Some(record) = job.as_object_mut() {
            record.remove("needs");
            record.remove("block");
        }
    }
    job
}

/// How long a job may wait for its first worker before a listing reads it as failed
/// (chunk-fhsb242g.js `nn`).
const STARTING_FOR: u64 = 5_000;

/// The job `job` as a listing reads it (chunk-fhsb242g.js `KLn`): one that has not ended, that no
/// worker holds and that is five seconds old or more is read as failed, or as blocked when it
/// waited for a prompt.
fn read_as(job: &Value, held: bool, now: u64) -> Value {
    let young = (job["createdAt"].as_u64()).is_some_and(|at| now.saturating_sub(at) < STARTING_FOR);
    if settled(job) || held || young {
        return job.clone();
    }
    let mut job = job.clone();
    if job["state"] == "blocked" {
        job["tempo"] = "blocked".into();
    } else {
        job["state"] = "failed".into();
        job["tempo"] = "idle".into();
    }
    job
}

/// Whether a listing reads the job `job` as ended, a worker holding it when `held`: one that
/// `respawn --all` leaves alone (chunk-06334fgv.js `lRc`).
pub fn read_as_ended(job: &Value, held: bool, now: u64) -> bool {
    let job = read_as(job, held, now);
    matches!(job["state"].as_str(), Some("done" | "failed" | "stopped"))
}

/// The state a listing gives a job whose Session, if any, has `status` (chunk-2jcy6e18.js `A`).
fn state_of(job: &Value, status: Option<&str>) -> &'static str {
    if status == Some("busy") {
        return "working";
    }
    if settled(job) {
        return match job["state"].as_str() {
            Some("done") => "done",
            Some("failed") => "failed",
            _ => "stopped",
        };
    }
    if job["tempo"] == "blocked" || status == Some("waiting") {
        return "blocked";
    }
    "working"
}

/// A registration's status as a listing gives it (chunk-2jcy6e18.js `g`).
fn status_of(status: &str) -> &'static str {
    match status {
        "idle" => "idle",
        "waiting" => "waiting",
        _ => "busy",
    }
}

/// The directory a job belongs to (chunk-fhsb242g.js `X6e`): where it started, or the folder
/// above its worktree under `.ryuzi\worktrees` (ADR 0005), or its own.
fn job_directory(job: &Value) -> &str {
    if let Some(origin) = job["originCwd"]
        .as_str()
        .filter(|origin| !origin.is_empty())
    {
        return origin;
    }
    let cwd = job["cwd"].as_str().unwrap_or_default();
    above_worktrees(cwd).unwrap_or(cwd)
}

/// Whether the job `job` belongs to the Workspace `workspace` itself: the agent view starts on
/// such a Session (agent-view-open-120x40.json, `arrows`; agents-filters-120x40.json).
pub fn started_in(job: &Value, workspace: &str) -> bool {
    let directory = job_directory(job);
    within(workspace, directory) && within(directory, workspace)
}

/// The folder above the `.ryuzi\worktrees` folder that `path` lies in, if it lies in one.
pub(crate) fn above_worktrees(path: &str) -> Option<&str> {
    let marker = |at: usize| {
        let rest = &path.as_bytes()[at..];
        let separator = |c: u8| c == b'/' || c == b'\\';
        rest.len() > 17
            && separator(rest[0])
            && &rest[1..7] == b".ryuzi"
            && separator(rest[7])
            && &rest[8..17] == b"worktrees"
            && separator(rest[17])
    };
    (1..path.len())
        .find(|at| path.is_char_boundary(*at) && marker(*at))
        .map(|at| &path[..at])
}

/// A name as a listing shows it (chunk-wpg1dt0m.js `Sr`): without terminal escapes, with each run
/// of whitespace one space, trimmed.
pub fn shown(name: &str) -> String {
    let mut plain = String::new();
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' | '\u{9b}' => {
                if c == '\u{9b}' || chars.next_if_eq(&'[').is_some() {
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                } else if chars.next_if_eq(&']').is_some() {
                    while let Some(next) = chars.next() {
                        if next == '\u{7}'
                            || (next == '\u{1b}' && chars.next_if_eq(&'\\').is_some())
                        {
                            break;
                        }
                    }
                } else {
                    chars.next();
                }
            }
            c => plain.push(c),
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of `value`, when it is a non-empty string.
fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}

/// The members a listed Session takes from its registration after its name: its status, and
/// what it waits for while it waits (chunk-2jcy6e18.js).
fn add_status(entry: &mut serde_json::Map<String, Value>, registration: &Value) {
    let Some(status) = text(&registration["status"]) else {
        return;
    };
    entry.insert("status".into(), status_of(status).into());
    if status == "waiting" {
        if let Some(waiting) = registration.get("waitingFor").filter(|value| truthy(value)) {
            entry.insert("waitingFor".into(), waiting.clone());
        }
    }
}

/// Whether JavaScript would take `value` as true.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        _ => true,
    }
}

/// What `agents --json` lists (chunk-2jcy6e18.js `N`): each job of `jobs` (its short id and its
/// record), with the live registration `registrations` holds for it, then each live
/// registration that belongs to no job, kept by `filter`, sorted by `startedAt`. `live` holds the
/// jobs a worker runs; `all` adds the jobs that have ended. `now` is the time of the listing.
pub fn listed(
    jobs: &[(String, Value)],
    registrations: &[Value],
    live: &BTreeSet<String>,
    filter: Option<&str>,
    all: bool,
    now: u64,
) -> Vec<Value> {
    let kept = |directory: &str| filter.is_none_or(|filter| within(filter, directory));
    let mut sessions = std::collections::BTreeMap::new();
    for registration in registrations {
        if let Some(job) = (registration["kind"] == "bg")
            .then(|| text(&registration["jobId"]))
            .flatten()
        {
            sessions.insert(job, registration);
        }
    }
    let mut entries = Vec::new();
    let mut listed_pids = Vec::new();
    for (id, job) in jobs {
        let session = sessions.get(id.as_str()).copied();
        let job = read_as(job, live.contains(id) || session.is_some(), now);
        if let Some(session) = session {
            listed_pids.push(session["pid"].clone());
        }
        if !kept(job_directory(&job)) {
            continue;
        }
        let status = session.and_then(|session| session["status"].as_str());
        let state = state_of(&job, status);
        if !all && session.is_none() && !matches!(state, "working" | "blocked") {
            continue;
        }
        let from = |key: &str| {
            session
                .map(|session| &session[key])
                .filter(|v| !v.is_null())
        };
        let name = (from("name").or_else(|| {
            ["name", "displayIntent", "intent"]
                .iter()
                .map(|key| &job[*key])
                .find(|value| !value.is_null())
        }))
        .and_then(Value::as_str)
        .map(shown)
        .unwrap_or_default();
        let mut entry = serde_json::Map::new();
        if let Some(session) = session {
            entry.insert("pid".into(), session["pid"].clone());
        }
        entry.insert("id".into(), id.as_str().into());
        entry.insert("cwd".into(), from("cwd").unwrap_or(&job["cwd"]).clone());
        entry.insert("kind".into(), "background".into());
        entry.insert(
            "startedAt".into(),
            from("startedAt").unwrap_or(&job["createdAt"]).clone(),
        );
        entry.insert(
            "sessionId".into(),
            from("sessionId").unwrap_or(&job["sessionId"]).clone(),
        );
        if !name.is_empty() {
            entry.insert("name".into(), name.into());
        }
        if let Some(session) = session {
            add_status(&mut entry, session);
        }
        entry.insert("state".into(), state.into());
        entries.push(Value::Object(entry));
    }
    for registration in registrations {
        let kind = match registration["kind"].as_str() {
            Some("interactive") => "interactive",
            Some("bg") if !truthy(&registration["jobId"]) => "background",
            _ => continue,
        };
        let cwd = registration["cwd"].as_str().unwrap_or_default();
        if listed_pids.contains(&registration["pid"])
            || registration.get("parkedJobId").is_some()
            || !kept(cwd)
        {
            continue;
        }
        let mut entry = serde_json::Map::new();
        entry.insert("pid".into(), registration["pid"].clone());
        entry.insert("cwd".into(), registration["cwd"].clone());
        entry.insert("kind".into(), kind.into());
        if let Some(started) = registration.get("startedAt") {
            entry.insert("startedAt".into(), started.clone());
        }
        if truthy(&registration["sessionId"]) {
            entry.insert("sessionId".into(), registration["sessionId"].clone());
        }
        let name = registration["name"].as_str().map(shown).unwrap_or_default();
        if !name.is_empty() {
            entry.insert("name".into(), name.into());
        }
        add_status(&mut entry, registration);
        entries.push(Value::Object(entry));
    }
    let start = |entry: &Value| entry["startedAt"].as_f64().unwrap_or(0.0);
    entries.sort_by(|a, b| start(a).total_cmp(&start(b)));
    entries
}

/// How long the service waits before it starts a crashed worker again (chunk-dmyq58fg.js `kt`;
/// agents-list-piped.json `expected.afterRestart.timeline`).
pub const RESTART_DELAY: Duration = Duration::from_secs(10);
/// The most workers in a row one Session gets (chunk-dmyq58fg.js `nt`).
const ATTEMPTS: u32 = 20;
/// A worker that ends sooner than this after its start ended at once (chunk-dmyq58fg.js `ct`).
const AT_ONCE: Duration = Duration::from_secs(5);
/// How many workers in a row may end at once before the Session is given up.
const AT_ONCE_IN_A_ROW: u32 = 3;
/// A Session that ran this long counts its attempts anew (chunk-dmyq58fg.js `si`).
const SETTLED_IN: Duration = Duration::from_secs(300);

/// How a Session's worker ended: its exit status, whether the Session's process had registered,
/// the end of what it had printed, if anything, and how long it ran.
#[derive(Debug, Clone)]
pub struct Ending {
    pub code: u32,
    pub registered: bool,
    pub printed: Option<String>,
    pub ran: Duration,
}

/// What the service does once a worker has ended on its own.
#[derive(Debug, PartialEq, Eq)]
pub enum After {
    /// It ended with status 0: there is nothing to restart.
    Over,
    /// It crashed, as the text says: another starts after [`RESTART_DELAY`].
    Restart(String),
    /// The Session is given up, for the text's reason.
    GiveUp(String),
}

/// The attempts to run one Session since it was started.
#[derive(Debug)]
pub struct Attempts {
    attempt: u32,
    at_once: u32,
}

impl Default for Attempts {
    fn default() -> Self {
        Attempts {
            attempt: 1,
            at_once: 0,
        }
    }
}

impl Attempts {
    /// The number of the running worker, as the roster gives it: 1, and one more per restart.
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// What follows the end of the running worker (chunk-dmyq58fg.js `onExit` and
    /// `scheduleRespawn`); a restart counts the next attempt.
    pub fn ended(&mut self, ending: Ending) -> After {
        if ending.code == 0 {
            return After::Over;
        }
        let exit = format!("exit {}", exit_byte(ending.code));
        self.at_once = match ending.ran < AT_ONCE {
            true => self.at_once + 1,
            false => 0,
        };
        if !ending.registered && (self.attempt > 1 || ending.printed.is_some()) {
            let printed = (ending.printed.map(|text| format!(" — {text}"))).unwrap_or_default();
            return After::GiveUp(format!("{exit} before init{printed}"));
        }
        if self.at_once >= AT_ONCE_IN_A_ROW {
            let (within, row) = (AT_ONCE.as_secs(), self.at_once);
            return After::GiveUp(format!("{exit} within {within}s of spawn \u{d7}{row}"));
        }
        if ending.registered && ending.ran >= SETTLED_IN {
            self.attempt = 1;
        }
        self.again(exit)
    }

    /// What follows a crash, or a replacement that did not start, for the reason `why`
    /// (chunk-dmyq58fg.js `scheduleRespawn`); a restart counts the next attempt.
    pub fn again(&mut self, why: String) -> After {
        if self.attempt >= ATTEMPTS {
            return After::GiveUp(why);
        }
        self.attempt += 1;
        After::Restart(why)
    }
}

/// A process's exit status as one byte, as the recording reports 0xC0DE as 222
/// (agents-list-piped.json `expected.afterRestart`): its low byte, and never 0 for a failure.
pub fn exit_byte(code: u32) -> u8 {
    match (code, code.to_le_bytes()[0]) {
        (0, _) => 0,
        (_, 0) => 1,
        (_, byte) => byte,
    }
}

/// Where the restart of a crashed Session stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restarting<'a> {
    /// Its worker ended as the text says, and another is due.
    Crashed(&'a str),
    /// Another worker runs.
    Resuming,
    /// Its Session's process waits at its prompt again.
    Running,
}

/// The job `job` of a crashed Session at `now`, at `stage` of its restart
/// (agents-list-piped.json `expected.afterRestart.jobStates`). Each stage follows only the one
/// before it, and the record of a Session that has ended its job, waits for its user or waits for
/// its first prompt stays as it is (chunk-ff125bag.js `ct`).
pub fn restarting(job: &Value, stage: Restarting<'_>, now: u64) -> Value {
    let mut job = job.clone();
    let due = match stage {
        Restarting::Crashed(_) => true,
        Restarting::Resuming => job["state"] == "crashed",
        Restarting::Running => job["state"] == "resuming",
    };
    if !due || settled(&job) || job["state"] == "blocked" || job["tempo"] == "blocked" {
        return job;
    }
    let (state, detail, tempo) = match stage {
        Restarting::Crashed(exit) => ("crashed", format!("{exit}; respawning"), "idle"),
        Restarting::Resuming => ("resuming", String::new(), "active"),
        Restarting::Running => ("running", String::new(), "idle"),
    };
    job["state"] = state.into();
    job["detail"] = detail.into();
    job["tempo"] = tempo.into();
    job["updatedAt"] = now.into();
    job
}

/// What `respawn` ended of a Session before it started it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// No worker held it.
    Nothing,
    /// A process that waited at its prompt, or a worker that had crashed.
    Idle,
    /// A process in a Turn.
    Turn,
}

/// How `respawn` started a Session again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Respawn<'a> {
    /// With its conversation and without a prompt, once what ran for it had ended.
    Resumed(Ended),
    /// Anew, for it has no conversation, with the prompt it had not sent, if any.
    Anew(Option<&'a str>),
}

/// The job `job` once `respawn` started its Session again at `now` (respawn-piped.json
/// `expected.jobTimes` and the `job` of its cases). One that had ended runs again, and one that
/// waited for its crash restart runs with what it says of the crash. A Turn the restart ended is
/// not run again, so its job waits for a prompt, as does one whose replacement was still
/// resuming. Any other job keeps its state. The end of a process of a conversation is its first
/// terminal time, and a Session started anew has none; with a prompt its job is busy with it
/// (chunk-jf5bp8cv.js `Aqi`, `YEn`; not measured).
pub fn respawned(job: &Value, restart: Respawn<'_>, now: u64) -> Value {
    let mut job = job.clone();
    let (was_settled, state) = (settled(&job), job["state"].clone());
    if let Some(record) = job.as_object_mut() {
        for key in ["needs", "block", "inFlight", "lastTerminalAt"] {
            record.remove(key);
        }
        match restart {
            Respawn::Anew(_) => {
                record.remove("firstTerminalAt");
            }
            Respawn::Resumed(Ended::Idle | Ended::Turn)
                if record.get("firstTerminalAt").is_none_or(Value::is_null) =>
            {
                record.insert("firstTerminalAt".into(), now.into());
            }
            Respawn::Resumed(_) => {}
        }
    }
    if was_settled {
        job["state"] = "running".into();
        job["detail"] = "".into();
        job["tempo"] = "idle".into();
    } else if state == "crashed" {
        job["state"] = "running".into();
        job["tempo"] = "idle".into();
    } else if state == "resuming" || restart == Respawn::Resumed(Ended::Turn) {
        job["state"] = "working".into();
        job["tempo"] = "blocked".into();
        job["needs"] = "send a prompt to start".into();
    }
    if let Respawn::Anew(Some(prompt)) = restart {
        job["detail"] = shown(prompt).into();
        job["tempo"] = "active".into();
        if let Some(record) = job.as_object_mut() {
            record.remove("needs");
        }
    }
    job["updatedAt"] = now.into();
    job
}

/// The worktree a restarted Session of `workspace` runs in: the `worktreePath` of its `job`, when
/// it lies under the `.ryuzi\worktrees` of the Workspace or of a folder above it, where `-w`
/// makes it (ADR 0087).
pub fn worktree<'a>(job: &'a Value, workspace: &str) -> Option<&'a str> {
    let path = job["worktreePath"].as_str()?;
    let inside = !path.split(['\\', '/']).any(|part| part == "..");
    (inside && within(above_worktrees(path)?, workspace)).then_some(path)
}

/// Whether `value` is a Session id: a UUID in lowercase hexadecimal digits.
pub fn is_session_id(value: &str) -> bool {
    let lengths: Vec<usize> = value.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12]
        && value
            .chars()
            .all(|c| c == '-' || c.is_ascii_digit() || ('a'..='f').contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The folder a Session was started in, the one above its worktree or its own one is the
    /// Workspace itself: a folder below or above it is another one.
    #[test]
    fn a_session_is_of_the_workspace_it_was_started_in() {
        let ws = r"C:\Home\ws";
        for (job, want) in [
            (json!({"cwd": r"c:\home\ws\"}), true),
            (json!({"cwd": r"C:\Home\ws\.ryuzi\worktrees\one"}), true),
            (json!({"cwd": r"C:\Home\ws2", "originCwd": ws}), true),
            (json!({"cwd": ws, "originCwd": r"C:\Home\ws2"}), false),
            (json!({"cwd": r"C:\Home\ws2"}), false),
            (json!({"cwd": r"C:\Home\ws\below"}), false),
            (json!({"cwd": r"C:\Home"}), false),
        ] {
            assert_eq!(started_in(&job, ws), want, "{job}");
        }
    }

    /// chunk-06334fgv.js `Cn` and `St`: a conversation goes on under its own id only when its
    /// value is a whole lowercase id and nothing holds it; a background registration or worker
    /// is running, any other holder is elsewhere, and a job of its short id that is another
    /// Session's or unreadable is not touched.
    #[test]
    fn a_conversation_goes_on_only_when_nothing_holds_it() {
        use CopyReason::{HandleTaken, OpenElsewhere, Running, Unreadable, Unresolved};
        let job = json!({"sessionId": ID, "state": "stopped"});
        let registered = |kinds: &[(&str, &str)]| Holding {
            registrations: (kinds.iter())
                .map(|(session, kind)| json!({"sessionId": session, "kind": kind}))
                .collect(),
            ..Holding::default()
        };
        let kept = |record: Option<Value>| Holding {
            job: Some(record),
            ..Holding::default()
        };
        let copy = |reason| Resumption::Copy(reason);
        assert_eq!(
            resumption(ID, Holding::default()),
            Resumption::Continue(None)
        );
        assert_eq!(
            resumption(ID, kept(Some(job.clone()))),
            Resumption::Continue(Some(job.clone()))
        );
        assert_eq!(
            resumption(ID, registered(&[("another", "bg")])),
            Resumption::Continue(None)
        );
        // A shell that left its conversation to a job holds nothing, and neither does a
        // registration without a kind (chunk-brsxhrk4.js `m$t`).
        for left in [
            json!({"sessionId": ID, "kind": "interactive", "parkedJobId": "0c12c12c"}),
            json!({"sessionId": ID}),
        ] {
            let holding = Holding {
                registrations: vec![left],
                ..kept(Some(job.clone()))
            };
            assert_eq!(
                resumption(ID, holding),
                Resumption::Continue(Some(job.clone()))
            );
        }
        for (holders, reason) in [
            (&[(ID, "bg")][..], Running),
            (&[(ID, "daemon-worker")], Running),
            (&[(ID, "interactive")], OpenElsewhere),
            (&[(ID, "interactive"), (ID, "bg")], Running),
        ] {
            assert_eq!(resumption(ID, registered(holders)), copy(reason));
        }
        assert_eq!(resumption(ID, kept(None)), copy(Unreadable));
        assert_eq!(
            resumption(ID, kept(Some(json!({"sessionId": "another"})))),
            copy(HandleTaken)
        );
        for (worker, writer, reason) in [
            (true, false, Running),
            (false, true, OpenElsewhere),
            (true, true, Running),
        ] {
            let holding = Holding {
                worker,
                writer,
                ..Holding::default()
            };
            assert_eq!(resumption(ID, holding), copy(reason));
        }
        for value in [
            "0c12c12c",
            "0C12C12C-1111-4222-8333-C12C12C00001",
            "Named one",
            "",
        ] {
            assert_eq!(
                resumption(value, registered(&[(value, "bg")])),
                copy(Unresolved),
                "{value:?}"
            );
        }
    }

    /// bg-resume.json `sessionProcess` of `idle`, `running`, `runningWithPrompt` and
    /// `partialId`: the arguments of a Session that goes on and of a copy, as the service gets
    /// them through its pipe, where a request that resumes something else is refused.
    #[test]
    fn a_resume_request_survives_the_pipe_with_its_arguments() {
        let resumed = |from: &str, copy, prompt: Option<&str>| Launch {
            resumed: Some(Resumed {
                from: from.to_owned(),
                copy,
            }),
            ..launch(prompt)
        };
        for (request, arguments) in [
            (resumed(ID, false, None), vec!["--resume", ID]),
            (
                resumed(ID, false, Some("-p x")),
                vec!["--resume", ID, "--", "-p x"],
            ),
            (
                resumed("Named one", true, Some("Follow-up.")),
                vec![
                    "--session-id",
                    ID,
                    "--fork-session",
                    "--resume",
                    "Named one",
                    "Follow-up.",
                ],
            ),
            (
                resumed(ID, true, Some("-p x")),
                vec![
                    "--session-id",
                    ID,
                    "--fork-session",
                    "--resume",
                    ID,
                    "--",
                    "-p x",
                ],
            ),
        ] {
            assert_eq!(request.arguments(), arguments);
            assert_eq!(Launch::from_json(&request.to_json()).unwrap(), request);
        }
        let mut with_options = resumed(ID, true, None);
        with_options.options = vec!["--worktree".into()];
        for request in [
            resumed("0c12c12c-1111-4222-8333-c12c12c00002", false, None),
            resumed("-x", true, None),
            resumed("", true, None),
            with_options,
        ] {
            assert!(
                Launch::from_json(&request.to_json()).is_err(),
                "{request:?}"
            );
        }
    }

    /// bg-resume.json `expected.afterStop.result`: the same job works again with its creation
    /// time; with a prompt it is busy with it (chunk-yw9syv6a.js `YEn`), and without one it
    /// waits idle, as a woken job does.
    #[test]
    fn a_job_that_goes_on_keeps_its_creation_and_works_on_the_prompt() {
        let stopped = json!({
            "sessionId": ID, "state": "stopped", "tempo": "idle", "detail": "stopped",
            "needs": "a reply", "block": {}, "intent": "First.", "createdAt": 7,
            "updatedAt": 8, "lastTerminalAt": 8,
        });
        let working = continued(&stopped, Some("Follow-up\n  after stop."), 9);
        assert_eq!(
            working,
            json!({
                "sessionId": ID, "state": "working", "tempo": "active",
                "detail": "Follow-up after stop.", "intent": "First.", "createdAt": 7,
                "updatedAt": 9, "lastTerminalAt": 8,
            })
        );
        assert_eq!(continued(&stopped, None, 9), woken(&stopped, 9));
    }

    /// The conversation /clear or /resume took a Session to is the one its job goes on in, until
    /// `--bg --resume` goes on with the Session's own.
    #[test]
    fn a_job_names_the_conversation_its_session_was_last_in() {
        let mut job = launch(None).job(7);
        assert_eq!(conversation(&job), Some(ID));
        let other = "75000000-1111-4222-8333-000000000075";
        went_on_to(&mut job, other, "seal".into());
        assert_eq!(conversation(&job), Some(other));
        assert_eq!(
            (&job["sessionId"], &job["resumeSeal"]),
            (&json!(ID), &json!("seal"))
        );
        assert_eq!(conversation(&continued(&job, None, 9)), Some(ID));
        // An older job names its Session only, and one with anything else names nothing.
        assert_eq!(conversation(&json!({"sessionId": ID})), Some(ID));
        assert_eq!(
            conversation(&json!({"sessionId": ID, "resumeSessionId": 7})),
            None
        );
    }

    /// background-wake-120x40.json `expected.mode`: the changed mode comes last and an earlier one
    /// leaves, with the other options as they were.
    #[test]
    fn a_changed_mode_takes_the_launchs_place_among_the_kept_options() {
        for (flags, kept) in [
            (json!(null), json!([])),
            (json!(["--permission-mode", "plan"]), json!([])),
            (
                json!(["--model", "m", "--permission-mode", "default"]),
                json!(["--model", "m"]),
            ),
            (
                json!([
                    DISPATCHED,
                    "--inherit-permission-mode",
                    "plan",
                    "--agent",
                    "a"
                ]),
                json!([DISPATCHED, "--agent", "a"]),
            ),
            // A value that reads like the option.
            (
                json!(["--agent", "--permission-mode", "--permission-mode", "plan"]),
                json!(["--agent", "--permission-mode"]),
            ),
        ] {
            let mut job = json!({"respawnFlags": flags});
            keep_mode(&mut job, Mode::AcceptEdits);
            let mut expected = kept.as_array().unwrap().clone();
            expected.extend([json!("--permission-mode"), json!("acceptEdits")]);
            assert_eq!(job["respawnFlags"], json!(expected));
        }
    }

    /// A Session without a conversation starts again as it was launched, in the mode its job
    /// keeps.
    #[test]
    fn a_launch_takes_the_mode_its_job_keeps() {
        let launched = Launch {
            options: ["-w", "tree", "--permission-mode", "plan"]
                .map(str::to_owned)
                .into(),
            ..launch(None)
        };
        let mut job = launched.job(7);
        let mut again = launched.clone();
        again.take_kept_mode(&job);
        assert_eq!(again, launched);
        keep_mode(&mut job, Mode::Default);
        again.take_kept_mode(&job);
        assert_eq!(
            again.options,
            ["-w", "tree", "--permission-mode", "default"]
        );
        again.take_kept_mode(&json!({}));
        assert_eq!(
            again.options,
            ["-w", "tree", "--permission-mode", "default"]
        );
        let mut plain = launch(None);
        plain.take_kept_mode(&job);
        assert_eq!(plain.options, ["--permission-mode", "default"]);
        // A handed-over Session's request to answer again stays the last word.
        plain.options.push(REPLY_ON_RESUME.into());
        keep_mode(&mut job, Mode::Plan);
        plain.take_kept_mode(&job);
        assert_eq!(
            plain.options,
            ["--permission-mode", "plan", REPLY_ON_RESUME]
        );
    }

    /// bg-launch-options-piped.json `respawnFlags`: the job of a `--bg` launch keeps its options
    /// from their mark on, for a restart in the worktree it already made, a wake and a Session
    /// started anew; the worktree before the mark is asked for once.
    #[test]
    fn a_launchs_marked_options_stay_with_its_job() {
        let words = |words: &[&str]| -> Vec<String> {
            words.iter().map(|word| (*word).to_owned()).collect()
        };
        let marked = words(&["--launched", "--model", "m", "--permission-mode", "plan"]);
        for worktree in [&["-w", "tree"][..], &["--worktree"], &[]] {
            let mut launched = launch(Some("First."));
            launched.options = words(worktree);
            launched.options.extend(marked.clone());
            let job = launched.job(7);
            assert_eq!(job["respawnFlags"], json!(marked), "{worktree:?}");
            let started = |options: &[String]| {
                let mut arguments = words(&["--session-id", ID]);
                arguments.extend_from_slice(options);
                arguments.extend(words(&["--", "First."]));
                arguments
            };
            assert_eq!(
                launched.restart_arguments(false, false),
                started(&launched.options)
            );
            assert_eq!(launched.restart_arguments(false, true), started(&marked));
            let woken = with_kept_options(words(&["--resume", ID]), &job);
            assert_eq!(woken[2..], marked);
            let mut anew = launch(None);
            anew.start_anew(&job);
            assert_eq!(anew.arguments(), started(&marked));
        }
    }

    /// chunk-5kmbjrwz.js `Psi`: the variable's two values win over the setting, any other value
    /// of it leaves the setting in force, and only a setting of `ask` asks.
    #[test]
    fn the_variable_comes_before_the_setting_and_transient_is_the_default() {
        assert_eq!(cold_start(None, None), ColdStart::Transient);
        assert_eq!(cold_start(Some("ask"), Some("transient")), ColdStart::Ask);
        assert_eq!(
            cold_start(Some("transient"), Some("ask")),
            ColdStart::Transient
        );
        assert_eq!(cold_start(Some("persistent"), Some("ask")), ColdStart::Ask);
        assert_eq!(cold_start(Some(""), None), ColdStart::Transient);
        assert_eq!(cold_start(None, Some("ask")), ColdStart::Ask);
        assert_eq!(cold_start(None, Some("transient")), ColdStart::Transient);
        assert_eq!(cold_start(None, Some("never")), ColdStart::Transient);
    }

    fn launch(prompt: Option<&str>) -> Launch {
        Launch {
            session_id: "0c12c12c-1111-4222-8333-c12c12c00001".into(),
            workspace: r"D:\probe root\ws".into(),
            prompt: prompt.map(str::to_owned),
            options: vec![],
            created_at: 7,
            source: Source::Shell,
            resumed: None,
            handed: None,
            carried: None,
        }
    }

    /// slash-background-120x40.json: a handed-over Session forks its conversation with the
    /// shell's options, its prompt always marked off, and its job keeps those options.
    #[test]
    fn a_shell_hands_its_session_over_as_a_copy_with_its_options() {
        let options = ["--model", "anthropic::m", "--permission-mode", "plan"];
        let handed = Launch {
            options: options.map(str::to_owned).into(),
            source: Source::Slash,
            resumed: Some(Resumed {
                from: ID.into(),
                copy: true,
            }),
            handed: Some(Handed {
                intent: "Say hello.".into(),
                reply: Some("Hello.".into()),
            }),
            carried: Some(Carried {
                folders: vec!["CARRIED".into()],
                ..Default::default()
            }),
            ..launch(None)
        };
        assert!(handed.waits_for_client());
        assert_eq!(Launch::from_json(&handed.to_json()), Ok(handed.clone()));
        // Only a shell sends what goes along, and whole.
        for (key, value) in [("source", json!("shell")), ("carried", json!({}))] {
            let mut request = handed.to_json();
            request["options"] = json!([]);
            request[key] = value;
            assert!(Launch::from_json(&request).is_err(), "{key}");
        }
        let session = handed.session_id.clone();
        let mut arguments = vec!["--session-id", &session, "--fork-session", "--resume", ID];
        arguments.extend(options);
        assert_eq!(handed.arguments(), arguments);
        let job = handed.job(9);
        assert!(!job.to_string().contains("CARRIED"), "{job}");
        assert_eq!(job["intent"], "Say hello.");
        assert_eq!(job["detail"], "Hello.");
        assert_eq!(job["needs"], "send a prompt to start");
        assert_eq!(job["tempo"], "blocked");
        assert_eq!(job["interactiveLineage"], true);
        assert_eq!(job["respawnFlags"], json!(options));
        // With a prompt the job is busy with it, and still named as the shell says.
        let prompted = Launch {
            prompt: Some("Go on.".into()),
            ..handed.clone()
        };
        assert_eq!(prompted.arguments()[arguments.len()..], ["--", "Go on."]);
        assert_eq!(prompted.job(9)["intent"], "Say hello.");
        assert_eq!(prompted.job(9)["tempo"], "active");
        // Asking again is busy too, and is not kept for a wake.
        let mut asking = handed.clone();
        asking.options.push(REPLY_ON_RESUME.into());
        let job = asking.job(9);
        assert_eq!(job["tempo"], "active");
        assert_eq!(job["respawnFlags"], json!(options));
        asking.prompt = Some("Go on.".into());
        let after = &asking.arguments()[arguments.len()..];
        assert_eq!(after, [REPLY_ON_RESUME, "--", "Go on."]);
        let woken = vec!["--resume".to_owned(), ID.to_owned()];
        assert_eq!(
            with_kept_options(woken.clone(), &job)[2..],
            options.map(str::to_owned)
        );
        assert_eq!(with_kept_options(woken.clone(), &json!({})), woken);
        // Only the last option asks: a system prompt may read like it.
        let mut quoting = handed.clone();
        quoting.options = ["--append-system-prompt", REPLY_ON_RESUME]
            .into_iter()
            .chain(options)
            .map(str::to_owned)
            .collect();
        let job = quoting.job(9);
        assert_eq!(job["tempo"], "blocked");
        assert_eq!(job["respawnFlags"], json!(quoting.options));
    }

    /// agent-view-dispatch-120x40.json: the job the view dispatches is `working` with its prompt
    /// as its detail at once (`profileTimeline`, the first record of `{short}`), and its Session
    /// runs while the view stays open; a `--bg` job starts as `starting…` (bg-launch-piped.json)
    /// after its Client has exited. The request names the source as the reference does.
    #[test]
    fn a_launch_from_the_agent_view_shows_its_prompt_and_waits_for_no_client() {
        let view = Launch {
            source: Source::View,
            ..launch(Some("AVD_CTRLC_PROMPT"))
        };
        let job = view.job(9);
        assert_eq!(job["state"], "working");
        assert_eq!(job["detail"], "AVD_CTRLC_PROMPT");
        assert_eq!(job["tempo"], "active");
        assert!(!view.waits_for_client());
        assert_eq!(view.to_json()["source"], "fleet");
        assert_eq!(Launch::from_json(&view.to_json()).unwrap(), view);
        let shell = launch(Some("AVD_CTRLC_PROMPT"));
        assert_eq!(shell.job(9)["detail"], STARTING_DETAIL);
        assert!(shell.waits_for_client());
        assert_eq!(shell.to_json()["source"], "shell");
        assert_eq!(Launch::from_json(&shell.to_json()).unwrap(), shell);
    }

    /// agent-view-options-120x40.json `forwardedFlags`: a Session the view dispatches with options
    /// takes them before its prompt, which is marked off, its job keeps them, and a restart and a
    /// wake take them again.
    #[test]
    fn a_dispatched_sessions_options_are_kept_by_its_job_and_its_restarts() {
        let options = [
            "--dispatched",
            "--model",
            "claude-sonnet-4-6",
            "--permission-mode",
            "plan",
        ];
        let view = Launch {
            options: options.map(str::to_owned).into(),
            source: Source::View,
            ..launch(Some("AVO_PROMPT"))
        };
        assert_eq!(Launch::from_json(&view.to_json()), Ok(view.clone()));
        let session = view.session_id.clone();
        let mut arguments = vec!["--session-id", &session];
        arguments.extend(options);
        arguments.extend(["--", "AVO_PROMPT"]);
        assert_eq!(view.arguments(), arguments);
        let job = view.job(9);
        assert_eq!(job["respawnFlags"], json!(options));
        assert_eq!(job["detail"], "AVO_PROMPT");
        assert!(job["interactiveLineage"].is_null());
        assert_eq!(view.restart_arguments(false, true), arguments);
        let woken = vec!["--resume".to_owned(), session.clone()];
        assert_eq!(
            with_kept_options(woken, &job)[2..],
            options.map(str::to_owned)
        );
        // `--bg --resume` of one that has no conversation starts it anew, with them too
        // (chunk-jf5bp8cv.js `Aqi`).
        let mut anew = Launch {
            resumed: Some(Resumed {
                from: session.clone(),
                copy: false,
            }),
            ..launch(None)
        };
        anew.start_anew(&job);
        assert_eq!(anew.arguments(), arguments);
        assert_eq!(anew.restart_arguments(false, true), arguments);
        // Without options the view's launch is as before.
        let plain = Launch {
            source: Source::View,
            ..launch(Some("Say hello."))
        };
        assert_eq!(plain.arguments()[2..], ["Say hello."]);
        assert!(plain.job(9)["respawnFlags"].is_null());
    }

    /// respawn-piped.json `expected.fresh`: a shell's permission mode stays with its job, so that a
    /// restart and a wake of the stopped Session take it again; its worktree is made only once.
    #[test]
    fn a_shells_permission_mode_stays_with_its_job() {
        let mut shell = launch(Some("Say hello."));
        shell.options = ["-w", "c12wt", "--permission-mode", "plan"]
            .map(str::to_owned)
            .into();
        let job = shell.job(9);
        assert_eq!(job["respawnFlags"], json!(["--permission-mode", "plan"]));
        // Without a conversation it starts anew with its mode and the prompt it never sent.
        let mut anew = Launch {
            resumed: Some(Resumed {
                from: shell.session_id.clone(),
                copy: false,
            }),
            ..launch(None)
        };
        anew.start_anew(&job);
        assert_eq!(
            anew.arguments()[2..],
            ["--permission-mode", "plan", "Say hello."]
        );
        shell.options.truncate(2);
        assert!(shell.job(9)["respawnFlags"].is_null());
    }

    /// A Session that a shell in safe mode handed over starts anew in safe mode, without its
    /// shell's other options.
    #[test]
    fn a_session_that_starts_anew_stays_in_safe_mode() {
        let mut job = launch(Some("Say hello.")).job(9);
        for (kept, options) in [
            (
                &["--safe-mode", "--model", "m"][..],
                &["--launched", "--safe-mode"][..],
            ),
            (
                &["--launched", "--safe-mode"],
                &["--launched", "--safe-mode"],
            ),
            (&["--model", "m"], &[]),
        ] {
            job["respawnFlags"] = json!(kept);
            let mut anew = launch(None);
            anew.start_anew(&job);
            assert_eq!(anew.options, options, "{kept:?}");
        }
    }

    /// agent-view-actions-120x40.json, `shell-empty`: a Session its shell left before any prompt
    /// waits for its first one, and starts with that shell's options each time.
    #[test]
    fn a_session_left_before_any_prompt_keeps_its_shells_options() {
        let options = ["--model", "m", "--permission-mode", "plan"].map(str::to_owned);
        let left = Launch {
            source: Source::Left,
            options: options.to_vec(),
            ..launch(None)
        };
        assert_eq!(left.arguments()[2..], options);
        let job = left.job(9);
        assert!(unstarted(&job), "{job}");
        for (key, value) in [
            ("intent", "Say hello."),
            ("name", "mine"),
            ("worktreePath", "C:/wt"),
            ("state", "stopped"),
            ("tempo", "idle"),
        ] {
            let mut told = job.clone();
            told[key] = value.into();
            assert!(!unstarted(&told), "{told}");
        }
        let mut anew = Launch {
            resumed: Some(Resumed {
                from: left.session_id.clone(),
                copy: false,
            }),
            ..launch(None)
        };
        anew.start_anew(&job);
        assert_eq!(anew.arguments()[2..], options);
    }

    /// respawn-piped.json `expected.respawn`, `stopped`, `crashed` and `heldTurn`: what `respawn`
    /// leaves of the job whose Session it started again.
    #[test]
    fn a_respawned_job_changes_only_where_its_session_had_ended_crashed_or_been_in_a_turn() {
        let job = |state: &str, tempo: &str| {
            json!({"state": state, "detail": "exit 1; respawning", "tempo": tempo,
                "updatedAt": 1, "firstTerminalAt": 3})
        };
        let resumed = Respawn::Resumed;
        let mut idle = job("working", "idle");
        let after = respawned(&idle, resumed(Ended::Idle), 9);
        idle["updatedAt"] = 9.into();
        assert_eq!(after, idle);
        // The first terminal time is the first end of a process of its conversation.
        for (ended, first) in [(Ended::Idle, json!(9)), (Ended::Nothing, Value::Null)] {
            idle["firstTerminalAt"] = Value::Null;
            let after = respawned(&idle, resumed(ended), 9);
            assert_eq!(after["firstTerminalAt"], first, "{ended:?}");
        }

        let mut turn = job("working", "active");
        let after = respawned(&turn, resumed(Ended::Turn), 9);
        turn["updatedAt"] = 9.into();
        turn["tempo"] = "blocked".into();
        turn["needs"] = "send a prompt to start".into();
        assert_eq!(after, turn);

        let mut stopped = job("stopped", "idle");
        stopped["lastTerminalAt"] = 4.into();
        assert_eq!(
            respawned(&stopped, resumed(Ended::Nothing), 9),
            json!({"state": "running", "detail": "", "tempo": "idle", "updatedAt": 9,
                "firstTerminalAt": 3})
        );

        let crashed = job("crashed", "idle");
        let mut running = crashed.clone();
        running["state"] = "running".into();
        running["updatedAt"] = 9.into();
        assert_eq!(respawned(&crashed, resumed(Ended::Idle), 9), running);
        // chunk-jf5bp8cv.js `Aqi`, `Qzt`: an active job of a passing state waits for a prompt.
        let resuming = job("resuming", "active");
        assert_eq!(respawned(&resuming, resumed(Ended::Idle), 9), turn);
    }

    /// chunk-jf5bp8cv.js `Aqi` with `YEn`, and respawn-piped.json `expected.jobTimes.fresh`: a
    /// Session started anew has no terminal time, and with a prompt its job is busy with it.
    #[test]
    fn a_job_started_anew_is_busy_with_the_prompt_it_sends() {
        let mut stopped = json!({"state": "stopped", "detail": "stopped", "tempo": "idle",
            "updatedAt": 1, "firstTerminalAt": 3, "lastTerminalAt": 4});
        let busy = json!({"state": "running", "detail": "Say hello.", "tempo": "active",
            "updatedAt": 9});
        let sent = Respawn::Anew(Some("Say hello."));
        assert_eq!(respawned(&stopped, sent, 9), busy);
        let idle = respawned(&stopped, Respawn::Anew(None), 9);
        assert_eq!(
            (&idle["tempo"], idle.get("firstTerminalAt")),
            (&json!("idle"), None)
        );
        // Also when a process ran for it: it had not sent the prompt.
        stopped["state"] = "working".into();
        stopped["needs"] = "send a prompt to start".into();
        let again = respawned(&stopped, sent, 9);
        assert_eq!(
            (&again["state"], &again["tempo"], again.get("needs")),
            (&json!("working"), &json!("active"), None)
        );
    }

    #[test]
    fn a_request_survives_the_pipe_with_its_quotes_and_spaces() {
        let sent = launch(Some(r#"Say "hello" to C:\Program Files\a & b."#));
        let received = Launch::from_json(&sent.to_json()).unwrap();
        assert_eq!(received, sent);
        assert_eq!(
            received.arguments(),
            [
                "--session-id",
                "0c12c12c-1111-4222-8333-c12c12c00001",
                r#"Say "hello" to C:\Program Files\a & b."#
            ]
        );
    }

    #[test]
    fn a_prompt_that_looks_like_an_option_follows_a_double_dash() {
        assert_eq!(
            launch(Some("--model sonnet")).arguments(),
            [
                "--session-id",
                "0c12c12c-1111-4222-8333-c12c12c00001",
                "--",
                "--model sonnet"
            ]
        );
        assert_eq!(launch(Some("Say -p hello.")).arguments().len(), 3);
    }

    /// bg-worktree-permission.json `expected.launch.sessionProcess`: the Session's process starts
    /// with its id, its options as given and its prompt; a prompt after a `-w` without a name
    /// follows `--`, so it is never read as the name.
    #[test]
    fn the_sessions_options_come_between_its_id_and_its_prompt() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let mut request = launch(Some("Create the marker directory."));
        request.options = ["-w", "c12wt", "--permission-mode", "default"]
            .map(String::from)
            .to_vec();
        let received = Launch::from_json(&request.to_json()).unwrap();
        assert_eq!(received, request);
        assert_eq!(
            request.arguments(),
            [
                "--session-id",
                id,
                "-w",
                "c12wt",
                "--permission-mode",
                "default",
                "Create the marker directory."
            ]
        );
        request.options = vec!["--worktree".into()];
        assert_eq!(
            request.arguments(),
            [
                "--session-id",
                id,
                "--worktree",
                "--",
                "Create the marker directory."
            ]
        );
        request.prompt = None;
        assert_eq!(request.arguments(), ["--session-id", id, "--worktree"]);
    }

    /// What the service takes as a Session's options: a worktree with or without a name and a
    /// permission mode Ryuzi offers, and nothing else.
    #[test]
    fn the_session_options_are_a_worktree_and_a_permission_mode() {
        let options = |words: &[&str]| {
            session_options(&words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>())
        };
        assert_eq!(
            options(&["-w", "c12wt", "--permission-mode", "default"]),
            Ok(SessionOptions {
                worktree: Some(Some("c12wt".into())),
                mode: Some(Mode::Default),
            })
        );
        assert_eq!(
            options(&["--worktree", "--permission-mode", "acceptEdits"]),
            Ok(SessionOptions {
                worktree: Some(None),
                mode: Some(Mode::AcceptEdits),
            })
        );
        assert_eq!(options(&[]), Ok(SessionOptions::default()));
        for refused in [
            &["--model", "m"][..],
            &["--permission-mode", "auto"],
            &["--permission-mode"],
            &["-w", "c12wt", "extra"],
            &["--"],
        ] {
            assert!(options(refused).is_err(), "{refused:?}");
        }
        assert_eq!(
            leading_options(&["-w", "c12wt", "Say hello."]),
            Ok((
                SessionOptions {
                    worktree: Some(Some("c12wt".into())),
                    mode: None,
                },
                2
            ))
        );
        assert_eq!(
            leading_options(&["-w", "--", "-x"]).map(|(_, taken)| taken),
            Ok(1)
        );
    }

    #[test]
    fn a_request_without_a_prompt_starts_an_idle_job() {
        let request = launch(None);
        assert_eq!(request.arguments().len(), 2);
        let job = request.job(9);
        assert_eq!(job["detail"], IDLE_DETAIL);
        assert_eq!(job["intent"], "");
        assert_eq!(job["tempo"], "blocked");
        assert_eq!(job["short"], "0c12c12c");
        assert_eq!(job["updatedAt"], 9);
    }

    /// chunk-2jcy6e18.js `u`: `path.relative(filter, directory)` must be neither absolute nor
    /// led by a `..` component; Windows compares without regard to case or separator.
    #[test]
    fn a_cwd_filter_keeps_its_folder_and_the_folders_below_it() {
        let ws = r"D:\run\ws";
        assert!(within(ws, ws));
        assert!(within(r"D:\run", ws), "the parent");
        assert!(within(r"D:\", ws), "the drive's root");
        assert!(within(r"d:\RUN\WS", ws), "another letter case");
        assert!(
            within("D:/run/ws/", ws),
            "forward slashes and a trailing one"
        );
        assert!(within(r"D:\run\.\ws\sub\..", ws), "dots resolved");
        assert!(
            !within(r"D:\run\ws\sub", ws),
            "a folder inside the Workspace"
        );
        assert!(
            !within(r"D:\run\ws-sib", ws),
            "a sibling with the same start"
        );
        assert!(!within(r"D:\other", ws), "an unrelated folder");
        assert!(
            !within(r"C:\", ws),
            "another drive: an absolute relative path"
        );
        assert!(
            !within(r"C:\run\ws", ws),
            "the same folders on another drive"
        );
        assert!(
            within(ws, r"D:\run\ws\..x\y"),
            "a first component that only starts with two dots"
        );
        assert!(
            !within(ws, r"D:\run\ws\..\ws-sib"),
            "a directory that leaves"
        );
        let share = r"\\server\share\run";
        assert!(within(r"\\SERVER\SHARE\run\", share));
        assert!(within(r"\\server\share", share));
        assert!(within(share, "//Server/share/run/sub/../child/"));
        assert!(!within(share, r"\\server\share\run\..\other"));
        assert!(!within(share, r"\\server\other\run"));
        assert!(!within(share, r"\\other\share\run"));
        assert!(!within(share, ws));
    }

    /// chunk-06334fgv.js `Fe`: the job folders named by 8 lowercase hexadecimal digits that start
    /// with the given text.
    #[test]
    fn stop_takes_every_job_whose_id_starts_with_the_text() {
        let shorts = [
            "0c12c12c", "0c12dead", "abcdef01", "ABCDEF02", "0c12c12", "notes",
        ];
        assert_eq!(matching(shorts, "0c12"), ["0c12c12c", "0c12dead"]);
        assert_eq!(matching(shorts, "0c12c12c"), ["0c12c12c"]);
        assert_eq!(matching(shorts, "abc"), ["abcdef01"]);
        assert!(matching(shorts, "ABCDEF02").is_empty());
        assert!(matching(shorts, "deadbeef").is_empty());
        assert!(matching(shorts, "0c12c12c-1111").is_empty());
    }

    /// chunk-fhsb242g.js `Fu` and the stop handler's write: an ended job whose tempo is not
    /// active is settled; a stopped job keeps its first terminal time and its other members.
    #[test]
    fn a_stopped_job_is_settled_and_keeps_its_record() {
        let job = launch(Some("Say hello.")).job(9);
        assert!(!settled(&job));
        let stopped = stopped(&job, 20);
        assert!(settled(&stopped));
        for (key, value) in [
            ("state", json!("stopped")),
            ("detail", json!("stopped")),
            ("tempo", json!("idle")),
            ("updatedAt", json!(20)),
            ("firstTerminalAt", json!(20)),
            ("lastTerminalAt", json!(20)),
            ("intent", json!("Say hello.")),
            ("createdAt", json!(7)),
        ] {
            assert_eq!(stopped[key], value, "{key}");
        }
        let again = super::stopped(&stopped, 30);
        assert_eq!(
            (&again["firstTerminalAt"], &again["lastTerminalAt"]),
            (&json!(20), &json!(30))
        );
        for (state, tempo, ended) in [
            ("done", "idle", true),
            ("failed", "idle", true),
            ("stopped", "active", false),
            ("working", "idle", false),
            ("crashed", "idle", false),
        ] {
            let job = json!({"state": state, "tempo": tempo});
            assert_eq!(settled(&job), ended, "{job}");
        }
    }

    const ID: &str = "0c12c12c-1111-4222-8333-c12c12c00001";
    const WS: &str = r"D:\run\ws";

    fn job(state: &str, tempo: &str) -> (String, Value) {
        let mut job = launch(Some("Say hello.")).job(1_000);
        job["cwd"] = WS.into();
        job["createdAt"] = 1_000.into();
        job["state"] = state.into();
        job["tempo"] = tempo.into();
        ("0c12c12c".to_owned(), job)
    }

    fn bg(pid: u32, status: &str) -> Value {
        json!({"pid": pid, "sessionId": ID, "cwd": WS, "startedAt": 1_500, "kind": "bg",
            "jobId": "0c12c12c", "name": "Say hello.", "status": status})
    }

    fn live(shorts: &[&str]) -> BTreeSet<String> {
        shorts.iter().map(|short| (*short).to_owned()).collect()
    }

    fn text(entries: &[Value]) -> String {
        serde_json::to_string(entries).unwrap()
    }

    /// agents-list-piped.json `expected.running`: a running job with its Session's registration
    /// lists the Session's pid, start, status and name, in the recorded member order.
    #[test]
    fn a_running_job_lists_its_sessions_registration() {
        let jobs = [job("working", "active")];
        let listed = listed(
            &jobs,
            &[bg(41, "busy")],
            &live(&["0c12c12c"]),
            None,
            false,
            9_000,
        );
        assert_eq!(
            text(&listed),
            format!(
                r#"[{{"pid":41,"id":"0c12c12c","cwd":{ws},"kind":"background","startedAt":1500,"sessionId":"{ID}","name":"Say hello.","status":"busy","state":"working"}}]"#,
                ws = json!(WS)
            )
        );
        let idle = super::listed(&jobs, &[bg(41, "idle")], &live(&[]), None, true, 9_000);
        assert_eq!(
            (&idle[0]["status"], &idle[0]["state"]),
            (&json!("idle"), &json!("working"))
        );
    }

    /// agents-list-piped.json `expected.stopped` and `expected.exitedOnItsOwn`: without a
    /// registration a job has no pid and no status and starts at its creation; a stopped one is
    /// listed only with --all, one a worker still holds stays working.
    #[test]
    fn a_job_without_a_session_lists_its_own_record() {
        let stopped = [job("stopped", "idle")];
        assert!(listed(&stopped, &[], &live(&[]), None, false, 9_000).is_empty());
        assert_eq!(
            text(&listed(&stopped, &[], &live(&[]), None, true, 9_000)),
            format!(
                r#"[{{"id":"0c12c12c","cwd":{ws},"kind":"background","startedAt":1000,"sessionId":"{ID}","name":"Say hello.","state":"stopped"}}]"#,
                ws = json!(WS)
            )
        );
        let held = [job("working", "active")];
        for all in [false, true] {
            let listed = listed(&held, &[], &live(&["0c12c12c"]), None, all, 9_000);
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0]["state"], "working");
            assert!(listed[0].get("pid").is_none() && listed[0].get("status").is_none());
        }
    }

    /// chunk-fhsb242g.js `KLn`: a job no worker holds, five seconds or more after its creation,
    /// is read as failed; a younger one is still starting.
    #[test]
    fn a_job_nobody_holds_is_read_as_failed_after_five_seconds() {
        let jobs = [job("working", "active")];
        let at = |now| listed(&jobs, &[], &live(&[]), None, true, now);
        assert_eq!(at(5_999)[0]["state"], "working");
        assert_eq!(at(6_000)[0]["state"], "failed");
        assert!(listed(&jobs, &[], &live(&[]), None, false, 6_000).is_empty());
    }

    /// agents-list-piped.json `expected.idleWithoutPrompt` and chunk-2jcy6e18.js `A` and
    /// `waitingFor`: a blocked job or a waiting Session is blocked; a waiting Session lists what
    /// it waits for.
    #[test]
    fn a_blocked_job_or_a_waiting_session_is_blocked() {
        let jobs = [job("working", "blocked")];
        let listed = listed(&jobs, &[bg(41, "idle")], &live(&[]), None, false, 9_000);
        assert_eq!(
            (&listed[0]["status"], &listed[0]["state"]),
            (&json!("idle"), &json!("blocked"))
        );
        let mut waiting = bg(41, "waiting");
        waiting["waitingFor"] = "permission".into();
        let jobs = [job("working", "active")];
        let listed = super::listed(&jobs, &[waiting], &live(&[]), None, false, 9_000);
        assert_eq!(listed[0]["status"], "waiting");
        assert_eq!(listed[0]["waitingFor"], "permission");
        assert_eq!(listed[0]["state"], "blocked");
        let other = super::listed(&jobs, &[bg(41, "starting")], &live(&[]), None, false, 9_000);
        assert_eq!(other[0]["status"], "busy");
    }

    /// chunk-2jcy6e18.js, the second loop: a registration that belongs to no job is listed with
    /// its kind, unless it is parked, of another kind, or its process is a job's Session.
    #[test]
    fn a_session_without_a_job_is_listed_by_its_registration() {
        let interactive = json!({"pid": 7, "sessionId": ID, "cwd": WS, "startedAt": 500,
            "kind": "interactive", "status": "idle"});
        let listed = listed(
            &[],
            std::slice::from_ref(&interactive),
            &live(&[]),
            None,
            false,
            9_000,
        );
        assert_eq!(
            text(&listed),
            format!(
                r#"[{{"pid":7,"cwd":{ws},"kind":"interactive","startedAt":500,"sessionId":"{ID}","status":"idle"}}]"#,
                ws = json!(WS)
            )
        );
        let mut parked = interactive.clone();
        parked["parkedJobId"] = "0c12c12c".into();
        let mut daemon = interactive.clone();
        daemon["kind"] = "daemon".into();
        let mut unjobbed = bg(8, "idle");
        unjobbed.as_object_mut().unwrap().remove("jobId");
        let mut twin = interactive.clone();
        twin["pid"] = 41.into();
        let jobs = [job("working", "active")];
        let listed = super::listed(
            &jobs,
            &[bg(41, "idle"), parked, daemon, unjobbed, twin],
            &live(&[]),
            None,
            false,
            9_000,
        );
        let kinds: Vec<_> = listed
            .iter()
            .map(|entry| (&entry["pid"], &entry["kind"]))
            .collect();
        assert_eq!(
            kinds,
            [
                (&json!(41), &json!("background")),
                (&json!(8), &json!("background"))
            ]
        );
        assert!(listed[1].get("id").is_none());
    }

    /// chunk-2jcy6e18.js: entries sorted by `startedAt`, names with their whitespace folded and
    /// left out when empty, and the --cwd filter applied to jobs and registrations alike.
    #[test]
    fn a_listing_is_filtered_sorted_and_named() {
        let interactive = json!({"pid": 7, "sessionId": ID, "cwd": r"D:\run\other",
            "startedAt": 2_000, "kind": "interactive", "name": " my\n  session\t", "status": "busy"});
        let mut jobs = vec![job("working", "active")];
        jobs[0].1["intent"] = "".into();
        let listed = listed(
            &jobs,
            std::slice::from_ref(&interactive),
            &live(&["0c12c12c"]),
            None,
            false,
            9_000,
        );
        assert_eq!(listed[0]["startedAt"], 1_000);
        assert!(listed[0].get("name").is_none());
        assert_eq!(listed[1]["name"], "my session");
        let filtered = super::listed(
            &jobs,
            &[interactive],
            &live(&["0c12c12c"]),
            Some(r"D:\run\ws"),
            false,
            9_000,
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0]["id"], "0c12c12c");
        assert!(super::listed(
            &jobs,
            &[],
            &live(&["0c12c12c"]),
            Some(r"D:\run\ws-sib"),
            true,
            9_000
        )
        .is_empty());
    }

    #[test]
    fn a_request_whose_short_id_is_not_its_sessions_is_refused() {
        let mut value = launch(Some("x")).to_json();
        value["short"] = "deadbeef".into();
        assert!(Launch::from_json(&value).is_err());
        let mut value = launch(Some("x")).to_json();
        value["sessionId"] = "0C12C12C-1111-4222-8333-C12C12C00001".into();
        assert!(Launch::from_json(&value).is_err());
    }

    fn named(short: &str, name: Option<&str>, intent: &str, state: &str) -> (String, Value) {
        let mut job = launch(Some(intent)).job(1_000);
        job["short"] = short.into();
        job["name"] = name.into();
        job["state"] = state.into();
        job["tempo"] = "idle".into();
        (short.to_owned(), job)
    }

    fn found(short: &str, named: Option<&str>) -> Lookup {
        Lookup::Found {
            short: short.to_owned(),
            named: named.map(str::to_owned),
        }
    }

    const NO_MATCH: &str =
        "No session matching '{text}'. Run 'ryuzi agents' to list running sessions.\n";

    /// chunk-06334fgv.js `Fe`: one id that starts with the text wins; a text that can start an id
    /// is never read as a name, which a shorter one is told; nothing, or more than one id, is
    /// refused with the recorded words (attach-120x40.json `negativePaths[0]`,
    /// attach-failed-and-draft-120x40.json `launches[0].steps[0]`).
    #[test]
    fn an_id_or_its_start_selects_one_job() {
        let jobs = [
            named("0c12c12c", None, "Say hello.", "working"),
            named("0c12dead", None, "Other.", "working"),
        ];
        let look = |text: &str| lookup(&jobs, text, true, false, "ryuzi");
        assert_eq!(look("0c12c"), found("0c12c12c", None));
        assert_eq!(look("0c12d"), found("0c12dead", None));
        assert_eq!(
            look("0c12"),
            Lookup::Refused("'0c12' matches more than one session: 0c12c12c, 0c12dead\n".into())
        );
        for text in ["abc12345", "00000000-0000-4000-8000-000000000036"] {
            assert_eq!(
                look(text),
                Lookup::Refused(NO_MATCH.replace("{text}", text)),
                "{text}"
            );
        }
        assert_eq!(
            look("beef"),
            Lookup::Refused(
                NO_MATCH.replace("{text}", "beef")
                    + "Text that can be the start of an id is not read as a name. Use more of the name.\n"
            )
        );
    }

    /// logs-piped.json `expected.byName`, `wordOfThePrompt` and `twoWords`: a word of the name
    /// selects the job with its id and name; a word only of its task text lists it; a name
    /// must be the only argument.
    #[test]
    fn a_word_of_a_name_selects_a_job_and_task_text_lists_it() {
        let unnamed = [named("0c12c12c", None, "Say hello.", "working")];
        let look = |jobs: &[(String, Value)], text: &str, extra: bool| {
            lookup(jobs, text, true, extra, "ryuzi")
        };
        assert_eq!(
            look(&unnamed, "greeting", false),
            Lookup::Refused(NO_MATCH.replace("{text}", "greeting"))
        );
        let listed = |name: &str| {
            format!(
                "No session name matches 'hello'.\nThe task text of 1 session has it:\n  0c12c12c  {name}\nUse the id, or a session name.\n"
            )
        };
        assert_eq!(
            look(&unnamed, "hello", false),
            Lookup::Refused(listed("Say hello."))
        );
        let jobs = [named(
            "0c12c12c",
            Some("c12 probe greeting"),
            "Say hello.",
            "working",
        )];
        assert_eq!(
            look(&jobs, "Greeting", false),
            found("0c12c12c", Some("Session 0c12c12c · c12 probe greeting\n"))
        );
        assert_eq!(
            look(&jobs, "c12 probe greeting", false),
            found("0c12c12c", Some("Session 0c12c12c · c12 probe greeting\n"))
        );
        assert_eq!(
            look(&jobs, "hello", false),
            Lookup::Refused(listed("c12 probe greeting"))
        );
        assert_eq!(
            look(&jobs, "probe", true),
            Lookup::Refused(
                NO_MATCH.replace("{text}", "probe")
                    + "A name must be the only argument. Put a name with spaces in quotes.\n"
            )
        );
    }

    /// chunk-06334fgv.js `Fe`: a name shared by two jobs lists both, with the task-text matches
    /// marked; a name match over finished task-text matches selects it and names them.
    #[test]
    fn several_matches_are_listed_and_finished_task_text_is_named() {
        let jobs = [
            named("0c12c12c", Some("probe one"), "x", "working"),
            named("0c12dead", Some("probe two"), "x", "working"),
            named("abcdef01", None, "a probe task", "working"),
        ];
        assert_eq!(
            lookup(&jobs, "probe", true, false, "ryuzi"),
            Lookup::Refused(
                "3 sessions match 'probe':\n  0c12c12c  probe one\n  0c12dead  probe two\n  abcdef01  a probe task  (task text)\nUse more of the name, or the id.\n"
                    .into()
            )
        );
        let jobs = [
            named("0c12c12c", Some("probe one"), "x", "working"),
            named("abcdef01", None, "a probe task", "stopped"),
        ];
        assert_eq!(
            lookup(&jobs, "probe", true, false, "ryuzi"),
            found(
                "0c12c12c",
                Some("Session 0c12c12c · probe one\nThe task text of 1 finished session has 'probe' too:\n  abcdef01  a probe task\n")
            )
        );
    }

    /// chunk-dmyq58fg.js `onExit` and `scheduleRespawn`: status 0 ends the Session and another
    /// restarts it. A worker that never registered is restarted only when it is the first and
    /// printed nothing; three in a row within 5 s of their start, or the twentieth, give the
    /// Session up, and one that ran for 300 s counts its attempts anew.
    #[test]
    fn a_crashed_worker_is_restarted_until_the_recorded_limits() {
        let crash = |registered, printed: bool, ran| Ending {
            code: 0xC0DE,
            registered,
            printed: printed.then(|| "Error: no such model".to_owned()),
            ran,
        };
        let long = Duration::from_secs(60);
        let soon = Duration::from_millis(4_999);
        let restart = || After::Restart("exit 222".into());
        let given_up = |why: &str| After::GiveUp(why.into());

        let mut attempts = Attempts::default();
        assert_eq!(attempts.attempt(), 1);
        let clean = Ending {
            code: 0,
            registered: true,
            printed: None,
            ran: soon,
        };
        assert_eq!(attempts.ended(clean), After::Over);
        assert_eq!(attempts.ended(crash(true, true, long)), restart());
        assert_eq!(attempts.attempt(), 2);

        let mut attempts = Attempts::default();
        assert_eq!(attempts.ended(crash(false, false, long)), restart());
        assert_eq!(
            attempts.ended(crash(false, false, long)),
            given_up("exit 222 before init")
        );
        assert_eq!(
            Attempts::default().ended(crash(false, true, long)),
            given_up("exit 222 before init \u{2014} Error: no such model")
        );

        let mut attempts = Attempts::default();
        let mut ran = |ran| attempts.ended(crash(true, true, ran));
        assert_eq!(ran(soon), restart());
        assert_eq!(ran(soon), restart());
        assert_eq!(ran(Duration::from_secs(5)), restart(), "breaks the row");
        assert_eq!(ran(soon), restart());
        assert_eq!(ran(soon), restart());
        assert_eq!(ran(soon), given_up("exit 222 within 5s of spawn \u{d7}3"));

        let twentieth = || {
            let mut attempts = Attempts::default();
            for attempt in 2..=20 {
                assert_eq!(attempts.ended(crash(true, true, long)), restart());
                assert_eq!(attempts.attempt(), attempt);
            }
            attempts
        };
        let almost = Duration::from_millis(299_999);
        assert_eq!(
            twentieth().ended(crash(true, true, almost)),
            given_up("exit 222")
        );
        // A replacement that does not start counts as an attempt too.
        assert_eq!(twentieth().again("no pipe".into()), given_up("no pipe"));
        let mut attempts = Attempts::default();
        assert_eq!(
            attempts.again("no pipe".into()),
            After::Restart("no pipe".into())
        );
        assert_eq!(attempts.attempt(), 2);
        let mut attempts = twentieth();
        let settled = Duration::from_secs(300);
        assert_eq!(attempts.ended(crash(true, true, settled)), restart());
        assert_eq!(attempts.attempt(), 2);
    }

    #[test]
    fn an_exit_status_keeps_its_low_byte_and_stays_a_failure() {
        for (code, byte) in [
            (0, 0),
            (1, 1),
            (0xC0DE, 222),
            (0x100, 1),
            (0xC000_013A, 0x3A),
        ] {
            assert_eq!(exit_byte(code), byte, "{code:#x}");
        }
    }

    /// agents-list-piped.json `expected.afterRestart.jobStates`; the record of a job that waits
    /// for its first prompt is left as it is (chunk-ff125bag.js `ct`), and one given up is
    /// settled as failed with why.
    #[test]
    fn a_crashed_job_goes_through_its_restart_and_ends_failed_when_given_up() {
        let stages = [
            (
                Restarting::Crashed("exit 222"),
                "crashed",
                "exit 222; respawning",
                "idle",
            ),
            (Restarting::Resuming, "resuming", "", "active"),
            (Restarting::Running, "running", "", "idle"),
        ];
        let mut job = launch(Some("Say hello.")).job(9);
        let waiting = launch(None).job(9);
        for (stage, state, detail, tempo) in stages {
            job = restarting(&job, stage, 20);
            assert_eq!(
                (&job["state"], &job["detail"], &job["tempo"]),
                (&json!(state), &json!(detail), &json!(tempo)),
                "{stage:?}"
            );
            assert_eq!(job["updatedAt"], 20);
            assert_eq!(job["intent"], "Say hello.");
            assert!(!settled(&job));
            assert_eq!(restarting(&waiting, stage, 20), waiting, "{stage:?}");
        }
        let job = restarting(&launch(Some("x")).job(9), Restarting::Resuming, 20);
        let failed = failed(&job, "exit 222 before init", 30);
        assert!(settled(&failed));
        for (key, value) in [
            ("state", json!("failed")),
            ("detail", json!("exit 222 before init")),
            ("tempo", json!("idle")),
            ("firstTerminalAt", json!(30)),
            ("lastTerminalAt", json!(30)),
        ] {
            assert_eq!(failed[key], value, "{key}");
        }
    }

    /// chunk-ff125bag.js `ct`: a restart changes nothing on the job of a Session that said it is
    /// done, has failed or waits for its user, and each stage follows only the one before it. A
    /// Session that is done stays so when it is given up, unless its Workspace is no longer
    /// trusted; one that failed takes the reason.
    #[test]
    fn a_restart_keeps_what_the_session_said_of_its_job() {
        let stages = [
            Restarting::Crashed("exit 222"),
            Restarting::Resuming,
            Restarting::Running,
        ];
        let said = |state: &str, tempo: &str| {
            let mut job = launch(Some("Say hello.")).job(9);
            job["state"] = state.into();
            job["tempo"] = tempo.into();
            job
        };
        for job in [
            said("done", "idle"),
            said("failed", "idle"),
            said("blocked", "active"),
            said("blocked", "blocked"),
        ] {
            for stage in stages {
                assert_eq!(restarting(&job, stage, 20), job, "{stage:?}");
            }
        }
        let working = said("working", "active");
        for stage in &stages[1..] {
            assert_eq!(restarting(&working, *stage, 20), working, "{stage:?}");
        }
        let done = said("done", "idle");
        assert_eq!(failed(&done, "exit 1", 30), done);
        assert_eq!(failed(&done, UNTRUSTED, 30)["state"], "failed");
        assert_eq!(
            failed(&said("failed", "idle"), "exit 1", 30)["detail"],
            "exit 1"
        );
    }

    /// chunk-06334fgv.js `Dt`: why a job failed, on one line of 200 characters at most; another
    /// job has not failed.
    #[test]
    fn a_failed_job_tells_why_on_one_line() {
        let job = launch(Some("x")).job(9);
        assert_eq!(failure(&job), None);
        assert_eq!(failure(&stopped(&job, 20)), None);
        let why = |detail: &str| failure(&failed(&job, detail, 20));
        assert_eq!(
            why("exit 1\r\n\x1b[2m before  init "),
            Some("exit 1 before init".into())
        );
        assert_eq!(why(""), Some(String::new()));
        assert_eq!(why(&"\u{e9}".repeat(200)), Some("\u{e9}".repeat(200)));
        assert_eq!(
            why(&"\u{e9}".repeat(201)),
            Some("\u{e9}".repeat(199) + "\u{2026}")
        );
    }

    /// chunk-dmyq58fg.js `gt`: a journaled Session is resumed, with its permission mode and
    /// nothing submitted again; one without a journal starts as it was launched, without asking
    /// again for a worktree it made already.
    #[test]
    fn a_restart_resumes_a_journaled_session_and_repeats_an_unwritten_one() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let mut request = launch(Some("Say hello."));
        assert_eq!(request.restart_arguments(true, false), ["--resume", id]);
        assert_eq!(request.restart_arguments(false, false), request.arguments());
        request.options = ["-w", "c12wt", "--permission-mode", "default"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            request.restart_arguments(true, true),
            ["--resume", id, "--permission-mode", "default"]
        );
        assert_eq!(request.restart_arguments(false, false), request.arguments());
        assert_eq!(
            request.restart_arguments(false, true),
            [
                "--session-id",
                id,
                "--permission-mode",
                "default",
                "Say hello."
            ]
        );
    }

    /// The worktree of `-w` lies under the `.ryuzi\worktrees` of the Workspace or of a folder
    /// above it (ADR 0087); no other folder a job names is run in.
    #[test]
    fn a_restart_runs_in_the_worktree_the_session_made() {
        let path = r"D:\run\repo\.ryuzi\worktrees\c12wt";
        let job = json!({"worktreePath": path});
        for workspace in [r"D:\run\repo", r"D:\run\repo\sub\folder"] {
            assert_eq!(worktree(&job, workspace), Some(path), "{workspace}");
        }
        assert_eq!(worktree(&job, r"D:\run\other"), None);
        assert_eq!(worktree(&json!({}), r"D:\run\repo"), None);
        for other in [
            r"D:\run\repo\sub",
            r"D:\elsewhere",
            r"D:\run\repo\.ryuzi\worktrees\..\..\..\elsewhere",
        ] {
            let job = json!({"worktreePath": other});
            assert_eq!(worktree(&job, r"D:\run\repo"), None, "{other}");
        }
    }

    /// A woken job works again, idle at its prompt, with its record otherwise kept.
    #[test]
    fn a_woken_job_works_again() {
        let job = stopped(&launch(Some("Say hello.")).job(9), 20);
        let woken = woken(&job, 30);
        assert!(!settled(&woken));
        assert_eq!(woken["state"], "working");
        assert_eq!(woken["tempo"], "idle");
        assert_eq!(woken["updatedAt"], 30);
        assert_eq!(woken["intent"], "Say hello.");
        assert_eq!(woken["lastTerminalAt"], 20);
    }
}
