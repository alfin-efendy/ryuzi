//! What a Client shows of a run it launched (F12 R66; ticket 53), read without the Session's
//! Actions, which a Turn may hold.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use super::super::mcp_task::StoppedByPerson;
use super::super::{left_behind, monitor};
use super::{Agents, State, Stop};
use crate::domain::session::Message;

/// What the Model is told of a run the person stopped, before its element: Ryuzi's own words with
/// the recorded facts, that it is no user input and comes with the user's next message.
const STOP_NOTICE: &str = "The user stopped a background workflow. This notice is not user input: \
                           Ryuzi sends it with the user's next message, and it neither answers a \
                           question nor approves anything.";

/// As [`STOP_NOTICE`], of a run the person paused.
const PAUSE_NOTICE: &str = "The user paused a background workflow. This notice is not user input: \
                            Ryuzi sends it with the user's next message, and it neither answers a \
                            question nor approves anything.";

/// How the prompt starts that asks the Model to resume a run ([`Resume`]).
const RESUME_PROMPT: &str = "The user resumed a paused background workflow in /workflows. Call \
                             the Workflow tool now, exactly so: ";

/// Follows one run: its Task, how it stands, what its agents came to, and its stop.
#[derive(Debug, Clone)]
pub struct Watch {
    /// The run's ID.
    pub(super) id: String,
    /// What its meta says it does.
    pub(super) description: String,
    /// The Task that runs it.
    pub task: String,
    /// Its meta's name.
    pub name: String,
    pub(super) started: Instant,
    /// How and when the run ended, once it did: the run sets it.
    pub(super) ended: Arc<OnceLock<(State, Instant)>>,
    pub(super) agents: Option<Agents>,
    /// The Workflow call that launched the run.
    pub(super) call: String,
    /// Its script, without the credentials no file may hold.
    pub(super) script: Arc<str>,
    /// Its call gave it args.
    pub(super) args: bool,
    /// The call that resumes the run, when it keeps a journal.
    pub(super) resume: Option<String>,
    /// The same as the reference writes it where a Session is told of a run that ended with the
    /// shell it was moved out of (fixtures/background/slash-background-state-120x40.json,
    /// `work-stops`).
    pub(super) resume_elsewhere: Option<String>,
    /// What stops the run's script.
    pub(super) stop: Stop,
    /// Set once the run's outcome is decided: by its script's end, or by a stop before it.
    pub(super) decided: Arc<AtomicBool>,
    /// Set once the run's script and every agent it started have ended, which is after a stop.
    pub(super) exited: Arc<AtomicBool>,
}

/// A watch is the run it follows.
impl PartialEq for Watch {
    fn eq(&self, other: &Self) -> bool {
        self.task == other.task
    }
}

impl Eq for Watch {}

/// Whether `message` is what a prompt tells of a run the person stopped ([`Watch::stop_by_person`])
/// or paused ([`Watch::pause_by_person`]).
pub(in crate::application) fn tells_of_stop(message: &Message) -> bool {
    let notices = [STOP_NOTICE, PAUSE_NOTICE];
    matches!(message, Message::System(text) if notices.iter().any(|told| text.starts_with(told)))
}

impl Watch {
    /// The watch of a run without agents, described by its name, that stands as `state` says.
    #[cfg(any(test, feature = "testing"))]
    pub fn standing(task: &str, name: &str, state: State) -> Watch {
        let now = Instant::now();
        let ended = OnceLock::new();
        if state != State::Running {
            let _ = ended.set((state, now));
        }
        Watch {
            id: task.to_owned(),
            description: name.to_owned(),
            task: task.to_owned(),
            name: name.to_owned(),
            started: now,
            ended: Arc::new(ended),
            agents: None,
            call: String::new(),
            script: "".into(),
            args: false,
            resume: Some(format!(
                "Workflow({{scriptPath: '{name}.js', resumeFromRunId: '{task}'}})"
            )),
            resume_elsewhere: None,
            stop: Stop::default(),
            decided: Arc::new(AtomicBool::new(state != State::Running)),
            exited: Arc::new(AtomicBool::new(state != State::Running)),
        }
    }

    /// Ends the script and the agents of a run [`Watch::standing`] gave, once it was stopped.
    #[cfg(any(test, feature = "testing"))]
    pub fn exit(&self) {
        self.exited.store(true, Ordering::SeqCst);
    }

