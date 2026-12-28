//! ListAgents, SendMessage and /list-agents: the sub-agents of the conversation a message can
//! reach, the Session's own name, and the checks and the lookup of a message's recipient
//! (F12 R18, R19; fixtures/background/list-agents-and-send-message-120x40.json,
//! list-agents-command-120x40.json and list-agents-command-print.json; the comparator's
//! chunk-k56wtb0k.js, chunk-wyfs82a7.js `Mna` and `gxc`, and chunk-nkgzbsyw.js).
//!
//! A send looks for its recipient in this order: the team ([`super::team`]) and then the
//! sub-agents of the conversation by the exact name or ID, both again by it in another spelling
//! ([`Actions::team_first`]), then a name the conversation holds and cannot deliver to, which is
//! refused, and only then the other Sessions of this machine, which are [`local`]'s (R20).
//!
//! A message the main conversation sends to a sub-agent that runs waits in that sub-agent's
//! [`Inbox`] for its next tool round (fixtures/background/send-message-delivery-print.json and
//! send-message-delivery-120x40.json; chunk-nkgzbsyw.js `agent-live` and chunk-apeq4vjx.js
//! `jDe`). In the interactive shell the send also moves the sub-agent's running command to the
//! background, so that the round comes sooner (chunk-nkgzbsyw.js `Fs`), and while the message
//! waits, one that runs later. A sub-agent that has ended, or whose run ends with a message still
//! waiting, is resumed with it (`agent::resume`; fixtures/background/agent-resume-print.json and
//! agent-resume-120x40.json).
//!
//! A sub-agent's message to another, to the one that started it or to itself goes the same way,
//! framed as an agent's. One to `main` waits in the main conversation's inbox for its next tool
//! round, or starts a Turn of its own ([`agents`];
//! fixtures/background/sub-agent-messages-print.json and sub-agent-messages-120x40.json).
mod agents;
mod local;

pub(super) use agents::Sent;
pub use local::{sessions, Own, Peers, SharedPeers};

use super::agent::{Kept, Scope, WINDING_DOWN};
use super::team::{self, Sender as From};
use super::{
    bash, Actions, Cancel, Effects, Entrypoint, Grant, Notification, Report, ToolResult, ToolSpec,
    ToolUse,
};
use crate::domain::cross_session::{bracketed, same_name, Class, PeerSession};
use crate::domain::peer;
use crate::domain::turn::is_blank;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// ListAgents, offered directly to the main conversation alone (list-agents-command-120x40.json,
/// expected.definitions and expected.requests).
pub const LIST: ToolSpec = ToolSpec {
    name: "ListAgents",
    description: "Lists the agents a message from you can reach with SendMessage: the \
                  sub-agents of this session, each with its name and ref or its agent ID, its \
                  type, its state and how long ago it started, and the other Ryuzi sessions on \
                  this machine, each with its name and ref, its kind, its state and how long \
                  ago it started. The listing begins with this session's own name and ref, \
                  which other sessions use for it.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"channel":{"description":"Not used in this build: leave it out.","type":"string","maxLength":256},"q":{"description":"Not used in this build: leave it out.","type":"string","maxLength":256},"cursor":{"description":"The cursor a long listing ended with, to list its next page. Leave it out to list from the start.","type":"string","maxLength":256}},"additionalProperties":false}"#,
};

/// SendMessage's description, which its form with agent teams on goes on from: `by_agent`, a
/// sub-agent's, which names the main conversation too.
macro_rules! send_description {
    () => {
        send_description!(@ "")
    };
    (by_agent) => {
        send_description!(@ "main for the main conversation, ")
    };
    (@ $main:literal) => {
        concat!(
            "Sends a message to another agent, or to another Ryuzi session on this \
             machine. When you mean to tell, ask or answer one, use this tool: your plain \
             text reaches no other agent. Name the recipient in to: an agent ID from a \
             background agent's launch result, a name ListAgents shows, with its ref as \
             in name [ref] when the name alone is not enough, ",
            $main,
            "or, to answer a message another session sent, the from address in its wrapper. \
             That session holds or refuses a message as its permission mode and settings say; \
             never ask it to do what this session may not. Call ListAgents to see who you can \
             message. Do not wait or poll for an answer: a reply, if one comes, arrives later \
             as a message of its own."
        )
    };
}

/// SendMessage, a deferred tool (list-agents-and-send-message-120x40.json,
/// expected.definitions.SendMessage, with the constraints in list-agents-command-120x40.json).
pub const SEND: ToolSpec = ToolSpec {
    name: "SendMessage",
    description: send_description!(),
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"to":{"description":"The recipient: an agent ID, a name as ListAgents shows it, or the from address of a received message","type":"string","allOf":[{"pattern":"^[^\\n\\r]*$"},{"pattern":"^[\\s\\S]{0,300}$"}]},"summary":{"description":"A short preview of the message, in a few words","type":"string","maxLength":200},"message":{"description":"What to send","default":"","type":"string"},"notify_when_idle":{"description":"Ask to be told when the recipient, a session on this machine, next goes idle. Sub-agents do not take it","type":"boolean"}},"required":["to","message"],"additionalProperties":false}"#,
};

/// SendMessage as it is offered: `teamed`, with agent teams on, and `by_agent`, to a sub-agent.
pub(super) fn send_spec(teamed: bool, by_agent: bool) -> ToolSpec {
    match (teamed, by_agent) {
        (false, false) => SEND,
        (false, true) => ToolSpec {
            description: send_description!(by_agent),
            ..SEND
        },
        (true, false) => protocol::SEND_TEAMED,
        (true, true) => protocol::SEND_TEAMED_BY_AGENT,
    }
}

mod protocol;
pub(super) use protocol::Protocol;

/// Whether `name` is ListAgents or SendMessage.
pub fn is_tool(name: &str) -> bool {
    name == LIST.name || name == SEND.name
}

/// How a recipient is compared with a name or an agent ID: [`exact`] or [`same_name`].
pub(super) type Spelling = fn(&str, &str) -> bool;

/// Whether `to` is `name` as it is written.
pub(super) fn exact(to: &str, name: &str) -> bool {
    to == name
}

/// How often a message that waits looks for a command to move (chunk-debmregp.js `te`).
const LOOK: Duration = Duration::from_secs(1);

/// The name of the main conversation as a recipient, which no sub-agent takes.
pub const MAIN: &str = "main";

/// A sub-agent's state as a listing names it (the comparator's task statuses).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    /// A teammate that waits for mail.
    Idle,
    Completed,
    Failed,
    /// Stopped before its end: by TaskStop, the background panel or a budget.
    Killed,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Status::Running => "running",
            Status::Idle => "idle",
            Status::Completed => "completed",
            Status::Failed => "failed",
            Status::Killed => "killed",
        }
    }
}

/// What a sub-agent and the agents that message it share: the messages that no tool round of it
/// has taken yet, how its run stands, its running command that a message may move to the
/// background, and what its ended run left for a message to resume it. Every clone is the same
/// inbox. The main conversation's holds messages alone.
#[derive(Debug, Default, Clone)]
pub struct Inbox(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    mail: Mutex<Mail>,
    /// Signalled when a run ends.
    ended: Condvar,
}

#[derive(Debug, Default)]
struct Mail {
    waiting: Vec<Sent>,
    /// The ends of the runs its messages started, for its next tool round.
    ends: Vec<Notification>,
    /// How its run stands, once it was started.
    run: Option<Run>,
    /// How that run ended, before its end was taken up.
    past: Option<Status>,
    /// The sub-agent's Bash call that runs now and that a message may move.
    movable: Option<String>,
    /// The call a message asked to move.
    moving: Option<String>,
    /// The sub-agent's run has ended.
    closed: bool,
    /// A message came after that end, before the main conversation took the end up.
    late: bool,
    /// The person stopped it: it is not resumed.
    stopped_by_person: bool,
    /// What its ended run left for a message to resume it.
    kept: Option<Box<Kept>>,
}

