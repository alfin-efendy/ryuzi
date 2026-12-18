//! Print mode: one prompt, from the prompt argument and piped stdin, answered on stdout as the
//! reply's text, as one JSON result object or as stream-json records; or, with stream-json input,
//! a Turn for the first user record on stdin and one for the records queued behind it. Every run
//! answers in a Session recorded in Ryuzi's journal: a new one, or the one `-c` or `--resume`
//! reopens (ADR 0010, part 4; fixtures/sessions/print-create.json).

mod records;

use std::collections::HashMap;
use std::env;
use std::fmt::Write;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, IsTerminal, Read};
use std::process::ExitCode;
use std::sync::{MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::cli::{self, OutputFormat, PrintOptions, Reopen};
use super::debug::{self, Level};
use super::failure;
use super::selection;
use super::session::{self, Opened, Opener};
use crate::adapters::output::assembly::Disk;
use crate::adapters::output::settings::{LOCAL_FILE, PROJECT_FILE};
use crate::adapters::output::{journal, profile, temporary};
use crate::application::assembly::{self, Journal, Notice};
use crate::application::chat::{Chat, Delta, Outgoing, Refused};
use crate::application::hooks::{self, Blocked, Hook, Input};
use crate::application::pricing::{self, Spending, Usd, UNMETERED_FOLLOW_UP};
use crate::application::retry::{Interrupt, Retrying};
use crate::application::session::{MessageDetail, Recorder, ToolRecord};
use crate::application::tools::Notification;
use crate::application::tools::{
    agent, monitor, run_with_hooks, Actions, Answer, Background, Cancel, Effects, RecordDetail,
    Step, Told, TurnRequest,
};
use crate::domain::action::ToolUse;
use crate::domain::context::{Attachment, Context, Mentioned};
use crate::domain::journal::Reopened;
use crate::domain::model::ModelRef;
use crate::domain::permission::SourceSettings;
use crate::domain::plugin::{Inventory, Plugin, Scope};
use crate::domain::session::{Denied, Message};
pub(super) use crate::domain::turn::is_blank;
use crate::domain::turn::{self, Event, Reply, TurnError, Usage};
use crate::domain::workspace::PrintValues;
use records::Records;

const NO_INPUT: &str =
    "Error: Input must be provided either through stdin or as a prompt argument when using --print";
const WHITESPACE_ONLY: &str = "Error: Input contained only whitespace. Provide a prompt with text through stdin or as a prompt argument when using --print";
const STREAM_JSON_NEEDS_VERBOSE: &str =
    "Error: When using --print, --output-format=stream-json requires --verbose";
/// What text output says of a Turn the user interrupted.
const EXECUTION_ERROR: &str = "Execution error";
/// The user record an interrupted Turn adds (fixtures/print/interrupt-before-first-event.json).
const INTERRUPTED: &str = "[Request interrupted by user]";
/// ADR 0020's line for print mode without a configured Model.
const NO_MODEL: &str = "Error: No model is configured. Pass --model, set \"model\" in settings, or set ANTHROPIC_MODEL.";

/// Reads the files a prompt's mentions attach, with the notices for those too large to attach.
pub type Attach<'a> = dyn Fn(&str) -> Mentioned + 'a;

/// Why print mode has no Model to send a prompt to.
pub enum Unconfigured {
    /// No Model is configured, and Ryuzi has none of its own (ADR 0020).
    NoModel,
    /// The configured selection names no Model, or would need consent, for this reason (ADR
    /// 0036, ADR 0010).
    Refused(String),
    /// The Provider has a key but a base URL this build cannot reach yet, or the output format is
    /// one its Provider does not answer in yet.
    Unsupported,
}

/// Resolve the explicit fallback against the Active Model (ADR 0036). A different Provider
/// would need consent, which a headless run cannot give (ADR 0010).
pub fn fallback(chat: &Chat, selector: Option<&str>) -> Result<Option<String>, String> {
    let Some(selector) = selector else {
        return Ok(None);
    };
    let model = chat
        .resolve(selector)
        .map_err(|why| selection::unresolved(&why))?;
    match chat.active() {
        Some(active) if active == &model => Ok(None),
        Some(active) if active.provider == model.provider => Ok(Some(model.id)),
        _ => {
            let name = chat.name(&model.provider).unwrap_or_default().to_owned();
            Err(selection::refused(&Refused::Consent { model, name }))
        }
    }
}

/// What print mode answers with: the chat whose Session holds the configured Model, that Model's
/// ID as requests name it with the registry ID of the Provider they go to, the housekeeping to do
/// once, before the run's first request, and what interrupts the running Turn.
pub struct Configured<P, E: Effects> {
    pub tool_context: Option<ToolContext>,
    pub key_source: &'static str,
    pub recipient: Option<String>,
    pub max_turns: Option<usize>,
    pub fallback: Option<String>,
    /// The Session the engine assembled: its Chat, Actions, hooks, context and journal.
    pub session: assembly::Session<E>,
    pub model: ModelRef,
    pub prepare: Option<P>,
    pub interrupt: Interrupt,
    pub preparation_usage: Usage,
}

pub struct ToolContext {
    session: String,
    prompt_id: String,
    transcript: std::path::PathBuf,
    cwd: std::path::PathBuf,
    profile: std::path::PathBuf,
    effort: String,
    output: OutputFormat,
    include: bool,
    mask: crate::application::chat::CredentialMask,
}

impl<P: FnOnce(), E: Effects> Configured<P, E> {
    /// Only a user submission starts a new prompt for the hooks.
    #[allow(clippy::too_many_arguments)]
    fn user_prompt(
        &mut self,
        session: &mut Held<'_>,
        actions: &Actions<E>,
        prompt: &str,
        attached: &[Attachment],
        spending: &mut Spending,
        options: &PrintOptions,
        started: Instant,
    ) -> Result<Outgoing, ExitCode> {
        let output = options.output;
        let first = self.prepare.is_some();
        if let Some(prepare) = self.prepare.take() {
            prepare();
        }
        let places = actions.places();
        let mut notes = Vec::new();
        if let (Some(cwd), Some(data)) = (places.root(), profile::data_dir()) {
            let transcript = session
                .recorder
                .transcript_path()
                .unwrap_or_else(|| journal::path(&data, cwd, &session.id));
            let mut run = |hook| {
                let input = Input {
                    session_id: &session.id,
                    transcript_path: &transcript,
                    cwd,
                    profile: &data,
                    hook,
                };
                let mut report =
                    records::hook(output, options.include_hook_events, &session.id, hook);
                hooks::check(
                    self.session.hooks.as_mut(),
                    &input,
                    &self.interrupt,
                    &mut report,
                )
                .map_err(|reason| blocked(reason, prompt, output, &session.id, started))
            };
            // Even --continue opens a fresh Session when there is none to reopen.
            if first && session.reopened.id.is_none() {
                notes.extend(run(Hook::SessionStart)?);
            }
            let prompt_id = uuid_v4();
            notes.extend(run(Hook::UserPromptSubmit {
                prompt_id: &prompt_id,
                mode: actions.mode(),
                prompt,
            })?);
            self.tool_context = Some(ToolContext {
                session: session.id.clone(),
                prompt_id,
                transcript,
                cwd: cwd.to_owned(),
                profile: data,
                effort: options
                    .limits
                    .effort
                    .clone()
                    .unwrap_or_else(|| "medium".into()),
                output,
                include: options.include_hook_events,
                mask: self.session.chat.credential_mask().clone(),
            });
        }
        if self.interrupt.is_set() {
            return Err(cli::answer(EXECUTION_ERROR));
        }
        let settings = crate::adapters::output::settings::auto_compact(places.root());
        if let Some(summary) = self.session.chat.automatic_compaction(
            &settings,
            &Message::User(prompt.to_owned()),
            attached,
        ) {
            let path = session.recorder.transcript_path();
            if let Ok(reply) = summary.run(&mut |_| {}, &self.interrupt) {
                let exhausted = spending
                    .charge(summary.recipient(), &reply.model, &reply.usage)
                    .map_err(|error| cli::refuse(&failure::reason(&error), 1))?;
                self.preparation_usage = reply.usage.clone();
                if let Some(limit) = exhausted {
                    return Err(cli::refuse(
                        &format!("Error: Exceeded USD budget ({limit})"),
                        1,
                    ));
                }
                if let Some(text) = crate::domain::context::summary_message(
                    &reply.text,
                    path.as_deref(),
                    &summary.request.messages,
                ) {
                    session
                        .recorder
                        .message_with(
                            &Message::Summary(text.clone()),
                            MessageDetail::AutomaticCompaction,
                        )
                        .map_err(record_failure)?;
                    self.session.chat.compact(text);
                }
            }
            if self.interrupt.is_set() {
                return Err(cli::answer(EXECUTION_ERROR));
            }
        }
        for message in &notes {
            self.session.chat.note_prompt_context(message.clone());
        }
        let outgoing = self
            .submit(prompt, attached.to_vec())
            .map_err(|denied| refused(&denied, output))?;
        record_prompt(session, attached, prompt, &outgoing)?;
        for message in notes {
            session.recorder.message(&message).map_err(record_failure)?;
        }
        Ok(outgoing)
    }

    /// Submits `prompt` through the chat's dispatch check, which starts its Turn and builds the
    /// request from the Session's history, the files the prompt's mentions `attached` and the
    /// prompt; the files join the history with it, so a later request of the run carries them
    /// too (measured with two stream-json user records 2026-12-14; ticket 30).
    fn submit(&mut self, prompt: &str, attached: Vec<Attachment>) -> Result<Outgoing, Denied> {
        let mentioned = Mentioned {
            attached,
            ..Mentioned::default()
        };
        self.session.chat.submit_with(prompt, &mentioned)
    }

    /// Both output paths use the same tool loop. A round ends with a reply, regardless of
    /// retries or a fallback before that reply. The next send happens only after the journal
    /// has recorded all of the round's tool results (fixtures/print/max-turns.json). With
    /// `ended`, the ends of background commands that came while a request was out are taken up
    /// before each of its events and given to it. With `stop`, the Stop hooks run after a reply
    /// that leaves no tool call to run, and a block sends one more request with their reminder.
    /// Each call is one Turn, whose start and end go to the debug log.
    #[allow(clippy::too_many_arguments)]
    fn send(
        &mut self,
        outgoing: Outgoing,
        spending: &mut Spending,
        actions: &mut Actions<E>,
        recorder: &mut Recorder,
        event: &mut dyn FnMut(Event),
        observe: &mut dyn FnMut(Step<'_>, hooks::Meta),
        ended: Option<&mut dyn FnMut(&Notification)>,
        stop: bool,
    ) -> Result<Printed, TurnError> {
        let turn = debug::turn_start();
        let outcome = self.send_turn(
            outgoing, spending, actions, recorder, event, observe, ended, stop,
        );
        debug::turn_end(turn);
        outcome
    }

    #[allow(clippy::too_many_arguments)]
    fn send_turn(
        &mut self,
        mut outgoing: Outgoing,
        spending: &mut Spending,
        actions: &mut Actions<E>,
        recorder: &mut Recorder,
        event: &mut dyn FnMut(Event),
        observe: &mut dyn FnMut(Step<'_>, hooks::Meta),
        mut ended: Option<&mut dyn FnMut(&Notification)>,
        stop: bool,
    ) -> Result<Printed, TurnError> {
        let mut messages = std::mem::take(&mut outgoing.request.messages);
        let prompted = messages.len();
        let compact_settings =
            crate::adapters::output::settings::auto_compact(actions.places().root());
        let transcript_path = recorder.transcript_path();
        let mut fallback = self.fallback.as_deref();
        let mut rounds = 0;
        let mut context_anchor = outgoing.context_anchor;
        let mut skill_bodies = 0;
        let mut partial: Option<Reply> = None;
        let mut reached = None;
        let bounded = self.max_turns.is_some() || spending.limit.is_some();
        let reminders = outgoing.request.context.reminders.len();
        let mut helper_error: Option<String> = None;
        let mut isolated_usage = std::mem::take(&mut self.preparation_usage);
        let mut apart_usage = Usage::default();
        // A Stop hook that blocks keeps the Turn going: the loop runs again over the history,
        // the Turn's messages and the hooks' reminder
        // (fixtures/extensions/stop-hook-print.json).
        let cap = super::stop_block_cap();
        let mut total: Option<Reply> = None;
        let mut denied = Vec::new();
        let mut blocked = hooks::StopBlocks::default();
        let outcome = loop {
            let previous = rounds;
            let outcome = run_with_hooks(
                actions,
                &messages,
                &mut |request| {
                    let metered = spending.limit.is_some()
                        && (self.key_source == "combo" || outgoing.recipient() != "opencode-free");
                    let (wire, denials, ends, added, save_compaction) = match request {
                        TurnRequest::Conversation(
                            wire,
                            denials,
                            ends,
                            counts,
                            added,
                            save_compaction,
                        ) => {
                            for text in counts {
                                outgoing.count_mcp_result(text, &self.interrupt);
                            }
                            (wire, denials, ends, added, save_compaction)
                        }
                        TurnRequest::Isolated(request, agent, apart) => {
                            // A sub-agent launched in the background spends for the run, not for
                            // the Turn that launched it
                            // (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the
                            // plugin's agent: 24 input tokens in the Turn's usage, 48 in the run's).
                            let spent = match apart {
                                true => &mut apart_usage,
                                false => &mut isolated_usage,
                            };
                            if let Some(error) = &helper_error {
                                return Err(TurnError::Invalid(error.clone()));
                            }
                            let reply = outgoing.isolated(
                                request,
                                agent,
                                &mut |part| {
                                    if metered && matches!(part, Event::FollowUp(_)) {
                                        helper_error = Some(UNMETERED_FOLLOW_UP.into());
                                        self.interrupt.set();
                                    }
                                },
                                &self.interrupt,
                            );
                            let reply = match reply {
                                Ok(reply) => reply,
                                Err(TurnError::Interrupted) => return Err(TurnError::Interrupted),
                                Err(error) => {
                                    if let TurnError::Dropped { usage, .. }
                                    | TurnError::StreamStopped {
                                        partial: Some(usage),
                                        ..
                                    } = &error
                                    {
                                        *spent = std::mem::take(spent) + usage.as_ref().clone();
                                    }
                                    return Err(TurnError::Failed(
                                        failure::reason(&error).into_owned(),
                                    ));
                                }
                            };
                            *spent = std::mem::take(spent) + reply.usage.clone();
                            let responder = self.session.chat.combo_model();
                            let provider = responder
                                .as_ref()
                                .map_or(self.model.provider.as_str(), |m| &m.provider);
                            let error = match spending.charge(provider, &reply.model, &reply.usage)
                            {
                                Ok(None) => return Ok(reply),
                                Ok(Some(limit)) => format!("Error: Exceeded USD budget ({limit})"),
                                Err(error) => failure::reason(&error).into_owned(),
                            };
                            helper_error = Some(error.clone());
                            return Err(TurnError::Invalid(error));
                        }
                        TurnRequest::WebFetch(request) => {
                            let helper = outgoing.helper(request).ok_or_else(|| {
                                TurnError::Invalid("No active Model for the web tool.".into())
                            })?;
                            if let Some(error) = &helper_error {
                                return Err(TurnError::Invalid(error.to_owned()));
                            }
                            if spending.limit.is_some()
                                && spending
                                    .cost(helper.recipient(), &helper.model, &Usage::default())
                                    .is_none()
                            {
                                return Err(TurnError::Invalid(pricing::UNPRICED_HELPER.into()));
                            }
                            let reply = helper.send(&self.interrupt)?;
                            match spending.charge(helper.recipient(), &reply.model, &reply.usage) {
                                Ok(Some(limit)) => {
                                    helper_error =
                                        Some(format!("Error: Exceeded USD budget ({limit})"))
                                }
                                Ok(None) => {}
                                Err(TurnError::Invalid(error)) => helper_error = Some(error),
                                Err(error) => return Err(error),
                            }
                            return Ok(reply);
                        }
                    };
                    if let Some(error) = helper_error.take() {
                        reached = partial.take().map(|mut reply| {
                            reply.content.clear();
                            (
                                reply,
                                messages[prompted..]
                                    .iter()
                                    .chain(added)
                                    .cloned()
                                    .collect::<Vec<_>>(),
                                denials.to_vec(),
                                End::Budget(spending.limit.expect("budget failure")),
                            )
                        });
                        return Err(TurnError::Invalid(error));
                    }
                    if self.max_turns == Some(rounds) {
                        // The tool loop has appended its completed exchanges to the original
                        // messages. Keep those exchanges in the Session even though sending stops.
                        reached = partial.take().map(|reply| {
                            (
                                reply,
                                messages[prompted..].iter().chain(added).cloned().collect(),
                                denials.to_vec(),
                                End::MaxTurns(rounds),
                            )
                        });
                        return Err(TurnError::Invalid(format!(
                            "Error: Reached max turns ({rounds})"
                        )));
                    }
                    if let Some(reminder) = spending.reminder() {
                        let context = std::sync::Arc::make_mut(&mut outgoing.request.context);
                        context.reminders.truncate(reminders);
                        context.reminders.push(reminder);
                    }
                    let mut compacted_wire = None;
                    let mut boundary = None;
                    if rounds > 0 {
                        if let Some((summary, reply)) = outgoing.round_compaction(
                            &compact_settings,
                            wire,
                            context_anchor,
                            transcript_path.as_deref(),
                            &self.interrupt,
                        ) {
                            let exhausted = spending.charge(
                                outgoing.recipient(),
                                &reply.model,
                                &reply.usage,
                            )?;
                            isolated_usage = std::mem::take(&mut isolated_usage) + reply.usage;
                            if let Some(limit) = exhausted {
                                reached = partial.take().map(|mut previous| {
                                    previous.content.clear();
                                    (
                                        previous,
                                        messages[prompted..].iter().chain(added).cloned().collect(),
                                        denials.to_vec(),
                                        End::Budget(limit),
                                    )
                                });
                                return Err(TurnError::Invalid(format!(
                                    "Error: Exceeded USD budget ({limit})"
                                )));
                            }
                            if let Some(summary) = summary {
                                save_compaction(summary.clone())?;
                                outgoing.reset_after_compaction();
                                let mut next = wire.to_vec();
                                crate::domain::journal::compact(&mut next, summary.clone());
                                compacted_wire = Some(next);
                                context_anchor = Default::default();
                                boundary = Some(Message::Summary(summary));
                            }
                        }
                    }
                    let wire = compacted_wire.as_deref().unwrap_or(wire);
                    // Native adapters announce an empty reply's follow-up before exposing
                    // the first request's usage. Stop there if we cannot price that request.
                    let mut unmetered = false;
                    debug::log(
                        Level::Debug,
                        &format!(
                            "[API REQUEST] dispatching to {} model={}",
                            self.model.provider, self.model.id
                        ),
                    );
                    let reply = dispatch(
                        &mut outgoing,
                        wire,
                        fallback.take(),
                        &mut |part| {
                            if let Some(ended) = ended.as_mut() {
                                for notification in ends() {
                                    ended(&notification);
                                }
                            }
                            if metered && matches!(part, Event::FollowUp(_)) {
                                unmetered = true;
                                self.interrupt.set();
                            } else {
                                event(part);
                            }
                        },
                        &self.interrupt,
                    );
                    if unmetered {
                        return Err(TurnError::Invalid(UNMETERED_FOLLOW_UP.into()));
                    }
                    let reply = reply?;
                    if !reply.content.is_empty() {
                        context_anchor.observe(reply.usage.context());
                    }
                    rounds += 1;
                    let responder = self.session.chat.combo_model();
                    let provider = responder
                        .as_ref()
                        .map_or(self.model.provider.as_str(), |m| &m.provider);
                    if let Some(limit) = spending.charge(provider, &reply.model, &reply.usage)? {
                        // Preserve the assistant blocks, but never run or record a tool result
                        // for an exhausted round (fixtures/print/max-budget-usd.json).
                        let reply = match partial.take() {
                            Some(previous) => previous.followed_by(reply),
                            None => reply,
                        };
                        let message = format!("Error: Exceeded USD budget ({limit})");
                        reached = Some((
                            reply,
                            messages[prompted..]
                                .iter()
                                .chain(added)
                                .cloned()
                                .chain(boundary)
                                .collect(),
                            denials.to_vec(),
                            End::Budget(limit),
                        ));
                        return Err(TurnError::Invalid(message));
                    }
                    // run_turn returns no partial result on a refused send. Retain the usage
                    // and timing of preceding tool replies only when a limit can stop the loop.
                    if bounded && reply.stop_reason.as_deref() == Some("tool_use") {
                        partial = Some(match partial.take() {
                            Some(previous) => previous.followed_by(reply.clone()),
                            None => reply.clone(),
                        });
                    }
                    Ok(reply)
                },
                &mut |_, _| Answer::Unanswerable,
                observe,
                &Cancel::with_interrupt(self.interrupt.clone()),
                &mut |message, detail| match detail {
                    Some(RecordDetail::Message(detail)) => recorder.message_with(message, detail),
                    Some(RecordDetail::Tool(detail)) => {
                        if matches!(detail, ToolRecord::Body(_)) {
                            skill_bodies += 1;
                        }
                        recorder.tool(message, detail)
                    }
                    Some(RecordDetail::Exit(path, mode)) => {
                        recorder.exited_plan(message, path, mode)
                    }
                    _ => recorder.message(message),
                },
                &mut |call, mode, child| {
                    let ctx = self.tool_context.as_ref()?;
                    let hook = Hook::PreToolUse {
                        call,
                        mode,
                        prompt_id: &ctx.prompt_id,
                        effort: &ctx.effort,
                        child,
                    };
                    let input = Input {
                        session_id: &ctx.session,
                        transcript_path: &ctx.transcript,
                        cwd: &ctx.cwd,
                        profile: &ctx.profile,
                        hook,
                    };
                    let mut report = records::hook(ctx.output, ctx.include, &ctx.session, hook);
                    let mut hooks = (self.session.hooks)
                        .run(&input, &self.interrupt, &mut report)
                        .ok()?
                        .verdict?;
                    if hooks.after.is_some() {
                        hooks.post_progress = Some(Box::new(records::post_tool(ctx, call)));
                    }
                    Some(hooks)
                },
            );
            let turn = match outcome {
                Ok(turn) => turn,
                Err(error) => break Err(error),
            };
            messages.extend(turn.messages);
            denied.extend(turn.denials);
            let reply = match total.take() {
                Some(earlier) => earlier.followed_by(turn.reply),
                None => turn.reply,
            };
            if turn.stopped {
                break Ok((reply, End::Interrupted));
            }
            let blocks = match &self.tool_context {
                Some(ctx) if stop => {
                    // No request is out now: a command that ended since the last one is
                    // taken up here, so the hooks are told only of what still runs.
                    for notification in actions.ended_now() {
                        if let Some(ended) = ended.as_mut() {
                            ended(&notification);
                        }
                    }
                    let background: Vec<_> = actions.shells().cloned().collect();
                    let hook = Hook::Stop {
                        prompt_id: &ctx.prompt_id,
                        mode: actions.mode(),
                        effort: &ctx.effort,
                        active: blocked.active(),
                        reply: &reply.text,
                        background: &background,
                    };
                    let input = Input {
                        session_id: &ctx.session,
                        transcript_path: &ctx.transcript,
                        cwd: &ctx.cwd,
                        profile: &ctx.profile,
                        hook,
                    };
                    let mut report = records::hook(ctx.output, ctx.include, &ctx.session, hook);
                    let blocks = (self.session.hooks)
                        .run(&input, &self.interrupt, &mut report)
                        .map_or_else(|_| Vec::new(), |responses| responses.blocks);
                    for block in &blocks {
                        records::synthetic(ctx.output, &ctx.session, &hooks::stop_feedback(block));
                    }
                    blocks
                }
                _ => Vec::new(),
            };
            if blocks.is_empty() {
                break Ok((reply, End::Completed(skill_bodies)));
            }
            let reminder = hooks::stop_reminder(&blocks);
            if let Err(why) = recorder.message(&reminder) {
                break Err(TurnError::Failed(format!(
                    "the Session could not be recorded: {why}"
                )));
            }
            messages.push(reminder);
            if self.max_turns == Some(rounds) {
                break Ok((reply, End::MaxTurns(rounds)));
            }
            if let Some(warning) = blocked.blocked(rounds > previous + 1, cap) {
                if let Some(ctx) = &self.tool_context {
                    records::warning(ctx.output, &ctx.session, &warning);
                }
                break Ok((reply, End::Completed(skill_bodies)));
            }
            if bounded {
                partial = Some(reply.clone());
            }
            total = Some(reply);
        };
        if let Some(model) = self.session.chat.combo_model() {
            self.model = model;
        } else {
            self.model.id = outgoing.request.model;
        }
        let stats = actions.agents.stats.clone();
        match outcome {
            Ok((mut reply, end)) => {
                self.session.chat.finish_with(messages.split_off(prompted));
                self.session.chat.remember_context(context_anchor);
                reply.usage = isolated_usage + reply.usage;
                // A budget that ran out in a sub-agent launched in the background ends the run
                // as one that ran out in the Turn does.
                let exhausted = spending.limit.filter(|limit| {
                    helper_error == Some(format!("Error: Exceeded USD budget ({limit})"))
                });
                Ok(Printed {
                    stats,
                    reply,
                    apart: apart_usage,
                    denials: denied,
                    end: match exhausted {
                        Some(limit) if !matches!(end, End::Interrupted) => End::Budget(limit),
                        _ => end,
                    },
                })
            }
            Err(error) => {
                let Some((mut reply, mut added, denials, end)) = reached else {
                    self.session.chat.fail();
                    return Err(error);
                };
                if matches!(end, End::Budget(_)) && !reply.content.is_empty() {
                    let blocks = Message::AssistantBlocks(reply.content.clone());
                    if let Err(why) =
                        recorder.message_with(&blocks, MessageDetail::Reply(reply.usage.context()))
                    {
                        self.session.chat.fail();
                        return Err(TurnError::Failed(format!(
                            "the Session could not be recorded: {why}"
                        )));
                    }
                    added.push(blocks);
                }
                self.session.chat.finish_with(added);
                self.session.chat.remember_context(context_anchor);
                reply.usage = isolated_usage + reply.usage;
                denied.extend(denials);
                Ok(Printed {
                    stats,
                    reply,
                    apart: apart_usage,
                    denials: denied,
                    end,
                })
            }
        }
    }
}

/// Only the first request can change Models, and only before any response content (ADR 0034).
/// The same Provider rebuilds the request with the same account and the resolved fallback ID.
fn dispatch(
    outgoing: &mut Outgoing,
    messages: &[Message],
    fallback: Option<&str>,
    event: &mut dyn FnMut(Event),
    interrupt: &Interrupt,
) -> Result<Reply, TurnError> {
    let mut notice = |delta| {
        if let Delta::AccountRefused(line) = delta {
            cli::report(line);
        }
    };
    let Some(model) = fallback else {
        return outgoing.continue_with(messages, &mut notice, event, interrupt);
    };
    let started = std::cell::Cell::new(false);
    let result = outgoing.continue_with(
        messages,
        &mut |delta| {
            // A refusal notice names an account the Combo passed over, not arrived content.
            if !matches!(
                delta,
                Delta::Retry(_) | Delta::Resent | Delta::AccountRefused(_)
            ) {
                started.set(true);
            }
            notice(delta);
        },
        &mut |e| {
            if !matches!(e, Event::Retry(_)) {
                started.set(true);
            }
            event(e)
        },
        interrupt,
    );
    if !started.get() && !interrupt.is_set() && matches!(result, Err(TurnError::Overloaded(_))) {
        model.clone_into(&mut outgoing.request.model);
        return outgoing.continue_with(messages, &mut |_| {}, event, interrupt);
    }
    result
}

/// A Turn as print mode answers it: the reply with the usage of the Turn's own requests, those
/// of its foreground sub-agents among them, and `apart` the usage of the sub-agents it launched
/// in the background, which the run's totals count and the Turn's usage does not.
struct Printed {
    stats: agent::Stats,
    reply: Reply,
    apart: Usage,
    denials: Vec<ToolUse>,
    end: End,
}

impl Printed {
    /// What the run spent on the Turn: its own usage and its background sub-agents'.
    fn spent(&self) -> Usage {
        self.reply.usage.clone() + self.apart.clone()
    }
}

#[derive(Clone, Copy)]
enum End {
    /// Separate skill bodies count towards num_turns without consuming a request.
    Completed(u64),
    Interrupted,
    MaxTurns(usize),
    Budget(Usd),
}

const ADD_DIR_UNAVAILABLE: &str = "/add-dir isn't available in this environment.";

/// Whether `prompt` is the /add-dir command, with or without a path.
fn is_add_dir(options: &PrintOptions, prompt: &str) -> bool {
    options.output == OutputFormat::Text
        && prompt
            .trim()
            .strip_prefix("/add-dir")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// A print launch that reopens a Session needs its route before configuring the
/// Provider. Keep the same journal open through dispatch, and bind the recipient
/// after the usual consent checks. Fresh launches still open after configuration.
pub struct Launch {
    pub options: PrintOptions,
    /// A missing resume ID stops input reading, but is reported after server startup.
    missing_resume: Option<String>,
    prompts: Option<Result<Vec<String>, records::Unread>>,
    session: Option<Result<Opened, String>>,
    /// Whether the journal `-c` or `--resume` opened went to the Session's assembly.
    given: bool,
}

impl Launch {
    pub fn new(options: PrintOptions, workspace: &std::path::Path) -> Result<Self, ExitCode> {
        if let Err(refusal) = session::check_print_ids(&options.reopen, workspace) {
            if let session::Refusal::NoSuchId(id) = refusal {
                return Ok(Self {
                    options,
                    missing_resume: Some(id),
                    prompts: None,
                    session: None,
                    given: false,
                });
            }
            temporary::create_directory();
            let message = session::refused(&refusal);
            return Err(cli::refuse(&message, 1));
        }
        let reopening = matches!(
            options.reopen.source(),
            Reopen::Continue | Reopen::Resume(_)
        );
        let prompts = reopening.then(|| read_prompts(&options));
        let session = prompts.as_ref().and_then(|input| {
            let prompts = input.as_ref().ok()?;
            if input_error(&options, prompts).is_some() || is_add_dir(&options, prompts.first()?) {
                return None;
            }
            Some(session::open(
                &options.reopen,
                Opener::Print,
                options.persist,
                workspace,
                None,
            ))
        });
        Ok(Self {
            options,
            missing_resume: None,
            prompts,
            session,
            given: false,
        })
    }

    /// Report a missing resume before attempting Provider access.
    pub fn check_resume(&self) -> Result<(), String> {
        let Some(id) = &self.missing_resume else {
            return Ok(());
        };
        temporary::create_directory();
        let message = session::refused(&session::Refusal::NoSuchId(id.clone()));
        if matches!(self.options.output, OutputFormat::StreamJson) {
            records::missing_resume(id, &message);
        }
        Err(message)
    }

    /// The journal `-c` or `--resume` opened, for the Session's assembly to hold; a refusal
    /// stays for the run to report.
    pub fn take_journal(&mut self) -> Option<Opened> {
        match self.session.take() {
            Some(Ok(session)) => {
                self.given = true;
                Some(session)
            }
            other => {
                self.session = other;
                None
            }
        }
    }

    pub fn route(&self) -> Option<&str> {
        match &self.session {
            Some(Ok(session)) => session.reopened.route.as_deref(),
            _ => None,
        }
    }
}

/// Reads the prompt from the prompt argument and stdin and answers it on stdout through the
/// chat's use cases with the `configured` Model and the Session's `context`, after writing
/// `notices` to stderr, running the tool calls of its replies with `actions`; stream-json output
/// reports the loaded `plugins` and those that failed in system/init. The files the
/// prompt's mentions name are attached before it as `attach` reads them, and the notices for those
/// too large open the environment message (fixtures/context/file-mentions-print.json). The input
/// errors, then the stream-json output check, then a missing or refused Model, are reported before
/// anything is sent and leave nothing behind; the Session's refusals (an unknown `--resume` value,
/// a Session another process writes) come before the Model's. A reopened history its journal last
/// sent to another Provider than the Active Model's is refused, as it needs consent (ADR 0010, part
/// 3). A prompt the dispatch check refuses sends nothing. With stream-json input the prompts are
/// the user records on stdin instead.
///
/// Explicit Session IDs have already been checked before reading input. The Session's
/// journal records the prompt before the request and the Turn as it runs. A
/// reopened Session first writes what it owes, and its history comes before the prompt (ADR 0010,
/// part 4).
pub fn run<P: FnOnce(), E: Effects>(
    launch: Launch,
    notices: &[String],
    configured: Result<Configured<P, E>, Unconfigured>,
    plugins: &Inventory,
    attach: &Attach<'_>,
) -> ExitCode {
    let Launch {
        options,
        prompts,
        session,
        given,
        missing_resume: _,
    } = launch;
    let started = Instant::now();
    let prompts = match prompts.unwrap_or_else(|| read_prompts(&options)) {
        Ok(prompts) => prompts,
        Err(records::Unread::Malformed(message)) => {
            temporary::create_directory();
            return cli::refuse(&message, 1);
        }
        Err(records::Unread::Unsupported) => return cli::unsupported(),
    };
    if let Some(message) = input_error(&options, &prompts) {
        temporary::create_directory();
        return cli::refuse(message, 1);
    }
    debug::proceed();
    let Some(prompt) = prompts.first() else {
        temporary::create_directory();
        return ExitCode::SUCCESS;
    };
    let mut spending = match spending(&options.limits, configured.as_ref().ok()) {
        Ok(spending) => spending,
        Err(reason) => return cli::refuse(reason, 1),
    };
    // /add-dir is the shell's: print mode answers it on stdout and sends nothing
    // (fixtures/settings/add-dir-120x40-and-print.json, print-slash and print-slash-noarg), after
    // creating the temporary directory as the comparator does (evidence
    // 2536c73b-9e09-4414-b880-6b397057026d). A reader that has gone ends it quietly, as a root
    // query's does.
    if is_add_dir(&options, prompt) {
        temporary::create_directory();
        return cli::answer(&format!("{ADD_DIR_UNAVAILABLE}\n"));
    }
    // The journal `-c` or `--resume` reopened is the Session's since its assembly; a new
    // Session's journal opens now, with the recipient its Chat gives.
    let fresh = match session {
        Some(Ok(session)) => Some(session),
        None if given => None,
        None => match open(&options.reopen, options.persist, configured.as_ref().ok()) {
            Ok(session) => Some(session),
            Err(refusal) => {
                temporary::create_directory();
                return cli::refuse(&refusal, 1);
            }
        },
        Some(Err(refusal)) => {
            temporary::create_directory();
            return cli::refuse(&refusal, 1);
        }
    };
    let Some(mut run) = set_up(configured, notices) else {
        return ExitCode::FAILURE;
    };
    {
        let held = run.session.journal.clone();
        let (id, reopened) = match (&fresh, &held) {
            (Some(session), _) => (&session.id, &session.reopened),
            (None, Some(held)) => (&held.id, &held.reopened),
            (None, None) => unreachable!("print mode's Session has a journal"),
        };
        run.session.chat.set_session_id(id);
        debug::session(id);
        {
            let mut actions = (run.session.actions.lock()).unwrap_or_else(PoisonError::into_inner);
            actions.set_task_tools(Some(&run.model.id), |key| std::env::var(key).ok());
            actions.set_plan_profile(profile::data_dir());
            actions.reopen_tools(reopened);
        }
        if let Err(refusal) = run.session.chat.reopen_headless(reopened) {
            cli::report(format_args!("Error: {}", selection::refused(&refusal)));
            return ExitCode::FAILURE;
        }
        // Provider identity alone does not bind a restored history to its original account and endpoint.
        if !reopened.history.is_empty()
            && run.session.chat.active().is_some()
            && !crate::adapters::output::journal::matches_recipient(
                reopened,
                run.recipient.as_deref(),
                false,
            )
        {
            return cli::refuse(&format!("Error: Sending this conversation to {} requires confirmation. Start a new Session. Nothing was sent.",run.model.provider),1);
        }
    }
    // Record and text input use the same Session for Bash output and background tasks.
    let recipient = options.persist.then(|| writable_recipient(&run)).flatten();
    let journal = run
        .session
        .bind_recorder(fresh, options.persist, recipient.as_deref(), &Disk)
        .expect("print mode's Session has a journal");
    let mut session = Held::of(&journal);
    if let Some(name) = &options.name {
        session.recorder.name(name);
    }
    let shared = run.session.actions.clone();
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let actions = &mut *held;
    let context = run.session.context.clone();
    if options.records {
        return answer_records(
            prompts,
            &mut session,
            run,
            actions,
            &context,
            plugins,
            started,
            spending,
            attach,
            &options,
        );
    }
    let mentioned = attach(prompt);
    run.session
        .chat
        .set_context(context.with_notices(&mentioned.notices));
    let outgoing = match run.user_prompt(
        &mut session,
        actions,
        prompt,
        &mentioned.attached,
        &mut spending,
        &options,
        started,
    ) {
        Ok(outgoing) => outgoing,
        Err(code) => return code,
    };
    if options.output == OutputFormat::StreamJson {
        let mut records = Records::new(
            run.model.clone(),
            actions.mode(),
            session.id.clone(),
            plugins,
        )
        .holding();
        records.init(actions, run.key_source);
        let outcome = records.turn(
            &mut run,
            outgoing,
            &mut spending,
            actions,
            started,
            &mut session.recorder,
            None,
        );
        // The same wait as text and json output's, below; each notification Turn writes its
        // records as the first Turn does, after the end's own records
        // (fixtures/background/bg-start-1-print.json, stdoutSequence and resultRecords[1]).
        let mut stopped = Vec::new();
        let outcome = notification_turns(
            (&mut run, &mut *actions, &mut session),
            options.output,
            outcome,
            |outcome| matches!(outcome, Ok(End::Completed(_))),
            Actions::running,
            &mut stopped,
            &mut |(run, actions, session), outgoing, notification, _| {
                records.ended(notification);
                records.init(actions, run.key_source);
                records.turn(
                    run,
                    outgoing,
                    &mut spending,
                    actions,
                    Instant::now(),
                    &mut session.recorder,
                    Some(notification),
                )
            },
        );
        for task in &stopped {
            records.stopped(task);
        }
        // A result still held when the wait ends, whatever ended it, is written now.
        records.release(&spending, &actions.agents.stats);
        return match outcome {
            Ok(Ok(_)) => ExitCode::SUCCESS,
            Ok(Err(code)) | Err(code) => code,
        };
    }
    let console = tells_console(
        options.output,
        io::stderr().is_terminal(),
        io::stdout().is_terminal(),
    );
    let mut notices = Notices::new(started);
    let outcome = run.send(
        outgoing,
        &mut spending,
        actions,
        &mut session.recorder,
        &mut |event| {
            if let (true, Event::Retry(retrying)) = (console, event) {
                if let Some(notice) = notices.notice(&retrying, Instant::now()) {
                    cli::report(notice);
                }
            }
        },
        &mut |_, _| {},
        None,
        true,
    );
    // A background command that ended while its Turn ran was announced within that Turn
    // (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa, o19). Print mode then waits for those still
    // running ([`notification_turns`]): each one's end sends its notification as the next prompt,
    // and the run answers with the last Turn's result
    // (fixtures/authorization/bash-failures-print.json, bash-process-control-print.json). Ctrl+C
    // during the wait ends it: the run answers with the last Turn's result, and the commands
    // still running end with the run, their folders removed (ADR 0019; what the comparator does
    // then is not measured).
    let mut earlier = Usage::default();
    let mut index = 0;
    let mut told = Told::Ended;
    let outcome = notification_turns(
        (&mut run, &mut *actions, &mut session),
        options.output,
        outcome,
        |outcome| matches!(outcome, Ok(turn) if matches!(turn.end, End::Completed(_))),
        Actions::running,
        &mut Vec::new(),
        &mut |(run, actions, session), outgoing, notification, previous| {
            if let Ok(turn) = &previous {
                earlier = std::mem::take(&mut earlier) + turn.spent();
            }
            index += 1;
            told = notification.told;
            print_turn(
                run,
                actions,
                outgoing,
                &mut spending,
                (&mut notices, console),
                session,
            )
        },
    );
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(code) => return code,
    };
    match outcome {
        Ok(turn) => {
            let cost = spending.cost(&run.model.provider, &turn.reply.model, &turn.spent());
            let text = match (options.output, turn.end) {
                (OutputFormat::Json, _) if index > 0 => json_line(&notification_result(
                    &turn,
                    &run.model.provider,
                    &spending,
                    started,
                    &session.id,
                    (index, &earlier, told),
                )),
                (OutputFormat::Json, _) => json_line(&result(
                    &turn,
                    &run.model.provider,
                    cost,
                    started,
                    &session.id,
                )),
                (_, End::Budget(limit)) => format!("Error: Exceeded USD budget ({limit})"),
                (_, End::MaxTurns(limit)) => format!("Error: Reached max turns ({limit})"),
                _ => format!("{}\n", turn.reply.text),
            };
            cli::answer_with(
                &text,
                u8::from(matches!(turn.end, End::MaxTurns(_) | End::Budget(_))),
            )
        }
        // As the comparator does, the message is the turn's text result, and the run fails.
        Err(TurnError::Invalid(message)) if options.output == OutputFormat::Text => {
            cli::answer_with(&format!("{message}\n"), 1)
        }
        Err(
            error @ (TurnError::Dropped { .. }
            | TurnError::StreamStopped {
                partial: Some(_), ..
            }),
        ) if options.output == OutputFormat::Text => {
            let _ = cli::answer(&format!("{}\n", failure::reason(&error)));
            ExitCode::FAILURE
        }
        // Ctrl+C ends the Turn with the comparator's text, with no line feed, and the run
        // succeeds (fixtures/print/interrupt-text-output.json); json output's is unmeasured and
        // takes the same text.
        Err(TurnError::Interrupted) => cli::answer(EXECUTION_ERROR),
        // After its retries, a failure before response content is the turn's result, on stdout
        // and, on a terminal, on stderr too (fixtures/print/invalid-key-401.json,
        // retry-notice-terminal-stderr.json).
        Err(error) if is_unanswered(&error) => {
            let message = failure::reason(&error);
            let _ = cli::answer(&match options.output {
                OutputFormat::Json => {
                    let failure = Failure::new(&error, started);
                    json_line(&object(&failure.result(&session.id, 0)))
                }
                OutputFormat::Text | OutputFormat::StreamJson => format!("{message}\n"),
            });
            if console {
                cli::report(&message);
            }
            ExitCode::FAILURE
        }
        Err(error) => fail(&error),
    }
}

/// Runs a notification's Turn, the checked request `outgoing`, in print mode as the run's first
/// Turn runs: nobody is asked about a call, `spending` is charged, the Session's `session`
/// journal records the Turn as it runs, and a retry's wait is noticed on a console that
/// `notices` tells. No Stop hook runs after it.
fn print_turn<P: FnOnce(), E: Effects>(
    run: &mut Configured<P, E>,
    actions: &mut Actions<E>,
    outgoing: Outgoing,
    spending: &mut Spending,
    (notices, console): (&mut Notices, bool),
    session: &mut Held<'_>,
) -> Result<Printed, TurnError> {
    run.send(
        outgoing,
        spending,
        actions,
        &mut session.recorder,
        &mut |event| {
            if let (true, Event::Retry(retrying)) = (console, event) {
                if let Some(notice) = notices.notice(&retrying, Instant::now()) {
                    cli::report(notice);
                }
            }
        },
        &mut |_, _| {},
        None,
        false,
    )
}

/// What a notification Turn runs with: the configured Model, the Actions and the Session.
type Running<'a, 'b, P, E> = (
    &'a mut Configured<P, E>,
    &'a mut Actions<E>,
    &'a mut Held<'b>,
);

/// Runs a notification Turn with what it runs with, its checked request, the end that started it
/// and the last Turn's outcome, and gives its own.
type NotificationTurn<'a, P, E, T> =
    dyn FnMut(Running<'_, '_, P, E>, Outgoing, &Notification, T) -> T + 'a;

fn background_ceiling(value: Option<&str>) -> Duration {
    Duration::from_millis(value.and_then(|v| v.trim().parse().ok()).unwrap_or(600_000))
}

/// A monitor as the ceiling's warning lists it (chunk-jweyq8hm.js `Nv`): `monitor` and its
/// description in quotes, without colour sequences or control characters, its white space as
/// single spaces, cut to 60 UTF-16 units without splitting a character; `monitor` alone when
/// nothing of the description is left (chunk-wpg1dt0m.js `Uj`).
fn listed(description: &str) -> String {
    let mut plain = String::new();
    let mut chars = description.chars().peekable();
    while let Some(c) = chars.next() {
        let csi = c == '\u{9b}' || (c == '\u{1b}' && chars.next_if_eq(&'[').is_some());
        if csi {
            // Parameters and intermediates up to the sequence's final byte.
            while chars.next().is_some_and(|c| !('@'..='~').contains(&c)) {}
        } else if !c.is_control() || c.is_whitespace() {
            plain.push(c);
        }
    }
    let mut shown = String::new();
    let mut units = 0;
    for c in plain
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
    {
        units += c.len_utf16();
        if units > 60 {
            break;
        }
        shown.push(c);
    }
    match shown.is_empty() {
        true => "monitor".into(),
        false => format!("monitor \"{shown}\""),
    }
}

/// Print mode's wait after a Turn whose `outcome` the check `completed` passes, for every output
/// format: while a background command still runs, its end's notification is the prompt of the
/// next Turn, recorded as a prompt and run by `turn` with the end and the last outcome, until none
/// runs or Ctrl+C ends the wait (then the commands still running end with the run). Gives the last
/// Turn's outcome, or the exit code of a prompt refused or not recorded. `awaited` says whether
/// the wait goes on: while anything runs ([`Actions::running`]), or, between the Turns of
/// stream-json input, only while a background sub-agent's end is still to be told
/// ([`Actions::awaits_agent_turn`]).
fn notification_turns<P: FnOnce(), E: Effects, T>(
    (run, actions, session): Running<'_, '_, P, E>,
    output: OutputFormat,
    mut outcome: T,
    completed: impl Fn(&T) -> bool,
    awaited: fn(&Actions<E>) -> bool,
    stopped: &mut Vec<Background>,
    turn: &mut NotificationTurn<'_, P, E, T>,
) -> Result<T, ExitCode> {
    let interrupt = run.interrupt.clone();
    let ceiling = background_ceiling(env::var("RYUZI_PRINT_BG_WAIT_CEILING_MS").ok().as_deref());
    while completed(&outcome) && awaited(actions) {
        let idle = Instant::now();
        let limited = !ceiling.is_zero() && actions.only_monitors_running();
        let expired = || limited && idle.elapsed() >= ceiling;
        let Some(notification) = actions.notification(Some(&|| interrupt.is_set() || expired()))
        else {
            if !interrupt.is_set() && expired() {
                *stopped = actions.stop_monitors();
                if !stopped.is_empty() {
                    let tasks = stopped
                        .iter()
                        .map(|task| listed(&task.shell.description))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let time = monitor::shown(ceiling.as_millis() as f64);
                    cli::report(format_args!("Background tasks still running {time} after the last turn ({tasks}); stopping them. Set RYUZI_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely."));
                }
            }
            break;
        };
        let outgoing = run
            .submit(&notification.prompt, Vec::new())
            .map_err(|denied| refused(&denied, output))?;
        record_prompt(session, &[], &notification.prompt, &outgoing)?;
        outcome = turn(
            (&mut *run, &mut *actions, &mut *session),
            outgoing,
            &notification,
            outcome,
        );
    }
    Ok(outcome)
}

/// Whether `error` is a failure before response content that ends the Turn with the comparator's
/// message as its result.
fn is_unanswered(error: &TurnError) -> bool {
    matches!(
        error,
        TurnError::Answered(_)
            | TurnError::Overloaded(_)
            | TurnError::Unreachable(_)
            | TurnError::StreamStopped { partial: None, .. }
            | TurnError::Cut
    )
}

/// Whether print mode writes its retry notices and the message of a Turn that failed to stderr as
/// well: only when stderr is a terminal, for text output, and for json output only while stdout is
/// not one; never for stream-json (fixtures/print/retry-notice-terminal-stderr.json, noticeRule).
fn tells_console(output: OutputFormat, stderr_terminal: bool, stdout_terminal: bool) -> bool {
    stderr_terminal
        && match output {
            OutputFormat::Text => true,
            OutputFormat::Json => !stdout_terminal,
            OutputFormat::StreamJson => false,
        }
}

/// The notices about retry waits that print mode writes to a terminal stderr: one before a wait
/// once the time since the Turn started plus the wait reaches 5 s, at most one per retry, as
/// `{label} · retrying in {seconds}s · attempt {n} of {max}`, the seconds rounded up
/// (fixtures/print/retry-notice-terminal-stderr.json, 500x4; static reading of the comparator's
/// notice rule).
struct Notices {
    started: Instant,
    last_by_max: HashMap<u32, u32>,
}

impl Notices {
    fn new(started: Instant) -> Notices {
        Notices {
            started,
            last_by_max: HashMap::new(),
        }
    }

    /// The notice to write for `retrying`, announced at `now`, if any.
    fn notice(&mut self, retrying: &Retrying, now: Instant) -> Option<String> {
        let waited = now.saturating_duration_since(self.started) + retrying.delay;
        let last = self.last_by_max.entry(retrying.max_retries).or_default();
        if retrying.attempt <= *last || waited < Duration::from_secs(5) {
            return None;
        }
        *last = retrying.attempt;
        let label = match &retrying.error {
            TurnError::Answered(answer) => match answer.status {
                429 => "Rate limited",
                529 => "API overloaded",
                401 | 403 => "Authentication failed",
                _ => "API error",
            },
            _ => "API error",
        };
        let seconds = retrying.delay.as_millis().div_ceil(1000);
        Some(format!(
            "{label} · retrying in {seconds}s · attempt {} of {}",
            retrying.attempt, retrying.max_retries
        ))
    }
}

/// A Turn that failed before any response content, as its error result reports it: the
/// comparator's message, the error's status and type or its connection failure, and when the Turn
/// started (fixtures/print/invalid-key-401.json, rate-limit-429.json and
/// connection-error-before-response.json, the error results).
struct Failure<'a> {
    error: &'a TurnError,
    started: Instant,
}

impl<'a> Failure<'a> {
    fn new(error: &'a TurnError, started: Instant) -> Failure<'a> {
        Failure { error, started }
    }

    /// The answer the Turn failed with, if it was one.
    fn answer(&self) -> Option<&'a turn::Answer> {
        match self.error {
            TurnError::Answered(answer) | TurnError::Overloaded(answer) => Some(answer),
            _ => None,
        }
    }

    /// The error result's members, in the fixtures' order, for `session`'s result number `index`.
    fn result(&self, session: &str, index: usize) -> Vec<(&'static str, String)> {
        let zero = || "0".to_owned();
        let mut members = vec![
            ("duration_api_ms", zero()),
            ("stop_reason", string("stop_sequence")),
            ("session_id", string(session)),
            ("total_cost_usd", zero()),
            ("usage", failure_usage()),
            ("modelUsage", "{}".to_owned()),
            ("permission_denials", "[]".to_owned()),
            ("terminal_reason", string("api_error")),
            ("fast_mode_state", string("off")),
            ("fast_mode_disabled_reason", string("sdk_opt_in_required")),
            ("subagent_stats", subagent_stats(&agent::Stats::default())),
            ("safety_stops", zero()),
            ("is_error", "true".to_owned()),
            ("num_turns", "1".to_owned()),
            ("subtype", string("success")),
        ];
        members.extend(self.kind());
        members.extend([
            ("result", string(&failure::reason(self.error))),
            ("type", string("result")),
            ("duration_ms", ms(self.started, Instant::now())),
            ("uuid", string(&uuid_v4())),
            ("queued_turn_count", zero()),
            ("result_index", index.to_string()),
        ]);
        members
    }

    /// What kind of failure it was: an answer's status and error type, or, for a request that got
    /// no response, no status and a failed connection.
    fn kind(&self) -> Vec<(&'static str, String)> {
        match self.answer() {
            Some(answer) => vec![
                ("api_error_status", answer.status.to_string()),
                (
                    "api_error_type",
                    answer.kind.as_deref().map_or("null".to_owned(), string),
                ),
            ],
            None => vec![
                ("api_error_status", "null".to_owned()),
                ("api_error", string("connection_failed")),
            ],
        }
    }
}

/// The all-zero usage of an error result, in the order the comparator writes it there.
fn failure_usage() -> String {
    let zero = || "0".to_owned();
    object(&[
        (
            "output_tokens_details",
            object(&[("thinking_tokens", zero())]),
        ),
        ("input_tokens", zero()),
        ("cache_creation_input_tokens", zero()),
        ("cache_read_input_tokens", zero()),
        ("output_tokens", zero()),
        (
            "server_tool_use",
            object(&zeros(&["web_search_requests", "web_fetch_requests"])),
        ),
        ("service_tier", string("standard")),
        (
            "cache_creation",
            object(&zeros(&[
                "ephemeral_1h_input_tokens",
                "ephemeral_5m_input_tokens",
            ])),
        ),
        ("inference_geo", string("")),
        ("iterations", "[]".to_owned()),
        ("speed", string("standard")),
        ("fallback_credit", "null".to_owned()),
    ])
}

/// Answers the user records on stdin as stream-json records: the first record in a Turn of its
/// own, then the records queued behind it in one more Turn, each Turn's request carrying the
/// Session's exchanges before it. A line that is not JSON ends the run before any Turn; no record
/// at all ends it without output. The files a record's mentions name are attached before it as
/// `attach` reads them, as for a prompt argument (measured 2026-12-14; ticket 30). A sub-agent a
/// Turn launched in the background has ended when that Turn has: its notification is the prompt
/// of a Turn of its own right after it, before the next Turn of user records and before the run
/// ends, and the launching Turn's result is held until then, as with a prompt argument
/// (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the plugin's agent; with
/// stream-json input not measured). Background commands are not waited for here, as before.
#[allow(clippy::too_many_arguments)]
fn answer_records<P: FnOnce(), E: Effects>(
    prompts: Vec<String>,
    session: &mut Held<'_>,
    mut run: Configured<P, E>,
    actions: &mut Actions<E>,
    context: &Context,
    plugins: &Inventory,
    started: Instant,
    mut spending: Spending,
    attach: &Attach<'_>,
    options: &PrintOptions,
) -> ExitCode {
    let mut records = Records::new(
        run.model.clone(),
        actions.mode(),
        session.id.clone(),
        plugins,
    )
    .holding();
    for (index, prompt) in records::turns(prompts).into_iter().enumerate() {
        let started = if index == 0 { started } else { Instant::now() };
        let mentioned = attach(&prompt);
        if index == 0 {
            run.session
                .chat
                .set_context(context.clone().with_notices(&mentioned.notices));
        }
        let outgoing = match run.user_prompt(
            session,
            actions,
            &prompt,
            &mentioned.attached,
            &mut spending,
            options,
            started,
        ) {
            Ok(outgoing) => outgoing,
            Err(code) => return code,
        };
        records.init(actions, run.key_source);
        let outcome = records.turn(
            &mut run,
            outgoing,
            &mut spending,
            actions,
            started,
            &mut session.recorder,
            None,
        );
        let mut stopped = Vec::new();
        let outcome = notification_turns(
            (&mut run, &mut *actions, &mut *session),
            options.output,
            outcome,
            |outcome| matches!(outcome, Ok(End::Completed(_))),
            Actions::awaits_agent_turn,
            &mut stopped,
            &mut |(run, actions, session), outgoing, notification, _| {
                records.ended(notification);
                records.init(actions, run.key_source);
                records.turn(
                    run,
                    outgoing,
                    &mut spending,
                    actions,
                    Instant::now(),
                    &mut session.recorder,
                    Some(notification),
                )
            },
        );
        for task in &stopped {
            records.stopped(task);
        }
        // A result still held when the wait ends, whatever ended it, is written now.
        records.release(&spending, &actions.agents.stats);
        if let Ok(Err(code)) | Err(code) = outcome {
            return code;
        }
    }
    ExitCode::SUCCESS
}

/// What the run spends, priced by the user's `modelPricing` table, which only the user's
/// settings file holds, under the budget `options` gives; or the refusal of a budget that cannot
/// price every Model the run can answer with.
fn spending<P, E: Effects>(
    options: &cli::TurnOptions,
    run: Option<&Configured<P, E>>,
) -> Result<Spending, &'static str> {
    let prices = crate::adapters::output::settings::model_pricing();
    if let Some(run) = run {
        pricing::check(
            &prices,
            options.max_budget,
            run.key_source,
            &run.model,
            run.fallback.as_deref(),
            &options.combo_targets,
        )?;
    }
    Ok(Spending::new(prices, options.max_budget))
}

/// Opens the Session `reopen` names in the current directory, or the line that refuses it.
fn open<P, E: Effects>(
    reopen: &Reopen,
    persist: bool,
    configured: Option<&Configured<P, E>>,
) -> Result<Opened, String> {
    let cwd = env::current_dir().unwrap_or_default();
    let recipient = configured.and_then(|run| run.recipient.clone());
    session::open(reopen, Opener::Print, persist, &cwd, recipient)
}

/// Create the profile binding only after a persistent launch has opened its Session.
fn writable_recipient<P, E: Effects>(run: &Configured<P, E>) -> Option<String> {
    run.recipient.clone().or_else(|| {
        session::recipient(
            &run.session.chat,
            &run.model.provider,
            |name| env::var(name).ok(),
            true,
        )
    })
}

/// The Session's journal as print mode holds it while it runs: its ID, what it reopened, and its
/// Recorder, locked for the whole run.
struct Held<'a> {
    id: String,
    reopened: &'a Reopened,
    recorder: MutexGuard<'a, Recorder>,
}