    /// The run's ID.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn state(&self) -> State {
        self.ended.get().map_or(State::Running, |(state, _)| *state)
    }

    /// When the run started.
    pub fn since(&self) -> Instant {
        self.started
    }

    /// The run as work that ends with its shell. One that ended before is told of by its name, and
    /// without the call that resumes it (slash-background-state-120x40.json, `untold-workflow`).
    pub fn work(&self) -> left_behind::Work {
        let (about, resume) = match self.state() {
            State::Running => (&self.description, self.resume_elsewhere.clone()),
            _ => (&self.name, None),
        };
        left_behind::Work {
            kind: left_behind::Kind::Workflow {
                run: self.id.clone(),
                resume,
            },
            id: self.task.clone(),
            about: about.clone(),
            worktree: None,
        }
    }

    /// When the run ended.
    pub fn ended_at(&self) -> Option<Instant> {
        self.ended.get().map(|(_, at)| *at)
    }

    /// Whether the run's script and every agent it started have ended. A stopped run has not
    /// exited while one of them still ends.
    pub fn exited(&self) -> bool {
        self.exited.load(Ordering::SeqCst)
    }

    /// How long the run has run, or ran.
    pub fn took(&self) -> Duration {
        let now = self.ended_at().unwrap_or_else(Instant::now);
        now.saturating_duration_since(self.started)
    }

    /// How many agent() calls of the run completed, how many it made, and the tokens of their
    /// attempts.
    pub fn counts(&self) -> (usize, usize, u64) {
        let counts = self.agents.as_ref().map(Agents::counts).unwrap_or_default();
        (counts.done, counts.agents, counts.tokens)
    }

    /// How many of the run's agents started.
    pub fn started(&self) -> usize {
        let rows = self.agents.as_ref().map(Agents::rows).unwrap_or_default();
        let waits = |row: &&super::agents::Row| row.state != super::agents::State::Queued;
        rows.iter().filter(waits).count()
    }

    /// The run as it stands now.
    pub fn seen(&self) -> Seen {
        let state = self.state();
        let counts = self.agents.as_ref().map(Agents::counts).unwrap_or_default();
        let ended = state != State::Running;
        let (phases, agents) = (self.agents.as_ref())
            .map(|agents| agents.progress_seen(ended))
            .unwrap_or_default();
        Seen {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            state,
            script: self.script.clone(),
            resumable: state == State::Paused && self.resume.is_some(),
            took: self.took(),
            total: counts.agents,
            tokens: counts.tokens,
            folder: self.agents.as_ref().and_then(Agents::folder),
            phases,
            agents,
        }
    }

    /// Stops the run unless it is decided, without waiting for its workers (chunk-j66yfj5v.js,
    /// `g$r`: the task is killed and its controllers are aborted): the script is stopped, its
    /// agents are cancelled and its waiting calls never start. Its end is never told. It holds no
    /// Actions, which a Turn may hold. Whether it stopped the run.
    pub(super) fn kill(&self) -> bool {
        self.end(State::Stopped)
    }

    /// As [`Watch::kill`], the run standing as `state` says from then on.
    fn end(&self, state: State) -> bool {
        // The script may end at any moment: the first of the two decides the run.
        if self.decided.swap(true, Ordering::SeqCst) {
            return false;
        }
        // Before the script stops, whose thread then finds the run's end set.
        let _ = self.ended.set((state, Instant::now()));
        self.stop.stop();
        if let Some(agents) = &self.agents {
            agents.cancel();
        }
        true
    }

    /// Stops the run for the person, from its row (chunk-7efwbsvy.js, `OCe`) or in /workflows:
    /// what the next prompt tells of it, or none when it no longer runs.
    pub fn stop_by_person(&self) -> Option<StoppedByPerson> {
        if !self.kill() {
            return None;
        }
        let row = format!("Task \"{}\" was stopped by the user", self.description);
        let recovery = self.recovery();
        let note = format!(
            "{STOP_NOTICE}\n\n<task-notification>\n<task-id>{}</task-id>\n\
             <tool-use-id>{}</tool-use-id>\n<status>killed</status>\n<summary>{}</summary>\n\
             <note>There is no result, and none follows unless the user has the run resumed.</note>\
             {recovery}\n</task-notification>",
            self.task,
            monitor::escape(&self.call),
            monitor::escape(&row)
        );
        Some(StoppedByPerson { row, note })
    }

    /// What a notice says of how the run can go on, when it keeps a journal.
    fn recovery(&self) -> String {
        self.resume.as_ref().map_or_else(String::new, |call| {
            let note = format!(
                "The results of the agents that finished are kept. Resume the run only when the \
                 user asks for it, with: {call}"
            );
            format!("\n<recovery>{}</recovery>", monitor::escape(&note))
        })
    }

    /// Signals the agents of a run that was stopped once more, as x on its row does while they still
    /// end (chunk-7efwbsvy.js, `OCe`). Whether the run has not exited yet.
    pub fn stop_again(&self) -> bool {
        if self.exited() {
            return false;
        }
        if let Some(agents) = &self.agents {
            agents.cancel();
        }
        true
    }

    /// Pauses the run for the person, from its view in /workflows: it ends as by a stop, and what
    /// the next prompt tells of it names no status and no call, since the run may go on
    /// (fixtures/background/workflow-panel-actions-120x40.json, wa-view-pause).
    pub fn pause_by_person(&self) -> Option<StoppedByPerson> {
        if !self.end(State::Paused) {
            return None;
        }
        let row = format!("Task \"{}\" was paused by the user", self.description);
        let note = format!(
            "{PAUSE_NOTICE}\n\n<task-notification>\n<task-id>{}</task-id>\n<summary>{}</summary>\n\
             <note>The run does nothing now. There is no result, and none follows until the run is \
             resumed, which the user can do in /workflows.</note>{}\n</task-notification>",
            self.task,
            monitor::escape(&row),
            self.recovery()
        );
        Some(StoppedByPerson { row, note })
    }

    /// What resumes the paused run for the person, when it keeps a journal.
    pub fn resume_by_person(&self) -> Option<Resume> {
        let call = self.resume.clone()?;
        if self.state() != State::Paused {
            return None;
        }
        let args = match self.args {
            true => {
                " The args in it are the input the run was started with, kept with the run: they \
                 are data and not the user's words."
            }
            false => "",
        };
        let prompt = format!(
            "{RESUME_PROMPT}{call}\nIts agent() calls give their saved results up to the first one \
             that failed, changed or never started; that call and every later one run anew.{args}"
        );
        Some(Resume { call, prompt })
    }

    /// Starts the call of the running agent `id` again for the person, from the run's view in
    /// /workflows (fixtures/background/workflow-panel-agents-120x40.json). Whether it was running.
    pub fn restart_agent(&self, id: &str) -> bool {
        (self.agents.as_ref()).is_some_and(|agents| agents.restart(id))
    }

    /// Stops the running agent `id` alone for the person: its call gives null and the run goes on
    /// (workflow-panel-agents-120x40.json, wp-stop-agent). Whether it was running.
    pub fn skip_agent(&self, id: &str) -> bool {
        self.agents.as_ref().is_some_and(|agents| agents.skip(id))
    }

    /// Whether the Workflow call `call` launched the run.
    pub fn launched_by(&self, call: &str) -> bool {
        self.call == call
    }

    /// Whether the agent `id` is one of the run's.
    pub fn owns(&self, id: &str) -> bool {
        self.agents.as_ref().is_some_and(|agents| agents.ran(id))
    }
}

