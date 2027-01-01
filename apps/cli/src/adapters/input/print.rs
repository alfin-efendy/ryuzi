//! Print mode: one prompt, from the prompt argument and piped stdin, answered on stdout as the
//! reply's text, as one JSON result object or as stream-json records; or, with stream-json input,
//! a Turn for the first user record on stdin and one for the records queued behind it. Every run
//! answers in a Session recorded in Ryuzi's journal: a new one, or the one `-c` or `--resume`
//! reopens (ADR 0010, part 4; fixtures/sessions/print-create.json). Each Turn runs in the
//! engine's Turn driver, submitted through the Session's handle; print mode reads its events on
//! its own thread and turns them into its output formats (ADR 0063).

mod records;

use std::collections::HashMap;
use std::env;
use std::fmt::Write;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::agent_records;
use super::cli::{self, OutputFormat, PrintOptions, Reopen};
use super::debug::{self, Level};
use super::failure;
use super::selection;
use super::session::{self, Opened};
use crate::adapters::output::assembly::Disk;
use crate::adapters::output::commands as output_commands;
use crate::adapters::output::git::worktree::resuming as worktrees;
use crate::adapters::output::hooks::Commands;
use crate::adapters::output::settings::{LOCAL_FILE, PROJECT_FILE};
use crate::adapters::output::{daemon, files, journal, process, profile, temporary};
use crate::application::assembly::{self, Journal, Notice};
use crate::application::chat::{Chat, Outgoing, Refused};
use crate::application::driver::{
    self, Ending, Handle, PromptFailure, SessionHooks, SharedRecorder, TurnLog,
};
use crate::application::hooks::{Blocked, Hook, PromptHooks};
use crate::application::pricing::{self, Usd};
use crate::application::retry::{Interrupt, Retrying};
use crate::application::session::Recorder;
use crate::application::tools::structured_output::{self, Outcome};
use crate::application::tools::Notification;
use crate::application::tools::{
    self, agent, coordinator, messaging, monitor, Actions, Answer, Background, Effects, Told,
};
use crate::domain::action::{Content, ToolUse};
use crate::domain::agent_message;
use crate::domain::batch;
use crate::domain::command::Catalog;
use crate::domain::context::{Attachment, Context, Mentioned};
use crate::domain::journal::Reopened;
use crate::domain::looping;
use crate::domain::model::ModelRef;
use crate::domain::permission::SourceSettings;
use crate::domain::plugin::{Inventory, Plugin, Scope};
use crate::domain::retry::js_integer;
use crate::domain::session::{Denied, Entrypoint, Message};
use crate::domain::statusline;
pub(super) use crate::domain::turn::is_blank;
use crate::domain::turn::{self, Event, Reply, TurnError, Unfinished, Usage};
use crate::domain::workspace::PrintValues;
use crate::domain::worktree::{self, resuming};
pub(super) use records::cut;
use records::{Prompt, Records, StateEvents};

pub(super) const NO_INPUT: &str =
    "Error: Input must be provided either through stdin or as a prompt argument when using --print";
/// No input with `-c` or a `--resume` value, which asks for a deferred tool to resume
/// (fixtures/cli/combined-short-and-verbose-forms.json).
const NO_DEFERRED_MARKER: &str = "Error: No deferred tool marker found in the resumed session. Either the session was not deferred, the marker is stale (tool already ran), it exceeds the tail-scan window, or the conversation was copied in from elsewhere. Provide a prompt to continue the conversation.";
const WHITESPACE_ONLY: &str = "Error: Input contained only whitespace. Provide a prompt with text through stdin or as a prompt argument when using --print";
/// Piped text input past `STDIN_LIMIT` (fixtures/print/large-stdin.json).
pub(super) const STDIN_TOO_LARGE: &str =
    "Error: piped stdin input exceeds 10MB. Pass large content as a file path in your prompt instead.";
/// The most UTF-16 units of decoded text piped stdin may hold (the reference's 10485760).
const STDIN_LIMIT: usize = 10_485_760;
const STREAM_JSON_NEEDS_VERBOSE: &str =
    "Error: When using --print, --output-format=stream-json requires --verbose";
/// What text output says of a Turn the user interrupted.
const EXECUTION_ERROR: &str = "Execution error";
/// The user record an interrupted Turn adds (fixtures/print/interrupt-before-first-event.json).
const INTERRUPTED: &str = "[Request interrupted by user]";
/// ADR 0020's line for print mode without a configured Model.
const NO_MODEL: &str = "Error: No model is configured. Pass --model, set \"model\" in settings, or set ANTHROPIC_MODEL.";

/// What the Turn driver reaches of print mode's adapters: the automatic compaction settings of
/// the Workspace, the cap on consecutive Stop hook blocks, and the debug log, which numbers each
/// Turn as it starts, writes its end, and names the destination of each request of the
/// conversation before it goes.
pub(crate) const TURNS: driver::Environment = driver::Environment {
    auto_compact: crate::adapters::output::settings::auto_compact,
    stop_block_cap: super::stop_block_cap,
    turn_start: debug::turn_start,
    turn_end: debug::turn_end,
    request: |model| {
        debug::log(
            Level::Debug,
            &format!(
                "[API REQUEST] dispatching to {} model={}",
                model.provider, model.id
            ),
        );
    },
};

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
/// would need consent, which a launch option cannot give (ADR 0010).
pub fn fallback(chat: &Chat, selector: Option<&str>) -> Result<Option<ModelRef>, String> {
    let Some(selector) = selector else {
        return Ok(None);
    };
    let model = chat
        .resolve(selector)
        .map_err(|why| selection::unresolved(&why))?;
    match chat.active() {
        Some(active) if active == &model => Ok(None),
        Some(active) if active.provider == model.provider => Ok(Some(model)),
        _ => {
            let name = chat.name(&model.provider).unwrap_or_default().to_owned();
            Err(selection::refused(&Refused::Consent { model, name }))
        }
    }
}

/// How a sub-agent's chosen Model is resolved: a Model family as the comparator does, on the
/// Provider of the run's Model `model` ([`Chat::subagent_resolver`]), any other as `--model` is,
/// against the run's Providers (ADR 0036). Its requests stay with that Provider; a Model of another
/// Provider would need consent, which print mode cannot give (ADR 0010). The shell, where a person
/// can, resolves them with [`Chat::agent_models`] (ADR 0100).
pub fn subagent_models(chat: &Chat, model: &ModelRef) -> agent::Models {
    let resolve = chat.subagent_resolver(model);
    let provider = model.provider.clone();
    let names = chat.providers();
    Arc::new(move |selected| match resolve(selected) {
        Ok(model) if model.provider == provider => Ok(model.id.into()),
        Ok(model) => {
            let name = names.iter().find(|(id, _)| *id == model.provider);
            let name = name.map(|(_, name)| name.clone()).unwrap_or_default();
            Err(selection::refused(&Refused::Consent { model, name }))
        }
        Err(why) => Err(selection::refused(&Refused::Unresolved(why))),
    })
}

/// Keeps each sub-agent's conversation and metadata beside the transcript of `recorder`, as the
/// shell does.
fn keep_agents<E: Effects + Send + 'static>(
    session: &assembly::Session<E>,
    recorder: &SharedRecorder,
) {
    let path = (recorder.lock().unwrap_or_else(PoisonError::into_inner)).transcript_path();
    let places = (session
        .actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner))
    .places();
    let (Some(path), Some(root)) = (path, places.root()) else {
        return;
    };
    let records = agent_records::Records {
        folder: path.with_extension("").join("subagents"),
        cwd: root.to_owned(),
        entrypoint: Entrypoint::Print,
        mask: session.chat.credential_mask().clone(),
        failed: Arc::new(|id, why| {
            debug::try_log(
                Level::Error,
                &format!("sub-agent {id} was not recorded: {why}"),
            );
        }),
    };
    session.turns.keep_agents(records.keep());
}

/// What print mode answers with: the chat whose Session holds the configured Model, that Model's
/// ID as requests name it with the registry ID of the Provider they go to, the housekeeping to do
/// once, before the run's first request, and the run's one interrupt, which print mode passes
/// into each Turn it submits (D57) and which stops its own steps too.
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
    /// The requesting status of the next Turn's first request is written: before the compaction
    /// that went first.
    pub requested: bool,
}

/// The hooks of print mode's Turns once its first prompt has started them: the Session's hooks,
/// the transcript their input names, the prompt ID of the last prompt, which the Turns of its
/// notifications keep, the effort level in force, and how what they report is written.
pub struct ToolContext {
    hooks: SessionHooks,
    transcript: PathBuf,
    prompt_id: String,
    effort: Option<String>,
    written: records::Hooks,
}

/// A Turn print mode submitted through the Session's handle, whose prompt is recorded: its
/// events, and its worker log, whose context the Chat keeps once it has ended.
struct Pending {
    events: Receiver<driver::Event>,
    log: Arc<Mutex<TurnLog>>,
}