impl<'a> Held<'a> {
    fn of(journal: &'a Journal) -> Self {
        Held {
            id: journal.id.clone(),
            reopened: &journal.reopened,
            recorder: (journal.recorder.lock()).unwrap_or_else(PoisonError::into_inner),
        }
    }
}

/// Records a submitted prompt, after the files its mentions `attached` and with the Model its
/// checked request `outgoing` goes to, before that request; a Session that cannot record it fails
/// the run before anything is sent.
fn record_prompt(
    session: &mut Held<'_>,
    attached: &[Attachment],
    prompt: &str,
    outgoing: &Outgoing,
) -> Result<(), ExitCode> {
    let prompt = Message::User(prompt.to_owned());
    let recorded = session
        .recorder
        .prompt_message(attached, &prompt, &outgoing.model(), None);
    recorded.map_err(record_failure)
}

fn record_failure(why: String) -> ExitCode {
    fail(&TurnError::Failed(format!(
        "the Session could not be recorded: {why}"
    )))
}

/// hk-prompt-block has no request, API timings or terminal reason. Keep
/// the command's stderr verbatim, including its original line ending.
fn blocked(
    reason: Blocked,
    prompt: &str,
    output: OutputFormat,
    session: &str,
    started: Instant,
) -> ExitCode {
    let result = format!(
        "UserPromptSubmit operation blocked by hook:\n[{}]: {}\n\nOriginal prompt: {prompt}",
        reason.command, reason.stderr
    );
    if output == OutputFormat::Text {
        return cli::answer(&format!("{result}\n"));
    }
    cli::answer(&json_line(&object(&[
        ("is_error", "false".into()),
        ("duration_api_ms", "0".into()),
        ("num_turns", "0".into()),
        ("stop_reason", "null".into()),
        ("session_id", string(session)),
        ("total_cost_usd", "0".into()),
        ("usage", failure_usage()),
        ("modelUsage", "{}".into()),
        ("permission_denials", "[]".into()),
        ("fast_mode_state", string("off")),
        ("fast_mode_disabled_reason", string("sdk_opt_in_required")),
        ("subagent_stats", subagent_stats(&agent::Stats::default())),
        ("safety_stops", "0".into()),
        ("subtype", string("success")),
        ("result", string(&result)),
        ("type", string("result")),
        ("duration_ms", ms(started, Instant::now())),
        ("uuid", string(&uuid_v4())),
        ("queued_turn_count", "0".into()),
        ("result_index", "0".into()),
    ])))
}

