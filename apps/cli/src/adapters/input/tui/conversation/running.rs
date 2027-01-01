use std::borrow::Cow;

use super::super::grouped::Folded;
use super::super::highlight::edit::cut_hunks;
use super::super::view::ShellChange;
use super::super::{markdown, printable};
use super::*;
use crate::application::tools::ShellRun;
use crate::domain::shell_diff::{self, ShellDiff};
use crate::domain::working_diff::Edited;

#[derive(Clone, Copy)]
pub(super) enum Stop {
    Withdraw,
    Replace { interrupted: bool },
}

/// A Turn the Session's owner thread, in the engine's Turn driver, runs: it sends its request
/// and reads the reply. Replacement waits for the original prompt's record, through the handle,
/// even if the owner thread hasn't started the Turn yet.
pub(super) struct Running {
    /// Whether this Turn's prompt asked for the Session's title.
    pub(super) asked_title: bool,
    /// The prompt whose title request waits for the prompt's hooks, which may block it, and the
    /// request's route.
    pub(super) unasked_title: Option<(TitleRoute, Message)>,
    /// What told the Model, before the prompt, of a wake-up whose time passed: the next prompt
    /// tells it when this one is taken back or not recorded.
    pub(super) passed: Option<String>,
    pub(super) stopping: Option<Stop>,
    /// A prompt taken from the queue is already shown as submitted.
    pub(super) delivered: bool,
    /// Only prompts preceding the first immediate command may join this Turn.
    pub(super) before_command: Option<usize>,
    pub(super) log: Arc<Mutex<TurnLog>>,
    pub(super) events: Receiver<driver::Event>,
    /// Ends the Turn's thread: its wait before a retry, or the connection it reads.
    pub(super) interrupt: Interrupt,
    /// The submitted prompt, which a withdrawn Turn gives back to the composer; none for a Turn a
    /// background command's end started, which is not withdrawn.
    pub(super) prompt: Option<Draft>,
    pub(super) invocation: Option<Invocation>,
    /// The wait before the request is sent again, while it lasts (ADR 0040).
    pub(super) wait: Option<Wait>,
    /// Ends a running tool call (Esc).
    pub(super) cancel: Cancel,
    /// The Turn's calls on their way to its entries.
    pub(super) calls: Calls,
    /// Release the worker only after the entire console read has been handled.
    pub(super) handoff: Option<Handoff>,
    pub(super) started: Instant,
    #[cfg(test)]
    pub(super) fixed_now: Option<Instant>,
    /// The spinner's verb and whether it may show the tip row.
    pub(super) look: super::spinner::Look,
    /// When the Turn's rows were last drawn again: its start, a block's end or a resize. The tip
    /// row is decided then, as the comparator decides it when it draws them
    /// (fixtures/terminal/turn-spinner-row-120x40.json, spinner-settings-120x40.json).
    pub(super) redrawn: Instant,
    /// What the spinner row says of the Turn's replies.
    pub(super) progress: Progress,
    /// The text of the block being received, and of the reply's visible blocks.
    pub(super) block: String,
    pub(super) reply: String,
    /// How much of `reply` came before the request now out.
    pub(super) earlier: usize,
    /// The prompt of a call that asked while a panel the user opened during the Turn
    /// was open; it opens once that panel closes.
    pub(super) waiting: Option<Panel>,
    /// The text of the thinking block being received, and how long the Model came to it.
    pub(super) thought: Option<String>,
    pub(super) took: Duration,
    /// Stopped by Esc or Ctrl+C with a draft waiting: the Turn ends with its interruption row and keeps
    /// its prompt even before any reply content (fixtures/terminal/ctrlc-during-turn-120x40.json,
    /// ctrlc-turn-draft).
    pub(super) keep_prompt: bool,
    /// Whether a Cron job's prompt or a wake-up started the Turn, which the user did not type.
    pub(super) scheduled: bool,
    /// Whether the Turn tells of work that ended with the shell this Session comes from, and the
    /// journal does not hold its prompt yet.
    pub(super) untold: bool,
    /// The prompt of the wake-up that started the Turn, which the keepalive gives again.
    pub(super) wake: Option<String>,
    /// The Turn's route, for a background Session to ask about it once it ends.
    pub(super) report: Option<TitleRoute>,
}

impl Running {
    /// What the spinner's rows tell of the Turn at `now`, whose replies come to `tokens`.
    pub(super) fn working(&self, now: Instant, tokens: u64) -> Working<'_> {
        Working {
            look: &self.look,
            started: self.started,
            redrawn: self.redrawn,
            tokens,
            note: self.progress.thinking.note(now),
            awaited: false,
        }
    }
}

/// The calls of a conversation on their way to its entries, and what the group that ends these
/// waits for: the running Turn's, as their events come, and those of the records of an agent or of
/// a reopened Session, in the order of the records. Every entry of a reply and of a result comes
/// from here.
#[derive(Default)]
pub(super) struct Calls {
    /// The tool call being shown.
    pub(super) call: Option<Call>,
    /// The call whose block streams while the group's last call, which ran, keeps its rows
    /// ([`Call::rests`]).
    pub(super) coming: Option<Call>,
    /// Complete tool-use blocks waiting for their question, execution or refusal.
    pub(super) pending: Vec<Call>,
    /// The latest thinking that says something, until the text block after it stops.
    pub(super) thinking: Option<Thinking>,
    /// The words the user added to a Yes, drawn as a prompt row once the call's row collapses.
    pub(super) said: Option<String>,
    /// The files the calls of the last reply attached, named relative to the working directory,
    /// until the last of these calls ended.
    loaded: Vec<String>,
    /// What the active row of the group ending the transcript shows under its title after the
    /// calls folded into it: the latest command, file or pattern one of them named.
    pub(super) group_hint: Option<String>,
}

/// A wait before the running Turn's request is sent again, as its retry row shows it: the retry's
/// number and the most retries, when the request goes out, the label for what failed, and the
/// local time a rate limit resets, when the label names one.
pub(super) struct Wait {
    attempt: u32,
    max: u32,
    due: Instant,
    label: String,
    reset: Option<String>,
}

impl Wait {
    /// The wait `retrying` announced at `now`. The label is 'API error' for the first two retries
    /// and the Provider's error from the third, except that a rate limit the Provider names, or a
    /// refused connection, is named from the first (fixtures/terminal/error-401-120x40.json,
    /// rate-limit-unified-429-120x40.json and connection-error-120x40.json).
    pub(super) fn new(retrying: &Retrying, now: Instant) -> Wait {
        let (label, reset) = match &retrying.error {
            TurnError::Answered(answer) if answer.limit.is_some() => {
                let limit = answer.limit.as_ref().expect("a limit");
                (
                    format!("{} reached", limit_name(&limit.claim)),
                    limit.reset.map(reset_time),
                )
            }
            error @ TurnError::Unreachable(Connection::Refused) => (error_label(error), None),
            _ if retrying.attempt < 3 => ("API error".to_owned(), None),
            error => (error_label(error), None),
        };
        Wait {
            attempt: retrying.attempt,
            max: retrying.max_retries,
            due: now + retrying.delay,
            label,
            reset,
        }
    }

    /// The retry row at `now`: the label, the time left rounded up to whole seconds, as minutes
    /// and seconds from a minute on, with the reset time after it, or 'retrying…' once it is up,
    /// and the attempt (fixtures/terminal/retry-before-stream-120x40.json,
    /// retry-after-http-date-and-sixty-120x40.json).
    pub(super) fn row(&self, now: Instant) -> String {
        let left = self.due.saturating_duration_since(now);
        let countdown = match left.as_millis().div_ceil(1000) {
            0 => "retrying…".to_owned(),
            seconds => {
                let time = match seconds {
                    0..60 => format!("{seconds}s"),
                    _ => format!("{}m {}s", seconds / 60, seconds % 60),
                };
                let reset = self
                    .reset
                    .as_ref()
                    .map(|reset| format!(" ({reset})"))
                    .unwrap_or_default();
                format!("retrying in {time}{reset}")
            }
        };
        format!(
            "✻ {} · {countdown} · attempt {}/{}",
            self.label, self.attempt, self.max
        )
    }
}

/// The retry row's name for what failed: an error status and the Provider's message, or the
/// comparator's short name for a connection that failed.
fn error_label(error: &TurnError) -> String {
    match error {
        TurnError::Answered(answer) => format!("{} {}", answer.status, answer.message),
        TurnError::Unreachable(Connection::Dropped)
        | TurnError::Cut
        | TurnError::StreamStopped { partial: None, .. } => {
            "Connection dropped (ECONNRESET)".to_owned()
        }
        error => {
            let reason = failure::reason(error);
            reason
                .strip_prefix("API Error: ")
                .unwrap_or(&reason)
                .to_owned()
        }
    }
}

/// Suggest resending after server errors and retryable rate limits. Suppress that
/// suggestion when OpenCode gives a wait time or the Provider vetoes a 429 retry
/// (fixtures/terminal/x-should-retry-120x40.json and rate-limit-unified-429-120x40.json).
pub(super) fn resend_may_cure(answer: &turn::Answer) -> bool {
    match answer.status {
        429 => {
            answer.should_retry.as_deref() != Some("false")
                && failure::opencode_wait(answer).is_none()
        }
        status => status >= 500,
    }
}

/// A rate limit as the retry row names it, from the Provider's claim, its first letter capitalized
/// (fixtures/terminal/rate-limit-unified-429-120x40.json: five_hour; the others by static reading
/// of the comparator's names).
fn limit_name(claim: &str) -> String {
    let name = match claim {
        "five_hour" => "5-hour limit",
        "seven_day" => "weekly limit",
        "seven_day_opus" => "Opus limit",
        "seven_day_sonnet" => "Sonnet limit",
        "overage" => "usage credit limit",
        _ => "usage limit",
    };
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The local time `reset` (seconds since the Unix epoch) falls at, as the hour and am or pm, with
/// the minutes only when they are not zero: '7am', '3:45pm'.
fn reset_time(reset: u64) -> String {
    let (hour, minute) = process::local_time();
    let utc = process::now_ms() / 60_000 % 1440;
    let offset = (i64::from(hour) * 60 + i64::from(minute) - utc as i64).rem_euclid(1440);
    let local = ((reset / 60) as i64 + offset).rem_euclid(1440);
    let (hour, minute) = (local / 60, local % 60);
    let half = if hour < 12 { "am" } else { "pm" };
    let hour = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    match minute {
        0 => format!("{hour}{half}"),
        _ => format!("{hour}:{minute:02}{half}"),
    }
}

/// How long a thinking's text stays under the row of the call after it, once that call's block
/// stopped (fixtures/terminal/thinking-with-calls-120x40.json, `rules.main`).
const THOUGHT_SHOWN: Duration = Duration::from_secs(3);

/// A thinking block of the running Turn, which the active row of its group shows.
pub(super) struct Thinking {
    /// Its text on one line.
    text: String,
    pub(super) stopped: Instant,
    /// When the block of the next call stopped.
    called: Option<Instant>,
}

impl Thinking {
    /// Its rows under the group's while it is what the Turn does last: its markdown drawn, on one
    /// line (thinking-with-calls-120x40.json, main-long).
    pub(super) fn rows(&self, now: Instant, width: usize) -> Option<Laid> {
        let shown = |called: Instant| now.saturating_duration_since(called) < THOUGHT_SHOWN;
        if !self.called.is_none_or(shown) {
            return None;
        }
        let rows = markdown::rows(&self.text, width.saturating_sub(5).max(1));
        Some(Laid::pieces(&rows.join(" "), rows, "  ⎿  ", "     "))
    }
}

/// What the spinner row says of a running Turn's replies: the tokens they came to, and whether
/// the Model thinks (fixtures/terminal/spinner-token-count-120x40.json).
#[derive(Default)]
pub(super) struct Progress {
    counting: Counting,
    shown: Shown,
    pub(super) thinking: counting::Thinking,
    /// Whether any reply text came, the Model's thinking included.
    pub(super) written: bool,
    /// While a reply comes, when the row was last drawn under `prefersReducedMotion`, and the
    /// count it showed: the row then stands until a block starts or ends, or its words about the
    /// thinking change (spinner-token-count-120x40.json, reduced-motion).
    still: Option<(Instant, u64)>,
    note: Option<std::mem::Discriminant<Note>>,
}

impl Progress {
    /// Takes `event` at `now`: whether it can change the row, and whether it ended a thinking.
    pub(super) fn take(&mut self, event: &driver::Event, now: Instant) -> (bool, bool) {
        let mut ended = false;
        let mut drawn = false;
        match event {
            // Nothing counted changes yet.
            driver::Event::Requesting => {
                self.counting.request();
                return (false, false);
            }
            driver::Event::Part(part) => self.counting.take(part),
            driver::Event::Delta(Delta::BlockStart { thinking: true }) => {
                drawn = !self.thinking.going_on();
                self.thinking.begin(now);
            }
            driver::Event::Delta(Delta::BlockStart { thinking: false } | Delta::ToolStart(_)) => {
                drawn = true;
                ended = self.thinking.end(now);
            }
            driver::Event::Delta(Delta::BlockEnd | Delta::ToolUse(_)) => {
                drawn = !self.thinking.going_on();
            }
            driver::Event::Delta(Delta::Thinking(text)) => self.written |= !text.is_empty(),
            driver::Event::Delta(Delta::Text(text) | Delta::ToolInput(text)) => {
                self.written |= !text.is_empty();
                self.counting.wrote(text);
            }
            driver::Event::Replied(output) => {
                self.counting.reported(*output);
                ended = self.thinking.end(now);
                self.still = None;
            }
            _ => return (false, false),
        }
        self.shown.aim(self.counting.quarters(), now);
        if drawn {
            self.still = Some((now, self.counting.quarters()));
        }
        (true, ended)
    }

    /// The words about the thinking go by themselves: a row that stands is then drawn again.
    pub(super) fn tick(&mut self, now: Instant) {
        let note = self
            .thinking
            .note(now)
            .map(|note| std::mem::discriminant(&note));
        if std::mem::replace(&mut self.note, note) != note {
            if let Some(still) = &mut self.still {
                *still = (now, self.counting.quarters());
            }
        }
    }

    /// The tokens the row shows at `now`, on their way to those counted so far.
    pub(super) fn tokens(&self, now: Instant) -> u64 {
        counting::tokens(self.shown.at(now))
    }

    #[cfg(test)]
    pub(super) fn counted(&self) -> u64 {
        counting::tokens(self.counting.quarters())
    }

    /// The moment the row shows under `prefersReducedMotion`, and the tokens it shows then.
    pub(super) fn standing(&self, now: Instant) -> (Instant, u64) {
        let (at, count) = (self.still).unwrap_or((now, self.counting.quarters()));
        (at, counting::tokens(count))
    }
}

// The Turn holds the Actions lock while waiting for permission and for a server reply.
// Keep the display data by full name, which cannot be split unambiguously on "__".
pub(super) type McpTools = std::collections::BTreeMap<String, Arc<McpTool>>;

pub(super) struct McpTool {
    pub(super) server: String,
    pub(super) name: String,
    pub(super) title: Option<String>,
    pub(super) description: String,
    pub(super) workspace: String,
}

impl McpTool {
    pub(super) fn inventory(servers: &[tools::mcp::Server], places: &Places) -> McpTools {
        let mut inventory = McpTools::new();
        let workspace = places
            .root()
            .map(|root| view::shown_workspace(root, places.home.as_deref()))
            .unwrap_or_default();
        let workspace = web_permission_text(&workspace, false);
        for server in servers {
            let name = web_permission_text(&server.name, false);
            for tool in &server.tools {
                // The recorded echo definition has no title and appears as "Echo Tool".
                let mut label = tool.name.clone();
                if let (None, Some(first)) = (&tool.title, label.chars().next()) {
                    label.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
                }
                let description = tool.description.as_deref().unwrap_or_default();
                let display = Self {
                    server: name.to_string(),
                    name: web_permission_text(&label, false).into_owned(),
                    title: tool
                        .title
                        .as_deref()
                        .map(|s| web_permission_text(s, false).into_owned()),
                    description: web_permission_text(description, false).into_owned(),
                    workspace: workspace.to_string(),
                };
                inventory.insert(server.full_name(tool), Arc::new(display));
            }
        }
        inventory
    }

    // Split the available cells evenly, giving unused space back to the longer name.
    pub(super) fn pair(&self, tool: &str, room: usize) -> String {
        let cells = room.saturating_sub(3); // " — "
        let server =
            wrap::cells(&self.server).min((cells / 2).max(cells.saturating_sub(wrap::cells(tool))));
        let middle = |text: &str, n: usize| view::cut_path(text, n, n.saturating_sub(1) / 2);
        format!(
            "{} — {}",
            middle(&self.server, server),
            middle(tool, cells - server)
        )
    }

    pub(super) fn heading(&self, room: usize) -> String {
        let mut heading = self.pair(&self.name, room);
        if self.title.is_none() && wrap::cells(&heading) + 5 <= room {
            heading.push_str(" Tool");
        }
        heading
    }

    pub(super) fn remember(&self, first: &str, label: &str, room: usize) -> Vec<String> {
        // Keep the names together on a continuation row on narrow screens.
        let mut rows = Vec::new();
        let prefix = format!("{first}{label}");
        let inline = room.saturating_sub(wrap::cells(label) + 1);
        let (prefix, available) = if inline < 8 + 3 + 8 {
            rows.push(prefix);
            (" ".repeat(CHOICE_INDENT), room)
        } else {
            (format!("{prefix} "), inline)
        };
        let names = self.pair(&self.name, available);
        let remaining = available.saturating_sub(wrap::cells(&names));
        let mut row = format!("{prefix}{names}");
        if remaining > 0 {
            row.push_str(&view::cut(
                &format!(" commands in {}", self.workspace),
                remaining,
            ));
        }
        rows.push(row);
        rows
    }
}

pub(super) struct CallContext<'a> {
    /// The time and Model an Agent call is stamped with in the detailed view.
    pub(super) label: &'a dyn Fn() -> String,
    pub(super) places: Option<&'a Places>,
    pub(super) mcp: &'a McpTools,
    /// The screen-reader mode draws the Turn ([`Call::flat`]).
    pub(super) flat: bool,
}