impl Mail {
    /// Whether the sub-agent takes nothing more: its run ended or was stopped.
    fn over(&self) -> bool {
        self.closed || self.run.is_some_and(|run| run.status != Status::Running)
    }

    /// Whether a run that ended as `was` goes on with a message that waits: a completed one does,
    /// and a failed one with a message that came once it had ended; none does that the person
    /// stopped.
    fn goes_on(&self, was: Status) -> bool {
        let on = match was {
            Status::Completed => true,
            Status::Failed => self.late,
            Status::Running | Status::Idle | Status::Killed => false,
        };
        on && !self.stopped_by_person && !self.waiting.is_empty()
    }
}

/// How a sub-agent's run stands: its number among the sub-agent's runs, its state, when it started
/// and ended, and whether ListAgents and /list-agents show it.
#[derive(Debug, Clone, Copy)]
struct Run {
    number: usize,
    status: Status,
    started: Instant,
    ended: Option<Instant>,
    shown: bool,
}

impl Run {
    /// A message starts the next run, from the state given: every other one waits for that run.
    fn claim(&mut self) -> Status {
        self.number += 1;
        std::mem::replace(&mut self.status, Status::Running)
    }
}

impl PartialEq for Inbox {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Inbox {}

impl Inbox {
    fn mail(&self) -> MutexGuard<'_, Mail> {
        self.0.mail.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many messages wait for the sub-agent's next tool round.
    pub fn waiting(&self) -> usize {
        self.mail().waiting.len()
    }

    /// The sub-agent's first run started, which no listing shows yet.
    pub(super) fn begin(&self, started: Instant) {
        self.mail().run = Some(Run {
            number: 0,
            status: Status::Running,
            started,
            ended: None,
            shown: false,
        });
    }

    /// The listings show the sub-agent from now on.
    pub(super) fn show(&self) {
        if let Some(run) = &mut self.mail().run {
            run.shown = true;
        }
    }

    /// How the sub-agent's run stands, once it was started.
    pub(super) fn status(&self) -> Option<Status> {
        self.mail().run.map(|run| run.status)
    }

    /// The sub-agent's run `number` ended as `status`, which its own thread says before the end is
    /// taken up: a message resumes the sub-agent from now on, unless another waits already.
    /// Whether the run goes on with that one.
    pub(in crate::application) fn ended(&self, number: usize, status: Status) -> bool {
        let mut mail = self.mail();
        let runs = |run: Run| run.number == number && run.status == Status::Running;
        if !mail.run.is_some_and(runs) {
            return false;
        }
        mail.past = Some(status);
        mail.goes_on(status)
    }

    /// Whether its run ended and nobody took that up yet.
    #[cfg(test)]
    pub fn past(&self) -> bool {
        self.mail().past.is_some()
    }

    /// The end of the sub-agent's run `number` was taken up, or nobody is left to take it up. A
    /// run that a message started since goes on.
    pub(super) fn finish(&self, number: usize, status: Status) {
        let mut mail = self.mail();
        let Some(run) = (mail.run.as_mut()).filter(|run| run.number == number) else {
            return;
        };
        run.status = status;
        run.ended = Some(Instant::now());
        mail.past = None;
    }

    /// It as one that ended this long ago.
    #[cfg(test)]
    pub(super) fn ended_for(&self, since: Duration) {
        let ended = Instant::now().checked_sub(since);
        self.mail().run.as_mut().expect("a run").ended = ended;
    }

    /// Keeps `message` for the next tool round or, when the run ends first, for the run that
    /// resumes it. Once its run ended with no message left, the sub-agent is the sender's to
    /// resume, from the state given, and other messages wait for that run from here on: none is
    /// given of one that the person stopped, which no message resumes.
    fn leave(&self, message: &Sent) -> Result<(), Option<Status>> {
        let mut mail = self.mail();
        if mail.stopped_by_person {
            return Err(None);
        }
        let past = mail.past.filter(|_| mail.waiting.is_empty());
        if let Some(run) = &mut mail.run {
            let taken_up = run.status != Status::Running;
            if taken_up || past.is_some() {
                let was = run.claim();
                mail.past = None;
                return Err(Some(past.unwrap_or(was)));
            }
        }
        mail.late |= mail.closed;
        mail.waiting.push(message.clone());
        Ok(())
    }

    /// The sub-agent stays in the state `was`, since it could not be resumed.
    pub(super) fn stays(&self, was: Status) {
        if let Some(run) = &mut self.mail().run {
            run.status = was;
            run.ended.get_or_insert_with(Instant::now);
        }
    }

    /// The sub-agent's run ended.
    pub(super) fn close(&self) {
        self.mail().closed = true;
        self.0.ended.notify_all();
    }

    /// The sub-agent runs again from `started`, as the listings count it, which show it now: the
    /// number of that run, which a message claimed ([`Inbox::leave`], [`Inbox::goes_on`]).
    pub(super) fn reopen(&self, started: Instant) -> usize {
        let mut mail = self.mail();
        let number = mail.run.map_or(0, |run| run.number);
        mail.past = None;
        mail.closed = false;
        mail.late = false;
        mail.movable = None;
        mail.moving = None;
        mail.run = Some(Run {
            number,
            status: Status::Running,
            started,
            ended: None,
            shown: true,
        });
        number
    }

    /// Keeps the end `told` of a run this sub-agent's message started for its next tool round.
    /// Whether it still runs to take it.
    pub(super) fn tell(&self, told: &Notification) -> bool {
        let mut mail = self.mail();
        if !mail.over() {
            mail.ends.push(told.clone());
        }
        !mail.over()
    }

    /// Whether an end waits for its next tool round.
    pub(super) fn holds_ends(&self) -> bool {
        !self.mail().ends.is_empty()
    }

    /// The ends its tool round takes.
    pub(super) fn take_ends(&self) -> Vec<Notification> {
        std::mem::take(&mut self.mail().ends)
    }

    /// The ends that no tool round took before its run ended, or None while one still may.
    pub(super) fn left_ends(&self) -> Option<Vec<Notification>> {
        let mut mail = self.mail();
        (mail.over() || mail.ends.is_empty()).then(|| std::mem::take(&mut mail.ends))
    }

    /// Whether [`Inbox::left_ends`] has any to give.
    pub(super) fn leaves_ends(&self) -> bool {
        let mail = self.mail();
        mail.over() && !mail.ends.is_empty()
    }

    /// The person stopped the sub-agent: what waits is not delivered, and no message resumes it
    /// (agent-resume-120x40.json, t-userstop).
    pub fn stop_by_person(&self) {
        let mut mail = self.mail();
        mail.stopped_by_person = true;
        mail.waiting.clear();
    }

    pub fn stopped_by_person(&self) -> bool {
        self.mail().stopped_by_person
    }

    /// Takes the first message that waits, with which the sub-agent whose end was just taken up
    /// goes on ([`Mail::goes_on`]), and the state it ended in.
    pub(super) fn goes_on(&self) -> Option<(Sent, Status)> {
        let mut mail = self.mail();
        if !mail.goes_on(mail.run?.status) {
            return None;
        }
        let was = mail.run.as_mut()?.claim();
        Some((mail.waiting.remove(0), was))
    }

    /// Puts `message` back as the first that waits.
    pub(super) fn wait_on(&self, message: Sent) {
        self.mail().waiting.insert(0, message);
    }

    /// Drops the messages that waited for a run that was stopped.
    pub(super) fn discard_waiting(&self) {
        self.mail().waiting.clear();
    }

    /// Keeps what the ended run leaves for a message to resume the sub-agent.
    pub(super) fn keep(&self, kept: Box<Kept>) {
        self.mail().kept = Some(kept);
    }

    /// Whether the last run left something for a message to go on from.
    pub(super) fn keeps(&self) -> bool {
        self.mail().kept.is_some()
    }