/// The configured Model, after setting up the temporary directory and writing `notices`; `None`
/// after reporting why there is none.
fn set_up<P, E: Effects>(
    configured: Result<Configured<P, E>, Unconfigured>,
    notices: &[String],
) -> Option<Configured<P, E>> {
    let configured = match configured {
        Ok(configured) => configured,
        Err(Unconfigured::NoModel) => {
            cli::report(NO_MODEL);
            return None;
        }
        Err(Unconfigured::Refused(reason)) => {
            cli::report(format_args!("Error: {reason}"));
            return None;
        }
        Err(Unconfigured::Unsupported) => {
            let _ = cli::unsupported();
            return None;
        }
    };
    temporary::create_directory();
    for notice in notices {
        cli::report(notice);
    }
    Some(configured)
}

/// A prompt the dispatch check refused, with nothing sent. When one Provider without access lists
/// the Model, text output writes the comparator's turn result for a request without a credential
/// on stdout (fixtures/print/input-and-value-errors.json, ADR 0036); otherwise the refusal goes to
/// stderr. The run fails.
fn refused(denied: &Denied, output: OutputFormat) -> ExitCode {
    let message = selection::denied(denied);
    match denied {
        Denied::NotLoggedIn(model)
            if model.providers.len() == 1 && output == OutputFormat::Text =>
        {
            let _ = cli::answer(&format!("{message}\n"));
        }
        _ => cli::report(format_args!("Error: {message}")),
    }
    ExitCode::FAILURE
}