impl Running {
    /// The shell has completed this call but has yet to receive its result.
    pub(super) fn entered_plan(&self) -> Option<&str> {
        (self.calls.call.as_ref())
            .filter(|call| call.phase == Phase::PlanEntered)
            .map(|call| call.id.as_str())
    }

    /// A compaction between the Turn's rounds left `summary` and what `reply` starts. The
    /// fullscreen renderer keeps every row of the Turn ([`Calls::compacted`]); the classic one's
    /// screen starts at its `banner` and the last round
    /// (fixtures/context/auto-compact-screen-120x40.json, the tool and rounds launches). The
    /// `points` counted from the history it replaced: the journal restores them. Gives the place
    /// of an entry put above others.
    pub(super) fn compacted(
        &mut self,
        banner: Option<Entry>,
        summary: String,
        reply: Option<Message>,
        transcript: &mut Entries,
        points: &mut Vec<Point>,
    ) -> Option<usize> {
        for point in points.iter_mut() {
            point.history = None;
        }
        let reply = reply.as_ref();
        let Some(banner) = banner else {
            return self.calls.compacted(summary, reply, transcript, points);
        };
        self.calls.collapse_call(transcript);
        let end = transcript.len();
        super::super::rewind::replace_compacted(transcript, points, banner, summary, reply, end);
        None
    }

    pub(super) fn close_log(&self) -> Vec<Message> {
        let mut log = self.log.lock().unwrap_or_else(|p| p.into_inner());
        log.closed = true;
        journal::history(&log.records)
    }

    /// The block being received ended, and with it the group before it: it joins the reply and is
    /// drawn, unless it holds only whitespace.
    pub(super) fn end_block(
        &mut self,
        transcript: &mut Entries,
        model: Option<&str>,
        preferences: &Preferences,
    ) {
        let block = std::mem::take(&mut self.block);
        let label = model.map(|id| format!("{} {id}", preferences.clock(true)));
        if !is_blank(&block) {
            self.reply.push_str(&block);
        }
        self.calls.reply(block, label, transcript);
    }

    /// The Turn goes on from a reply that stopped before it was finished (`why`), which `notice`
    /// tells under what came of it.
    pub(super) fn going_on(
        &mut self,
        (why, notice): (Unfinished, String),
        now: Instant,
        transcript: &mut Entries,
        model: Option<&str>,
        preferences: &Preferences,
    ) {
        // The rest of a call it cut does not come, nor does the end of a thinking block.
        self.calls.coming = None;
        (self.calls.call).take_if(|call| call.phase == Phase::Streaming);
        if let Some(text) = self.thought.take() {
            let took = std::mem::take(&mut self.took);
            self.calls.think(text, took, now, transcript);
        }
        // A withdrawn reply stays on the screen alone ([`Unfinished::kept`]), and so does the text
        // a refusal cut before its block ended.
        let kept = match why {
            Unfinished::NoCall => self.earlier,
            Unfinished::Refused => self.reply.len(),
        };
        self.end_block(transcript, model, preferences);
        self.reply.truncate(kept);
        transcript.push(Entry::Notice(notice));
    }
}

impl Calls {
    /// The same tool rows are due whether poll or replacement takes the event.
    pub(super) fn tool_event(
        &mut self,
        event: Event,
        now: Instant,
        context: CallContext<'_>,
        transcript: &mut Entries,
        usage: &mut SessionUsage,
    ) {
        match event {
            // A Task call draws nothing and leaves the call before it as it is.
            Event::Delta(Delta::ToolStart(tool)) if !grouped::is_task(&tool) => {
                let next = Call::streaming(tool, now, context.mcp);
                // The row of a group stays its last call's until the next one's block stopped
                // (fixtures/terminal/thinking-with-calls-120x40.json, main-silent).
                match self.call.as_ref().is_some_and(Call::rests) && next.counted().is_some() {
                    true => self.coming = Some(next),
                    false => {
                        let before = self.pending.last().and_then(Call::group_hint);
                        self.show(next, transcript);
                        if let (Some(call), Some(before)) = (&mut self.call, before) {
                            call.hint = Some(before);
                        }
                    }
                }
            }
            Event::Delta(Delta::ToolUse(call)) => {
                self.asked(&call, now, &context);
            }
            Event::AgentReply(text, calls) => {
                if let Some(call) = self.call.as_mut().filter(|call| call.tool == "Agent") {
                    call.result = Some(Call::agent_text(&text, call.flat));
                    call.agent_calls = calls;
                }
            }
            // Only the screen-reader mode reads them.
            Event::AgentAnswered(lines) => {
                let agent = |call: &&mut Call| call.flat && call.tool == "Agent";
                if let Some(call) = self.call.as_mut().filter(agent) {
                    call.agent_answered.extend(lines);
                }
            }
            // It comes once every call of its round is over, whose row goes before its own.
            Event::Messaged(text) => {
                self.collapse_call(transcript);
                transcript.extend(peers::replayed(&text).into_iter().flatten());
            }
            Event::AgentDone(done) => {
                if let Some(call) = self.call.as_mut().filter(|call| call.tool == "Agent") {
                    call.done = Some(done);
                }
            }
            Event::Running(id) => {
                let beside = |call: &&mut Call| call.id == id && grouped::is_task(&call.tool);
                if let Some(call) = self.pending.iter_mut().find(beside) {
                    call.begin_execution(now);
                } else if let Some(call) = self.select(&id, transcript) {
                    call.begin_execution(now);
                }
            }
            Event::Answered {
                id,
                report,
                content,
                failed,
                hook,
            } => self.answered(&id, &report, (&content, hook), failed, transcript, usage),
            Event::Notice(text) => transcript.push(Entry::Notice(text)),
            Event::Loaded(files) => self.attached(files, transcript),
            _ => {}
        }
    }

    /// Takes the `summary` of a compaction between the rounds of a Turn or after it, which keeps
    /// what `reply` starts: it goes above that, live and as the records of a Session are read
    /// (fixtures/context/compact-detail-thinking-120x40.json). Gives the place of an entry put
    /// above others.
    pub(super) fn compacted(
        &mut self,
        summary: String,
        reply: Option<&Message>,
        transcript: &mut Entries,
        points: &mut [Point],
    ) -> Option<usize> {
        use super::super::rewind;
        // The round's last call is drawn under the entries until the next one: when these draw
        // nothing else of the round, the summary goes above that call once it joins them.
        let ran =
            |call: &&mut Call| call.phase == Phase::Ran && rewind::makes_call(reply, &call.id);
        let others = match self.call.as_mut().filter(ran) {
            Some(call) => {
                let others = reply.map(|reply| rewind::without_call(reply, &call.id));
                if rewind::kept_from(transcript, others.as_ref()).0 == transcript.len() {
                    call.summary = Some(summary);
                    return None;
                }
                others
            }
            None => {
                self.collapse_call(transcript);
                reply.cloned()
            }
        };
        let end = transcript.len();
        rewind::insert_summary(transcript, points, summary, others.as_ref(), end)
    }

    /// Takes the whole of `call`, whose block stopped: it waits for its result.
    pub(super) fn asked(&mut self, call: &ToolUse, now: Instant, context: &CallContext<'_>) {
        let mut shown = self
            .coming
            .take()
            .or_else(|| self.call.take_if(|call| call.phase == Phase::Streaming))
            .unwrap_or_else(|| Call::streaming(call.name.clone(), now, context.mcp));
        if let Some(thinking) = &mut self.thinking {
            thinking.called.get_or_insert(now);
        }
        shown.describe(call, context.places);
        shown.flat = context.flat;
        if call.name == "Agent" {
            let prompt = call.text("prompt").unwrap_or("");
            let prompt = match context.flat {
                true => Call::agent_text(prompt, true),
                false => web_permission_text(prompt, true).into_owned(),
            };
            shown.agent = Some((prompt, (context.label)()));
        }
        // A pending Write can be rejected before it gets a prompt of its own.
        if call.name == "Write" {
            if let Some(path) = call.file_path() {
                shown.change = tools::Change::recorded(call, path.into(), None);
            }
        }
        shown.phase = Phase::Stopped;
        self.pending.push(shown);
    }

    /// The call whose rows the running Turn shows: of a group whose last call ran, the next one
    /// once its block stopped.
    pub(super) fn shown_call(&self) -> Option<&Call> {
        let mut pending = (self.pending.iter()).filter(|call| !grouped::is_task(&call.tool));
        match &self.call {
            Some(call) if call.rests() => pending
                .next()
                .filter(|next| next.counted().is_some())
                .or(Some(call)),
            Some(call) => Some(call),
            None => pending.next_back(),
        }
        .filter(|call| call.shows_running())
    }

    /// Whether a call of the open group ran, whose rows stand for it.
    pub(super) fn begun(&self) -> bool {
        self.call.as_ref().is_some_and(Call::rests)
    }

    /// Whether the Turn's last thinking is the end of the group ending the transcript, whose last
    /// entry is `last`.
    pub(super) fn thinks(&self, last: Option<&Entry>) -> bool {
        self.thinking.is_some()
            && matches!(last, Some(Entry::Group(members)) if members.last().is_some_and(Folded::is_thought))
    }

