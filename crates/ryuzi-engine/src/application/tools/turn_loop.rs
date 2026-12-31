//! Drive the tool rounds of a Turn, including hooks and result recording.

use super::super::session::ToolRecord;
use super::*;
use crate::domain::journal::push_message;
use crate::domain::observer::Item;
use crate::domain::shell_diff::ShellDiff;
use crate::domain::turn::{self, Unfinished};
use crate::domain::worktree::resuming::Stay;

/// What a running Turn reports about its calls.
#[derive(Debug)]
pub enum Step<'a> {
    /// The call with this ID is about to run.
    Running(&'a str),
    /// A TaskStop call or the end of a foreground Agent stopped this command before the
    /// enclosing call's Answered.
    Stopped(&'a Background),
    /// A Bash or Monitor call started this background command, or an Agent call launched
    /// this sub-agent in the background; the enclosing call's Answered follows.
    Began(&'a Background),
    /// A background command ended by itself, or a monitor was stopped at its timeout, and that
    /// was taken up: the notification the Turn's next request, or else a Turn of its own,
    /// delivers. A background sub-agent ended: its notification is the prompt of a Turn of its
    /// own.
    Ended(&'a Notification),
    /// Under print mode's entrypoint: a foreground Agent call's sub-agent starts, without an end
    /// in its `launched`, or ended, with it; the call's Answered follows.
    Delegated(&'a Background),
    /// Under print mode's entrypoint: a sub-agent's reply asked for this tool use. In the shell:
    /// what a sub-agent that completed within its call came to; the call's Answered follows.
    Progress(&'a agent::Progress),
    /// A call ran or was refused: its result, and how it is reported.
    Answered(&'a ToolUse, &'a ToolResult, &'a Report),
    /// The read that just ran attached these files, named relative to the working directory.
    Loaded(&'a str, &'a [String]),
    /// The conversation's next request carries this report of an observer.
    Reported(&'a agent::observers::Report),
    /// A foreground sub-agent's conversation starts with this prompt; its calls' Answered
    /// follow as [`Step::AgentAnswered`], and the Agent call's own Answered ends it.
    AgentStarted(&'a agent::Subagent),
    /// A call of the running foreground sub-agent ran or was refused.
    AgentAnswered(&'a ToolUse, &'a ToolResult, &'a Report),
    /// The stream of the running foreground sub-agent reported this, when it runs on a thread of
    /// its own ([`agent::Awaited`]).
    AgentPart(&'a crate::domain::turn::Event),
    /// Such a sub-agent replied: its text and its blocks.
    AgentReply(&'a str, &'a [Content]),
    /// This message of a sub-agent joined the main conversation's Turn, as the Model is sent it.
    Messaged(&'a str),
    /// Such a sub-agent ended within its call, having used this in all.
    AgentSpent(&'a crate::domain::turn::Usage),
    /// The Turn goes on from a reply of this Model that stopped before it was finished.
    GoingOn(Unfinished, &'a str),
    /// The interactive Turn is ready to send its results. Take submitted
    /// prompts only here, after all the calls have been decided.
    TakePrompts(&'a mut Result<Vec<WaitingPrompt>, String>),
}

/// A prompt joining the tool results and the hook notes that follow the batch.
#[derive(Debug)]
pub struct WaitingPrompt {
    pub block: Content,
    pub notes: Vec<Message>,
}

/// What a sub-agent, a workflow's agent included, is told when the person refused its call: the
/// recorded first sentence (fixtures/background/agent-modes-120x40.json, texts.refused), the rest
/// Ryuzi's own words.
const REFUSED: &str = "Permission for this tool use was denied. The user refused this call, so \
                       it changed nothing. Try another way to do your task, or say in your final \
                       message what you could not do.";
/// The same with the words the person added to the No, which follow it (chunk-9mrg4cy5.js,
/// `cancelAndAbort`; not recorded).
const REFUSED_WITH: &str = "Permission for this tool use was denied. The user refused this call, \
                            so it changed nothing, and said:\n";

/// The result of a whole call in a reply the Provider's safety check stopped. The comparator had
/// started such a call; Ryuzi starts none before its reply ends (fixtures/print/
/// unfinished-reply.json, main-refusal-text-call-1).
const REFUSED_CALL: &str = "Not run: the response that made this tool call was stopped by a \
                            safety classifier.";

// fixtures/sessions/waiting-prompts-120x40.json. The journal keeps the same
// UserBlocks as the request. Only the transcript removes the wrapper.
const WAITING_PREFIX: &str = "The user sent a new message while you were working:\n";
const WAITING_SUFFIX: &str = "\n\nThis is how Ryuzi surfaces messages the user sends mid-turn — \
    within the running turn, often alongside the next tool result, rather than as a separate \
    conversation turn. Address the message above as you continue this turn.";

pub fn waiting_blocks(prompts: &[String]) -> Vec<Content> {
    prompts
        .iter()
        .enumerate()
        .map(|(i, prompt)| {
            let end = if i + 1 == prompts.len() { "" } else { "\n" };
            Content::Text(format!("{WAITING_PREFIX}{prompt}{WAITING_SUFFIX}{end}"))
        })
        .collect()
}

/// The response a PostToolUse hook gets for a Bash call of print mode's main conversation that
/// started its command in the background, `began`: the start's object, as the user record and
/// the journal keep it (fixtures/background/background-task-read-print.json, bs-read-ended,
/// hooks.note). A sub-agent's call, a sub-agent's launch and the shell, which nothing recorded,
/// get none.
fn background_response(
    call: &ToolUse,
    began: Option<&Background>,
    model: &str,
    print_main: bool,
) -> Option<Value> {
    began
        .filter(|began| print_main && call.name == "Bash" && began.launched.is_none())
        .map(|began| start_record(call, began, model, Entrypoint::Print))
}

pub fn delivered_prompt(text: &str) -> Option<&str> {
    let body = text.strip_prefix(WAITING_PREFIX)?;
    body.strip_suffix('\n')
        .unwrap_or(body)
        .strip_suffix(WAITING_SUFFIX)
}

/// A Turn's outcome after its tool loop.
#[derive(Debug, Clone)]
pub struct Turn {
    /// The last reply, with the usage and request count of every request of the Turn.
    pub reply: Reply,
    /// The messages the Turn added after its prompt: each reply's blocks and the results that
    /// answered its tool uses.
    pub messages: Vec<Message>,
    /// The calls that were denied, in order.
    pub denials: Vec<ToolUse>,
    /// Whether a call was refused by the user or interrupted, which stopped the Turn; its last
    /// message then holds the rejection.
    pub stopped: bool,
    pub plan_rejected: bool,
    /// Why the last reply stopped before it was finished, once the Turn could not go on from it:
    /// the Turn failed.
    pub unfinished: Option<Unfinished>,
}

/// What takes up the background commands' ends while a request is out ([`Actions::ended_now`]).
pub type EndsNow<'a> = dyn FnMut() -> Vec<Notification> + 'a;
pub type SaveCompaction<'a> =
    dyn FnMut(String, super::super::chat::CompactionMetadata) -> Result<(), TurnError> + 'a;

pub enum TurnRequest<'a> {
    /// History to send, denials to retain if a limit stops this round, and what takes up the
    /// background commands' ends while the request is out.
    Conversation(
        &'a [Message],
        &'a [ToolUse],
        &'a mut EndsNow<'a>,
        &'a [Message],
        &'a mut SaveCompaction<'a>,
    ),
    WebFetch(&'a str),
    /// A separate conversation pinned to this Turn's actual responder: a helper's, or a
    /// sub-agent's with its turn, and whether that sub-agent runs apart from the Turn, launched
    /// in the background, so that its usage is the run's and not the Turn's.
    Isolated(
        super::super::chat::Request,
        Option<&'a super::super::chat::AgentTurn>,
        bool,
    ),
}

pub enum RecordDetail<'a> {
    Message(super::super::session::MessageDetail),
    Tool(super::super::session::ToolRecord<'a>),
    Report(&'a Report),
    Directories,
    /// A move of the working directory, with the worktree the Session is in after it.
    Moved(Option<Stay>),
    PlanWrite(&'a Change, Option<PlanFileId>),
    Review(crate::domain::journal::PlanReview),
    Exit(Option<String>, Mode),
}

pub type RecordMessage<'a> =
    dyn FnMut(&Message, Option<RecordDetail<'_>>) -> Result<(), String> + 'a;

#[cfg(test)]
pub fn run_turn<E: Effects>(
    actions: &mut Actions<E>,
    messages: &[Message],
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    ask: &mut dyn FnMut(&ToolUse, Inquiry<'_>) -> Answer,
    observe: &mut dyn FnMut(Step<'_>),
    cancel: &Cancel,
    record: &mut RecordMessage<'_>,
) -> Result<Turn, TurnError> {
    run_with_hooks(
        actions,
        messages,
        send,
        ask,
        &mut |step, _| observe(step),
        cancel,
        record,
        &mut |_, _, _| None,
        &mut 0,
    )
}

/// What the journal keeps of `report` beside the text of the call's result, where a transcript made
/// from the records needs it. A rejection of a call the Turn was not `stopped` at is the user's No.
fn reported(call: &ToolUse, report: &Report, stopped: bool) -> Option<ToolRecord<'static>> {
    use super::super::session::Refused;
    use serde_json::json;
    Some(match report {
        Report::Rejected if !stopped => ToolRecord::Rejected,
        Report::RedirectionDenied(source) => ToolRecord::Refused(Refused::Redirection(*source)),
        Report::Searched { requests, .. } => ToolRecord::Used(json!({
            "query": call.text("query"),
            "searchCount": requests,
        })),
        Report::Fetched { receipt, .. } => ToolRecord::Used(json!({
            "url": call.text("url"),
            "bytes": receipt.bytes,
            "status": receipt.status,
        })),
        Report::Worktree { record, .. } => ToolRecord::Used(record.clone()),
        _ => return None,
    })
}

pub(super) type Capture<'a> = Option<&'a mut Option<Completion<'static>>>;
/// The hooks of a call, given its mode and whether a sub-agent made it.
pub(super) type BeforeTool<'a> = dyn FnMut(&ToolUse, Mode, bool) -> Option<hooks::ToolHooks> + 'a;

/// Runs a Turn from `messages`, the history and the prompt: sends them, and while a reply stops
/// for tool use, decides each of its calls, conformed to its tool's schema, before any effect,
/// runs or refuses it, reports it to `observe`, and sends the results with the next request,
/// followed by a system message naming any working directory an answer added, then, outside the
/// interactive shell, one with the notice of each background command that ended meanwhile,
/// which is then not notified again (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa, o19), the end
/// of a sub-agent launched in the background among them. Print mode starts the sub-agent at
/// its call, and the shell takes it over after the Turn. The history keeps each call as the
/// reply gives it ([`kept`]). A call that needs approval is put to
/// `ask`. A call the user refuses, or one interrupted by `cancel`, gets the rejection, each later
/// call of the same reply gets the cancellation without running, and the Turn stops there without
/// another request; a sub-agent is told of the refusal alone and goes on, its later calls too.
/// Words the user adds to a Yes follow the reply's results in the same message,
/// and words added to a No are the reason the refused call is given; either way the Turn goes on.
/// Every tool use the Turn adds to the history has its result: a reply that holds tool uses but
/// stopped for another reason ends the Turn with [`MISSING`] for each, except at the output limit
/// for a complete interactive Write in acceptEdits mode and for a sub-agent's whole calls.
///
/// A reply that stopped before it was finished ([`Unfinished`]) never ends the Turn as a finished
/// one: the Turn sends the note about it with the next request, and fails once its tries are
/// spent (fixtures/print/unfinished-reply.json). `refused` counts the refused replies of the
/// whole Turn, which a Stop hook's block or a reminder continues with another call of this.
///
/// Each message the Turn adds goes to `record` as soon as it is complete (ADR 0010, part 4): a
/// reply's blocks before any of its calls runs, which records each call's start, and each call's
/// result as soon as it has one. A message that cannot be recorded ends the Turn there, before
/// any further call or request.
#[allow(clippy::too_many_arguments)]
#[expect(
    clippy::cognitive_complexity,
    reason = "The tool loop itself: each round's request, decisions, runs and stops share the history, totals and denials."
)]
pub fn run_with_hooks<E: Effects>(
    actions: &mut Actions<E>,
    messages: &[Message],
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    ask: &mut dyn FnMut(&ToolUse, Inquiry<'_>) -> Answer,
    observe: &mut dyn FnMut(Step<'_>, Meta),
    cancel: &Cancel,
    record: &mut RecordMessage<'_>,
    before: &mut BeforeTool<'_>,
    refused: &mut usize,
) -> Result<Turn, TurnError> {
    use super::super::session::{MessageDetail, Refused, SkillDecision};
    use crate::domain::journal::PlanDecision;
    let capabilities = actions.judged().capabilities;
    let ask = &mut |call: &ToolUse, inquiry: Inquiry<'_>| {
        // EnterPlanMode uses the permission dialog to ask for plan approval.
        let declared = match inquiry {
            Inquiry::Collect(_) => capabilities.user_question,
            Inquiry::Plan(_) => capabilities.plan_approval,
            Inquiry::Permission(_) if call.name == plan::ENTER.name => capabilities.plan_approval,
            Inquiry::Permission(_) => capabilities.permission_question,
        };
        if declared {
            ask(call, inquiry)
        } else {
            Answer::Unanswerable
        }
    };
    let mut record = |message: &Message, change: Option<RecordDetail<'_>>| {
        record(message, change)
            .map_err(|why| TurnError::Failed(format!("the Session could not be recorded: {why}")))
    };
    let result =
        |result: &ToolResult| Message::UserBlocks(vec![Content::ToolResult(result.clone())]);
    let plan_exit = |path: Option<PathBuf>, mode| {
        let message = Message::System(plan::exited_plan_mode(path.as_deref()));
        let detail = RecordDetail::Exit(path.map(|p| p.display().to_string()), mode);
        (message, detail)
    };
    // A replacement is the current submission for reminder scans, but the
    // original prompt still names the plan file.
    let submitted = messages
        .iter()
        .rposition(|message| {
            matches!(
                message,
                Message::User(_) | Message::ExpandedPrompt { .. } | Message::UserBlocks(_)
            )
        })
        .unwrap_or(messages.len());
    let prompt = messages
        .iter()
        .rev()
        .find_map(|message| match message {
            Message::User(line) | Message::ExpandedPrompt { line, .. } => Some(line.as_str()),
            _ => None,
        })
        .unwrap_or_default();
    let mut wire = Vec::new();
    for message in messages {
        if let Message::Summary(summary) = message {
            crate::domain::journal::compact(&mut wire, summary.clone());
        } else {
            wire.push(message.clone());
        }
    }
    let mut added = Vec::new();
    let mut denials = Vec::new();
    let mut total: Option<Reply> = None;
    let mut without_call = 0;
    loop {
        // tVi scans before the submitted prompt, even when a files-only
        // rewind put a disk-change note after it. After tools it sees both.
        let history = if total.is_none() {
            &messages[..submitted]
        } else {
            &wire[..]
        };
        let reminder = actions.plan_profile.as_deref().and_then(|profile| {
            actions.prepare_plan(profile, prompt);
            actions.judged().plan_instructions(history)
        });
        if let Some(text) = reminder {
            let reminder = Message::System(text);
            record(&reminder, None)?;
            added.push(reminder.clone());
            wire.push(reminder);
        } else if actions.judged().plan.exit_pending && plan::reminders(history).count > 0 {
            // nVi: a prior exit (including approval) closes this reminder.
            let path = actions.plan_exit_path();
            let judged = actions.judged();
            let mode = judged.shell_mode();
            if judged.plan.exit_pending && mode != Mode::Plan {
                let (exit, detail) = plan_exit(path, mode);
                record(&exit, Some(detail))?;
                added.push(exit.clone());
                wire.push(exit);
            }
        }
        if !cancel.start(Worker::Reply) {
            return Ok(Turn {
                reply: total.ok_or(TurnError::Cut)?,
                messages: added,
                denials,
                stopped: true,
                plan_rejected: false,
                unfinished: None,
            });
        }
        // What came since the last request is told to the conversation's observers.
        if let Some(tap) = &mut actions.tap {
            tap.request();
        }
        let mut compacted = None;
        let mut save_compaction = |summary: String, metadata| {
            record(
                &Message::Summary(summary.clone()),
                Some(RecordDetail::Message(MessageDetail::Compaction(metadata))),
            )?;
            compacted = Some(summary);
            Ok(())
        };
        let mut reply = send(TurnRequest::Conversation(
            &wire,
            &denials,
            &mut || actions.ended_now(),
            &added,
            &mut save_compaction,
        ))?;
        if let Some(summary) = compacted {
            crate::domain::journal::compact(&mut wire, summary.clone());
            added.push(Message::Summary(summary));
        }
        // The next request starts with what this one sent, a follow-up's text behind the results
        // included: thinking that is sent back is bound to it (ADR 0099).
        let sent = (wire.iter()).rfind(|message| !matches!(message, Message::System(_)));
        if let (Some(text), Some(Message::UserBlocks(_))) = (reply.after, sent) {
            let told = turn::follow_up_message(text);
            record(&told, None)?;
            push_message(&mut added, told.clone());
            push_message(&mut wire, told);
        }
        let model = reply.model.clone();
        let unfinished = reply.unfinished();
        if let Some(why) = unfinished {
            reply.content = why.kept(reply.content);
        }
        let mut calls: Vec<ToolUse> = reply
            .content
            .iter()
            .filter_map(|block| match block {
                Content::ToolUse(call) => Some(conform(call, &TOOLS)),
                _ => None,
            })
            .collect();
        // max-tokens-tool-120x40.json covers only the interactive acceptEdits
        // case. Dispatch through the ordinary hooks, checks and permissions.
        // A sub-agent makes any whole call: its caller cannot tell it to go on (ADR 0039).
        let tool_use = reply.stop_reason.as_deref() == Some("tool_use") || {
            let judged = actions.judged();
            match judged.agents {
                agent::Scope::Child(_) => reply.whole_calls_at_limit(),
                _ => {
                    reply.complete_write_at_limit()
                        && judged.entrypoint == Entrypoint::Shell
                        && judged.shell_mode() == Mode::AcceptEdits
                }
            }
        };
        if tool_use && !calls.is_empty() {
            cancel.start(Worker::Tools);
        }
        let blocks =
            (!reply.content.is_empty()).then(|| Message::AssistantBlocks(reply.content.clone()));
        if let Some(blocks) = &blocks {
            record(
                blocks,
                Some(RecordDetail::Message(MessageDetail::Reply(
                    reply.usage.context(),
                ))),
            )?;
        }
        let turn = match total.take() {
            Some(total) => total.followed_by(reply),
            None => reply,
        };
        added.extend(blocks.clone());
        if let (Some(tap), Some(Message::AssistantBlocks(content))) = (&mut actions.tap, &blocks) {
            tap.reply(content);
        }
        if let Some(why) = unfinished {
            let tries = match why {
                Unfinished::Refused => &mut *refused,
                Unfinished::NoCall => &mut without_call,
            };
            *tries += 1;
            let goes_on = *tries <= why.tries();
            let not_run = |call: &ToolUse| ToolResult::not_run(&call.id, REFUSED_CALL);
            let mut answers: Vec<_> = calls
                .iter()
                .map(|call| Content::ToolResult(not_run(call)))
                .collect();
            if goes_on {
                answers.push(Content::Text(turn::reminder(why.note())));
            }
            wire.extend(blocks);
            if !answers.is_empty() {
                let answers = Message::UserBlocks(answers);
                record(&answers, None)?;
                push_message(&mut added, answers.clone());
                push_message(&mut wire, answers);
            }
            for call in &calls {
                let answer = Step::Answered(call, &not_run(call), &Report::Refused);
                observe(answer, Meta::Ordinary);
            }
            if !goes_on {
                return Ok(Turn {
                    reply: turn,
                    messages: added,
                    denials,
                    stopped: false,
                    plan_rejected: false,
                    unfinished,
                });
            }
            observe(Step::GoingOn(why, &model), Meta::Ordinary);
            total = Some(turn);
            continue;
        }
        without_call = 0;
        if calls.is_empty() || !tool_use {
            if !calls.is_empty() {
                let missing = calls
                    .iter()
                    .map(|call| Content::ToolResult(ToolResult::not_run(&call.id, MISSING)))
                    .collect();
                let missing = Message::UserBlocks(missing);
                record(&missing, None)?;
                added.push(missing);
            }
            return Ok(Turn {
                reply: turn,
                messages: added,
                denials,
                stopped: false,
                plan_rejected: false,
                unfinished: None,
            });
        }
        total = Some(turn);
        wire.extend(blocks);
        let mut results = Vec::new();
        let mut post_notes = Vec::new();
        let mut skills = Vec::new();
        let mut announcements = Vec::new();
        let mut reminders = Vec::new();
        let mut directories = Vec::new();
        // What the batch's Reads loaded, told to observers after its results.
        let mut loaded_guidance = Vec::new();
        let mut found_skills = Vec::new();
        // The environment updates of the batch's moves into and out of a worktree.
        let mut moves = Vec::new();
        let mut exited_plan = None;
        let mut said = Vec::new();
        let mut stopped = false;
        let mut rejected_write = false;
        let mut plan_rejected = false;
        #[cfg(any(test, feature = "testing"))]
        cancel.pause_step(ToolStep::Ready);
        for call in &mut calls {
            if stopped {
                let write = rejected_write && call.name == "Write";
                let reason = if write { REJECTED } else { CANCELLED };
                let cancelled = ToolResult::not_run(&call.id, reason);
                let detail = write.then_some(RecordDetail::Tool(ToolRecord::Rejected));
                record(&result(&cancelled), detail)?;
                if write {
                    observe(
                        Step::Answered(call, &cancelled, &Report::Rejected),
                        Meta::Ordinary,
                    );
                }
                results.push(Content::ToolResult(cancelled));
                continue;
            }
            let mut review = None;
            let mut tool_record = None;
            let mut discovered = None;
            let mut committing = None;
            let (hook_revision, mode, child) = {
                let judged = actions.judged();
                let child = matches!(judged.agents, agent::Scope::Child(_));
                (judged.mode_revision, judged.shell_mode(), child)
            };
            // A tool that cannot be called here runs no hook.
            let offered = {
                let judged = actions.judged().clone();
                actions.callable(&call.name, &judged, &model)
            };
            let hooks::ToolHooks {
                before: verdict,
                after,
                post_progress,
            } = if cancel.stopped() || !offered {
                None
            } else {
                before(call, mode, child)
            }
            .unwrap_or_default();
            // A stopped guard never counts as a pass: its call does not run.
            let hook_stopped = cancel.hooks.is_set();
            // A hook allow can settle a call before dontAsk refuses it. Plan
            // keeps the ordinary approval question (ha-dontask and ha-plan,
            // measurement n98, evidence 70aa0bac).
            let verdict = verdict.filter(|v| mode != Mode::Plan || !matches!(v, Verdict::Allow(_)));
            let mut duration = Duration::ZERO;
            let mut selection = None;
            let mut meta = Meta::Ordinary;
            // A call that ended before its check was read leaves no mark for the next one.
            actions.dangerous_removal = false;
            actions.safety_check = false;
            actions.agreed = None;
            // The hooks come before the decision: it is made on the rules as they are once the
            // hooks have ended, which the user may have changed while one ran. A mode changed
            // meanwhile is told by the revision read before them.
            let mut initial = verdict.as_ref().map(|verdict| {
                let judged = actions.judged().clone();
                let (decision, details) = actions.check_hooked(call, verdict, judged, &model);
                meta = details;
                (decision, hook_revision)
            });
            let call = &*call;
            let (answered, report) = loop {
                if cancel.stopped() || hook_stopped {
                    break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                // An answer grants this call even if the user has already cycled
                // again. An automatic decision lasts only until dispatch.
                let (decision, revision) = initial.take().unwrap_or_else(|| match &verdict {
                    // A hook's ask outlasts a mode change: the call is judged with it again.
                    Some(asked @ Verdict::Ask(_)) => {
                        let judged = actions.judged().clone();
                        let revision = judged.mode_revision;
                        let (decision, details) =
                            actions.check_hooked(&mut call.clone(), asked, judged, &model);
                        meta = details;
                        (decision, revision)
                    }
                    _ => {
                        let revision = actions.judged().mode_revision;
                        (actions.check_for(call, &model), revision)
                    }
                });
                let skill_body = actions.skill_body.take();
                let dangerous_removal = std::mem::take(&mut actions.dangerous_removal);
                let safety_check = std::mem::take(&mut actions.safety_check);
                if revision != actions.judged().mode_revision
                    && !matches!(verdict, Some(Verdict::Block(_)))
                {
                    meta = Meta::Ordinary;
                    continue;
                }
                let automatic = matches!(decision, Check::Run(_));
                let bash_rule_prompt = call.name == "Bash"
                    && matches!(
                        &decision,
                        Check::Ask(Question {
                            ask: Ask::Command(_),
                            offer: Offer::Rule(_),
                            ..
                        })
                    );
                if cancel.stopped() || (call.name == "ToolSearch" && cancel.is_cancelled()) {
                    break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                let grant = match decision {
                    Check::RefuseSkill { result, disabled } => {
                        tool_record = Some(if disabled {
                            ToolRecord::Disabled(call.text("skill").expect("validated skill name"))
                        } else {
                            ToolRecord::Unknown
                        });
                        break (result, Report::Refused);
                    }
                    Check::Run(grant) => grant,
                    Check::Refuse(mut result, report) => {
                        let name = &call.name;
                        if !child
                            && report == Report::Refused
                            && name.starts_with("mcp__")
                            && result.content == format!(
                                "<tool_use_error>Error: No such tool available: {name}</tool_use_error>"
                            )
                        {
                            if let Some(reason) = actions.retry_refused_server(name, cancel) {
                                result.content = format!(
                                    "<tool_use_error>Error: No such tool available: {name}. {reason}</tool_use_error>"
                                );
                            }
                            if cancel.is_cancelled() {
                                break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                            }
                        }
                        tool_record = match meta {
                            _ if dangerous_removal => Some(ToolRecord::DangerousRemoval),
                            _ if safety_check => Some(ToolRecord::Refused(Refused::SafetyCheck)),
                            Meta::Blocked => Some(ToolRecord::Refused(Refused::HookBlocked)),
                            Meta::Asked => Some(ToolRecord::Refused(Refused::HookAsked)),
                            _ => None,
                        };
                        break (result, report);
                    }
                    Check::ModeDenied(result) => break (result, Report::Denied),
                    Check::Collect(item) => {
                        // The images pasted into the dialog follow every result of the reply
                        // (fixtures/terminal/question-attachments-120x40.json, keep2).
                        let answer = match ask(call, Inquiry::Collect(&item)) {
                            Answer::Pasted(answer, images) => {
                                let images = images.into_iter().map(Content::Image);
                                said.push((call.id.clone(), images.collect()));
                                *answer
                            }
                            answer => answer,
                        };
                        tool_record = question::answers(&item, &answer).map(ToolRecord::Used);
                        break question::result(&call.id, &item, answer);
                    }
                    Check::ApprovePlan(approval) => {
                        let answer = ask(call, Inquiry::Plan(&approval));
                        match answer {
                            Answer::Recheck => continue,
                            Answer::Unanswerable => {
                                break (
                                    ToolResult::not_run(
                                        &call.id,
                                        unanswered_text(&call.name, &Ask::Rule),
                                    ),
                                    Report::Denied,
                                )
                            }
                            Answer::PlanApproved { mode, feedback } => {
                                if let Some(words) = feedback {
                                    said.push((call.id.clone(), vec![Content::Text(words)]));
                                }
                                exited_plan = Some((approval.path.clone(), mode));
                                let result = plan::approved_result(&call.id, &approval);
                                review = Some(approval.approved(mode));
                                break (
                                    result,
                                    Report::Ran {
                                        grant: Grant::Rule(Source::Session),
                                        shell: None,
                                        change: None,
                                    },
                                );
                            }
                            Answer::NoWith(words) => {
                                review =
                                    Some(approval.review(PlanDecision::Feedback(words.clone())));
                                break (
                                    ToolResult::not_run(&call.id, format!("{DECLINED}{words}")),
                                    Report::Declined,
                                );
                            }
                            _ => {
                                plan_rejected = true;
                                review = Some(approval.review(PlanDecision::Stopped));
                                break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                            }
                        }
                    }
                    Check::Ask(question) => match actions
                        .reviewed_answer(&call.id, ask(call, Inquiry::Permission(&question)))
                    {
                        Answer::Recheck => continue,
                        Answer::PlanEntered if call.name == plan::ENTER.name => {
                            // The answer is the effect. A later interrupt or mode change
                            // cannot undo it, even before the worker receives the answer.
                            break plan::entered(&call.id, Grant::Rule(Source::Session));
                        }
                        Answer::Yes | Answer::YesWith(_) | Answer::Granted(..)
                            if call.name == plan::ENTER.name =>
                        {
                            break plan::unanswered(&call.id);
                        }
                        Answer::Unanswerable
                            if matches!(
                                question.ask,
                                Ask::Skill {
                                    declares_tools: true,
                                    ..
                                }
                            ) =>
                        {
                            let name = call.text("skill").expect("validated skill name");
                            tool_record = Some(ToolRecord::Denied);
                            let text = actions.skill_unanswered_text(name);
                            break (ToolResult::not_run(&call.id, text), Report::Denied);
                        }
                        Answer::Unanswerable => {
                            let ask = match (&verdict, &question.ask) {
                                (
                                    Some(Verdict::Allow(_)),
                                    Ask::ShellOutside { .. } | Ask::OutsidePipe(_),
                                ) if matches!(meta, Meta::Unanswered) => &Ask::Rule,
                                (_, ask) => ask,
                            };
                            // Only a path's approval without a hook's word is recorded; the
                            // other unanswered questions keep their plain record.
                            if matches!(verdict, None | Some(Verdict::Pass))
                                && matches!(ask, Ask::ShellPath { .. } | Ask::ShellOutside { .. })
                            {
                                tool_record = Some(ToolRecord::Refused(Refused::Unanswered));
                            }
                            let text = match call.name.as_str() {
                                name if name == monitor::SPEC.name => {
                                    actions.monitor_unanswered(ask)
                                }
                                "Bash" => permission_check::bash_unanswered_text(
                                    call.text("command").unwrap_or_default(),
                                    ask,
                                ),
                                // agent-mcp-servers-print.json, inline-plan and
                                // session-plan-readonly.
                                name if matches!(ask, Ask::Mcp)
                                    && mode == Mode::Plan
                                    && !actions.only_reads(name) =>
                                {
                                    format!("Cannot call {name} while in plan mode.")
                                }
                                _ => unanswered_text(&call.name, ask),
                            };
                            // Without a hook's verdict the client words its report from these.
                            if verdict.is_none() {
                                meta = Meta::Unasked {
                                    approval: hooks::Approval::of(ask),
                                    mode,
                                    child,
                                };
                            }
                            break (ToolResult::not_run(&call.id, text), Report::Denied);
                        }
                        Answer::Yes => actions.agreed_to(&question.ask),
                        Answer::YesWith(words) => {
                            said.push((call.id.clone(), vec![Content::Text(words)]));
                            actions.agreed_to(&question.ask)
                        }
                        Answer::Granted(grant, added) => {
                            directories.extend(added);
                            grant
                        }
                        // A workflow's agent hears that its call was refused and goes on
                        // (fixtures/background/workflow-shell-120x40.json, w-no and w-escape).
                        Answer::No if actions.goes_on_after_no => {
                            break (ToolResult::not_run(&call.id, REFUSED), Report::Denied)
                        }
                        // A teammate goes on after a refusal (team-in-process-120x40.json,
                        // t-perms: the next request carries it), and so does an observer
                        // (observer-120x40.json, asks).
                        Answer::No
                            if actions.judged().teammate.is_some()
                                || actions.agents.watching.is_some() =>
                        {
                            break (ToolResult::not_run(&call.id, team::DENIED), Report::Denied);
                        }
                        // So does any other sub-agent, in its call and in the background
                        // (agent-modes-120x40.json, fg-default-none-esc and bg-default-none-esc;
                        // of a Write there, of every tool in chunk-9mrg4cy5.js, `Czs`). The No
                        // of a dialog that a stop closed ends it as before.
                        Answer::No if child && !cancel.stopped() && !cancel.is_cancelled() => {
                            break (ToolResult::not_run(&call.id, REFUSED), Report::Denied);
                        }
                        Answer::No | Answer::Closed if call.name == "Write" => {
                            rejected_write = true;
                            tool_record = Some(ToolRecord::Rejected);
                            break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                        }
                        Answer::No
                        | Answer::Closed
                        | Answer::PlanEntered
                        | Answer::Selected(_)
                        | Answer::Annotated(..)
                        | Answer::Pasted(..)
                        | Answer::Edited(..)
                        | Answer::Chat(_)
                        | Answer::PlanApproved { .. } => {
                            break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected)
                        }
                        // A workflow's agent, a teammate and an observer get the words of the main one.
                        Answer::NoWith(said)
                            if child
                                && !actions.goes_on_after_no
                                && actions.judged().teammate.is_none()
                                && actions.agents.watching.is_none() =>
                        {
                            let text = format!("{REFUSED_WITH}{said}");
                            break (ToolResult::not_run(&call.id, text), Report::Declined);
                        }
                        Answer::NoWith(said) => {
                            break (
                                ToolResult::not_run(&call.id, format!("{DECLINED}{said}")),
                                Report::Declined,
                            )
                        }
                    },
                };
                // A call starts under the mode in force at this last check.
                // A change after it reaches the next call. Keep the plan
                // snapshot for the write without holding the lock across I/O.
                let (plan, mode) = {
                    let judged = actions.judged();
                    if automatic && judged.mode_revision != revision {
                        meta = Meta::Ordinary;
                        continue;
                    }
                    (judged.plan.clone(), judged.shell_mode())
                };
                if let Some(body) = skill_body {
                    let name = call.text("skill").expect("validated skill name");
                    // ADR 0055. Permission covers this load alone, never the declared tools.
                    let decision = match (automatic, grant) {
                        (false, Grant::Rule(Source::Local)) => SkillDecision::Saved,
                        (false, _) => SkillDecision::Once,
                        (true, Grant::Rule(source)) => SkillDecision::Rule(source),
                        (true, _) => SkillDecision::Config,
                    };
                    skills.push((&call.id, Content::Text(body)));
                    tool_record = Some(ToolRecord::Loaded(name, decision));
                    let said = match actions.judged().coordinating() {
                        true => coordinator::loaded(name),
                        false => format!("Launching skill: {name}"),
                    };
                    break (
                        ToolResult::ran(&call.id, said, None),
                        Report::Ran {
                            grant,
                            shell: None,
                            change: None,
                        },
                    );
                }
                let worker = if is_web_tool(&call.name) {
                    Worker::Web
                } else {
                    Worker::Tools
                };
                if !cancel.start(worker) {
                    break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                observe(Step::Running(&call.id), meta);
                #[cfg(any(test, feature = "testing"))]
                cancel.pause_step(ToolStep::Running);
                if matches!(call.name.as_str(), "Write" | "Edit" | "NotebookEdit") {
                    #[cfg(any(test, feature = "testing"))]
                    cancel.pause_file(false);
                    committing = Some(Ok(cancel.begin_result()?));
                }
                // Bash and web calls take the guard after I/O, before building
                // their result. Replacement can close an in-flight call, but
                // cannot separate a returned result from its append and Answered.
                let mut protect_result = || committing = Some(cancel.begin_result());
                let started = after.as_ref().map(|_| Instant::now());
                let outcome = if call.name == "ToolSearch" && cancel.is_cancelled() {
                    (ToolResult::not_run(&call.id, REJECTED), Report::Rejected)
                } else if call.name == "ToolSearch" {
                    let search = actions
                        .judged()
                        .search(call, actions.has_shell(), &model)
                        .expect("ToolSearch input checked before approval");
                    discovered = Some(search.names);
                    (
                        ToolResult::ran(&call.id, search.text, None),
                        Report::Ran {
                            grant,
                            shell: None,
                            change: None,
                        },
                    )
                } else if tasks::is_task(&call.name) {
                    actions
                        .task_judgement()
                        .run_task(call, grant, &mut tool_record)
                } else if cron::is_tool(&call.name) {
                    actions.run_cron(call, grant)
                } else if call.name == wakeup::NAME {
                    actions.run_wakeup(call, grant)
                } else if let Some(structured) = actions
                    .structured()
                    .filter(|_| call.name == structured_output::NAME)
                {
                    let report = Report::Ran {
                        grant,
                        shell: None,
                        change: None,
                    };
                    (structured.run(call), report)
                } else if call.name == bash::STOP.name {
                    let (result, report, stopped) = actions.run_stop(call, grant);
                    // The stop is told as soon as it happened, before the result an interruption
                    // can cut, so that the shell shows what the Actions hold; the call's own
                    // Answered still follows it.
                    if let Some(stopped) = &stopped {
                        observe(Step::Stopped(stopped), meta);
                    }
                    (result, report)
                } else if call.name == plan::ENTER.name {
                    // Only a call already in plan mode can succeed without the shell.
                    if automatic && mode == Mode::Plan && grant == Grant::Mode {
                        plan::entered(&call.id, grant)
                    } else {
                        plan::unanswered(&call.id)
                    }
                } else if call.name == agent::observers::SPEC.name {
                    let result = actions.observer_report(call);
                    let report = Report::Ran {
                        grant,
                        shell: None,
                        change: None,
                    };
                    (result, report)
                } else if messaging::is_tool(&call.name) {
                    actions.agents.calling = Some(cancel.clone());
                    let (result, report, sent) = actions.run_messaging(call, grant);
                    tool_record = sent.map(ToolRecord::Used);
                    match actions.agents.within.take() {
                        Some(resumed) => {
                            let (result, report, sent) = agent::run_within(
                                actions,
                                resumed,
                                call,
                                report,
                                send,
                                cancel,
                                &mut denials,
                                before,
                                ask,
                                observe,
                            )?;
                            tool_record = sent.map(ToolRecord::Used);
                            (result, report)
                        }
                        None => (result, report),
                    }
                } else if call.name == monitor::SPEC.name {
                    let outcome = actions.run_monitor(call, grant);
                    protect_result();
                    outcome
                } else if call.name == workflow::SPEC.name {
                    let (result, report) = actions.run_workflow(call, grant);
                    // The launch's object, as the journal keeps a start's. A script file that
                    // is no script has none.
                    if let Report::Workflow { record, .. } = &report {
                        if record.is_object() {
                            tool_record = Some(ToolRecord::Used(record.clone()));
                        }
                    }
                    (result, report)
                } else if call.name == agent::SPEC.name {
                    let outcome = agent::run_with_questions(
                        actions,
                        call,
                        grant,
                        send,
                        cancel,
                        &mut denials,
                        before,
                        ask,
                        observe,
                        &wire,
                        &model,
                    )?;
                    tool_record = actions.agents.totals.take().map(ToolRecord::Used);
                    outcome
                } else if call.name.starts_with("mcp__") {
                    actions.run_mcp(call, grant, &model, &mut announcements, cancel)
                } else if call.name == "WebSearch" {
                    web_search::run(call, grant, cancel, |search, interrupt| {
                        let reply = actions.effects.web_search(search, interrupt);
                        protect_result();
                        reply
                    })
                } else if call.name == "WebFetch" {
                    actions.run_web_fetch(call, grant, cancel, protect_result, |prompt| {
                        send(TurnRequest::WebFetch(prompt))
                    })
                } else {
                    let capture = after.as_ref().filter(|_| !child).map(|_| &mut selection);
                    actions.run_with_plan(call, grant, cancel, &plan, protect_result, capture)
                };
                if let (
                    Report::Ran {
                        grant,
                        shell: Some(run),
                        ..
                    },
                    crate::domain::action::Outcome::Ran(Some(false)),
                ) = (&outcome.1, outcome.0.outcome)
                {
                    let told = bash_rule_prompt
                        || matches!(grant, Grant::Rule(Source::CliArg))
                            && actions.judged().entrypoint == Entrypoint::Shell;
                    let source = match grant {
                        Grant::Rule(source) if told => Some(*source),
                        _ => None,
                    };
                    let diff = run.diff.as_deref().map(ShellDiff::record);
                    if source.is_some() || diff.is_some() {
                        tool_record = Some(ToolRecord::Bash {
                            source,
                            no_output_expected: bash::no_output_expected(
                                call.text("command").unwrap_or_default(),
                            ),
                            diff,
                        });
                    }
                }
                if let Some(started) = started {
                    duration = started.elapsed();
                }
                #[cfg(any(test, feature = "testing"))]
                cancel.pause_file(true);
                break outcome;
            };
            // A start is told before the call's result, as print mode's stream-json writes it
            // (fixtures/background/bg-start-1-print.json, taskRecords 3 and 4).
            // So is a tool server's call that print mode moved to the background
            // (fixtures/background/bg-mcp-task-print.json, records 2 and 3).
            // A send that resumed a sub-agent starts its task anew
            // (fixtures/background/agent-resume-print.json, p-done, taskRecords).
            let began = (needs_shell(&call.name)
                || call.name == agent::SPEC.name
                || call.name == messaging::SEND.name
                || call.name.starts_with("mcp__"))
            .then(|| actions.began(&call.id))
            .flatten();
            if let Some(began) = &began {
                observe(Step::Began(began), meta);
            }
            let committing = committing.unwrap_or_else(|| cancel.begin_result())?;
            if call.name == "Bash" && matches!(report, Report::Ran { .. }) {
                cancel.dispatch().returned_bash = Some(call.id.clone());
            }
            #[cfg(any(test, feature = "testing"))]
            cancel.pause_step(ToolStep::Returned);
            let (answered, report) = if let Some(names) = discovered {
                actions.record_search((answered, report), names, cancel, |m, report| {
                    record(m, Some(RecordDetail::Report(report)))
                })?
            } else {
                let change = match &report {
                    Report::Ran {
                        grant: Grant::PlanFile,
                        change,
                        ..
                    } if call.name == "Write" => change
                        .as_ref()
                        .map(|change| RecordDetail::PlanWrite(change, actions.judged().plan.owned)),
                    _ => Some(RecordDetail::Report(&report)),
                };
                if call.name.starts_with("mcp__") {
                    tool_record = match &report {
                        Report::Mcp {
                            grant,
                            record,
                            blocks,
                        } => Some(ToolRecord::Mcp(Some(*grant), record.clone(), *blocks)),
                        Report::Denied => Some(ToolRecord::Mcp(None, None, false)),
                        _ => None,
                    };
                }
                if call.name == bash::STOP.name {
                    let ran = matches!(report, Report::Ran { .. });
                    tool_record = bash::stop_record(&answered.content, ran).map(ToolRecord::Stop);
                }
                // A start's object, as the recordings' journals keep it
                // (fixtures/background/bg-start-1-print.json, expected.journal). A sub-agent's
                // launch is recorded as an ordinary result.
                // A moved MCP call keeps its content blocks (bg-mcp-task-print.json, userRecords).
                let command = |began: &&Background| began.launched.is_none() && began.mcp.is_none();
                if let Some(began) = began.as_ref().filter(command) {
                    let entrypoint = actions.judged().entrypoint;
                    let record = start_record(call, began, &model, entrypoint);
                    tool_record = Some(ToolRecord::Used(record));
                }
                let changed_task = match &tool_record {
                    Some(ToolRecord::Task { task, .. }) => Some(task.clone()),
                    _ => None,
                };
                let detail = if let Some(metadata) = tool_record {
                    Some(RecordDetail::Tool(metadata))
                } else if let Some(review) = review {
                    review.echo(wire.last_mut().unwrap(), &call.id);
                    review.echo(added.last_mut().unwrap(), &call.id);
                    Some(RecordDetail::Review(review))
                } else if let Some(kept) = reported(call, &report, cancel.is_cancelled()) {
                    Some(RecordDetail::Tool(kept))
                } else {
                    change
                };
                if call.name == "Bash" {
                    cancel.dispatch().returned_bash = None;
                }
                record(&result(&answered), detail)?;
                if let Some(task) = changed_task {
                    actions.task_judgement().task_list.apply(task);
                }
                (answered, report)
            };
            if matches!(report, Report::Denied | Report::RedirectionDenied(_)) {
                denials.push(call.clone());
            }
            if call.name == structured_output::NAME
                && matches!(report, Report::Denied | Report::Refused)
            {
                let structured = actions.structured();
                if let Some(structured) = structured.filter(|structured| structured.is_agents()) {
                    structured.refuse(&answered.content);
                }
            }
            #[cfg(any(test, feature = "testing"))]
            cancel.pause_step(ToolStep::Recorded);
            if let (Some(after), Report::Ran { shell, change, .. }) = (after, &report) {
                use crate::domain::action::Outcome::Ran;
                let print_main = !child && actions.judged().entrypoint == Entrypoint::Print;
                let start = background_response(call, began.as_ref(), &model, print_main);
                let completion = match (shell, change, answered.outcome) {
                    (Some(run), _, Ran(Some(false))) => Some(Completion::Bash(run)),
                    (Some(run), _, Ran(Some(true)))
                        if !child && !run.timed_out && run.code.is_some() =>
                    {
                        Some(Completion::Failure(&answered.content))
                    }
                    (_, Some(change), Ran(None)) if !child => Some(Completion::Change(change)),
                    (_, _, Ran(None)) => selection,
                    _ => start.as_ref().map(Completion::Background),
                };
                if let Some(completion) = completion {
                    let progress = post_progress.unwrap_or_else(|| Box::new(|_, _| {}));
                    post_notes.extend(after(call, completion, duration, progress));
                }
            }
            // An end that came while the call ran, or that its check took up, is told before its
            // result (fixtures/background/background-task-read-print.json, bs-read-ended;
            // bk-stop-ended-print.json, stdout.taskRecordsRelativeToTaskStopUser).
            for ended in actions.ended_now() {
                observe(Step::Ended(&ended), Meta::Ordinary);
            }
            observe(Step::Answered(call, &answered, &report), meta);
            drop(committing);
            if let Some(tap) = &mut actions.tap {
                tap.add(Item::Result(answered.content.clone()));
            }
            results.push(Content::ToolResult(answered));
            moves.extend(actions.take_moved());
            // Keep Read attachments in discovery order after the whole batch.
            if call.name == "Read" && matches!(report, Report::Ran { .. }) {
                // The size of a picture the Read scaled down comes first, a text after its
                // result (tests/fixtures/context/read-tool-results-more-print.json, PNG larger
                // than 2000 pixels).
                if let Some(note) = actions.take_pictured() {
                    let note = vec![Content::Text(note)];
                    if actions.judged().entrypoint == Entrypoint::Shell {
                        record(&Message::UserBlocks(note.clone()), None)?;
                    }
                    reminders.extend(note);
                }
                found_skills.extend(actions.discover_skills(call, &mut announcements));
                let attached = actions.after_read(call);
                if actions.tap.is_some() {
                    loaded_guidance.extend(attached.iter().cloned());
                }
                if !attached.is_empty() {
                    let shown: Vec<String> = attached
                        .iter()
                        .map(|(path, _)| actions.shown(path))
                        .collect();
                    let loaded: Vec<Content> = attached
                        .iter()
                        .map(|(path, text)| Content::Text(nested_reminder(path, text)))
                        .collect();
                    // A replacement can interrupt the interactive batch. Its
                    // log needs these now to finish with synthetic results.
                    if actions.judged().entrypoint == Entrypoint::Shell {
                        record(&Message::UserBlocks(loaded.clone()), None)?;
                    }
                    reminders.extend(loaded);
                    observe(Step::Loaded(&call.id, &shown), meta);
                }
            }
            stopped = report == Report::Rejected;
            #[cfg(any(test, feature = "testing"))]
            cancel.pause_step(ToolStep::Answered);
        }
        // A tool a list change added in a Turn whose Model had no tool search is announced after
        // the calls of the first reply of a Model with tool search, which could not call it.
        let pending = actions.judged().announce_added(&model);
        announcements.extend(pending.map(Message::System));
        // A sub-agent learns after its first calls what the tool servers say of their tools
        // (agent-mcp-servers-print.json, the instructions of the cases).
        let guidance = actions.judged().take_guidance();
        announcements.extend(guidance.map(Message::System));
        for (path, content) in loaded_guidance {
            let path = actions.shown(&path);
            if let Some(tap) = &mut actions.tap {
                tap.add(Item::Guidance { path, content });
            }
        }
        for (folder, names) in found_skills {
            let folder = actions.shown(&folder);
            if let Some(tap) = &mut actions.tap {
                tap.add(Item::Skills { folder, names });
            }
        }
        // The journal keeps one linked record per load. On the wire all results precede text.
        for (id, body) in skills {
            record(
                &Message::UserBlocks(vec![body.clone()]),
                Some(RecordDetail::Tool(ToolRecord::Body(id))),
            )?;
            results.push(body);
        }
        if !reminders.is_empty() && actions.judged().entrypoint == Entrypoint::Print {
            record(&Message::UserBlocks(reminders.clone()), None)?;
        }
        results.extend(reminders);
        // Words added to a Yes come after every result of the reply, since a request's text must
        // follow all its tool_result blocks (the Messages API's tool-use rules; more than one call
        // is not measured).
        for (id, words) in said {
            let detail = RecordDetail::Tool(ToolRecord::Words(&id));
            record(&Message::UserBlocks(words.clone()), Some(detail))?;
            results.extend(words);
        }
        if !stopped && !cancel.stopped() && actions.judged().entrypoint == Entrypoint::Shell {
            // The shell journals the batch while handing it to this request.
            let mut prompts = Ok(Vec::new());
            observe(Step::TakePrompts(&mut prompts), Meta::Ordinary);
            for prompt in prompts.map_err(TurnError::Failed)? {
                results.push(prompt.block);
                post_notes.extend(prompt.notes);
            }
        }
        // The shell can take Escape before it takes the prompt handoff.
        stopped |= cancel.stopped();
        let mut messages = vec![Message::UserBlocks(results)];
        for note in post_notes {
            record(&note, None)?;
            messages.push(note);
        }
        // Each move of the working directory is told right after the results
        // (fixtures/background/worktree-tools-print.json, enter-named).
        for update in moves {
            let update = Message::System(update);
            record(&update, Some(RecordDetail::Moved(actions.stay())))?;
            messages.push(update);
        }
        // Like the initial listing, these go to the Provider without a journal or screen event.
        messages.extend(announcements);
        if let Some((plan_path, mode)) = exited_plan {
            let (exited, detail) = plan_exit(plan_path, mode);
            record(&exited, Some(detail))?;
            messages.push(exited);
        }
        if !directories.is_empty() {
            let update = Message::System(directories_added(&directories));
            record(&update, Some(RecordDetail::Directories))?;
            messages.push(update);
        }
        if !stopped {
            for ended in actions.ended_now() {
                observe(Step::Ended(&ended), Meta::Ordinary);
            }
            for ended in actions.ended_within_turn(&calls) {
                if let Some(tap) = &mut actions.tap {
                    tap.add(Item::Told {
                        source: "task-notification",
                        text: ended.notice.clone(),
                    });
                }
                let notice = Message::System(ended.notice);
                record(&notice, None)?;
                messages.push(notice);
            }
            // The messages sent to this conversation since its last request.
            for sent in actions.take_messages() {
                let framed = sent.framed();
                if let Some(tap) = &mut actions.tap {
                    tap.add(Item::Told {
                        source: sent.source(),
                        text: framed.clone(),
                    });
                }
                let message = Message::System(framed.clone());
                record(&message, None)?;
                messages.push(message);
                if actions.agent_owner.is_none() {
                    observe(Step::Messaged(&framed), Meta::Ordinary);
                }
            }
            // The reports of this conversation's observers.
            for report in actions.take_reports() {
                observe(Step::Reported(&report), Meta::Ordinary);
                let report = Message::System(report.text);
                record(&report, None)?;
                messages.push(report);
            }
        }
        added.extend(messages.iter().cloned());
        if stopped {
            return Ok(Turn {
                reply: total.expect("a reply"),
                messages: added,
                denials,
                stopped: true,
                plan_rejected,
                unfinished: None,
            });
        }
        wire.extend(messages);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{answering, call, hook_command, places, reply, run_turn, Memory};
    use super::*;
    use crate::application::session::{Refused, ToolRecord};

    /// What the loop hands the journal with one Bash call's result: the recorded cause of its
    /// refusal, or `None` for the plain record, and the question nobody could answer, if any.
    fn journaled(
        policy: Policy,
        command: &str,
        verdict: Option<Verdict>,
    ) -> (Report, Option<Refused>, Option<Ask>) {
        let mut memory = Memory::default();
        let mut actions = if matches!(verdict, Some(Verdict::Ask(_))) {
            // A hook's ask must be refused before the client is consulted.
            Actions::new(policy, places(), &mut memory)
        } else {
            answering(policy, &mut memory)
        };
        let mut replies = [
            reply(vec![Content::ToolUse(hook_command(command))], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut verdict = verdict;
        let (mut asked, mut answered, mut recorded) = (None, None, Vec::new());
        run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, inquiry| {
                if let Inquiry::Permission(question) = inquiry {
                    asked = Some(question.ask.clone());
                }
                Answer::Unanswerable
            },
            &mut |step, _| {
                if let Step::Answered(_, _, report) = step {
                    answered = Some(report.clone());
                }
            },
            &Cancel::default(),
            &mut |message, detail| {
                if let Message::UserBlocks(blocks) = message {
                    if matches!(blocks.first(), Some(Content::ToolResult(_))) {
                        recorded.push(match detail {
                            Some(RecordDetail::Tool(ToolRecord::Refused(refused))) => Some(refused),
                            Some(RecordDetail::Report(_)) => None,
                            _ => panic!("another record for {command}"),
                        });
                    }
                }
                Ok(())
            },
            &mut |_, _, _| {
                let before = Some(verdict.take()?);
                Some(hooks::ToolHooks {
                    before,
                    ..Default::default()
                })
            },
            &mut 0,
        )
        .unwrap();
        assert_eq!(recorded.len(), 1, "{command}");
        (answered.unwrap(), recorded[0], asked)
    }

    /// The journal's decision members come from the cause the loop refused the call for, and
    /// only for the refusals a recording shows (session::Refused). The others are handed to the
    /// journal as before, as a plain report.
    #[test]
    fn refusals_the_journal_records() {
        let path = |ask: &Option<Ask>| matches!(ask, Some(Ask::ShellPath { .. }));
        // bash-no-hook-baseline-print.json hc-nohook-f, subagent-bash-permissions-print.json pm-base.
        let refused_for = |refused| (Report::Denied, Some(refused));
        let (report, refused, ask) = journaled(Policy::default(), "mkdir marker", None);
        assert_eq!((report, refused), refused_for(Refused::Unanswered));
        assert!(path(&ask), "{ask:?}");
        // pretooluse-allow-reach-print.json ha-plan: plan mode sets the hook's allow aside.
        let mut plan = Policy::default();
        plan.mode = Mode::Plan;
        let allow = Some(Verdict::Allow(None));
        let (report, refused, ask) = journaled(plan, "mkdir marker", allow);
        assert_eq!((report, refused), refused_for(Refused::Unanswered));
        assert!(path(&ask), "{ask:?}");
        // user-tool-hook-inputs-and-matchers-print.json hk-pre-block and hk-pre-json-deny.
        let block = Some(Verdict::Block("PRE_BLOCK_GAMMA".into()));
        let (report, refused, ask) = journaled(Policy::default(), "echo one", block);
        assert_eq!((report, refused), refused_for(Refused::HookBlocked));
        assert_eq!(ask, None);
        // pretooluse-allow-reach-print.json ha-two-hooks-b.
        let hook_ask = Some(Verdict::Ask("HA_ASK".into()));
        let (report, refused, ask) = journaled(Policy::default(), "mkdir marker", hook_ask);
        assert_eq!((report, refused), refused_for(Refused::HookAsked));
        assert_eq!(ask, None);
        // Kinds no recording shows keep the plain record: dontAsk, a deny rule, and a command
        // no rule allows (hk-pre-allow's redirection, which Ryuzi asks about as a command).
        let mut dont_ask = Policy::default();
        dont_ask.mode = Mode::DontAsk;
        let mut deny = Policy::default();
        deny.add(
            permission::Kind::Deny,
            Rule::parse("Bash(mkdir *)").unwrap(),
            Source::User,
        );
        for (policy, command, verdict) in [
            (dont_ask, "mkdir marker", None),
            (deny, "mkdir marker", None),
            (
                Policy::default(),
                "echo one > pre_allow_marker.txt",
                Some(Verdict::Pass),
            ),
        ] {
            let (report, refused, ask) = journaled(policy, command, verdict);
            assert_eq!((report, refused), (Report::Denied, None), "{command}");
            assert!(!path(&ask), "{command}: {ask:?}");
        }
    }

    /// A reply that holds a tool use but stopped for another reason ends the Turn, with the
    /// missing-result text for each tool use, so that the next prompt's request stays valid.
    #[test]
    fn a_tool_use_in_a_reply_that_stopped_otherwise_gets_a_result() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
        let mut replies = vec![reply(vec![Content::ToolUse(bash.clone())], "max_tokens")];
        let turn = run_turn(
            &mut actions,
            &[Message::User("Make it.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, _| panic!("nothing is asked"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(!turn.stopped);
        assert_eq!(
            turn.messages,
            [
                Message::AssistantBlocks(vec![Content::ToolUse(bash)]),
                Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
                    "t1", MISSING
                ))]),
            ]
        );
        assert!(memory.commands.is_empty());
    }

    /// fixtures/authorization/bash-repeat-approval-120x40.json, the path case: choice 2 for a
    /// command that changes a path in the workspace offers the folder that holds a path not made
    /// yet, then the path itself once it is a folder; accepting it adds that folder to the
    /// working directories, and the next request carries the environment update after the
    /// result. A folder already added is not announced again.
    #[test]
    #[cfg(windows)]
    fn choice_two_for_a_path_adds_a_working_directory_and_announces_it() {
        let mut memory = Memory::default();
        let marker = PathBuf::from(r"D:\p\ws\marker");
        let mkdir = call("t1", "Bash", r#"{"command": "mkdir -p marker"}"#);
        {
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let Check::Ask(question) = actions.check(&mkdir) else {
                panic!("mkdir needs approval")
            };
            assert_eq!(question.offer, Offer::Directory(PathBuf::from(r"D:\p\ws")));
        }
        memory.folders.push(marker.clone());
        let mut actions = answering(Policy::default(), &mut memory);
        let Check::Ask(question) = actions.check(&mkdir) else {
            panic!("mkdir needs approval")
        };
        assert_eq!(question.offer, Offer::Directory(marker.clone()));
        let mut replies = vec![
            reply(vec![Content::Text("Second done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(mkdir.clone())], "tool_use"),
        ];
        let shared = actions.judgement();
        let mut sent = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Again.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, q| {
                let (grant, dir) = judged(&shared).accept(&q.offer);
                Answer::Granted(grant, dir)
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let update = r"# Environment update
 - Additional working directories added:
  - D:\p\ws\marker";
        assert_eq!(sent[1].last(), Some(&Message::System(update.into())));
        assert!(matches!(sent[1][sent[1].len() - 2], Message::UserBlocks(_)));
        assert_eq!(actions.places().working.len(), 2);
        assert_eq!(
            actions.judged().accept(&Offer::Directory(marker)),
            (Grant::Rule(Source::Session), None)
        );

        // A Git Bash path in an added folder is in a working directory too, so its choice 2
        // offers the folder that holds it (differential evidence
        // 2adb76b0-bfb7-4a88-8dd0-b9692f18c668, ad-session-w).
        let mut memory = Memory::default();
        let mut places = places();
        places.add(PathBuf::from(r"D:\p\extraA"));
        memory.folders.push(PathBuf::from(r"D:\p\extraA"));
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let mkdir = call("t2", "Bash", r#"{"command": "mkdir /d/p/extraA/c09-sub"}"#);
        let Check::Ask(question) = actions.check(&mkdir) else {
            panic!("mkdir needs approval")
        };
        assert_eq!(
            question.offer,
            Offer::Directory(PathBuf::from(r"D:\p\extraA"))
        );
    }

    /// Runs a Turn whose one reply holds `command` as a Bash call answered with choice 2, and
    /// returns the request after the call's result.
    #[cfg(windows)]
    fn granted(actions: &mut Actions<&mut Memory>, command: &str) -> Vec<Message> {
        let shared = actions.judgement();
        let bash = call(
            "t1",
            "Bash",
            &serde_json::json!({ "command": command }).to_string(),
        );
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(bash)], "tool_use"),
        ];
        let mut sent = Vec::new();
        run_turn(
            actions,
            &[Message::User("Go.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, q| {
                let (grant, dir) = judged(&shared).accept(&q.offer);
                Answer::Granted(grant, dir)
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        sent.pop().unwrap()
    }

    /// fixtures/authorization/grant-outside-and-repeat-120x40.json: choice 2 for a target outside
    /// the working directories offers its folder, its parent while it does not exist, and adds that
    /// folder, announced in the next request (w10-e2-outside's first prompt). A folder inside one
    /// added before is offered and announced in its turn (its second prompt); a folder already in
    /// the list is not announced again (w10-e2-twice).
    #[test]
    #[cfg(windows)]
    fn choice_two_for_a_path_outside_grants_its_folder() {
        let update = |dir: &str| {
            Message::System(format!(
                "# Environment update\n - Additional working directories added:\n  - {dir}"
            ))
        };
        let offer = |actions: &mut Actions<&mut Memory>, command: &str| {
            let bash = call(
                "t1",
                "Bash",
                &serde_json::json!({ "command": command }).to_string(),
            );
            match actions.check(&bash) {
                Check::Ask(question) => question.offer,
                check => panic!("{command} needs approval: {check:?}"),
            }
        };
        // w10-e2-outside: x does not exist, then it does.
        let mut memory = Memory::default();
        memory.folders.push(PathBuf::from(r"D:\p"));
        let mut actions = answering(Policy::default(), &mut memory);
        assert_eq!(
            offer(&mut actions, "mkdir -p ../x"),
            Offer::Directory(PathBuf::from(r"D:\p"))
        );
        assert_eq!(
            granted(&mut actions, "mkdir -p ../x").last(),
            Some(&update(r"D:\p"))
        );
        drop(actions);
        memory.folders.push(PathBuf::from(r"D:\p\x"));
        let mut actions = answering(Policy::default(), &mut memory);
        actions.judged().places.add(PathBuf::from(r"D:\p"));
        assert_eq!(
            offer(&mut actions, "mkdir -p ../x"),
            Offer::Directory(PathBuf::from(r"D:\p\x"))
        );
        assert_eq!(
            granted(&mut actions, "mkdir -p ../x").last(),
            Some(&update(r"D:\p\x"))
        );
        // w10-e2-twice: x exists before; the second grant of x sends no update.
        let mut memory = Memory::default();
        memory.folders.push(PathBuf::from(r"D:\p\x"));
        let mut actions = answering(Policy::default(), &mut memory);
        assert_eq!(
            offer(&mut actions, "mkdir -p ../x/y"),
            Offer::Directory(PathBuf::from(r"D:\p\x"))
        );
        assert_eq!(
            granted(&mut actions, "mkdir -p ../x/y").last(),
            Some(&update(r"D:\p\x"))
        );
        assert_eq!(
            offer(&mut actions, "mkdir -p ../x/z"),
            Offer::Directory(PathBuf::from(r"D:\p\x"))
        );
        let sent = granted(&mut actions, "mkdir -p ../x/z");
        assert!(
            matches!(sent.last(), Some(Message::UserBlocks(_))),
            "{sent:?}"
        );
        assert_eq!(
            actions.places().working,
            [PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\x")]
        );
    }

    /// What came of a Turn whose reply launches a sub-agent within its call.
    struct Delegated {
        turn: Turn,
        /// The calls that were asked about.
        asked: Vec<String>,
        /// The results the requests carried, by the ID of their call.
        results: Vec<(String, String)>,
        requests: usize,
        files: Vec<PathBuf>,
        commands: usize,
    }

    /// The main conversation launches one sub-agent, whose replies are `child`, and the person
    /// answers with `answer`. A call `stopped after` is followed by a stop once it was answered.
    fn delegated(
        child: Vec<Vec<Content>>,
        cancel: &Cancel,
        answer: &mut dyn FnMut(&ToolUse) -> Answer,
    ) -> Delegated {
        let agent = |id: &str| {
            let input = r#"{"description":"Work","prompt":"Look.","run_in_background":false}"#;
            vec![Content::ToolUse(call(id, "Agent", input))]
        };
        let mut replies = vec![agent("outer")];
        replies.extend(child);
        replies.push(vec![Content::Text("MAIN_DONE".into())]);
        let mut replies = replies.into_iter();
        let mut memory = Memory::default();
        let mut actions = answering(Policy::default(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        let (mut asked, mut results, mut requests) = (Vec::new(), Vec::new(), 0);
        let turn = super::run_turn(
            &mut actions,
            &[],
            &mut |request| {
                let messages = match &request {
                    TurnRequest::Conversation(messages, ..) => *messages,
                    TurnRequest::Isolated(request, ..) => &request.messages,
                    TurnRequest::WebFetch(_) => unreachable!("nothing is fetched"),
                };
                requests += 1;
                if let Some(Message::UserBlocks(blocks)) = messages.last() {
                    results.extend(blocks.iter().filter_map(|block| match block {
                        Content::ToolResult(result) => {
                            Some((result.tool_use_id.clone(), result.content.clone()))
                        }
                        _ => None,
                    }));
                }
                let content = replies.next().unwrap();
                let calls = matches!(content.last(), Some(Content::ToolUse(_)));
                Ok(reply(content, if calls { "tool_use" } else { "end_turn" }))
            },
            &mut |call, _| {
                asked.push(call.id.clone());
                answer(call)
            },
            &mut |step| {
                if matches!(step, Step::AgentAnswered(call, ..) if call.id == "stopped after") {
                    cancel.stop();
                }
            },
            cancel,
            &mut |_, _| Ok(()),
        )
        .unwrap();
        drop(actions);
        Delegated {
            turn,
            asked,
            results,
            requests,
            files: memory.files.keys().cloned().collect(),
            commands: memory.commands.len(),
        }
    }

    fn write_call(id: &str) -> Content {
        let input = format!(r#"{{"file_path":"{id}.txt","content":"x"}}"#);
        Content::ToolUse(call(id, "Write", &input))
    }

    /// F12 R14 (agent-modes-120x40.json, fg-default-none-esc): a sub-agent is told that the person
    /// refused its call, which does not run, and goes on; the next call of the same reply is asked
    /// about by itself. The Turn that waits for the sub-agent gets its final message.
    #[test]
    fn a_sub_agent_goes_on_after_a_refused_call() {
        let bash = Content::ToolUse(call("bash", "Bash", r#"{"command":"mkdir marker"}"#));
        for (no, told) in [
            (Answer::No, REFUSED.to_owned()),
            (
                Answer::NoWith("Not there.".into()),
                format!("{REFUSED_WITH}Not there."),
            ),
        ] {
            let child = vec![
                vec![write_call("one"), bash.clone(), write_call("two")],
                vec![Content::Text("CHILD_DONE".into())],
            ];
            let done = delegated(
                child,
                &Cancel::default(),
                &mut |call| match call.id.as_str() {
                    "two" => Answer::Yes,
                    _ => no.clone(),
                },
            );
            assert_eq!(done.asked, ["one", "bash", "two"]);
            assert!(!done.turn.stopped);
            assert_eq!(done.requests, 4);
            for (at, id) in ["one", "bash"].into_iter().enumerate() {
                assert_eq!(done.results[at], (id.to_owned(), told.clone()));
            }
            assert!(told.starts_with("Permission for this tool use was denied. "));
            let (outer, ended) = &done.results[3];
            assert_eq!(outer, "outer");
            assert!(ended.contains("CHILD_DONE"), "{ended}");
            assert_eq!(done.commands, 0);
            let files: Vec<_> = done
                .files
                .iter()
                .filter_map(|file| file.file_name())
                .collect();
            assert_eq!(files, ["two.txt"]);
        }
    }

    /// A question that closes without the person's word ends the Turn that asked it, also of an
    /// agent that goes on after the person's No: a sub-agent, whose caller's Turn ends with it, and
    /// a workflow's agent. No call runs and nothing more is sent.
    #[test]
    fn a_question_that_closes_ends_any_agents_turn() {
        let child = vec![vec![write_call("one"), write_call("two")]];
        let done = delegated(child, &Cancel::default(), &mut |_| Answer::Closed);
        assert_eq!(done.asked, ["one"]);
        assert!(done.turn.stopped);
        assert_eq!(done.requests, 2);
        assert!(done.files.is_empty());

        for (answer, stops) in [(Answer::Closed, true), (Answer::No, false)] {
            let mut memory = Memory::default();
            let mut actions = answering(Policy::default(), &mut memory);
            actions.goes_on_after_no = true;
            let mut requests = 0;
            let turn = super::run_turn(
                &mut actions,
                &[],
                &mut |_| {
                    requests += 1;
                    Ok(match requests {
                        1 => reply(vec![write_call("one")], "tool_use"),
                        _ => reply(vec![Content::Text("Done".into())], "end_turn"),
                    })
                },
                &mut |_, _| answer.clone(),
                &mut |_| {},
                &Cancel::default(),
                &mut |_, _| Ok(()),
            )
            .unwrap();
            drop(actions);
            assert_eq!((turn.stopped, requests), (stops, if stops { 1 } else { 2 }));
            assert!(memory.files.is_empty());
        }
    }

    /// A stop that comes with the person's No, after it or just before, ends the sub-agent, and
    /// the Turn that waits for it, without another request, and the call does not run.
    #[test]
    fn a_stop_at_a_sub_agents_question_ends_it() {
        for stop in [Cancel::stop, Cancel::cancel] {
            let cancel = Cancel::default();
            let child = vec![vec![write_call("one"), write_call("two")]];
            let done = delegated(child, &cancel, &mut |_| {
                stop(&cancel);
                Answer::No
            });
            assert_eq!(done.asked, ["one"]);
            assert!(done.turn.stopped);
            assert_eq!(done.requests, 2);
            assert!(done.files.is_empty());
        }
        // The refusal was told already: the next call is not asked about.
        let child = vec![vec![write_call("stopped after"), write_call("two")]];
        let done = delegated(child, &Cancel::default(), &mut |_| Answer::No);
        assert_eq!(done.asked, ["stopped after"]);
        assert!(done.turn.stopped);
        assert_eq!(done.requests, 2);
        assert!(done.files.is_empty());
    }
}