impl<P: FnOnce(), E: Effects + Send + 'static> Configured<P, E> {
    /// The Session's Actions, which a Turn holds while it runs.
    fn actions(&self) -> MutexGuard<'_, Actions<E>> {
        (self.session.actions.lock()).unwrap_or_else(PoisonError::into_inner)
    }

    /// Only a user submission starts a new prompt for the hooks: the SessionStart hooks before
    /// the first prompt of a new Session, then the prompt's UserPromptSubmit hooks, through the
    /// Session's calls on this thread; then the automatic compaction the prompt needs, and the
    /// dispatch check. The prompt's Turn is submitted as one whose prompt hooks ran (D54), and
    /// comes back once its prompt is recorded.
    fn user_prompt(
        &mut self,
        session: &mut Held<'_>,
        (prompt, attached): (&str, &[Attachment]),
        options: &PrintOptions,
        started: Instant,
        ready: &mut Ready<'_, E>,
    ) -> Result<Pending, ExitCode> {
        let output = options.output;
        let first = self.prepare.is_some();
        if let Some(prepare) = self.prepare.take() {
            prepare();
        }
        let (root, mode, judgement) = {
            let actions = self.actions();
            (
                actions.places().root().map(Path::to_path_buf),
                actions.mode(),
                actions.judgement(),
            )
        };
        let mut notes = Vec::new();
        if let (Some(cwd), Some(data)) = (root.as_deref(), profile::data_dir()) {
            if self.tool_context.is_none() {
                let transcript = (session.recorder().transcript_path())
                    .unwrap_or_else(|| journal::path(&data, cwd, &session.id));
                let commands =
                    std::mem::replace(&mut self.session.hooks, Box::new(Commands::default()));
                self.tool_context = Some(ToolContext {
                    hooks: SessionHooks::new(commands, data, cwd.to_owned(), &session.id)
                        .following(judgement),
                    transcript,
                    prompt_id: String::new(),
                    effort: options.limits.effort.clone(),
                    written: records::Hooks::new(
                        output,
                        options.include_hook_events,
                        &session.id,
                        self.session.chat.credential_mask().clone(),
                    ),
                });
            }
            let ToolContext {
                hooks,
                transcript,
                prompt_id: last,
                written,
                ..
            } = self
                .tool_context
                .as_mut()
                .expect("the hooks of print mode's Turns");
            let blocked = |reason| blocked(reason, prompt, output, &session.id, started);
            // Even --continue opens a fresh Session when there is none to reopen.
            if first && session.reopened.id.is_none() {
                let started = hooks.session_start_with(
                    transcript.clone(),
                    Hook::SessionStart,
                    &self.interrupt,
                    &mut |progress| written.write(&progress),
                );
                if let Some(reason) = started.blocked {
                    return Err(blocked(reason));
                }
            }
            let prompt_id = uuid_v4();
            let submitted = hooks.prompt_submit(
                transcript.clone(),
                &prompt_id,
                (prompt, mode),
                &self.interrupt,
                &mut |progress| written.write(&progress),
            );
            notes = submitted.outcome.map_err(blocked)?;
            *last = prompt_id;
        }
        if self.interrupt.is_set() {
            return Err(cli::answer(EXECUTION_ERROR));
        }
        let mut initialized = false;
        let settings = crate::adapters::output::settings::auto_compact(root.as_deref());
        let coordinating = self.actions().coordinating();
        let catalog = self.actions().skill_catalog();
        let loops = {
            let actions = self.actions();
            let offered = (actions.skill_catalog()).is_some_and(|c| looping::offered(&c));
            offered.then(|| tools::judged(&actions.judgement()).persistent_loops)
        };
        let pending = command(
            prompt,
            root.as_deref(),
            options.slash_commands,
            coordinating,
            loops,
        );
        let pending = workflow_command(prompt, catalog.as_deref()).unwrap_or(pending);
        if let Some(compaction) = self
            .session
            .chat
            .automatic_compaction(&settings, &pending, attached)
        {
            let path = session.recorder().transcript_path();
            let started = Instant::now();
            let stream = output == OutputFormat::StreamJson;
            if stream {
                ready(&self.actions(), self.key_source);
                initialized = true;
                // The request the compaction goes before is told first
                // (fixtures/print/stream-json-status-and-notification.json, compaction).
                if options.include_partial_messages {
                    records::requesting(&session.id);
                    self.requested = true;
                }
                records::compaction_started(&session.id);
            }
            let mut result = Err("No usable summary returned.".to_owned());
            let beat = || records::compaction_started(&session.id);
            let reply = compaction.run(path.as_deref(), &self.interrupt, stream.then_some(&beat));
            match reply {
                Ok((summary, reply)) => {
                    // The Session's running total counts the compaction, as a Turn's request.
                    let exhausted = self
                        .session
                        .turns
                        .charge(
                            compaction.recipient(),
                            &reply.model,
                            &reply.usage,
                            session.budget,
                        )
                        .map_err(|error| cli::refuse(&failure::reason(&error), 1))?;
                    self.preparation_usage = reply.usage;
                    if let Some(limit) = exhausted {
                        return Err(cli::refuse(
                            &format!("Error: Exceeded USD budget ({limit})"),
                            1,
                        ));
                    }
                    if let Some(summary) = summary {
                        let mut recorder = session.recorder();
                        let (text, metadata) = summary
                            .apply(
                                &mut self.session.chat,
                                Some(&mut recorder),
                                started.elapsed(),
                            )
                            .map_err(record_failure)?;
                        let mut boundary = recorder.compaction_boundary(metadata);
                        boundary.summary = Some(text);
                        result = Ok(boundary);
                    }
                }
                Err(error) => result = Err(failure::reason(&error).into_owned()),
            }
            if stream {
                records::compaction_finished(&session.id, result);
            }
            if self.interrupt.is_set() {
                return Err(cli::answer(EXECUTION_ERROR));
            }
        }
        for message in &notes {
            self.session.chat.note_prompt_context(message.clone());
        }
        let mentioned = Mentioned {
            attached: attached.to_vec(),
            ..Mentioned::default()
        };
        let outgoing = match self
            .session
            .chat
            .submit_message(pending.clone(), &mentioned)
        {
            Ok(outgoing) => outgoing,
            // Without a credential json and stream-json output answer with records, stream-json's
            // system/init naming no key source (fixtures/print/no-key-json-and-stream-json.json).
            Err(Denied::NotLoggedIn(model))
                if model.providers.len() == 1 && output != OutputFormat::Text =>
            {
                if output == OutputFormat::StreamJson && !initialized {
                    ready(&self.actions(), "none");
                }
                let message = selection::denied(&Denied::NotLoggedIn(model));
                return Err(records::not_logged_in(
                    output,
                    &session.id,
                    started,
                    &message,
                ));
            }
            Err(denied) => return Err(refused(&denied, output)),
        };
        self.start_turn(
            session,
            outgoing,
            (&pending, true),
            attached.to_vec(),
            &mut |actions, key_source| {
                if !initialized {
                    ready(actions, key_source);
                }
            },
        )
    }

    /// Submits the notifications `told` through the chat's dispatch check, as the prompt of one
    /// Turn: one notification's prompt, or the prompts of the background sub-agents' ends waiting
    /// together, each a block of one message (fixtures/background/print-concurrency-print.json,
    /// two-held, request 5).
    fn submit_told(&mut self, told: &[Notification]) -> Result<Outgoing, Denied> {
        let prompt = told_prompt(told);
        self.session
            .chat
            .submit_message(prompt, &Mentioned::default())
    }

    /// Submits the Turn of the checked request `outgoing` through the Session's handle, as the
    /// prompt `prompt` after the files its mentions `attached`: a user's prompt, whose prompt
    /// hooks ran (`user`), runs the Stop hooks; a notification's runs neither. The Turn runs with
    /// the Session's Actions and the hooks of the last prompt, the budget, the turn limit and the
    /// fallback Model, names print mode's Model as each request's destination, and stops by the
    /// run's interrupt. A Session that cannot record the prompt fails the run before anything is
    /// sent.
    fn start_turn(
        &mut self,
        session: &mut Held<'_>,
        outgoing: Outgoing,
        (prompt, user): (&Message, bool),
        attached: Vec<Attachment>,
        ready: &mut Ready<'_, E>,
    ) -> Result<Pending, ExitCode> {
        let typed = match prompt {
            Message::ExpandedPrompt { line, .. } => line.as_str(),
            Message::User(text) => text.as_str(),
            _ => "",
        };
        // The Turn takes the Actions once print mode has written what goes before it.
        let shared = self.session.actions.clone();
        let actions = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let log = Arc::new(Mutex::new(TurnLog::anchored(outgoing.context_anchor)));
        let hooks = (self.tool_context.as_ref()).map(|ctx| {
            (ctx.hooks).turn(
                ctx.transcript.clone(),
                ctx.prompt_id.clone(),
                ctx.effort.clone(),
            )
        });
        let mode = actions.mode();
        let submitted = self.session.turns.submit_prompt(driver::Submission {
            recorded_before: None,
            options: driver::Options {
                budget: session.budget,
                max_turns: self.max_turns,
                fallback: self.fallback.clone(),
                destination: Some(self.model.clone()),
                defer_background_ends: session.output != OutputFormat::StreamJson,
                // The comparator's CLAUDE_CODE_EMIT_TOOL_USE_SUMMARIES (ADR 0004).
                tool_use_summaries: debug::truthy(env::var("RYUZI_EMIT_TOOL_USE_SUMMARIES").ok()),
            },
            outgoing,
            prompt: user.then(|| typed.to_owned()),
            // The keyword adds nothing in print mode (ultracode-print.json).
            typed: false,
            prompt_hooks_ran: user,
            interrupt: Some(self.interrupt.clone()),
            recorded: prompt.clone(),
            mode,
            attached,
            hooks,
            log: log.clone(),
        });
        if let Err(PromptFailure::Journal(why) | PromptFailure::Blocked(why)) =
            self.session.turns.recorded()
        {
            return Err(record_failure(why));
        }
        ready(&actions, self.key_source);
        Ok(Pending {
            events: submitted.events,
            log,
        })
    }

    /// Reads the events of the submitted Turn `pending` on this thread until its end, and gives
    /// the Turn as print mode answers it. A refused account, what the hooks report, a Stop hook's
    /// feedback and its cap's warning are written here, for every output format as each writes
    /// them; `event` gets the rest, but the first request's start when its status is already
    /// written. The Turn's usage counts the compaction before its prompt. A Turn stopped before
    /// its first request ends interrupted.
    fn finish(
        &mut self,
        pending: Pending,
        event: &mut dyn FnMut(driver::Event),
    ) -> Result<Printed, TurnError> {
        let preparation = std::mem::take(&mut self.preparation_usage);
        let mut requested = std::mem::take(&mut self.requested);
        let (result, spent, model) = loop {
            let Ok(next) = pending.events.recv() else {
                self.session.chat.fail();
                return Err(TurnError::StreamStopped {
                    idle: None,
                    partial: None,
                });
            };
            match next {
                driver::Event::End {
                    result,
                    spent,
                    model,
                    ..
                } => break (result, spent, model),
                driver::Event::AccountRefused(line, written) => {
                    cli::report(line);
                    let _ = written.send(());
                }
                driver::Event::Hook(progress) => {
                    if let Some(ctx) = &mut self.tool_context {
                        ctx.written.write(&progress);
                    }
                }
                driver::Event::StopBlock(feedback) | driver::Event::Reminded(feedback) => {
                    if let Some(ctx) = &self.tool_context {
                        ctx.written.synthetic(&feedback);
                    }
                }
                // The records that tell a client why are f05-turns-and-streaming/23's.
                driver::Event::GoingOn(why, _) => {
                    if let Some(ctx) = &self.tool_context {
                        ctx.written.synthetic(why.note());
                    }
                }
                driver::Event::StopCapped(warning) => {
                    if let Some(ctx) = &self.tool_context {
                        ctx.written.warning(&warning);
                    }
                }
                driver::Event::StopHookError => {
                    if let Some(ctx) = &self.tool_context {
                        ctx.written.stop_hook_error();
                    }
                }
                driver::Event::PicturesRemoved(notice) => {
                    if let Some(ctx) = &self.tool_context {
                        ctx.written.pictures_removed(&notice);
                    }
                }
                driver::Event::Requesting if std::mem::take(&mut requested) => {}
                // Print mode asks nobody.
                driver::Event::Ask(_, _, reply)
                | driver::Event::Collect(_, reply)
                | driver::Event::Plan(_, reply) => {
                    let _ = reply.send(Answer::Unanswerable);
                }
                driver::Event::TakePrompts(reply) => {
                    let _ = reply.send(Ok(Vec::new()));
                }
                other => event(other),
            }
        };
        let stats = self.actions().agents.stats.clone();
        if let Some(model) = self.session.chat.combo_model() {
            self.model = model;
        } else {
            self.model.id = model.id;
        }
        match result {
            Ok(turn) => {
                let turn = turn.expect("print mode's Turns run with its Actions");
                let context = pending.log.lock().unwrap_or_else(PoisonError::into_inner);
                self.session.chat.finish_with(turn.messages);
                self.session.chat.remember_context(context.context_anchor);
                let mut reply = turn.reply;
                reply.usage = preparation + spent.isolated + reply.usage;
                Ok(Printed {
                    stats,
                    reply,
                    apart: spent.apart,
                    denials: turn.denials,
                    end: End::from(spent.ending),
                    structured: spent.structured,
                })
            }
            Err(error) => {
                self.session.chat.fail();
                Err(error)
            }
        }
    }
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
    /// How the structured output ended the Turn, when it did.
    structured: Option<structured_output::Outcome>,
}