    /// The members of the group ending the transcript, whose last entry is `last`, and of what
    /// came after the call that ran last.
    pub(super) fn open<'a>(
        &'a self,
        last: Option<&'a Entry>,
    ) -> impl Iterator<Item = &'a Folded> + Clone {
        let after = self.call.iter().flat_map(|call| &call.after);
        last.into_iter().chain(after).flat_map(|entry| match entry {
            Entry::Group(members) => members.as_slice(),
            _ => &[],
        })
    }

    /// What the group ending the transcript, whose last entry is `last`, comes to with the call
    /// that ran last, what came after that call and the calls that wait, for its active row.
    pub(super) fn counts(&self, last: Option<&Entry>) -> grouped::Counts {
        let folded = self.open(last);
        let calls: Vec<_> = (self.call.iter().chain(&self.pending))
            .filter_map(Call::counted)
            .collect();
        let mut counts = grouped::Counts::default();
        counts.add(folded.chain(&calls));
        counts
    }

    /// Takes the end of a block of a reply's text, stamped with `label`, and with it the end of the
    /// group before it. One that holds only whitespace draws nothing.
    pub(super) fn reply(&mut self, text: String, label: Option<String>, transcript: &mut Entries) {
        self.collapse_call(transcript);
        self.thinking = None;
        if !is_blank(&text) {
            transcript.push(Entry::Reply { text, label });
        }
    }

    /// Takes the end of a thinking block with `text`, which the Model came to in `took`: it joins
    /// the group that is open, after the call that ran last, or starts one. Thinking that says
    /// nothing draws nothing.
    pub(super) fn think(
        &mut self,
        text: String,
        took: Duration,
        now: Instant,
        transcript: &mut Entries,
    ) {
        if is_blank(&text) {
            return;
        }
        if !self
            .call
            .as_ref()
            .is_some_and(|call| call.rests() || call.phase == Phase::Declined)
        {
            self.collapse_call(transcript);
        }
        self.thinking = Some(Thinking {
            text: text.split_whitespace().collect::<Vec<_>>().join(" "),
            stopped: now,
            called: None,
        });
        let thought = Folded::thought(text, took);
        match &mut self.call {
            Some(call) => call.after.push(Entry::Group(vec![thought])),
            None => join(thought, transcript),
        }
    }

    /// Calls run in sequence, even when their blocks arrived in one reply. A completed
    /// call collapses before the next one, while amended refusals stay in the group.
    pub(super) fn show(&mut self, mut next: Call, transcript: &mut Entries) {
        if let Some(previous) = self.call.take_if(|call| call.phase == Phase::Declined) {
            next.declined = previous.declined;
            for left in previous.after {
                leave(left, transcript);
            }
        }
        self.collapse_call(transcript);
        let calls = |member: &Folded| {
            use grouped::Kind::{Compacted, Unshown};
            !matches!(member.kind, Unshown | Compacted) && !member.is_thought()
        };
        if matches!(transcript.last(), Some(Entry::Group(members)) if members.iter().any(calls)) {
            next.hint.clone_from(&self.group_hint);
        }
        self.call = Some(next);
    }

    pub(super) fn select(&mut self, id: &str, transcript: &mut Entries) -> Option<&mut Call> {
        if let Some(at) = self.pending.iter().position(|call| call.id == id) {
            let next = self.pending.remove(at);
            self.show(next, transcript);
        }
        self.call.as_mut().filter(|call| call.id == id)
    }

    /// The call ended as `report`, with the result text its [`Event::Answered`] kept: one that ran
    /// stays until the reply after it ends; one the user refused leaves 'Did not run 1 call', one interrupted while
    /// running 'No result recorded for 1 call', each with its target and the interruption
    /// (fixtures/authorization/bash-prompt-deny-120x40.json,
    /// fixtures/terminal/esc-during-tool-call-120x40.json). A file change leaves its own rows at
    /// once (fixtures/authorization/edit-write-remaining-120x40.json,
    /// write-over-and-edit-failures-120x40.json): its call, and what it changed, what the user
    /// rejected or that it could not change the file. A tool Ryuzi does not have leaves its error
    /// under the rows or the prompt before it, with no blank row between. A call a PreToolUse
    /// hook blocked, which `hook` tells, leaves the rows of a denied call and the hook's reason
    /// (fixtures/extensions/pretooluse-refusal-and-hooks-panel-120x40.json, rows 8 to 11).
    pub(super) fn answered(
        &mut self,
        id: &str,
        report: &Report,
        (content, hook): (&str, bool),
        failed: bool,
        transcript: &mut Entries,
        usage: &mut SessionUsage,
    ) {
        if !self.answered_beside(id, report, content, failed, transcript) {
            self.leave_rows(id, report, (content, hook), failed, transcript, usage);
        }
        self.leave_loaded(transcript);
        // The words the user added to its Yes follow the rows it left as a prompt row. They wait
        // for those of a call that stays ([`Self::collapse_call`]).
        if self.call.is_none() {
            if let Some(line) = self.said.take() {
                transcript.push(Entry::prompt(line, Vec::new()));
            }
        }
    }

    /// What [`answered`](Self::answered) adds for the call itself.
    #[expect(
        clippy::cognitive_complexity,
        reason = "What a finished call leaves on the screen differs for nearly each tool and report, and each special case returns before the general rows."
    )]
    fn leave_rows(
        &mut self,
        id: &str,
        report: &Report,
        (content, hook): (&str, bool),
        failed: bool,
        transcript: &mut Entries,
        usage: &mut SessionUsage,
    ) {
        let Some(call) = self.select(id, transcript) else {
            return;
        };
        call.failed = failed;
        // A hook's block leaves the same rows under every tool, also one whose other refusals
        // are drawn by its own rows or by none.
        if hook && *report == Report::Denied {
            let mut rows = call.not_run();
            rows.extend(denied_rows(None, content));
            refuse(&call.id, Entry::Rows(rows), None, transcript);
            self.call = None;
            return;
        }
        // A name that cannot name an agent leaves the row under the calls before it
        // (fixtures/background/team-in-process-120x40.json, t-names `running`).
        if call.agent.is_some() && content.starts_with("<tool_use_error>InputValidationError") {
            transcript.push(Entry::Refusal("Invalid tool parameters".into()));
            self.call = None;
            return;
        }
        // A teammate's launch shows its call alone
        // (fixtures/background/team-in-process-120x40.json, t-life `go`).
        if call.agent.is_some() && !failed && content.starts_with(tools::team::SPAWNED) {
            let title = call.agent_title();
            transcript.push(match call.flat {
                // The screen-reader mode reads it as a call
                // (terminal/screen-reader-background-entries-120x40.json, teammate).
                true => Entry::OwnCall {
                    title,
                    result: Vec::new(),
                    detail: None,
                    margin: 0,
                    failed: false,
                },
                false => Entry::Rows(vec![format!("● {title}")]),
            });
            self.call = None;
            return;
        }
        // A teammate TaskStop stopped (fixtures/background/team-in-process-120x40.json, t-stop).
        let teammate = (call.tool == "TaskStop" && !failed)
            .then(|| tools::team::stopped_teammate(content))
            .flatten();
        if let Some(description) = teammate {
            let description = web_permission_text(&description, false);
            transcript.push(Entry::Rows(vec![
                "\u{25cf} Stop Task".into(),
                format!("  \u{23bf} \u{a0}{description} \u{b7} stopped"),
            ]));
            self.call = None;
            return;
        }
        // A call that started no sub-agent shows why under its row
        // (fixtures/background/agent-shell-offer-120x40.json, fork-false and fork-remote).
        if call.agent.is_some() && *report == Report::Refused && !disabled(unwrapped(content)) {
            let error = web_permission_text(unwrapped(content), false);
            let row = format!("● {}", call.agent_title());
            let result = format!("Error: {error}");
            transcript.push(match call.flat {
                // (terminal/screen-reader-tables-120x40.json, agent-unknown).
                true => Entry::Agent {
                    managed: false,
                    row,
                    done: None,
                    result: Some(result),
                    prompt: String::new(),
                    calls: Vec::new(),
                    label: String::new(),
                },
                false => Entry::Answered {
                    row,
                    result: vec![result],
                },
            });
            self.call = None;
            return;
        }
        if let Some(entry) = call.own_entry(report, content, failed) {
            transcript.push(entry);
            self.call = None;
            return;
        }
        let ran = matches!(report, Report::Ran { .. });
        if let Some((prompt, label)) = call.agent.take_if(|_| ran) {
            let result = if failed {
                let shown = Call::agent_text(content, call.flat);
                Some(match content {
                    // The person stopped the sub-agent alone (fixtures/background/
                    // agent-switch-rows-120x40.json, row-x), and a row of its own names the
                    // worktree it left.
                    _ if content.lines().next() == Some(INTERRUPTED) => INTERRUPTION.to_owned(),
                    // A teammate that wanted a pane shows as the error it is
                    // (fixtures/background/teammate-mode-120x40.json, t-tmux and t-iterm2).
                    _ if tools::team::pane_refused(content) => format!("Error: {shown}"),
                    _ => shown,
                })
            } else {
                // One that went on in the background replied before, too.
                call.result.take().filter(|_| call.done.is_some())
            };
            transcript.push(Entry::Agent {
                managed: false,
                row: format!("● {}", call.agent_title()),
                done: call.done.take(),
                result,
                prompt,
                calls: std::mem::take(&mut call.agent_answered),
                label,
            });
            self.call = None;
            return;
        }
        // A Workflow call leaves its own rows at once, which then follow its run
        // (workflow-shell-120x40.json).
        if let Some(titles) = call.workflow.clone() {
            transcript.push(super::workflows::entry(titles, report, content, failed));
            self.call = None;
            return;
        }
        if call.tool == "AskUserQuestion" {
            super::super::question::error(report, content, transcript);
            self.call = None;
            return;
        }
        if call.tool == "ExitPlanMode" {
            super::super::plan::error(report, content, transcript);
            self.call = None;
            return;
        }
        // ListAgents shows no row, SendMessage only its result's
        // (fixtures/background/list-agents-command-120x40.json, sends).
        if messaging::is_tool(&call.tool) {
            let ran = match report {
                Report::Ran { .. } => Some(true),
                Report::Refused => Some(false),
                _ => None,
            };
            if let Some(rows) = message_rows(&call.tool, ran, content) {
                transcript.extend(rows.map(Entry::Refusal));
                self.call = None;
                return;
            }
        }
        if call.tool == tools::plan::ENTER.name {
            match report {
                Report::Ran { .. } => transcript.push(entry_rows(Entering::Entered)),
                // The stopped batch determines whether the marker shares the result.
                Report::Rejected => return,
                _ => super::super::plan::error(report, content, transcript),
            }
            self.call = None;
            return;
        }
        if call.tool == "ToolSearch" {
            search_error(content, transcript);
            self.call = None;
            return;
        }
        if let Some(entry) = call.refused_skill(report, content) {
            transcript.push(entry);
            self.call = None;
            return;
        }
        // A task that does not exist: the comparator runs the call and shows nothing of it
        // (grouped-other-tools-120x40.json, fails c3), where Ryuzi refuses it.
        if grouped::is_task(&call.tool) && *report == Report::Refused && no_such_task(content) {
            call.failed = false;
            call.phase = Phase::Ran;
            return;
        }
        // ScheduleWakeup shows no row (fixtures/background/loop-120x40.json, tty-noop).
        if call.tool == tools::wakeup::NAME {
            self.call = None;
            return;
        }
        // A Cron call that ran shows its call and what it did at once: CronCreate's job and next
        // run, CronList's jobs (fixtures/background/cron-fire-120x40.json, schedule and list), or
        // why it failed (not measured).
        if let (Some(title), Report::Worktree { record, .. }) = (&call.scheduling, report) {
            let title = format!("● {}", web_permission_text(title, false));
            if let Some(error) = record.as_str() {
                transcript.push(Entry::Answered {
                    row: title,
                    result: vec![error.to_owned()],
                });
            } else {
                let now = process::now_ms() as i64;
                let zone = &process::local_offset_ms;
                let shown = tools::cron::shown_rows(&call.tool, record, now, zone);
                let mut rows = vec![title];
                for (index, row) in shown.iter().enumerate() {
                    let lead = if index == 0 { "  ⎿ \u{a0}" } else { "     " };
                    rows.push(format!("{lead}{}", web_permission_text(row, false)));
                }
                transcript.push(Entry::SuccessfulCall(rows));
            }
            self.call = None;
            return;
        }
        // A worktree call shows the interruption under a question that got no Yes
        // (fixtures/background/worktree-shell-120x40.json, discard-no).
        if let (Some(title), Report::Rejected) = (&call.own, report) {
            if tools::worktree::is_tool(&call.tool) {
                transcript.push(Entry::Answered {
                    row: format!("● {title}"),
                    result: vec![INTERRUPTION.to_owned()],
                });
                self.call = None;
                return;
            }
        }
        // A monitor that started shows its call and its task with the timeout in force at once
        // (fixtures/background/bg-monitor-tty-120x40.json, MON_T1: '● Monitor(m)' and '⎿  Monitor
        // started · task {taskId} · timeout 10s').
        if let (Some(timeout), Report::Ran { .. }, false) = (&call.timeout, report, failed) {
            let task = content
                .split_once("task ")
                .and_then(|(_, rest)| rest.split(|c: char| !c.is_ascii_alphanumeric()).next());
            if let Some(task) = task.filter(|task| !task.is_empty()) {
                let description = call.description.as_deref().unwrap_or_default();
                transcript.push(Entry::SuccessfulCall(vec![
                    format!("● Monitor({})", web_permission_text(description, false)),
                    format!("  ⎿ \u{a0}Monitor started · task {task} · timeout {timeout}"),
                ]));
                self.call = None;
                return;
            }
        }
        if matches!(report, Report::Ran { .. }) {
            if let Some(entry) = call.told_by_input(content) {
                transcript.push(entry);
                self.call = None;
                return;
            }
        }
        // A command whose changes to files are shown stands by itself, with them.
        if let Report::Ran {
            shell: Some(ShellRun {
                diff: Some(diff), ..
            }),
            ..
        } = report
        {
            let change = call.changed_files(content, diff, transcript);
            transcript.push(Entry::ShellChange(Box::new(change)));
            self.call = None;
            return;
        }
        let header = call.header();
        match (report, header) {
            (Report::Ran { change, grant, .. }, Some(header)) => {
                transcript.push(match change {
                    Some(_) if *grant == permission::Grant::PlanFile => {
                        let rows =
                            vec!["● Updated plan".into(), "  ⎿ \u{a0}/plan to preview".into()];
                        match failed {
                            false => Entry::SuccessfulCall(rows),
                            true => Entry::Rows(rows),
                        }
                    }
                    Some(change) => call.changed(header, change, usage),
                    None => Entry::Rows(vec![format!("● {header}")]),
                });
                self.call = None;
                return;
            }
            (Report::Rejected, Some(header))
                if call.phase == Phase::Asking
                    || call.phase == Phase::Stopped && call.tool == "Write" =>
            {
                if let Some(rejected) = call.rejected() {
                    let mut rows = vec![format!("● {header}")];
                    rows.extend(rejected);
                    transcript.push(Entry::Rows(rows));
                    self.call = None;
                    return;
                }
            }
            // An input check's error is not shown, but for an Edit of a file that does not exist
            // or that the Session never read (evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case
            // refusal-rows; the rows by static reading of the comparator's bundle,
            // chunk-2b7sfn90.js for Edit, chunk-bf09em2v.js for Write); a change that no longer
            // applies shows its error (evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, case
            // stale-write).
            (Report::Refused, Some(header)) => {
                transcript.push(call.not_changed(header, content));
                self.call = None;
                return;
            }
            // A notebook an Edit deny rule denies shows the denial under its call
            // (fixtures/authorization/notebook-edit-more-120x40.json, case rules-and-positions).
            (Report::Denied, Some(header))
                if call.tool == "NotebookEdit" && content.starts_with("Permission to edit ") =>
            {
                transcript.push(Entry::Answered {
                    row: format!("● {header}"),
                    result: vec![format!("Error: {content}")],
                });
                self.call = None;
                return;
            }
            (Report::Refused, None)
                if call.removed_by_rule(content)
                    || !tools::TOOLS.iter().any(|tool| tool.name == call.tool) =>
            {
                let removed = call.removed_by_rule(content);
                let error = web_permission_text(unwrapped(content), false);
                match transcript.last_mut() {
                    Some(
                        Entry::Rows(rows)
                        | Entry::SuccessfulCall(rows)
                        | Entry::FileChange { rows, .. }
                        | Entry::FileError { rows, .. },
                    ) => rows.push(format!("  ⎿ \u{a0}{error}")),
                    // The classic renderer also draws it directly under what precedes it
                    // (grouped-other-tools-120x40.json, classic-denied).
                    _ if removed => transcript.extend(call_error(content)),
                    // Under any other entry a long error wraps, as a result does
                    // (fixtures/background/bg-mcp-check-120x40.json).
                    _ => transcript.push(Entry::Refusal(error.into_owned())),
                }
                self.call = None;
                return;
            }
            _ => {}
        }
        match report {
            // A worktree call and a Workflow call left their rows above.
            Report::Ran { .. } | Report::Worktree { .. } | Report::Workflow { .. } => {
                call.phase = Phase::Ran;
                call.keep_result(content);
            }
            Report::Mcp { .. } => {
                call.phase = Phase::Ran;
                call.result = Some(web_permission_text(content, false).into_owned());
            }
            Report::Searched { requests, .. } => {
                let status = match requests {
                    0 => "Did no searches".to_owned(),
                    1 => "Did 1 search".to_owned(),
                    n => format!("Did {n} searches"),
                };
                transcript.push(Entry::SuccessfulCall(vec![
                    format!("● {}", call.web_title()),
                    format!("  ⎿ \u{a0}{status}"),
                ]));
                self.call = None;
            }
            Report::Fetched { receipt, .. } => {
                transcript.push(Entry::SuccessfulCall(vec![
                    format!("● {}", call.web_title()),
                    format!(
                        "  ⎿ \u{a0}Received {} bytes ({})",
                        receipt.bytes, receipt.status,
                    ),
                ]));
                self.call = None;
            }
            // After calls refused with the user's words, count the group before considering
            // the single-search summary (bash-prompt-amend-120x40.json, Esc).
            Report::Rejected
                if call.tool != "Read"
                    && call.phase != Phase::Running
                    && call.declined.is_some() =>
            {
                refuse(
                    &call.id,
                    Entry::Rows(call.refused_after_declined()),
                    None,
                    transcript,
                );
                self.call = None;
            }
            Report::Rejected
                if call.tool == "Read"
                    || (call.pattern.is_some() && call.phase == Phase::Asking) =>
            {
                refuse(&call.id, call.rejected_read(), None, transcript);
                self.call = None;
            }
            Report::Rejected if tools::is_web_tool(&call.tool) => {
                transcript.push(Entry::Rows(vec![
                    format!("● {}", call.web_title()),
                    format!("  ⎿ \u{a0}{INTERRUPTION}"),
                ]));
                self.call = None;
            }
            Report::Rejected => {
                let left = match call.phase {
                    Phase::Running | Phase::Stopped => call.unfinished(),
                    _ => Entry::Rows(call.stopped("Did not run 1 call")),
                };
                let opened = call.expanded_title();
                refuse(&call.id, left, opened, transcript);
                self.call = None;
            }
            // A call refused with the user's words stays in its group, which the next call's
            // rows count; the Turn goes on (bash-prompt-amend-120x40.json, the steps).
            Report::Declined => {
                let target = call.target();
                call.declined.get_or_insert((target, 0)).1 += 1;
                call.phase = Phase::Declined;
            }
            // bash-shapes-follow-ups-120x40.json, d-deny-edit-tty and d-deny-read-tty.
            Report::RedirectionDenied(source) => {
                let mut rows = match call.command.as_deref() {
                    Some(command) if command.starts_with("cat < ") => {
                        vec!["  Read 1 file".to_owned()]
                    }
                    _ => call.not_run(),
                };
                rows.extend(denied_rows(Some(*source), content));
                refuse(&call.id, Entry::Rows(rows), None, transcript);
                self.call = None;
            }
            // A missing Read counts as a failed member (result-kinds-120x40.json, missing).
            // The screen reader also groups refused searches (screen-reader-questions-and-groups).
            Report::Refused
                if call.tool == "Read" && content.contains(tools::MISSING_FILE)
                    || call.flat && (call.tool == "Read" || call.pattern.is_some()) =>
            {
                call.failed = true;
                call.phase = Phase::Ran;
                call.keep_result(content);
            }
            Report::Denied | Report::Refused => {
                refuse(&call.id, Entry::Rows(call.not_run()), None, transcript);
                self.call = None;
            }
        }
    }

    /// A call that ran collapses to one row naming what ran, once the reply after it ends
    /// (fixtures/terminal/thinking-and-tool-blocks-120x40.json: 'Ran 1 shell command'), with a
    /// row under it for each file a read attached (fixtures/context/
    /// interactive-instruction-layouts-120x40.json: '⎿  Loaded child\CLAUDE.md', ADR 0026), and
    /// the words the user added to its Yes as a prompt row
    /// (fixtures/authorization/bash-prompt-amend-120x40.json, the Yes case). A call refused with
    /// the user's words and followed by no other call leaves its not-run rows then (not
    /// measured).
    pub(super) fn collapse_call(&mut self, transcript: &mut Entries) {
        if let Some(call) = self.call.take_if(|call| call.phase == Phase::Declined) {
            refuse(&call.id, Entry::Rows(call.not_run()), None, transcript);
            for left in call.after {
                leave(left, transcript);
            }
            return;
        }
        if let Some(mut call) = self.call.take_if(|call| call.phase == Phase::Ran) {
            let joins = matches!(
                transcript.last(),
                Some(Entry::Group(members))
                    if !grouped::silent(members) && !grouped::closed(members)
            );
            if let Some(summary) = call.summary.take() {
                match transcript.last_mut() {
                    Some(Entry::Group(members)) if joins && call.kind().is_some() => {
                        members.push(grouped::Folded::compacted(&summary));
                    }
                    _ => transcript.push(Entry::Summary(summary)),
                }
            }
            call.record_run(transcript);
            if let Some(Entry::Group(_)) = transcript.last() {
                let hint = call.group_hint();
                if !joins || hint.is_some() {
                    self.group_hint = hint;
                }
            }
            for left in std::mem::take(&mut call.after) {
                leave(left, transcript);
            }
            if let Some(line) = self.said.take() {
                transcript.push(Entry::prompt(line, Vec::new()));
            }
        }
    }

    /// Takes the call `id` out, after the rows of the call before it.
    fn take(&mut self, id: &str, transcript: &mut Entries) -> Option<Call> {
        if let Some(call) = self.call.take_if(|call| call.id == id) {
            return Some(call);
        }
        let at = self.pending.iter().position(|call| call.id == id)?;
        self.collapse_call(transcript);
        Some(self.pending.remove(at))
    }

    /// The call `id` was not run, since the user refused or stopped one before it, or replaced the
    /// Turn.
    pub(super) fn cancelled(&mut self, id: &str, transcript: &mut Entries) {
        let Some(call) = self.take(id, transcript) else {
            return;
        };
        let left = match call.tool.as_str() {
            tool if tool == tools::wakeup::NAME => return,
            tool if tool == tools::plan::ENTER.name => entry_rows(Entering::Interrupted),
            _ => Entry::Rows(call.not_run()),
        };
        refuse(&call.id, left, None, transcript);
        self.leave_loaded(transcript);
    }

    /// Takes the `files` a read attached. Their rows follow those of the last call of its reply
    /// (fixtures/terminal/reopened-call-kinds-120x100.json, loaded).
    pub(super) fn attached(&mut self, files: Vec<String>, transcript: &mut Entries) {
        self.loaded.extend(files);
        self.leave_loaded(transcript);
    }

    fn leave_loaded(&mut self, transcript: &mut Entries) {
        if !self.pending.is_empty() {
            return;
        }
        for file in std::mem::take(&mut self.loaded) {
            let left = Entry::Group(vec![Folded::loaded(&file)]);
            match &mut self.call {
                Some(call) => call.after.push(left),
                None => leave(left, transcript),
            }
        }
    }

    /// The calls that wait were not run ([`cancelled`](Self::cancelled)).
    pub(super) fn cancel_pending(&mut self, transcript: &mut Entries) {
        while let Some(next) = self.pending.first() {
            let id = next.id.clone();
            self.cancelled(&id, transcript);
        }
    }

    /// The Turn ended, or its Session, with no result of the call `id`
    /// (fixtures/sessions/killed-action-continue-120x40.json).
    pub(super) fn unrecorded(&mut self, id: &str, transcript: &mut Entries) {
        let Some(mut call) = self.take(id, transcript) else {
            return;
        };
        let left = match call.tool == tools::plan::ENTER.name {
            true => entry_rows(Entering::Interrupted),
            false => call.unfinished(),
        };
        refuse(&call.id, left, call.expanded_title(), transcript);
        self.leave_loaded(transcript);
    }

    /// The EnterPlanMode call the user refused leaves its row, which how the Turn went on decides.
    pub(super) fn stayed_out_of_plan(&mut self, entering: Entering, transcript: &mut Entries) {
        let refused = |call: &mut Call| call.tool == tools::plan::ENTER.name;
        if self.call.take_if(refused).is_some() {
            transcript.push(entry_rows(entering));
            self.leave_loaded(transcript);
        }
    }

    /// The call `id`, whose rows its own dialog leaves, takes no others.
    pub(super) fn withdraw(&mut self, id: &str, transcript: &mut Entries) {
        self.take(id, transcript);
    }

    /// A Task call that ran, or was refused for its input or by a rule, takes no call's place
    /// (fixtures/terminal/grouped-other-tools-120x40.json): the call before it stays as it is
    /// drawn, and what this one leaves goes after that call's rows. False for any other call or
    /// outcome, which is drawn as any tool's.
    fn answered_beside(
        &mut self,
        id: &str,
        report: &Report,
        content: &str,
        failed: bool,
        transcript: &mut Entries,
    ) -> bool {
        let beside = |call: &Call| call.id == id && grouped::is_task(&call.tool);
        let Some(at) = self.pending.iter().position(beside) else {
            return false;
        };
        let ran = match report {
            Report::Ran { .. } => !failed,
            Report::Refused => no_such_task(content),
            _ => return false,
        };
        let left = match ran {
            true => (self.pending[at].folded()).map(|member| Entry::Group(vec![member])),
            false => call_error(content),
        };
        let Some(left) = left else {
            return false;
        };
        self.pending.remove(at);
        match self.call.as_mut().filter(|call| call.phase == Phase::Ran) {
            Some(before) => before.after.push(left),
            None => leave(left, transcript),
        }
        true
    }
}

