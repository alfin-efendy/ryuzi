//! Print mode's stream-json records (ADR 0028): system/init at each Turn's start, one assistant
//! record per content block as it completes, and the Turn's result, one compact JSON object per
//! line, each written at once (fixtures/print/stream-json-two-deltas.json,
//! stream-json-thinking-and-tool.json and stream-json-input.json), the task records of a
//! background command's start, stop and end (fixtures/background/bg-start-1-print.json,
//! bk-stop-print.json) and of a background sub-agent's launch and end
//! (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the plugin's agent), of a
//! foreground sub-agent's start and end and of each sub-agent's tool uses
//! (fixtures/background/task-records-print.json); the user records stream-json input reads; and
//! with `--include-partial-messages` a stream_event record for each event of a reply's stream
//! (fixtures/print/stream-json-partial-messages.json).

use std::cell::RefCell;
use std::env;
use std::ffi::OsString;
use std::io;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Instant;

use serde_json::{json, Value};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::{
    cli, debug, error_result, fail, failure, failure_usage, is_unanswered, json_line, model_counts,
    ms, object, run_id, string, subagent_stats, unasked, uuid_v4, Configured, End, Failure,
    Pending, Priced, Turn, INTERRUPTED,
};
use crate::adapters::output::anthropic::tool_result_json;
use crate::adapters::output::{mcp, process};
use crate::application::chat::CredentialMask;
use crate::application::driver::{self, HookProgress};
use crate::application::hooks::{Approval, Meta, Outcome, Progress};
use crate::application::retry::Retrying;
use crate::application::session::CompactionBoundary;
use crate::application::tools::{
    self, agent, bash, messaging, monitor, structured_output, Actions, Background, Effects,
    Notification, Report, ShellRun, Told,
};
use crate::domain::action::{ToolResult, ToolUse};
use crate::domain::command::Origin;
use crate::domain::looping;
use crate::domain::model::ModelRef;
use crate::domain::peer;
use crate::domain::permission::{Grant, Mode, Source};
use crate::domain::plugin::Inventory;
use crate::domain::session::Entrypoint;
use crate::domain::turn::{
    is_blank, is_whitespace, Block, Event, Part, Streamed, TurnError, Unfinished, Usage,
};
use crate::domain::vcs;

/// The message cells SendMessage's input shows its observers.
const SENT_CONTENT: usize = 50;

/// A call's input as the records show it. SendMessage's also says for its observers what it
/// sends and to whom: the recipient, its kind, another Session by its address, an agent ID, the
/// main conversation or a name, and the message cut to [`SENT_CONTENT`] cells
/// (send-message-delivery-print.json, streamInput; chunk-nkgzbsyw.js `backfillObservableInput`
/// and `As`).
fn observed_input(call: &ToolUse) -> Value {
    let mut input = call.input.clone();
    let to = call
        .text("to")
        .filter(|_| call.name == messaging::SEND.name);
    let message = call.input.get("message").map_or(Some(""), Value::as_str);
    let (Some(to), Some(message)) = (to, message) else {
        return Value::Object(input);
    };
    let agent = |id: &str| {
        let hex = |digits: &str| {
            digits
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        };
        (id.strip_prefix('a')).is_some_and(|digits| digits.len() == 16 && hex(digits))
    };
    let kind = match to {
        to if to.starts_with("uds:") || peer::pipe_name(to).is_some() => "session",
        messaging::MAIN => messaging::MAIN,
        to if agent(to) => "agent",
        _ => "name",
    };
    input.insert("type".to_owned(), "message".into());
    input.insert("recipient".to_owned(), to.into());
    input.insert("recipient_kind".to_owned(), kind.into());
    input.insert("content".to_owned(), cut(message, SENT_CONTENT).into());
    Value::Object(input)
}

/// `text`, or its start and an ellipsis in `cells` when it takes more.
pub(in crate::adapters::input) fn cut(text: &str, cells: usize) -> String {
    if text.width() <= cells {
        return text.to_owned();
    }
    let mut left = cells - 1;
    let start = text.graphemes(true).take_while(|g| {
        let fits = g.width() <= left;
        left = left.saturating_sub(g.width());
        fits
    });
    format!("{}\u{2026}", start.collect::<String>())
}

/// One run's records: its session, the Model ID as sent and its Provider, the permission mode,
/// the plugins it loaded and those that failed, the results written or held so far with their
/// usage, the usage since the last result written, the results held back and whether the run
/// holds any, the run ID each background task its task records named has, the background tasks
/// whose start they told, those whose end they told, the Model ID of the reply whose blocks
/// were written last, whether a sub-agent's text and thinking blocks are forwarded, and the
/// foreground sub-agent running now.
pub struct Records {
    mcp_tools: Vec<(String, String, String)>,
    session: String,
    model: String,
    mode: Mode,
    cwd: String,
    plugins: String,
    plugin_errors: Option<String>,
    results: usize,
    totals: Vec<(ModelRef, Usage)>,
    since: Vec<(ModelRef, Usage)>,
    held: Vec<HeldResult>,
    holds: bool,
    runs: Arc<Mutex<Vec<(String, String)>>>,
    began: RefCell<Vec<Background>>,
    /// The ends told, each as [`told_end`] tells it from another.
    ended: RefCell<Vec<ToldEnd>>,
    answering: RefCell<String>,
    partial: bool,
    streaming: RefCell<Streaming>,
    begun: RefCell<Vec<String>>,
    forward: bool,
    agent: RefCell<Option<agent::Subagent>>,
    /// The calls the background sub-agents whose ends were told since the last result was
    /// written were denied.
    agent_denials: RefCell<Vec<ToolUse>>,
    /// The usage of the background sub-agents whose ends were told since the last Turn's usage
    /// was counted, with the Model ID it counts under, `None` for the main Model.
    agent_usage: RefCell<Vec<(Option<String>, Usage)>>,
    /// What the records keep of each SendMessage call that ran its recipient within itself, by
    /// the call's ID ([`agent::Launched::handed_back`]).
    handed_back: RefCell<Vec<(String, Value)>>,
    /// The ends of workflow runs that were taken up and whose agents are not counted yet: no
    /// request has told them.
    untold_workflows: RefCell<Vec<Notification>>,
    /// The Workflow calls of the Turn that runs, whose result is not written or held yet.
    workflow_calls: RefCell<Vec<String>>,
}

/// A result held back: its members, and the Workflow calls its Turn launched.
struct HeldResult {
    launched: Vec<String>,
    members: Vec<(&'static str, String)>,
}

impl Records {
    /// The records of a run in Session `session` with the plugins of `inventory`.
    pub fn new(model: ModelRef, mode: Mode, session: String, inventory: &Inventory) -> Records {
        let (plugins, plugin_errors) = plugin_lists(inventory);
        Records {
            mcp_tools: Vec::new(),
            session,
            model: model.id,
            mode,
            cwd: env::current_dir()
                .map(|cwd| cwd.display().to_string())
                .unwrap_or_default(),
            plugins,
            plugin_errors,
            results: 0,
            totals: Vec::new(),
            since: Vec::new(),
            held: Vec::new(),
            holds: false,
            runs: Arc::default(),
            began: RefCell::default(),
            ended: RefCell::default(),
            answering: RefCell::default(),
            partial: false,
            streaming: RefCell::default(),
            begun: RefCell::default(),
            forward: false,
            agent: RefCell::default(),
            agent_denials: RefCell::default(),
            agent_usage: RefCell::default(),
            handed_back: RefCell::default(),
            untold_workflows: RefCell::default(),
            workflow_calls: RefCell::default(),
        }
    }

    /// The records of a run with `--include-partial-messages` when `on`: a stream_event record
    /// for each event of a reply's stream (fixtures/print/stream-json-partial-messages.json).
    pub fn partial(mut self, on: bool) -> Records {
        self.partial = on;
        self
    }

    /// The records of a run with `--forward-subagent-text` when `forward` is true: a foreground
    /// sub-agent's text and thinking blocks are written as its tool_use blocks are
    /// (fixtures/print/forward-subagent-text.json, runs forwarded and plain).
    pub fn forwarding(mut self, forward: bool) -> Records {
        self.forward = forward;
        self
    }

    /// The records of a run that waits for its notification Turns: the result of a Turn is held
    /// back while a sub-agent launched in the background still runs when the Turn ends, and
    /// written immediately before the next result that is not held
    /// (fixtures/background/print-concurrency-print.json: held in after-short, written at once in
    /// in-turn-text; chunk-f1eyh2mj.js, `ZOl`; chunk-jweyq8hm.js, `heldBackResults`).
    pub fn holding(mut self) -> Records {
        self.holds = true;
        self
    }

    /// Writes system/init, with the names of the tools `actions` offers, the permission mode and
    /// the user's plugins, with plugin_errors after them when one failed to load
    /// (fixtures/extensions/plugin-dir-print.json). Where the comparator reports its other
    /// built-in inventories, vendor features or paths Ryuzi has no equivalent of, Ryuzi reports
    /// empty lists, its own state and ADR 0020's zero values
    /// (a clearance record).
    pub fn init<E: Effects>(&mut self, actions: &Actions<E>, key_source: &str) {
        if let Some(on) = actions.agents.summaries() {
            let (session, runs) = (self.session.clone(), self.runs.clone());
            on.observe(move |progress| {
                let run = Self::task_run(&runs, &progress.task);
                Self::write_progress(&session, &run, progress);
            });
        }
        let empty = || "[]".to_owned();
        let (yes, no) = (|| "true".to_owned(), || "false".to_owned());
        let mut tools: Vec<String> = actions
            .listed()
            .iter()
            .filter(|tool| !tool.name.starts_with("mcp__"))
            .map(|tool| string(tool.name))
            .collect();
        self.mcp_tools.clear();
        let builtins = tools.len();
        let mut servers = Vec::new();
        for server in actions.servers() {
            let status = if let Some(display) = &server.display_name {
                for tool in &server.tools {
                    let name = server.full_name(tool);
                    if actions.available(&name) {
                        tools.push(string(&name));
                    }
                    self.mcp_tools
                        .push((name, display.clone(), tool.name.clone()));
                }
                "connected"
            } else if actions.mcp_needs_auth().contains(&server.name) {
                "needs-auth"
            } else {
                "failed"
            };
            servers.push(json!({"name":server.name,"status":status,"source":server.source}));
        }
        // Only init's tool names are sorted. The deferred list follows server order.
        tools[builtins..].sort();
        let catalog = actions.skill_catalog();
        let mut skills = Vec::new();
        let mut slash_commands = Vec::new();
        if let Some(catalog) = &catalog {
            for (name, file) in catalog.prompt_files() {
                if file.user_invocable {
                    slash_commands.push(name);
                }
            }
            // A named workflow is a skill too, one that a file's command stands for included,
            // after the folders' skills and before the plugins'
            // (fixtures/background/workflow-commands-print.json, p-flow).
            let (plugins, own): (Vec<_>, Vec<_>) =
                (catalog.skills()).partition(|skill| skill.origin == Origin::Plugin);
            skills.extend(own.iter().map(|skill| skill.name.as_str()));
            for name in catalog.workflows() {
                if !skills.contains(&name.as_str()) {
                    skills.push(name);
                }
            }
            skills.extend(plugins.iter().map(|skill| skill.name.as_str()));
            // The bundled /loop, which the comparator lists after the user's and the plugins'
            // entries (fixtures/background/loop-print.json, dynamic;
            // fixtures/extensions/plugin-dir-print.json).
            if looping::offered(catalog) {
                slash_commands.push(looping::NAME);
            }
        }
        let errors = self
            .plugin_errors
            .iter()
            .map(|errors| ("plugin_errors", errors.clone()));
        let members: Vec<(&str, String)> = [
            ("type", string("system")),
            ("subtype", string("init")),
            ("cwd", string(&self.cwd)),
            ("session_id", string(&self.session)),
            ("tools", format!("[{}]", tools.join(","))),
            ("mcp_servers", Value::Array(servers).to_string()),
            ("model", string(&self.model)),
            ("permissionMode", string(self.mode.name())),
            ("slash_commands", json!(slash_commands).to_string()),
            ("terminal_slash_commands", empty()),
            ("apiKeySource", string(key_source)),
            ("claude_code_version", string(crate::identity::VERSION)),
            ("output_style", string("default")),
            ("agents", empty()),
            ("skills", json!(skills).to_string()),
            ("plugins", self.plugins.clone()),
        ]
        .into_iter()
        .chain(errors)
        .chain([
            ("capabilities", empty()),
            ("analytics_disabled", yes()),
            ("product_feedback_disabled", yes()),
            ("served_by_anthropic", no()),
            ("uuid", string(&uuid_v4())),
            ("sandbox_enabled", no()),
            ("memory_paths", object(&[("auto", string(""))])),
            ("original_cwd", string(&self.cwd)),
            ("additional_directories", empty()),
            ("messaging_socket_path", string("")),
            ("fast_mode_state", string("off")),
            ("fast_mode_disabled_reason", string("sdk_opt_in_required")),
            ("per_turn_effort_active", no()),
            ("ultrathink_available", no()),
            ("ultrathink_typed_raises", no()),
            ("view_mode", string("default")),
            ("powershell_path", string("")),
            ("written_at", string(&now())),
        ])
        .collect();
        write(&object(&members));
    }

    /// Writes the user record of a Turn begun from user records, with `content`, the content
    /// they were written with, after the Turn's system/init (`--replay-user-messages`;
    /// fixtures/print/replay-user-messages.json).
    pub fn replay(&self, content: &Value) {
        let message = object(&[("role", string("user")), ("content", content.to_string())]);
        write(&object(&[
            ("type", string("user")),
            ("message", message),
            ("session_id", string(&self.session)),
            ("parent_tool_use_id", "null".to_owned()),
            ("uuid", string(&uuid_v4())),
            ("timestamp", string(&now())),
            ("isReplay", "true".to_owned()),
        ]));
    }