impl Printed {
    /// What the run spent on the Turn: its own usage and its background sub-agents'.
    fn spent(&self) -> Usage {
        self.reply.usage.clone() + self.apart.clone()
    }

    /// Whether the Turn's end fails the run: a limit, a reply that stopped before it was
    /// finished, or StructuredOutput's retries running out.
    fn failed(&self) -> bool {
        matches!(
            self.end,
            End::MaxTurns(_) | End::Budget(_) | End::Unfinished(_)
        ) || matches!(self.structured, Some(Outcome::Exhausted { .. }))
    }
}

#[derive(Clone, Copy)]
enum End {
    /// Separate skill bodies count towards num_turns without consuming a request.
    Completed(u64),
    Interrupted,
    MaxTurns(usize),
    Budget(Usd),
    /// A StructuredOutput call was accepted, or the retries ran out.
    StructuredOutput,
    /// The last reply stopped before it was finished, and the Turn could not go on from it.
    Unfinished(Unfinished),
}

impl From<Ending> for End {
    fn from(ending: Ending) -> End {
        match ending {
            Ending::Completed(skill_bodies) => End::Completed(skill_bodies as u64),
            Ending::Interrupted => End::Interrupted,
            Ending::MaxTurns(limit) => End::MaxTurns(limit),
            Ending::Budget(limit) => End::Budget(limit),
            Ending::StructuredOutput => End::StructuredOutput,
            Ending::Unfinished(why) => End::Unfinished(why),
        }
    }
}

/// What print mode reads of the Session's pricing for its results: what a usage of a Model costs,
/// and the running total.
trait Priced {
    fn cost(&self, provider: &str, model: &str, usage: &Usage) -> Option<Usd>;
    fn total(&self) -> Usd;
}

impl<E: Effects + Send + 'static> Priced for Handle<E> {
    fn cost(&self, provider: &str, model: &str, usage: &Usage) -> Option<Usd> {
        Handle::cost(self, provider, model, usage)
    }

    fn total(&self) -> Usd {
        Handle::total(self)
    }
}

/// The shell's commands that print mode answers without a request.
const SHELL_ONLY: [&str; 2] = ["/add-dir", statusline::LINE];

/// The message `prompt` sends: the bundled `/batch` as the shell sends a command, its tags and
/// then its prompt, which depends on whether the working directory `cwd` is in a git repository
/// (fixtures/background/batch-command-print.json); any other prompt as it was typed. Without
/// slash commands (`commands` false) every prompt is sent as typed. A coordinator
/// (`coordinating`) cannot run `/batch`, so its prompt says so instead
/// (fixtures/background/coordinator-print.json, coord-batch-slash). Where `/loop` is offered,
/// `loops` says whether RYUZI_LOOP_PERSISTENT holds, and it is sent the same way
/// (fixtures/background/loop-print.json), with the tasks of the user's loop.md where it names
/// none (loop-lifetime-print.json).
fn command(
    prompt: &str,
    cwd: Option<&Path>,
    commands: bool,
    coordinating: bool,
    loops: Option<bool>,
) -> Message {
    if let (Some(persistent), Some(args)) = (loops, looping::invoked(prompt)) {
        return Message::ExpandedPrompt {
            line: prompt.to_owned(),
            metadata: output_commands::tags(looping::NAME, args),
            body: looping::expansion(args, persistent, || output_commands::loop_tasks(cwd)),
        };
    }
    match batch::invoked(prompt).filter(|_| commands) {
        Some(args) => Message::ExpandedPrompt {
            line: prompt.to_owned(),
            metadata: output_commands::tags(batch::NAME, args),
            body: match coordinating {
                true => coordinator::BATCH_UNAVAILABLE.to_owned(),
                false => batch::expansion(args, cwd.and_then(files::repository_root).is_some()),
            },
        },
        None => Message::User(prompt.to_owned()),
    }
}

/// The message a submitted command of a named workflow sends: its tags and the request to run the
/// workflow, the name ending at the first space of the prompt and the arguments trimmed
/// (fixtures/background/workflow-commands-print.json, p-flow, p-newline and p-mid). `None` for
/// any other prompt.
fn workflow_command(prompt: &str, catalog: Option<&Catalog>) -> Option<Message> {
    let typed = prompt.strip_prefix('/')?;
    let (name, args) = typed.split_once(char::is_whitespace).unwrap_or((typed, ""));
    let command = catalog?.find(name)?;
    command.file.as_ref()?.workflow.as_ref()?;
    let (metadata, body) = output_commands::expand(command, args)?;
    Some(Message::ExpandedPrompt {
        line: prompt.to_owned(),
        metadata,
        body,
    })
}

/// The command of [`SHELL_ONLY`] that `prompt` starts, with or without arguments.
fn shell_only(prompt: &str) -> Option<&'static str> {
    let name = prompt.split_whitespace().next()?;
    SHELL_ONLY.into_iter().find(|command| *command == name)
}