/// Reports a Turn that got no reply on stderr; the run fails.
fn fail(error: &TurnError) -> ExitCode {
    cli::report(format_args!("ryuzi: {}", failure::reason(error)));
    ExitCode::FAILURE
}

/// One notice per withheld setting, naming the files that contributed to it
/// (fixtures/settings/additional-directories-git-tracked-local-print.json), then
/// the notice for project env values withheld under ADR 0006.
pub fn untrusted_notices(
    values: &PrintValues,
    ignored_local: Option<&SourceSettings>,
    key: &str,
    state_file: &str,
) -> Vec<String> {
    let remedy = remedy(key, state_file);
    let entries = |count: usize| if count == 1 { "entry" } else { "entries" };
    let mut notices = Vec::new();
    for (setting, project, local) in [
        (
            "allow",
            values.ignored_allow_rules,
            ignored_local.map_or(0, |settings| settings.allow.len()),
        ),
        (
            "additionalDirectories",
            values.ignored_additional_directories,
            ignored_local.map_or(0, |settings| settings.directories.len()),
        ),
    ] {
        let files = match (project, local) {
            (0, 0) => continue,
            (0, _) => LOCAL_FILE.to_owned(),
            (_, 0) => PROJECT_FILE.to_owned(),
            _ => format!("{PROJECT_FILE} and {LOCAL_FILE}"),
        };
        let count = project + local;
        notices.push(format!(
            "Ignoring {count} permissions.{setting} {} from {files}: {remedy}",
            entries(count)
        ));
    }
    let withheld = &values.withheld_env;
    if !withheld.is_empty() {
        notices.push(format!(
            "Ignoring {} env {} from {PROJECT_FILE} that would change where requests go or the \
             credentials they carry ({}): {remedy}",
            withheld.len(),
            entries(withheld.len()),
            withheld.join(", ")
        ));
    }
    notices
}