    /// Writes records as the Turn runs, then exactly one result, with the origin of a Turn the
    /// end `notified` started. A dropped connection writes the comparator's synthetic assistant
    /// record before the error result. The ends of background commands are told as they are
    /// taken up: before the record that follows them (fixtures/background/bg-start-1-print.json,
    /// stdoutSequence), and at the latest before the result.
    pub(super) fn turn<P: FnOnce(), E: Effects + Send + 'static>(
        &mut self,
        run: &mut Configured<P, E>,
        pending: Pending,
        started: Instant,
        notified: Option<&Notification>,
    ) -> Result<End, ExitCode> {
        let mut thinking = 0.0;
        let mut summary_usage = Vec::new();
        let mut aborted = None;
        let original = run.model.id.clone();
        // The run of the task whose end started the Turn, before a send of the Turn can give a
        // resumed sub-agent a new one (agent-resume-print.json, p-done, result origins).
        let notified_run = notified.map(|notified| self.run_id(&notified.ended.task.id));
        let outcome = run.finish(pending, &mut |event| match event {
            driver::Event::Part(event) => match event {
                Event::Block(part) => self.part(&part, false, None),
                Event::Aborted(part) => {
                    self.part(&part, true, None);
                    if self.partial {
                        aborted = Some(part);
                    }
                }
                Event::FollowUp(text) => self.follow_up(text),
                Event::Retry(retrying) => self.api_retry(&retrying),
                Event::Streamed(streamed) => self.streamed(&streamed),
                event => {
                    let (estimate, count) = estimate(thinking, &event);
                    thinking = estimate;
                    if let Some(count) = count {
                        self.thinking_tokens(count);
                    }
                }
            },
            driver::Event::Fallback(model) => self.model_fallback(&original, &model),
            driver::Event::Requesting if self.partial => requesting(&self.session),
            driver::Event::ToolUseSummary {
                summary,
                ids,
                model,
                usage,
            } => {
                self.tool_use_summary(&summary, &ids);
                summary_usage.push((model, usage));
            }
            driver::Event::CompactionStarted => compaction_started(&self.session),
            driver::Event::CompactionFinished(result) => compaction_finished(&self.session, result),
            driver::Event::Stopped(stopped) => self.stopped(&stopped),
            driver::Event::Began(began) => self.began(&began),
            driver::Event::Ended(ended) => self.ended(&ended),
            driver::Event::Delegated(task) => self.delegated(&task),
            driver::Event::Progress(progress) => self.progress(&progress),
            driver::Event::Answered { report, called, .. } => {
                let mut running = self.agent.borrow_mut();
                if running
                    .as_ref()
                    .is_some_and(|sub| sub.call == called.call.id)
                {
                    *running = None;
                }
                drop(running);
                self.tool_result(&called.call, &called.result, &report, called.meta, None)
            }
            driver::Event::AgentStarted(started) => self.agent_started(started),
            driver::Event::AgentPart(Event::Block(part)) => {
                let running = self.agent.borrow();
                let forwarded = match &part.block {
                    Block::ToolUse(_) => true,
                    Block::Text(_) | Block::Thinking { .. } => self.forward,
                };
                if let Some(sub) = running.as_ref().filter(|_| forwarded) {
                    self.part(&part, false, Some(sub));
                }
            }
            driver::Event::AgentAnswered(called, report) => {
                let running = self.agent.borrow();
                let sub = running.as_ref();
                self.tool_result(&called.call, &called.result, &report, called.meta, sub)
            }
            _ => {}
        });
        // Also when the Turn fails.
        self.workflows_told_within(&run.actions());
        let launched = self.workflow_calls.take();
        let prices = &run.session.turns;
        // The origin names the run of the task whose end started the Turn, a background
        // command's or a background sub-agent's
        // (fixtures/background/bg-start-1-print.json, resultRecords[1].origin). A sub-agent's
        // command has no task records, so its Turn's result has none, as before it had them. A
        // monitor's event, and the notice of its stop, name no run
        // (fixtures/background/bg-monitor-print.json, resultRecords).
        let origin = notified.filter(|notified| !notified.agent).map(|notified| {
            let run = (notified_run
                .as_ref()
                .filter(|_| notified.told == Told::Ended))
            .map(|run| ("runId", string(run)));
            let members = [
                Some(("kind", string("task-notification"))),
                Some(("producer", string("session-task"))),
                run,
            ];
            object(&members.into_iter().flatten().collect::<Vec<_>>())
        });
        // A Turn that an agent's own words started names that agent.
        let origin = origin.or_else(|| notified.and_then(super::sender_origin));
        let (usage, ended, denied, end) = match &outcome {
            Ok(turn) => (
                &turn.reply.usage,
                Ok(&turn.reply),
                turn.denials.as_slice(),
                turn.end,
            ),
            Err(
                error @ (TurnError::Dropped { usage, .. }
                | TurnError::Stalled { usage, .. }
                | TurnError::StreamStopped {
                    partial: Some(usage),
                    ..
                }),
            ) => (
                usage.as_ref(),
                Err(failure::reason(error).into_owned()),
                &[][..],
                End::Completed(0),
            ),
            Err(error) if is_unanswered(error) => {
                self.count_agents(&run.model);
                return Err(self.failed(error, started, (&mut run.actions(), prices), origin));
            }
            Err(TurnError::Interrupted) => {
                if let Some(part) = aborted {
                    // Only the result's Model counts estimate unfinished text. The assistant
                    // and closing message_delta keep the Provider's counts. For the recorded
                    // Model the estimate rounds UTF-16 length divided by three (chunk-apeq4vjx.js,
                    // Loe and F4s; chunk-qj361kxn.js, gc; chunk-48dbct1s.js, tv).
                    if let Block::Text(text) = part.block {
                        let mut usage = part.usage;
                        let estimate = (text.encode_utf16().count() as u64 + 1) / 3;
                        usage.output_tokens = usage.output_tokens.max(estimate);
                        self.count(&run.model, &usage);
                    }
                }
                self.count_agents(&run.model);
                return Err(self.interrupted(started, (&mut run.actions(), prices), origin));
            }
            Err(error) => {
                self.count_agents(&run.model);
                self.release(prices, &run.actions().agents.stats);
                return Err(fail(error));
            }
        };
        match (&outcome, end) {
            (Err(error), _) => self.synthetic(error),
            (Ok(turn), End::Unfinished(why)) => {
                let category = match why {
                    Unfinished::Refused => Some("invalid_request"),
                    Unfinished::NoCall => None,
                };
                let mut tail = vec![("is_api_error_message", "true".to_owned())];
                tail.extend(super::unfinished_name(why).map(|name| ("api_error", string(name))));
                let text = failure::unfinished(why, &turn.reply.model);
                synthetic_error(&self.session, (&text, category), tail);
            }
            _ => {}
        }
        if matches!(end, End::Interrupted) {
            self.interruption(tools::INTERRUPTED);
        }
        let mut actions = run.actions();
        self.ended_now(&mut actions);
        // A Turn that reached the budget stops the sub-agents still running, told before its
        // result (fixtures/background/print-concurrency-print.json, budget-within).
        if let End::Budget(limit) = end {
            for task in super::stop_for_budget(&mut actions, prices, limit) {
                self.stopped(&task);
            }
        }
        let model = &run.model;
        match &outcome {
            Ok(turn) => self.count(model, &turn.spent()),
            Err(_) => self.count(model, usage),
        }
        // After the Turn's own Model, which answered first, and with the ends told just now.
        self.count_agents(model);
        for used in actions.take_observer_usage() {
            self.count(model, &used);
        }
        // The conversation used its Model before the first summary request.
        for (helper, usage) in summary_usage {
            self.count(&helper, &usage);
        }
        // A background sub-agent's denied calls are told with the result written after its end
        // (not measured).
        let mut denials = denied.to_vec();
        denials.append(&mut self.agent_denials.borrow_mut());
        let turn = Turn {
            stats: actions.agents.stats.clone(),
            model_usage: by_model(&self.totals, prices),
            total: prices.total(),
            session: &self.session,
            usage,
            index: self.results,
            origin,
            started,
            denials: &denials,
            structured: outcome
                .as_ref()
                .ok()
                .and_then(|turn| turn.structured.as_ref()),
        };
        let mut members = turn.result(
            ended.as_ref().map(|reply| *reply).map_err(String::as_str),
            end,
        );
        self.begun_messages(&mut members);
        let completed = outcome.is_ok() && matches!(end, End::Completed(_));
        if self.holds && completed && super::runs_beside(&actions) {
            self.held.push(HeldResult { launched, members });
        } else {
            self.release(prices, &actions.agents.stats);
            self.write_result(members, prices);
        }
        self.results += 1;
        if outcome.as_ref().map_or(true, super::Printed::failed) {
            Err(ExitCode::FAILURE)
        } else {
            Ok(end)
        }
    }

    /// Adds what a Turn spent, `usage`, to the run's totals and to the usage since the last
    /// result written. A queued prompt starts on the main Model even if the previous Turn fell
    /// back. Keep each answering Model's counts in order of first use.
    fn count(&mut self, model: &ModelRef, usage: &Usage) {
        for totals in [&mut self.totals, &mut self.since] {
            match totals.iter_mut().find(|(key, _)| key == model) {
                Some((_, total)) => *total = std::mem::take(total) + usage.clone(),
                None => totals.push((model.clone(), usage.clone())),
            }
        }
    }

    /// Adds the usage of the background sub-agents whose ends were told since to the run's
    /// totals, under `model` or, on its Provider, the Model a workflow's agent() call chose: the
    /// run counts a sub-agent's replies once its end is told
    /// (fixtures/background/print-concurrency-print.json, in-turn-text: 36 input tokens).
    fn count_agents(&mut self, model: &ModelRef) {
        for (chosen, spent) in self.agent_usage.take() {
            let mut model = model.clone();
            model.id = chosen.unwrap_or(model.id);
            self.count(&model, &spent);
        }
    }

    /// Writes the result `members`, with the usage since the last result written, which starts
    /// anew: a result written right after another has none
    /// (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the plugin's agent, the
    /// second result).
    fn write_result(&mut self, mut members: Vec<(&'static str, String)>, prices: &dyn Priced) {
        let since = std::mem::take(&mut self.since);
        members.extend([
            ("model_usage_since_last_result", by_model(&since, prices)),
            ("written_at", string(&now())),
        ]);
        write(&object(&members));
    }

    /// Writes the results held back, in order: before a result that is not held, and at the
    /// latest when the run ends. Each keeps what belongs to its Turn, its own usage and denials
    /// among it, and takes as it is written the run's usage by Model, the run's cost and the
    /// sub-agents' statistics `stats` (chunk-jweyq8hm.js, `WDr`).
    pub(super) fn release(&mut self, prices: &dyn Priced, stats: &agent::Stats) {
        for HeldResult { mut members, .. } in std::mem::take(&mut self.held) {
            for (name, value) in &mut members {
                match *name {
                    "total_cost_usd" => *value = prices.total().to_string(),
                    "modelUsage" => *value = by_model(&self.totals, prices),
                    "subagent_stats" => *value = subagent_stats(stats),
                    _ => {}
                }
            }
            self.write_result(members, prices);
        }
    }

    /// Writes the records of a background command a TaskStop call ended, before that call's user
    /// record: the task's change to killed, its notification as stopped with its description as
    /// the summary, and the background commands still running
    /// (fixtures/background/bk-stop-print.json, stdout records 9 to 11).
    pub(super) fn stopped(&self, stopped: &Background) {
        // A tool server's moved call's task records are F01's shapes, not written yet (F12 R36's
        // gap; fixtures/background/bg-mcp-task-print.json records them).
        if stopped.mcp.is_some() {
            return;
        }
        let summary = &stopped.shell.description;
        self.task_ended(stopped, ("killed", "stopped"), summary);
    }

    /// Writes the records of a background command that ended by itself, once, when its end is
    /// taken up: as a stop's, with its status, completed or failed, in both, and its
    /// notification's summary (fixtures/background/bg-start-1-print.json, taskRecords 6 to 8). A
    /// background sub-agent's command has none, as its start has none. A monitor's event has none either,
    /// since the monitor still runs (fixtures/background/bg-monitor-print.json, taskRecords),
    /// and a monitor Ryuzi stopped has a stop's. A background sub-agent's end has its own, when
    /// it ended. A run that a sub-agent's message started has its start here, and a message none
    /// (fixtures/background/sub-agent-messages-print.json, taskRecords).
    pub(super) fn ended(&self, notification: &Notification) {
        match notification.told {
            Told::Message => return,
            Told::Began => return self.began(&notification.ended),
            _ => {}
        }
        let task = &notification.ended.task.id;
        // A tool server's moved call's task records are F01's shapes, not written yet (R36's
        // gap). A workflow's end is taken up further down (ticket 45).
        if notification.ended.mcp.is_some() {
            return;
        }
        let end = told_end(&notification.ended);
        if (notification.agent
            && !self
                .began
                .borrow()
                .iter()
                .any(|began| began.task.id == *task))
            || notification.told == Told::Event
            || self.ended.borrow().contains(&end)
        {
            return;
        }
        self.ended.borrow_mut().push(end);
        // A workflow's task records are F01's shapes, not written yet (R66's gap).
        if notification.workflow {
            self.untold_workflows
                .borrow_mut()
                .push(notification.clone());
            return;
        }
        // A sub-agent that ran on a thread of its own tells its tool uses with its end
        // (fixtures/background/task-records-print.json, bg-bash: task_progress before the end).
        if let Some(launched) = &notification.ended.launched {
            for progress in &launched.progress {
                self.progress(progress);
            }
            (self.agent_denials.borrow_mut()).extend(launched.denials.iter().cloned());
            let usage = (None, launched.usage.clone());
            self.agent_usage.borrow_mut().push(usage);
            if let Some(record) = &launched.handed_back {
                let kept = (notification.ended.call.clone(), record.clone());
                self.handed_back.borrow_mut().push(kept);
            }
        }
        let status = match notification.told {
            Told::Expired => ("killed", "stopped"),
            _ if notification.code == bash::BACKGROUND_TIMEOUT => ("killed", "stopped"),
            _ => (
                bash::status(notification.code),
                bash::status(notification.code),
            ),
        };
        self.task_ended(&notification.ended, status, &notification.summary);
        // A run that went on at once with a waiting message starts after that end
        // (agent-resume-print.json, p-race).
        let launched = notification.ended.launched.as_ref();
        if let Some(continued) = launched.and_then(|launched| launched.continued.as_ref()) {
            self.began(continued);
        }
    }

    /// Counts the agents of the workflow runs whose ends the requests of the Turn just run
    /// carried: those taken up that no longer wait for a Turn of their own.
    fn workflows_told_within<E: Effects>(&mut self, actions: &Actions<E>) {
        let untold = self.untold_workflows.take();
        let (waiting, told): (Vec<_>, Vec<_>) =
            (untold.into_iter()).partition(|end| actions.holds_end(&end.ended.task.id));
        self.untold_workflows.replace(waiting);
        for end in told {
            let run = actions.workflow_run(&end.ended.task.id);
            self.workflow_ended(&end, run);
        }
    }

    /// Counts the usage of the agents of the workflow run whose end `notification` tells, found
    /// by its Task as `run`, once that end is told, as a background sub-agent's is
    /// (fixtures/background/workflow-agents-print.json, one: the result records' modelUsage
    /// counts the agent's request; workflow-model-print.json: under the Model it ran on). The
    /// calls its agents were denied join the result still held for the Turn that launched it
    /// (perm-ask: the first result's permission_denials; the comparator's list is that Turn's
    /// too, chunk-nnhbb6n2.js `Ot`), or else the next result written, the running Turn's for a
    /// run it launched itself.
    pub(super) fn workflow_ended(
        &mut self,
        notification: &Notification,
        run: Option<&tools::workflow::Run>,
    ) {
        let task = &notification.ended.task.id;
        (self.untold_workflows.borrow_mut()).retain(|end| end.ended.task.id != *task);
        let Some(run) = run.filter(|_| notification.workflow) else {
            return;
        };
        self.agent_usage.borrow_mut().extend(run.usage_by_model());
        let denials = run.denials();
        if denials.is_empty() {
            return;
        }
        let call = &notification.ended.call;
        let launching = (self.held.iter_mut()).find(|held| held.launched.contains(call));
        let held = launching.and_then(|held| {
            let member = (held.members)
                .iter_mut()
                .find(|(name, _)| *name == "permission_denials");
            member.map(|(_, value)| value)
        });
        match held {
            Some(value) => {
                let added = super::denials(&denials);
                *value = match (value.as_str(), &added[1..added.len() - 1]) {
                    ("[]", _) => added,
                    (listed, more) => format!("{},{more}]", &listed[..listed.len() - 1]),
                };
            }
            None => self.agent_denials.borrow_mut().extend(denials),
        }
    }

    /// Writes the records of a background command's end: the task's change to the status
    /// `updated`, its notification with the status `notified` and `summary`, and the background
    /// tasks still running. A background sub-agent's notification has its final message as the
    /// summary, marked as a report, and its usage
    /// (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the plugin's agent, records
    /// 12 to 14); one that failed has the reason as the error of its change, as the summary and
    /// as its failure's message, the Provider's error alone for a failed request, and no usage
    /// (the comparator's failure also has details, which Ryuzi has no source for).
    fn task_ended(&self, ended: &Background, (updated, notified): (&str, &str), summary: &str) {
        self.task_end(ended, (updated, notified), summary, true);
        self.tasks_changed(&ended.running, process::now_ms());
    }

    /// Writes the records of a foreground sub-agent's start or, once `task` holds its end, of
    /// that end: as a background sub-agent's, but not backgrounded, without the list of
    /// background tasks and with a summary that is not marked as a report
    /// (fixtures/background/task-records-print.json, fg-read).
    fn delegated(&self, task: &Background) {
        let launched = task.launched.as_ref().expect("a sub-agent's task");
        let Some(end) = &launched.end else {
            let mut record = json!({"type":"system","subtype":"task_started",
                "task_id":task.task.id,"run_id":self.run_id(&task.task.id)});
            record["tool_use_id"] = json!(task.call);
            record["description"] = json!(task.shell.description);
            record["subagent_type"] = json!(launched.kind);
            record["is_backgrounded"] = json!(false);
            record["spawn_depth"] = json!(1);
            record["task_type"] = json!("local_agent");
            record["prompt"] = json!(launched.prompt);
            system(record, &self.session);
            return;
        };
        let status = if end.is_ok() { "completed" } else { "failed" };
        self.task_end(task, (status, status), "", false);
    }

    /// Writes a sub-agent's task_progress record for the tool use `progress` tells
    /// (fixtures/background/task-records-print.json, task_progress), or for its progress summary:
    /// the label as the description and the summary, and no last tool
    /// (fixtures/background/agent-progress-print.json, enabled, taskProgress[1]).
    fn progress(&self, progress: &agent::Progress) {
        Self::write_progress(&self.session, &self.run_id(&progress.task), progress);
    }

    fn write_progress(session: &str, run: &str, progress: &agent::Progress) {
        let mut record = json!({"type":"system","subtype":"task_progress",
            "task_id":progress.task,"run_id":run});
        record["tool_use_id"] = json!(progress.call);
        let description = match (&progress.summary, &progress.tool) {
            (Some(summary), _) => summary.clone(),
            (None, Some(tool)) => activity(tool),
            (None, None) => String::new(),
        };
        record["description"] = json!(description);
        record["subagent_type"] = json!(progress.kind);
        record["usage"] = json!({"total_tokens":progress.tokens,
            "tool_uses":progress.tool_uses,"duration_ms":progress.duration_ms});
        if let Some(tool) = &progress.tool {
            record["last_tool_name"] = json!(tool.name);
        }
        if let Some(summary) = &progress.summary {
            record["summary"] = json!(summary);
        }
        system(record, session);
    }

    /// Writes a task's change and its notification, as [`Records::task_ended`] tells them; a
    /// background sub-agent's summary is marked as a report when `report` says so.
    fn task_end(
        &self,
        ended: &Background,
        (updated, notified): (&str, &str),
        summary: &str,
        report: bool,
    ) {
        let now = process::now_ms();
        let task = &ended.task.id;
        let run = self.run_id(task);
        let mut patch = json!({"status":updated,"end_time":now});
        let mut notification = json!({"type":"system","subtype":"task_notification",
            "task_id":task,"run_id":run});
        if ended.owner.is_some() {
            notification["owned_by_subagent"] = json!(true);
        }
        notification["tool_use_id"] = json!(ended.call);
        notification["status"] = json!(notified);
        notification["output_file"] = json!(ended.task.file.display().to_string());
        let launched = ended.launched.as_ref();
        match launched.and_then(|launched| launched.end.as_ref()) {
            Some(Ok(end)) => {
                notification["summary"] = json!(end.text);
                if report {
                    notification["summary_is_report"] = json!(true);
                }
                notification["usage"] = json!({"total_tokens":end.tokens,
                    "tool_uses":end.tool_uses,"duration_ms":end.duration_ms});
            }
            Some(Err(reason)) => {
                patch["error"] = json!(reason);
                notification["summary"] = json!(reason);
                // A failed request's failure is the Provider's error alone
                // (fixtures/background/failed-subagent-request.json, comparatorPrint.taskEnd).
                let message = match reason.starts_with(agent::TERMINATED) {
                    true => agent::provider_error(reason),
                    false => Some(reason.as_str()),
                };
                if let Some(message) = message {
                    notification["failure"] = json!({"message":message});
                }
            }
            None => {
                notification["summary"] = json!(summary);
                notification["duration_ms"] = json!(elapsed(&ended.shell));
            }
        }
        let record = json!({"type":"system","subtype":"task_updated","task_id":task,
            "run_id":run,"patch":patch});
        system(record, &self.session);
        system(notification, &self.session);
    }

    /// Writes the records of a background command the main conversation or foreground Agent started,
    /// before that call's user record: the background tasks running with it, then its start
    /// (fixtures/background/bg-start-1-print.json, taskRecords 3 and 4). A sub-agent the main
    /// conversation's Agent call launched in the background has them too, with its type and its
    /// prompt (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the plugin's agent,
    /// records 7 and 8). A foreground sub-agent's command is marked as the sub-agent's, with the
    /// sub-agent's ID as its parent (the comparator's agent-bash-foreground recording).
    fn began(&self, began: &Background) {
        // A tool server's moved call's task records are F01's shapes, not written yet (R36's gap).
        if began.mcp.is_some() {
            return;
        }
        // A sub-agent a message resumed starts its task anew: a run ID of its own, and an end
        // of its own to tell ([`told_end`]; agent-resume-print.json, p-done, taskRecords).
        if (began.launched.as_ref()).is_some_and(|launched| launched.resumed.is_some()) {
            let task = &began.task.id;
            let mut runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);
            runs.retain(|(known, _)| known != task);
        }
        self.began.borrow_mut().push(began.clone());
        if began.shell.moved_at_timeout.is_some() {
            self.moved(began);
            return;
        }
        // The start of a sub-agent whose call waited for it was told as it started
        // (fixtures/background/agent-switches-print.json, p-auto).
        if began.launched.as_ref().is_some_and(agent::Launched::moved) {
            self.moves(began);
            return;
        }
        self.tasks_changed(&began.running, process::now_ms());
        let task = &began.task.id;
        let mut record = json!({"type":"system","subtype":"task_started","task_id":task,
            "run_id":self.run_id(task)});
        if began.owner.is_some() {
            record["owned_by_subagent"] = json!(true);
        }
        record["tool_use_id"] = json!(began.call);
        record["description"] = json!(began.shell.description);
        match &began.launched {
            Some(launched) => {
                record["subagent_type"] = json!(launched.kind);
                record["is_backgrounded"] = json!(true);
                record["spawn_depth"] = json!(1);
                record["task_type"] = json!("local_agent");
                record["prompt"] = json!(launched.prompt);
            }
            None => {
                record["is_backgrounded"] = json!(true);
                if let Some(owner) = &began.owner {
                    record["parent_task_id"] = json!(owner);
                }
                record["task_type"] = json!("local_bash");
            }
        }
        system(record, &self.session);
    }