/// Whether `prompt` is the /list-agents command, with or without arguments, which it ignores.
fn is_list_agents(options: &PrintOptions, prompt: &str) -> bool {
    options.output == OutputFormat::Text
        && prompt
            .trim()
            .strip_prefix("/list-agents")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// A print launch that reopens a Session needs its route before configuring the
/// Provider. Keep the same journal open through dispatch, and bind the recipient
/// after the usual consent checks. Fresh launches still open after configuration.
pub struct Launch {
    pub options: PrintOptions,
    /// A missing resume ID stops input reading, but is reported after server startup.
    missing_resume: Option<String>,
    prompts: Option<Result<Prompts, Unread>>,
    session: Option<Result<Opened, String>>,
    /// Whether the journal `-c` or `--resume` opened went to the Session's assembly.
    given: bool,
}

impl Launch {
    pub fn new(options: PrintOptions, workspace: &std::path::Path) -> Result<Self, ExitCode> {
        if let Some(schema) = &options.limits.json_schema {
            let warnings = crate::domain::json_schema::check_types(schema).map_err(|detail| {
                cli::refuse(
                    &format!("Error: --json-schema is not a valid JSON Schema: {detail}"),
                    1,
                )
            })?;
            for warning in warnings {
                cli::report(warning);
            }
        }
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
            let (prompts, _) = input.as_ref().ok()?;
            if input_error(&options, prompts).is_some()
                || options.output == OutputFormat::Text
                    && shell_only(&prompts.first()?.text).is_some()
            {
                return None;
            }
            Some(session::open(
                &options.reopen,
                Entrypoint::Print,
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
            records::failed_resume(id, &message, Some("resume_target_not_found"));
        }
        Err(message)
    }

    /// The worktree a resumed Session goes back to from `workspace`, if it ended in one. One that
    /// is gone is reported and the run goes on without it; the run ends beside one the Session
    /// does not enter (fixtures/background/worktree-resume-print.json, print-gone, print-plain
    /// and print-link-out).
    pub fn worktree(&mut self, workspace: &Path) -> Result<Option<worktree::Session>, ExitCode> {
        let Some(Ok(session)) = &mut self.session else {
            return Ok(None);
        };
        let Some(stay) = session.reopened.worktree.take() else {
            return Ok(None);
        };
        let out = match worktrees::start(stay, workspace) {
            resuming::Start::In(entered) => return Ok(Some(entered)),
            resuming::Start::Out(out) => out,
        };
        if out.clears() {
            let cleared = session.recorder.worktree(None);
            cleared.map_err(|error| cli::refuse(&error, 1))?;
        }
        let message = out.in_print();
        if !out.ends_print() {
            cli::report(message);
            return Ok(None);
        }
        temporary::create_directory();
        if matches!(self.options.output, OutputFormat::StreamJson) {
            records::failed_resume(&session.id, &message, None);
        }
        Err(cli::refuse(&message, 1))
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
#[expect(
    clippy::cognitive_complexity,
    reason = "Print mode from prompt to exit code in the order that fixes its refusals and records: input, Model, Session, Turn, background commands."
)]
pub fn run<P: FnOnce(), E: Effects + Send + 'static>(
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
    let (prompts, input) = match prompts.unwrap_or_else(|| read_prompts(&options)) {
        Ok(read) => read,
        Err(Unread::Records(records::Unread::Malformed(message))) => {
            temporary::create_directory();
            return cli::refuse(&message, 1);
        }
        Err(Unread::Records(records::Unread::Unsupported)) => return cli::unsupported(),
        // The read stopped at the limit; nothing else happens (fixtures/print/large-stdin.json).
        Err(Unread::Oversized(Oversized)) => return cli::refuse(STDIN_TOO_LARGE, 1),
    };
    if let Some(message) = input_error(&options, &prompts) {
        temporary::create_directory();
        return cli::refuse(message, 1);
    }
    debug::proceed();
    let Some(prompt) = prompts.first().map(|prompt| &prompt.text) else {
        temporary::create_directory();
        return ExitCode::SUCCESS;
    };
    let prices = match pricing(&options.limits, configured.as_ref().ok()) {
        Ok(prices) => prices,
        Err(reason) => return cli::refuse(reason, 1),
    };
    // /add-dir and /statusline are the shell's: text output answers them on stdout and sends nothing
    // (fixtures/settings/add-dir-120x40-and-print.json, print-slash and print-slash-noarg;
    // fixtures/terminal/statusline-setup-120x40.json, print-text), after
    // creating the temporary directory as the comparator does (evidence
    // 2536c73b-9e09-4414-b880-6b397057026d). A reader that has gone ends it quietly, as a root
    // query's does.
    let unavailable =
        shell_only(prompt).map(|command| format!("{command} isn't available in this environment."));
    if let (Some(answer), OutputFormat::Text) = (&unavailable, options.output) {
        temporary::create_directory();
        return cli::answer(&format!("{answer}\n"));
    }
    // /list-agents prints this Session's name and its reachable agents, none in a print run, on
    // stdout and sends nothing (fixtures/background/list-agents-command-print.json).
    if is_list_agents(&options, prompt) {
        let cwd = env::current_dir().unwrap_or_default();
        let peers = messaging::sessions(&daemon::LocalPeers::default());
        let identity = messaging::identity(&cwd);
        let text = messaging::command_text(&identity, &[], &peers, Instant::now());
        return cli::answer(&format!("{text}\n"));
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
            let models = subagent_models(&run.session.chat, &run.model);
            actions.resolve_subagent_models(models);
            if let Some(schema) = &options.limits.json_schema {
                actions.set_structured_output(schema.clone());
            }
            actions.set_plan_profile(profile::data_dir());
            // A print run reaches the machine's other Sessions, with no inbox of its own.
            actions.set_peers(std::sync::Arc::new(daemon::LocalPeers::default()));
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
                // A title can name a shell Session. Accept its shell marker only
                // with the same bound account, endpoint and Session ID.
                matches!(&options.reopen, Reopen::Resume(value) if !session::is_uuid(value)),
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
    if options.persist {
        keep_agents(&run.session, &journal.recorder);
    }
    // A worker panic closes the channel. Let print mode report that failure in the
    // selected format without Rust writing a second diagnostic to stderr; the panic
    // itself goes to the debug log, so that its cause is not lost.
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if driver::on_turn_worker() {
            debug::try_log(Level::Error, &format!("Turn worker panicked: {info}"));
        } else {
            report(info);
        }
    }));
    // The Session's Turns run in the engine's Turn driver, which prices their requests with the user's table.
    run.session.turns.price_with(prices);
    let mut session = Held::of(&journal, &options);
    if let Some(name) = &options.name {
        session.recorder().name(name);
    }
    let context = run.session.context.clone();
    if options.records {
        return answer_records(
            (prompts, input),
            &mut session,
            run,
            &context,
            plugins,
            started,
            attach,
            &options,
        );
    }
    let mentioned = attach(prompt);
    run.session
        .chat
        .set_context(context.with_notices(&mentioned.notices));
    // Stream-json output writes system/init once the prompt is recorded, before the Turn runs,
    // after the Session's title and its running state
    // (fixtures/print/stream-json-session-state-records.json, name-emit). Plugin start-up, when
    // asked for, is started before them and completed after them
    // (fixtures/print/stream-json-plugin-install.json, sync-name-emit). With the hooks off, in
    // simple mode, by disableAllHooks or in safe mode, system/ui_invalidate comes just before
    // system/init (fixtures/print/stream-json-ui-invalidate.json, simple and simple-name-emit;
    // fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json, cases 0 to 3;
    // fixtures/settings/safe-mode-print.json, everything).
    let (model, id) = (run.model.clone(), session.id.clone());
    let states = StateEvents::from(|name| env::var_os(name));
    let installs = records::installs_plugins(|name| env::var(name).ok());
    let invalidate = records::simple(|name| env::var(name).ok()) || run.session.hooks.all_off();
    let mut written = None;
    let mut init = |actions: &Actions<E>, key_source: &str| {
        if options.output == OutputFormat::StreamJson {
            if installs {
                records::plugin_install(&id, "started");
            }
            if let Some(title) = &options.name {
                records::session_title_changed(&id, title);
            }
            states.write(&id, "running");
            if installs {
                records::plugin_install(&id, "completed");
            }
            if invalidate {
                records::ui_invalidate(&id);
            }
            let records = Records::new(model.clone(), actions.mode(), id.clone(), plugins);
            let mut records = records
                .holding()
                .partial(options.include_partial_messages)
                .forwarding(options.forward_subagent_text);
            records.init(actions, key_source);
            written = Some(records);
        }
    };
    // The JSON formats answer a command of the shell in their records, and send nothing either
    // (fixtures/terminal/statusline-setup-120x40.json, print and print-json).
    if let Some(answer) = &unavailable {
        init(&run.actions(), run.key_source);
        let stream = options.output == OutputFormat::StreamJson;
        records::unavailable(stream, &id, started, answer);
        if stream {
            states.write(&id, "idle");
        }
        return ExitCode::SUCCESS;
    }
    let prompted = (prompt.as_str(), mentioned.attached.as_slice());
    let pending = match run.user_prompt(&mut session, prompted, &options, started, &mut init) {
        Ok(pending) => pending,
        Err(code) => return code,
    };
    if let Some(mut records) = written {
        let outcome = records.turn(&mut run, pending, started, None);
        // The same wait as text and json output's, below; each notification Turn writes its
        // records as the first Turn does, after the end's own records
        // (fixtures/background/bg-start-1-print.json, stdoutSequence and resultRecords[1]).
        let outcome = notification_turns(
            (&mut run, &mut session),
            options.output,
            outcome,
            |outcome| matches!(outcome, Ok(End::Completed(_))),
            running_or_waiting,
            &mut |running, further, previous| {
                stream_turn(running, &mut records, further, previous, &options)
            },
        );
        // A result still held when the wait ends, whatever ended it, is written now; then the
        // Session is idle.
        records.release(&run.session.turns, &run.actions().agents.stats);
        states.write(&id, "idle");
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
    let outcome = print_turn(&mut run, pending, (&mut notices, console));
    if let Ok(Printed {
        end: End::Budget(limit),
        ..
    }) = &outcome
    {
        let mut actions = run.actions();
        stop_for_budget(&mut actions, &run.session.turns, *limit);
    }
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
    // The origin of the last Turn: none for one a wake-up started.
    let mut origin = None;
    let outcome = notification_turns(
        (&mut run, &mut session),
        options.output,
        outcome,
        |outcome| matches!(outcome, Ok(turn) if matches!(turn.end, End::Completed(_))),
        running_or_waiting,
        &mut |(run, session), further, previous| {
            let (pending, from) = match further {
                Further::Stopped(_) | Further::Noted(_) => return Ok(previous),
                Further::Told(outgoing, told) => {
                    let prompt = (&told_prompt(&told), false);
                    let ready = &mut |_: &Actions<E>, _| {};
                    let pending = run.start_turn(session, *outgoing, prompt, Vec::new(), ready)?;
                    let last = told.last().expect("a notification");
                    (pending, Some(notification_origin(last)))
                }
                Further::Woken(prompt) => {
                    let prompted = (prompt.as_str(), &[][..]);
                    let ready = &mut |_: &Actions<E>, _| {};
                    let started = Instant::now();
                    let pending = run.user_prompt(session, prompted, &options, started, ready)?;
                    (pending, None)
                }
            };
            if let Ok(turn) = &previous {
                earlier = std::mem::take(&mut earlier) + turn.spent();
            }
            index += 1;
            origin = from;
            Ok(print_turn(run, pending, (&mut notices, console)))
        },
    );
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(code) => return code,
    };
    match outcome {
        Ok(mut turn) => {
            // What the observers spent counts as sub-agents' usage does.
            for used in run.actions().take_observer_usage() {
                turn.stats.usage = std::mem::take(&mut turn.stats.usage) + used;
            }
            let text = match (options.output, turn.end) {
                (OutputFormat::Json, _) if index > 0 => json_line(&notification_result(
                    &turn,
                    &run.model.provider,
                    &run.session.turns,
                    started,
                    &session.id,
                    (index, &earlier, origin),
                )),
                (OutputFormat::Json, _) => json_line(&result(
                    &turn,
                    &run.model.provider,
                    &run.session.turns,
                    started,
                    &session.id,
                )),
                (_, End::Budget(limit)) => format!("Error: Exceeded USD budget ({limit})"),
                (_, End::MaxTurns(limit)) => format!("Error: Reached max turns ({limit})"),
                (_, End::Unfinished(why)) => {
                    format!("{}\n", failure::unfinished(why, &turn.reply.model))
                }
                // Text output writes the accepted output's JSON, or the error with no final LF
                // (fixtures/print/json-schema-structured-output.json, valid-text, exhaust-text).
                (_, End::StructuredOutput) => match &turn.structured {
                    Some(Outcome::Exhausted {
                        attempts, error, ..
                    }) => format!("Error: {}", exhausted(*attempts, error)),
                    Some(Outcome::Accepted(output)) => format!("{output}\n"),
                    None => format!("{}\n", turn.reply.text),
                },
                _ => format!("{}\n", turn.reply.text),
            };
            cli::answer_with(&text, u8::from(turn.failed()))
        }
        // As the comparator does, the message is the turn's text result, and the run fails.
        Err(TurnError::Invalid(message)) if options.output == OutputFormat::Text => {
            cli::answer_with(&format!("{message}\n"), 1)
        }
        Err(
            error @ (TurnError::Dropped { .. }
            | TurnError::Stalled { .. }
            | TurnError::StreamStopped {
                partial: Some(_), ..
            }),
        ) if options.output == OutputFormat::Text => {
            let _ = cli::answer(&format!("{}\n", failure::reason(&error)));
            ExitCode::FAILURE
        }
        // Json output answers with the error result stream-json ends with, counting what the
        // cut attempt used (fixtures/print/failures-json-and-stream-json.json,
        // json-every-stream-reset and json-every-stream-dropped).
        Err(
            ref error @ (TurnError::Dropped { ref usage, .. }
            | TurnError::Stalled { ref usage, .. }
            | TurnError::StreamStopped {
                partial: Some(ref usage),
                ..
            }),
        ) if options.output == OutputFormat::Json => {
            let (provider, model) = (&run.model.provider, &run.model.id);
            let cost = run.session.turns.cost(provider, model, usage);
            let result = Turn {
                stats: run.actions().agents.stats.clone(),
                session: &session.id,
                usage,
                model_usage: model_usage(model, provider, usage, cost),
                total: cost.unwrap_or_default(),
                index: 0,
                started,
                denials: &[],
                origin: None,
                structured: None,
            };
            let message = failure::reason(error);
            let members = result.result(Err(&message), End::Completed(0));
            let _ = cli::answer(&json_line(&object(&members)));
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

/// Stops the background sub-agents still running once a Turn reached the budget `limit`, with
/// the reference's notice on stderr, which names the run's total in cents (chunk-jweyq8hm.js,
/// `F_`; fixtures/background/print-concurrency-print.json, budget-within): their tasks.
fn stop_for_budget<E: Effects>(
    actions: &mut Actions<E>,
    prices: &dyn Priced,
    limit: Usd,
) -> Vec<Background> {
    let stopped = actions.stop_agents();
    if !stopped.is_empty() {
        let total: f64 = prices.total().to_string().parse().unwrap_or_default();
        cli::report(format_args!(
            "Budget limit reached (${total:.2} of ${limit}); stopping background agents."
        ));
    }
    stopped
}

/// Reads a submitted Turn, `pending`, in text and json output: a retry's wait is noticed on a
/// console that `notices` tells.
fn print_turn<P: FnOnce(), E: Effects + Send + 'static>(
    run: &mut Configured<P, E>,
    pending: Pending,
    (notices, console): (&mut Notices, bool),
) -> Result<Printed, TurnError> {
    run.finish(pending, &mut |event| {
        if let (true, driver::Event::Part(Event::Retry(retrying))) = (console, event) {
            if let Some(notice) = notices.notice(&retrying, Instant::now()) {
                cli::report(notice);
            }
        }
    })
}

/// What a notification Turn runs with: the configured Model and the Session.
type Running<'a, 'b, P, E> = (&'a mut Configured<P, E>, &'a mut Held<'b>);

/// What print mode's wait goes on with.
enum Further {
    /// The background work the wait's ceiling stopped, to be told; no Turn follows it.
    Stopped(Vec<Background>),
    /// The starts and ends of the runs that a sub-agent's messages started, which that sub-agent
    /// hears of; no Turn follows them.
    Noted(Vec<Notification>),
    /// Ends to tell, the last of which names the Turn's origin, with the request the dispatch
    /// check passed for them.
    Told(Box<Outgoing>, Vec<Notification>),
    /// The prompt of a ScheduleWakeup wake-up that came due, which runs as a prompt of its own
    /// (fixtures/background/wakeup-print.json, print-fire).
    Woken(String),
}

/// Runs such a Turn with what it runs with, what started it and the last Turn's outcome, and
/// gives its own (the last one's where no Turn follows), or the exit code of a prompt not
/// recorded.
type NotificationTurn<'a, P, E, T> =
    dyn FnMut(Running<'_, '_, P, E>, Further, T) -> Result<T, ExitCode> + 'a;

/// What print mode writes once a Turn's prompt is recorded and before the Turn runs, with the
/// Actions the Turn takes next and the source of the key it is sent with.
type Ready<'a, E> = dyn FnMut(&Actions<E>, &'static str) + 'a;

const WAIT_STEP: Duration = Duration::from_millis(50);

/// How long print mode waits for observers at work and for moved calls to tool servers once
/// nothing else runs, the wait for a wake-up and the Turns that a wake-up, reports and ended calls
/// start meanwhile included (chunk-jweyq8hm.js, `hc`, `vD`, `bD` and `windDownDeadline`). It then
/// stops them without a word (fixtures/background/mcp-move-trouble-print.json, stdio-late).
const LAST_WAIT: Duration = Duration::from_secs(5);

/// How long print mode waits after its last Turn before it stops the monitors, background
/// sub-agents, workflows and moved calls to tool servers still running:
/// `RYUZI_PRINT_BG_WAIT_CEILING_MS` (the comparator's `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS`,
/// ADR 0004) as the comparator reads it, a finite number of 0 or more, else 600000 ms
/// (chunk-reem340j.js `ct`, chunk-2ehfnc4p.js `wuo`). Zero is none.
fn background_ceiling(var: impl Fn(&str) -> Option<String>) -> Duration {
    let ms = var("RYUZI_PRINT_BG_WAIT_CEILING_MS").map_or(f64::NAN, |value| js_integer(&value));
    match ms.is_finite() && ms >= 0.0 {
        true => Duration::from_millis(ms as u64),
        false => Duration::from_millis(600_000),
    }
}

/// A task as the ceiling's warning lists it (chunk-jweyq8hm.js `Nv`): `monitor` and its
/// description in quotes, without colour sequences or control characters, its white space as
/// single spaces, cut to 60 UTF-16 units without splitting a character; `monitor` alone when
/// nothing of the description is left (chunk-wpg1dt0m.js `Uj`).
fn listed(kind: &str, description: &str) -> String {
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
        true => kind.into(),
        false => format!("{kind} \"{shown}\""),
    }
}