/// The lines print mode writes before the request for the `notices` its Session's assembly gave,
/// in their order. `key` is the folder whose trust record decides, as its `projects` entry in
/// `state_file` names it.
pub fn notices(notices: Vec<Notice>, key: &str, state_file: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for notice in notices {
        match notice {
            Notice::Untrusted {
                values,
                ignored_local,
            } => lines.extend(untrusted_notices(
                &values,
                ignored_local.as_ref(),
                key,
                state_file,
            )),
            Notice::WithheldHooks { file, count } => {
                lines.push(withheld_hooks(file, count, key, state_file));
            }
            Notice::WithheldPlugins(plugins) => {
                lines.extend(withheld_plugin_notices(&plugins, key, state_file));
            }
            Notice::WithheldProjectServers { count } => {
                lines.push(withheld_project_servers(count, key, state_file));
            }
            Notice::ToolServer(line) => lines.push(line),
        }
    }
    lines
}

pub fn withheld_hooks(file: &str, count: usize, key: &str, state_file: &str) -> String {
    let noun = if count == 1 { "hook" } else { "hooks" };
    format!(
        "Ignoring {count} {noun} from {file}: {}",
        remedy(key, state_file)
    )
}

pub fn withheld_project_servers(count: usize, key: &str, state_file: &str) -> String {
    let noun = if count == 1 { "server" } else { "servers" };
    format!(
        "Ignoring {count} MCP {noun} from .mcp.json: {}",
        remedy(key, state_file)
    )
}