    /// Writes the records of a command moved to the background at its timeout, before that call's
    /// user record: its start as a task not in the background, the background tasks running with
    /// it, and its move (fixtures/background/bg-switch-auto-print.json, records 3, 8 and 9; the
    /// comparator writes the start when the command starts and its heartbeats in between, which
    /// Ryuzi does not write).
    fn moved(&self, began: &Background) {
        let task = &began.task.id;
        let run = self.run_id(task);
        let mut record = json!({"type":"system","subtype":"task_started","task_id":task,
            "run_id":run});
        record["tool_use_id"] = json!(began.call);
        record["description"] = json!(began.shell.description);
        record["is_backgrounded"] = json!(false);
        record["task_type"] = json!("local_bash");
        system(record, &self.session);
        self.moves(began);
    }

    /// Writes the records of the move of a task whose start is told: the background tasks
    /// running with it, then that it runs there.
    fn moves(&self, began: &Background) {
        let task = &began.task.id;
        let run = self.run_id(task);
        self.tasks_changed(&began.running, process::now_ms());
        let record = json!({"type":"system","subtype":"task_updated","task_id":task,
            "run_id":run,"patch":{"is_backgrounded":true}});
        system(record, &self.session);
    }

    /// Writes system/background_tasks_changed with the background tasks `running` at `now`
    /// whose start a task_started record told, including a foreground sub-agent's commands.
    fn tasks_changed(&self, running: &[tools::RunningShell], now: u64) {
        let began = self.began.borrow();
        let tasks: Vec<Value> = running
            .iter()
            .filter_map(|shell| {
                let began = began.iter().find(|began| began.task.id == shell.id)?;
                let mut task = json!({"task_id":shell.id,"run_id":self.run_id(&shell.id)});
                match &began.launched {
                    Some(launched) => {
                        task["task_type"] = json!("local_agent");
                        task["subagent_type"] = json!(launched.kind);
                    }
                    None => task["task_type"] = json!("local_bash"),
                }
                task["description"] = json!(shell.description);
                task["start_time"] = json!(now.saturating_sub(elapsed(shell)));
                if let Some(owner) = &began.owner {
                    task["parent_task_id"] = json!(owner);
                }
                Some(task)
            })
            .collect();
        let changed = json!({"type":"system","subtype":"background_tasks_changed","tasks":tasks});
        system(changed, &self.session);
    }

    /// The run ID the task records of background command `task` give it, the same in each.
    fn run_id(&self, task: &str) -> String {
        Self::task_run(&self.runs, task)
    }