/// Print mode's wait after a Turn whose `outcome` the check `completed` passes, for every output
/// format: while a background command still runs, its end's notification is the prompt of the
/// next Turn, recorded as a prompt and run by `turn` with the end and the last outcome, until none
/// runs or Ctrl+C ends the wait (then the commands still running end with the run). Gives the last
/// Turn's outcome, or the exit code of a prompt refused or not recorded. `awaited` says whether
/// the wait goes on: while anything runs ([`Actions::running`]) or a wake-up is pending, or,
/// between the Turns of stream-json input, only while a background sub-agent's end is still to
/// be told ([`Actions::awaits_agent_turn`]) or a wake-up is due. A wake-up that comes due starts
/// a Turn as an end does, and is waited for also once the ceiling stopped what ran beside it
/// (chunk-jweyq8hm.js `Hv.park`, `hasPendingSessionWakeup`).
fn notification_turns<P: FnOnce(), E: Effects + Send + 'static, T>(
    (run, session): Running<'_, '_, P, E>,
    output: OutputFormat,
    mut outcome: T,
    completed: impl Fn(&T) -> bool,
    awaited: fn(&Actions<E>) -> bool,
    turn: &mut NotificationTurn<'_, P, E, T>,
) -> Result<T, ExitCode> {
    let interrupt = run.interrupt.clone();
    let ceiling = background_ceiling(|name| env::var(name).ok());
    // Since when nothing but observers and moved calls runs, and whether those were let go of
    // while a wake-up was still pending.
    let mut alone: Option<Instant> = None;
    let mut let_go = false;
    while completed(&outcome) && awaited(&run.actions()) {
        let idle = Instant::now();
        let mut waiting = false;
        let further = loop {
            if interrupt.is_set() {
                return Ok(outcome);
            }
            let mut actions = run.actions();
            let noted = actions.noted();
            if !noted.is_empty() {
                drop(actions);
                if noted.iter().any(|noted| noted.told == Told::Ended) {
                    let line = "[engine] the end of a resumed sub-agent waits for its sender";
                    debug::log(Level::Debug, line);
                }
                let noted = Further::Noted(noted);
                outcome = turn((&mut *run, &mut *session), noted, outcome)?;
                continue;
            }
            let told = actions.notification_batch();
            if !told.is_empty() {
                drop(actions);
                let outgoing = run
                    .submit_told(&told)
                    .map_err(|denied| refused(&denied, output))?;
                break Further::Told(Box::new(outgoing), told);
            }
            if let Some(fired) = actions.due_wakeup(process::clock_ms() as i64) {
                let persistent = tools::judged(&actions.judgement()).persistent_loops;
                let places = actions.places();
                drop(actions);
                let tasks = || output_commands::loop_tasks(places.root());
                let history = run.session.chat.history();
                let prompt = looping::tick(&fired.prompt, persistent, tasks, history)
                    .unwrap_or(fired.prompt);
                break Further::Woken(prompt);
            }
            if !awaited(&actions) {
                return Ok(outcome);
            }
            let wakes = actions.next_wakeup().is_some();
            // A pending wake-up holds the run, but gives neither of them more time.
            let last = actions.awaits_mcp_task() || actions.observing();
            match actions.works() || (wakes && !last) {
                true => (alone, let_go) = (None, false),
                false => _ = alone.get_or_insert_with(Instant::now),
            }
            match actions.only_observers() && !wakes {
                true => actions.recheck_observers(),
                false => actions.resume_observers(),
            }
            // A ceiling below that time does not cut it: it is told once the time is over.
            let late = alone.is_some_and(|since| since.elapsed() >= LAST_WAIT);
            if !ceiling.is_zero()
                && idle.elapsed() >= ceiling
                && actions.wait_ceiling_applies()
                && (alone.is_none() || late)
                && !let_go
            {
                let observers = actions.stop_observers();
                let mut stopped = actions.stop_monitors();
                stopped.extend(actions.stop_agents());
                // A workflow's task records are F01's shapes, not written yet: it is only listed.
                let workflows = actions.stop_workflows();
                // So are a tool server's moved call's (R36's gap).
                let calls = actions.stop_mcp_tasks();
                drop(actions);
                if !stopped.is_empty()
                    || !workflows.is_empty()
                    || !calls.is_empty()
                    || !observers.is_empty()
                {
                    let kind = |task: &Background| match task.launched {
                        Some(_) => "subagent",
                        None => "monitor",
                    };
                    let mut tasks: Vec<(Instant, String)> = (stopped.iter())
                        .map(|task| {
                            (
                                task.shell.started,
                                listed(kind(task), &task.shell.description),
                            )
                        })
                        .chain(workflows.iter().map(|task| {
                            (
                                task.shell.started,
                                listed("workflow", &task.shell.description),
                            )
                        }))
                        .chain(calls.iter().map(|task| {
                            (
                                task.shell.started,
                                listed("MCP task", &task.shell.description),
                            )
                        }))
                        .chain(
                            (observers.iter())
                                .map(|(started, name)| (*started, listed("subagent", name))),
                        )
                        .collect();
                    // In the order the tasks started (chunk-jweyq8hm.js, `jwe`).
                    tasks.sort_by_key(|(started, _)| *started);
                    let tasks = (tasks.into_iter())
                        .map(|(_, task)| task)
                        .collect::<Vec<_>>()
                        .join(", ");
                    let time = monitor::shown(ceiling.as_millis() as f64);
                    cli::report(format_args!("Background tasks still running {time} after the last turn ({tasks}); stopping them. Set RYUZI_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely."));
                }
                break Further::Stopped(stopped);
            }
            if late && wakes {
                // The calls run on: one answered before the wake-up is told all the same. An
                // observer goes on with the next digest (`YN` ends its run alone).
                if !let_go {
                    actions.interrupt_observers();
                }
                let_go = true;
            } else if late {
                actions.stop_observers();
                actions.stop_mcp_tasks();
                return Ok(outcome);
            }
            drop(actions);
            if !waiting {
                debug::log(Level::Debug, "[engine] waiting for background tasks");
                waiting = true;
            }
            std::thread::sleep(WAIT_STEP);
        };
        let stopped = matches!(further, Further::Stopped(_));
        outcome = turn((&mut *run, &mut *session), further, outcome)?;
        if stopped && run.actions().next_wakeup().is_none() {
            return Ok(outcome);
        }
    }
    Ok(outcome)
}