    /// What the last run left, once it has ended: a stopped run is waited for, at most `wait`.
    pub(super) fn take_kept(&self, wait: Duration) -> Option<Box<Kept>> {
        let ended = (self.0.ended).wait_timeout_while(self.mail(), wait, |mail| !mail.closed);
        ended.unwrap_or_else(PoisonError::into_inner).0.kept.take()
    }

    /// The lines that name the worktree its last run, which was stopped, left. The run is waited
    /// for, at most `wait`.
    fn left_worktree(&self, wait: Duration) -> String {
        let ended = (self.0.ended).wait_timeout_while(self.mail(), wait, |mail| !mail.closed);
        let mail = ended.unwrap_or_else(PoisonError::into_inner).0;
        let kept = mail.kept.as_ref();
        kept.map_or_else(String::new, |kept| kept.worktree())
    }

    fn take(&self) -> Vec<Sent> {
        std::mem::take(&mut self.mail().waiting)
    }

    /// Runs the sub-agent's command of the Bash call `call` with `run`, which a message may move
    /// to the background through `cancel` meanwhile: one sent while it runs, or one that waits
    /// already, which looks for a command every second (chunk-debmregp.js `oZt`). What `run`
    /// gave, and whether a message asked to move the command.
    pub(super) fn while_running<R>(
        &self,
        call: &str,
        cancel: &Cancel,
        run: impl FnOnce() -> R,
    ) -> (R, bool) {
        self.mail().movable = Some(call.to_owned());
        let ran = thread::scope(|scope| {
            let (running, ended) = channel::<()>();
            scope.spawn(move || {
                while ended.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout) {
                    if self.waiting() > 0 {
                        self.move_command(cancel);
                    }
                }
            });
            let ran = run();
            drop(running);
            ran
        });
        let mut mail = self.mail();
        mail.movable = None;
        let moved = mail.moving.take().is_some_and(|moving| moving == call);
        (ran, moved)
    }

    /// Moves the command that runs to the background through the sub-agent's `cancel`, if one
    /// that may move has run for two seconds: whether it was asked to.
    fn move_command(&self, cancel: &Cancel) -> bool {
        let mut mail = self.mail();
        let Some(call) = mail.movable.clone() else {
            return false;
        };
        // The comparator can move a command once it shows its progress (chunk-apeq4vjx.js `ori`
        // after `Jnr`): a short one is left to end by itself.
        let shows = (cancel.foreground().as_ref())
            .is_some_and(|shell| shell.progress(Instant::now()).is_some());
        if !shows || !cancel.try_background(&call, bash::AfterMove::Continue) {
            return false;
        }
        mail.movable = None;
        mail.moving = Some(call);
        true
    }
}

/// A sub-agent of the conversation, kept from its launch on, after its end too, for listing and
/// lookup, or a teammate of its roster: its agent ID, the name its call gave, its type, when its
/// call started it, its state as it was looked up, the sub-agent that launched it, if one did, and
/// where messages to it wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: Option<String>,
    pub kind: String,
    pub started: Instant,
    pub status: Status,
    /// Whether it is a teammate, listed apart from the sub-agents.
    pub teammate: bool,
    parent: Option<String>,
    ended: Option<Instant>,
    inbox: Inbox,
    /// Whether ListAgents and /list-agents show it: one that runs within its call is there for
    /// messages alone until one resumes it.
    shown: bool,
    /// An observer, which takes no message.
    observer: bool,
}

impl Listed {
    /// The sub-agent `id` of type `kind` that the Agent `call`, made by the sub-agent `parent` if
    /// by one, launched at `started`, running, which takes its messages from `inbox`. No listing
    /// shows it yet ([`Inbox::show`]).
    pub(super) fn launched(
        call: &ToolUse,
        id: &str,
        kind: &str,
        parent: Option<String>,
        started: Instant,
        inbox: Inbox,
    ) -> Listed {
        inbox.begin(started);
        Listed {
            id: id.to_owned(),
            // `main` addresses the main conversation (chunk-g998fret.js `registerName`,
            // skipped for chunk-9pnpynvy.js `Lv`).
            name: call
                .text("name")
                .filter(|name| !name.is_empty() && *name != MAIN)
                .map(str::to_owned),
            kind: kind.to_owned(),
            started,
            status: Status::Running,
            teammate: false,
            parent,
            ended: None,
            inbox,
            shown: false,
            observer: false,
        }
    }

    /// The teammate `id` called `name`, for the lookup of names alone.
    pub(super) fn joined(id: &str, name: &str) -> Listed {
        Listed {
            id: id.to_owned(),
            name: Some(name.to_owned()),
            kind: String::new(),
            started: Instant::now(),
            status: Status::Running,
            teammate: true,
            parent: None,
            ended: None,
            inbox: Default::default(),
            shown: false,
            observer: false,
        }
    }

    /// It as its run stands now.
    pub(super) fn now(&self) -> Listed {
        let mut agent = self.clone();
        if let Some(run) = self.inbox.mail().run {
            (agent.status, agent.started) = (run.status, run.started);
            (agent.ended, agent.shown) = (run.ended, run.shown);
        }
        agent
    }

    /// Whether `to` is its agent ID or its name, compared by `is`.
    pub(super) fn called(&self, to: &str, is: Spelling) -> bool {
        is(to, &self.id) || (self.name.as_deref()).is_some_and(|name| is(to, name))
    }

    /// A teammate on the roster.
    fn teammate(member: team::Teammate) -> Listed {
        Listed {
            id: member.id,
            name: Some(member.name),
            kind: member.kind,
            started: member.started,
            status: match member.idle {
                true => Status::Idle,
                false => Status::Running,
            },
            teammate: true,
            parent: None,
            ended: None,
            // Its mail waits on the roster, not here.
            inbox: Default::default(),
            shown: true,
            observer: false,
        }
    }

    /// The observer `id` of type `kind` set up at `started`, running until it `ended`.
    pub(super) fn observer(
        id: &str,
        kind: &str,
        started: Instant,
        ended: Option<Instant>,
    ) -> Listed {
        Listed {
            id: id.to_owned(),
            name: None,
            kind: kind.to_owned(),
            started,
            status: match ended {
                Some(_) => Status::Completed,
                None => Status::Running,
            },
            teammate: false,
            parent: None,
            ended,
            inbox: Default::default(),
            shown: true,
            observer: true,
        }
    }

    #[cfg(test)]
    pub(super) fn inbox(&self) -> &Inbox {
        &self.inbox
    }

    /// Ordinary ended tasks leave the listings after 30 seconds (chunk-apeq4vjx.js EYr,
    /// chunk-s8tbmrxs.js yW and B). A message still resumes one (agent-resume-print.json,
    /// p-late).
    pub(super) fn retained(&self, now: Instant) -> bool {
        self.ended
            .is_none_or(|end| now.saturating_duration_since(end) < Duration::from_secs(30))
    }
}

/// The name other sessions use for this one and its ref: the workspace folder's name with two
/// hexadecimal characters, and six in brackets (list-agents-command-120x40.json, `{suffix}` and
/// `{short}`). A Session with an inbox takes them from its registration on the machine, as the
/// comparator does ([`local`]); one without, as a print run, uses the Session ID when available,
/// or a process seed for a standalone command with no journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub name: String,
    pub reference: String,
}

/// The Identity of this process in the workspace `root`.
pub fn identity(root: &Path) -> Identity {
    static SEED: OnceLock<String> = OnceLock::new();
    let seed = SEED.get_or_init(|| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        format!("{}:{nanos}", std::process::id())
    });
    session_identity(root, seed)
}

fn session_identity(root: &Path, seed: &str) -> Identity {
    let folder = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "session".to_owned());
    Identity {
        name: format!("{folder}-{}", &digest(&format!("name:{seed}"))[..2]),
        reference: digest(&format!("session:{seed}"))[..6].to_owned(),
    }
}