/// Why a notice's setting is ignored, and how to trust the Workspace: `key`'s `projects` entry in
/// `state_file`.
fn remedy(key: &str, state_file: &str) -> String {
    format!(
        "this workspace has not been trusted. Run Ryuzi interactively here once and accept the \
         trust dialog, or set projects[{}].hasTrustDialogAccepted: true in {state_file}.",
        Value::from(key)
    )
}

/// The lines written before the request about the hooks and MCP servers print mode withholds from
/// the `plugins` that only an untrusted Workspace's own settings file enables (ADR 0052), one for
/// each kind a plugin has, in the form of ADR 0005's notices.
pub fn withheld_plugin_notices(plugins: &[Plugin], key: &str, state_file: &str) -> Vec<String> {
    let remedy = remedy(key, state_file);
    let mut notices = Vec::new();
    for plugin in plugins.iter().filter(|plugin| plugin.withheld()) {
        let file = match plugin.enabled.by {
            Some(Scope::Local) => LOCAL_FILE,
            _ => PROJECT_FILE,
        };
        let kinds = [
            (plugin.hooks, "hook", "hooks"),
            (plugin.servers, "MCP server", "MCP servers"),
        ];
        for (count, one, many) in kinds {
            if count > 0 {
                let noun = if count == 1 { one } else { many };
                notices.push(format!(
                    "Ignoring {count} {noun} from plugin {}, which {file} enables: {remedy}",
                    plugin.key()
                ));
            }
        }
    }
    notices
}

/// Input and output format errors that precede opening the Session for writing.
fn input_error(options: &PrintOptions, prompts: &[String]) -> Option<&'static str> {
    match (options.records, prompts) {
        (false, [text]) if text.is_empty() => Some(NO_INPUT),
        (false, [text]) if is_blank(text) => Some(WHITESPACE_ONLY),
        _ if options.output == OutputFormat::StreamJson && !options.verbose => {
            Some(STREAM_JSON_NEEDS_VERBOSE)
        }
        _ => None,
    }
}

fn read_prompts(options: &PrintOptions) -> Result<Vec<String>, records::Unread> {
    match (options.records, options.verbose) {
        (false, _) => Ok(vec![read_input(options.prompt.as_deref())]),
        (true, true) if io::stdin().is_terminal() => Ok(options
            .prompt
            .iter()
            .filter(|p| !p.is_empty())
            .cloned()
            .collect()),
        (true, true) => records::read_prompts(&read_stdin()),
        // The verbose check precedes consumption of the user-record stream (TNt).
        (true, false) => Ok(Vec::new()),
    }
}

/// The input a prompt is read from: the prompt argument and piped stdin, joined.
pub(super) fn read_input(argument: Option<&str>) -> String {
    join_input(argument.unwrap_or(""), &read_stdin())
}

/// All of piped stdin, or nothing when stdin is a terminal or cannot be read.
fn read_stdin() -> String {
    let stdin = io::stdin();
    let mut bytes = Vec::new();
    if stdin.is_terminal() || stdin.lock().read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The prompt argument and stdin joined by LF, leaving out an empty part.
fn join_input(argument: &str, stdin: &str) -> String {
    [argument, stdin]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The compact JSON result of a Turn in Session `session` whose requests went to the Provider
/// `provider`, its keys in the characterized order.
fn result(
    turn: &Printed,
    provider: &str,
    cost: Option<Usd>,
    started: Instant,
    session: &str,
) -> String {
    let reply = &turn.reply;
    let result = Turn {
        stats: turn.stats.clone(),
        session,
        usage: &reply.usage,
        model_usage: model_usage(&reply.model, provider, &turn.spent(), cost),
        total: cost.unwrap_or_default(),
        index: 0,
        started,
        denials: &turn.denials,
        origin: None,
    };
    object(&result.result(Ok(reply), turn.end))
}

/// The result of a Turn a background command's notification started after `earlier` Turns of
/// the run, their count and usage: its index among them, the run's whole usage by model priced
/// as `spending` prices it, and its origin by what the notification `told`
/// (fixtures/authorization/bash-process-control-print.json, the long sleeps).
fn notification_result(
    turn: &Printed,
    provider: &str,
    spending: &Spending,
    started: Instant,
    session: &str,
    (index, earlier, told): (usize, &Usage, Told),
) -> String {
    let reply = &turn.reply;
    let total = earlier.clone() + turn.spent();
    let cost = spending.cost(provider, &reply.model, &total);
    let result = Turn {
        stats: turn.stats.clone(),
        session,
        usage: &reply.usage,
        model_usage: model_usage(&reply.model, provider, &total, cost),
        total: cost.unwrap_or_default(),
        index,
        started,
        denials: &turn.denials,
        origin: Some(notification_origin(told)),
    };
    object(&result.result(Ok(reply), turn.end))
}

/// The origin of a Turn a background command's notification started: its kind, its producer and
/// a random run ID ([`run_id`]), which a monitor's event and the notice of its stop do not have
/// (fixtures/background/bg-monitor-print.json, resultRecords).
fn notification_origin(told: Told) -> String {
    let run = (told == Told::Ended).then(|| ("runId", string(&run_id())));
    let members = [
        Some(("kind", string("task-notification"))),
        Some(("producer", string("session-task"))),
        run,
    ];
    object(&members.into_iter().flatten().collect::<Vec<_>>())
}

/// A random task run ID, base-36 milliseconds and 8 hex digits as the comparator writes it.
fn run_id() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let mut base36 = String::new();
    let mut rest = millis;
    loop {
        let digit = (rest % 36) as u32;
        base36.insert(0, char::from_digit(digit, 36).unwrap_or('0'));
        rest /= 36;
        if rest == 0 {
            break;
        }
    }
    let random = RandomState::new().hash_one(Instant::now()) as u32;
    format!("{base36}-{random:08x}")
}

/// A result reports this Turn's usage and the run's totals by Model so far.
struct Turn<'a> {
    stats: agent::Stats,
    session: &'a str,
    usage: &'a Usage,
    model_usage: String,
    total: Usd,
    index: usize,
    started: Instant,
    denials: &'a [ToolUse],
    /// What started a Turn other than a prompt: a background command's notification.
    origin: Option<String>,
}

/// The diagnostic the comparator's result carries after a tool call was interrupted
/// (fixtures/print/interrupt-during-tool-call.json).
const INTERRUPTED_DIAGNOSTIC: &str =
    "[ede_diagnostic] result_type=user last_content_type=n/a stop_reason=tool_use";

impl Turn<'_> {
    /// The result's members, in the characterized order: of `reply`, or with the message of a
    /// Turn whose connection dropped after the response started
    /// (fixtures/print/connection-reset-after-response-start.json), which has no first-content
    /// timings. Interrupted tools and a turn limit both end with errors and no result text.
    fn result(self, reply: Result<&Reply, &str>, end: End) -> Vec<(&'static str, String)> {
        let finished = Instant::now();
        let zero = || "0".to_owned();
        let null = || "null".to_owned();
        let api_ms = reply.map_or(ms(self.started, finished), |reply| {
            ms(reply.timeline.sent, reply.timeline.finished)
        });
        let stop_reason = match reply {
            Ok(reply) => reply.stop_reason.as_deref().map_or(null(), string),
            Err(_) => string("stop_sequence"),
        };
        // A limit counts the round it prevented. An interrupted call counts both its
        // result and the interruption (fixtures/print/max-turns.json, interrupt-during-tool-call.json).
        let (terminal, turns, error) = match end {
            End::Budget(limit) => (
                "budget_exhausted",
                reply.map_or(1, |r| r.requests),
                Some((
                    "error_max_budget_usd",
                    format!("Reached maximum budget (${limit})"),
                )),
            ),
            End::MaxTurns(limit) => (
                "max_turns",
                limit as u64 + 1,
                Some((
                    "error_max_turns",
                    format!("Reached maximum number of turns ({limit})"),
                )),
            ),
            End::Interrupted => (
                "aborted_tools",
                reply.map_or(1, |r| r.requests + 2),
                Some(("error_during_execution", INTERRUPTED_DIAGNOSTIC.to_owned())),
            ),
            End::Completed(skill_bodies) => match reply {
                Ok(r) => ("completed", r.requests + skill_bodies, None),
                Err(_) => ("api_error", 1, None),
            },
        };
        let mut members = vec![
            ("duration_api_ms", api_ms),
            ("stop_reason", stop_reason),
            ("session_id", string(self.session)),
            ("total_cost_usd", self.total.to_string()),
            (
                "usage",
                if matches!(end, End::Budget(_)) {
                    failure_usage()
                } else {
                    usage_object(self.usage)
                },
            ),
            ("modelUsage", self.model_usage),
            ("permission_denials", denials(self.denials)),
            ("terminal_reason", string(terminal)),
            ("fast_mode_state", string("off")),
            ("fast_mode_disabled_reason", string("sdk_opt_in_required")),
        ];
        members.extend(self.origin.clone().map(|origin| ("origin", origin)));
        members.extend([
            ("subagent_stats", subagent_stats(&self.stats)),
            ("safety_stops", zero()),
            ("is_error", (reply.is_err() || error.is_some()).to_string()),
            ("num_turns", turns.to_string()),
        ]);
        if let Some((subtype, message)) = error {
            members.extend([
                ("subtype", string(subtype)),
                ("errors", format!("[{}]", string(&message))),
                ("type", string("result")),
                ("duration_ms", ms(self.started, finished)),
                ("uuid", string(&uuid_v4())),
                ("queued_turn_count", zero()),
                ("result_index", self.index.to_string()),
            ]);
            return members;
        }
        members.extend([("subtype", string("success")), ("api_error_status", null())]);
        let reply = match reply {
            Ok(reply) => reply,
            Err(message) => {
                members.extend([
                    ("api_error", string("connection_failed")),
                    ("result", string(message)),
                    ("type", string("result")),
                    ("duration_ms", ms(self.started, finished)),
                    ("uuid", string(&uuid_v4())),
                    ("queued_turn_count", zero()),
                    ("result_index", self.index.to_string()),
                ]);
                return members;
            }
        };
        // A reply without text has no first-content timings
        // (fixtures/print/no-content-block-follow-up.json, repeated-json).
        let timeline = &reply.timeline;
        let first_text = |name| timeline.first_text.map(|at| (name, ms(self.started, at)));
        members.push(("result", string(&reply.text)));
        members.extend(first_text("ttft_ms"));
        members.extend([
            ("type", string("result")),
            ("duration_ms", ms(self.started, finished)),
            ("uuid", string(&uuid_v4())),
            ("ttft_stream_ms", ms(self.started, timeline.first_event)),
            ("time_to_request_ms", ms(self.started, timeline.sent)),
        ]);
        members.extend(first_text("first_content_frame_ms"));
        members.extend([
            ("queued_turn_count", zero()),
            ("result_index", self.index.to_string()),
        ]);
        members
    }
}
/// The result's permission denials: each denied call's tool, ID and input as streamed.
fn denials(calls: &[ToolUse]) -> String {
    let denials: Vec<String> = calls
        .iter()
        .map(|call| {
            object(&[
                ("tool_name", string(&call.name)),
                ("tool_use_id", string(&call.id)),
                ("tool_input", Value::Object(call.input.clone()).to_string()),
            ])
        })
        .collect();
    format!("[{}]", denials.join(","))
}

