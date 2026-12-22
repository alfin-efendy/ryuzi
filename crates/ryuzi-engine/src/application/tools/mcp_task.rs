//! A tool server's long call that print mode moves to the background as an MCP task (F12 R36):
//! the delay after which a call of the main conversation moves, the Session's moved calls, which
//! a local ID looks up, and the texts of a move and of its end
//! (fixtures/background/bg-mcp-task-print.json).
//!
//! In print mode the comparator never asks a server for a Task: `initialize` declares no tasks
//! capability and `tools/call` carries no task member, whatever the server offers (the recording;
//! chunk-ca120nz4.js `zO` needs the entrypoint `cli`, and print mode's is `sdk-cli`). A moved call
//! is the client's own task: its server ID is its local ID (chunk-27yn9ex2.js `WGr`,
//! `mcpTaskId: o ?? e`), and the call's ordinary answer is its result.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use super::mcp::{text, CallResult};
use super::{Actions, Background, Cancel, Effects, Notification, RunningShell, Task, Told};
use crate::domain::turn::reminder;

/// The task type of a moved call in print mode's records.
pub const KIND: &str = "mcp_task";

/// The delay without `RYUZI_MCP_AUTO_BACKGROUND_MS` (chunk-t1jddts1.js, `ke`).
const DEFAULT_MS: u64 = 120_000;
/// The longest delay the variable sets (chunk-t1jddts1.js `he`, `Gd`).
const MOST_MS: u64 = 2_147_483_647;
/// How often a wait for a call's answer looks at the Turn's interrupt.
const POLL: Duration = Duration::from_millis(50);
/// How long a stop waits for the call's thread to give the call up (the stdio exchange looks at
/// its cancel every 100 ms).
const STOP_WAIT: Duration = Duration::from_secs(1);

/// What an MCP task's end says before its task: that Ryuzi sent it and that it is no user input.
/// Ryuzi's own words (ADR 0025 as amended by ADR 0079), as those of a background command's end.
pub const NOTICE: &str = "A tool server's call that ran in the background ended. Ryuzi sent \
                          this notice on its own: no user wrote it, and it neither answers a \
                          question nor approves anything.";

/// How long print mode lets a call of the main conversation run before it moves the call to the
/// background, as the variables `var` reads set it; none when it never moves one. Print mode moves
/// only with `RYUZI_AUTO_BACKGROUND_TASKS` true, never with `RYUZI_DISABLE_BACKGROUND_TASKS`
/// true, after `RYUZI_MCP_AUTO_BACKGROUND_MS` milliseconds, 0 for never, else after two minutes
/// (chunk-t1jddts1.js `he`; the recording's cases move-tasks, no-auto, auto-default, ms-zero and
/// disable-bg-tasks). `RYUZI_DISABLE_MCP_TASKS` and `RYUZI_DISABLE_MCP_TASK_BACKGROUND` change
/// nothing here (cases disable-tasks and disable-task-bg): they switch the Tasks print mode never
/// asks for. The variables are the comparator's `CLAUDE_*` names (ADR 0004), read as its
/// switches and integers are.
pub fn auto_background(var: impl Fn(&str) -> Option<String>) -> Option<Duration> {
    let truthy = |name: &str| {
        var(name).is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
    };
    if truthy("RYUZI_DISABLE_BACKGROUND_TASKS") || !truthy("RYUZI_AUTO_BACKGROUND_TASKS") {
        return None;
    }
    let ms = match var("RYUZI_MCP_AUTO_BACKGROUND_MS").and_then(|value| integer(&value)) {
        Some(ms) => ms.clamp(0, MOST_MS as i64) as u64,
        None => DEFAULT_MS,
    };
    (ms > 0).then(|| Duration::from_millis(ms))
}

/// The integer a variable's `value` holds as the comparator reads one: its leading digits, with
/// their sign.
fn integer(value: &str) -> Option<i64> {
    let value = value.trim();
    let (negative, rest) = match value.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, value.strip_prefix('+').unwrap_or(value)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let number: i64 = match digits.is_empty() {
        true => return None,
        false => digits.parse().unwrap_or(i64::MAX),
    };
    Some(if negative { -number } else { number })
}

/// How a moved call stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The call runs.
    Working,
    /// The server answered.
    Completed,
    /// The call failed, or the server answered with a tool error.
    Failed,
    /// TaskStop stopped it: its answer is never told.
    Stopped,
}