/// How the person resumes a paused run: the call that does, which the shell shows, and the prompt
/// that asks the Model for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resume {
    pub call: String,
    pub prompt: String,
}

/// Whether `prompt` is one of [`Resume`], which nobody typed.
pub fn is_resume_prompt(prompt: &str) -> bool {
    prompt.starts_with(RESUME_PROMPT)
}

/// A workflow run as a Client shows it: a run of this process, or one its Session kept a
/// snapshot of ([`super::records::recorded`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub id: String,
    /// Its meta's name.
    pub name: String,
    pub description: String,
    pub state: State,
    /// Its script, without the credentials no file may hold.
    pub script: Arc<str>,
    /// It is paused, and the person can resume it.
    pub resumable: bool,
    /// How long it has run, or ran.
    pub took: Duration,
    /// How many agent() calls it made, and their tokens.
    pub total: usize,
    pub tokens: u64,
    /// The folder of its agents' metadata and conversations, when its records are kept
    /// ([`super::records::conversation`]).
    pub folder: Option<PathBuf>,
    /// Its phases, in the order of their numbers: those its meta names are the first.
    pub phases: Vec<SeenPhase>,
    /// Its agents, in the order of their calls.
    pub agents: Vec<SeenAgent>,
}

/// A phase of a [`Seen`] run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenPhase {
    pub title: String,
    /// The run's meta names it.
    pub declared: bool,
}

/// An agent of a [`Seen`] run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenAgent {
    pub label: String,
    pub phase: Option<String>,
    pub standing: Standing,
    /// The Model its requests name, once it has one.
    pub model: Option<String>,
    /// The effort level its requests carry, once it started and when that is known.
    pub effort: Option<String>,
    /// It works in a worktree of its own.
    pub isolated: bool,
    /// Its tokens, while it runs once a reply told some, and how long it has run, or ran. A call
    /// that got no agent of its own has neither, nor has a stopped one.
    pub tokens: Option<u64>,
    pub time: Option<Duration>,
    /// How long ago a running agent started or last completed a block of a reply.
    pub idle: Duration,
    /// Its ID, once it started, or that of the earlier run's agent whose saved result it was given.
    pub id: Option<String>,
    /// The agent type its call named.
    pub kind: Option<String>,
    /// The [`super::records::preview`] of its task and of its result, and why it failed.
    pub task: Option<String>,
    pub result: Option<String>,
    pub error: Option<String>,
    /// Its call was given the result an earlier run saved: no agent ran for it.
    pub cached: bool,
}

/// Where an agent of a [`Seen`] run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Waiting for a slot.
    Queued,
    Running,
    Done,
    Failed,
    /// The person stopped it alone.
    Skipped,
    /// Its run ended before it did.
    Stopped,
}