/// What the rows of a running call take besides the call.
pub(super) struct Active {
    pub(super) now: Instant,
    pub(super) width: usize,
    /// How long the shell command has run and the lines it wrote, once that shows.
    pub(super) time: Option<(String, String)>,
    /// A row offers to move the shell command to the background ([`AtWork`]).
    pub(super) moves: bool,
    /// Write calls wait after it, whose rows come under its own
    /// (fixtures/authorization/edit-write-remaining-120x40.json).
    pub(super) batch: bool,
    /// Its mark stands (reduced-motion-120x40.json).
    pub(super) still: bool,
    /// Its row counts its group in every phase ([`AtWork`]).
    pub(super) counted: bool,
    /// What its group comes to with it and the calls that wait
    /// (thinking-with-calls-120x40.json).
    pub(super) counts: grouped::Counts,
    /// A call of its group ran before it (thinking-with-calls-120x40.json, main-silent).
    pub(super) begun: bool,
    /// The rows of the thinking before it while they stand in for its target
    /// (thinking-with-calls-120x40.json, main-worded).
    pub(super) thinking: Option<Laid>,
}

/// The running Turn's tool call: its tool, command and description, or file as shown, once its
/// block stopped, how far it got, and when it started, which its row's blinking counts from.
pub(super) struct Call {
    pub(super) server: Option<String>,
    pub(super) result: Option<String>,
    /// Prompt and time/model label for the detailed transcript.
    agent: Option<(String, String)>,
    agent_calls: Vec<String>,
    /// The sub-agent's answered calls with their results ([`super::super::reader::child_lines`]).
    agent_answered: Vec<String>,
    /// The type of sub-agent the call names, but for the general one.
    agent_kind: Option<String>,
    /// What the sub-agent that ran within the call came to ([`Call::agent_done`]).
    pub(super) done: Option<String>,
    /// An Agent call of the fork type.
    forks: bool,
    pub(super) move_drawn: bool,
    pub(super) move_pending: bool,
    pub(super) id: String,
    pub(super) tool: String,
    skill: Option<String>,
    command: Option<String>,
    /// The Workspace a command ran in, which the files it changed are named from.
    root: Option<std::path::PathBuf>,
    description: Option<String>,
    file: Option<String>,
    /// The file it names, from the folder the Session worked in then.
    resolved: Option<std::path::PathBuf>,
    detail_target: Option<String>,
    tool_path: Option<String>,
    /// The lines a Write's or an Edit's input adds and removes, which the focus view counts.
    named_lines: (usize, usize),
    cell_id: Option<String>,
    web_target: Option<String>,
    /// A Monitor call's timeout in force in the shell, as its start row shows it.
    timeout: Option<String>,
    /// A Cron call's row, as it shows once it ran.
    scheduling: Option<String>,
    /// A Workflow call's row, compact and as the detailed transcript shows it.
    workflow: Option<(String, String)>,
    /// The row of a call that is named and joins no group ([`own_calls`]).
    pub(super) own: Option<String>,
    pub(super) pattern: Option<String>,
    pub(super) phase: Phase,
    started: Instant,
    /// The worker starts after streaming and any permission wait. Blinking starts earlier.
    execution_started: Option<Instant>,
    /// What the Task calls answered while this call is drawn leave after it
    /// ([`Calls::answered_beside`]).
    pub(super) after: Vec<Entry>,
    /// The summary of a compaction that keeps this call, which goes above it.
    summary: Option<String>,
    /// The calls of the group refused with the user's words: the first one's target, and how
    /// many.
    declined: Option<(Option<String>, usize)>,
    /// The change a Write or an Edit that asked proposed, and its line diff as its prompt worked
    /// it out ([`preview_hunks`]).
    pub(super) change: Option<tools::Change>,
    pub(super) hunks: Vec<Hunk>,
    /// The call itself, where its own input is all that tells what it did
    /// ([`Call::told_by_input`]).
    pub(super) by_input: Option<ToolUse>,
    /// Whether nothing tells where in the file the lines of its change stand.
    unplaced: bool,
    /// Whether it ran with an error result.
    pub(super) failed: bool,
    /// The latest hint of the group this call may join, which it shows under its row for want of
    /// its own ([`Calls::group_hint`]).
    hint: Option<String>,
    /// The screen-reader mode draws the call, which then groups as the reference groups without
    /// its fullscreen renderer ([`Call::kind`]).
    pub(super) flat: bool,
}

