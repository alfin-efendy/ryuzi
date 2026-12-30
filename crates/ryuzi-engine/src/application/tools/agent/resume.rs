//! An ended sub-agent kept for a message to resume it (spec f12-background-and-delegated-work
//! R19, ticket 57; fixtures/background/agent-resume-print.json and agent-resume-120x40.json; the
//! comparator's chunk-nkgzbsyw.js `agent-stopped` and chunk-r8434nwf.js `tno`): what its run
//! leaves stays in memory for the Session, and its next run goes on from it, with the message as
//! its next prompt.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::super::messaging::{self, Inbox, Sent, Status};
use super::super::{
    judged, Actions, Answer, Background, Cancel, Effects, Inquiry, Meta, Notification, Reads,
    Report, SharedJudgement, Step, Told, ToolResult, TurnRequest, REJECTED,
};
use super::observers::Tap;
use super::{Child, Final, Queued};
use crate::application::chat::USER_INTERRUPT;
use crate::domain::action::{Content, ToolUse};
use crate::domain::context::{Context, RestoredSkills};
use crate::domain::permission::{DeclaredMode, Places};
use crate::domain::session::{ContextAnchor, Message};
use crate::domain::turn::{Reply, TurnError};
use crate::domain::worktree;
use serde_json::Value;

/// How long a message waits for the run of a sub-agent that was stopped to end.
pub(in super::super) const WINDING_DOWN: Duration = Duration::from_secs(10);

/// Why a run that ended without leaving anything is not gone on from.
const NOTHING_KEPT: &str = "nothing was kept of its last run to go on from";

/// What one run of a sub-agent leaves to go on from: its conversation, up to its last reply or,
/// without one, its last request, what it has read of the files, and the answered calls of its
/// runs so far, which its next notification counts on from, and what watched it.
pub(super) struct Ran {
    pub(super) history: Vec<Message>,
    pub(super) reads: Reads,
    pub(super) calls: usize,
    pub(super) tap: Option<Tap>,
    pub(super) condensed: Condensed,
}

/// What the summaries of a teammate's history go by, and what they leave to its later requests.
#[derive(Clone, Default)]
pub(super) struct Condensed {
    /// The size of the history, as the last reply reported it.
    pub(super) reported: ContextAnchor,
    /// The Skills loaded in what was summarized (team-interrupt-120x40.json, t-compact-skill).
    pub(super) skills: RestoredSkills,
}

impl Condensed {
    /// `context` with the instructions of those Skills, as the main conversation has them.
    pub(super) fn restored(&self, context: &Arc<Context>) -> Arc<Context> {
        let mut context = context.clone();
        if self.skills != RestoredSkills::default() {
            if let Some(environment) = &mut Arc::make_mut(&mut context).environment {
                self.skills.prepend_to(environment);
            }
        }
        context
    }
}

/// The context and places a sub-agent had before it moved into a worktree of its own.
pub(super) type Apart = Option<(Arc<Context>, Places)>;

/// Those of a sub-agent with `context` and `judgement`, when it is to run `isolated`.
pub(super) fn apart(isolated: bool, context: &Arc<Context>, judgement: &SharedJudgement) -> Apart {
    isolated.then(|| (context.clone(), judged(judgement).places.clone()))
}

/// An ended sub-agent: what its next run starts from.
pub(in super::super) struct Kept {
    child: Child,
    /// The output file its launch named, if it had one.
    file: Option<PathBuf>,
    ran: Ran,
    /// It was stopped before its end.
    interrupted: bool,
    /// It ran within its Agent call, so that its next run counts from its own start
    /// (agent-resume-print.json, p-fg).
    foreground: bool,
    /// The worktree kept for it.
    worktree: Option<(PathBuf, String)>,
    /// Its own worktree that was removed, which its next run is told.
    removed: Option<PathBuf>,
}

impl Kept {
    /// The lines that name the worktree kept for it, each after a line feed.
    pub(in super::super) fn worktree(&self) -> String {
        super::worktree_lines(self.worktree.as_ref())
    }
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Kept")
    }
}