    fn task_run(runs: &Mutex<Vec<(String, String)>>, task: &str) -> String {
        let mut runs = runs.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, run)) = runs.iter().find(|(known, _)| known == task) {
            return run.clone();
        }
        let run = run_id();
        runs.push((task.to_owned(), run.clone()));
        run
    }

    /// Writes the user record of a tool call's result, then what the tool reported and why
    /// it ran or did not. Keep MCP text blocks intact even on a text-only Provider path
    /// (fixtures/print/stream-json-thinking-and-tool.json, variant tool-then-text;
    /// interrupt-during-tool-call.json).
    #[expect(
        clippy::cognitive_complexity,
        reason = "The record's members depend on the report, the hook, MCP and whether a sub-agent made the call, and their order is part of stream-json."
    )]
    fn tool_result(
        &self,
        call: &ToolUse,
        result: &ToolResult,
        report: &Report,
        hook: Meta,
        subagent: Option<&agent::Subagent>,
    ) {
        let hook = reported(call, hook);
        if let Report::Ran {
            shell: Some(run), ..
        } = report
        {
            self.vcs_state_changed(call, run);
        }
        let mcp = call.name.starts_with("mcp__");
        let mut block = tool_result_json(result);
        if let Report::Mcp {
            record: Some(record),
            blocks: true,
            ..
        } = report
        {
            let mut value: Value = serde_json::from_str(&block).expect("serialized result");
            value["content"] = record.clone();
            block = value.to_string();
        }
        let message = object(&[("role", string("user")), ("content", format!("[{block}]"))]);
        let entry = |member: (&'static str, String)| {
            format!("[{}]", object(&[("id", string(&call.id)), member]))
        };
        let (used, meta) = match report {
            Report::Mcp { grant, record, .. } => (
                match record {
                    Some(record) => record.to_string(),
                    None => string(&result.content),
                },
                entry((
                    "permission_decision",
                    mcp::decision(Some(*grant)).to_string(),
                )),
            ),
            Report::Denied if mcp && matches!(hook, Meta::Ordinary) => {
                let denial = json!({
                    "type":"system", "subtype":"permission_denied", "tool_name":call.name,
                    "tool_use_id":call.id, "message":result.content,
                    "session_id":self.session, "uuid":uuid_v4()
                });
                write(&denial.to_string());
                (
                    string(&format!("Error: {}", result.content)),
                    json!([{"id":call.id,"non_execution_kind":"user-rejected",
                    "permission_decision":mcp::decision(None)}])
                    .to_string(),
                )
            }
            Report::Refused if mcp => {
                let text = result
                    .content
                    .strip_prefix("<tool_use_error>")
                    .and_then(|s| s.strip_suffix("</tool_use_error>"))
                    .unwrap_or(&result.content);
                (string(text), String::new())
            }
            // Only a call that ran has the configuration's acceptance, even when its input
            // failed validation. Without --json-schema this is an ordinary unknown tool.
            Report::Ran { .. } if call.name == structured_output::NAME => {
                let used = match result.outcome {
                    crate::domain::action::Outcome::Ran(_) => string(&result.content),
                    _ => string(&format!("Error: {}", result.content)),
                };
                let decision =
                    object(&[("decision", string("accept")), ("source", string("config"))]);
                (used, entry(("permission_decision", decision)))
            }
            Report::Ran { grant, shell, .. } => {
                let used = match shell {
                    // A command that failed or was ended at its timeout: its result's text, cut
                    // as that is (fixtures/background/bg-switch-long-output-print.json, long-stop).
                    Some(_)
                        if matches!(
                            result.outcome,
                            crate::domain::action::Outcome::Ran(Some(true))
                        ) =>
                    {
                        string(&format!("Error: {}", result.content))
                    }
                    Some(run) => {
                        bash::ran_record(call.text("command").unwrap_or_default(), run).to_string()
                    }
                    // A sub-agent that a failed request ended is an error
                    // (fixtures/background/failed-subagent-request.json, comparatorPrint), and
                    // so is a refused protocol message (team-shutdown-print.json, p-forms).
                    None if result.content.starts_with(agent::TERMINATED)
                        || call.name == messaging::SEND.name
                            && matches!(
                                result.outcome,
                                crate::domain::action::Outcome::Ran(Some(true))
                            ) =>
                    {
                        string(&format!("Error: {}", result.content))
                    }
                    // A queued send's is its answer with the flag: print mode says nothing was
                    // moved, so every queued send has it (send-message-delivery-print.json).
                    // One that resumed its recipient adds revivedAgentId, and one that ran it
                    // within itself has the report apart (agent-resume-print.json, p-nobg).
                    None if call.name == messaging::SEND.name => {
                        let handed = self.handed_back.borrow();
                        (handed.iter().find(|(sent, _)| *sent == call.id))
                            .map(|(_, record)| record.clone())
                            .or_else(|| messaging::sent_record(&result.content, false))
                            .map_or_else(|| string(&result.content), |used| used.to_string())
                    }
                    // A stop's result is its object, as the journal keeps it.
                    None if call.name == bash::STOP.name => {
                        bash::stop_record(&result.content, true)
                            .map_or_else(|| string(&result.content), |used| used.to_string())
                    }
                    // So is a start's (fixtures/background/background-task-read-print.json,
                    // bs-read-running, stdout taskRecords[2]), and a background sub-agent's
                    // launch, which names the Model the Turn's requests go to: the one that
                    // answered with the call, which a fallback or a Combo makes another than
                    // the run's.
                    None => match self.began.borrow().iter().find(|b| b.call == call.id) {
                        Some(began) => {
                            let answering = self.answering.borrow();
                            let model = match answering.as_str() {
                                "" => self.model.as_str(),
                                answering => answering,
                            };
                            tools::start_record(call, began, model, Entrypoint::Print).to_string()
                        }
                        None => string(&result.content),
                    },
                };
                // A monitor no rule of its own allows runs by Bash's decision for its command,
                // which the comparator reports as the configuration's `subcommandResults`.
                let decision = match grant {
                    Grant::Workspace if call.name == monitor::SPEC.name => {
                        accepted("config", "subcommandResults")
                    }
                    grant => decision(*grant),
                };
                // Its meta names the Provider's error as the remedy, without the details the
                // comparator adds, which Ryuzi has no source for.
                let meta = match agent::provider_error(&result.content) {
                    Some(message) if shell.is_none() => {
                        let remedy =
                            object(&[("kind", string("api_error")), ("message", string(message))]);
                        format!(
                            "[{}]",
                            object(&[
                                ("id", string(&call.id)),
                                ("remedy", remedy),
                                ("permission_decision", decision),
                            ])
                        )
                    }
                    _ => entry(("permission_decision", decision)),
                };
                (used, meta)
            }
            Report::Fetched { grant, .. } | Report::Searched { grant, .. } => (
                string(&result.content),
                entry(("permission_decision", decision(*grant))),
            ),
            // The tool's own check reports no reason type
            // (fixtures/background/worktree-tools-print.json, enter-named).
            Report::Worktree { grant, record } => {
                let decision = match grant {
                    Grant::Workspace => {
                        object(&[("decision", string("accept")), ("source", string("config"))])
                    }
                    grant => decision(*grant),
                };
                (record.to_string(), entry(("permission_decision", decision)))
            }
            // A Workflow launch reports its object, and so does a script that did not compile,
            // with the rule that let it run (fixtures/background/workflow-inline-print.json,
            // wf-quick and v-reserved, toolUseResults).
            Report::Workflow { grant, record } => {
                self.workflow_calls.borrow_mut().push(call.id.clone());
                (
                    record.to_string(),
                    entry(("permission_decision", decision(*grant))),
                )
            }
            // An input error is reported as it is, a refusal after "Error: ", neither with a
            // meta (name-space and already-and-switch; the Cron tools' refusals in
            // fixtures/background/cron-print.json, main; ScheduleWakeup's in
            // fixtures/background/wakeup-print.json, calls; Workflow's in
            // fixtures/background/workflow-paths-print.json, refused; SendMessage's in
            // fixtures/background/team-shutdown-print.json, p-forms).
            Report::Refused
                if tools::worktree::is_tool(&call.name)
                    || tools::cron::is_tool(&call.name)
                    || call.name == tools::wakeup::NAME
                    || call.name == tools::workflow::SPEC.name
                    || call.name == messaging::SEND.name =>
            {
                let text = result
                    .content
                    .strip_prefix("<tool_use_error>")
                    .and_then(|s| s.strip_suffix("</tool_use_error>"))
                    .unwrap_or(&result.content);
                // A refusal for want of the tool says "Error: " itself.
                let used =
                    match text.starts_with("InputValidationError") || text.starts_with("Error: ") {
                        true => text.to_owned(),
                        false => format!("Error: {text}"),
                    };
                (string(&used), String::new())
            }
            // Print mode asks nobody, so a call is never declined there.
            Report::Rejected | Report::Declined => (
                string("User rejected tool use"),
                entry(("non_execution_kind", string("user-rejected"))),
            ),
            Report::Denied | Report::RedirectionDenied(_) => (
                string(&format!("Error: {}", result.content)),
                entry(("non_execution_kind", string("permission-denied"))),
            ),
            Report::Refused => (
                string(&format!("Error: {}", result.content)),
                entry(("non_execution_kind", string("tool-error"))),
            ),
        };
        let meta = match (hook, report) {
            (
                Meta::Allowed { changed },
                Report::Ran { .. }
                | Report::Fetched { .. }
                | Report::Searched { .. }
                | Report::Mcp { .. },
            ) => {
                let mut entry = json!({"id":call.id});
                if changed {
                    entry["input_changed"] = json!(true);
                }
                entry["permission_decision"] =
                    json!({"decision":"accept","source":"hook","reason_type":"hook"});
                json!([entry]).to_string()
            }
            (
                Meta::Checked,
                Report::Ran {
                    grant: rule @ Grant::Rule(_),
                    ..
                },
            ) => entry(("permission_decision", decision(*rule))),
            (kind, Report::Denied | Report::RedirectionDenied(_))
                if !matches!(kind, Meta::Ordinary) =>
            {
                denial_meta(&self.session, call, result, kind)
            }
            _ => meta,
        };
        let mut members = vec![
            ("type", string("user")),
            ("message", message),
            ("parent_tool_use_id", "null".to_owned()),
            ("session_id", string(&self.session)),
            ("uuid", string(&uuid_v4())),
            ("timestamp", string(&now())),
        ];
        // A sub-agent's result has no tool_use_result
        // (fixtures/print/forward-subagent-text.json, forwarded-tool).
        if subagent.is_none() {
            members.push(("tool_use_result", used));
        }
        if !meta.is_empty() {
            members.push(("tool_result_meta", meta));
        }
        write(&tagged(members, subagent));
    }

    /// Writes the user record of a foreground sub-agent's prompt, whose records follow until its
    /// Agent call is answered (fixtures/print/forward-subagent-text.json: with the option and
    /// without it).
    fn agent_started(&self, started: agent::Subagent) {
        let content = object(&[("type", string("text")), ("text", string(&started.prompt))]);
        let message = object(&[
            ("role", string("user")),
            ("content", format!("[{content}]")),
        ]);
        let members = vec![
            ("type", string("user")),
            ("message", message),
            ("parent_tool_use_id", "null".to_owned()),
            ("session_id", string(&self.session)),
            ("uuid", string(&uuid_v4())),
            ("timestamp", string(&now())),
        ];
        write(&tagged(members, Some(&started)));
        *self.agent.borrow_mut() = Some(started);
    }

    /// Writes system/vcs_state_changed for each change the Bash call `call` made to a Git
    /// repository, as `run` printed it, before the call's user record
    /// (fixtures/print/stream-json-session-state-records.json, the shell cases). The comparator
    /// names the folder the command ran in; Ryuzi's Bash runs in the run's working folder.
    fn vcs_state_changed(&self, call: &ToolUse, run: &ShellRun) {
        let command = call.text("command").unwrap_or_default();
        for change in vcs::changes(command, &run.held(), run.code) {
            let mut record =
                json!({"type":"system","subtype":"vcs_state_changed","kind":change.kind});
            if let Some(branch) = change.branch {
                record["branch"] = json!(branch);
            }
            record["cwd"] = json!(self.cwd);
            system(record, &self.session);
        }
    }

    /// Writes the user record of an interruption, `text`: after an interrupted tool call, or
    /// before any reply content.
    fn interruption(&self, text: &str) {
        let content = object(&[("type", string("text")), ("text", string(text))]);
        let message = object(&[
            ("role", string("user")),
            ("content", format!("[{content}]")),
        ]);
        write(&object(&[
            ("type", string("user")),
            ("message", message),
            ("parent_tool_use_id", "null".to_owned()),
            ("session_id", string(&self.session)),
            ("uuid", string(&uuid_v4())),
            ("timestamp", string(&now())),
        ]));
    }

    /// With partial messages, writes the stream_event record of a stream's event as the Provider
    /// sent it: message_start's with the time to it and the thinking display, a thinking block's
    /// start and thinking deltas with the thinking display, each with the message's ID
    /// (fixtures/print/stream-json-partial-messages.json and
    /// stream-json-partial-thinking-and-tool.json).
    fn streamed(&self, streamed: &Streamed) {
        if !self.partial {
            return;
        }
        let event = &streamed.event;
        let mut streaming = self.streaming.borrow_mut();
        streaming.follow(event);
        if event["type"] == "message_start" {
            self.begun.borrow_mut().push(streaming.message.clone());
        }
        let display = || ("thinking_display", string("updates"));
        let extra = match event["type"].as_str() {
            Some("message_start") => vec![
                ("ttft_ms", streamed.after.as_millis().to_string()),
                display(),
            ],
            Some("content_block_start") if event["content_block"]["type"] == "thinking" => {
                vec![display()]
            }
            Some("content_block_delta") if event["delta"]["type"] == "thinking_delta" => {
                vec![display()]
            }
            _ => vec![],
        };
        self.stream_event(event.to_string(), extra, &streaming.message, None);
    }

    /// With partial messages, closes the stream the user interrupted as the comparator does: after
    /// the interruption's user record, content_block_stop for the open block, a message_delta
    /// with no stop reason and the usage so far, and message_stop with the blocks it abandoned
    /// (fixtures/print/stream-json-partial-interrupt.json, after-text-delta). A stream that did
    /// not start, or that stopped, has none.
    fn abandoned(&self) {
        let streaming = std::mem::take(&mut *self.streaming.borrow_mut());
        if !self.partial || !streaming.open_message {
            return;
        }
        let message = &streaming.message;
        if let Some(index) = streaming.open_block {
            let stop = object(&[
                ("type", string("content_block_stop")),
                ("index", index.to_string()),
            ]);
            self.stream_event(stop, vec![], message, None);
        }
        let counts = &streaming.counts;
        let null = || "null".to_owned();
        let usage = object(&[
            (
                "output_tokens_details",
                object(&[("thinking_tokens", counts.thinking.to_string())]),
            ),
            (
                "cache_creation_input_tokens",
                counts.cache_creation.to_string(),
            ),
            ("cache_read_input_tokens", counts.cache_read.to_string()),
            ("input_tokens", counts.input.to_string()),
            ("iterations", "[]".to_owned()),
            ("output_tokens", counts.output.to_string()),
            (
                "server_tool_use",
                object(&[
                    ("web_search_requests", counts.web_search.to_string()),
                    ("web_fetch_requests", counts.web_fetch.to_string()),
                ]),
            ),
            ("fallback_credit", null()),
        ]);
        let delta = object(&[
            ("type", string("message_delta")),
            ("context_management", null()),
            (
                "delta",
                object(&[
                    ("container", null()),
                    ("stop_details", null()),
                    ("stop_reason", null()),
                    ("stop_sequence", null()),
                ]),
            ),
            ("usage", usage),
        ]);
        self.stream_event(delta, vec![], message, None);
        let abandoned = object(&[
            ("api_message_id", string(message)),
            ("from_block_index", streaming.blocks.to_string()),
        ]);
        let stop = object(&[("type", string("message_stop"))]);
        self.stream_event(stop, vec![], message, Some(abandoned));
    }

    /// With partial messages, adds the IDs of the messages the Turn's streams began, in order,
    /// to the Turn's result `members`, after its uuid
    /// (fixtures/print/stream-json-partial-messages.json and stream-json-partial-interrupt.json:
    /// none before the first event).
    fn begun_messages(&self, members: &mut Vec<(&'static str, String)>) {
        let begun = std::mem::take(&mut *self.begun.borrow_mut());
        if !self.partial {
            return;
        }
        let at = members.iter().position(|(name, _)| *name == "uuid");
        let at = at.map_or(members.len(), |at| at + 1);
        members.insert(at, ("begun_message_ids", json!(begun).to_string()));
    }

    /// Writes a stream_event record of `event`, with `extra` members before the ID of the message
    /// it belongs to, and the blocks a closed stream abandoned after it.
    fn stream_event(
        &self,
        event: String,
        extra: Vec<(&'static str, String)>,
        message: &str,
        abandoned: Option<String>,
    ) {
        let mut members = vec![
            ("type", string("stream_event")),
            ("event", event),
            ("session_id", string(&self.session)),
            ("parent_tool_use_id", "null".to_owned()),
            ("uuid", string(&uuid_v4())),
        ];
        members.extend(extra);
        members.push(("api_message_id", string(message)));
        members.extend(abandoned.map(|blocks| ("abandoned_blocks", blocks)));
        write(&object(&members));
    }

    /// Writes system/thinking_tokens with the thinking block's estimate so far and its change.
    fn thinking_tokens(&self, count: Count) {
        write(&object(&[
            ("type", string("system")),
            ("subtype", string("thinking_tokens")),
            ("estimated_tokens", count.estimate.to_string()),
            ("estimated_tokens_delta", count.delta.to_string()),
            ("session_id", string(&self.session)),
            ("uuid", string(&uuid_v4())),
        ]));
    }

    /// Writes the user record of the text that follows up a reply with no visible output
    /// ([`synthetic`]).
    fn follow_up(&self, text: &str) {
        synthetic(cli::OutputFormat::StreamJson, &self.session, text);
    }

    /// Writes the assistant record of a completed block; a text block with nothing but whitespace
    /// has none (fixtures/print/no-content-block-follow-up.json, whitespace-only-text-sj).
    /// request_id is there only when the response named its request, as on the comparator.
    fn part(&self, part: &Part, aborted: bool, subagent: Option<&agent::Subagent>) {
        if subagent.is_none() {
            part.model.clone_into(&mut self.answering.borrow_mut());
        }
        let (content, extra) = match &part.block {
            Block::Text(text) if is_blank(text) => return,
            Block::Text(text) => (
                object(&[("type", string("text")), ("text", string(text))]),
                vec![],
            ),
            Block::Thinking {
                thinking: text,
                signature,
                duration,
            } => (
                object(&[
                    ("type", string("thinking")),
                    ("thinking", string(text)),
                    ("signature", string(signature)),
                ]),
                vec![
                    ("thinking_duration_ms", duration.as_millis().to_string()),
                    ("thinking_display", string("updates")),
                ],
            ),
            Block::ToolUse(call) => (
                object(&[
                    ("type", string("tool_use")),
                    ("id", string(&call.id)),
                    ("name", string(&call.name)),
                    ("input", observed_input(call).to_string()),
                ]),
                vec![],
            ),
        };
        let usage = &part.usage;
        let null = || "null".to_owned();
        // The comparator copies message_start's usage object as the Provider sent it.
        let usage = part.started_usage.clone().unwrap_or_else(|| {
            object(&[
                ("input_tokens", usage.input_tokens.to_string()),
                (
                    "cache_creation_input_tokens",
                    usage.cache_creation_input_tokens.to_string(),
                ),
                (
                    "cache_read_input_tokens",
                    usage.cache_read_input_tokens.to_string(),
                ),
                ("output_tokens", usage.output_tokens.to_string()),
            ])
        });
        let message = object(&[
            ("id", string(&part.message_id)),
            ("type", string("message")),
            ("role", string("assistant")),
            ("model", string(&part.model)),
            ("content", format!("[{content}]")),
            ("stop_reason", null()),
            ("stop_sequence", null()),
            ("usage", usage),
            ("context_management", null()),
        ]);
        let mut members = vec![
            ("type", string("assistant")),
            ("message", message),
            ("parent_tool_use_id", null()),
            ("session_id", string(&self.session)),
            ("uuid", string(&uuid_v4())),
            ("timestamp", string(&now())),
        ];
        if let Some(id) = &part.request_id {
            members.push(("request_id", string(id)));
        }
        if aborted {
            members.push(("aborted", "true".into()));
        }
        if let Block::ToolUse(call) = &part.block {
            if call.name.starts_with("mcp__") {
                let tool = self
                    .mcp_tools
                    .iter()
                    .find(|(name, _, _)| name == &call.name);
                let name = tool.map_or_else(
                    || call.name.rsplit("__").next().unwrap_or_default(),
                    |(_, _, name)| name.as_str(),
                );
                let mut chars = name.chars();
                let display = chars.next().map_or_else(String::new, |first| {
                    format!("{}{}", first.to_uppercase(), chars.as_str())
                });
                let mut meta = json!({"id":call.id,"display_name":display});
                if let Some((_, server, name)) = tool {
                    meta["server_display_name"] = json!(server);
                    meta["tool_name"] = json!(name);
                }
                members.push(("tool_use_meta", json!([meta]).to_string()));
            }
        }
        // A sub-agent's thinking record has no thinking duration or display
        // (fixtures/print/forward-subagent-text.json, forwarded).
        if subagent.is_none() {
            members.extend(extra);
        }
        write(&tagged(members, subagent));
    }

    /// Writes system/api_retry before a wait: the retry's number, the most retries, the time left
    /// and the failure it follows, by its status and the comparator's category for it
    /// (fixtures/print/retry-before-stream.json).
    fn api_retry(&self, retrying: &Retrying) {
        let (status, category) = match &retrying.error {
            TurnError::Answered(answer) => (
                answer.status.to_string(),
                match answer.status {
                    529 => "overloaded",
                    429 => "rate_limit",
                    401 => "authentication_failed",
                    500.. => "server_error",
                    _ => "unknown",
                },
            ),
            _ => ("null".to_owned(), "unknown"),
        };
        write(&object(&[
            ("type", string("system")),
            ("subtype", string("api_retry")),
            ("attempt", retrying.attempt.to_string()),
            ("max_retries", retrying.max_retries.to_string()),
            ("retry_delay_ms", retrying.delay.as_millis().to_string()),
            ("error_status", status),
            ("error", string(category)),
            ("session_id", string(&self.session)),
            ("uuid", string(&uuid_v4())),
            ("written_at", string(&now())),
        ]));
    }

    /// Writes system/model_fallback as the Turn's first request goes to the `fallback` Model
    /// after the `original` Model was overloaded
    /// (fixtures/print/stream-json-model-change-records.json). The comparator names both Models
    /// by its own catalog's display names and adds their context windows; Ryuzi has no built-in
    /// model list (ADR 0001), so the notice names their IDs.
    fn model_fallback(&self, original: &str, fallback: &str) {
        write(&object(&[
            ("type", string("system")),
            ("subtype", string("model_fallback")),
            ("uuid", string(&uuid_v4())),
            ("trigger", string("overloaded")),
            ("original_model", string(original)),
            ("fallback_model", string(fallback)),
            (
                "content",
                string(&format!(
                    "Switched to {fallback} due to high demand for {original}"
                )),
            ),
            ("session_id", string(&self.session)),
            ("written_at", string(&now())),
        ]));
    }

    /// Writes the helper Model's summary of the batch of calls `ids`
    /// (fixtures/print/stream-json-tool-use-summary.json).
    fn tool_use_summary(&self, summary: &str, ids: &[String]) {
        write(&object(&[
            ("type", string("tool_use_summary")),
            ("summary", string(summary)),
            ("preceding_tool_use_ids", json!(ids).to_string()),
            ("uuid", string(&uuid_v4())),
            ("session_id", string(&self.session)),
            ("written_at", string(&now())),
        ]));
    }

    /// Writes the records of the ends taken up by now that no record told yet
    /// ([`Actions::ended_now`]), as the last records before a Turn's result.
    fn ended_now<E: Effects>(&self, actions: &mut Actions<E>) {
        for ended in actions.ended_now() {
            self.ended(&ended);
        }
    }

    /// Writes the records of a Turn that failed before any response content: the synthetic
    /// assistant record with the comparator's message, the records of the ends taken up by then,
    /// the results held back, and the error result, with the `origin` of a notification Turn;
    /// the run fails.
    fn failed<E: Effects>(
        &mut self,
        error: &TurnError,
        started: Instant,
        (actions, prices): (&mut Actions<E>, &dyn Priced),
        origin: Option<String>,
    ) -> ExitCode {
        self.begun.borrow_mut().clear();
        self.synthetic(error);
        self.ended_now(actions);
        self.release(prices, &actions.agents.stats);
        let mut members = Failure::new(error, started).result(&self.session, self.results);
        with_origin(&mut members, origin);
        members.extend([
            ("model_usage_since_last_result", "{}".to_owned()),
            ("written_at", string(&now())),
        ]);
        write(&object(&members));
        self.results += 1;
        ExitCode::FAILURE
    }

    /// Writes the interruption, any closing stream events and the error result. The result's
    /// usage stays empty even when Model counts include the aborted block
    /// (fixtures/print/stream-json-partial-interrupt.json).
    fn interrupted<E: Effects>(
        &mut self,
        started: Instant,
        (actions, prices): (&mut Actions<E>, &dyn Priced),
        origin: Option<String>,
    ) -> ExitCode {
        self.interruption(INTERRUPTED);
        self.abandoned();
        self.ended_now(actions);
        self.release(prices, &actions.agents.stats);
        let zero = || "0".to_owned();
        let diagnostic = "[ede_diagnostic] result_type=user last_content_type=n/a stop_reason=null";
        let models = if self.partial {
            by_model(&self.totals, prices)
        } else {
            "{}".to_owned()
        };
        let mut members = vec![
            ("duration_api_ms", zero()),
            ("stop_reason", "null".to_owned()),
            ("session_id", string(&self.session)),
            ("total_cost_usd", zero()),
            ("usage", failure_usage()),
            ("modelUsage", models),
            ("permission_denials", "[]".to_owned()),
            ("terminal_reason", string("aborted_streaming")),
            ("fast_mode_state", string("off")),
            ("fast_mode_disabled_reason", string("sdk_opt_in_required")),
            ("subagent_stats", subagent_stats(&Default::default())),
            ("safety_stops", zero()),
            ("is_error", "true".to_owned()),
            ("num_turns", "2".to_owned()),
            ("subtype", string("error_during_execution")),
            ("errors", format!("[{}]", string(diagnostic))),
            ("type", string("result")),
            ("duration_ms", ms(started, Instant::now())),
            ("uuid", string(&uuid_v4())),
            ("queued_turn_count", zero()),
            ("result_index", self.results.to_string()),
        ];
        self.begun_messages(&mut members);
        with_origin(&mut members, origin);
        self.write_result(members, prices);
        self.results += 1;
        ExitCode::SUCCESS
    }

    /// The comparator's synthetic assistant record for a Turn that failed: its message as the
    /// text, the comparator's category for the failure, and for an error status the request's ID
    /// and the status and error type, or for a connection that failed `connection_failed`
    /// (fixtures/print/invalid-key-401.json, rate-limit-429.json, x-should-retry.json and
    /// connection-error-before-response.json).
    fn synthetic(&self, error: &TurnError) {
        let answer = match error {
            TurnError::Answered(answer) | TurnError::Overloaded(answer) => Some(answer),
            _ => None,
        };
        let category = match answer.map(|answer| answer.status) {
            Some(403) if answer.is_some_and(|a| a.message.is_empty()) => "authentication_failed",
            None | Some(500..) => "server_error",
            Some(429) => "rate_limit",
            Some(401) => "authentication_failed",
            Some(_) => "unknown",
        };
        let mut tail = Vec::new();
        match answer {
            Some(answer) => {
                if let Some(id) = &answer.request_id {
                    tail.push(("request_id", string(id)));
                }
                tail.extend([
                    ("is_api_error_message", "true".to_owned()),
                    ("api_error_status", answer.status.to_string()),
                    (
                        "api_error_type",
                        answer.kind.as_deref().map_or("null".to_owned(), string),
                    ),
                ]);
            }
            None => tail.extend([
                ("is_api_error_message", "true".to_owned()),
                ("api_error", string("connection_failed")),
            ]),
        }
        let text = failure::reason(error);
        synthetic_error(&self.session, (&text, Some(category)), tail);
    }
}

/// Writes the comparator's synthetic assistant record for a Turn that failed in `session`: the
/// message `text`, its category if it has one, and `tail`, the members that name the failure.
fn synthetic_error(
    session: &str,
    (text, category): (&str, Option<&str>),
    tail: Vec<(&str, String)>,
) {
    let mut members = synthetic_reply(session, text, ("stop_sequence", string("")));
    members.push(("timestamp", string(&now())));
    members.extend(category.map(|category| ("error", string(category))));
    members.extend(tail);
    write(&object(&members));
}

/// The comparator's assistant record of `text` that no Model wrote, in `session`, up to its
/// timestamp: it ends for the reason and the stop sequence `stop`.
fn synthetic_reply(
    session: &str,
    text: &str,
    (reason, sequence): (&str, String),
) -> Vec<(&'static str, String)> {
    let zeros = r#"{"web_search_requests":0,"web_fetch_requests":0}"#;
    let cache = r#"{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0}"#;
    let usage = format!(
        r#"{{"output_tokens_details":null,"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"server_tool_use":{zeros},"service_tier":null,"cache_creation":{cache},"inference_geo":null,"iterations":null,"speed":null,"fallback_credit":null}}"#
    );
    let content = format!(r#"[{{"type":"text","text":{}}}]"#, string(text));
    let message = object(&[
        ("diagnostics", "null".to_owned()),
        ("id", string(&uuid_v4())),
        ("container", "null".to_owned()),
        ("model", string("<synthetic>")),
        ("role", string("assistant")),
        ("stop_details", "null".to_owned()),
        ("stop_reason", string(reason)),
        ("stop_sequence", sequence),
        ("type", string("message")),
        ("usage", usage),
        ("content", content),
        ("context_management", "null".to_owned()),
    ]);
    vec![
        ("type", string("assistant")),
        ("message", message),
        ("parent_tool_use_id", "null".to_owned()),
        ("session_id", string(session)),
        ("uuid", string(&uuid_v4())),
    ]
}

/// Answers a prompt that is a command of the shell alone with `answer`: as an assistant record
/// that says why in stream-json, after its system/init, and as the result in both JSON formats
/// (fixtures/terminal/statusline-setup-120x40.json, print and print-json).
pub(super) fn unavailable(stream: bool, session: &str, started: Instant, answer: &str) {
    let mut result = unasked(session, started, answer);
    if stream {
        let mut members = synthetic_reply(session, answer, ("end_turn", "null".to_owned()));
        let source = format!("<local-command-stdout>{answer}</local-command-stdout>");
        let source = ("local_command_source", string(&source));
        members.insert(members.len() - 2, source);
        let kind = object(&[("kind", string("unavailable_headless"))]);
        members.extend([
            ("timestamp", string(&now())),
            ("local_command_outcome", kind),
        ]);
        write(&object(&members));
        result.extend([
            ("model_usage_since_last_result", "{}".to_owned()),
            ("written_at", string(&now())),
        ]);
    }
    write(&object(&result));
}

/// Answers a prompt that was not sent because no credential reaches the one Provider listing its
/// Model, in json or stream-json output: `message` is the line text output writes for it, as the
/// synthetic assistant record's text in stream-json and as the result's in both, which name the
/// missing credential with `api_error` and no status; the run fails
/// (fixtures/print/no-key-json-and-stream-json.json). Stream-json's system/init comes first.
pub(super) fn not_logged_in(
    output: cli::OutputFormat,
    session: &str,
    started: Instant,
    message: &str,
) -> ExitCode {
    let kind = vec![
        ("api_error_status", "null".to_owned()),
        ("api_error", string("no_credential")),
    ];
    let mut members = error_result(session, 0, started, (kind, message));
    if output == cli::OutputFormat::StreamJson {
        let tail = vec![
            ("is_api_error_message", "true".to_owned()),
            ("api_error", string("no_credential")),
        ];
        synthetic_error(session, (message, Some("authentication_failed")), tail);
        members.extend([
            ("model_usage_since_last_result", "{}".to_owned()),
            ("written_at", string(&now())),
        ]);
    }
    write(&object(&members));
    ExitCode::FAILURE
}

/// The usage `totals` by answering Model, in order of first use, priced as the Session's `prices`
/// price it.
fn by_model(totals: &[(ModelRef, Usage)], prices: &dyn Priced) -> String {
    let entries: Vec<_> = totals
        .iter()
        .map(|(model, total)| {
            (
                model.id.as_str(),
                model_counts(
                    &model.id,
                    &model.provider,
                    total,
                    prices.cost(&model.provider, &model.id, total),
                ),
            )
        })
        .collect();
    object(&entries)
}

/// Gives the error result `members` of a notification Turn that failed or was interrupted its
/// `origin`, after fast_mode_disabled_reason. No recording shows such a Turn: the form follows
/// Ryuzi's other results of a notification Turn (a point to measure).
/// The JSON object of a record's `members`; a foreground sub-agent's record names its Agent call
/// as the parent, its ID after it, and its type and the call's description last
/// (fixtures/print/forward-subagent-text.json).
fn tagged(mut members: Vec<(&'static str, String)>, subagent: Option<&agent::Subagent>) -> String {
    if let Some(agent) = subagent {
        let parent = members
            .iter()
            .position(|(name, _)| *name == "parent_tool_use_id")
            .expect("a conversation record");
        members[parent].1 = string(&agent.call);
        members.insert(parent + 1, ("agent_id", string(&agent.id)));
        members.push(("subagent_type", string(&agent.kind)));
        members.push(("task_description", string(&agent.description)));
    }
    object(&members)
}

fn with_origin(members: &mut Vec<(&'static str, String)>, origin: Option<String>) {
    let Some(origin) = origin else {
        return;
    };
    let at = members
        .iter()
        .position(|(name, _)| *name == "fast_mode_disabled_reason")
        .map_or(members.len(), |at| at + 1);
    members.insert(at, ("origin", origin));
}

/// The permission decision of a call that ran: an allow rule from a settings file is the user's
/// lasting decision, as the comparator reports one from the user file
/// (fixtures/print/stream-json-thinking-and-tool.json); a rule from the command line reports
/// the configuration's rule (fixtures/context/tool-input-key-order-print.json and
/// fixtures/extensions/tool-use-hooks-print.json); a Session grant is temporary; the mode or
/// the workspace is the configuration's, and so is the leave to change a saved workflow script,
/// for a reason of its own (fixtures/background/workflow-paths-print.json, own).
fn decision(grant: Grant) -> String {
    let (source, reason) = match grant {
        Grant::Rule(Source::User | Source::Project | Source::Local) => ("user_permanent", "rule"),
        Grant::Rule(Source::CliArg | Source::Command) => ("config", "rule"),
        Grant::Rule(Source::Session) => ("user_temporary", "rule"),
        Grant::Mode | Grant::PlanFile | Grant::Workspace => ("config", "mode"),
        Grant::SavedScript => ("config", "other"),
    };
    accepted(source, reason)
}

/// The permission decision of a call that ran, allowed by `source` for a reason of the type
/// `reason`.
fn accepted(source: &str, reason: &str) -> String {
    object(&[
        ("decision", string("accept")),
        ("source", string(source)),
        ("reason_type", string(reason)),
    ])
}

/// What partial messages keep of the message being streamed, to close it if the user interrupts
/// it: its ID, whether it started and has not stopped, how many blocks started, the block that is
/// open, and its usage so far.
#[derive(Default)]
struct Streaming {
    message: String,
    open_message: bool,
    blocks: u64,
    open_block: Option<u64>,
    counts: Counts,
}

/// The counts of a streamed message's usage: message_start's, each replaced by a message_delta
/// that reports it.
#[derive(Default)]
struct Counts {
    input: u64,
    cache_creation: u64,
    cache_read: u64,
    output: u64,
    thinking: u64,
    web_search: u64,
    web_fetch: u64,
}

impl Streaming {
    fn follow(&mut self, event: &Value) {
        match event["type"].as_str() {
            Some("message_start") => {
                let message = &event["message"];
                *self = Streaming {
                    message: message["id"].as_str().unwrap_or_default().to_owned(),
                    open_message: true,
                    ..Streaming::default()
                };
                self.counts.take(&message["usage"]);
            }
            Some("content_block_start") => {
                self.blocks += 1;
                self.open_block = event["index"].as_u64();
            }
            Some("content_block_stop") => self.open_block = None,
            Some("message_delta") => self.counts.take(&event["usage"]),
            Some("message_stop") => self.open_message = false,
            _ => {}
        }
    }
}

impl Counts {
    fn take(&mut self, usage: &Value) {
        let tools = &usage["server_tool_use"];
        for (count, value) in [
            (&mut self.input, &usage["input_tokens"]),
            (
                &mut self.cache_creation,
                &usage["cache_creation_input_tokens"],
            ),
            (&mut self.cache_read, &usage["cache_read_input_tokens"]),
            (&mut self.output, &usage["output_tokens"]),
            (
                &mut self.thinking,
                &usage["output_tokens_details"]["thinking_tokens"],
            ),
            (&mut self.web_search, &tools["web_search_requests"]),
            (&mut self.web_fetch, &tools["web_fetch_requests"]),
        ] {
            if let Some(value) = value.as_u64() {
                *count = value;
            }
        }
    }
}

/// A thinking estimate system/thinking_tokens reports: the block's tokens so far, and how many
/// the event that changed it added. They are JSON numbers, as a carried estimate may be any
/// (fixtures/print/stream-json-thinking-tokens-and-signatures.json: 7.5, then 8.5), and are
/// written as the comparator writes numbers: 7.0 as 7.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Count {
    estimate: f64,
    delta: f64,
}

/// The comparator's thinking estimate after `event`, from the current block's `estimate` before
/// it, and the count to report if the event changed it. Each block starts from zero. A thinking
/// delta adds the estimate it carries, or else the ceiling of its UTF-16 length over four; an
/// empty one adds nothing. Once a block has an estimate, a signature delta raises it to the
/// ceiling of three quarters of its length, rounded, over four, when that is more.
fn estimate(estimate: f64, event: &Event) -> (f64, Option<Count>) {
    let utf16 = |text: &str| text.encode_utf16().count() as u64;
    match event {
        Event::BlockStart => (0.0, None),
        Event::Thinking {
            estimated_tokens: Some(delta),
            ..
        } => counted(estimate + delta, *delta),
        Event::Thinking { text, .. } if !text.is_empty() => {
            let delta = utf16(text).div_ceil(4) as f64;
            counted(estimate + delta, delta)
        }
        Event::Signature(signature) if estimate > 0.0 => {
            // Three quarters of the length, rounded half up.
            let tokens = ((utf16(signature) * 3 + 2) / 4).div_ceil(4) as f64;
            match tokens > estimate {
                true => counted(tokens, tokens - estimate),
                false => (estimate, None),
            }
        }
        _ => (estimate, None),
    }
}

fn counted(estimate: f64, delta: f64) -> (f64, Option<Count>) {
    (estimate, Some(Count { estimate, delta }))
}

/// Startup fails before system/init or any Turn (print/session-open-refusals.json); only a
/// Session that is not there has a `reason` (background/worktree-resume-print.json, print-plain).
pub(super) fn failed_resume(id: &str, message: &str, reason: Option<&str>) {
    let mut members = vec![
        ("type", string("result")),
        ("subtype", string("error_during_execution")),
        ("duration_ms", "0".into()),
        ("duration_api_ms", "0".into()),
        ("is_error", "true".into()),
        ("num_turns", "0".into()),
        ("stop_reason", "null".into()),
        ("session_id", string(id)),
        ("total_cost_usd", "0".into()),
        ("usage", failure_usage()),
        ("modelUsage", "{}".into()),
        ("permission_denials", "[]".into()),
        ("uuid", string(&uuid_v4())),
        ("errors", format!("[{}]", string(message))),
    ];
    members.extend(reason.map(|reason| ("startup_failure_reason", string(reason))));
    members.push(("result_index", "0".into()));
    write(&object(&members));
}

/// What a sub-agent's tool use does, as its task_progress record describes it: the measured
/// forms for Read and Write, with their file's name, and Bash, with its description or else its
/// command; the tool's name for any other, which no recording shows
/// (fixtures/background/task-records-print.json, task_progress description).
fn activity(call: &ToolUse) -> String {
    let file = || {
        let path = call.text("file_path").unwrap_or_default();
        let name = std::path::Path::new(path).file_name();
        name.map_or(path.into(), |name| name.to_string_lossy().into_owned())
    };
    match call.name.as_str() {
        "Read" => format!("Reading {}", file()),
        "Write" => format!("Writing {}", file()),
        "Bash" => {
            let described = call.text("description").filter(|text| !text.is_empty());
            let shown = described
                .or_else(|| call.text("command"))
                .unwrap_or_default();
            format!("Running {shown}")
        }
        name => name.to_owned(),
    }
}

/// The milliseconds since the background command `shell` started.
fn elapsed(shell: &tools::RunningShell) -> u64 {
    shell.started.elapsed().as_millis() as u64
}

/// An end as the records tell it apart: its task's ID and, for a sub-agent, the call, the prompt
/// and the end of the run that ended.
type ToldEnd = (
    String,
    Option<(String, String, Option<Result<agent::Final, String>>)>,
);

/// [`ToldEnd`] of `ended`. A message resumes a sub-agent under the same ID, so each run has an
/// end of its own; an end a Turn took up comes again with the notification Turn that delivers it,
/// after the run it went on with began, and is told once (agent-resume-print.json, p-two).
fn told_end(ended: &Background) -> ToldEnd {
    let run = (ended.launched.as_ref()).map(|launched| {
        (
            ended.call.clone(),
            launched.prompt.clone(),
            launched.end.clone(),
        )
    });
    (ended.task.id.clone(), run)
}

/// Which system/session_state_changed records a run writes: none, each state, or each state
/// with `sdk_host_only` when only the host reads them (chunk-3c7cc3zk.js offset 9855). The
/// comparator's variables are named after Ryuzi (ADR 0004); a set variable is one that is not
/// empty, and the first wins when both are set
/// (fixtures/print/stream-json-session-state-records.json, the switch cases).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StateEvents {
    Off,
    Emit,
    HostOnly,
}

impl StateEvents {
    /// The records the variables `var` gives set ask for.
    pub(super) fn from(var: impl Fn(&str) -> Option<OsString>) -> StateEvents {
        let set = |name| var(name).is_some_and(|value| !value.is_empty());
        if set("RYUZI_EMIT_SESSION_STATE_EVENTS") {
            StateEvents::Emit
        } else if set("RYUZI_SDK_READS_SESSION_STATE") {
            StateEvents::HostOnly
        } else {
            StateEvents::Off
        }
    }

    /// Writes that the Session `session` is now in `state`: `running` before system/init, `idle`
    /// after the run's last result.
    pub(super) fn write(self, session: &str, state: &str) {
        let mut record = json!({"type":"system","subtype":"session_state_changed","state":state});
        match self {
            StateEvents::Off => return,
            StateEvents::Emit => {}
            StateEvents::HostOnly => record["sdk_host_only"] = json!(true),
        }
        system(record, session);
    }
}

/// Writes system/session_title_changed for the Session `session` titled `title`, the run's first
/// record (fixtures/print/stream-json-session-state-records.json, the name cases).
pub(super) fn session_title_changed(session: &str, title: &str) {
    let record = json!({"type":"system","subtype":"session_title_changed","title":title});
    system(record, session);
}

/// Whether a run writes system/plugin_install: `RYUZI_SYNC_PLUGIN_INSTALL` is truthy and the run
/// is not in simple mode (`RYUZI_SIMPLE`) (fixtures/print/stream-json-plugin-install.json, the
/// sync, sync-zero, sync-simple and sync-simple-zero cases).
pub(super) fn installs_plugins(var: impl Fn(&str) -> Option<String>) -> bool {
    debug::truthy(var("RYUZI_SYNC_PLUGIN_INSTALL")) && !simple(&var)
}

/// Whether the run is in simple mode: `RYUZI_SIMPLE` is `1`, `true`, `yes` or `on`
/// (fixtures/print/stream-json-ui-invalidate.json, the simple cases and their controls).
pub(super) fn simple(var: impl Fn(&str) -> Option<String>) -> bool {
    debug::truthy(var("RYUZI_SIMPLE"))
}

/// Writes system/ui_invalidate with event `ui.render` for the Session `session`: with the hooks
/// off, in simple mode, by disableAllHooks or in safe mode, once, just before the run's first
/// system/init, with no plugin UI host (fixtures/print/stream-json-ui-invalidate.json;
/// fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json, cases 0 to 3;
/// fixtures/settings/safe-mode-print.json, everything).
pub(super) fn ui_invalidate(session: &str) {
    let record = json!({"type":"system","subtype":"ui_invalidate","event":"ui.render"});
    system(record, session);
}

/// Writes system/plugin_install with `status` (`started` or `completed`) for the Session
/// `session`. Ryuzi installs nothing at start-up (installation is f10's), so with no registry
/// neither record names a plugin or an error, as recorded.
pub(super) fn plugin_install(session: &str, status: &str) {
    let record = json!({"type":"system","subtype":"plugin_install","status":status});
    system(record, session);
}

fn system(mut record: Value, session: &str) {
    record["uuid"] = json!(uuid_v4());
    record["session_id"] = json!(session);
    record["written_at"] = json!(now());
    write(&record.to_string());
}

/// Writes the user record of a `text` the run itself adds inside a Turn, as the comparator marks
/// it: synthetic (ADR 0039). Only stream-json output has records.
fn synthetic(output: cli::OutputFormat, session: &str, text: &str) {
    if output == cli::OutputFormat::StreamJson {
        write_synthetic(session, text, &uuid_v4(), &now());
    }
}

/// Writes a synthetic user record of `text` (ADR 0039).
fn write_synthetic(session: &str, text: &str, uuid: &str, timestamp: &str) {
    let content = object(&[("type", string("text")), ("text", string(text))]);
    let message = object(&[
        ("role", string("user")),
        ("content", format!("[{content}]")),
    ]);
    write(&object(&[
        ("type", string("user")),
        ("message", message),
        ("parent_tool_use_id", "null".to_owned()),
        ("session_id", string(session)),
        ("uuid", string(uuid)),
        ("timestamp", string(timestamp)),
        ("isSynthetic", "true".to_owned()),
    ]));
}

/// Writes a warning of the run's own as a stream-json record.
fn warning(output: cli::OutputFormat, session: &str, content: &str) {
    if output == cli::OutputFormat::StreamJson {
        let record =
            json!({"type":"system","subtype":"informational","content":content,"level":"warning"});
        system(record, session);
    }
}

/// How print mode writes what its hooks report as they run, in the Session `session` with the
/// output format `output`: SessionStart's records are always visible in stream-json, the others
/// when `include` asks for hook events; each command's records carry the ID its start gave; what
/// keeps a hook from running goes to stderr in every format; and a PostToolUse hook's output is
/// written with the Chat's credentials masked by `mask`.
pub(super) struct Hooks {
    output: cli::OutputFormat,
    include: bool,
    session: String,
    mask: CredentialMask,
    id: String,
}

impl Hooks {
    pub(super) fn new(
        output: cli::OutputFormat,
        include: bool,
        session: &str,
        mask: CredentialMask,
    ) -> Hooks {
        Hooks {
            output,
            include,
            session: session.to_owned(),
            mask,
            id: String::new(),
        }
    }

    /// Writes what a hook reported, `hook`, as it came.
    pub(super) fn write(&mut self, hook: &HookProgress) {
        let include = self.include || hook.event == "SessionStart";
        let masked;
        let progress = match hook.progress.progress() {
            Progress::Finished {
                stdout,
                stderr,
                exit_code,
                outcome,
            } if hook.event.starts_with("PostToolUse") => {
                masked = (self.mask.redact(stdout), self.mask.redact(stderr));
                Progress::Finished {
                    stdout: &masked.0,
                    stderr: &masked.1,
                    exit_code,
                    outcome,
                }
            }
            progress => progress,
        };
        let hook_id = &mut self.id;
        let (name, event, tool_id) = (&hook.name, hook.event, hook.tool_id.as_str());
        let (output, session) = (self.output, self.session.as_str());
        let subtype = match progress {
            Progress::InvalidMatcher(..) | Progress::NoShell => {
                return cli::report(progress.not_run().unwrap_or_default());
            }
            _ if output != cli::OutputFormat::StreamJson => return,
            Progress::Notice(message) => {
                return system(
                    json!({
                        "type":"system", "subtype":"informational",
                        "content":format!("{name} says: {message}"), "level":"notice"
                    }),
                    session,
                );
            }
            Progress::TimedOut => {
                return system(
                    json!({
                        "type":"system", "subtype":"informational",
                        "content":"A hook didn't answer in time, so it didn't check this action.",
                        "level":"warning", "tag":"hook_no_verdict",
                        "hook_no_verdict":{"hook_event":event,"tool_use_id":tool_id,"timed_out":true}
                    }),
                    session,
                );
            }
            _ if !include => return,
            Progress::Heartbeat(seconds) => {
                return system(
                    json!({
                        "type":"tool_progress", "tool_use_id":format!("hook-{event}-{tool_id}-heartbeat-0"),
                        "tool_name":event, "parent_tool_use_id":tool_id,
                        "elapsed_time_seconds":seconds, "heartbeat":true
                    }),
                    session,
                );
            }
            Progress::Started => {
                *hook_id = uuid_v4();
                "hook_started"
            }
            Progress::Output { .. } => "hook_progress",
            Progress::Finished { .. } => "hook_response",
        };
        let mut record = json!({"type":"system","subtype":subtype,"hook_id":hook_id,"hook_name":name,"hook_event":event});
        if let Progress::Finished { stdout, stderr, .. } | Progress::Output { stdout, stderr } =
            progress
        {
            record["output"] = json!(format!("{stdout}{stderr}"));
            record["stdout"] = json!(stdout);
            record["stderr"] = json!(stderr);
        }
        if let Progress::Finished {
            exit_code, outcome, ..
        } = progress
        {
            record["exit_code"] = json!(exit_code);
            record["outcome"] = json!(match outcome {
                Outcome::Success => "success",
                Outcome::Error => "error",
                Outcome::Cancelled => "cancelled",
            });
        }
        system(record, session);
    }

    /// Writes a Stop hook's feedback, the text the Turn goes on with ([`synthetic`]).
    pub(super) fn synthetic(&self, text: &str) {
        synthetic(self.output, &self.session, text);
    }

    /// Writes the warning of Stop hooks that blocked too many times in a row ([`warning`]).
    pub(super) fn warning(&self, content: &str) {
        warning(self.output, &self.session, content);
    }

    /// Writes the notice of a request that went again without a picture, the comparator's
    /// synthetic assistant record of an API error; only stream-json output has it
    /// (chunk-apeq4vjx.js, `o9t`; from the source, not recorded).
    pub(super) fn pictures_removed(&self, notice: &str) {
        if self.output == cli::OutputFormat::StreamJson {
            let tail = vec![("is_api_error_message", "true".to_owned())];
            synthetic_error(&self.session, (notice, Some("invalid_request")), tail);
        }
    }

    /// Writes the notification of a Stop hook that blocked or failed; only stream-json output has
    /// it (fixtures/print/stream-json-status-and-notification.json, Stop hook error;
    /// chunk-7pst6nva.js, S_).
    pub(super) fn stop_hook_error(&self) {
        if self.output == cli::OutputFormat::StreamJson {
            write(&object(&[
                ("type", string("system")),
                ("subtype", string("notification")),
                ("key", string("stop-hook-error")),
                ("text", string("stop hook problem \u{b7} ctrl+o to see")),
                ("priority", string("immediate")),
                ("session_id", string(&self.session)),
                ("uuid", string(&uuid_v4())),
                ("written_at", string(&now())),
            ]));
        }
    }
}

/// How print reports an approval nobody answered and no hook gave a verdict on: a
/// system/permission_denied notice and the rejection's meta only for the cases recorded, a main
/// Turn's Bash path approval in the Workspace or Write edit approval in default mode
/// (print/stream-json-permission-decision.json;
/// authorization/stream-permission-records-print.json, spr-default-none); every other one as an
/// ordinary refusal.
fn reported(call: &ToolUse, hook: Meta) -> Meta {
    match hook {
        Meta::Unasked {
            approval,
            mode: Mode::Default,
            child: false,
        } if matches!(
            (call.name.as_str(), approval),
            ("Bash", Approval::ShellPath) | ("Write", Approval::Edit)
        ) =>
        {
            Meta::Unanswered
        }
        // A worktree call's own question, in any mode
        // (fixtures/background/worktree-tools-print.json, switch-unknown), and a workflow's
        // review (fixtures/background/workflow-inline-print.json, p-none).
        Meta::Unasked {
            approval: Approval::Worktree | Approval::Workflow,
            child: false,
            ..
        } => Meta::Unanswered,
        Meta::Unasked { .. } => Meta::Ordinary,
        hook => hook,
    }
}

fn denial_meta(session: &str, call: &ToolUse, result: &ToolResult, kind: Meta) -> String {
    if !matches!(kind, Meta::Blocked | Meta::DeniedByRule { notify: false }) {
        let mut notice = json!({"type":"system","subtype":"permission_denied","tool_name":call.name,"tool_use_id":call.id});
        match kind {
            Meta::Asked => {
                notice["decision_reason_type"] = json!("hook");
                notice["decision_reason"] = json!(result.content);
            }
            Meta::AskedByRule | Meta::DeniedByRule { .. } => {
                notice["decision_reason_type"] = json!("rule")
            }
            Meta::Unanswered => {
                if let Some((kind, reason)) =
                    tools::worktree::denial_reason(&call.name, &result.content)
                {
                    notice["decision_reason_type"] = json!(kind);
                    notice["decision_reason"] = json!(reason);
                }
            }
            _ => {}
        }
        notice["message"] = json!(result.content);
        system(notice, session);
    }
    match kind {
        Meta::Blocked | Meta::DeniedByRule { .. } => {
            let (who, source) = if matches!(kind, Meta::Blocked) {
                ("hook", "hook")
            } else {
                ("rule", "config")
            };
            json!([{"id":call.id,"non_execution_kind":"permission-rule","refused_by":who,
                "permission_decision":{"decision":"reject","source":source,"reason_type":who}}])
            .to_string()
        }
        _ => json!([{"id":call.id,"non_execution_kind":"user-rejected",
            "permission_decision":{"decision":"reject","source":"config"}}])
        .to_string(),
    }
}

/// Writes the status of a request about to go out, with `--include-partial-messages`
/// (fixtures/print/stream-json-partial-messages.json; chunk-nnhbb6n2.js, stream_request_start).
pub(super) fn requesting(session: &str) {
    write(&object(&[
        ("type", string("system")),
        ("subtype", string("status")),
        ("status", string("requesting")),
        ("session_id", string(session)),
        ("uuid", string(&uuid_v4())),
        ("written_at", string(&now())),
    ]));
}

/// Writes one record, escaped as the comparator's writer escapes it, and LF in one write; a
/// closed stdout is not a failure.
pub(super) fn compaction_started(session: &str) {
    write(&object(&[
        ("type", string("system")),
        ("subtype", string("status")),
        ("status", string("compacting")),
        ("compact_output_chars", "0".into()),
        ("session_id", string(session)),
        ("uuid", string(&uuid_v4())),
        ("written_at", string(&now())),
    ]));
}

/// The boundary keeps its journal UUID. Both anchors point to the synthetic user record
/// that follows it (fixtures/print/stream-json-compact-summary.json).
pub(super) fn compaction_finished(session: &str, result: Result<CompactionBoundary, String>) {
    let saved = now();
    let mut status = vec![
        ("type", string("system")),
        ("subtype", string("status")),
        ("status", "null".into()),
        (
            "compact_result",
            string(if result.is_ok() { "success" } else { "failed" }),
        ),
    ];
    if let Err(error) = &result {
        status.push(("compact_error", string(error)));
    }
    status.extend([
        ("session_id", string(session)),
        ("uuid", string(&uuid_v4())),
        ("written_at", string(&now())),
    ]);
    write(&object(&status));
    if let Ok(boundary) = result {
        let summary_uuid = boundary.summary.as_ref().map(|_| uuid_v4());
        let metadata = boundary.metadata;
        let mut compact_metadata = vec![
            ("trigger", string(metadata.trigger())),
            ("pre_tokens", metadata.pre_tokens.to_string()),
            ("post_tokens", metadata.post_tokens.to_string()),
            ("cumulative_dropped_tokens", "0".into()),
            ("duration_ms", metadata.duration_ms.to_string()),
        ];
        if let (Some(anchor), Some(head), Some(tail)) = (
            summary_uuid.as_deref().or(boundary.uuid.as_deref()),
            boundary.preserved_uuids.first(),
            boundary.preserved_uuids.last(),
        ) {
            compact_metadata.push((
                "preserved_segment",
                object(&[
                    ("head_uuid", string(head)),
                    ("anchor_uuid", string(anchor)),
                    ("tail_uuid", string(tail)),
                ]),
            ));
            let uuids =
                serde_json::to_string(&boundary.preserved_uuids).expect("UUID strings serialize");
            compact_metadata.push((
                "preserved_messages",
                object(&[
                    ("anchor_uuid", string(anchor)),
                    ("uuids", uuids.clone()),
                    ("all_uuids", uuids),
                ]),
            ));
        }
        let mut members = vec![
            ("type", string("system")),
            ("subtype", string("compact_boundary")),
            ("uuid", string(&boundary.uuid.unwrap_or_else(uuid_v4))),
            ("compact_metadata", object(&compact_metadata)),
        ];
        if let Some(parent) = boundary.logical_parent_uuid {
            members.push(("logical_parent_uuid", string(&parent)));
        }
        members.extend([
            ("session_id", string(session)),
            ("written_at", string(&now())),
        ]);
        write(&object(&members));
        if let (Some(summary), Some(uuid)) = (boundary.summary, summary_uuid) {
            write_synthetic(session, &summary, &uuid, &saved);
        }
    }
}

fn write(record: &str) {
    let _ = cli::answer(&json_line(record));
}

/// Why stream-json input gave no prompts to answer.
pub enum Unread {
    /// A line is not JSON; holds the message that names it.
    Malformed(String),
    /// A record this build does not read yet.
    Unsupported,
}

/// A prompt print mode answers, and the content its user records were written with: the
/// record's own content, as written, for one record; the joined text for records joined into one
/// Turn; none for a prompt that no user record gave (fixtures/print/replay-user-messages.json).
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub text: String,
    pub content: Option<Value>,
}

impl Prompt {
    /// A prompt that no user record gave.
    pub fn of(text: String) -> Prompt {
        Prompt {
            text,
            content: None,
        }
    }
}

/// The prompts of the user records in `input`, one per line, in order. Blank lines are skipped.
/// Any line that is not JSON refuses the whole input, before any Turn
/// (fixtures/print/stream-json-input.json).
pub fn read_prompts(input: &str) -> Result<Vec<Prompt>, Unread> {
    let mut prompts = Vec::new();
    for line in input.split('\n').filter(|line| !line.trim().is_empty()) {
        let record: Value =
            serde_json::from_str(line).map_err(|_| Unread::Malformed(malformed(line)))?;
        let message = &record["message"];
        match (record["type"].as_str(), message["role"].as_str()) {
            (Some("user"), Some("user")) => match text_content(&message["content"]) {
                Some(text) => prompts.push(Prompt {
                    text: text.to_owned(),
                    content: Some(message["content"].clone()),
                }),
                None => return Err(Unread::Unsupported),
            },
            _ => return Err(Unread::Unsupported),
        }
    }
    Ok(prompts)
}

/// A user record's text: its string content, or a list of one text block, which is sent as the
/// one text block it is (fixtures/context/prompt-sources-print.json, two stream-json user records).
/// Other lists are not read yet.
fn text_content(content: &Value) -> Option<&str> {
    match content {
        Value::String(text) => Some(text),
        Value::Array(blocks) => match blocks.as_slice() {
            [block] if block["type"] == "text" => block["text"].as_str(),
            _ => None,
        },
        _ => None,
    }
}

/// What one read of stdin gave: the prompts of its user records, or why it refused the input.
type Read = Result<Vec<Prompt>, Unread>;

/// The user records stream-json input reads from stdin while the run answers them: the reads
/// still to take, and the prompts read but not answered yet.
#[derive(Default)]
pub struct Input {
    reads: Option<Receiver<Read>>,
    waiting: Vec<Prompt>,
}

impl Input {
    /// Starts reading user records from stdin on a thread of its own ([`read_records`]).
    pub fn stdin() -> Input {
        let (sender, reads) = mpsc::channel();
        thread::spawn(move || read_records(&mut io::stdin().lock(), &sender));
        Input {
            reads: Some(reads),
            waiting: Vec::new(),
        }
    }

    /// The prompts of the first read that gave a user record, once it comes; none when stdin
    /// ends first.
    pub fn first(&mut self) -> Read {
        match self.reads.as_ref().map(Receiver::recv) {
            Some(Ok(read)) => read,
            _ => Ok(Vec::new()),
        }
    }

    /// Keeps `prompts` for the Turns after the one running.
    pub fn wait(&mut self, prompts: impl IntoIterator<Item = Prompt>) {
        self.waiting.extend(prompts);
    }

    /// Every prompt read and waiting now, joined into one ([`join`]), without waiting for more.
    pub fn waiting(&mut self) -> Option<Prompt> {
        let reads = self.reads.as_ref();
        while let Some(Ok(Ok(prompts))) = reads.map(Receiver::try_recv) {
            self.waiting.extend(prompts);
        }
        (!self.waiting.is_empty()).then(|| join(std::mem::take(&mut self.waiting)))
    }

    /// Whether stdin has ended with no prompt left to answer.
    pub fn closed(&mut self) -> bool {
        let reads = self.reads.as_ref();
        let mut closed = reads.is_none();
        while let Some(read) = reads.map(Receiver::try_recv) {
            match read {
                Ok(Ok(prompts)) => self.waiting.extend(prompts),
                Ok(Err(_)) => {}
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        closed && self.waiting.is_empty()
    }

    /// The prompt of the Turn after one that ended: every prompt waiting, joined into one
    /// ([`join`]); when none waits, the first record read next, alone, the others of its read
    /// waiting behind it; none once stdin has ended
    /// (fixtures/print/stream-json-input-batching.json, batching).
    pub fn next(&mut self) -> Option<Prompt> {
        if let Some(waiting) = self.waiting() {
            return Some(waiting);
        }
        let mut prompts = self.reads.as_ref()?.recv().ok()?.ok()?.into_iter();
        let first = prompts.next();
        self.waiting.extend(prompts);
        first
    }
}

/// Reads user records from `reader` as they arrive and sends the prompts of each read's complete
/// lines together ([`read_prompts`]); a last line without LF is read when the input ends. A read
/// that refuses the input before any prompt was sent is sent for the run to report. One that
/// refuses it later ends the process at once, whatever runs: its message on stderr and exit 1,
/// after the record being written, as the comparator's `exitOnFatalInput` does
/// (fixtures/print/stream-json-input-batching.json, malformed).
fn read_records(reader: &mut impl io::Read, sender: &Sender<Read>) {
    let mut pending = Vec::new();
    let mut chunk = vec![0; 64 * 1024];
    let mut sent = false;
    loop {
        let read = match reader.read(&mut chunk) {
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            // As in read_text, discard unreadable input. Only clean EOF completes
            // a pending line without LF.
            Err(_) => return,
        };
        pending.extend_from_slice(&chunk[..read]);
        let lines: Vec<u8> = match (read, pending.iter().rposition(|&byte| byte == b'\n')) {
            (0, _) => std::mem::take(&mut pending),
            (_, Some(end)) => pending.drain(..=end).collect(),
            (_, None) => continue,
        };
        match read_prompts(&String::from_utf8_lossy(&lines)) {
            Ok(prompts) if prompts.is_empty() => {}
            Ok(prompts) => {
                sent = true;
                if sender.send(Ok(prompts)).is_err() {
                    return;
                }
            }
            Err(unread) if !sent => {
                let _ = sender.send(Err(unread));
                return;
            }
            Err(unread) => {
                match unread {
                    Unread::Malformed(message) => cli::report(message),
                    Unread::Unsupported => {
                        let _ = cli::unsupported();
                    }
                }
                let _written = io::stdout().lock();
                std::process::exit(1);
            }
        }
        if read == 0 {
            return;
        }
    }
}

/// The prompts waiting when a Turn ends, as the one prompt of the next Turn: one prompt as it is;
/// more, their texts joined with LF, as written, as the comparator joins a batch of queued prompts
/// (chunk-f1f52pf1.js, `OC`; chunk-7pst6nva.js), and the content their user record is replayed
/// with: none when a prompt had no user record, one text block per prompt when any content is a
/// list of blocks ([`replay_blocks`]), else the joined text
/// (fixtures/print/replay-user-messages.json).
fn join(mut queued: Vec<Prompt>) -> Prompt {
    if queued.len() == 1 {
        return queued.remove(0);
    }
    let texts: Vec<&str> = queued.iter().map(|prompt| prompt.text.as_str()).collect();
    let text = texts.join("\n");
    let content = if queued.iter().any(|p| p.content.is_none()) {
        None
    } else if queued
        .iter()
        .any(|p| matches!(p.content, Some(Value::Array(_))))
    {
        Some(replay_blocks(&queued))
    } else {
        Some(Value::String(text.clone()))
    };
    Prompt { text, content }
}

/// When any queued message uses blocks, each prompt contributes one text block.
/// The separator belongs to the preceding block (chunk-apeq4vjx.js, KRa).
fn replay_blocks(queued: &[Prompt]) -> Value {
    let mut blocks = Vec::with_capacity(queued.len());
    for (index, prompt) in queued.iter().enumerate() {
        let mut block = match &prompt.content {
            Some(Value::Array(blocks)) => blocks[0].clone(),
            _ => json!({"type":"text","text":prompt.text}),
        };
        if index + 1 < queued.len() {
            block["text"] = Value::String(format!("{}\n", prompt.text));
        }
        blocks.push(block);
    }
    Value::Array(blocks)
}

/// The comparator's message for a line that is not JSON: the type the line names, or `unknown`,
/// its length in UTF-16 units, as its runtime counts, and the parse error's name.
fn malformed(line: &str) -> String {
    let kind = named_type(line).unwrap_or("unknown");
    let length = line.encode_utf16().count();
    format!("Error parsing streaming input line (type={kind}, {length} chars): SyntaxError")
}

/// The type the first `"type"` member that the comparator's pattern matches in `line` names
/// (`/"type"\s*:\s*"([\w-]{1,40})"/`): whitespace as ECMAScript counts it is allowed around the
/// colon, and the value is 1 to 40 ASCII letters, digits, `_` or `-`.
fn named_type(line: &str) -> Option<&str> {
    const KEY: &str = "\"type\"";
    line.match_indices('"').find_map(|(at, _)| {
        let rest = line[at..]
            .strip_prefix(KEY)?
            .trim_start_matches(is_whitespace);
        let rest = rest.strip_prefix(':')?.trim_start_matches(is_whitespace);
        let rest = rest.strip_prefix('"')?;
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
        let end = rest.find(|c| !word(c)).unwrap_or(rest.len());
        ((1..=40).contains(&end) && rest[end..].starts_with('"')).then(|| &rest[..end])
    })
}

/// The current UTC time in ISO 8601 with milliseconds.
fn now() -> String {
    process::iso_time(process::now_ms())
}

/// system/init's plugins, each `{name, path, source, version}` (version only when the manifest
/// has one), and its plugin_errors, `None` when every plugin loaded.
fn plugin_lists(inventory: &Inventory) -> (String, Option<String>) {
    let path = |path: &std::path::Path| string(&path.display().to_string());
    let plugins: Vec<String> = inventory
        .plugins
        .iter()
        .map(|plugin| {
            let mut members = vec![
                ("name", string(&plugin.name)),
                ("path", path(&plugin.root)),
                ("source", string(&plugin.key())),
            ];
            if let Some(version) = &plugin.version {
                members.push(("version", string(version)));
            }
            object(&members)
        })
        .collect();
    let errors: Vec<String> = inventory
        .failures
        .iter()
        .map(|failure| {
            object(&[
                ("plugin", string(&failure.plugin)),
                ("type", string(failure.kind.name())),
                ("message", string(&failure.message)),
                ("path", path(&failure.path)),
            ])
        })
        .collect();
    let list = |items: Vec<String>| format!("[{}]", items.join(","));
    let errors = (!errors.is_empty()).then(|| list(errors));
    (list(plugins), errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugins_list_name_path_source_and_version_and_errors_only_when_one_failed() {
        use crate::domain::plugin::{Failure, FailureKind, Plugin, Source as PluginSource};
        let plugin = Plugin {
            name: "c10-plugin".into(),
            source: PluginSource::Inline,
            root: r"D:\w\c10-plugin".into(),
            version: Some("0.0.1".into()),
            commands: Vec::new(),
            agents: Vec::new(),
            hooks: 0,
            servers: 0,
            enabled: Default::default(),
        };
        let loaded = Inventory {
            plugins: vec![plugin],
            failures: Vec::new(),
        };
        assert_eq!(
            plugin_lists(&loaded),
            (
                r#"[{"name":"c10-plugin","path":"D:\\w\\c10-plugin","source":"c10-plugin@inline","version":"0.0.1"}]"#.to_owned(),
                None
            )
        );
        let failed = Inventory {
            plugins: Vec::new(),
            failures: vec![
                Failure {
                    plugin: "inline[0]".into(),
                    kind: FailureKind::Generic,
                    message: "Failed".into(),
                    path: r"D:\w\p".into(),
                },
                Failure {
                    plugin: "inline[1]".into(),
                    kind: FailureKind::PathNotFound,
                    message: "Path not found: D:\\w\\q".into(),
                    path: r"D:\w\q".into(),
                },
            ],
        };
        assert_eq!(
            plugin_lists(&failed),
            (
                "[]".to_owned(),
                Some(
                    r#"[{"plugin":"inline[0]","type":"generic-error","message":"Failed","path":"D:\\w\\p"},{"plugin":"inline[1]","type":"path-not-found","message":"Path not found: D:\\w\\q","path":"D:\\w\\q"}]"#
                        .to_owned()
                )
            )
        );
    }

    /// SendMessage's input gains, for the records' observers, what it sends and to whom
    /// (send-message-delivery-print.json, streamInput: p-byid's recipient_kind `agent`, p-send's
    /// `name` and p-long's content cut to 50 cells); any other input is as the Model gave it.
    #[test]
    fn a_sent_messages_input_says_its_recipient_and_a_cut_of_it() {
        let call = |name: &str, input: Value| ToolUse {
            id: "t".into(),
            name: name.into(),
            input: input.as_object().unwrap().clone(),
        };
        let shown = |to: &str, message: &str| {
            let sent = json!({"to": to, "message": message});
            let shown = observed_input(&call("SendMessage", sent));
            (
                shown["type"].as_str().map(str::to_owned),
                shown["recipient"].as_str().map(str::to_owned),
                shown["recipient_kind"].as_str().map(str::to_owned),
                shown["content"].as_str().map(str::to_owned),
            )
        };
        let of = |to: &str, kind: &str, content: &str| {
            let text = |text: &str| Some(text.to_owned());
            (text("message"), text(to), text(kind), text(content))
        };
        let id = "a727560d17dca8f04";
        assert_eq!(shown(id, "Go."), of(id, "agent", "Go."));
        assert_eq!(shown("alpha", "Go."), of("alpha", "name", "Go."));
        assert_eq!(shown("main", "Go."), of("main", "main", "Go."));
        // Another Session by its address: a `uds:` one, or its pipe's path (chunk-nkgzbsyw.js
        // `As` and chunk-sgwgm3b0.js `Ok`; read from source, unmeasured).
        let pipe = r"\\.\pipe\LOCAL\ryuzi-msg-beta";
        for to in [format!("uds:{pipe}"), pipe.to_owned()] {
            assert_eq!(shown(&to, "Go."), of(&to, "session", "Go."));
        }
        let long = "x".repeat(51);
        let cut = format!("{}…", "x".repeat(49));
        assert_eq!(shown("alpha", &long), of("alpha", "name", &cut));
        assert_eq!(shown("alpha", &long[1..]), of("alpha", "name", &long[1..]));
        // A wide character takes two cells.
        let wide = "界".repeat(26);
        let cut = format!("{}…", "界".repeat(24));
        assert_eq!(shown("alpha", &wide), of("alpha", "name", &cut));
        let other = json!({"to": "alpha", "message": "Go."});
        assert_eq!(observed_input(&call("Read", other.clone())), other);
    }

    #[test]
    fn user_records_give_their_prompts_and_a_malformed_line_refuses_all() {
        let user = r#"{"type":"user","message":{"role":"user","content":"Say hello."}}"#;
        let input = format!("{user}\n\n{user}\n");
        let texts = |input: &str| {
            let prompts = read_prompts(input).ok()?;
            Some(prompts.into_iter().map(|p| p.text).collect::<Vec<_>>())
        };
        assert_eq!(
            texts(&input),
            Some(vec!["Say hello.".to_owned(), "Say hello.".to_owned()])
        );
        assert_eq!(texts(""), Some(vec![]));
        let Err(Unread::Malformed(message)) = read_prompts(&format!("{user}\nthis is not json\n"))
        else {
            panic!("a malformed line was read");
        };
        assert_eq!(
            message,
            "Error parsing streaming input line (type=unknown, 16 chars): SyntaxError"
        );
        assert_eq!(
            malformed(r#"{"type":"user","message":"#),
            "Error parsing streaming input line (type=user, 25 chars): SyntaxError"
        );
        assert!(matches!(
            read_prompts(r#"{"type":"control_request"}"#),
            Err(Unread::Unsupported)
        ));
    }

    /// The prompts of `reads`, already read.
    fn input_of(reads: Vec<Vec<Prompt>>) -> Input {
        let (sender, receiver) = mpsc::channel();
        for read in reads {
            sender.send(Ok(read)).unwrap();
        }
        Input {
            reads: Some(receiver),
            waiting: Vec::new(),
        }
    }

    /// The prompts of the Turns that `reads` run, read before the first Turn ends.
    fn turns_of(reads: Vec<Vec<Prompt>>) -> Vec<Prompt> {
        let mut input = input_of(reads);
        let mut prompts = input.first().ok().unwrap().into_iter();
        let mut turns: Vec<Prompt> = prompts.next().into_iter().collect();
        input.wait(prompts);
        turns.extend(std::iter::from_fn(|| input.next()));
        turns
    }

    /// Records read at once: the first runs alone, and the comparator joins every record waiting
    /// behind it with LF, as written, into one more Turn, and so the records read while a Turn
    /// runs (evidence f9391fa4-092d-4289-bc24-c02191e9f370, q-three, q-five, q-multiline and
    /// q-padded; evidence 86ddc7f9-361b-4d5f-9466-1a56d1fa8512, b-three and b-four; static:
    /// chunk-f1f52pf1.js).
    #[test]
    fn the_records_waiting_when_a_turn_ends_join_into_one_turn() {
        let turns = |reads: &[&[&str]]| -> Vec<String> {
            let reads = (reads.iter())
                .map(|read| read.iter().map(|p| Prompt::of(p.to_string())).collect())
                .collect();
            turns_of(reads).into_iter().map(|p| p.text).collect()
        };
        assert!(turns(&[]).is_empty());
        assert_eq!(turns(&[&["a"]]), ["a"]);
        assert_eq!(turns(&[&["a", "b"]]), ["a", "b"]);
        assert_eq!(turns(&[&["a", "b", "c"]]), ["a", "b\nc"]);
        assert_eq!(
            turns(&[&["a", "b\n", "  c  "], &["\td\n\n", "e"]]),
            ["a", "b\n\n  c  \n\td\n\n\ne"]
        );
        assert_eq!(turns(&[&["a"], &["b"], &["c"]]), ["a", "b\nc"]);
    }

    /// The content a Turn's user record is replayed with (--replay-user-messages): one record's
    /// as written; records joined into one Turn, their string contents joined with LF, or, when
    /// any is a list of blocks, one text block per record, the LF ending the block before; none
    /// when a prompt had no user record (fixtures/print/replay-user-messages.json; static:
    /// chunk-apeq4vjx.js, KRa).
    #[test]
    fn a_joined_turn_replays_the_contents_of_its_records() {
        let string = |text: &str| Prompt {
            text: text.to_owned(),
            content: Some(json!(text)),
        };
        let blocks = |text: &str| Prompt {
            text: text.to_owned(),
            content: Some(json!([{"type": "text", "text": text}])),
        };
        let contents = |reads| -> Vec<Option<Value>> {
            turns_of(reads).into_iter().map(|p| p.content).collect()
        };
        assert_eq!(
            contents(vec![vec![string("a")], vec![string("b"), string("c\n")]]),
            [Some(json!("a")), Some(json!("b\nc\n"))]
        );
        assert_eq!(
            contents(vec![vec![string("a"), blocks("b")], vec![string("c")]]),
            [
                Some(json!("a")),
                Some(json!([{"type": "text", "text": "b\n"}, {"type": "text", "text": "c"}]))
            ]
        );
        assert_eq!(
            contents(vec![vec![string("a"), blocks("b")]]),
            [
                Some(json!("a")),
                Some(json!([{"type": "text", "text": "b"}]))
            ]
        );
        assert_eq!(
            contents(vec![vec![string("a"), string("b"), Prompt::of("c".into())]]),
            [Some(json!("a")), None]
        );
    }

    /// A reader that gives `chunks`, one per read.
    struct Chunks(Vec<&'static str>);

    impl io::Read for Chunks {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.0.is_empty() {
                true => Ok(0),
                false => {
                    let chunk = self.0.remove(0).as_bytes();
                    buf[..chunk.len()].copy_from_slice(chunk);
                    Ok(chunk.len())
                }
            }
        }
    }

    /// The prompts `chunks` send, read by read.
    fn sent(chunks: Vec<&'static str>) -> Vec<Read> {
        let (sender, receiver) = mpsc::channel();
        read_records(&mut Chunks(chunks), &sender);
        drop(sender);
        receiver.into_iter().collect()
    }

    #[test]
    fn a_failed_read_does_not_submit_an_unterminated_record() {
        struct Broken;

        impl io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::ConnectionReset.into())
            }
        }

        let line = br#"{"type":"user","message":{"role":"user","content":"pending"}}"#;
        let mut reader = io::Read::chain(line.as_slice(), Broken);
        let (sender, receiver) = mpsc::channel();
        read_records(&mut reader, &sender);
        assert!(receiver.try_recv().is_err(), "only clean EOF ends the line");
    }

    /// Each read's complete lines are read together, a line cut between reads when its LF comes,
    /// and a last line without LF when the input ends; blank lines give nothing, and a malformed
    /// line before any prompt is sent for the run to report, its read's records with it.
    #[test]
    fn stdin_is_read_as_its_lines_arrive() {
        let user = |text: &str| {
            format!(r#"{{"type":"user","message":{{"role":"user","content":"{text}"}}}}"#)
        };
        let (a, b, c) = (user("a"), user("b"), user("c"));
        let chunks: Vec<&'static str> = vec![
            format!("{a}\n{}", &b[..9]).leak(),
            format!("{}\r\n\n  \t\r\n", &b[9..]).leak(),
            "\n",
            c.leak(),
        ];
        let texts = |read: Read| read.ok().unwrap().into_iter().map(|p| p.text).collect();
        let prompts: Vec<Vec<String>> = sent(chunks).into_iter().map(texts).collect();
        assert_eq!(prompts, [["a"], ["b"], ["c"]]);
        let refused = sent(vec![format!("{a}\nthis is not json\n").leak(), "{}\n"]);
        assert!(matches!(refused.as_slice(), [Err(Unread::Malformed(_))]));
    }

    /// The type is the first that the comparator's pattern matches (chunk-f1f52pf1.js; evidence
    /// b3333d0e-73a6-4ba7-bec1-2b08caa6d01d for the spaced, empty, spaced-value and 41-character
    /// cases).
    #[test]
    fn a_malformed_line_names_the_first_type_the_pattern_matches() {
        let (u40, u41) = ("u".repeat(40), "u".repeat(41));
        let cases = [
            (r#"{"type":"user","message":"#.to_owned(), Some("user")),
            (r#"{"type": "user", "message": "#.to_owned(), Some("user")),
            ("{\"type\"\u{A0}:\u{FEFF}\"user\"".to_owned(), Some("user")),
            ("{\"type\"\u{85}:\"user\"".to_owned(), None),
            (r#"{"type":"","message":"#.to_owned(), None),
            (r#"{"type":"a b","message":"#.to_owned(), None),
            (r#"{"type":"é","message":"#.to_owned(), None),
            (format!(r#"{{"type":"{u41}""#), None),
            (format!(r#"{{"type":"{u40}""#), Some(u40.as_str())),
            (
                r#"{"type":"","x":{"type":"control_request""#.to_owned(),
                Some("control_request"),
            ),
            (r#""type"type": "a-b""#.to_owned(), Some("a-b")),
            (r#"{"kind":"user"}"#.to_owned(), None),
            (r#"{"type":user"#.to_owned(), None),
            ("this is not json".to_owned(), None),
        ];
        for (line, kind) in &cases {
            assert_eq!(named_type(line), *kind, "{line}");
        }
        assert_eq!(
            malformed("{\"type\": \"user\", \"x\": \u{1F600}"),
            "Error parsing streaming input line (type=user, 24 chars): SyntaxError"
        );
    }

    /// The comparator's estimate (chunk-nnhbb6n2.js and chunk-apeq4vjx.js; evidence
    /// b3333d0e-73a6-4ba7-bec1-2b08caa6d01d: 29 characters give 8, two deltas give 4 then 9, and
    /// a 200-character signature after 8 gives 38).
    #[test]
    fn thinking_is_estimated_per_delta_and_from_a_longer_signature() {
        let thinking = |text: &str| Event::Thinking {
            text: text.to_owned(),
            estimated_tokens: None,
        };
        let signature = |length: usize| Event::Signature("s".repeat(length));
        let count = |estimate, delta| Some(Count { estimate, delta });
        let carried = |tokens| Event::Thinking {
            text: "ignored".to_owned(),
            estimated_tokens: Some(tokens),
        };
        let steps = [
            (0.0, thinking(&"x".repeat(32)), 8.0, count(8.0, 8.0)),
            (0.0, thinking(&"x".repeat(29)), 8.0, count(8.0, 8.0)),
            (0.0, thinking("x"), 1.0, count(1.0, 1.0)),
            (0.0, thinking("The user wants "), 4.0, count(4.0, 4.0)),
            (4.0, thinking("a short greeting."), 9.0, count(9.0, 5.0)),
            // UTF-16 units, not characters: three of these are six units.
            (
                0.0,
                thinking("\u{1F600}\u{1F600}\u{1F600}"),
                2.0,
                count(2.0, 2.0),
            ),
            (3.0, thinking(""), 3.0, None),
            (3.0, carried(0.0), 3.0, count(3.0, 0.0)),
            // Any JSON number is taken as carried (evidence 51c71dfe-daf7-47d6-bb02-83575a9cad7d).
            (0.0, carried(7.5), 7.5, count(7.5, 7.5)),
            (7.5, thinking("y"), 8.5, count(8.5, 1.0)),
            (8.0, signature(200), 38.0, count(38.0, 30.0)),
            (8.0, signature(20), 8.0, None),
            (8.0, signature(43), 8.0, None),
            (8.0, signature(44), 9.0, count(9.0, 1.0)),
            // round(6 * 0.75) = 5, as 4.5 rounds up, and 5 / 4 gives 2.
            (1.0, signature(6), 2.0, count(2.0, 1.0)),
            (0.0, signature(200), 0.0, None),
            (9.0, Event::BlockStart, 0.0, None),
        ];
        for (before, event, after, reported) in steps {
            assert_eq!(estimate(before, &event), (after, reported), "{event:?}");
        }
    }

    /// The recorded descriptions of a sub-agent's tool uses
    /// (fixtures/background/task-records-print.json, task_progress description).
    #[test]
    fn a_sub_agents_tool_use_is_described_as_recorded() {
        let call = |name: &str, input: Value| ToolUse {
            id: "toolu_1".into(),
            name: name.into(),
            input: input.as_object().unwrap().clone(),
        };
        let read = call("Read", json!({"file_path": "ws/note.txt"}));
        assert_eq!(activity(&read), "Reading note.txt");
        let write = call(
            "Write",
            json!({"file_path": "ws/written.txt", "content": "W"}),
        );
        assert_eq!(activity(&write), "Writing written.txt");
        let bash = json!({"command": "echo MADE > made.txt", "description": "Make a file"});
        assert_eq!(activity(&call("Bash", bash)), "Running Make a file");
    }

    /// fixtures/print/stream-json-thinking-and-tool.json reports a user file's rule as
    /// user_permanent; fixtures/context/tool-input-key-order-print.json and
    /// fixtures/extensions/tool-use-hooks-print.json report --allowedTools as config's rule.
    #[test]
    fn a_permission_grant_reports_its_own_source() {
        let expected = |source: &str, reason: &str| {
            format!(r#"{{"decision":"accept","source":"{source}","reason_type":"{reason}"}}"#)
        };
        for (grant, source, reason) in [
            (Grant::Rule(Source::User), "user_permanent", "rule"),
            (Grant::Rule(Source::Project), "user_permanent", "rule"),
            (Grant::Rule(Source::Local), "user_permanent", "rule"),
            (Grant::Rule(Source::CliArg), "config", "rule"),
            (Grant::Rule(Source::Session), "user_temporary", "rule"),
            (Grant::Mode, "config", "mode"),
            (Grant::PlanFile, "config", "mode"),
            (Grant::Workspace, "config", "mode"),
            (Grant::SavedScript, "config", "other"),
        ] {
            assert_eq!(decision(grant), expected(source, reason));
        }
    }
}