/// The first 16 hexadecimal digits of the SHA-256 of `text`, lowercase.
fn digest(text: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    digest.as_ref()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A named sub-agent's ref: the comparator's, from its agent ID (list-agents-command-120x40.json,
/// listResult.refForm; chunk-z91079e9.js `pin`).
fn reference(id: &str) -> String {
    digest(&format!("subagent:{id}"))[..6].to_owned()
}

/// An age as a listing gives it: its most significant unit, seconds rounded down below a
/// minute and to the nearest second above it (chunk-k1v8mcjf.js `Mn`, mostSignificantOnly).
fn age(elapsed: Duration) -> String {
    let ms = elapsed.as_millis();
    if ms < 60_000 {
        return format!("{}s", ms / 1000);
    }
    let (mut days, mut hours) = (ms / 86_400_000, ms % 86_400_000 / 3_600_000);
    let mut minutes = ms % 3_600_000 / 60_000;
    let seconds = (ms % 60_000 + 500) / 1000;
    if seconds == 60 {
        minutes += 1;
    }
    if minutes == 60 {
        minutes = 0;
        hours += 1;
    }
    if hours == 24 {
        hours = 0;
        days += 1;
    }
    match (days, hours, minutes) {
        (0, 0, 0) => format!("{}s", seconds % 60),
        (0, 0, minutes) => format!("{minutes}m"),
        (0, hours, _) => format!("{hours}h"),
        (days, ..) => format!("{days}d"),
    }
}

/// What /list-agents prints: this Session's name, then its sub-agents and the other Sessions of
/// this machine with their states, or that none can be reached (list-agents-command-120x40.json,
/// list-empty, list-running and list-completed; list-agents-command-print.json;
/// chunk-wyfs82a7.js `Mna`). The person reads it, so it follows the recording with Ryuzi named
/// in place of the comparator (ADR 0003).
pub fn command_text(
    identity: &Identity,
    agents: &[Listed],
    peers: &[PeerSession],
    now: Instant,
) -> String {
    let own = format!(
        "This session: {} [{}] (the name other sessions use to message it)",
        identity.name, identity.reference
    );
    if agents.is_empty() && peers.is_empty() {
        return format!(
            "{own}\n\nNo subagents, teammates or other Ryuzi sessions — no other session is \
             running on this machine right now; peer messaging itself is available."
        );
    }
    let row = |agent: &Listed| {
        format!(
            "  [{}]{}{}  ·  started {} ago",
            agent.status.word(),
            cell(agent.name.as_deref().unwrap_or_default()),
            cell(&agent.kind),
            age(now.saturating_duration_since(agent.started))
        )
    };
    let mut sections = sections(agents, row);
    if !peers.is_empty() {
        sections.push(local::command_section(peers));
    }
    format!("{own}\n\n{}", sections.join("\n\n"))
}

/// `text` as a further cell of a listed row, or nothing: a teammate started again has no type
/// (team-in-process-120x40.json, t-stop `list`).
fn cell(text: &str) -> String {
    match text {
        "" => String::new(),
        _ => format!("  ·  {text}"),
    }
}

/// The sub-agents and then the teammates, each under their heading with a row for each
/// (team-in-process-120x40.json, t-life `list`; chunk-wyfs82a7.js `Mna`).
fn sections(agents: &[Listed], row: impl Fn(&Listed) -> String) -> Vec<String> {
    let section = |heading: &str, teammate: bool| {
        let rows: Vec<String> = agents
            .iter()
            .filter(|agent| agent.teammate == teammate)
            .map(&row)
            .collect();
        (!rows.is_empty()).then(|| format!("{heading} ({}):\n{}", rows.len(), rows.join("\n")))
    };
    [section("Subagents", false), section("Teammates", true)]
        .into_iter()
        .flatten()
        .collect()
}

/// What ListAgents gives the Model: this Session's name and ref in Ryuzi's words (ADR 0025 as
/// amended by ADR 0079), then the sub-agents and the other Sessions of this machine in the
/// comparator's rows, or Ryuzi's words that no agent is reachable (list-agents-and-send-message-120x40.json, expected.listResults; facts:
/// the name and ref other sessions use, the ref in brackets, the Session is not listed and a
/// message to it reaches the caller; no other Ryuzi session runs on this machine, so no agent is
/// reachable).
fn tool_text(
    identity: &Identity,
    agents: &[Listed],
    peers: &[PeerSession],
    now: Instant,
) -> String {
    let own = format!(
        "This session is {} [{}]: other sessions message it under that name, with its short \
         ref in the brackets. It is not in this listing, since a message to it would reach you.",
        identity.name, identity.reference
    );
    if agents.is_empty() && peers.is_empty() {
        return format!(
            "{own}\n\nNo agent is reachable: no other Ryuzi session is running on this machine \
             right now. A session shows up here once it starts."
        );
    }
    let row = |agent: &Listed| {
        let shown = match &agent.name {
            Some(name) => format!("{name} [{}]", reference(&agent.id)),
            None => agent.id.clone(),
        };
        format!(
            "  {shown}{}{}  ·  started {} ago",
            cell(&agent.kind),
            cell(agent.status.word()),
            age(now.saturating_duration_since(agent.started))
        )
    };
    let mut sections = sections(agents, row);
    if !peers.is_empty() {
        sections.push(local::tool_section(peers));
    }
    format!("{own}\n\n{}", sections.join("\n\n"))
}

/// Whether the SendMessage `call` asks to be told when its recipient is next idle, by the flag
/// or by its text (chunk-nkgzbsyw.js `Ce`). No sub-agent takes such a send: it delivers nothing.
fn asks_of_idle(call: &ToolUse) -> bool {
    let asked = call.input.get("notify_when_idle");
    asked.is_some_and(|asked| asked == &Value::Bool(true) || asked == "true")
}

/// The refusal of a SendMessage input before any lookup, in the comparator's words, which a
/// program parses (chunk-nkgzbsyw.js `validateInput`): a broadcast (list-agents-command-120x40.json,
/// sends) and an address with an at sign (list-agents-and-send-message-120x40.json, run 3); an
/// empty recipient, or an address of no pipe of this machine (chunk-sgwgm3b0.js `Vks`); an empty
/// message without a subscription (read from source, unmeasured); and, from a sub-agent,
/// `child`, a subscription alone.
pub(super) fn refusal(call: &ToolUse, child: bool) -> Option<String> {
    let to = call.text("to")?;
    let protocol = call.input.get("message").and_then(Protocol::parse);
    if to == "*" {
        return Some(
            r#"broadcast (to: "*") is no longer supported — send a message per recipient"#.into(),
        );
    }
    if to.trim().is_empty() {
        return Some("to must not be empty".into());
    }
    if protocol.is_some() && asks_of_idle(call) {
        return Some(
            "notify_when_idle cannot ride a structured message — send plain text, or omit \
             the message for a pure subscription"
                .into(),
        );
    }
    if let Some(path) = to.strip_prefix("uds:").map(peer::decoded) {
        if path.trim().is_empty() {
            return Some("address target must not be empty".into());
        }
        if !peer::local(&path) {
            return Some(format!(
                "'{to}' is not a local socket address. Use an address from ListAgents."
            ));
        }
    }
    if to.contains('@') {
        return Some("to must be a bare teammate name — there is only one team per session".into());
    }
    if let Some(message) = protocol {
        return protocol::refusal(to, &message).map(Into::into);
    }
    let empty = is_blank(call.text("message").unwrap_or_default());
    match (empty, asks_of_idle(call)) {
        (true, false) => Some("message must not be empty".into()),
        (true, true) if child => Some(
            "notify_when_idle is only for this session's main conversation, not a sub-agent or \
             teammate"
                .into(),
        ),
        _ => None,
    }
    .or_else(|| {
        let plain = !to.starts_with("uds:") && peer::pipe_name(to).is_none();
        let text = call.text("message").filter(|_| plain)?;
        protocol::frame_refusal(text).map(Into::into)
    })
}

/// The sub-agent `to` names among `agents`: by its agent ID or the name its call gave, else by
/// either in another letter case or spacing (chunk-xs97k5af.js `me`; read from source,
/// unmeasured).
pub fn lookup<'a>(agents: &'a [Listed], to: &str) -> Option<&'a Listed> {
    let find = |is: Spelling| (agents.iter().rev()).find(|agent| agent.called(to, is));
    find(exact).or_else(|| find(same_name))
}