/// What the next run of a resumed sub-agent starts from.
pub(super) struct Resumed {
    /// Its whole conversation: the history, then what this run adds before its first request.
    pub(super) messages: Vec<Message>,
    /// What this run adds: the interruption of a stopped run, then the message.
    pub(super) appended: Vec<Message>,
    /// The answered calls of its runs before this one.
    pub(super) calls: usize,
    pub(super) reads: Reads,
    pub(super) condensed: Condensed,
    /// It goes on from a run that ended with the message waiting, so that its notification names
    /// no call (agent-resume-print.json, p-race).
    pub(super) continued: bool,
    /// The worktree kept for it, where it goes on working.
    pub(super) worktree: Option<(PathBuf, String)>,
    /// What locks that worktree for it until this run is over.
    _held: Option<Box<dyn Any + Send>>,
    /// The inbox of the sub-agent whose message started this run, if one's did, which hears of
    /// its end while it runs itself (sub-agent-messages-print.json, p-ended-round).
    pub(super) resumer: Option<Inbox>,
    /// Which of the sub-agent's runs this is ([`Inbox::reopen`]).
    pub(super) run: usize,
}

/// How a run that is kept ended.
pub(super) struct Left {
    pub(super) ran: Ran,
    pub(super) interrupted: bool,
    pub(super) foreground: bool,
    pub(super) file: Option<PathBuf>,
    pub(super) worktree: Option<(PathBuf, String)>,
}

/// Keeps `child` in its inbox for a later message, as its run `left` it. It gives up its place
/// among the running sub-agents. A sub-agent whose worktree was removed with nothing changed in
/// it goes on as one that had none (`apart`), and is told so
/// (fixtures/background/agent-shell-offer-120x40.json, resume-fork-clean and resume-plain-clean),
/// and one whose worktree was kept goes on in it.
pub(super) fn keep(mut child: Child, mut left: Left, apart: Apart) {
    child.place.release();
    child.isolated = false;
    child.resumed = None;
    // Its next run is no call's to wait for.
    child.awaited = None;
    child.tap = left.ran.tap.take();
    let mut removed = None;
    if let (None, Some((context, places))) = (&left.worktree, apart) {
        child.context = context;
        let left = std::mem::replace(&mut judged(&child.judgement).places, places);
        removed = left.root().map(Path::to_path_buf);
    }
    let inbox = child.inbox.clone();
    let within = left.foreground;
    inbox.keep(Box::new(Kept {
        child,
        file: left.file,
        ran: left.ran,
        interrupted: left.interrupted,
        foreground: left.foreground,
        worktree: left.worktree,
        removed,
    }));
    // A background run's worker closes its inbox at the run's end ([`Actions::run_agent`]); one
    // that ran within its call has no worker, and has ended.
    if within {
        inbox.close();
    }
}

impl<E: Effects> Actions<E> {
    /// Readies the ended sub-agent `id`, whose inbox is `inbox`, to run again with `message` as its
    /// next prompt, asked for by the SendMessage call `call` of a conversation that hands it the
    /// permission modes `modes` ([`Actions::modes_handed_on`]), or going on by itself from a run
    /// that ended with the message waiting. Otherwise why it cannot.
    pub(in super::super) fn resumption(
        &mut self,
        id: &str,
        inbox: &Inbox,
        message: &Sent,
        call: Option<&str>,
        modes: Vec<DeclaredMode>,
    ) -> Result<Queued, String> {
        let kept = inbox.take_kept(WINDING_DOWN);
        let kept = kept.ok_or(NOTHING_KEPT)?;
        let worktree = kept.worktree.as_ref().map(|(path, _)| path);
        // Before the look at the folder, which a cleanup of old ones may be taking away.
        let held = worktree.and_then(|path| self.effects.hold_agent_worktree(path));
        // It would work in a folder that is not there (chunk-r8434nwf.js, worktree_gone; read
        // from source, unmeasured).
        if (worktree.or(kept.child.folder.as_ref())).is_some_and(|path| !self.effects.is_dir(path))
        {
            inbox.keep(kept);
            return Err("the worktree it worked in no longer exists".to_owned());
        }
        let mut kept = kept;
        // A run that goes on by itself stays on the route it had.
        if call.is_some() {
            if let Err(why) = super::elsewhere::released_again(self, &mut kept.child) {
                inbox.keep(kept);
                return Err(why);
            }
        }
        let Kept {
            mut child,
            file,
            ran,
            interrupted,
            foreground,
            worktree,
            removed,
        } = *kept;
        let session = self.session.as_ref().map(|(id, _)| id.clone());
        let cwd = self.cwd();
        let session = session.as_deref().unwrap_or_default();
        let file = match file {
            Some(file) => file,
            None => (self.effects)
                .agent_output(id, &cwd, session)
                .ok()
                .or_else(|| self.effects.agent_output_path(id, &cwd, session))
                .unwrap_or_default(),
        };
        let mut calls = ran.calls;
        if foreground {
            child.started = Instant::now();
            calls = 0;
        }
        let mut appended = Vec::new();
        if interrupted {
            appended.push(Message::User(USER_INTERRUPT.to_owned()));
        }
        appended.push(Message::User(message.framed()));
        if let Some(from) = removed {
            // A run apart follows the conversation's folder, which may have changed since; one
            // within the send, or that another sub-agent resumes, keeps the folder of its launch.
            let launched = judged(&child.judgement)
                .places
                .root()
                .map(Path::to_path_buf);
            let follows = !self.agents.foreground && self.agent_owner.is_none();
            let to = launched.filter(|_| !follows).unwrap_or(cwd);
            let linked = self.effects.place(&to).linked;
            let update = worktree::agent_moved_out(&to, &from, linked);
            appended.push(Message::System(update));
        }
        let mut messages = ran.history;
        messages.extend(appended.iter().cloned());
        if let Some(tap) = &child.tap {
            tap.again(id);
        }
        child.resumed = Some(Box::new(Resumed {
            messages,
            appended,
            calls,
            reads: ran.reads,
            condensed: ran.condensed,
            continued: call.is_none(),
            worktree,
            _held: held,
            resumer: self.inbox().filter(|_| call.is_some()).cloned(),
            run: inbox.reopen(child.started),
        }));
        // The conversation sent it a message, so it has SendMessage now.
        child.continuable = true;
        child.turn = child.turn.fresh();
        child.prompt = message.prompt();
        if let Some(call) = call {
            call.clone_into(&mut child.call);
        }
        child.place = self.agents.resumed_place();
        judged(&child.judgement).resume_in(&judged(&self.session_judgement()), modes, child.mode);
        Ok(Queued {
            call: child.call.clone(),
            description: child.description.clone(),
            file,
            child,
        })
    }