impl Call {
    /// The call's tool and what it acts on, as the screen-reader mode names them.
    pub(super) fn reader_name(&self) -> String {
        if let Some(title) = &self.own {
            return super::super::reader::own_title(title);
        }
        // Without its description, as while its block streams, it is read by its tool alone
        // (chunk-d6s07s7y.js `JCc`).
        if self.tool == "Agent" && self.description.is_some() {
            return super::super::reader::own_title(&self.agent_title());
        }
        let target = [
            &self.command,
            &self.file,
            &self.tool_path,
            &self.pattern,
            &self.web_target,
            &self.description,
        ]
        .into_iter()
        .flatten()
        .next();
        match target {
            Some(target) => format!("{} ({target})", self.tool),
            None => self.tool.clone(),
        }
    }
}

/// The interruption a call that did not end in a result leaves.
pub(in super::super) const INTERRUPTION: &str = "Interrupted · What should Ryuzi do instead?";

/// How many calls of a group the user refused with words: '1 action not run · rejected'
/// (fixtures/authorization/bash-prompt-amend-120x40.json); the plural is not measured.
fn not_run_count(count: usize) -> String {
    match count {
        1 => "1 action not run · rejected".to_owned(),
        _ => format!("{count} actions not run · rejected"),
    }
}

/// A file a call names, as its rows show it: relative to the working directory when it lies in
/// it, under '~' when it lies in the home directory, and in full otherwise
/// (fixtures/authorization/read-outside-prompt-120x40.json: '~\outside\notes.txt';
/// settings/webfetch-read-ask-prompt-120x40.json: 'src\a.txt').
fn shown_file(path: &str, places: Option<&Places>) -> String {
    let Some(places) = places else {
        return path.to_owned();
    };
    let resolved = places.resolve(std::path::Path::new(path));
    let under = |dir: &std::path::Path| {
        resolved
            .strip_prefix(dir)
            .ok()
            .filter(|rest| !rest.as_os_str().is_empty())
            .map(|rest| rest.display().to_string())
    };
    if let Some(rest) = places.root().and_then(under) {
        return rest;
    }
    if let Some(rest) = places.home.as_deref().and_then(under) {
        return format!("~{}{rest}", std::path::MAIN_SEPARATOR);
    }
    resolved.display().to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    /// Its block is streaming.
    Streaming,
    /// Its block stopped; the message has not.
    Stopped,
    /// The prompt asks about it.
    Asking,
    /// The shell entered plan mode and the worker still owes the result.
    PlanEntered,
    Running,
    /// It ran; it collapses once the reply after it ends.
    Ran,
    /// The user refused it with words; the next call's group counts it.
    Declined,
}

impl Call {
    pub(super) fn streaming(tool: String, started: Instant, mcp: &McpTools) -> Self {
        let own = own_calls::title(&tool, &serde_json::Map::new());
        Self {
            server: mcp.get(&tool).map(|tool| tool.server.clone()),
            result: None,
            agent: None,
            agent_calls: Vec::new(),
            agent_answered: Vec::new(),
            agent_kind: None,
            done: None,
            forks: false,
            move_drawn: false,
            move_pending: false,
            id: String::new(),
            tool,
            skill: None,
            command: None,
            root: None,
            description: None,
            file: None,
            resolved: None,
            detail_target: None,
            tool_path: None,
            named_lines: (0, 0),
            cell_id: None,
            web_target: None,
            timeout: None,
            scheduling: None,
            workflow: None,
            own,
            pattern: None,
            phase: Phase::Streaming,
            started,
            execution_started: None,
            after: Vec::new(),
            summary: None,
            declined: None,
            change: None,
            hunks: Vec::new(),
            by_input: None,
            unplaced: false,
            failed: false,
            hint: None,
            flat: false,
        }
    }

    pub(super) fn begin_execution(&mut self, now: Instant) {
        self.phase = Phase::Running;
        self.execution_started = Some(now);
    }

    pub(super) fn describe(&mut self, call: &ToolUse, places: Option<&Places>) {
        self.id.clone_from(&call.id);
        self.tool.clone_from(&call.name);
        if self.tool.starts_with("mcp__") {
            // Even "command" and "description" are arbitrary arguments here.
            return;
        }
        if call.name == tools::workflow::SPEC.name {
            self.workflow = Some(super::workflows::titles(call));
        }
        self.forks = call.name == "Agent" && tools::agent::names_fork(call);
        self.agent_kind = (call.text("subagent_type"))
            .filter(|kind| call.name == "Agent" && !["", tools::agent::GENERAL].contains(kind))
            .map(|kind| web_permission_text(kind, false).into_owned());
        self.own = own_calls::title(&call.name, &call.input);
        self.skill = call.text("skill").map(str::to_owned);
        self.command = call.text("command").map(str::to_owned);
        self.root = places.and_then(Places::root).map(|root| root.to_path_buf());
        self.description = call.text("description").map(str::to_owned);
        self.file = call.file_path().map(|path| shown_file(path, places));
        self.resolved = (call.file_path().zip(places))
            .map(|(path, places)| places.resolve(std::path::Path::new(path)));
        if call.name == "Read" {
            self.detail_target = call
                .file_path()
                .map(|path| web_permission_text(path, false).into_owned());
        }
        if matches!(call.name.as_str(), "Read" | "Write" | "Edit") {
            self.tool_path = call
                .file_path()
                .map(|path| web_permission_text(path, false).into_owned());
        }
        // The focus view counts the lines the input names, not those the file's diff comes to: a
        // Write's content, none removed, and an Edit's two strings
        // (fixtures/terminal/replayed-results-120x40.json, the focus cases).
        let lines = |key| match call.text(key) {
            Some(text) if !text.is_empty() => text.split('\n').count(),
            _ => 0,
        };
        self.named_lines = match call.name.as_str() {
            "Write" => (lines("content"), 0),
            "Edit" => (lines("new_string"), lines("old_string")),
            _ => (0, 0),
        };
        self.cell_id = call.text("cell_id").map(str::to_owned);
        self.web_target = Self::web_target(call);
        self.scheduling = tools::cron::is_tool(&call.name).then(|| tools::cron::call_title(call));
        self.timeout = (call.name == tools::monitor::SPEC.name)
            .then(|| tools::monitor::input(&call.input, Entrypoint::Shell).ok())
            .flatten()
            .map(|input| tools::monitor::shown(input.timeout_ms));
        // A search shows its pattern, and groups as one, in every permission mode: the comparator
        // groups calls by tool (chunk-xghz0rbr.js, `isSearchOrReadCommand`).
        self.pattern = match call.name.as_str() {
            "Grep" | "Glob" => call
                .text("pattern")
                .map(|text| web_permission_text(text, false).into_owned()),
            _ => None,
        };
        if let Some(pattern) = &self.pattern {
            self.detail_target = Some(search_summary(call, pattern));
        }
    }

    /// An Agent call's row: it names any type but the general one
    /// (fixtures/terminal/screen-reader-tables-120x40.json, agent-unknown;
    /// statusline-setup-120x40.json, default and other-type), a fork's too
    /// (fixtures/background/agent-shell-offer-120x40.json, fork-unset and worktree-clean).
    fn agent_title(&self) -> String {
        let description = web_permission_text(self.description.as_deref().unwrap_or(""), false);
        let kind = match self.forks {
            true => "fork",
            false => self.agent_kind.as_deref().unwrap_or("Agent"),
        };
        format!("{kind}({description})")
    }

    /// A text of a sub-agent, its prompt, its answer or a command's output. The screen-reader mode
    /// reads its lines, and leaves its tabs and control characters to the entry's filter
    /// ([`printable`]), as those of any call's output.
    pub(super) fn agent_text(text: &str, flat: bool) -> String {
        match flat {
            true => permission_rows::result_text(text).into_owned(),
            false => web_permission_text(text, false).into_owned(),
        }
    }

    /// The result a sub-agent that completed within its call shows under it, with those of its
    /// tokens, tool uses and milliseconds, its `totals`, that come to something
    /// (fixtures/background/agent-switches-120x40.json, disable-agent; without a call,
    /// agent-switch-rows-120x40.json, row-end; within a second,
    /// fixtures/terminal/reopened-agents-and-writes-120x100.json, agents).
    pub(super) fn agent_done(totals: Option<(u64, usize, u64)>) -> String {
        let (tokens, uses, ms) = totals.unwrap_or_default();
        let came = [
            (uses > 0).then(|| {
                format!(
                    "{uses} {}",
                    if uses == 1 { "tool use" } else { "tool uses" }
                )
            }),
            (tokens > 0).then(|| format!("{} tokens", super::workflows::thousands(tokens))),
            (ms >= 1000).then(|| duration(Duration::from_millis(ms))),
        ];
        match came.into_iter().flatten().collect::<Vec<_>>().join(" · ") {
            came if came.is_empty() => "Done".into(),
            came => format!("Done ({came})"),
        }
    }

    /// What the sub-agent of a running call does, as the screen-reader mode reads it under the
    /// call: `Initializing…` until its first call, then its reply's calls and `Running…`
    /// (fixtures/terminal/screen-reader-tables-120x40.json, agent-ok).
    pub(super) fn agent_state(&self) -> String {
        if self.agent_calls.is_empty() {
            return "Initializing…".to_owned();
        }
        let calls = self.agent_calls.iter();
        let mut lines: Vec<String> = calls
            .map(|call| super::super::reader::own_title(call))
            .collect();
        lines.push("Running…".to_owned());
        lines.join("\n")
    }

    /// The lines of a sub-agent's own call and what answered it. One that failed or did not run
    /// reads why, as any call's error is read, also one the user refused, after which the
    /// sub-agent goes on, and one that was stopped reads the interruption (chunk-d6s07s7y.js `Jt`,
    /// chunk-kg3gryd5.js `yE`; no recording shows either).
    pub(super) fn agent_answered(
        call: &ToolUse,
        result: &ToolResult,
        report: &Report,
    ) -> Option<Vec<String>> {
        let title = Self::agent_progress(&Content::ToolUse(call.clone()))?;
        let content = result.content.as_str();
        let failed = !matches!(result.outcome, Outcome::Ran(None | Some(false)));
        let output = match report {
            Report::Rejected => INTERRUPTION.to_owned(),
            _ if failed => {
                let error = unwrapped(content);
                tool_error(error.strip_prefix("Error: ").unwrap_or(error))
            }
            _ if call.name == "Bash" => Self::agent_text(content, true),
            _ => String::new(),
        };
        Some(super::super::reader::child_lines(&title, &output, failed))
    }

    pub(super) fn agent_progress(block: &Content) -> Option<String> {
        let Content::ToolUse(call) = block else {
            return None;
        };
        // A command loses its control characters as its output does, on the one row.
        let target = match call.text("command") {
            Some(command) => printable::line(command.replace('\n', "\\n")),
            None => web_permission_text(call.file_path().unwrap_or(""), false).into_owned(),
        };
        Some(format!(
            "{}({target})",
            web_permission_text(&call.name, false),
        ))
    }

    fn web_target(call: &ToolUse) -> Option<String> {
        match call.name.as_str() {
            "WebFetch" => call.text("url"),
            "WebSearch" => call.text("query"),
            _ => None,
        }
        .map(str::to_owned)
    }

    fn web_title(&self) -> String {
        let target = self.web_target.as_deref().unwrap_or_default();
        if self.tool == "WebSearch" {
            format!("Web Search(\"{target}\")")
        } else {
            format!("Fetch({target})")
        }
    }