/// The first sentence of the answer to a send whose recipient is not reachable, which a program
/// parses (list-agents-and-send-message-120x40.json, run 2).
fn unreachable(to: &str) -> String {
    format!("No agent named '{to}' is reachable.")
}

/// SendMessage's answer to a message, `id`, that waits in the inbox of the team member `to`, with
/// the `routing` it took: the first sentence is the comparator's, the rest Ryuzi's own.
fn left_in_inbox(to: &str, id: &str, routing: &Value) -> String {
    let message = format!(
        "Message sent to {to}'s inbox. A busy {to} reads it only once its current turn has ended."
    );
    json!({"success": true, "message": message, "msg_id": id, "routing": routing}).to_string()
}

/// The answer to a send to a background observer, in the comparator's words
/// (observer-print.json, send-id and send-id-ended; chunk-nkgzbsyw.js).
const UNREACHABLE_OBSERVER: &str = "That agent cannot receive messages (it is a background \
                                    observer, or its status could not be verified).";

/// The answer to a send an observer makes, which it is offered no tool for: read from source,
/// unmeasured (chunk-nkgzbsyw.js).
const FROM_OBSERVER: &str = "Observers report via ObserverReport, not SendMessage. SendMessage is \
                             not available from an observer.";

/// What the text of a queued send's answer starts with, which a program parses
/// (send-message-delivery-print.json, toolResult).
const QUEUED: &str = "Message queued for delivery to ";

/// The message of the answer to a send that was queued for `to`: the recorded first sentence,
/// then Ryuzi's words (ADR 0025). `moved` is None where a send moves nothing, else whether it
/// moved the recipient's running command (send-message-delivery-120x40.json, t-send and
/// t-ping). Facts: what was moved to the background, so whether the round waits, which a later
/// move can change, and that a recipient that finishes first is resumed with the message and notifies
/// again, so that the sender waits for that notification before sending it again
/// (agent-resume-print.json, p-race). That notification is the main conversation's: a sub-agent
/// that sends, `child`, is told of none (sub-agent-messages-print.json, p-race). A recipient that
/// runs `within` its call is not resumed by itself.
fn queued(to: &str, moved: Option<bool>, child: bool, within: bool) -> String {
    let notice = match moved {
        None => "",
        Some(false) => {
            " Nothing it is running was moved to the background for this now, so the message \
             waits for that round, unless a command it runs is moved sooner."
        }
        Some(true) => {
            " The command it is running was moved to the background and not stopped, so that \
             round does not wait for it."
        }
    };
    let after = match (within, child) {
        (true, _) => "the message waits for the next one sent to it, which resumes it.",
        (_, true) => "it is resumed with the message.",
        (_, false) => {
            "it is resumed with the message and sends another notification when it ends again: \
             wait for that notification before you send it again."
        }
    };
    format!(
        "{QUEUED}{to} at its next tool round.{notice} If {to} finishes before that round, {after}"
    )
}

/// What the first line of the answer to a send ends with whose name reached another sub-agent
/// before.
const CHANGED_HANDS: &str = "now means a different agent than it did earlier in this conversation";

/// The answer to a send whose name `to` reached the sub-agent `before` and now names `now`: it is
/// sent to neither (chunk-debmregp.js `h2l`; read from source, unmeasured). Ryuzi's words (ADR
/// 0025; facts: where earlier messages went, and that each of the two takes one by its agent ID).
fn changed_hands(to: &str, before: &str, now: &str) -> String {
    let message = format!(
        "Not sent: '{to}' {CHANGED_HANDS}.\nEarlier messages to '{to}' went to the agent \
         {before}. Send it again to the agent ID of the one you mean: {now} has the name now, \
         and {before} takes a message only while it runs."
    );
    json!({"success": false, "message": message}).to_string()
}

/// The first words of the answer to a send that resumed its recipient, which a program parses
/// (agent-resume-print.json, p-done).
const RESUMING: &str = "Resuming agent ";

/// The sub-agent `id` as the answer to a send to `to` names it: as it was named, an agent ID by
/// its first seven characters (chunk-nkgzbsyw.js `At`).
fn displayed<'a>(to: &'a str, id: &str) -> &'a str {
    match to == id {
        true => to.get(..7).unwrap_or(to),
        false => to,
    }
}

fn pin(to: &str, id: &str) -> Value {
    json!({"id": id, "name": to, "ref": reference(id)})
}

/// The answer to a send to `to` that resumed the sub-agent `id`: the recorded members
/// (agent-resume-print.json, p-done and p-byid; chunk-nkgzbsyw.js `$s`). Only the conversation
/// that launched it, its `own`, is given its ID to stop it by (sub-agent-messages-print.json,
/// p-ended and p-child-ended).
fn resumed(to: &str, id: &str, own: bool) -> String {
    let message = format!("{RESUMING}{}", displayed(to, id));
    match own {
        true => json!({"success": true, "message": message, "resumedAgentId": id,
            "pin": pin(to, id)}),
        false => json!({"success": true, "message": message, "pin": pin(to, id)}),
    }
    .to_string()
}

/// What the records keep of a send to `to` that ran the sub-agent `id` within itself, which
/// handed `report` back and used `tools` in its runs: the comparator's object, the report apart
/// from the answer (agent-resume-print.json, p-nobg, toolUseResult; chunk-nkgzbsyw.js `Es`). The
/// counts are of the comparator's own notes around a report, which Ryuzi writes none of; the hash
/// is of the report's blocks (chunk-hqqbswma.js `FIt`).
pub(super) fn handed_back(to: &str, id: &str, report: &str, tools: &[&str]) -> Value {
    let (content, hashed) = match report {
        "" => (json!([]), "0".to_owned()),
        text => {
            let hashed = format!("1:{}:{text}", text.encode_utf16().count());
            (json!([{"type": "text", "text": text}]), hashed)
        }
    };
    let mut handback = json!({"adviceNotes": [], "displayName": displayed(to, id),
        "content": content, "harnessNoteCount": 0, "harnessTailCount": 0,
        "harnessSectionHash": digest(&hashed)});
    if !tools.is_empty() {
        handback["toolsUsed"] = json!(tools);
    }
    json!({"success": true, "message": "Resumed agent. Its final report is not in this message.",
        "inlineHandback": handback, "pin": pin(to, id)})
}

/// The first sentence of the refusal of a send to a sub-agent the person stopped ends with this,
/// which a program parses (agent-resume-120x40.json, t-userstop).
const NOT_RESUMED: &str = "\" was stopped and was not resumed.";

/// The answer to a send to `to`, which the person stopped: the recorded first sentence, then
/// Ryuzi's words (ADR 0025; facts: treat its work as cancelled, start a new agent only if the
/// user asks for it), and the lines of the `worktree` it left.
fn stopped_by_person(to: &str, worktree: &str) -> String {
    let message = format!(
        "Agent \"{to}{NOT_RESUMED} Its work is cancelled: start a new agent for it only if the \
         user asks for that.{worktree}"
    );
    json!({"success": false, "message": message}).to_string()
}