/// The prompt of a Turn the notifications `told` start: one notification's prompt, or the
/// prompts of several, each a block of one message.
fn told_prompt(told: &[Notification]) -> Message {
    match told {
        [one] => Message::User(one.prompt.clone()),
        many => Message::UserBlocks(
            many.iter()
                .map(|told| Content::Text(told.prompt.clone()))
                .collect(),
        ),
    }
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
        let message = failure::reason(self.error);
        error_result(session, index, self.started, (self.kind(), &message))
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

/// The members of the error result of a Turn that started at `started` and got no reply, in the
/// fixtures' order, for `session`'s result number `index`: `kind`, the members that name the
/// failure, and `message`, its text (fixtures/print/failures-json-and-stream-json.json and
/// no-key-json-and-stream-json.json).
fn error_result(
    session: &str,
    index: usize,
    started: Instant,
    (kind, message): (Vec<(&'static str, String)>, &str),
) -> Vec<(&'static str, String)> {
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
    members.extend(kind);
    members.extend([
        ("result", string(message)),
        ("type", string("result")),
        ("duration_ms", ms(started, Instant::now())),
        ("uuid", string(&uuid_v4())),
        ("queued_turn_count", zero()),
        ("result_index", index.to_string()),
    ]);
    members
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
/// own, then, each time a Turn ends, the records waiting in one more Turn, or the next record to
/// come alone, until stdin ends ([`records::Input`]); each Turn's request carries the Session's
/// exchanges before it. A line that is not JSON ends the run before any Turn, or at once once one
/// ran; no record at all ends it without output. The files a record's mentions name are attached before it as
/// `attach` reads them, as for a prompt argument (measured 2026-12-14; ticket 30). The user
/// records already waiting when a Turn ends come first; then the ends of the sub-agents launched
/// in the background that ended by then start their notification Turns, before the next record
/// read; and once stdin has ended, the run waits for the sub-agents still running and runs their
/// notification Turns before it ends, as with a prompt argument
/// (fixtures/background/print-concurrency-print.json, input-held and input-early). Background
/// commands are not waited for here, as before.
#[allow(clippy::too_many_arguments)]
fn answer_records<P: FnOnce(), E: Effects + Send + 'static>(
    (prompts, mut input): Prompts,
    session: &mut Held<'_>,
    mut run: Configured<P, E>,
    context: &Context,
    plugins: &Inventory,
    started: Instant,
    attach: &Attach<'_>,
    options: &PrintOptions,
) -> ExitCode {
    let mode = run.actions().mode();
    let mut records = Records::new(run.model.clone(), mode, session.id.clone(), plugins)
        .holding()
        .partial(options.include_partial_messages)
        .forwarding(options.forward_subagent_text);
    let mut prompts = prompts.into_iter();
    let mut next = prompts.next();
    input.wait(prompts);
    // With the hooks off system/ui_invalidate comes before the first Turn's system/init only
    // (fixtures/print/stream-json-ui-invalidate.json, simple-stream-in; disableAllHooks with
    // streamed input is not recorded).
    let id = session.id.clone();
    let mut invalidate = records::simple(|name| env::var(name).ok()) || run.session.hooks.all_off();
    let mut index = 0;
    while let Some(prompt) = next {
        let started = if index == 0 { started } else { Instant::now() };
        let mentioned = attach(&prompt.text);
        if index == 0 {
            run.session
                .chat
                .set_context(context.clone().with_notices(&mentioned.notices));
        }
        let replay = prompt.content.as_ref().filter(|_| options.replay);
        let mut init = |actions: &Actions<E>, key_source: &str| {
            if std::mem::take(&mut invalidate) {
                records::ui_invalidate(&id);
            }
            records.init(actions, key_source);
            if let Some(content) = replay {
                records.replay(content);
            }
        };
        let prompted = (prompt.text.as_str(), mentioned.attached.as_slice());
        let pending = match run.user_prompt(session, prompted, options, started, &mut init) {
            Ok(pending) => pending,
            Err(code) => return code,
        };
        let mut outcome = records.turn(&mut run, pending, started, None);
        index += 1;
        loop {
            let closed = input.closed();
            if matches!(outcome, Ok(End::Completed(_))) {
                if let Some(waiting) = input.waiting() {
                    next = Some(waiting);
                    break;
                }
            }
            // Keep reading while a sub-agent runs. A blocking stdin read would
            // leave its notification waiting until the next prompt or EOF.
            if !closed {
                let mut actions = run.actions();
                actions.resume_observers();
                if runs_beside(&actions) {
                    actions.take_up_ends();
                }
            }
            outcome = match told_turns(&mut run, session, &mut records, options, outcome, closed) {
                Ok(end) => Ok(end),
                Err(code) => return code,
            };
            if closed || run.interrupt.is_set() {
                return ExitCode::SUCCESS;
            }
            let beside = {
                let actions = run.actions();
                let wakes = actions.next_wakeup().is_some();
                runs_beside(&actions)
                    || actions.observing()
                    || (wakes && matches!(outcome, Ok(End::Completed(_))))
            };
            if !beside {
                next = input.next();
                break;
            }
            std::thread::sleep(WAIT_STEP);
        }
    }
    ExitCode::SUCCESS
}

/// Whether background work runs beside the main conversation whose end starts a Turn of its
/// own: a sub-agent launched in the background, or a workflow, also one that ended with that
/// Turn still to run ([`Actions::awaits_workflow`]).
fn runs_beside<E: Effects>(actions: &Actions<E>) -> bool {
    actions.agents.active().next().is_some() || actions.awaits_workflow()
}

/// Whether print mode's wait after a Turn goes on: while anything runs or a wake-up is pending.
fn running_or_waiting<E: Effects>(actions: &Actions<E>) -> bool {
    actions.running() || actions.next_wakeup().is_some()
}

/// The Turn of stream-json output that `further` starts, written as the first Turn is: its
/// outcome, or the exit code of a prompt not recorded. Stopped work is told by its records alone,
/// and the `previous` Turn's outcome stands.
fn stream_turn<P: FnOnce(), E: Effects + Send + 'static>(
    (run, session): Running<'_, '_, P, E>,
    records: &mut Records,
    further: Further,
    previous: Result<End, ExitCode>,
    options: &PrintOptions,
) -> Result<Result<End, ExitCode>, ExitCode> {
    let started = Instant::now();
    match further {
        Further::Stopped(tasks) => {
            for task in &tasks {
                records.stopped(task);
            }
            Ok(previous)
        }
        Further::Noted(noted) => {
            noted.iter().for_each(|noted| records.ended(noted));
            Ok(previous)
        }
        Further::Told(outgoing, told) => {
            let prompt = told_prompt(&told);
            let mut init = |actions: &Actions<E>, key_source: &str| {
                for notification in &told {
                    records.ended(notification);
                    let run = actions.workflow_run(&notification.ended.task.id);
                    records.workflow_ended(notification, run);
                }
                records.init(actions, key_source);
            };
            let prompt = (&prompt, false);
            let pending = run.start_turn(session, *outgoing, prompt, Vec::new(), &mut init)?;
            Ok(records.turn(run, pending, started, told.last()))
        }
        Further::Woken(prompt) => {
            let mut init = |actions: &Actions<E>, key_source: &str| {
                records.init(actions, key_source);
            };
            let prompted = (prompt.as_str(), &[][..]);
            let pending = run.user_prompt(session, prompted, options, started, &mut init)?;
            Ok(records.turn(run, pending, started, None))
        }
    }
}

/// The further Turns of stream-json input after the Turn whose `outcome` is given: those the
/// background sub-agents' ends already taken up and a due wake-up start; once stdin has ended
/// (`last`), also those of the sub-agents still running and of a pending wake-up, waited for. A
/// result still held when the wait ends is written then. Gives the last Turn's outcome or the
/// exit code that ends the run.
fn told_turns<P: FnOnce(), E: Effects + Send + 'static>(
    run: &mut Configured<P, E>,
    session: &mut Held<'_>,
    records: &mut Records,
    options: &PrintOptions,
    outcome: Result<End, ExitCode>,
    last: bool,
) -> Result<End, ExitCode> {
    let awaited: fn(&Actions<E>) -> bool = match last {
        true => |actions| {
            actions.awaits_agent_turn()
                || runs_beside(actions)
                || actions.observing()
                || actions.next_wakeup().is_some()
        },
        false => |actions| {
            let now = process::clock_ms() as f64;
            actions.awaits_agent_turn() || actions.next_wakeup().is_some_and(|at| at <= now)
        },
    };
    let outcome = notification_turns(
        (&mut *run, session),
        options.output,
        outcome,
        |outcome| matches!(outcome, Ok(End::Completed(_))),
        awaited,
        &mut |running, further, previous| stream_turn(running, records, further, previous, options),
    );
    // A result still held when the wait ends, whatever ended it, is written now.
    records.release(&run.session.turns, &run.actions().agents.stats);
    match outcome {
        Ok(Ok(end)) => Ok(end),
        Ok(Err(code)) | Err(code) => Err(code),
    }
}

/// The user's `modelPricing` table, which only the user's settings file holds, after the
/// engine's check that the budget `options` gives can price every Model the run can answer with;
/// or the refusal of one that cannot.
fn pricing<P, E: Effects>(
    options: &cli::TurnOptions,
    run: Option<&Configured<P, E>>,
) -> Result<Value, &'static str> {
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
    Ok(prices)
}

/// Opens the Session `reopen` names in the current directory, or the line that refuses it.
fn open<P, E: Effects>(
    reopen: &Reopen,
    persist: bool,
    configured: Option<&Configured<P, E>>,
) -> Result<Opened, String> {
    let cwd = env::current_dir().unwrap_or_default();
    let recipient = configured.and_then(|run| run.recipient.clone());
    session::open(reopen, Entrypoint::Print, persist, &cwd, recipient)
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

/// The Session as print mode holds it while it runs: its ID, what it reopened, its journal, whose
/// Recorder print mode and the Turn driver share, each taking it for one record at a time, the
/// budget its Turns run under and the output format.
struct Held<'a> {
    id: String,
    reopened: &'a Reopened,
    journal: &'a Journal,
    budget: Option<Usd>,
    output: OutputFormat,
}

impl<'a> Held<'a> {
    fn of(journal: &'a Journal, options: &PrintOptions) -> Self {
        Held {
            id: journal.id.clone(),
            reopened: &journal.reopened,
            journal,
            budget: options.limits.max_budget,
            output: options.output,
        }
    }

    /// The journal's Recorder, for one record.
    fn recorder(&self) -> MutexGuard<'_, Recorder> {
        (self.journal.recorder.lock()).unwrap_or_else(PoisonError::into_inner)
    }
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
    cli::answer(&json_line(&object(&unasked(session, started, &result))))
}

/// The members of the result `text` of a prompt that was answered without a request, in `session`
/// since `started`.
fn unasked(session: &str, started: Instant, text: &str) -> Vec<(&'static str, String)> {
    vec![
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
        ("result", string(text)),
        ("type", string("result")),
        ("duration_ms", ms(started, Instant::now())),
        ("uuid", string(&uuid_v4())),
        ("queued_turn_count", "0".into()),
        ("result_index", "0".into()),
    ]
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
            Notice::ToolServer(line) | Notice::Observer(line) => lines.push(line),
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

/// Withheld plugin servers keep their own notice. Withheld hooks are counted with the
/// settings file that enables the plugin (ADR 0052).
pub fn withheld_plugin_notices(plugins: &[Plugin], key: &str, state_file: &str) -> Vec<String> {
    let remedy = remedy(key, state_file);
    let mut notices = Vec::new();
    for plugin in plugins.iter().filter(|plugin| plugin.withheld()) {
        let file = match plugin.enabled.by {
            Some(Scope::Local) => LOCAL_FILE,
            _ => PROJECT_FILE,
        };
        let count = plugin.servers;
        if count > 0 {
            let noun = if count == 1 { "server" } else { "servers" };
            notices.push(format!(
                "Ignoring {count} MCP {noun} from plugin {}, which {file} enables: {remedy}",
                plugin.key()
            ));
        }
    }
    notices
}

/// Input and output format errors that precede opening the Session for writing.
fn input_error(options: &PrintOptions, prompts: &[Prompt]) -> Option<&'static str> {
    let reopening = match options.reopen.source() {
        Reopen::Continue => true,
        Reopen::Resume(id) => !id.is_empty(),
        _ => false,
    };
    match (options.records, prompts) {
        (false, [prompt]) if prompt.text.is_empty() && reopening => Some(NO_DEFERRED_MARKER),
        (false, [prompt]) if prompt.text.is_empty() => Some(NO_INPUT),
        (false, [prompt]) if is_blank(&prompt.text) => Some(WHITESPACE_ONLY),
        _ if options.output == OutputFormat::StreamJson && !options.verbose => {
            Some(STREAM_JSON_NEEDS_VERBOSE)
        }
        _ => None,
    }
}