    /// The rows of the call's group while the Turn runs, its first two cells blinking at `now`
    /// (fixtures/terminal/thinking-and-tool-blocks-120x40.json, bash-prompt-deny-120x40.json),
    /// or held at '● ' when `still` (reduced-motion-120x40.json).
    pub(super) fn rows(&self, active: Active) -> Laid {
        let Active {
            now,
            width,
            time,
            moves,
            batch,
            still,
            counted: always,
            counts,
            begun,
            thinking,
        } = active;
        let shown = now.saturating_duration_since(self.started);
        if self.tool == "Agent" && self.phase == Phase::Running {
            let mut rows = vec![format!("● {}", self.agent_title())];
            let calls = self.agent_calls.iter();
            rows.extend(calls.map(|line| format!("  ⎿ \u{a0}{line}")));
            // Before its first call (fixtures/background/agent-switch-rows-120x40.json, esc
            // `running`). `Running…` stands until the next reply, also once the calls have ended
            // (agent-switches-120x40.json, auto-agent `before`).
            rows.push(match self.agent_calls.is_empty() {
                true => "  ⎿ \u{a0}Initializing…".into(),
                false => "     Running…".into(),
            });
            return rows.into();
        }
        // Its mark stays (fixtures/terminal/own-tool-rows-120x40.json, titles).
        if let Some(title) = &self.own {
            return view::call_rows("● ", title, width);
        }
        let blink = super::bullet(shown, still);
        // Its row alone, while it is reviewed and until it is answered
        // (workflow-shell-120x40.json, r-rich).
        if let Some((title, _)) = &self.workflow {
            return view::call_rows(blink, title, width);
        }
        if let Some(server) = &self.server {
            if let Some(result) = &self.result {
                return Entry::Answered {
                    row: self.ran(),
                    result: vec![result.clone()],
                }
                .laid(width, false, false);
            }
            let elapsed = self
                .execution_started
                .map(|start| now.saturating_duration_since(start))
                .filter(|time| time.as_secs() > 0)
                .map(|time| format!(" · {}", duration(time)))
                .unwrap_or_default();
            return wrapped(&format!("{blink}Calling {server}{elapsed}…"), 0, width);
        }
        // A call of a group is counted until its reply ended, unless one before it ran
        // (fixtures/terminal/thinking-with-calls-120x40.json, main-silent and main-asks).
        let waits = matches!(self.phase, Phase::Streaming | Phase::Stopped) && !begun;
        let counted = (always || waits) && self.counted().is_some();
        // A Read names its file
        // (fixtures/authorization/read-outside-prompt-120x40.json: 'Reading ~\outside\notes.txt').
        let reading = self.file.as_ref().filter(|_| self.tool == "Read");
        // A file change names its file once its block stopped
        // (fixtures/authorization/write-over-and-edit-failures-120x40.json: 'Write(existing.txt)',
        // 'Update(multi.txt)').
        let changing = self.header().filter(|_| self.phase != Phase::Streaming);
        // Without a Model's headline no row shows the description: a background Session's only
        // classifier surface is `bg`, whose sink is the job's state (chunk-zq5ajjkk.js zhc/Ghc).
        let headline = self.description.as_ref().filter(|_| !always);
        let title = match (self.phase, headline, reading, changing, &self.pattern) {
            _ if counted => format!("{}…", counts.words(true)),
            // chunk-apeq4vjx.js, lee and getActivityDescription. Only the title is cut.
            (.., Some(pattern)) => match (self.tool.as_str(), pattern.is_empty()) {
                ("Grep", true) => "Searching".to_owned(),
                (_, true) => "Finding files".to_owned(),
                ("Grep", false) => format!("Searching for {}", view::cut(pattern, 50)),
                (_, false) => format!("Finding {}", view::cut(pattern, 50)),
            },
            (Phase::Asking, ..) if self.tool == "Skill" => {
                let name = web_permission_text(self.skill.as_deref().unwrap_or_default(), false);
                format!("Skill({name})")
            }
            (phase, ..) if tools::is_web_tool(&self.tool) && phase != Phase::Streaming => {
                self.web_title()
            }
            (_, _, Some(file), ..) => format!("Reading {file}"),
            (_, _, _, Some(header), _) => header,
            (phase, Some(description), ..) if phase != Phase::Streaming => gerund(description),
            _ if self.counted().is_some() => format!("{}…", counts.words(true)),
            _ => format!("Running 1 {}…", noun(&self.tool)),
        };
        let time = time.filter(|_| self.phase == Phase::Running && self.tool == "Bash");
        let title = match &time {
            // The count comes before the time, then the ellipsis (chunk-d6s07s7y.js dR).
            Some((time, _)) if batch || always => format!("{} · {time}…", counts.words(true)),
            Some((time, _)) => format!("{title} · {time}"),
            None => title,
        };
        // A row wider than the screen is broken by cell, its title two cells in and its target
        // five (fixtures/terminal/tool-call-rows-wide-120x40.json).
        let mut rows = wrapped(&format!("{blink}{title}"), 2, width);
        // The calls refused with the user's words come before the target
        // (fixtures/authorization/bash-prompt-amend-120x40.json, the second prompt).
        if let Some((_, count)) = self
            .declined
            .as_ref()
            .filter(|_| self.phase != Phase::Declined)
        {
            rows.push(format!("  ⎿ \u{a0}{}", not_run_count(*count)));
        }
        if let Some(thinking) = thinking {
            rows.append(thinking);
        } else {
            // A Bash search that runs or ran names no target and shows the group's hint
            // (fixtures/terminal/grouped-bash-120x40.json, p2-active and g2-active), and a call
            // whose block streams the target of the one before it
            // (reopened-call-kinds-120x100.json, loaded-full).
            let target = match self.phase {
                Phase::Streaming => self.hint.clone().filter(|_| counted),
                Phase::Running | Phase::Ran
                    if self.tool == "Bash" && self.kind() == Some(grouped::Kind::Search) =>
                {
                    self.hint.clone()
                }
                _ => self.target(),
            };
            if let Some(target) = target {
                let ran = time
                    .as_ref()
                    .map(|(time, lines)| format!(" ({time}{lines})"));
                let target = format!("  ⎿  {target}{}", ran.unwrap_or_default());
                rows.append(wrapped(&target, 5, width));
            }
            if time.is_some() && moves {
                rows.push(MOVE_HINT.to_owned());
            }
        }
        rows
    }

    /// How long the call's shell command has run and the lines it wrote, once it can be moved to
    /// the background.
    pub(super) fn progress(&self, now: Instant, cancel: &Cancel) -> Option<(String, String)> {
        let shell = cancel.foreground();
        self.ran_for(shell.as_ref()?, now)
    }

    /// The same of the command `shell`.
    pub(super) fn ran_for(
        &self,
        shell: &bash::Foreground,
        now: Instant,
    ) -> Option<(String, String)> {
        let (elapsed, lines) = (shell.call == self.id).then(|| shell.progress(now))??;
        let count = match lines {
            0 => String::new(),
            1 => " · 1 line".to_owned(),
            n => format!(" · {n} lines"),
        };
        Some((duration(elapsed), count))
    }

    /// Whether the row that offers to move the call to the background stands under it.
    pub(super) fn offers_move(&self, now: Instant, cancel: &Cancel) -> bool {
        self.phase == Phase::Running && self.tool == "Bash" && self.progress(now, cancel).is_some()
    }

    /// The call by itself while it runs or waits, as the detailed transcript will show it, a
    /// command with its state, and the `time` it has run, in place of its result; `waiting`, another
    /// call runs before it. None for a call the transcript shows no more of there. A `preview` cuts
    /// a long command.
    pub(super) fn opened_rows(
        &self,
        now: Instant,
        width: usize,
        time: Option<(String, String)>,
        still: bool,
        waiting: bool,
        preview: Option<usize>,
    ) -> Option<Laid> {
        if !matches!(self.phase, Phase::Stopped | Phase::Running) || self.server.is_some() {
            return None;
        }
        let title = self.expanded_title()?;
        let state = match (self.tool.as_str(), time) {
            ("Bash", _) if waiting => Some("Waiting…".to_owned()),
            ("Bash", Some((time, count))) => Some(format!("Running… ({time}{count})")),
            ("Bash", None) => Some("Running…".to_owned()),
            _ => None,
        };
        let state: Vec<String> = state.into_iter().collect();
        let mut rows = view::expanded_call(&title, &state, width, preview, true);
        if !waiting {
            let shown = now.saturating_duration_since(self.started);
            let rest = rows.rows[0].trim_start_matches("● ").to_owned();
            rows.rows[0] = format!("{}{rest}", super::bullet(shown, still));
        }
        Some(rows)
    }

    /// What the call counts as in a group once it ran, if it joins one: a Bash call by what its
    /// command does, a successful Read, Grep or Glob, or a Read of a missing file.
    /// In the screen-reader mode, which has no fullscreen renderer, a Bash call that does none of
    /// the others joins no group and a Read, Grep or Glob call that failed joins one
    /// (chunk-xghz0rbr.js, `SCe`: ordinary Bash collapses only under `gm`, and failure is not
    /// asked; screen-reader-questions-and-groups-120x40.json, b1 and r3).
    pub(super) fn kind(&self) -> Option<grouped::Kind> {
        if self.server.is_some() {
            return None;
        }
        let failed = self.failed && !self.flat;
        match self.tool.as_str() {
            tool if grouped::is_task(tool) => (!self.failed).then_some(grouped::Kind::Unshown),
            "Bash" => match grouped::bash_kind(self.command.as_deref()) {
                grouped::Kind::Command if self.flat => None,
                kind => Some(kind),
            },
            "Read" if !failed || self.result.is_some() => Some(grouped::Kind::Read),
            _ if self.pattern.is_some() && !failed => Some(grouped::Kind::Search),
            _ => None,
        }
    }

    /// The call as a member of its group: its kind, the file a Read read, whether it failed, and
    /// its row and result in the detailed transcript.
    fn folded(&self) -> Option<Folded> {
        let kind = self.kind()?;
        Some(Folded {
            detail: match kind {
                // Its name alone, which the classic detailed transcript draws.
                grouped::Kind::Unshown => Some((format!("● {}", self.tool), Vec::new())),
                _ => self.expanded_result(),
            },
            ..self.counted()?
        })
    }

    /// The call as the row that counts its group takes it, from its block's start on.
    pub(super) fn counted(&self) -> Option<Folded> {
        let searching = matches!(self.tool.as_str(), "Grep" | "Glob") && self.phase != Phase::Ran;
        let kind = match self.kind() {
            None if searching => grouped::Kind::Search,
            kind => kind?,
        };
        Some(Folded {
            id: self.id.clone(),
            kind,
            path: self.detail_target.clone().filter(|_| self.tool == "Read"),
            failed: self.failed,
            detail: None,
        })
    }

    /// Whether the call ran and its rows stand for its group until the next call's do.
    pub(super) fn rests(&self) -> bool {
        self.phase == Phase::Ran && (self.kind()).is_some_and(|kind| kind != grouped::Kind::Unshown)
    }

    /// Whether the call has rows of its own while it runs.
    pub(super) fn shows_running(&self) -> bool {
        !grouped::is_task(&self.tool)
            && !matches!(
                self.tool.as_str(),
                "ToolSearch"
                    | "AskUserQuestion"
                    | "ExitPlanMode"
                    | "EnterPlanMode"
                    | "ListAgents"
                    | "SendMessage"
                    | "ScheduleWakeup"
            )
    }

    /// How the focus view's summary takes this call while it runs.
    pub(super) fn live(&self) -> view::LiveCall {
        match self.tool.as_str() {
            _ if self.server.is_some() || self.phase == Phase::Declined => view::LiveCall::Apart,
            "Agent" | "NotebookEdit" | "Workflow" => view::LiveCall::Apart,
            "Bash" | "Read" | "Grep" | "Glob" | "Write" | "Edit" => view::LiveCall::Joins,
            _ => view::LiveCall::Other,
        }
    }

    /// The errors of Task calls answered while this call is drawn go under its rows.
    pub(super) fn push_after(&self, rows: &mut Laid, width: usize) {
        for left in &self.after {
            if matches!(left, Entry::CallError { .. }) {
                rows.append(left.laid(width, false, false));
            }
        }
    }

    /// The row and reason of a Skill call that names no skill or that a rule refuses
    /// (grouped-other-tools-120x40.json, skill and skilldeny).
    pub(super) fn refused_skill(&self, report: &Report, content: &str) -> Option<Entry> {
        if self.tool != "Skill" {
            return None;
        }
        let reason = match report {
            Report::Refused => {
                let error = unwrapped(content);
                error.starts_with("Unknown skill: ").then_some(error)?
            }
            Report::Denied if content == "Skill execution blocked by permission rules" => content,
            _ => return None,
        };
        let name = web_permission_text(self.skill.as_deref().unwrap_or_default(), false);
        Some(Entry::Answered {
            row: format!("● Skill({name})"),
            result: vec![format!("Error: {}", web_permission_text(reason, false))],
        })
    }

    /// Whether a bare deny rule removed this call's tool, one of those the recording shows its
    /// error for.
    pub(super) fn removed_by_rule(&self, content: &str) -> bool {
        matches!(
            self.tool.as_str(),
            "TaskStop" | "EnterWorktree" | "ExitWorktree"
        ) && disabled(unwrapped(content))
    }

    /// What the call leaves for its group's active row: its command, file or pattern. A Bash
    /// search names none and keeps the one before it (chunk-xghz0rbr.js, `latestDisplayHint`).
    pub(super) fn group_hint(&self) -> Option<String> {
        match (self.tool.as_str(), self.kind()?) {
            _ if self.phase == Phase::Streaming => None,
            ("Bash", grouped::Kind::Search) => None,
            _ => self.target(),
        }
    }

    /// A call that ran and the thinking after it as members of its group.
    pub(super) fn members(&self) -> Vec<Folded> {
        let thoughts = self.after.iter().flat_map(|left| match left {
            Entry::Group(members) => members.as_slice(),
            _ => &[],
        });
        (self.folded().into_iter())
            .chain(thoughts.cloned())
            .collect()
    }