/// What the records keep of a send's answer `content` that queued its message or resumed its
/// recipient: the answer's members, with `queuedForAgent` after a queued send's message unless
/// the answer is `noticed`, saying what the send moved, and with `revivedAgentId`, the ID the
/// answer's pin has, before that pin of a resume (agent-resume-print.json, toolUseResult; one to
/// another's sub-agent, sub-agent-messages-print.json, p-ended). The Model is sent the
/// answer without them (chunk-nkgzbsyw.js, `mapToolResultToToolResultBlockParam`). None for any
/// other answer.
pub fn sent_record(content: &str, noticed: bool) -> Option<Value> {
    let Value::Object(answer) = serde_json::from_str(content).ok()? else {
        return None;
    };
    let message = answer.get("message")?.as_str()?;
    let queued = message.starts_with(QUEUED);
    let resumed = message.starts_with(RESUMING);
    if answer.get("success") != Some(&Value::Bool(true)) || !(queued || resumed) {
        return None;
    }
    let mut record = Map::new();
    for (key, value) in answer {
        if key == "pin" && resumed {
            record.insert("revivedAgentId".to_owned(), value["id"].clone());
        }
        let message = key == "message";
        record.insert(key, value);
        if message && queued && !noticed {
            record.insert("queuedForAgent".to_owned(), Value::Bool(true));
        }
    }
    Some(record.into())
}

/// What a refusal calls a recipient of this conversation.
const MAIN_CONVERSATION: &str = "the main conversation of this session";
const SUB_AGENT: &str = "a sub-agent of this session";
const TEAMMATE: &str = "a teammate of this session";

/// Why a send that asks to hear of `name`, which is `what`, idle was not sent.
fn no_idle_notice(name: &str, what: &str) -> String {
    format!(
        "Not sent: {name} is {what}, and only a session on this machine takes \
         notify_when_idle.\nYour message was not sent; send it again without it to deliver it."
    )
}

/// SendMessage's answer to a `call` that queued nothing and resumed nothing, for a caller that
/// `lists`, whose tools hold ListAgents: a JSON object with `success` and `message`. A recipient
/// the lookup does not find is not reachable, with Ryuzi's guidance after the first sentence (ADR
/// 0025; facts: ListAgents lists everyone the caller can message, or, for a caller without it,
/// check the spelling or use the agent ID of a background agent's launch result). A sub-agent it
/// finds is not sent to: the send asks to hear of it idle, or a teammate or one of its sub-agents
/// sends it. An `observer` sends nothing, and no observer takes a message.
fn answer(agents: &[Listed], call: &ToolUse, lists: bool, observer: bool) -> String {
    let to = call.text("to").unwrap_or_default();
    let message = match lookup(agents, to) {
        _ if observer => FROM_OBSERVER.to_owned(),
        Some(agent) if agent.observer => UNREACHABLE_OBSERVER.to_owned(),
        None if lists => format!(
            "{}\nCall ListAgents for everyone you can message.",
            unreachable(to)
        ),
        None => format!(
            "{}\nCheck the spelling, or use the agent ID a background agent's launch result \
             gave.",
            unreachable(to)
        ),
        Some(agent) if asks_of_idle(call) => {
            no_idle_notice(agent.name.as_deref().unwrap_or(&agent.id), SUB_AGENT)
        }
        Some(agent) => format!(
            "Not sent: {} is {SUB_AGENT}, and Ryuzi cannot deliver a teammate's message to it yet.",
            agent.name.as_deref().unwrap_or(&agent.id)
        ),
    };
    json!({"success": false, "message": message}).to_string()
}

/// The row the shell shows under a SendMessage call for its result `content`, or None for none:
/// the message of a send that was queued or resumed its recipient
/// (send-message-delivery-120x40.json, t-send; agent-resume-120x40.json, t-done), the whole
/// refusal of one to a sub-agent the person stopped (t-userstop), and why another was not sent
/// (list-agents-command-120x40.json, sends: `Not sent — no agent named
/// 'nobody' is reachable.`; a name that changed hands, chunk-nkgzbsyw.js `rebound`, read from
/// source). A refusal shows as any tool's error. A send to the team, whose answer tells its
/// routing, draws no row (team-in-process-120x40.json, t-life `again`).
pub fn shown(content: &str) -> Option<String> {
    if content.starts_with(protocol::ONLY_A_TEAMMATE) {
        return Some(format!("Error: {content}"));
    }
    let answer: Value = serde_json::from_str(content).ok()?;
    let message = answer["message"].as_str()?;
    // A request to shut down, whose answer names its target, draws no row (t-approve).
    if answer.get("request_id").is_some() && answer.get("target").is_some() {
        return None;
    }
    if let Some(rows) = local::shown(message) {
        return Some(rows);
    }
    if answer["success"] != false {
        return answer.get("routing").is_none().then(|| message.to_owned());
    }
    let first = message.lines().next().unwrap_or_default();
    if first.starts_with("Failed to send to ")
        || first.starts_with("Agent \"") && first.contains(NOT_RESUMED)
    {
        return Some(first.to_owned());
    }
    match first.strip_prefix("No agent named ") {
        Some(rest) if first.ends_with(" is reachable.") => {
            Some(format!("Not sent — no agent named {rest}"))
        }
        _ => {
            let reason = first.strip_prefix("Not sent: ").unwrap_or(first);
            Some(match reason.strip_suffix('.') {
                Some(changed) if changed.ends_with(CHANGED_HANDS) => {
                    format!("Not sent — {changed}; asked Ryuzi to confirm which one it wants.")
                }
                _ => format!("Not sent — {reason}"),
            })
        }
    }
}

impl<E: Effects> Actions<E> {
    /// The agents the listings show. A sub-agent has no name in them while a teammate has it,
    /// which a message to the name reaches (chunk-wyfs82a7.js `J`; read from source, unmeasured).
    fn listed_agents_at(&mut self, now: Instant) -> Vec<Listed> {
        let observers = (self.agents.observing.iter())
            .flat_map(|observing| observing.listed())
            .filter(|observer| observer.retained(now));
        let listed = self.agents.known.sub_agents().into_iter();
        let shown = listed.filter(|agent| agent.shown && agent.retained(now));
        let members = self.agents.team.members();
        let shown = shown.map(|mut agent| {
            agent.name = (agent.name).filter(|name| !members.iter().any(|m| m.name == *name));
            agent
        });
        let shown: Vec<Listed> = shown.chain(observers).collect();
        let members = members.into_iter().map(Listed::teammate);
        shown.into_iter().chain(members).collect()
    }

    /// Delivers the SendMessage `call` to the teammate `to` or, from a teammate or its sub-agent, the
    /// lead: the answer, or None when `to` names nobody on the team. The first sentence is
    /// the comparator's, which a program parses; the rest is Ryuzi's own
    /// (team-in-process-120x40.json, t-life and t-message).
    fn deliver_to_team(&mut self, call: &ToolUse, to: &str) -> Option<String> {
        let teammate = self.judged().teammate.clone();
        let from = self.team_sender(teammate.as_deref());
        // Only a Session takes notify_when_idle (chunk-nkgzbsyw.js `as`): nothing is delivered.
        if asks_of_idle(call) {
            let name = self.agents.team.reaches(from, to)?;
            let what = match name.as_str() {
                team::LEAD => MAIN_CONVERSATION,
                _ => TEAMMATE,
            };
            return Some(local::failed(&no_idle_notice(&name, what)));
        }
        let (summary, text) = (
            call.text("summary"),
            call.text("message").unwrap_or_default(),
        );
        let (to, routing) = self.agents.team.send(from, to, summary, text)?;
        Some(left_in_inbox(&to, &team::message_id(), &routing))
    }

    /// Who a message of these Actions' conversation comes from, for the team; `teammate` is the one
    /// whose calls these are ([`super::Judgement::teammate`]).
    fn team_sender<'a>(&'a self, teammate: Option<&'a str>) -> From<'a> {
        match (&self.agent_owner, teammate) {
            (None, _) => From::Lead,
            (Some(own), Some(name)) if self.agents.team.is(&own.id, name) => From::Teammate(name),
            (Some(own), of) => From::SubAgent(&own.id, of),
        }
    }