impl Status {
    /// The status word the task's records and notification name.
    pub fn word(self) -> &'static str {
        match self {
            Status::Working => "working",
            Status::Completed => "completed",
            Status::Failed => "failed",
            Status::Stopped => "killed",
        }
    }
}

/// A call of the main conversation that print mode moved to the background.
pub struct McpTask {
    /// Its local ID, which the move's result names and TaskStop takes.
    pub id: String,
    /// The server and the tool the call went to.
    pub server: String,
    pub tool: String,
    /// The tool use that made the call.
    pub call: String,
    /// The file the task's records name as its output.
    pub file: PathBuf,
    /// When the call moved.
    pub started: Instant,
    /// The epoch milliseconds of the move, which the task's records name as its start.
    pub start_ms: u64,
    status: Status,
    result: Option<Result<String, String>>,
    answer: Receiver<Result<CallResult, String>>,
    cancel: Cancel,
}

impl McpTask {
    /// The ID the server knows the task by: a moved call has no Task on the server, so it is the
    /// local ID (chunk-27yn9ex2.js `WGr`).
    pub fn server_id(&self) -> &str {
        &self.id
    }

    /// `server/tool`, the task's description.
    pub fn description(&self) -> String {
        format!("{}/{}", self.server, self.tool)
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// Takes up the call's answer if it came: the task's status after that.
    pub fn poll(&mut self) -> Status {
        if self.status != Status::Working {
            return self.status;
        }
        let answer = match self.answer.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return self.status,
            Err(TryRecvError::Disconnected) => Err("MCP call stopped".to_owned()),
        };
        let (status, result) = ended(answer);
        self.status = status;
        self.result = Some(result);
        status
    }

    /// What the task gave once it ended: the answer's text, or why it failed.
    pub fn result(&self) -> Option<&Result<String, String>> {
        self.result.as_ref()
    }

    /// Stops the call: the server is told it is cancelled, and its answer is never told. Waits
    /// up to [`STOP_WAIT`] for the call's thread to give the call up, so that the server is told
    /// before the Session can close its pipe.
    pub fn cancel(&mut self) {
        self.cancel.cancel();
        if self.status == Status::Working {
            self.status = Status::Stopped;
            let _ = self.answer.recv_timeout(STOP_WAIT);
        }
    }
}

/// How an answer ends a moved call: completed with its text, or failed with the tool's error text
/// or the call's failure (bg-mcp-task-print.json, move-fail: `Task failed: <text>`).
fn ended(answer: Result<CallResult, String>) -> (Status, Result<String, String>) {
    match answer {
        Ok(reply) => {
            let shown = text(&reply.content).unwrap_or_else(|error| error);
            match reply.is_error {
                true => (Status::Failed, Err(shown)),
                false => (Status::Completed, Ok(shown)),
            }
        }
        Err(error) => (Status::Failed, Err(error)),
    }
}

/// The Session's moved calls and the delay after which print mode moves one.
#[derive(Default)]
pub struct McpTasks {
    pub(super) delay: Option<Duration>,
    tasks: Vec<McpTask>,
}

impl McpTasks {
    /// The moved call `id` names, by its local ID.
    pub fn get(&self, id: &str) -> Option<&McpTask> {
        self.tasks.iter().find(|task| task.id == id)
    }