    /// Whether it is a command that neither searches, reads nor lists, which the classic renderer
    /// and the screen reader draw by itself (thinking-with-calls-120x40.json, classic-worded and
    /// reader-worded).
    pub(super) fn alone(&self) -> bool {
        self.tool == "Bash" && grouped::bash_kind(self.command.as_deref()) == grouped::Kind::Command
    }

    pub(super) fn started(&self) -> Instant {
        self.started
    }

    /// The rows a call refused without words leaves after calls of its group were refused with
    /// them: all the group's calls, the first one's target, the interruption and how many were
    /// refused with words (bash-prompt-amend-120x40.json, the Esc on the second prompt).
    fn refused_after_declined(&self) -> Vec<String> {
        let Some((first, count)) = &self.declined else {
            return self.stopped("Did not run 1 call");
        };
        let mut rows = vec![format!("  Did not run {} calls", count + 1)];
        rows.extend(first.as_ref().map(|target| format!("  ⎿ \u{a0}{target}")));
        rows.push(format!("  ⎿ \u{a0}{INTERRUPTION}"));
        rows.push(format!("  ⎿ \u{a0}{}", not_run_count(*count)));
        rows
    }

    /// What the call acts on, as its rows show it: a command after `$`, or a Read's file.
    fn target(&self) -> Option<String> {
        if let Some(server) = &self.server {
            let tool = self.tool.strip_prefix(&format!("mcp__{server}__"))?;
            return Some(format!("{server} - {tool} (MCP)"));
        }
        match (&self.command, &self.pattern) {
            (Some(command), _) => Some(format!("$ {command}")),
            (_, Some(pattern)) => Some(quoted(pattern)),
            _ => self.file.clone().filter(|_| self.tool == "Read"),
        }
    }

    /// The rows a call that did not end in a result leaves: `head`, its target and the
    /// interruption, the space after each ⎿ a no-break space as committed rows have it.
    pub(super) fn stopped(&self, head: &str) -> Vec<String> {
        let mut rows = vec![format!("  {head}")];
        rows.extend(self.target().map(|target| format!("  ⎿ \u{a0}{target}")));
        rows.push(format!("  ⎿ \u{a0}{INTERRUPTION}"));
        rows
    }

    /// What a call that ran and got no result leaves. The screen-reader mode reads a sub-agent's as
    /// a failed call (fixtures/terminal/screen-reader-tables-120x40.json, agent-stopped).
    fn unfinished(&mut self) -> Entry {
        match self.agent.take().filter(|_| self.flat) {
            Some((prompt, label)) => Entry::Agent {
                managed: false,
                row: format!("● {}", self.agent_title()),
                done: None,
                result: Some(INTERRUPTION.to_owned()),
                prompt,
                calls: std::mem::take(&mut self.agent_answered),
                label,
            },
            None => Entry::Rows(self.stopped("No result recorded for 1 call")),
        }
    }

    /// A rejected Read or search leaves its summary and the interruption without its target
    /// (read-outside-prompt-120x40.json and grep-glob-default-mode-120x40.json, escape).
    pub(super) fn rejected_read(&self) -> Entry {
        let summary = if self.pattern.is_some() {
            "  Searched for 1 pattern"
        } else {
            "  Read 1 file"
        };
        Entry::Rows(vec![
            summary.to_owned(),
            format!("  ⎿ \u{a0}{INTERRUPTION}"),
        ])
    }

    /// The rows a denied or refused call leaves: 'Did not run 1 call' and its target.
    pub(super) fn not_run(&self) -> Vec<String> {
        let mut rows = vec!["  Did not run 1 call".to_owned()];
        rows.extend(self.target().map(|target| format!("  ⎿ \u{a0}{target}")));
        rows
    }

    /// A file change's row: 'Write({file})', or 'Update({file})' for an Edit.
    pub(super) fn header(&self) -> Option<String> {
        let verb = match self.tool.as_str() {
            "Write" => "Write",
            "Edit" => "Update",
            // A call that names no cell shows its file alone (evidence
            // 552e0f90-847a-4c06-a515-5fa6ca2e245d, case tty-insert: 'Edit Notebook(nb.ipynb)').
            "NotebookEdit" => {
                let file = self.file.as_deref()?;
                return Some(match self.cell_id.as_deref() {
                    Some(id) if !id.is_empty() => format!("Edit Notebook({file}@{id})"),
                    _ => format!("Edit Notebook({file})"),
                });
            }
            _ => return None,
        };
        Some(format!(
            "{verb}({})",
            self.file.as_deref().unwrap_or_default()
        ))
    }

    /// What `change` made of the text of a file that was there: worked out before for the
    /// proposal's own change.
    fn told_hunks(&self, change: &tools::Change) -> Cow<'_, [Hunk]> {
        match &change.before {
            Some(_) if self.change.as_ref() == Some(change) => Cow::Borrowed(&self.hunks),
            Some(before) if change.cell.is_none() => Cow::Owned(patch::hunks(
                &String::from_utf8_lossy(before),
                &String::from_utf8_lossy(&change.after),
            )),
            _ => Cow::default(),
        }
    }

    /// The preview and any remaining full body for expansion. The preview shows lines added and removed
    /// and every row of its hunks, or for a new file how many lines it wrote and its first lines
    /// ([`written_rows`]) (fixtures/authorization/write-over-and-edit-failures-120x40.json: 'Added
    /// 1 line, removed 1 line'; settings/add-dir-120x40-and-print.json: 'Wrote 1 line to …';
    /// evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, case long-yes: the 86 rows of a 40-line
    /// Edit and the 120 of a 60-line Overwrite). The hunks are the proposal's, unless the change
    /// made differs from it, as for a file that changed while its prompt was open. A line past
    /// 2,000 UTF-16 units is cut as the Edit renderer cuts it ([`cut_hunks`]).
    fn done(
        &self,
        change: &tools::Change,
        hunks: &[Hunk],
        usage: &mut SessionUsage,
    ) -> (Vec<String>, Option<Vec<String>>) {
        // The inserted cell is shown under its new ID, which is empty in a notebook without IDs,
        // and every line of the call's new_source follows, for a deletion too
        // (fixtures/authorization/notebook-edit-120x40.json, step 4;
        // notebook-edit-more-120x40.json, cases rules-and-positions and long-replace).
        if let Some(cell) = &change.cell {
            let mut rows = vec![format!("  ⎿ \u{a0}Updated cell {}:", cell.id)];
            rows.extend(content_rows(&cell.new_source, DIFF_INDENT + 2));
            return (rows, None);
        }
        let after = String::from_utf8_lossy(&change.after);
        let file = self.file.as_deref().unwrap_or_default();
        match &change.before {
            Some(_) => {
                let (added, removed) = patch::counts(hunks);
                let mut rows = vec![format!("  ⎿ \u{a0}{}", changed_lines(added, removed))];
                let diff = match self.unplaced {
                    true => unnumbered_rows(&cut_hunks(hunks), DIFF_INDENT),
                    false => diff_rows(&cut_hunks(hunks), DIFF_INDENT, None),
                };
                usage.added += added;
                usage.removed += removed;
                // chunk-2b7sfn90.js q counts the sign and caps each line at 2000 UTF-16 units.
                let mut cost = 0;
                let mut chars = 0;
                for line in hunks.iter().flat_map(|h| &h.lines) {
                    let length = 1 + line.text.encode_utf16().count();
                    cost += length.min(2000).div_ceil(60);
                    chars += length;
                }
                if cost > 4000 {
                    rows.push(format!(
                        "     … +{} lines (~{} KB)",
                        diff.len(),
                        (chars + 500) / 1000
                    ));
                    return (rows, Some(diff));
                }
                rows.extend(diff);
                (rows, None)
            }
            None => {
                let count = after.split_inclusive('\n').count();
                usage.added += count;
                let lines = if count == 1 { "line" } else { "lines" };
                let mut rows = vec![format!("  ⎿ \u{a0}Wrote {count} {lines} to {file}")];
                rows.extend(written_rows(&after));
                let full = (count > permission_rows::WRITTEN_LINES)
                    .then(|| content_rows(&after, DIFF_INDENT));
                (rows, full)
            }
        }
    }

    /// The entry of a file change that ran, under its call's row `header`, live and in a reopened
    /// Session: its rows ([`Call::done`]) and, for a Write or an Edit that did not fail, what a
    /// click and Ctrl+O open. Its lines are counted in `usage`.
    pub(super) fn changed(
        &mut self,
        header: String,
        change: &tools::Change,
        usage: &mut SessionUsage,
    ) -> Entry {
        let mut rows = vec![format!("● {header}")];
        let hunks = self.told_hunks(change);
        let (preview, full) = self.done(change, &hunks, usage);
        let mut edited = match (&change.cell, &change.before) {
            (Some(_), _) => Edited::default(),
            (None, Some(_)) => Edited::new(&hunks),
            (None, None) => Edited::created(&String::from_utf8_lossy(&change.after)),
        };
        // A reopened Session tells the path as the call gave it.
        let path = Some(change.path.clone()).filter(|path| path.is_absolute());
        edited.file = path.or_else(|| self.resolved.take());
        rows.extend(preview);
        if self.failed {
            return Entry::Rows(rows);
        }
        let Some(path) = self.tool_path.take() else {
            return Entry::SuccessfulCall(rows);
        };
        let (added, removed) = self.named_lines;
        Entry::FileChange {
            rows,
            full,
            path,
            added,
            removed,
            edited: edited.into(),
        }
    }

    /// The entry of a call that ran with the result `content`, from its own input, where nothing
    /// else of it was kept: the answer a StructuredOutput call gave, as the reply it is, and what a
    /// Write or an Edit changed. An Edit's input does not tell where in the file its lines stand,
    /// so they have no numbers. None for a call that shows as in any transcript.
    pub(super) fn told_by_input(&mut self, content: &str) -> Option<Entry> {
        let call = self.by_input.take()?;
        if call.name == tools::structured_output::NAME && !self.failed {
            let answer = serde_json::to_string_pretty(&call.input).ok()?;
            return Some(Entry::reply(format!("```json\n{answer}\n```")));
        }
        let header = self.header()?;
        if self.failed {
            return Some(self.not_changed(header, content));
        }
        let path = call.file_path().unwrap_or_default().into();
        let Some(change) = tools::Change::told(&call, path) else {
            return Some(Entry::Answered {
                row: format!("● {header}"),
                result: vec![content.to_owned()],
            });
        };
        self.unplaced = change.before.is_some();
        let mut entry = self.changed(header, &change, &mut SessionUsage::new());
        if call.input.get("replace_all") == Some(&true.into()) {
            if let Entry::FileChange { rows, .. } = &mut entry {
                rows[1].push_str(" at every match");
            }
        }
        Some(entry)
    }

    /// The entry of a file change refused with `content`, under its call's row `header`, live and
    /// in a reopened Session: what it could not do, which a click and Ctrl+O replace with the
    /// error, or for a change that no longer applies the error as it is.
    pub(super) fn not_changed(&self, header: String, content: &str) -> Entry {
        let row = format!("● {header}");
        let failed = match self.tool.as_str() {
            "Write" => "Couldn't write file",
            "NotebookEdit" => "Couldn't edit notebook",
            _ if content.contains(tools::MISSING_FILE) => "File not found",
            _ if content.contains(tools::NOT_READ) => "File must be read first",
            _ => "Couldn't edit file",
        };
        match content.starts_with("<tool_use_error>") {
            true => Entry::FileError {
                rows: vec![row, format!("  ⎿ \u{a0}{failed}")],
                path: self.tool_path.clone().unwrap_or_default(),
                error: tool_error(content),
                // No recording shows a failed Write under /focus, which keeps its rows there.
                lines: (self.tool == "Edit").then_some(self.named_lines),
            },
            false => Entry::Answered {
                row,
                result: vec![format!("Error: {content}")],
            },
        }
    }

    /// The rows under a file change's row once the user rejected its proposal: 'Rejected write to
    /// {file}' and the first lines of the content it would have written ([`written_rows`]), or
    /// 'Rejected update to {file}' and every row of its hunks
    /// (fixtures/authorization/edit-write-remaining-120x40.json; evidence
    /// a703ae8a-1015-41a4-8a0f-2d7f964fc76e, case long-no: a 60-line Write and a 40-line Edit).
    /// None for a call that proposed no change. A notebook's cell is named as the call named
    /// it: 'Rejected delete {file} at cell {id}' alone, or 'Rejected replace cell in {file} at
    /// cell {id}' ('insert cell in' for an insert), a blank row and every line of the new source
    /// (fixtures/authorization/notebook-edit-more-120x40.json, cases delete, insert and
    /// long-replace: the 12 lines of a replace, not cut as a Write's are).
    fn rejected(&self) -> Option<Vec<String>> {
        let change = self.change.as_ref()?;
        let file = self.file.as_deref().unwrap_or_default();
        if let Some(cell) = &change.cell {
            let id = self.cell_id.as_deref().unwrap_or_default();
            let what = match cell.operation {
                notebook::Operation::Delete => {
                    return Some(vec![format!(
                        "  ⎿ \u{a0}Rejected delete {file} at cell {id}"
                    )])
                }
                notebook::Operation::Insert => "insert",
                notebook::Operation::Replace => "replace",
            };
            let mut rows = vec![
                format!("  ⎿ \u{a0}Rejected {what} cell in {file} at cell {id}"),
                String::new(),
            ];
            rows.extend(content_rows(&cell.new_source, DIFF_INDENT));
            return Some(rows);
        }
        Some(match self.tool.as_str() {
            "Write" => {
                let mut rows = vec![format!("  ⎿ \u{a0}Rejected write to {file}")];
                rows.extend(written_rows(&String::from_utf8_lossy(&change.after)));
                rows
            }
            _ => {
                let mut rows = vec![format!("  ⎿ \u{a0}Rejected update to {file}")];
                rows.extend(diff_rows(&cut_hunks(&self.hunks), DIFF_INDENT, None));
                rows
            }
        })
    }

    /// Consecutive calls that ran share a row both live and on reopening, counted by what they do
    /// (fixtures/authorization/grep-glob-default-mode-120x40.json, inside;
    /// fixtures/terminal/grouped-bash-120x40.json).
    pub(super) fn record_run(&self, transcript: &mut Entries) {
        if let ("Skill", Some(name), false) = (self.tool.as_str(), &self.skill, self.failed) {
            transcript.push(Entry::SuccessfulCall(vec![
                format!("● Skill({name})"),
                "  ⎿ \u{a0}Loaded skill".into(),
            ]));
        } else if let Some(member) = self.folded() {
            join(member, transcript);
        } else if let Some((title, result)) = self.expanded_result() {
            transcript.push(Entry::Tool {
                summary: self.ran(),
                title,
                result,
            });
        } else {
            transcript.push(Entry::Row(self.ran()));
        }
    }

    /// The entry of a command that printed `content` and changed the files of `diff`, which
    /// comes after `transcript`.
    fn changed_files(
        &mut self,
        content: &str,
        diff: &ShellDiff,
        transcript: &[Entry],
    ) -> ShellChange {
        self.keep_result(content);
        let (title, result) = self.expanded_result().unwrap_or_default();
        let result = match result.as_slice() {
            [only] if only == tools::bash::NO_OUTPUT => Vec::new(),
            _ => result,
        };
        let command = self.command.as_deref().unwrap_or_default();
        let told = |entry: &Entry| matches!(entry, Entry::ShellChange(change) if change.first);
        ShellChange {
            title,
            result,
            diff: diff.clone(),
            root: self.root.clone(),
            step: shell_diff::moves_tree(command),
            first: !diff.files.is_empty() && !transcript.iter().any(told),
        }
    }

    pub(super) fn keep_result(&mut self, content: &str) {
        // A failed command's error stays for the detailed transcript
        // (fixtures/terminal/grouped-bash-120x40.json, m3-detail: 'Error: Exit code 1'). The
        // screen reader reads the error of a failed read or search in its group, also one that
        // failed its input check (screen-reader-details-120x40.json, missing and invalid-read).
        let screen_read = self.flat && (self.tool == "Read" || self.pattern.is_some());
        if self.failed && screen_read
            || self.failed && self.tool == "Read" && content.contains(tools::MISSING_FILE)
        {
            self.result = Some(tool_error(content));
            return;
        }
        // A command's control characters stay for the entry's filter, which takes them out as
        // they are drawn or read (fixtures/terminal/control-characters-120x40.json, bash-*).
        if self.failed && self.tool == "Bash" {
            let error = format!("Error: {content}");
            self.result = Some(permission_rows::result_text(&error).into_owned());
            return;
        }
        if self.failed {
            return;
        }
        match self.tool.as_str() {
            "Bash" => self.result = Some(permission_rows::result_text(content).into_owned()),
            "Grep" => self.result = Some(web_permission_text(content, true).into_owned()),
            // The screen reader counts the files a Glob found over their names
            // (screen-reader-details-120x40.json, missing). The notice of a timed-out search
            // stands above them, a blank line between, and the one of a cut search below them.
            "Glob" if self.flat => {
                let listed = content
                    .split_once("\n\n")
                    .map_or(content, |(_, listed)| listed);
                let files: Vec<&str> = listed
                    .lines()
                    .filter(|line| *line != "No files found" && !line.starts_with("(Showing "))
                    .collect();
                let noun = if files.len() == 1 { "file" } else { "files" };
                let mut result = format!("Found {} {noun}", files.len());
                for file in files {
                    result.push('\n');
                    result.push_str(file);
                }
                self.result = Some(web_permission_text(&result, true).into_owned());
            }
            "Read" => {
                // Read numbers a final empty line after a trailing newline.
                let mut lines = content.lines();
                let last = lines.next_back().unwrap_or_default();
                let count = lines.count()
                    + usize::from(last.split_once('\t').is_some_and(|(_, s)| !s.is_empty()));
                let noun = if count == 1 { "line" } else { "lines" };
                self.result = Some(format!("Read {count} {noun}"));
            }
            _ => {}
        }
    }

    fn expanded_result(&self) -> Option<(String, Vec<String>)> {
        let result = self.result.as_ref()?;
        let title = self.expanded_title()?;
        Some((title, result.lines().map(str::to_owned).collect()))
    }

    /// The call's row in the detailed transcript.
    pub(super) fn expanded_title(&self) -> Option<String> {
        Some(match self.tool.as_str() {
            // A Read that failed its input check names no file.
            "Read" => match &self.detail_target {
                Some(target) => format!("● Read({target})"),
                None => "● Read".to_owned(),
            },
            "Grep" | "Glob" => format!("● Search({})", self.detail_target.as_ref()?),
            // The command as it is: the entry's filter takes its control characters out as
            // it is drawn or read ([`printable`]).
            "Bash" => format!("● Bash({})", self.command.as_ref()?),
            _ => return None,
        })
    }

    /// The one row a call that ran collapses to, which counts it as failed when its result is an
    /// error (fixtures/authorization/bash-failures-120x40.json: 'Ran 1 shell command · 1
    /// failed').
    fn ran(&self) -> String {
        if let Some(server) = &self.server {
            return format!("  Called {server}");
        }
        let row = match self.tool.as_str() {
            "Bash" => "  Ran 1 shell command".to_owned(),
            "Read" => "  Read 1 file".to_owned(),
            _ => format!("  Ran 1 {}", noun(&self.tool)),
        };
        match self.failed {
            true => format!("{row} · 1 failed"),
            false => row,
        }
    }
}