    /// Readies the teammate `id`, which left the team and whose run is kept in `run`, to go on from
    /// it with `prompt`, asked for by the SendMessage call `call`: what starts it, the handle that
    /// stops it and how many messages its conversation had. Otherwise why it cannot. Unlike a
    /// sub-agent it is not told that it was stopped
    /// (fixtures/background/team-lifecycle-120x40.json, t-x-busy).
    pub(in super::super) fn rejoining(
        &mut self,
        id: &str,
        run: &Inbox,
        prompt: String,
        call: &str,
    ) -> Result<(Queued, Cancel, usize), String> {
        let mut kept = run.take_kept(WINDING_DOWN).ok_or(NOTHING_KEPT)?;
        // One that ran on another Provider goes back there under a yes that stands (ADR 0100).
        if let Err(why) = super::elsewhere::released_again(self, &mut kept.child) {
            run.keep(kept);
            return Err(why);
        }
        let Kept { mut child, ran, .. } = *kept;
        let prior = ran.history.len();
        let message = Message::User(prompt);
        let mut messages = ran.history;
        messages.push(message.clone());
        if let Some(tap) = &child.tap {
            tap.again(id);
        }
        child.resumed = Some(Box::new(Resumed {
            messages,
            appended: vec![message],
            calls: ran.calls,
            reads: ran.reads,
            condensed: ran.condensed,
            continued: false,
            worktree: None,
            _held: None,
            resumer: None,
            run: run.reopen(child.started),
        }));
        let cancel = Cancel::for_teammate();
        child.mate = Some(cancel.clone());
        child.turn = child.turn.fresh();
        call.clone_into(&mut child.call);
        // It has the Session's permissions as they are now, whatever mode its definition names.
        let session = self.session_judgement();
        judged(&child.judgement).resume_in(&judged(&session), Vec::new(), None);
        let queued = Queued {
            call: child.call.clone(),
            description: child.description.clone(),
            file: PathBuf::new(),
            child,
        };
        Ok((queued, cancel, prior))
    }

    /// A sub-agent whose run completed with a message still waiting goes on with it, one message a
    /// run (agent-resume-print.json, p-race and p-race-two): the task of that next run, which is
    /// queued and, for a Client that starts sub-agents at once, started. One whose run failed goes
    /// on only with a message sent after that; what waited before waits for the next send
    /// (chunk-60gqakxs.js `Nqs`, chunk-apeq4vjx.js `jDe`; read from source, unmeasured).
    pub(super) fn continue_agent(&mut self, id: &str, inbox: &Inbox) -> Option<Background> {
        let (message, was) = inbox.goes_on()?;
        let Ok(queued) = self.resumption(id, inbox, &message, None, Vec::new()) else {
            // The next send is told why it cannot go on.
            inbox.wait_on(message);
            inbox.stays(was);
            return None;
        };
        let task = queued.task(None, Vec::new());
        self.agents.resumed.push_back(queued);
        let task = Background {
            running: self.running_tasks(),
            ..task
        };
        self.start_agents();
        Some(task)
    }
}

