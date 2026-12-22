//! An ended sub-agent kept for a message to resume it (spec f12-background-and-delegated-work
//! R19, ticket 57; fixtures/background/agent-resume-print.json and agent-resume-120x40.json; the
//! comparator's chunk-nkgzbsyw.js `agent-stopped` and chunk-r8434nwf.js `tno`): what its run
//! leaves stays in memory for the Session, and its next run goes on from it, with the message as
//! its next prompt.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::super::messaging::{self, Status};
use super::super::{
    judged, Actions, Answer, Background, Cancel, Effects, Inquiry, Meta, Notification, Reads,
    Report, SharedJudgement, Step, Told, ToolResult, TurnRequest, REJECTED,
};
use super::{Child, Final, Queued};
use crate::application::chat::USER_INTERRUPT;
use crate::domain::action::ToolUse;
use crate::domain::context::Context;
use crate::domain::permission::Places;
use crate::domain::session::Message;
use crate::domain::turn::Reply;
use crate::domain::turn::TurnError;

/// How long a message waits for the run of a sub-agent that was stopped to end.
const WINDING_DOWN: Duration = Duration::from_secs(10);

/// What one run of a sub-agent leaves to go on from: its conversation, up to its last reply or,
/// without one, its last request, what it has read of the files, and the answered calls of its
/// runs so far, which its next notification counts on from.
pub(super) struct Ran {
    pub(super) history: Vec<Message>,
    pub(super) reads: Reads,
    pub(super) calls: usize,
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
    /// It goes on from a run that ended with the message waiting, so that its notification names
    /// no call (agent-resume-print.json, p-race).
    pub(super) continued: bool,
    /// The worktree kept for it, where it goes on working.
    pub(super) worktree: Option<(PathBuf, String)>,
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
/// it goes on where it started (`apart`, chunk-r8434nwf.js, worktreeCleanlyRemoved; read from
/// source, unmeasured), and one whose worktree was kept goes on in it.
pub(super) fn keep(mut child: Child, left: Left, apart: Apart) {
    child.place.release();
    child.isolated = false;
    child.resumed = None;
    if let (None, Some((context, places))) = (&left.worktree, apart) {
        child.context = context;
        judged(&child.judgement).places = places;
    }
    let inbox = child.inbox.clone();
    inbox.keep(Box::new(Kept {
        child,
        file: left.file,
        ran: left.ran,
        interrupted: left.interrupted,
        foreground: left.foreground,
        worktree: left.worktree,
    }));
}

impl<E: Effects> Actions<E> {
    /// Readies the ended sub-agent `id` to run again with `message` as its next prompt, asked for
    /// by the SendMessage call `call`, or going on by itself from a run that ended with the
    /// message waiting. Otherwise why it cannot.
    pub(in super::super) fn resumption(
        &mut self,
        id: &str,
        message: &str,
        call: Option<&str>,
    ) -> Result<Queued, &'static str> {
        let listed = self.agents.listed.iter().find(|agent| agent.id == id);
        let inbox = listed.ok_or("nothing was kept of it")?.inbox().clone();
        let kept = inbox.take_kept(WINDING_DOWN);
        let kept = *kept.ok_or("nothing was kept of its last run to go on from")?;
        let Kept {
            mut child,
            file,
            ran,
            interrupted,
            foreground,
            worktree,
        } = kept;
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
        appended.push(Message::User(messaging::framed(message)));
        let mut messages = ran.history;
        messages.extend(appended.iter().cloned());
        child.resumed = Some(Box::new(Resumed {
            messages,
            appended,
            calls,
            reads: ran.reads,
            continued: call.is_none(),
            worktree,
        }));
        child.turn = child.turn.fresh();
        child.prompt = message.to_owned();
        if let Some(call) = call {
            call.clone_into(&mut child.call);
        }
        child.place = self.agents.resumed_place();
        inbox.reopen();
        if let Some(listed) = self.agents.listed.iter_mut().find(|agent| agent.id == id) {
            listed.resume(child.started);
        }
        Ok(Queued {
            call: child.call.clone(),
            description: child.description.clone(),
            file,
            child,
        })
    }

    /// A sub-agent whose run ended, completed or failed, with a message still waiting goes on
    /// with it, one message a run (agent-resume-print.json, p-race and p-race-two): the task of
    /// that next run, which is queued and, for a Client that starts sub-agents at once, started.
    pub(super) fn continue_agent(&mut self, id: &str) -> Option<Background> {
        let listed = self.agents.listed.iter().find(|agent| agent.id == id)?;
        if !matches!(listed.status, Status::Completed | Status::Failed)
            || listed.inbox().stopped_by_person()
        {
            return None;
        }
        let message = listed.inbox().next_waiting()?;
        let queued = self.resumption(id, &message, None).ok()?;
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
/// (agent-resume-print.json, p-nobg), or why there is none (read from source, unmeasured).
fn answered(call: &ToolUse, end: &Result<Final, String>) -> ToolResult {
    let text = match end {
        Ok(report) => {
            let first = serde_json::json!({"success": true, "message": RESUMED_WITHIN});
            format!("{first}\n{}", super::handed_back(&report.text))
        }
        Err(reason) => serde_json::json!({"success": false,
            "message": format!("The resumed agent ended without a final report: {reason}")})
        .to_string(),
    };
    ToolResult {
        text_block: true,
        ..ToolResult::ran(&call.id, text, None)
    }
}

/// Runs the sub-agent `queued`, which the SendMessage `call` resumed with background tasks off,
/// within that call: the call's result and how it is reported. Its records are those of a task
/// that runs to its end within the call, and it is kept again.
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
) -> Result<(ToolResult, Report), TurnError> {
    let Queued {
        child,
        file,
        description,
        ..
    } = queued;
    let mut task = child.task(&call.id, &description, file.clone(), None);
    task.running = vec![task.shell.clone()];
    observe(Step::Began(&task), Meta::Ordinary);
    let mut run = None;
    let ended = super::drive(
        actions,
        &child,
        &call.id,
        false,
        send,
        cancel,
        denials,
        before,
        ask,
        &mut |_, _| Ok(()),
        observe,
        &mut run,
    )?;
    let end = match ended {
        super::Ended::Stopped => {
            actions.agents.mark(&child.turn.id, Status::Killed);
            return Ok((ToolResult::not_run(&call.id, REJECTED), Report::Rejected));
        }
        super::Ended::Completed(text, tokens, calls) => Ok(Final {
            text,
            tokens,
            tool_uses: calls,
            duration_ms: child.started.elapsed().as_millis() as u64,
        }),
        super::Ended::Failed(reason) | super::Ended::Terminated(reason) => Err(reason),
    };
    let status = match end {
        Ok(_) => Status::Completed,
        Err(_) => Status::Failed,
    };
    actions.agents.mark(&child.turn.id, status);
    let result = answered(call, &end);
    let ended = child.task(&call.id, &description, file.clone(), Some(end.clone()));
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
    if let Some(ran) = run {
        let left = Left {
            ran,
            interrupted: false,
            foreground: true,
            file: Some(file),
            worktree: None,
        };
        keep(child, left, None);
    }
    Ok((result, report))
}