/// Why print mode's input gave no prompts to answer.
enum Unread {
    Records(records::Unread),
    Oversized(Oversized),
}

/// Piped stdin held more than `STDIN_LIMIT` UTF-16 units of text; the rest is left unread.
pub struct Oversized;

/// The prompts read before the first Turn, and with stream-json input the user records read
/// while the run answers them.
type Prompts = (Vec<Prompt>, records::Input);

fn read_prompts(options: &PrintOptions) -> Result<Prompts, Unread> {
    let read = |prompts| (prompts, records::Input::default());
    match (options.records, options.verbose) {
        (false, _) => read_input(options.prompt.as_deref())
            .map(|input| read(vec![Prompt::of(input)]))
            .map_err(Unread::Oversized),
        (true, true) if io::stdin().is_terminal() => Ok(read(
            (options.prompt.iter())
                .filter(|p| !p.is_empty())
                .map(|p| Prompt::of(p.clone()))
                .collect(),
        )),
        (true, true) => {
            let mut input = records::Input::stdin();
            let prompts = input.first().map_err(Unread::Records)?;
            Ok((prompts, input))
        }
        // The verbose check precedes consumption of the user-record stream (TNt).
        (true, false) => Ok(read(Vec::new())),
    }
}

/// The input a prompt is read from: the prompt argument and piped stdin, joined, unless stdin
/// passes the limit. A terminal stdin is not read. A stdin that has sent nothing after
/// `STDIN_WAIT` is left with the held-pipe warning, and a pipe that cannot be read with the
/// unreadable-stdin warning; either way the input is the argument alone (chunk-gaks3nmw.js,
/// fixtures/cli/prompt-argument-with-held-stdin.json, fixtures/print/unreadable-or-terminal-stdin.json).
pub(super) fn read_input(argument: Option<&str>) -> Result<String, Oversized> {
    let stdin = io::stdin();
    let text = match stdin.is_terminal() {
        true => String::new(),
        false => match first_read(STDIN_WAIT) {
            First::Data(first) => {
                read_text(&mut io::Cursor::new(first).chain(stdin.lock()), STDIN_LIMIT)?
            }
            First::End => String::new(),
            First::Unreadable if stdin_is_pipe() => {
                cli::report(STDIN_UNREADABLE);
                String::new()
            }
            First::Unreadable => String::new(),
            First::Silent => {
                cli::report(STDIN_SILENT);
                String::new()
            }
        },
    };
    Ok(join_input(argument.unwrap_or(""), &text))
}

/// How long stdin may send nothing before print mode goes on without it (the reference's 3000 ms
/// timer, which the first data cancels).
const STDIN_WAIT: Duration = Duration::from_millis(3000);
/// Written when stdin sent nothing within `STDIN_WAIT`.
const STDIN_SILENT: &str = "Warning: no stdin data received in 3s, proceeding without it. If piping from a slow command, redirect stdin explicitly: < /dev/null to skip, or wait longer.";
/// Written when a stdin pipe cannot be read, as the reference words a pipe's write end (ENOTCONN),
/// with Ryuzi's name (ADR 0001).
const STDIN_UNREADABLE: &str = "Warning: stdin is unreadable (ENOTCONN), proceeding without piped input. If you piped input, it was not received — pass it as a prompt argument, or check that the process launching Ryuzi wires stdin to a pipe or /dev/null.";

/// What the first read of stdin gave.
enum First {
    Data(Vec<u8>),
    /// Stdin was at its end, or had no handle that names an open object.
    End,
    /// The read failed.
    Unreadable,
    /// Nothing arrived within the wait.
    Silent,
}

/// The first read of stdin, made on a thread of its own so that a stdin that sends nothing is
/// given up after `wait`. That thread stays blocked in its read until the process ends.
fn first_read(wait: Duration) -> First {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut chunk = vec![0; 64 * 1024];
        let first = loop {
            match io::stdin().lock().read(&mut chunk) {
                Ok(0) => break First::End,
                Ok(read) => {
                    chunk.truncate(read);
                    break First::Data(chunk);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break First::Unreadable,
            }
        };
        let _ = sender.send(first);
    });
    receiver.recv_timeout(wait).unwrap_or(First::Silent)
}

/// Whether stdin is a pipe, whose failed read the reference reports; a disk file, a directory or
/// a device that cannot be read reads as an empty stdin.
#[cfg(windows)]
fn stdin_is_pipe() -> bool {
    use std::os::windows::io::AsRawHandle;

    const FILE_TYPE_PIPE: u32 = 3;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileType(file: *mut std::ffi::c_void) -> u32;
    }
    // SAFETY: GetFileType only reads the handle's type; any handle value is allowed.
    unsafe { GetFileType(io::stdin().as_raw_handle()) == FILE_TYPE_PIPE }
}

/// Other platforms are not characterized: a stdin that cannot be read reads as empty there.
#[cfg(not(windows))]
fn stdin_is_pipe() -> bool {
    false
}

/// The text of `reader` decoded as UTF-8, each invalid sequence as U+FFFD, or nothing when it
/// cannot be read. The read stops as soon as the text would pass `limit` UTF-16 units, as the
/// reference's reader adds each chunk (`s.length+h.length>ae`).
fn read_text(reader: &mut impl Read, limit: usize) -> Result<String, Oversized> {
    let mut text = String::new();
    let mut units = 0;
    let mut add = |part: &str, text: &mut String| {
        units += part.encode_utf16().count();
        text.push_str(part);
        match units > limit {
            true => Err(Oversized),
            false => Ok(()),
        }
    };
    let mut pending = Vec::new();
    let mut chunk = vec![0; 64 * 1024];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                pending.extend_from_slice(&chunk[..read]);
                add(&decode_complete(&mut pending), &mut text)?;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Ok(String::new()),
        }
    }
    if !pending.is_empty() {
        add("\u{FFFD}", &mut text)?;
    }
    Ok(text)
}

/// Takes the decoded text of `bytes`, each invalid sequence as U+FFFD, leaving in `bytes` only
/// the start of a sequence that the next bytes may complete.
fn decode_complete(bytes: &mut Vec<u8>) -> String {
    let mut text = String::new();
    let mut rest: &[u8] = bytes;
    loop {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                text.push_str(valid);
                rest = &[];
                break;
            }
            Err(error) => {
                let (valid, after) = rest.split_at(error.valid_up_to());
                text.push_str(std::str::from_utf8(valid).unwrap_or_default());
                match error.error_len() {
                    Some(len) => {
                        text.push('\u{FFFD}');
                        rest = &after[len..];
                    }
                    None => {
                        rest = after;
                        break;
                    }
                }
            }
        }
    }
    *bytes = rest.to_vec();
    text
}