    /// Starts the teammate that left the team, and that `to` names, again with the message of the
    /// SendMessage `call`: it goes on from its history, with the message as its next prompt
    /// (fixtures/background/team-in-process-120x40.json, t-stop). The answer, whose sentence is the
    /// comparator's with Ryuzi's count of the messages it had, or None when `to` names no such
    /// teammate. The message goes to the inbox of one that another message started again meanwhile,
    /// and of another teammate that has the name now (team-lifecycle-120x40.json, t-renamed).
    fn start_again(&mut self, call: &ToolUse, to: &str) -> Option<String> {
        let team = self.agents.team.clone();
        let _turn = team.starting_again();
        if let Some(answer) = self.deliver_to_team(call, to) {
            return Some(answer);
        }
        let (mate, run) = team.left(to)?;
        if let Some(answer) = self.deliver_to_team(call, &mate.name) {
            return Some(answer);
        }
        let (name, text) = (&mate.name, call.text("message").unwrap_or_default());
        let teammate = self.judged().teammate.clone();
        let from = self.team_sender(teammate.as_deref());
        let prompt = team::Team::starting_prompt(from, &mate.description, text);
        let refused = |why: &str| {
            let refused = format!("Failed to resume teammate \"{name}\": {why}.");
            Some(local::failed(&refused))
        };
        let ready = match self.starts_nobody() {
            Some(why) => Err(why.to_owned()),
            None => self.rejoining(&mate.id, &run, prompt, &call.id),
        };
        let (queued, cancel, prior) = match ready {
            Ok(ready) => ready,
            Err(why) => return refused(&why),
        };
        // Back on the roster before it runs, since it may send a message at once.
        let from = self.team_sender(teammate.as_deref());
        if !team.rejoin(&mate.id, from, (call.text("summary"), text), cancel) {
            return refused("its session was left meanwhile");
        }
        self.agents.mates.push_back(queued);
        self.start_teammates();
        let history = match prior {
            0 => " (no prior transcript) with".to_owned(),
            _ => format!(" with {prior} prior messages and"),
        };
        let message = format!(
            "Teammate \"{name}\" was not running; resumed it as an in-process teammate{history} \
             your message as its next prompt."
        );
        let answer = json!({"success": true, "message": message, "pin": pin(name, &mate.id)});
        Some(answer.to_string())
    }