fn zeros(names: &[&'static str]) -> Vec<(&'static str, String)> {
    names.iter().map(|name| (*name, "0".to_owned())).collect()
}

/// A result's usage object: the Turn's counts and what the Provider said about serving it, with
/// the comparator's values where it said nothing: tier and speed 'standard' and no region
/// (fixtures/print/stream-json-usage-and-request-id.json).
fn usage_object(usage: &Usage) -> String {
    let count = |tokens: u64| tokens.to_string();
    let named = |name: &Option<String>, otherwise| string(name.as_deref().unwrap_or(otherwise));
    object(&[
        ("input_tokens", count(usage.input_tokens)),
        (
            "cache_creation_input_tokens",
            count(usage.cache_creation_input_tokens),
        ),
        (
            "cache_read_input_tokens",
            count(usage.cache_read_input_tokens),
        ),
        ("output_tokens", count(usage.output_tokens)),
        (
            "output_tokens_details",
            object(&[("thinking_tokens", count(usage.thinking_tokens))]),
        ),
        (
            "server_tool_use",
            object(&[
                ("web_search_requests", count(usage.web_search_requests)),
                ("web_fetch_requests", count(usage.web_fetch_requests)),
            ]),
        ),
        ("service_tier", named(&usage.service_tier, "standard")),
        (
            "cache_creation",
            object(&[
                (
                    "ephemeral_1h_input_tokens",
                    count(usage.cache_creation_1h_tokens),
                ),
                (
                    "ephemeral_5m_input_tokens",
                    count(usage.cache_creation_5m_tokens),
                ),
            ]),
        ),
        ("inference_geo", named(&usage.inference_geo, "")),
        ("iterations", "[]".to_owned()),
        ("speed", named(&usage.speed, "standard")),
        ("fallback_credit", "null".to_owned()),
    ])
}

/// ADR 0020 keeps unknown costs and limits at zero. Keys use the ID sent to the
/// responding Provider. The cache writes by duration are the counted ones, each request's
/// capped by its own cache-creation count as the comparator counts them (chunk-48dbct1s.js, IKn).
fn model_usage(model: &str, provider: &str, usage: &Usage, cost: Option<Usd>) -> String {
    object(&[(model, model_counts(model, provider, usage, cost))])
}

fn model_counts(model: &str, provider: &str, usage: &Usage, cost: Option<Usd>) -> String {
    let limit = |n: Option<u64>| n.unwrap_or_default().to_string();
    object(&[
        ("inputTokens", usage.input_tokens.to_string()),
        ("outputTokens", usage.output_tokens.to_string()),
        (
            "cacheReadInputTokens",
            usage.cache_read_input_tokens.to_string(),
        ),
        (
            "cacheCreationInputTokens",
            usage.cache_creation_input_tokens.to_string(),
        ),
        ("webSearchRequests", usage.web_search_requests.to_string()),
        ("costUSD", cost.unwrap_or_default().to_string()),
        ("contextWindow", limit(usage.limits.context_window)),
        ("maxOutputTokens", limit(usage.limits.max_output_tokens)),
        ("thinkingTokens", usage.thinking_tokens.to_string()),
        (
            "cacheCreationEphemeral5mInputTokens",
            usage.counted_5m_tokens.to_string(),
        ),
        (
            "cacheCreationEphemeral1hInputTokens",
            usage.counted_1h_tokens.to_string(),
        ),
        ("canonicalModel", string(model)),
        ("provider", string(provider)),
        (
            "costBasis",
            string(if cost.is_some() { "list" } else { "unknown" }),
        ),
    ])
}

/// A result's subagent statistics: the Agent calls by their run_in_background member, the
/// sub-agents launched in the background, how the sub-agents ended and their types
/// (fixtures/background/subagent-run-print.json, stdoutJson of run-1 and run-2).
fn subagent_stats(stats: &agent::Stats) -> String {
    let zero = || "0".to_owned();
    let spawned = stats.background + stats.foreground + stats.unset;
    let by_type: Vec<(&str, String)> = (stats.by_type.iter())
        .map(|(name, launches)| (name.as_str(), launches.to_string()))
        .collect();
    object(&[
        ("spawned", spawned.to_string()),
        (
            "requested",
            object(&[
                ("background", stats.background.to_string()),
                ("foreground", stats.foreground.to_string()),
                ("unset", stats.unset.to_string()),
            ]),
        ),
        ("started_in_background", stats.launched.to_string()),
        ("max_depth", usize::from(spawned != 0).to_string()),
        ("spawned_by_subagents", zero()),
        ("completed", stats.completed.to_string()),
        ("failed", stats.failed.to_string()),
        ("killed", object(&zeros(&["parent", "user", "system"]))),
        (
            "refused",
            object(&zeros(&["depth_limit", "concurrency_limit", "budget"])),
        ),
        ("by_type", object(&by_type)),
    ])
}

/// A JSON object from members whose values are JSON already, in the given order.
fn object(members: &[(&str, String)]) -> String {
    let members: Vec<String> = members
        .iter()
        .map(|(name, value)| format!("{}:{value}", string(name)))
        .collect();
    format!("{{{}}}", members.join(","))
}

/// A JSON string.
fn string(text: &str) -> String {
    Value::from(text).to_string()
}

/// `json` as the comparator writes a JSON line on stdout: as it is, except that U+007F to U+009F,
/// U+2028, U+2029 and the format characters (Cf), which can only stand in its strings, are
/// written as lowercase `\uXXXX` escapes of their UTF-16 code units; then LF.
fn json_line(json: &str) -> String {
    let mut line = String::with_capacity(json.len() + 1);
    for c in json.chars() {
        if !is_escaped(c) {
            line.push(c);
            continue;
        }
        for unit in c.encode_utf16(&mut [0; 2]) {
            let _ = write!(line, "\\u{unit:04x}");
        }
    }
    line.push('\n');
    line
}

/// Whether the comparator's writer escapes `c`: U+007F to U+009F, U+2028 and U+2029, and the
/// format characters of its runtime's Unicode tables. The other control characters have JSON's
/// own escapes.
fn is_escaped(c: char) -> bool {
    c >= ' ' && turn::is_control_or_format(c)
}

/// Whole milliseconds from `from` to `to`.
fn ms(from: Instant, to: Instant) -> String {
    to.saturating_duration_since(from).as_millis().to_string()
}

/// A random (version 4) UUID, from the standard library's randomly keyed hasher.
fn uuid_v4() -> String {
    let half = || u128::from(RandomState::new().hash_one(Instant::now()));
    let bits =
        (half() << 64 | half()) & !(0xF000 << 64 | 0xC000 << 48) | (0x4000 << 64 | 0x8000 << 48);
    let hex = format!("{bits:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::turn::{Answer, Connection};

    /// The ceiling's warning names each monitor on one line, cut to 60 UTF-16 units, and by its
    /// kind alone without a description (chunk-jweyq8hm.js `Nv`, chunk-wpg1dt0m.js `Uj`).
    #[test]
    fn the_ceiling_warning_lists_a_monitor_on_one_short_line() {
        assert_eq!(listed("watch"), r#"monitor "watch""#);
        let long = "a".repeat(70);
        assert_eq!(listed(&long), format!("monitor \"{}\"", "a".repeat(60)));
        assert_eq!(
            listed("two\n  lines\t here "),
            r#"monitor "two lines here""#
        );
        assert_eq!(listed("\u{1b}[31mred\u{1b}[0m\u{7}"), r#"monitor "red""#);
        let pair = format!("{}\u{1f600}", "a".repeat(59));
        assert_eq!(listed(&pair), format!("monitor \"{}\"", "a".repeat(59)));
        assert_eq!(listed(" \n "), "monitor");
    }

    /// A wait of `delay_ms` before retry `attempt` of 10, after `error`.
    fn retrying(attempt: u32, delay_ms: u64, error: TurnError) -> Retrying {
        Retrying {
            attempt,
            max_retries: 10,
            delay: Duration::from_millis(delay_ms),
            error,
        }
    }

    fn answered(status: u16) -> TurnError {
        TurnError::Answered(Box::new(Answer {
            status,
            ..Answer::default()
        }))
    }

    /// A refusal notice is not arrived content: an overload of the next target still falls back.
    #[test]
    fn an_account_refusal_does_not_count_as_arrived_content() {
        use crate::adapters::output::{credentials::Memory, recording::Recording};
        use crate::application::chat::Credential;
        let refused = TurnError::Answered(Box::new(Answer {
            status: 403,
            account_refused: true,
            message: "Sign-in has been revoked.".into(),
            ..Answer::default()
        }));
        let overloaded = TurnError::Overloaded(Box::new(Answer {
            status: 529,
            ..Answer::default()
        }));
        let (first, gate) = Recording::new("openai", "OpenAI", &["one"], Some("one"))
            .scripted(vec![], Some(refused));
        drop(gate);
        let (second, gate) = Recording::new("anthropic", "Anthropic", &["two"], Some("two"))
            .scripted(vec![], Some(overloaded));
        drop(gate);
        let second = second.shared();
        let mut chat = Chat::new(
            vec![first.shared(), second.clone()],
            Box::new(Memory::default()),
        );
        let settings = serde_json::json!({"combos":{"team":{"strategy":"priority","targets":[
            {"provider":"openai","account":"a","model":"one"},
            {"provider":"anthropic","account":"b","model":"two"}
        ]}}});
        let combo = crate::application::combo::parse_combos(&settings)
            .unwrap()
            .remove("team")
            .unwrap();
        chat.select_combo(
            combo,
            vec![Credential::api_key("a"), Credential::api_key("b")],
        )
        .unwrap();
        let mut outgoing = chat.submit("prompt").unwrap();
        let messages = outgoing.messages().to_vec();
        let reply = dispatch(
            &mut outgoing,
            &messages,
            Some("fallback"),
            &mut |_| {},
            &Interrupt::default(),
        );
        assert!(reply.is_ok(), "{reply:?}");
        assert_eq!(second.keys(), ["b", "b"]);
    }

    /// The notices for waits announced at `at_ms` since the Turn started, with their delay and
    /// error, in order.
    fn notices(waits: &[(u64, u64, TurnError)]) -> Vec<Option<String>> {
        let started = Instant::now();
        let mut notices = Notices::new(started);
        waits
            .iter()
            .enumerate()
            .map(|(index, (at_ms, delay_ms, error))| {
                let wait = retrying(index as u32 + 1, *delay_ms, error.clone());
                notices.notice(&wait, started + Duration::from_millis(*at_ms))
            })
            .collect()
    }

    /// fixtures/print/retry-notice-terminal-stderr.json, 500x4 (run cmd-retry-500x4-1's waits,
    /// 592, 1220, 2084 and 4876 ms, each announced as the failed request ends): only the fourth wait
    /// brings the time since the Turn started past 5 s, and its notice rounds the delay up; 529x2
    /// (run cmd-retry-529x2-1, 627 and 1064 ms) writes none.
    #[test]
    fn only_a_wait_that_ends_5_s_or_more_into_the_turn_is_noticed() {
        let error = || answered(500);
        assert_eq!(
            notices(&[
                (40, 592, error()),
                (660, 1_220, error()),
                (1_910, 2_084, error()),
                (4_020, 4_876, error()),
            ]),
            [
                None,
                None,
                None,
                Some("API error · retrying in 5s · attempt 4 of 10".to_owned())
            ]
        );
        let overloaded = || answered(529);
        assert_eq!(
            notices(&[(40, 627, overloaded()), (700, 1_064, overloaded())]),
            [None, None]
        );
        // The threshold itself is reached; the seconds are rounded up.
        assert_eq!(
            notices(&[(1_000, 4_000, error()), (1_000, 3_999, error())]),
            [
                Some("API error · retrying in 4s · attempt 1 of 10".to_owned()),
                None
            ]
        );
        assert_eq!(
            notices(&[(0, 5_001, error())]),
            [Some(
                "API error · retrying in 6s · attempt 1 of 10".to_owned()
            )]
        );
    }

    /// The notice's label names a 429, a 529, and a 401 or 403; anything else, a connection that
    /// failed included, is an API error (fixtures/print/retry-notice-terminal-stderr.json,
    /// noticeRule).
    #[test]
    fn the_notice_names_what_failed() {
        let label = |error: TurnError| {
            let notice = notices(&[(0, 8_000, error)]).remove(0).unwrap();
            notice.split(" · ").next().unwrap().to_owned()
        };
        assert_eq!(label(answered(429)), "Rate limited");
        assert_eq!(label(answered(529)), "API overloaded");
        assert_eq!(label(answered(401)), "Authentication failed");
        assert_eq!(label(answered(403)), "Authentication failed");
        assert_eq!(label(answered(500)), "API error");
        assert_eq!(label(answered(408)), "API error");
        assert_eq!(
            label(TurnError::Unreachable(Connection::Refused)),
            "API error"
        );
        assert_eq!(
            label(TurnError::Unreachable(Connection::Dropped)),
            "API error"
        );
        assert_eq!(label(TurnError::Cut), "API error");
    }

    #[test]
    fn retry_budgets_announce_the_same_attempt_independently() {
        let started = Instant::now();
        for budgets in [[4, 5], [5, 4]] {
            let mut notices = Notices::new(started);
            for attempt in 1..=2 {
                for max_retries in budgets {
                    let mut wait = retrying(attempt, 5_000, answered(500));
                    wait.max_retries = max_retries;
                    assert_eq!(
                        notices.notice(&wait, started),
                        Some(format!(
                            "API error · retrying in 5s · attempt {attempt} of {max_retries}"
                        ))
                    );
                    assert_eq!(notices.notice(&wait, started), None);
                }
            }
        }
    }

    /// A wait over a minute is announced again every 30 s with the same attempt; only its first
    /// announcement is noticed.
    #[test]
    fn each_attempt_is_noticed_at_most_once() {
        let started = Instant::now();
        let mut notices = Notices::new(started);
        let at = |ms| started + Duration::from_millis(ms);
        let limited = || answered(429);
        assert_eq!(
            notices.notice(&retrying(1, 90_000, limited()), at(10)),
            Some("Rate limited · retrying in 90s · attempt 1 of 10".to_owned())
        );
        assert_eq!(
            notices.notice(&retrying(1, 60_000, limited()), at(30_010)),
            None
        );
        assert_eq!(
            notices.notice(&retrying(1, 30_000, limited()), at(60_010)),
            None
        );
        assert_eq!(
            notices.notice(&retrying(2, 1_000, limited()), at(91_000)),
            Some("Rate limited · retrying in 1s · attempt 2 of 10".to_owned())
        );
    }

    /// Text output tells a terminal stderr; json output only while stdout is not a terminal;
    /// stream-json never; nothing is told to a stderr that is not a terminal
    /// (fixtures/print/retry-notice-terminal-stderr.json, noticeRule).
    #[test]
    fn only_a_terminal_stderr_is_told_and_json_only_with_stdout_elsewhere() {
        use OutputFormat::{Json, StreamJson, Text};
        for (output, stdout_terminal, told) in [
            (Text, false, true),
            (Text, true, true),
            (Json, false, true),
            (Json, true, false),
            (StreamJson, false, false),
            (StreamJson, true, false),
        ] {
            assert_eq!(
                tells_console(output, true, stdout_terminal),
                told,
                "{output:?}, stdout on a terminal: {stdout_terminal}"
            );
            assert!(!tells_console(output, false, stdout_terminal));
        }
    }

    #[test]
    fn untrusted_notices_name_what_is_ignored_and_the_record_that_trusts() {
        let remedy = "this workspace has not been trusted. Run Ryuzi interactively here once and \
                      accept the trust dialog, or set projects[\"D:/o/repo\"].\
                      hasTrustDialogAccepted: true in D:\\p\\.ryuzi.json.";
        let values = PrintValues {
            env: vec![],
            ignored_allow_rules: 2,
            ignored_additional_directories: 1,
            withheld_env: vec!["ANTHROPIC_BASE_URL".into()],
        };
        assert_eq!(
            untrusted_notices(&values, None, "D:/o/repo", r"D:\p\.ryuzi.json"),
            [
                format!("Ignoring 2 permissions.allow entries from .ryuzi/settings.json: {remedy}"),
                format!(
                    "Ignoring 1 permissions.additionalDirectories entry from \
                     .ryuzi/settings.json: {remedy}"
                ),
                format!(
                    "Ignoring 1 env entry from .ryuzi/settings.json that would change where \
                     requests go or the credentials they carry (ANTHROPIC_BASE_URL): {remedy}"
                ),
            ]
        );
        assert!(untrusted_notices(&PrintValues::default(), None, "D:/w", "f").is_empty());
    }

    #[test]
    fn withheld_plugins_name_their_hooks_servers_and_the_file_that_enables_them() {
        use crate::domain::plugin::{Enabled, Source};
        let remedy = "this workspace has not been trusted. Run Ryuzi interactively here once and \
                      accept the trust dialog, or set projects[\"D:/w\"].hasTrustDialogAccepted: \
                      true in f.";
        let plugin = |name: &str, hooks, servers, by, by_user| Plugin {
            name: name.into(),
            source: Source::Market("m".into()),
            root: Default::default(),
            version: None,
            commands: Vec::new(),
            agents: Vec::new(),
            hooks,
            servers,
            enabled: Enabled {
                by: Some(by),
                by_user,
            },
        };
        let plugins = [
            plugin("a", 1, 2, Scope::Project, false),
            plugin("b", 3, 0, Scope::Local, false),
            plugin("c", 1, 1, Scope::User, true),
            plugin("d", 1, 1, Scope::Project, true),
        ];
        assert_eq!(
            withheld_plugin_notices(&plugins, "D:/w", "f"),
            [
                format!(
                    "Ignoring 1 hook from plugin a@m, which .ryuzi/settings.json enables: {remedy}"
                ),
                format!(
                    "Ignoring 2 MCP servers from plugin a@m, which .ryuzi/settings.json enables: \
                     {remedy}"
                ),
                format!(
                    "Ignoring 3 hooks from plugin b@m, which .ryuzi/settings.local.json enables: \
                     {remedy}"
                ),
            ]
        );
    }

    #[test]
    fn the_argument_and_stdin_join_with_lf_leaving_out_an_empty_part() {
        assert_eq!(join_input("", ""), "");
        assert_eq!(join_input("a", ""), "a");
        assert_eq!(join_input("", "b\n"), "b\n");
        assert_eq!(join_input("a", "b\n"), "a\nb\n");
    }

    #[test]
    fn uuids_are_random_version_4() {
        let (one, two) = (uuid_v4(), uuid_v4());
        assert_ne!(one, two);
        for id in [one, two] {
            let groups: Vec<&str> = id.split('-').collect();
            let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
            assert_eq!(lengths, [8, 4, 4, 4, 12], "{id}");
            assert!(groups[2].starts_with('4'), "{id}");
            assert!(
                matches!(groups[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b'),
                "{id}"
            );
        }
    }

    /// fixtures/print/stream-json-usage-and-request-id.json: the result's usage with the
    /// comparator's values where the Provider said nothing, and with what it said; the model
    /// usage's cache writes by duration as counted, the usage's as reported.
    #[test]
    fn a_results_usage_reports_what_the_provider_said_about_serving_it() {
        assert_eq!(
            usage_object(&Usage::default()),
            r#"{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0,"output_tokens_details":{"thinking_tokens":0},"server_tool_use":{"web_search_requests":0,"web_fetch_requests":0},"service_tier":"standard","cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0},"inference_geo":"","iterations":[],"speed":"standard","fallback_credit":null}"#
        );
        let rich = Usage {
            last_reply: None,
            limits: Default::default(),
            missing_input: false,
            missing_output: false,
            input_tokens: 21,
            output_tokens: 9,
            cache_creation_input_tokens: 3,
            cache_read_input_tokens: 5,
            thinking_tokens: 4,
            web_search_requests: 1,
            web_fetch_requests: 2,
            cache_creation_1h_tokens: 2,
            cache_creation_5m_tokens: 1,
            counted_1h_tokens: 2,
            counted_5m_tokens: 1,
            service_tier: Some("priority".into()),
            inference_geo: Some("us".into()),
            speed: Some("fast".into()),
        };
        assert_eq!(
            usage_object(&rich),
            r#"{"input_tokens":21,"cache_creation_input_tokens":3,"cache_read_input_tokens":5,"output_tokens":9,"output_tokens_details":{"thinking_tokens":4},"server_tool_use":{"web_search_requests":1,"web_fetch_requests":2},"service_tier":"priority","cache_creation":{"ephemeral_1h_input_tokens":2,"ephemeral_5m_input_tokens":1},"inference_geo":"us","iterations":[],"speed":"fast","fallback_credit":null}"#
        );
        assert_eq!(
            model_usage("m", "anthropic", &rich, None),
            r#"{"m":{"inputTokens":21,"outputTokens":9,"cacheReadInputTokens":5,"cacheCreationInputTokens":3,"webSearchRequests":1,"costUSD":0,"contextWindow":0,"maxOutputTokens":0,"thinkingTokens":4,"cacheCreationEphemeral5mInputTokens":1,"cacheCreationEphemeral1hInputTokens":2,"canonicalModel":"m","provider":"anthropic","costBasis":"unknown"}}"#
        );
        // Two requests, the second with more one-hour writes than its cache-creation count: the
        // usage reports the writes as summed, the model usage as each request counted them
        // (evidence 99829239-4ecb-4eff-95c9-c75187536876, j12 and j13).
        let turn = Usage {
            cache_creation_input_tokens: 5,
            cache_creation_1h_tokens: 6,
            cache_creation_5m_tokens: 2,
            counted_1h_tokens: 4,
            counted_5m_tokens: 1,
            ..Usage::default()
        };
        let usage: Value = serde_json::from_str(&usage_object(&turn)).unwrap();
        assert_eq!(
            (
                usage["cache_creation"]["ephemeral_1h_input_tokens"].as_u64(),
                usage["cache_creation"]["ephemeral_5m_input_tokens"].as_u64(),
            ),
            (Some(6), Some(2))
        );
        let model: Value = serde_json::from_str(&model_usage("m", "openai", &turn, None)).unwrap();
        assert_eq!(
            (
                model["m"]["cacheCreationInputTokens"].as_u64(),
                model["m"]["cacheCreationEphemeral5mInputTokens"].as_u64(),
                model["m"]["cacheCreationEphemeral1hInputTokens"].as_u64(),
            ),
            (Some(5), Some(1), Some(4))
        );
        // The Provider is named by its registry ID (ADR 0020).
        assert_eq!(model["m"]["provider"], "openai");
    }

    #[test]
    fn model_usage_keeps_context_and_output_limits_distinct() {
        let usage = Usage {
            limits: crate::domain::turn::ModelLimits {
                context_window: Some(272000),
                max_output_tokens: Some(8192),
            },
            ..Usage::default()
        };
        let model: Value = serde_json::from_str(&model_usage("m", "openai", &usage, None)).unwrap();
        assert_eq!(model["m"]["contextWindow"], 272000);
        assert_eq!(model["m"]["maxOutputTokens"], 8192);
    }

    #[test]
    fn objects_keep_their_member_order_and_escape_names_and_strings() {
        let json = object(&[("b", "1".to_owned()), ("a\"", string("x\ny"))]);
        assert_eq!(json, r#"{"b":1,"a\"":"x\ny"}"#);
    }

    /// The comparator's JSON writer also escapes U+007F to U+009F, U+2028, U+2029 and every
    /// format character (Cf), as lowercase `\uXXXX`, an astral one as its surrogate pair
    /// (evidence f9391fa4-092d-4289-bc24-c02191e9f370, x-all-sj and x-all-json: every code point
    /// of the BMP and of planes 1 and 14; static: chunk-9w54w8k8.js and chunk-vd2fm24t.js).
    #[test]
    fn json_lines_escape_what_the_comparators_writer_escapes() {
        // Both ends of each escaped range.
        let escaped = "\u{7F}\u{85}\u{9F}\u{AD}\u{600}\u{605}\u{61C}\u{6DD}\u{70F}\u{890}\u{891}\
                       \u{8E2}\u{180E}\u{200B}\u{200F}\u{2028}\u{2029}\u{202A}\u{202E}\u{2060}\
                       \u{2064}\u{2066}\u{206F}\u{FEFF}\u{FFF9}\u{FFFB}\u{110BD}\u{110CD}\u{13430}\
                       \u{1343F}\u{1BCA0}\u{1BCA3}\u{1D173}\u{1D17A}\u{E0001}\u{E0020}\u{E007F}";
        for c in escaped.chars() {
            let units: String = c
                .encode_utf16(&mut [0; 2])
                .iter()
                .map(|unit| format!("\\u{unit:04x}"))
                .collect();
            let line = json_line(&string(&c.to_string()));
            assert_eq!(line, format!("\"{units}\"\n"), "U+{:04X}", u32::from(c));
        }
        assert_eq!(
            json_line(&string("\u{2029}\u{E0001}\u{1D173}")),
            "\"\\u2029\\udb40\\udc01\\ud834\\udd73\"\n"
        );
        // Their neighbours stay as they are.
        let raw = "~\u{A0}\u{AC}\u{AE}\u{5FF}\u{606}\u{61B}\u{61D}\u{6DC}\u{6DE}\u{70E}\u{710}\
                   \u{88F}\u{892}\u{8E1}\u{8E3}\u{180D}\u{180F}\u{200A}\u{2010}\u{2027}\u{202F}\
                   \u{205F}\u{2065}\u{2070}\u{FEFE}\u{FF00}\u{FFF8}\u{FFFC}\u{110BC}\u{110BE}\
                   \u{110CC}\u{110CE}\u{1342F}\u{13440}\u{1BC9F}\u{1BCA4}\u{1D172}\u{1D17B}\
                   \u{E0000}\u{E0002}\u{E001F}\u{E0080}\u{F0000} é✓\u{1F600}<>";
        assert_eq!(json_line(&string(raw)), format!("\"{raw}\"\n"));
        // JSON's own escapes, and JSON outside strings, are unchanged.
        assert_eq!(
            json_line(&string("\"\\\u{1}\t\u{B}")),
            "\"\\\"\\\\\\u0001\\t\\u000b\"\n"
        );
        assert_eq!(
            json_line(r#"{"a":[1,true,null]}"#),
            "{\"a\":[1,true,null]}\n"
        );
    }
}