/// What the answer to a send says before the report of the sub-agent it ran within itself:
/// Ryuzi's words after the comparator's first (agent-resume-print.json, p-nobg).
const RESUMED_WITHIN: &str = "Resumed agent. Its final report follows this JSON.";

/// The answer to a send that ran its recipient within itself, which ended with `end`: the report
/// framed as a foreground Agent call's hand-back, without the ID and usage lines
/// (agent-resume-print.json, p-nobg), or why there is none (read from source, unmeasured),
/// with the `advice` that follows a refusal.
fn answered(call: &ToolUse, end: &Result<Final, String>, advice: &str) -> ToolResult {
    let text = match end {
        Ok(report) => {
            let first = serde_json::json!({"success": true, "message": RESUMED_WITHIN});
            format!("{first}\n{}", super::handed_back(&report.text))
        }
        Err(reason) => serde_json::json!({"success": false,
            "message": format!("The resumed agent ended without a final report: {reason}{advice}")})
        .to_string(),
    };
    ToolResult {
        text_block: true,
        ..ToolResult::ran(&call.id, text, None)
    }
}

/// The tools the calls of `history` name, each once, in the order they were first used.
fn tools_used(history: &[Message]) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    let blocks = history.iter().filter_map(|message| match message {
        Message::AssistantBlocks(blocks) => Some(blocks),
        _ => None,
    });
    for block in blocks.flatten() {
        if let Content::ToolUse(tool) = block {
            if !names.contains(&tool.name.as_str()) {
                names.push(&tool.name);
            }
        }
    }
    names
}