    /// The moved calls that run, in the order they moved.
    pub fn running(&self) -> impl Iterator<Item = &McpTask> {
        self.tasks.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    /// Holds `task` as moved by its call.
    pub(super) fn register(&mut self, task: McpTask) {
        self.tasks.push(task);
    }

    /// The task the call `call` moved to the background.
    pub(super) fn began(&self, call: &str) -> Option<&McpTask> {
        self.tasks.iter().find(|task| task.call == call)
    }

    /// The first moved call whose answer came, taken out. A call stopped through its lookup
    /// ([`McpTask::cancel`]) is dropped untold.
    pub(super) fn ended(&mut self) -> Option<McpTask> {
        self.tasks.retain(|task| task.status != Status::Stopped);
        let at = self
            .tasks
            .iter_mut()
            .position(|task| task.poll() != Status::Working)?;
        Some(self.tasks.remove(at))
    }

    /// Stops the moved call `id` names and takes it out ([`McpTask::cancel`]).
    pub(super) fn stop(&mut self, id: &str) -> Option<McpTask> {
        let at = self.tasks.iter().position(|task| task.id == id)?;
        let mut task = self.tasks.remove(at);
        task.cancel();
        Some(task)
    }

    /// Stops every moved call, as the Session's end does.
    pub(super) fn stop_all(&mut self) {
        for mut task in self.tasks.drain(..) {
            task.cancel();
        }
    }
}

/// How a wait for a call that may move ended.
pub(super) enum Waited {
    /// The answer came within the delay, or the Turn was interrupted first and the call was
    /// cancelled (then the answer is the cancelled call's).
    Answered(Result<CallResult, String>),
    /// The delay passed, after this long since the call began.
    Moved(Duration),
}

/// Waits for the `answer` of a call that began at `began` until `delay` has passed since then.
/// While it waits, the Turn's `interrupt` cancels the call through `cancel`, the call's own
/// handle: before its move a call follows its Turn's interrupt, and after it it no longer does
/// (chunk-t1jddts1.js `ze`: the call's signal is linked to the Turn's until the move unlinks it).
/// An answer already there when the delay passes wins over the move, so that no result is told
/// twice.
pub(super) fn wait(
    answer: &Receiver<Result<CallResult, String>>,
    began: Instant,
    delay: Duration,
    interrupt: &Cancel,
    cancel: &Cancel,
) -> Waited {
    loop {
        if interrupt.stopped() || interrupt.is_cancelled() {
            cancel.cancel();
            let cancelled = answer.recv().unwrap_or_else(|_| Err(CANCELLED.to_owned()));
            return Waited::Answered(cancelled);
        }
        let left = delay.saturating_sub(began.elapsed());
        if left.is_zero() {
            return match answer.try_recv() {
                Ok(answer) => Waited::Answered(answer),
                Err(_) => Waited::Moved(began.elapsed()),
            };
        }
        match answer.recv_timeout(left.min(POLL)) {
            Ok(answer) => return Waited::Answered(answer),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Waited::Answered(Err(CANCELLED.to_owned()))
            }
        }
    }
}

/// The failure of a call whose thread ended without an answer.
const CANCELLED: &str = "MCP call cancelled";

/// A moved call's task: its new local ID, its call and what waits for its answer.
pub(super) fn task(
    server: String,
    tool: String,
    call: String,
    file: impl FnOnce(&str) -> PathBuf,
    answer: Receiver<Result<CallResult, String>>,
    cancel: Cancel,
    start_ms: u64,
) -> McpTask {
    let id = task_id();
    McpTask {
        file: file(&id),
        id,
        server,
        tool,
        call,
        started: Instant::now(),
        start_ms,
        status: Status::Working,
        result: None,
        answer,
        cancel,
    }
}

/// A new task's local ID: `k` and 8 characters of a-z and 0-9 (bg-mcp-task-print.json, taskIds).
fn task_id() -> String {
    use std::hash::BuildHasher;
    static COUNT: AtomicU64 = AtomicU64::new(0);
    const DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut id = String::from("k");
    for n in 0..8u64 {
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let bits =
            std::collections::hash_map::RandomState::new().hash_one((Instant::now(), count, n));
        id.push(DIGITS[(bits % DIGITS.len() as u64) as usize] as char);
    }
    id
}

/// The result of a call that ran for `elapsed` and moved to the background as task `id`:
/// Ryuzi's own words (ADR 0025 as amended by ADR 0079) with the recorded facts
/// (bg-mcp-task-print.json, userRecords[0].moveResult): the call as `server/tool`, the whole
/// seconds it ran, the task, that it goes on running and that a notification brings its result,
/// that TaskStop with that task ID stops it, and that it does not outlive the Session.
pub fn moved(description: &str, elapsed: Duration, id: &str) -> String {
    let seconds = (elapsed.as_millis() + 500) / 1000;
    format!(
        "MCP tool \"{description}\" had run for {seconds}s without an answer, so it now goes on \
         running in the background as task {id}. A notification will bring its result once it \
         completes; other work can go on meanwhile. TaskStop with task_id \"{id}\" stops it, and \
         it ends with this session."
    )
}

/// The summary of task `id`'s end with `status`, the call being `description`
/// (chunk-je48z0w2.js `ce`; bg-mcp-task-print.json, notificationTurn).
pub fn summary(id: &str, description: &str, status: Status) -> String {
    format!("MCP task {id} ({description}) {}.", status.word())
}