    /// Why this conversation can start no agent again, if it cannot.
    fn starts_nobody(&self) -> Option<&'static str> {
        // A workflow's agent has no inbox, and nobody starts what it queues.
        let starts = self.agent_owner.is_none() || self.inbox().is_some() || self.agents.foreground;
        match self.agents.is_stopped() {
            // What it starts would go on without it.
            true => Some("you were stopped"),
            false => (!starts).then_some("a workflow's agent resumes none"),
        }
    }

    /// Delivers the SendMessage `call` of a teammate launched alone, or of one of its sub-agents,
    /// to the inbox file of the member it names: the answer, or None when the call is one for the
    /// other senders: to a sub-agent of this process, or to another Session of this machine by its
    /// address or its `name [ref]`. Its lead is `team-lead`, written so; any other bare name is
    /// taken for a member before a Session of that name, since no team file is read, unless no
    /// member can have it (teammate-alone-print.json, a-recipients and a-odd-names;
    /// chunk-xs97k5af.js `me`, read from source).
    fn deliver_alone(&mut self, call: &ToolUse) -> Option<String> {
        let alone = self.agents.alone.clone()?;
        let to = call.text("to").filter(|to| !to.is_empty())?;
        let address = to.starts_with("uds:") || peer::pipe_name(to).is_some();
        if address || self.agents.known.hold(to) {
            return None;
        }
        // The main conversation is the teammate itself (a-recipients).
        if to == MAIN && self.agent_owner.is_none() {
            return Some(local::failed(
                "You are the main conversation \u{2014} \"main\" addresses you. Name the agent \
                 your message is for.",
            ));
        }
        if to != team::LEAD {
            if to == MAIN || to == "*" || bracketed(to).is_some() {
                return None;
            }
            if team::reserved(to) {
                let lists = self.available(LIST.name);
                return Some(answer(&self.agents.known.sub_agents(), call, lists, false));
            }
        }
        if asks_of_idle(call) {
            return Some(local::failed(&no_idle_notice(to, TEAMMATE)));
        }
        let from = match &self.agent_owner {
            Some(own) => own.id.clone(),
            None => alone.identity.name.clone(),
        };
        let text = call.text("message").unwrap_or_default();
        Some(match alone.post(&from, to, call.text("summary"), text) {
            Ok((routing, id)) => left_in_inbox(to, &id, &routing),
            Err(error) => local::failed(&format!(
                "Failed to write to {to}'s inbox \u{2014} nothing was sent: {error}"
            )),
        })
    }

    /// The sub-agents of this conversation from their launches on, with the ends that arrived
    /// taken up first, so that each state is current.
    pub fn listed_agents(&mut self) -> Vec<Listed> {
        // Only drain the agent channel. Polling unrelated commands here could join a
        // command thread under the Actions lock.
        self.take_up_agents();
        self.listed_agents_at(Instant::now())
    }

    /// Reaches the other Sessions of this machine through `peers`, for these Actions and their
    /// sub-agents.
    pub fn set_peers(&mut self, peers: SharedPeers) {
        self.agents.peers = Some(peers);
    }

    /// The other Sessions of this machine a message can reach.
    fn peer_sessions(&self) -> Vec<PeerSession> {
        self.agents
            .peers
            .as_deref()
            .map(sessions)
            .unwrap_or_default()
    }

    /// The Identity of this Session.
    fn identity(&self) -> Identity {
        if let Some(own) = self.agents.peers.as_deref().and_then(local::identity) {
            return own;
        }
        let places = self.places();
        let root = places.root().map(Path::to_path_buf);
        let root = root.unwrap_or_else(|| self.cwd());
        match &self.session {
            Some((id, _)) => session_identity(&root, id),
            None => identity(&root),
        }
    }

    /// What /list-agents prints now.
    pub fn list_agents_text(&mut self) -> String {
        let agents = self.listed_agents();
        let peers = self.peer_sessions();
        command_text(&self.identity(), &agents, &peers, Instant::now())
    }

    /// Whether `name` is this conversation's own: `main`, `team-lead` once it has a team, or the
    /// name or agent ID of a teammate, or of a sub-agent started in it, listed or not, by it or
    /// by one of its sub-agents.
    fn is_own_name(&self, name: &str) -> bool {
        let led = self.agents.teaming || !self.agents.team.is_empty();
        same_name(name, MAIN) || led && same_name(name, team::LEAD) || self.agents.known.hold(name)
    }

    /// Whether a message to `to` is a teammate's before a sub-agent's: a teammate's exact name goes
    /// before a sub-agent's, that before a teammate's in another spelling, and that before a
    /// sub-agent's in one. No name can be an agent ID (chunk-xs97k5af.js `me`; read from source,
    /// unmeasured).
    fn team_first(&self, to: &str) -> bool {
        let (team, known) = (&self.agents.team, &self.agents.known);
        team.knows(to, exact) || !known.hold_sub_agent(to, exact) && team.knows(to, same_name)
    }

    /// SendMessage's answer to a `call` that queued nothing and resumed nothing: to the Session of
    /// this machine among `peers` that it names, else [`answer`]'s. A Session whose name is this
    /// conversation's own takes a message by its address alone (chunk-xs97k5af.js `be` after
    /// chunk-z91079e9.js `tFn`), and an observer sends to no one.
    fn send_message(&mut self, peers: &[PeerSession], call: &ToolUse) -> String {
        let to = call.text("to").unwrap_or_default();
        let observer = self.agents.watching.is_some();
        // An observer is refused by its ID also once no listing holds it.
        let to_observer =
            (self.agents.observing.as_ref()).is_some_and(|observing| observing.is_observer(to));
        if to_observer && !observer {
            return json!({"success": false, "message": UNREACHABLE_OBSERVER}).to_string();
        }
        let sub_agents = self.agents.known.sub_agents();
        let sub_agent = lookup(&sub_agents, to).is_some();
        if !observer && (!sub_agent || self.team_first(to)) {
            if let Some(answer) = self.deliver_to_team(call, to) {
                return answer;
            }
        }
        if !observer {
            if let Some(answer) = self.deliver_alone(call) {
                return answer;
            }
        }
        let lists = self.available(LIST.name);
        let address = to.starts_with("uds:") || peer::pipe_name(to).is_some();
        let known = address || sub_agent;
        if !observer && !known && self.agents.known.hold(to) {
            if asks_of_idle(call) {
                return local::failed(&no_idle_notice(to, TEAMMATE));
            }
            let answer = self.start_again(call, to);
            return answer.unwrap_or_else(|| local::failed(&unreachable(to)));
        }
        let port = self.agents.peers.clone().filter(|_| !observer);
        let Some(port) = port else {
            return answer(&sub_agents, call, lists, observer);
        };
        let mut others = peers.to_vec();
        others.retain(|peer| address || !self.is_own_name(&peer.name));
        match local::target(&others, to) {
            Some(Ok(target)) => {
                let request = {
                    let judged = self.judged();
                    local::Request {
                        message: call.text("message").unwrap_or_default(),
                        summary: call.text("summary"),
                        notify: asks_of_idle(call),
                        child: matches!(judged.agents, Scope::Child(_)),
                        class: Class::of(judged.shell_mode(), judged.policy.bypass_available),
                    }
                };
                local::send(port.as_ref(), &target, &request)
            }
            Some(Err(several)) => local::failed(&several),
            None => answer(&sub_agents, call, lists, observer),
        }
    }

    /// The inbox of the sub-agent whose own Turn these Actions run.
    pub(super) fn inbox(&self) -> Option<&Inbox> {
        let (id, inbox) = self.agents.mail.as_ref()?;
        let own = (self.agent_owner.as_ref()).is_some_and(|owner| owner.id == *id);
        own.then_some(inbox)
    }

    /// Sends the message of `call` to the sub-agent of the conversation it names or, from a
    /// sub-agent, to the main conversation: one that runs takes it at its next tool round, one that
    /// has ended is resumed with it, and one the person stopped is not. The answer, and whether it
    /// says what the send moved to the background. A name that reached another sub-agent before
    /// reaches neither, and its answer says so. None for every other send, and for one an observer,
    /// a teammate or a teammate's sub-agent makes.
    fn deliver(&mut self, call: &ToolUse) -> Option<(String, bool)> {
        let child = self.agent_owner.is_some();
        if self.agents.watching.is_some() || child && self.judged().teammate.is_some() {
            return None;
        }
        let to = call.text("to")?;
        let text = call.text("message").unwrap_or_default();
        if child && to == MAIN {
            if asks_of_idle(call) {
                return Some((local::failed(&no_idle_notice(to, MAIN_CONVERSATION)), false));
            }
            // The main conversation has no run of its own: what it is left waits.
            let _ = self.agents.to_main.leave(&self.sent(None, text));
            let answer = json!({"success": true, "message": agents::TO_MAIN});
            return Some((answer.to_string(), false));
        }
        if asks_of_idle(call) || self.team_first(to) {
            return None;
        }
        let known = self.agents.known.sub_agents();
        let agent = lookup(&known, to)?;
        // Another spelling of its name stands for the name (chunk-xs97k5af.js `ee`).
        let to = match agent.name.as_deref() {
            Some(name) if same_name(to, name) => name,
            _ => &agent.id,
        };
        if agent.inbox.stopped_by_person() {
            let worktree = agent.inbox.left_worktree(WINDING_DOWN);
            return Some((stopped_by_person(to, &worktree), false));
        }
        let reached = self.agents.reached.entry(to.to_owned());
        let before = reached.or_insert_with(|| agent.id.clone());
        if *before != agent.id {
            return Some((changed_hands(to, before, &agent.id), false));
        }
        let message = self.sent(Some(agent), text);
        if let Err(was) = agent.inbox.leave(&message) {
            // The person stopped it since the look above.
            let Some(was) = was else {
                let worktree = agent.inbox.left_worktree(WINDING_DOWN);
                return Some((stopped_by_person(to, &worktree), false));
            };
            // What waited for a run that was stopped is not delivered.
            if was == Status::Killed {
                agent.inbox.discard_waiting();
            }
            return Some((self.resume(to, agent, was, &message, &call.id), false));
        }
        // The interactive shell moves the recipient's running command to the background
        // (send-message-delivery-120x40.json, t-ping); print mode never does
        // (send-message-delivery-print.json, p-ping), and nothing moves with background tasks
        // off.
        let moves = {
            let judged = self.judged();
            judged.entrypoint == Entrypoint::Shell && !judged.no_background
        };
        let moved = moves.then(|| {
            (self.agents.cancel_of(&agent.id))
                .is_some_and(|cancel| agent.inbox.move_command(cancel))
        });
        let pin = json!({"id": agent.id, "name": to, "ref": reference(&agent.id)});
        let queued = queued(to, moved, child, !agent.shown);
        let answer = json!({"success": true, "message": queued, "pin": pin});
        Some((answer.to_string(), moved.is_some()))
    }

    /// Resumes the sub-agent `agent`, named `to`, which ended as `was`, with `message` for the
    /// SendMessage call `call`: it is queued and, for a Client that starts sub-agents at their
    /// calls, started. What the send answers. With background tasks off it is to run within the
    /// call, which answers once it has ([`super::agent::run_within`]).
    fn resume(
        &mut self,
        to: &str,
        agent: &Listed,
        was: Status,
        message: &Sent,
        call: &str,
    ) -> String {
        let id = &agent.id;
        let sender = self.agent_owner.as_ref().map(|own| own.id.clone());
        let started = agent.parent == sender;
        let queued = match self.starts_nobody() {
            Some(why) => Err(why.to_owned()),
            None => {
                let modes = self.modes_handed_on(started);
                self.resumption(id, &agent.inbox, message, Some(call), modes)
            }
        };
        match queued {
            Ok(queued) if self.agents.foreground => {
                self.agents.within = Some(queued);
                String::new()
            }
            Ok(queued) => {
                self.agents.resumed.push_back(queued);
                self.start_agents();
                resumed(to, id, started)
            }
            Err(why) => {
                agent.inbox.stays(was);
                let message = format!("Not sent: {to} cannot be resumed, as {why}.");
                json!({"success": false, "message": message}).to_string()
            }
        }
    }

    /// Runs a ListAgents or SendMessage `call`, allowed under `grant`: its result, how it is
    /// reported, and what the records keep of a send that queued its message or resumed its
    /// recipient.
    pub(super) fn run_messaging(
        &mut self,
        call: &ToolUse,
        grant: Grant,
    ) -> (ToolResult, Report, Option<Value>) {
        let agents = self.listed_agents();
        let peers = self.peer_sessions();
        let mut record = None;
        let mut failed = None;
        let text = match call.name == LIST.name {
            true => tool_text(&self.identity(), &agents, &peers, Instant::now()),
            // A message reaches every sub-agent of the conversation, listed or not.
            false => match call.input.get("message").and_then(Protocol::parse) {
                Some(message) => {
                    let (text, error) = self.send_protocol(call, &message);
                    failed = error.then_some(true);
                    text
                }
                None => match self.deliver(call) {
                    Some((text, noticed)) => {
                        record = sent_record(&text, noticed);
                        text
                    }
                    None => self.send_message(&peers, call),
                },
            },
        };
        let report = Report::Ran {
            grant,
            shell: None,
            change: None,
        };
        // A refused send that is an error is a plain string (p-forms, lead approval).
        let result = ToolResult {
            text_block: call.name == SEND.name && failed.is_none(),
            ..ToolResult::ran(&call.id, text, failed)
        };
        (result, report, record)
    }
}

#[cfg(test)]
mod tests;