/// Runs the sub-agent `queued`, which the SendMessage `call` resumed with background tasks off,
/// within that call: the call's result, how it is reported and, when it hands a report back, what
/// the records keep of the call. Its records are those of a task that runs to its end within the
/// call, and it is kept again. An interruption stops it, and the next message resumes it as one
/// that was stopped.
#[allow(clippy::too_many_arguments)]
pub(in super::super) fn run_within<E: Effects>(
    actions: &mut Actions<E>,
    queued: Queued,
    call: &ToolUse,
    report: Report,
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    cancel: &Cancel,
    denials: &mut Vec<ToolUse>,
    before: &mut super::super::BeforeTool<'_>,
    ask: &mut dyn FnMut(&ToolUse, Inquiry<'_>) -> Answer,
    observe: &mut dyn FnMut(Step<'_>, Meta),
) -> Result<(ToolResult, Report, Option<Value>), TurnError> {
    let Queued {
        mut child,
        file,
        description,
        ..
    } = queued;
    let mut task = child.task(&call.id, &description, file.clone(), None);
    task.running = vec![task.shell.clone()];
    observe(Step::Began(&task), Meta::Ordinary);
    let tap = child.tap.take();
    let mut run = None;
    // It works where its first run did, not where the sender does.
    let folder = child.folder.clone().map(Arc::new);
    let outer = std::mem::replace(&mut actions.agents.worktree_root, folder);
    let mut held = super::Held::open(actions.agents.keep.as_ref(), &task);
    let unopened = held.unopened.take();
    let ended = super::drive(
        actions,
        &mut child,
        &call.id,
        false,
        &mut super::recorded(&unopened, send),
        cancel,
        denials,
        before,
        ask,
        &mut |message, detail| held.record(message, detail),
        observe,
        tap,
        &mut run,
    );
    held.ended(&ended);
    actions.agents.worktree_root = outer;
    let advice = match &ended {
        Ok(super::Ended::Terminated(_, advice)) => *advice,
        _ => "",
    };
    let (end, cut) = match ended {
        Ok(super::Ended::Completed(text, tokens, calls)) => {
            let report = Final {
                text,
                tokens,
                tool_uses: calls,
                duration_ms: child.started.elapsed().as_millis() as u64,
            };
            (Some(Ok(report)), None)
        }
        Ok(super::Ended::Failed(reason) | super::Ended::Terminated(reason, _)) => {
            (Some(Err(reason)), None)
        }
        Ok(super::Ended::Stopped) => (None, None),
        Err(error) => (None, Some(error)),
    };
    let status = match &end {
        Some(Ok(_)) => Status::Completed,
        Some(Err(_)) => Status::Failed,
        None => Status::Killed,
    };
    let (inbox, number) = (child.inbox.clone(), child.run());
    let record = match (&end, &run) {
        (Some(Ok(report)), Some(ran)) => {
            let to = call.text("to").unwrap_or_default();
            let tools = tools_used(&ran.history);
            let id = &child.turn.id;
            Some(messaging::handed_back(to, id, &report.text, &tools))
        }
        _ => None,
    };
    let mut ended = child.task(&call.id, &description, file.clone(), end.clone());
    if let Some(launched) = &mut ended.launched {
        launched.handed_back.clone_from(&record);
    }
    if let Some(ran) = run {
        let resumed = child.resumed.as_ref();
        let left = Left {
            ran,
            interrupted: end.is_none(),
            foreground: true,
            file: Some(file),
            worktree: resumed.and_then(|resumed| resumed.worktree.clone()),
        };
        keep(child, left, None);
    }
    inbox.close();
    inbox.finish(number, status);
    let Some(end) = end else {
        observe(Step::Stopped(&ended), Meta::Ordinary);
        return match cut {
            Some(error) => Err(error),
            None => Ok((
                ToolResult::not_run(&call.id, REJECTED),
                Report::Rejected,
                None,
            )),
        };
    };
    let result = answered(call, &end, advice);
    let notification = Notification {
        told: Told::Ended,
        prompt: String::new(),
        notice: String::new(),
        summary: String::new(),
        code: i32::from(end.is_err()),
        ended,
        agent: false,
        workflow: false,
        event: None,
    };
    observe(Step::Ended(&notification), Meta::Ordinary);
    Ok((result, report, record))
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::{call, places, reply, Memory};
    use super::super::super::Grant;
    use super::*;
    use crate::domain::permission::Policy;

    /// A sub-agent whose kept worktree was removed since is not resumed into a folder that is
    /// not there: the send says why. It stays kept, and once the folder is back a send resumes
    /// it (chunk-r8434nwf.js, worktree_gone; read from source, unmeasured).
    #[test]
    fn a_sub_agent_whose_worktree_is_gone_is_not_resumed() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        let input =
            r#"{"name":"alpha","description":"Work","prompt":"Look.","run_in_background":false}"#;
        super::super::run(
            &mut actions,
            &call("a", "Agent", input),
            Grant::Mode,
            &mut |_| Ok(reply(vec![Content::Text("Report.".into())], "end_turn")),
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        let worktree = PathBuf::from(r"D:\p\ws\.ryuzi\worktrees\agent-a");
        let inbox = actions.agents.known.sub_agents()[0].inbox().clone();
        let mut kept = inbox.take_kept(Duration::ZERO).unwrap();
        kept.worktree = Some((worktree.clone(), "worktree-agent-a".into()));
        inbox.keep(kept);
        let message = call("s", "SendMessage", r#"{"to":"alpha","message":"Again."}"#);
        let (refused, _, record) = actions.run_messaging(&message, Grant::Mode);
        assert!(
            refused.content.contains("worktree it worked in no longer"),
            "{}",
            refused.content
        );
        assert!(record.is_none() && !actions.agents.has_launches());
        actions.effects.folders.push(worktree);
        let (resumed, _, _) = actions.run_messaging(&message, Grant::Mode);
        assert!(
            resumed.content.contains("Resuming agent alpha"),
            "{}",
            resumed.content
        );
    }

    /// A message that waited for a run which cannot go on is not lost: it waits on, and once the
    /// worktree is back it follows the next send.
    #[test]
    fn a_waiting_message_outlasts_a_refused_continuation() {
        let (mut memory, mut other) = (Memory::default(), Memory::default());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        let input = r#"{"name":"alpha","description":"Work","prompt":"Look."}"#;
        super::super::run(
            &mut actions,
            &call("a", "Agent", input),
            Grant::Mode,
            &mut |_| panic!("the launch only queues work"),
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        let alpha = actions.agents.known.sub_agents().remove(0);
        let (id, inbox) = (alpha.id.clone(), alpha.inbox().clone());
        let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
        let message = call("s", "SendMessage", r#"{"to":"alpha","message":"Again."}"#);
        let told = worker.run_agent(
            &cancel,
            &mut |_, _, _| {
                actions.run_messaging(&message, Grant::Mode);
                Ok(reply(vec![Content::Text("Report.".into())], "end_turn"))
            },
            &mut |_, _| Ok(()),
            &mut |_, _| Answer::No,
            &mut |_, _, _| None,
        );
        let mut kept = inbox.take_kept(Duration::ZERO).unwrap();
        let worktree = PathBuf::from(r"D:\p\ws\.ryuzi\worktrees\agent-a");
        kept.worktree = Some((worktree, "worktree-agent-a".into()));
        inbox.keep(kept);
        actions.finish_agent(&id, told);
        assert!(!actions.agents.has_launches());
        assert_eq!(inbox.waiting(), 1);
    }
}