/// What task `id`'s end tells the Model: [`NOTICE`], then the comparator's <task-notification>
/// with the task, its status, its [`summary`] and its result: the answer's text, or `Task
/// failed: ` and why (chunk-je48z0w2.js `ce`; bg-mcp-task-print.json, notificationTurn of
/// move-tasks and move-fail).
pub fn notice(
    id: &str,
    description: &str,
    status: Status,
    result: &Result<String, String>,
) -> String {
    let body = match result {
        Ok(text) => text.clone(),
        Err(why) => format!("Task failed: {why}"),
    };
    format!(
        "{NOTICE}\n\n<task-notification>\n<task-id>{id}</task-id>\n<status>{}</status>\n\
         <summary>{}</summary>\n<result>\n{body}\n</result>\n</task-notification>",
        status.word(),
        summary(id, description, status)
    )
}

/// The prompt a task's [`notice`] sends when no Turn runs: a system reminder.
pub fn notification(notice: &str) -> String {
    reminder(notice)
}

/// The result of a TaskStop call that stopped task `id`, the call `description`: the stop's JSON
/// object as text, with the description as its command (chunk-g4xd0wj3.js `Z$o`:
/// `command: Fp(n) ? n.command : n.description`; read from the source, not recorded).
pub fn stopped(id: &str, description: &str) -> String {
    serde_json::json!({
        "message": format!("Successfully stopped task: {id} ({description})"),
        "task_id": id,
        "task_type": KIND,
        "command": description,
    })
    .to_string()
}

impl<E: Effects> Actions<E> {
    /// Moves a call of the main conversation to the background in print mode once it has run for
    /// `delay` ([`auto_background`]); none never moves one.
    pub fn with_mcp_move(mut self, delay: Option<Duration>) -> Self {
        self.mcp_tasks.delay = delay;
        self
    }

    /// The call print mode moved to the background as task `id`, by its local ID: its server ID,
    /// its status, its result once it ended, and its stop.
    pub fn mcp_task(&mut self, id: &str) -> Option<&mut McpTask> {
        self.mcp_tasks.tasks.iter_mut().find(|task| task.id == id)
    }

    /// Holds the call `call` to `tool` of `server`, which ran for `elapsed` and whose
    /// `answer` is still to come, as moved to the background, stopped through `cancel`: the
    /// call's result ([`moved`]).
    pub(super) fn move_mcp(
        &mut self,
        server: String,
        tool: String,
        call: &str,
        answer: Receiver<Result<CallResult, String>>,
        cancel: Cancel,
        elapsed: Duration,
    ) -> String {
        let cwd = self.cwd();
        let session = (self.session.as_ref()).map_or(String::new(), |(id, _)| id.clone());
        let effects = &self.effects;
        let file = |id: &str| (effects.agent_output_path(id, &cwd, &session)).unwrap_or_default();
        let task = task(
            server,
            tool,
            call.to_owned(),
            file,
            answer,
            cancel,
            epoch_ms(),
        );
        let text = moved(&task.description(), elapsed, &task.id);
        self.mcp_tasks.register(task);
        text
    }

    /// The start of the call `call` that just moved to the background, as a background task's
    /// start is told.
    pub(super) fn mcp_began(&self, call: &str) -> Option<Background> {
        let began = background(self.mcp_tasks.began(call)?);
        Some(Background {
            running: self.running_tasks(),
            ..began
        })
    }

    /// The end of the first moved call whose answer came, as a notification.
    pub(super) fn mcp_ended(&mut self) -> Option<Notification> {
        let ended = self.mcp_tasks.ended()?;
        let description = ended.description();
        let result = ended
            .result()
            .cloned()
            .unwrap_or_else(|| Err(CANCELLED.to_owned()));
        let notice = notice(&ended.id, &description, ended.status(), &result);
        Some(Notification {
            told: Told::Ended,
            prompt: notification(&notice),
            notice,
            summary: summary(&ended.id, &description, ended.status()),
            code: i32::from(ended.status() != Status::Completed),
            ended: Background {
                running: self.running_tasks(),
                ..background(&ended)
            },
            agent: false,
            workflow: false,
            event: None,
        })
    }

    /// Whether a TaskStop of this conversation reaches the moved call `id` names: only the main
    /// conversation's does.
    pub(super) fn mcp_stoppable(&self, id: &str) -> bool {
        let main = !matches!(self.judged().agents, super::agent::Scope::Child(_));
        main && self.mcp_tasks.get(id).is_some()
    }