/// The prompt argument and stdin joined by LF, leaving out an empty part.
fn join_input(argument: &str, stdin: &str) -> String {
    [argument, stdin]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The usage by Model and the cost, as `prices` price it, of a run on `provider` whose last Turn
/// was `turn`, after Turns that spent `earlier`: what its Turns and its background sub-agents
/// spent (ADR 0091) under the Model that answered, then what a workflow's agents spent under the
/// Models their calls chose, as stream-json's last result counts them (chunk-jweyq8hm.js,
/// `modelUsage:o.modelUsage`; fixtures/background/workflow-model-print.json, modelUsage).
fn run_totals(
    turn: &Printed,
    provider: &str,
    earlier: Usage,
    prices: &dyn Priced,
) -> (String, Usd) {
    let main = &turn.reply.model;
    let mut spent = earlier + turn.spent() + turn.stats.usage.clone();
    let mut models: Vec<(&str, Usage)> = Vec::new();
    for (model, usage) in &turn.stats.models {
        match model == main {
            true => spent = spent + usage.clone(),
            false => models.push((model, usage.clone())),
        }
    }
    models.insert(0, (main, spent));
    let costs: Vec<_> = (models.iter())
        .map(|(model, usage)| prices.cost(provider, model, usage))
        .collect();
    let counts: Vec<_> = (models.iter().zip(&costs))
        .map(|((model, usage), cost)| (*model, model_counts(model, provider, usage, *cost)))
        .collect();
    (object(&counts), costs.into_iter().flatten().sum())
}

/// The compact JSON result of a Turn in Session `session` whose requests went to the Provider
/// `provider`, priced as the Session's `prices` price them, its keys in the characterized order.
fn result(
    turn: &Printed,
    provider: &str,
    prices: &dyn Priced,
    started: Instant,
    session: &str,
) -> String {
    let reply = &turn.reply;
    let (model_usage, total) = run_totals(turn, provider, Usage::default(), prices);
    let result = Turn {
        stats: turn.stats.clone(),
        session,
        usage: &reply.usage,
        model_usage,
        total,
        index: 0,
        started,
        denials: &turn.denials,
        origin: None,
        structured: turn.structured.as_ref(),
    };
    object(&result.result(Ok(reply), turn.end))
}

/// The result of a Turn a background command's notification or a wake-up started after
/// `earlier` Turns of the run, their count and usage: its index among them, the run's whole usage
/// by model priced as the Session's `prices` price it, and the origin a notification gives
/// (fixtures/authorization/bash-process-control-print.json, the long sleeps;
/// fixtures/background/wakeup-print.json, print-fire).
fn notification_result(
    turn: &Printed,
    provider: &str,
    prices: &dyn Priced,
    started: Instant,
    session: &str,
    (index, earlier, origin): (usize, &Usage, Option<String>),
) -> String {
    let reply = &turn.reply;
    let (model_usage, total) = run_totals(turn, provider, earlier.clone(), prices);
    let result = Turn {
        stats: turn.stats.clone(),
        session,
        usage: &reply.usage,
        model_usage,
        total,
        index,
        started,
        denials: &turn.denials,
        origin,
        structured: turn.structured.as_ref(),
    };
    object(&result.result(Ok(reply), turn.end))
}

/// The origin of a Turn a background command's notification started: its kind, its producer and
/// a random run ID ([`run_id`]), which a monitor's event and the notice of its stop do not have
/// (fixtures/background/bg-monitor-print.json, resultRecords).
fn notification_origin(notification: &Notification) -> String {
    if let Some(origin) = sender_origin(notification) {
        return origin;
    }
    let run = (notification.told == Told::Ended).then(|| ("runId", string(&run_id())));
    let members = [
        Some(("kind", string("task-notification"))),
        Some(("producer", string("session-task"))),
        run,
    ];
    object(&members.into_iter().flatten().collect::<Vec<_>>())
}

/// The origin of a Turn that an agent's own words started: the observer a report came from
/// (fixtures/background/observer-print.json, agent-report-late), or the sub-agent that sent the
/// main conversation a message, with what it says, or with each of those it sent in a row
/// (fixtures/background/sub-agent-messages-print.json, p-main-idle and p-main-twice). None for any
/// other notification.
fn sender_origin(notification: &Notification) -> Option<String> {
    let kind = match notification.told {
        Told::Report => "observer",
        Told::Message => "peer",
        _ => return None,
    };
    let mut members = vec![
        ("kind", string(kind)),
        ("from", string(&notification.summary)),
        ("senderTaskId", string(&notification.ended.task.id)),
    ];
    if let Some((_, bodies)) = agent_message::unframed(&notification.prompt) {
        let body = |body: &&str| ("body", string(body));
        members.push(("name", string(&notification.ended.shell.description)));
        members.push(match &bodies[..] {
            [one] => body(one),
            many => {
                let many: Vec<String> = many.iter().map(|one| object(&[body(one)])).collect();
                ("members", format!("[{}]", many.join(",")))
            }
        });
    }
    Some(object(&members))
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
    /// How the structured output ended the Turn, when it did.
    structured: Option<&'a Outcome>,
}

/// How an error result and its synthetic assistant record name the failure of a Turn whose last
/// reply stopped before it was finished, `api_error`: only one without its call has a name
/// (fixtures/print/unfinished-reply.json).
fn unfinished_name(why: Unfinished) -> Option<&'static str> {
    match why {
        Unfinished::Refused => None,
        Unfinished::NoCall => Some("malformed_tool_use_exhausted"),
    }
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
        let stop_reason = match (reply, end) {
            (Err(_), _) | (_, End::Unfinished(Unfinished::NoCall)) => string("stop_sequence"),
            (Ok(reply), _) => reply.stop_reason.as_deref().map_or(null(), string),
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
            End::Unfinished(why) => (
                unfinished_name(why).unwrap_or("api_error"),
                reply.map_or(1, |r| r.requests),
                None,
            ),
            // The structured output counts the round it ended, as a limit does
            // (fixtures/print/json-schema-structured-output.json, facts).
            End::StructuredOutput => {
                let turns = reply.map_or(1, |r| r.requests + 1);
                match self.structured {
                    Some(Outcome::Exhausted {
                        attempts, error, ..
                    }) => (
                        "structured_output_retry_exhausted",
                        turns,
                        Some((
                            "error_max_structured_output_retries",
                            exhausted(*attempts, error),
                        )),
                    ),
                    _ => ("completed", turns, None),
                }
            }
        };
        // The name and the message of a failure without a subtype of its own.
        let reply = match (reply, end) {
            (Err(message), _) => Err((Some("connection_failed"), message.to_owned())),
            (Ok(reply), End::Unfinished(why)) => {
                Err((unfinished_name(why), failure::unfinished(why, &reply.model)))
            }
            (Ok(reply), _) => Ok(reply),
        };
        let mut members = vec![
            ("duration_api_ms", api_ms),
            ("stop_reason", stop_reason),
            ("session_id", string(self.session)),
            ("total_cost_usd", self.total.to_string()),
            (
                "usage",
                match self.structured {
                    _ if matches!(end, End::Budget(_)) => failure_usage(),
                    Some(Outcome::Exhausted { usage, .. }) => usage_object(usage),
                    _ => usage_object(self.usage),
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
            // Retries that ran out put is_error, num_turns and stop_reason first
            // (fixtures/print/json-schema-structured-output.json, exhaust-json keysInOrder).
            if matches!(end, End::StructuredOutput) {
                let first = ["is_error", "duration_api_ms", "num_turns", "stop_reason"];
                members.sort_by_key(|(name, _)| first.iter().position(|f| f == name).unwrap_or(4));
            }
            return members;
        }
        members.extend([("subtype", string("success")), ("api_error_status", null())]);
        let reply = match reply {
            Ok(reply) => reply,
            Err((name, message)) => {
                members.extend(name.map(|name| ("api_error", string(name))));
                members.extend([
                    ("result", string(&message)),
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
        // An accepted structured output has them from the call (fixtures/print/
        // json-schema-structured-output.json, valid-json keysInOrder).
        let accepted = matches!(self.structured, Some(Outcome::Accepted(_)));
        let first = timeline
            .first_text
            .or(accepted.then_some(timeline.first_event));
        let first_text = |name| first.map(|at| (name, ms(self.started, at)));
        match self.structured {
            Some(Outcome::Accepted(output)) => members.extend([
                ("result", string(&output.to_string())),
                ("structured_output", output.to_string()),
            ]),
            _ => members.push(("result", string(&reply.text))),
        }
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
/// The error of a Turn whose `attempts` StructuredOutput calls all failed, the last with `error`.
fn exhausted(attempts: usize, error: &str) -> String {
    format!(
        "Failed to provide valid structured output after {attempts} attempts \u{2014} last \
         StructuredOutput error: {error}"
    )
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
        ("max_depth", stats.max_depth.to_string()),
        ("spawned_by_subagents", stats.by_subagents.to_string()),
        ("completed", stats.completed.to_string()),
        ("failed", stats.failed.to_string()),
        (
            "killed",
            object(&[
                ("parent", zero()),
                ("user", zero()),
                ("system", stats.stopped_by_system.to_string()),
            ]),
        ),
        // A sub-agent at the spawn depth limit is offered no Agent tool, so no launch is refused
        // for its depth (fixtures/background/subagent-limits-print.json, depth-fg).
        (
            "refused",
            object(&[
                ("depth_limit", zero()),
                ("concurrency_limit", stats.refused_concurrency.to_string()),
                ("budget", zero()),
            ]),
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
    use crate::application::driver::dispatch_for_test as dispatch;
    use crate::domain::turn::{Answer, Connection};

    /// Reads `bytes` a few at a time, as a pipe may deliver them.
    struct Trickle<'a>(&'a [u8], usize);

    impl Read for Trickle<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.1.min(self.0.len()).min(buf.len());
            buf[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    /// Text split inside a character across reads decodes as the whole would, invalid and
    /// unfinished sequences included, and the limit counts UTF-16 units.
    #[test]
    fn piped_text_decodes_across_reads_and_stops_past_its_limit() {
        let bytes = "a\u{20AC}\u{1F600}b".as_bytes().iter().copied();
        let bytes: Vec<u8> = bytes.chain([0xFF, b'c', 0xE2, 0x82]).collect();
        let whole = String::from_utf8_lossy(&bytes).into_owned();
        for step in 1..=bytes.len() {
            let read = read_text(&mut Trickle(&bytes, step), usize::MAX);
            assert_eq!(read.ok(), Some(whole.clone()), "{step} bytes a read");
        }
        let units = whole.encode_utf16().count();
        assert!(read_text(&mut Trickle(&bytes, 2), units).is_ok());
        assert!(read_text(&mut Trickle(&bytes, 2), units - 1).is_err());
    }

    /// RYUZI_PRINT_BG_WAIT_CEILING_MS read as the comparator reads its
    /// CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS: `k_` first (chunk-71qygjwr.js: a trimmed text in
    /// exponent form gives its number when whole and none otherwise, digits grouped by one
    /// separator give their number, anything else what a decimal parseInt gives), then a finite
    /// number of 0 or more is the ceiling and anything else the default of 600000 ms
    /// (chunk-reem340j.js `ct`, chunk-2ehfnc4p.js `wuo`). Zero is no ceiling. Unset, `abc`, `-1`,
    /// `3000` and `1.5` are the ticket's; the other forms are read from the source, not measured.
    #[test]
    fn the_wait_ceiling_reads_its_variable_as_the_comparator_does() {
        let ceiling = |value: Option<&str>| {
            let value = value.map(str::to_owned);
            background_ceiling(|name| {
                assert_eq!(name, "RYUZI_PRINT_BG_WAIT_CEILING_MS");
                value.clone()
            })
            .as_millis()
        };
        let cases: [(Option<&str>, u128); 22] = [
            (None, 600_000),
            (Some("abc"), 600_000),
            (Some("-1"), 600_000),
            (Some("0"), 0),
            (Some("3000"), 3000),
            (Some("1.5"), 1),
            (Some(""), 600_000),
            (Some("  3000\t"), 3000),
            (Some("\u{feff}3000"), 3000),
            (Some("\u{85}3000"), 600_000),
            (Some("3000abc"), 3000),
            (Some("+5"), 5),
            (Some("-0"), 0),
            (Some("0x10"), 0),
            (Some("3e3"), 3000),
            (Some(".5e1"), 5),
            (Some("1.5e0"), 600_000),
            (Some("1e400"), 600_000),
            (Some("1,000"), 1000),
            (Some("1 000 000"), 1_000_000),
            (Some("1,000_000"), 1),
            (Some("12,34"), 12),
        ];
        for (value, ms) in cases {
            assert_eq!(ceiling(value), ms, "{value:?}");
        }
        // Digits past the largest number are infinite, and so no finite ceiling.
        assert_eq!(ceiling(Some(&"9".repeat(400))), 600_000);
    }

    /// The ceiling's warning names each monitor on one line, cut to 60 UTF-16 units, and by its
    /// kind alone without a description (chunk-jweyq8hm.js `Nv`, chunk-wpg1dt0m.js `Uj`).
    #[test]
    fn the_ceiling_warning_lists_a_monitor_on_one_short_line() {
        assert_eq!(listed("monitor", "watch"), r#"monitor "watch""#);
        let long = "a".repeat(70);
        assert_eq!(
            listed("monitor", &long),
            format!("monitor \"{}\"", "a".repeat(60))
        );
        assert_eq!(
            listed("monitor", "two\n  lines\t here "),
            r#"monitor "two lines here""#
        );
        assert_eq!(
            listed("monitor", "\u{1b}[31mred\u{1b}[0m\u{7}"),
            r#"monitor "red""#
        );
        let pair = format!("{}\u{1f600}", "a".repeat(59));
        assert_eq!(
            listed("monitor", &pair),
            format!("monitor \"{}\"", "a".repeat(59))
        );
        assert_eq!(listed("monitor", " \n "), "monitor");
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
    fn withheld_plugin_notices_only_name_servers_after_hooks_are_counted_by_file() {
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
            [format!(
                "Ignoring 2 MCP servers from plugin a@m, which .ryuzi/settings.json enables: \
                     {remedy}"
            ),]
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