pub(super) fn tool_error(content: &str) -> String {
    format!(
        "Error: {}",
        permission_rows::result_text(unwrapped(content))
    )
}

pub(super) fn unwrapped(content: &str) -> &str {
    content
        .strip_prefix("<tool_use_error>")
        .and_then(|s| s.strip_suffix("</tool_use_error>"))
        .unwrap_or(content)
}

/// Whether `message` says a bare deny rule removed the tool it names.
fn disabled(message: &str) -> bool {
    message.starts_with("Error: No such tool available: ")
        && message.contains(" is disabled for this session")
}

/// Whether `content` is Ryuzi's refusal of a TaskGet or TaskUpdate of a task that does not exist.
pub(super) fn no_such_task(content: &str) -> bool {
    content.starts_with("Task #") && content.ends_with(" not found")
}

/// The error a call that leaves no row of its own stands under the rows before it, if it is one
/// the recording shows (fixtures/terminal/grouped-other-tools-120x40.json): an input the tool
/// refused, or a tool a rule removed.
pub(super) fn call_error(content: &str) -> Option<Entry> {
    let message = unwrapped(content);
    let (shown, detail) = if message.starts_with("InputValidationError: ") {
        ("Invalid tool parameters".to_owned(), tool_error(content))
    } else if disabled(message) {
        let shown = web_permission_text(message, true).into_owned();
        (shown.clone(), shown)
    } else {
        return None;
    };
    let detail = detail.lines().map(str::to_owned).collect();
    Some(Entry::CallError { shown, detail })
}

/// Adds what a call left beside another to the transcript: a member joins the group ending it.
pub(super) fn leave(entry: Entry, transcript: &mut Entries) {
    match entry {
        Entry::Group(members) => members.into_iter().for_each(|m| join(m, transcript)),
        entry => transcript.push(entry),
    }
}

/// Adds the rows the call `id`, which did not run, leaves, on the row of the thinking before it
/// where only thinking is there, with the call's row for the detailed transcript, `opened`, where
/// that shows one (fixtures/terminal/thinking-with-calls-120x40.json, main-asks).
pub(super) fn refuse(id: &str, entry: Entry, opened: Option<String>, transcript: &mut Entries) {
    match (transcript.last_mut(), entry) {
        (Some(Entry::Group(members)), Entry::Rows(rows)) if grouped::thoughts(members) => {
            members.push(Folded::not_run(id, rows, opened));
        }
        (_, entry) => transcript.push(entry),
    }
}

/// Adds `member` to the group ending the transcript, or starts one with it.
pub(super) fn join(member: Folded, transcript: &mut Entries) {
    match transcript.last_mut() {
        // A group that draws nothing may be behind the rows the classic renderer has printed: a
        // member that is counted starts a group of its own.
        Some(Entry::Group(members))
            if (member.kind == grouped::Kind::Unshown || !grouped::silent(members))
                && !grouped::closed(members) =>
        {
            members.push(member)
        }
        // Under any other call's rows it stands by itself.
        _ if member.kind == grouped::Kind::Loaded => {
            transcript.extend(member.detail.map(|(row, _)| Entry::Refusal(row)));
        }
        _ => transcript.push(Entry::Group(vec![member])),
    }
}

/// `row` as the comparator draws a call row wider than the screen: what follows its first `lead`
/// cells broken by cell (a wide character that does not fit the last cell starting the next row),
/// each row after the first `lead` cells in (fixtures/terminal/tool-call-rows-wide-120x40.json).
pub(super) fn wrapped(row: &str, lead: usize, width: usize) -> Laid {
    let at = row.char_indices().nth(lead).map_or(row.len(), |(at, _)| at);
    let (head, text) = row.split_at(at);
    Laid::wrapped(text, width.saturating_sub(lead), head, &" ".repeat(lead))
}

pub(in super::super) const MOVE_HINT: &str = "     (ctrl+b to run in background)";
/// The same in the detailed transcript, where Ctrl+B turns a page
/// (fixtures/terminal/thinking-with-calls-120x40.json, main-worded-detail).
pub(in super::super) const MOVE_CHORD_HINT: &str = "     (ctrl+x ctrl+b to run in background)";
/// How a finished Turn's completion row starts.
pub(super) const WORKED: &str = "✻ Worked for ";

/// A finished Turn's completion row: how long it ran and the local time it finished.
pub(super) fn worked_row(elapsed: Duration, clock: &str) -> String {
    format!("{WORKED}{} · done {clock}", duration(elapsed))
}

/// The rows under a ListAgents or SendMessage call named `tool` that ran (`Some(true)`) or was
/// refused (`Some(false)`) with `content`: none for a listing, the answer's row for a send that
/// ran, the error for a refused one; None for any other outcome, drawn as any tool's.
pub(super) fn message_rows(tool: &str, ran: Option<bool>, content: &str) -> Option<Option<String>> {
    match ran? {
        true if tool == messaging::LIST.name => Some(None),
        true => Some(messaging::shown(content)),
        false => Some(
            content
                .strip_prefix("<tool_use_error>")
                .and_then(|issue| issue.strip_suffix("</tool_use_error>"))
                .map(|issue| format!("Error: {issue}")),
        ),
    }
}

// fixtures/context/tool-search-120x40.json: discovery itself draws no row.
pub(super) fn search_error(content: &str, transcript: &mut Entries) {
    if let Some(issue) = content
        .strip_prefix("<tool_use_error>")
        .and_then(|s| s.strip_suffix("</tool_use_error>"))
        .filter(|s| s.starts_with("InputValidationError:"))
    {
        transcript.push(Entry::ToolError(
            format!("Error: {issue}")
                .lines()
                .map(str::to_owned)
                .collect(),
        ));
    }
}

pub(super) fn single_bash(reply: &Message) -> bool {
    let Message::AssistantBlocks(blocks) = reply else {
        return false;
    };
    let mut calls = blocks.iter().filter_map(|block| match block {
        Content::ToolUse(call) => Some(call),
        _ => None,
    });
    calls.next().is_some_and(|call| call.name == "Bash") && calls.next().is_none()
}

/// A refusal's marker follows the whole result batch, including cancellations.
/// Stop at the next prompt or reply, even when the batch has no marker.
pub(super) fn tool_marker(records: &[Record], at: usize) -> Option<Phase> {
    let (before, results) = records.split_at(at);
    for (i, record) in results.iter().enumerate() {
        let followed_by_prompt = matches!(results.get(i + 1), Some(Record::Prompt { .. }));
        let blocks = match record {
            Record::QueuedRefusal if followed_by_prompt => return Some(Phase::Asking),
            Record::QueuedRefusal => return Some(Phase::Running),
            Record::Message(Message::UserBlocks(blocks)) => blocks,
            _ => break,
        };
        for block in blocks {
            let Content::Text(text) = block else { continue };
            if text.trim_end_matches('\n') != INTERRUPTED {
                continue;
            }
            // A prompt can arrive after Bash has stopped. Its presence alone
            // cannot turn the separate, LF-free marker into a permission refusal.
            if i == 0 || (text == INTERRUPTED && !followed_by_prompt) {
                return Some(Phase::Running);
            }
            if i == 1
                && blocks.len() == 1
                && text == INTERRUPTED
                && matches!(before.last(), Some(Record::Message(reply)) if single_bash(reply))
            {
                return Some(Phase::Running);
            }
            return Some(Phase::Asking);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command's call rows drop its control characters and show a direction mark that
    /// reorders as U+FFFD, as its output does (chunk-jejvrp4j.js `Sc`). The Bash tool refuses
    /// the control characters; a saved Session may hold them.
    #[test]
    fn a_commands_call_rows_drop_its_control_characters() {
        let input = serde_json::json!({
            "command": "echo a\u{7}b\u{1b}[31mc\u{9b}\u{202e}d\u{200b}e\nf"
        });
        let call = ToolUse {
            id: "toolu_1".into(),
            name: "Bash".into(),
            input: input.as_object().unwrap().clone(),
        };
        let mut ran = Call::streaming("Bash".into(), Instant::now(), &McpTools::default());
        ran.describe(&call, None);
        ran.keep_result("out");
        let mut transcript = Entries::default();
        ran.record_run(&mut transcript);
        let rows: Vec<String> = (transcript.iter())
            .flat_map(|entry| entry.transcript_rows(120, true, true))
            .collect();
        let row = "● Bash(echo abc\u{fffd}d\u{200b}e";
        assert!(rows.iter().any(|drawn| drawn == row), "{rows:#?}");
        // The row a sub-agent's call takes under its Agent row.
        let row = "Bash(echo abc\u{fffd}d\u{200b}e\\nf)";
        let call = Content::ToolUse(call);
        assert_eq!(Call::agent_progress(&call).as_deref(), Some(row));
    }
}