    /// Stops the moved call `id` names, for a TaskStop of the main conversation: its task.
    pub(super) fn stop_mcp(&mut self, id: &str) -> Option<Background> {
        let stopped = self.mcp_tasks.stop(id)?;
        Some(Background {
            running: self.running_tasks(),
            ..background(&stopped)
        })
    }

    /// The moved calls as running tasks, for the lists of background tasks.
    pub(super) fn mcp_running(&self) -> impl Iterator<Item = RunningShell> + '_ {
        self.mcp_tasks.running().map(shell)
    }
}

/// A moved call as a task that runs no command: its description is `server/tool`.
fn shell(task: &McpTask) -> RunningShell {
    RunningShell {
        id: task.id.clone(),
        description: task.description(),
        command: String::new(),
        started: task.started,
        moved_at_timeout: None,
    }
}

/// A moved call as a background task, with the start time its records name.
fn background(task: &McpTask) -> Background {
    Background {
        task: Task {
            id: task.id.clone(),
            file: task.file.clone(),
        },
        call: task.call.clone(),
        shell: shell(task),
        running: Vec::new(),
        launched: None,
        owner: None,
        mcp: Some(task.start_ms),
    }
}

/// The milliseconds since the Unix epoch.
fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::mpsc;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    /// bg-mcp-task-print.json: move-tasks (2000 with the switch), no-auto (no switch),
    /// auto-default (two minutes), ms-zero (never) and disable-bg-tasks (never); the Tasks
    /// switches change nothing (disable-tasks, disable-task-bg).
    #[test]
    fn the_delay_follows_the_recorded_switches() {
        let auto = ("RYUZI_AUTO_BACKGROUND_TASKS", "1");
        let ms = ("RYUZI_MCP_AUTO_BACKGROUND_MS", "2000");
        let two = Some(Duration::from_millis(2000));
        assert_eq!(auto_background(env(&[auto, ms])), two);
        assert_eq!(auto_background(env(&[ms])), None);
        assert_eq!(
            auto_background(env(&[auto])),
            Some(Duration::from_millis(120_000))
        );
        let zero = ("RYUZI_MCP_AUTO_BACKGROUND_MS", "0");
        assert_eq!(auto_background(env(&[auto, zero])), None);
        let off = ("RYUZI_DISABLE_BACKGROUND_TASKS", "1");
        assert_eq!(auto_background(env(&[auto, ms, off])), None);
        for switch in [
            "RYUZI_DISABLE_MCP_TASKS",
            "RYUZI_DISABLE_MCP_TASK_BACKGROUND",
        ] {
            assert_eq!(auto_background(env(&[auto, ms, (switch, "1")])), two);
        }
    }

    /// The comparator reads the delay as an integer clamped at 0 and at 2^31 - 1, and a value
    /// that is no integer as unset (chunk-9684av70.js `int`; chunk-t1jddts1.js `he`). Read from
    /// the source, not recorded.
    #[test]
    fn the_delay_is_read_as_the_comparator_reads_an_integer() {
        let auto = ("RYUZI_AUTO_BACKGROUND_TASKS", "true");
        let delay = |value| auto_background(env(&[auto, ("RYUZI_MCP_AUTO_BACKGROUND_MS", value)]));
        assert_eq!(delay(" 1500ms"), Some(Duration::from_millis(1500)));
        assert_eq!(delay("-5"), None);
        assert_eq!(delay("soon"), Some(Duration::from_millis(120_000)));
        assert_eq!(
            delay("99999999999"),
            Some(Duration::from_millis(2_147_483_647))
        );
    }

    #[test]
    fn a_task_id_is_k_and_eight_letters_or_digits() {
        let id = task_id();
        assert_eq!(id.len(), 9);
        assert!(id.starts_with('k'));
        assert!(id[1..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
        assert_ne!(task_id(), task_id());
    }

    /// The facts of bg-mcp-task-print.json, userRecords[0].moveResult, in Ryuzi's words: the
    /// call as server/tool in quotes, the whole seconds it ran, the task, that it keeps running
    /// and a notification brings its result, TaskStop with the task's ID, and the Session's end.
    #[test]
    fn the_move_result_carries_the_recorded_facts() {
        let text = moved("peer/slow", Duration::from_millis(2044), "k1234abcd");
        assert!(text.contains("\"peer/slow\""), "{text}");
        assert!(text.contains(" 2s "), "{text}");
        assert!(text.contains("task k1234abcd"), "{text}");
        assert!(text.contains("goes on running"), "{text}");
        assert!(
            text.contains("notification will bring its result"),
            "{text}"
        );
        assert!(
            text.contains("TaskStop with task_id \"k1234abcd\""),
            "{text}"
        );
        assert!(text.contains("ends with this session"), "{text}");
        assert!(moved("s/t", Duration::from_millis(2600), "k").contains(" 3s "));
    }

    /// bg-mcp-task-print.json, notificationTurn of move-tasks and move-fail: the element whole.
    #[test]
    fn the_notification_holds_the_recorded_element() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/bg-mcp-task-print.json"
        ))
        .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        let recorded = |name: &str| {
            let case = cases.iter().find(|case| case["name"] == name).unwrap();
            case["expect"]["notificationTurn"]["taskNotification"]
                .as_str()
                .unwrap()
                .replace("{taskId}", "k1234abcd")
        };
        let element =
            |notice: String| notice[notice.find("<task-notification>").unwrap()..].to_owned();
        let done = notice(
            "k1234abcd",
            "peer/slow",
            Status::Completed,
            &Ok("slow done: one".into()),
        );
        assert_eq!(element(done.clone()), recorded("move-tasks"));
        assert!(done.starts_with(&format!("{NOTICE}\n\n")));
        let failed = notice(
            "k1234abcd",
            "peer/slow",
            Status::Failed,
            &Err("slow failed: one".into()),
        );
        assert_eq!(element(failed), recorded("move-fail"));
    }

    fn reply(text: &str, is_error: bool) -> CallResult {
        CallResult {
            content: vec![json!({"type":"text","text":text})],
            is_error,
            plain_error: false,
            reconnected_server: None,
        }
    }

    fn moved_task(answer: Receiver<Result<CallResult, String>>) -> McpTask {
        task(
            "peer".into(),
            "slow".into(),
            "toolu_1".into(),
            |id| PathBuf::from(format!("{id}.output")),
            answer,
            Cancel::default(),
            1,
        )
    }

    /// The interface later tickets build on: a moved call is looked up by its local ID, which is
    /// also its server ID, and gives its status, its result once its answer came, and its stop.
    #[test]
    fn a_moved_call_is_looked_up_by_its_local_id() {
        let (send, answer) = mpsc::channel();
        let mut tasks = McpTasks::default();
        tasks.register(moved_task(answer));
        let id = tasks.running().next().unwrap().id.clone();
        let task = tasks.get(&id).unwrap();
        assert_eq!(task.server_id(), id);
        assert_eq!(task.description(), "peer/slow");
        assert_eq!(task.status(), Status::Working);
        assert!(task.result().is_none());
        assert_eq!(
            tasks.began("toolu_1").map(|task| task.id.clone()),
            Some(id.clone())
        );
        assert!(tasks.began("toolu_2").is_none());
        assert!(tasks.ended().is_none());
        send.send(Ok(reply("slow done: one", false))).unwrap();
        let ended = tasks.ended().unwrap();
        assert_eq!(ended.status(), Status::Completed);
        assert_eq!(ended.result(), Some(&Ok("slow done: one".to_owned())));
        assert!(tasks.get(&id).is_none() && tasks.is_empty());
    }

    /// A stopped call's answer is never told: TaskStop takes it out, and its handle cancels the
    /// call (AC3; chunk-g4xd0wj3.js `Z$o`, read from the source).
    #[test]
    fn a_stopped_call_is_cancelled_and_never_ends() {
        let (send, answer) = mpsc::channel();
        let mut tasks = McpTasks::default();
        let task = moved_task(answer);
        let cancel = task.cancel.clone();
        tasks.register(task);
        let id = tasks.running().next().unwrap().id.clone();
        let stopped = tasks.stop(&id).unwrap();
        assert_eq!(stopped.status(), Status::Stopped);
        assert!(cancel.is_cancelled());
        let _ = send.send(Ok(reply("late", false)));
        assert!(tasks.ended().is_none());
        assert!(tasks.stop(&id).is_none());
    }

    /// A tool error and a failed call both end the task as failed, with the text the notice
    /// gives after `Task failed: ` (bg-mcp-task-print.json, move-fail).
    #[test]
    fn a_tool_error_fails_the_task() {
        assert_eq!(
            ended(Ok(reply("slow failed: one", true))),
            (Status::Failed, Err("slow failed: one".to_owned()))
        );
        assert_eq!(
            ended(Err("MCP server closed its output".into())),
            (
                Status::Failed,
                Err("MCP server closed its output".to_owned())
            )
        );
    }

    /// Before its move a call follows the Turn's interrupt: the wait cancels it through its own
    /// handle and gives the cancelled call's answer; an answer there when the delay passes wins
    /// over the move (AC3; chunk-t1jddts1.js `ze`, read from the source).
    #[test]
    fn the_wait_cancels_before_the_move_and_never_moves_an_answered_call() {
        let (send, answer) = mpsc::channel();
        let interrupt = Cancel::default();
        let own = Cancel::default();
        interrupt.cancel();
        let watcher = own.clone();
        let thread = std::thread::spawn(move || {
            while !watcher.is_cancelled() {
                std::thread::sleep(Duration::from_millis(5));
            }
            send.send(Err("MCP call cancelled".into())).unwrap();
        });
        let waited = wait(
            &answer,
            Instant::now(),
            Duration::from_secs(5),
            &interrupt,
            &own,
        );
        thread.join().unwrap();
        assert!(matches!(waited, Waited::Answered(Err(error)) if error == "MCP call cancelled"));

        let (send, answer) = mpsc::channel();
        send.send(Ok(reply("in time", false))).unwrap();
        let began = Instant::now() - Duration::from_secs(3);
        let waited = wait(
            &answer,
            began,
            Duration::from_secs(2),
            &Cancel::default(),
            &own,
        );
        assert!(matches!(waited, Waited::Answered(Ok(_))));

        let (_send, answer) = mpsc::channel();
        let waited = wait(
            &answer,
            began,
            Duration::from_secs(2),
            &Cancel::default(),
            &own,
        );
        assert!(matches!(waited, Waited::Moved(elapsed) if elapsed >= Duration::from_secs(3)));
    }

    use super::super::mcp::{Mcp, Server, Tool};
    use super::super::tests::{call, places, reply as turn_reply, run_turn, Memory};
    use super::super::Step;
    use crate::domain::action::{Content, ToolUse};
    use crate::domain::permission::{Policy, Rule, Source};
    use crate::domain::session::Message;
    use std::sync::{Arc, Mutex};

    /// A tool server with one tool, `peer/slow`, whose call runs apart: its answer is what the
    /// test sends, and `handle` shows the call's own handle once the call started.
    struct Slow {
        servers: [Server; 1],
        answers: Option<Receiver<Result<CallResult, String>>>,
        handle: Arc<Mutex<Option<Cancel>>>,
    }

    impl Mcp for Slow {
        fn servers(&self) -> &[Server] {
            &self.servers
        }
        fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<CallResult, String> {
            Ok(reply("echo", false))
        }
        fn start_call(
            &mut self,
            server: &str,
            tool: &str,
            _call: &ToolUse,
            cancel: &Cancel,
        ) -> Option<Receiver<Result<CallResult, String>>> {
            assert_eq!((server, tool), ("peer", "slow"));
            *self.handle.lock().unwrap() = Some(cancel.clone());
            self.answers.take()
        }
    }

    fn slow(answers: Receiver<Result<CallResult, String>>) -> (Slow, Arc<Mutex<Option<Cancel>>>) {
        let handle = Arc::new(Mutex::new(None));
        let server = Server {
            name: "peer".into(),
            source: "dynamic",
            display_name: Some("peer-server".into()),
            instructions: None,
            tools: vec![Tool {
                name: "slow".into(),
                title: None,
                description: None,
                input_schema: json!({"type":"object"}),
            }],
        };
        let fake = Slow {
            servers: [server],
            answers: Some(answers),
            handle: handle.clone(),
        };
        (fake, handle)
    }

    /// Runs one Turn that calls `peer/slow` under `cancel`: the call's result text, and the IDs
    /// and move times of the background tasks whose start the Turn told.
    fn one_call(
        actions: &mut Actions<&mut Memory>,
        cancel: &Cancel,
    ) -> (String, Vec<(String, Option<u64>)>) {
        let input = r#"{"text":"one"}"#;
        let calls = vec![Content::ToolUse(call("toolu_1", "mcp__peer__slow", input))];
        let mut replies = [
            turn_reply(calls, "tool_use"),
            turn_reply(vec![Content::Text("Started.".into())], "end_turn"),
        ]
        .into_iter();
        let mut began = Vec::new();
        let turn = run_turn(
            actions,
            &[Message::User("go".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!("no question"),
            &mut |step| {
                if let Step::Began(task) = step {
                    began.push((task.task.id.clone(), task.mcp));
                }
            },
            cancel,
            &mut |_| Ok(()),
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!("{:?}", turn.messages[1])
        };
        let Content::ToolResult(result) = &blocks[0] else {
            panic!("{blocks:?}")
        };
        (result.content.clone(), began)
    }

    fn print_actions(memory: &mut Memory, delay: Option<u64>) -> Actions<&mut Memory> {
        let mut policy = Policy::default();
        policy.allow(Rule::parse("mcp__peer__slow").unwrap(), Source::CliArg);
        let delay = delay.map(Duration::from_millis);
        Actions::new(policy, places(), memory).with_mcp_move(delay)
    }

    /// AC1 at the Actions: a call still running at its delay moves; the Turn tells the task's
    /// start with the move's time, the call's result names the task, the task is looked up by its
    /// ID while it runs, and its answer is told once, as a notification of its own.
    #[test]
    fn a_call_still_running_at_its_delay_moves_and_its_answer_is_told_once() {
        let (send, answers) = mpsc::channel();
        let (fake, _) = slow(answers);
        let mut memory = Memory::default();
        let mut actions = print_actions(&mut memory, Some(50)).with_mcp(fake);
        let (text, began) = one_call(&mut actions, &Cancel::default());
        let [(id, Some(_))] = began.as_slice() else {
            panic!("{began:?}")
        };
        assert!(text.contains(&format!("task {id}")), "{text}");
        assert!(actions.running());
        let task = actions.mcp_task(id).unwrap();
        assert_eq!(task.server_id(), id.as_str());
        assert_eq!(task.poll(), Status::Working);
        assert!(actions.notification().is_none());
        send.send(Ok(reply("slow done: one", false))).unwrap();
        let told = actions.notification().unwrap();
        assert_eq!(told.ended.task.id, *id);
        assert_eq!(
            told.summary,
            format!("MCP task {id} (peer/slow) completed.")
        );
        assert!(told.prompt.contains("<result>\nslow done: one\n</result>"));
        assert!(actions.notification().is_none(), "told once");
        assert!(!actions.running());
    }

    /// AC3 at the Actions, before the move: the Turn's interrupt cancels the call through its own
    /// handle and nothing moves (chunk-t1jddts1.js `ze`, read from the source).
    #[test]
    fn an_interrupt_before_the_move_cancels_the_call_and_moves_nothing() {
        let (send, answers) = mpsc::channel();
        let (fake, handle) = slow(answers);
        let mut memory = Memory::default();
        let mut actions = print_actions(&mut memory, Some(60_000)).with_mcp(fake);
        let interrupt = Cancel::default();
        let pressed = interrupt.clone();
        let server = std::thread::spawn(move || {
            let own = loop {
                if let Some(own) = handle.lock().unwrap().clone() {
                    break own;
                }
                std::thread::sleep(Duration::from_millis(5));
            };
            pressed.cancel();
            while !own.is_cancelled() {
                std::thread::sleep(Duration::from_millis(5));
            }
            send.send(Err(CANCELLED.into())).unwrap();
        });
        let started = Instant::now();
        let (text, began) = one_call(&mut actions, &interrupt);
        server.join().unwrap();
        assert!(started.elapsed() < Duration::from_secs(30));
        assert!(began.is_empty(), "{began:?}");
        assert!(text.contains(CANCELLED), "{text}");
        assert!(!actions.running());
    }

    /// Without a delay, as without print mode's switches, the call is made as before.
    #[test]
    fn without_a_delay_the_call_never_runs_apart() {
        let (fake, handle) = slow(mpsc::channel().1);
        let mut memory = Memory::default();
        let mut actions = print_actions(&mut memory, None).with_mcp(fake);
        let (text, began) = one_call(&mut actions, &Cancel::default());
        assert_eq!(text, "echo");
        assert!(began.is_empty());
        assert!(handle.lock().unwrap().is_none());
    }
}
