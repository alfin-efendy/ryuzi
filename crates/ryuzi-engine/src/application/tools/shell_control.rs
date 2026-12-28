//! Background shell commands and their Session notifications.

use super::*;

/// What the call that started the background command `began` gives besides its result text, in
/// the journal and in print mode's stream: a Bash call the command's object, a Monitor call the
/// monitor's, with the timeout in force under `entrypoint`. An Agent call that launched a
/// sub-agent gives, in the stream alone, the launch's object, with the ID of the Model its
/// requests go to: the one chosen for it, else `model`, the Turn's
/// (fixtures/background/subagent-model-print.json, x-bg-c).
pub fn start_record(
    call: &ToolUse,
    began: &Background,
    model: &str,
    entrypoint: Entrypoint,
) -> Value {
    let task = &began.task;
    if let Some(launched) = &began.launched {
        let model = launched.model.as_deref().unwrap_or(model);
        let description = &began.shell.description;
        let resumable = launched.resumable;
        return agent::launch_record(task, description, model, &launched.prompt, resumable);
    }
    match monitor::input(&call.input, entrypoint) {
        Ok(input) if call.name == monitor::SPEC.name => monitor::record(&task.id, input.timeout_ms),
        _ => match &began.shell.moved_at_timeout {
            Some((output, ms)) => {
                bash::moved_record(&task.id, &task.file, &began.shell.command, output, *ms)
            }
            None => bash::background_record(&task.id, &task.file, &began.shell.command),
        },
    }
}

/// A background command's end: its notice, the prompt it sends when no Turn runs, the summary
/// that names the command and how it ended, its exit code, the command with the background
/// commands still running after it, and whether a sub-agent started it. A monitor's event and
/// its stop by Ryuzi are told the same way, and `told` says which this is, with the event or the
/// notice of the stop as the monitor gave it in `event`, which the interactive shell's row shows.
/// So is the end of a sub-agent launched in the background, with 1 as the code of one that
/// failed: `ended` names it as such ([`Background::launched`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub told: Told,
    pub notice: String,
    pub prompt: String,
    pub summary: String,
    pub code: i32,
    pub ended: Background,
    pub agent: bool,
    /// A workflow end waits until after the running Turn (workflow-inline-print.json, wf-quick).
    pub workflow: bool,
    pub event: Option<String>,
}

/// What a [`Notification`] tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// A background command ended by itself.
    Ended,
    /// A monitor that still runs sent an event.
    Event,
    /// An observer's report waited for the main conversation.
    Report,
    /// Messages of a sub-agent waited for the main conversation.
    Message,
    /// A sub-agent's message started a run of another, for the records alone.
    Began,
    /// Ryuzi stopped a monitor, at its timeout or for too much output: the notice of that is
    /// its last event.
    Expired,
}

impl Notification {
    /// The start of the run `task`, for the records alone.
    pub(super) fn began(task: Background) -> Self {
        Notification {
            told: Told::Began,
            notice: String::new(),
            prompt: String::new(),
            summary: String::new(),
            code: 0,
            ended: task,
            agent: false,
            workflow: false,
            event: None,
        }
    }
}

/// A background command the Actions started: its task, the call that started it and that call's
/// description, the Agent that owns it, and the watch of a monitor.
#[derive(Debug, Clone)]
pub(super) struct Started {
    pub(super) task: Task,
    pub(super) call: String,
    pub(super) shell: RunningShell,
    pub(super) owner: Option<agent::Owner>,
    pub(super) watch: Option<monitor::Shared>,
    pub(super) _posted: Arc<board::Posted>,
}

/// How a command came to run in the background: a Bash call asked for it, the user moved a
/// running command there, or a Monitor call started it with this timeout in milliseconds and
/// this watch.
pub(super) enum Start {
    Asked,
    Moved,
    /// A message sent to the sub-agent whose command it is moved it.
    Forwarded,
    Monitor(f64, monitor::Shared),
    /// Print mode moved a command that reached this timeout, after it printed this.
    TimedOut(Duration, String),
}

/// A background command that started, that a TaskStop call ended or that ended by itself: its
/// task, the call that started it, what it runs, and the background tasks still running after
/// the change ([`Actions::running_tasks`]). A sub-agent launched in the background is told the
/// same way, with what a command does not have in `launched`. A sub-agent's own command names
/// that sub-agent's ID in `owner`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Background {
    pub task: Task,
    pub call: String,
    pub shell: RunningShell,
    pub running: Vec<RunningShell>,
    pub launched: Option<agent::Launched>,
    pub owner: Option<String>,
    /// For a call to a tool server that print mode moved to the background: the epoch
    /// milliseconds of the move, which its records name as its start ([`super::mcp_task`]).
    pub mcp: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningShell {
    pub id: String,
    pub description: String,
    pub command: String,
    pub started: Instant,
    /// For a command print mode moved at its timeout: what its result keeps of what it printed
    /// until then ([`bash::so_far`]), and that timeout in milliseconds.
    pub moved_at_timeout: Option<(String, u64)>,
    /// Whether a Monitor call started it.
    pub monitor: bool,
}

impl<E: Effects> Actions<E> {
    /// Runs commands with `timeouts`.
    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Actions<E> {
        self.timeouts = timeouts;
        self
    }

    /// Judges calls for a client that declared `capabilities`, in a Session opened by
    /// `entrypoint`.
    pub fn for_client(
        self,
        capabilities: ClientCapabilities,
        entrypoint: Entrypoint,
    ) -> Actions<E> {
        {
            let mut judged = self.judged();
            judged.capabilities = capabilities;
            judged.entrypoint = entrypoint;
        }
        self
    }

    /// Runs calls for Session `id`, saving a command's long output in `results`. A Session that
    /// was not left first ([`Actions::leave_session`]) goes on in this one with what works for it,
    /// as after /clear.
    pub fn set_session(&mut self, id: &str, results: PathBuf) {
        if let Some((before, _)) = self.session.replace((id.to_owned(), results)) {
            let mut emptied = self.emptied.get(&before).cloned().unwrap_or_default();
            emptied.push(before);
            self.emptied.insert(id.to_owned(), emptied);
        }
    }

    /// Ends the Session's part of the Actions. A notification still queued
    /// ([`Actions::take_up_ends`]) belongs to the Session left, whose output files go here: it
    /// is dropped, never delivered into the next one. So are its Cron jobs, but for durable ones.
    pub fn leave_session(&mut self) {
        self.judged().cron.leave_session();
        self.discard_agents();
        self.tap = None;
        if let Some(observing) = &self.agents.observing {
            observing.leave();
        }
        self.agents.forget_agents();
        self.agents.reached.clear();
        self.workflows.stop();
        self.mcp_tasks.stop_all();
        self.taken.clear();
        self.untold.clear();
        if let Some((id, _)) = self.session.take() {
            self.effects.remove_task_output(&id);
        }
    }

    /// Whether a background command the Actions started is still running, or ended with its
    /// notification still to deliver ([`Actions::take_up_ends`]).
    pub fn running(&self) -> bool {
        self.works() || !self.mcp_tasks.is_empty() || self.observing()
    }

    /// As [`Actions::running`], the observers and the moved calls to tool servers aside: what
    /// print mode waits for until it ended or the wait's ceiling stops it.
    pub fn works(&self) -> bool {
        !self.tasks.is_empty()
            || !self.taken.is_empty()
            || !self.agents.active.is_empty()
            || self.workflows.running()
            || self.agents.to_main.waiting() > 0
            || self.agents.has_lent()
    }

    /// Whether a moved call to a tool server still runs, or its end is still to be told.
    pub fn awaits_mcp_task(&self) -> bool {
        !self.mcp_tasks.is_empty()
    }

    /// Whether an observer still has work, or a report of one waits for the main conversation.
    pub fn observing(&self) -> bool {
        (self.agents.observing.as_ref()).is_some_and(|observing| observing.busy())
    }

    /// Whether nothing runs beside the observers, which may themselves have just ended.
    pub fn only_observers(&self) -> bool {
        !self.works() && self.mcp_tasks.is_empty()
    }

    /// Nothing runs beside the observers: what was held for one is sent once another's work has
    /// kept the run going long enough.
    pub fn recheck_observers(&self) {
        if let Some(observing) = &self.agents.observing {
            observing.start_waiting();
        }
    }

    /// The run goes on after the Turn that ended: its observers are sent what was held then.
    pub fn resume_observers(&self) {
        if let Some(observing) = &self.agents.observing {
            observing.resume();
        }
    }

    /// Stops the observers, which have no task records of their own: those that were at work,
    /// each with when it was set up and its description.
    pub fn stop_observers(&self) -> Vec<(Instant, String)> {
        (self.agents.observing.as_ref()).map_or_else(Vec::new, |observing| observing.stop())
    }

    /// Ends what the observers at work do now, the reports they would still make with it. They go
    /// on with the next digest.
    pub fn interrupt_observers(&self) {
        if let Some(observing) = &self.agents.observing {
            observing.interrupt();
        }
    }

    /// Lists the background commands and the moved calls to tool servers that run, the
    /// sub-agents' too, also while a Turn holds these Actions.
    pub fn board(&self) -> board::Board {
        self.board.clone()
    }

    /// Where the watch of each workflow run goes as it launches, for a Client that shows it.
    pub fn launched_workflows(&self) -> workflow::Launched {
        self.workflows.launched.clone()
    }

    /// The Session's workflow runs: each one's ID, title and state.
    pub fn workflow_runs(&self) -> &[workflow::Run] {
        self.workflows.list()
    }

    /// The workflow run of the Task `task`, also one a resumed run replaced in the run list.
    pub fn workflow_run(&self, task: &str) -> Option<&workflow::Run> {
        self.workflows.by_task(task)
    }

    /// Notify the client's debug log once a workflow thread has sent its end.
    pub fn on_workflow_end(&mut self, log: fn()) {
        self.workflows.on_end = log;
    }

    /// Notify the client's debug log of a workflow agent's `model` option that was ignored.
    pub fn on_ignored_workflow_model(&mut self, log: fn(&str)) {
        self.workflows.on_ignored_model = log;
    }

    /// Starts the agents of each workflow run on the Session's shared child runner with
    /// `spawner`, at most `limit` of a run's agents at once (F12 R66, tickets 44 and 53;
    /// [`workflow::agents::limit`]). Without one, a script's agent() calls fail with an error
    /// the script can catch.
    pub fn start_workflow_agents_with(&mut self, spawner: workflow::agents::Spawner, limit: usize) {
        self.workflow_agents = Some((spawner, limit));
    }

    /// Whether a client set what starts the agents of workflow runs.
    pub(in crate::application) fn starts_workflow_agents(&self) -> bool {
        self.workflow_agents.is_some()
    }

    /// How long a workflow's agent waits at most for the first reply to a sibling of the same
    /// prompt prefix, in place of 5000 ms ([`workflow::stagger::hold`]). Set before the first
    /// run.
    pub fn hold_workflow_agents_for(&mut self, hold: std::time::Duration) {
        self.workflows.warmth = std::sync::Arc::new(workflow::stagger::Warmth::new(hold));
    }

    /// Keeps the records of each workflow run that has agents with `keeping`, in the Session's
    /// folder ([`workflow::records`]).
    pub fn keep_workflow_records(&mut self, keeping: workflow::records::Keeping) {
        self.workflow_records = Some(keeping);
    }

    pub fn shell_count(&self) -> usize {
        self.tasks.len()
    }

    pub fn shells(&self) -> impl DoubleEndedIterator<Item = &RunningShell> {
        self.tasks.iter().map(|task| &task.shell)
    }

    /// The background tasks that run, in the order they started: the commands, and the
    /// sub-agents launched in the background that have not run yet.
    pub(super) fn running_tasks(&self) -> Vec<RunningShell> {
        let queued = self.agents.queued.iter().chain(&self.agents.resumed);
        let agents = queued.map(agent::Queued::shell);
        // Print mode's sub-agents run from their calls on ([`Actions::start_agents`]); the
        // shell lists its running ones itself.
        let print = self.judged().entrypoint == Entrypoint::Print;
        let started = (self.agents.active())
            .filter(|_| print)
            .map(|task| task.shell.clone());
        let mut running: Vec<RunningShell> = self
            .shells()
            .cloned()
            .chain(agents)
            .chain(started)
            .chain(self.mcp_running())
            .collect();
        running.sort_by_key(|task| task.started);
        running
    }

    /// Whether a sub-agent launched in the background or a workflow ended, or a sub-agent sent a
    /// message, and the Turn that starts is still to run.
    pub fn awaits_agent_turn(&self) -> bool {
        (self.taken.iter())
            .any(|notification| notification.ended.launched.is_some() || notification.workflow)
            || self.agents.to_main.waiting() > 0
            || self.agents.left_an_end()
            || (self.agents.observing.as_ref()).is_some_and(|observing| observing.has_main_report())
    }

    /// Whether what works for the conversation is still at work, or left something the conversation
    /// is still to be told: an agent, a workflow, a background command, a monitor, a call of a tool
    /// server, or a job it made that is still to run. What each of them tells holds words or
    /// output of the conversation it began in, and goes where the conversation goes (ADR 0100).
    pub fn awaits_reports(&mut self) -> bool {
        self.take_arrivals();
        let agents = &self.agents;
        let runs = |agent: &messaging::Listed| agent.status == messaging::Status::Running;
        self.works()
            || !self.mcp_tasks.is_empty()
            || self.awaits_agent_turn()
            || self.holds_own_job()
            || !(agents.queued.is_empty() && agents.resumed.is_empty())
            || agents.known.sub_agents().iter().any(runs)
            || agents.team.reports()
            || (agents.observing.as_ref()).is_some_and(|observing| observing.watches_main())
    }

    /// Whether a workflow runs, or ended with the Turn its notification starts still to run: a
    /// Turn that ends meanwhile holds its result until that Turn's, as a sub-agent still running
    /// does (workflow-inline-print.json, wf-quick and wf-args: the first result comes after the
    /// notification's Turn, even for a script that returns at once).
    pub fn awaits_workflow(&self) -> bool {
        self.workflows.running() || self.taken.iter().any(|notification| notification.workflow)
    }

    /// Whether the end of the task `task` was taken up and waits for a Turn of its own: no
    /// request of a Turn carried it yet ([`Actions::ended_within_turn`]).
    pub fn holds_end(&self, task: &str) -> bool {
        self.taken.iter().any(|n| n.ended.task.id == task)
    }

    /// The result of a background agent waiting for its notification Turn.
    pub fn pending_agent(&self, id: &str) -> Option<&agent::Launched> {
        self.taken
            .iter()
            .find(|n| n.ended.task.id == id)?
            .ended
            .launched
            .as_ref()
    }

    /// Read the same file supplied in the Bash result. Bound the preview even
    /// when a command produces one very long line or keeps writing during a read.
    pub fn shell_output(&mut self, id: &str, lines: usize) -> Option<Vec<String>> {
        use std::io::Read;
        const PREVIEW: u64 = 64 * 1024;
        let task = self.tasks.iter().find(|task| task.task.id == id)?;
        let (size, mut file) = self.effects.open_read(&task.task.file).ok()?;
        let skip = size.saturating_sub(PREVIEW);
        if skip > 0 {
            io::copy(&mut file.by_ref().take(skip), &mut io::sink()).ok()?;
        }
        let bytes = read::load(file.take(size - skip), size - skip, PREVIEW).ok()?;
        let mut tail: Vec<_> = String::from_utf8_lossy(&bytes)
            .lines()
            .rev()
            .take(lines)
            .map(str::to_owned)
            .collect();
        tail.reverse();
        Some(tail)
    }

    pub fn stop_shell(&mut self, id: &str) -> bool {
        let Some(at) = self.tasks.iter().position(|task| task.task.id == id) else {
            return false;
        };
        if !self.effects.stop_task(id) {
            return false;
        }
        // The writer's eventual exit event no longer starts a notification Turn.
        self.tasks.remove(at);
        true
    }

    /// A Bash Task has its own deadline. Print mode's wait ceiling applies
    /// when the remaining work consists of monitors, background sub-agents, workflows and moved
    /// calls to tool servers (chunk-jweyq8hm.js, `Hv.park`: every running task but a script's).
    pub fn wait_ceiling_applies(&self) -> bool {
        (!self.tasks.is_empty()
            || !self.agents.active.is_empty()
            || self.workflows.running()
            || !self.mcp_tasks.is_empty()
            || self.observing())
            && self.tasks.iter().all(|task| task.watch.is_some())
    }

    /// Stops every background sub-agent still running, as print mode does once a Turn reached
    /// its budget (fixtures/background/print-concurrency-print.json, budget-within): their tasks,
    /// each with the tasks still running after it. Their ends tell nothing more.
    pub fn stop_agents(&mut self) -> Vec<Background> {
        let ids: Vec<String> = (self.agents.active())
            .map(|task| task.task.id.clone())
            .collect();
        ids.iter()
            .filter_map(|id| {
                let mut task = self.agents.stop(id)?;
                self.agents.stats.stopped_by_system += 1;
                task.running = self.running_tasks();
                Some(task)
            })
            .collect()
    }

    /// Stops every workflow still running, as print mode's wait ceiling does: their tasks, in the
    /// order they started, each with the tasks still running after it. Their ends are never told.
    pub fn stop_workflows(&mut self) -> Vec<Background> {
        let stopped = self.workflows.stop_running();
        let running = self.running_tasks();
        stopped
            .into_iter()
            .map(|run| {
                let mut task = workflow_task(run.task, run.file, run.call, run.description);
                task.shell.started = run.started;
                task.running.clone_from(&running);
                task
            })
            .collect()
    }

    pub(in crate::application) fn monitor_ids(&self) -> Vec<String> {
        self.tasks
            .iter()
            .filter(|t| t.watch.is_some())
            .map(|t| t.task.id.clone())
            .collect()
    }

    /// Stop without scheduling another Turn, as for an explicit TaskStop.
    pub fn stop_monitors(&mut self) -> Vec<Background> {
        self.monitor_ids()
            .iter()
            .filter_map(|id| self.stop_background(id))
            .collect()
    }

    fn stop_background(&mut self, id: &str) -> Option<Background> {
        let started = self.tasks.iter().find(|task| task.task.id == id)?.clone();
        self.stop_shell(id).then(|| Background {
            task: started.task,
            call: started.call,
            shell: started.shell,
            running: self.running_tasks(),
            launched: None,
            owner: started.owner.map(|owner| owner.id),
            mcp: None,
        })
    }

    /// Stops the running commands owned by this Agent, independently of TaskStop's
    /// permission checks. Their eventual process exits cannot start another Turn.
    pub(super) fn stop_owned_commands(&mut self, owner: &str) -> Vec<Background> {
        let ids: Vec<_> = self
            .tasks
            .iter()
            .filter(|task| task.owner.as_ref().is_some_and(|agent| agent.id == owner))
            .map(|task| task.task.id.clone())
            .collect();
        ids.iter()
            .filter_map(|id| self.stop_background(id))
            .collect()
    }

    /// The background command `id` names that a TaskStop call may reach: one the main
    /// conversation of this Session started and still holds, looked up by the ID its Bash result
    /// gave. A sub-agent's command is not reached, and a sub-agent's call reaches none.
    pub(super) fn stoppable(&self, id: &str) -> Option<&Started> {
        if matches!(self.judged().agents, agent::Scope::Child(_)) {
            return None;
        }
        self.tasks
            .iter()
            .find(|started| started.task.id == id && started.owner.is_none())
    }

    /// Whether the Task `id` names a workflow run a TaskStop call may stop
    /// ([`workflow::Runs::stoppable`]). Every run is the main conversation's, so a sub-agent's
    /// call reaches none, also where the sub-agent runs on these Actions.
    pub(super) fn stoppable_run(&self, id: &str) -> bool {
        !matches!(self.judged().agents, agent::Scope::Child(_)) && self.workflows.stoppable(id)
    }

    /// Runs the TaskStop `call`, allowed under `grant`: ends the command it names through the
    /// shell's own stop ([`Actions::stop_shell`]), so that its end sends no notification. A
    /// command that is not [`Actions::stoppable`], or that ended before the stop reached it, is
    /// left as it is and the call gets the error that no task has its ID. A sub-agent or a
    /// workflow run it names is stopped in its place.
    pub(super) fn run_stop(
        &mut self,
        call: &ToolUse,
        grant: Grant,
    ) -> (ToolResult, Report, Option<Background>) {
        let id = bash::stop_target(&call.input).unwrap_or_default();
        let not_found = || {
            let text = format!("<tool_use_error>{}</tool_use_error>", bash::no_task(id));
            (ToolResult::not_run(&call.id, text), Report::Refused, None)
        };
        // A teammate, by its name or its Task ID (team-in-process-120x40.json, t-stop). Only the
        // main conversation reaches one.
        let main = !matches!(self.judged().agents, agent::Scope::Child(_));
        if let Some(member) = main.then(|| self.agents.team.stop(id)).flatten() {
            let report = Report::Ran {
                grant,
                shell: None,
                change: None,
            };
            let text = serde_json::json!({
                "message": format!(
                    "Successfully stopped task: {} ({})",
                    member.task, member.description
                ),
                "task_id": member.task,
                "task_type": team::TASK_TYPE,
                "command": member.description,
            })
            .to_string();
            return (ToolResult::ran(&call.id, text, None), report, None);
        }
        if let Some(mut task) = self.agents.stop(id) {
            task.running = self.running_tasks();
            let report = Report::Ran {
                grant,
                shell: None,
                change: None,
            };
            // Its files are there still, which nothing else tells the Model.
            let own = task.launched.as_ref().map(|agent| &agent.choices.worktree);
            let left = own.and_then(|own| own.left(agent::WINDING_DOWN));
            let text = stopped_agent(id, &task.shell.description, left);
            return (ToolResult::ran(&call.id, text, None), report, Some(task));
        }
        // A call print mode moved to the background (chunk-g4xd0wj3.js `Z$o`; read from the
        // source, not recorded): only the main conversation reaches it.
        let stopped = self.mcp_stoppable(id).then(|| self.stop_mcp(id)).flatten();
        if let Some(stopped) = stopped {
            let text = super::mcp_task::stopped(id, &stopped.shell.description);
            let report = Report::Ran {
                grant,
                shell: None,
                change: None,
            };
            return (ToolResult::ran(&call.id, text, None), report, Some(stopped));
        }
        let killed = match self.stoppable_run(id) {
            true => self.workflows.kill(id),
            false => None,
        };
        if let Some(description) = killed {
            let report = Report::Ran {
                grant,
                shell: None,
                change: None,
            };
            // A workflow's task has its description where a command's has its command
            // (chunk-g4xd0wj3.js, `Z$o`). Its task records are F01's shapes, not written yet, so
            // the clients are told of no stopped task.
            let text = serde_json::json!({
                "message": format!("Successfully stopped task: {id} ({description})"),
                "task_id": id,
                "task_type": "local_workflow",
                "command": description,
            })
            .to_string();
            return (ToolResult::ran(&call.id, text, None), report, None);
        }
        if self.stoppable(id).is_none() {
            return not_found();
        }
        let Some(stopped) = self.stop_background(id) else {
            return not_found();
        };
        let text = bash::stopped(id, &stopped.shell.command);
        let report = Report::Ran {
            grant,
            shell: None,
            change: None,
        };
        (ToolResult::ran(&call.id, text, None), report, Some(stopped))
    }

    /// Adjacent sub-agent and workflow completions can share a Turn (chunk-7pst6nva.js,
    /// p1l and Yp). Do not cross a command notification or wait for unfinished work. In the
    /// interactive shell, so do the events of monitors that wait together, with the end of a
    /// monitor whose event is among them (fixtures/background/bg-monitor-tty-120x40.json,
    /// request 4: three events and the end); print mode gives each its own Turn
    /// (fixtures/background/bg-monitor-print.json).
    pub fn notification_batch(&mut self) -> Vec<Notification> {
        // Before the end of the sub-agent that sent it (sub-agent-messages-print.json,
        // p-main-idle).
        if let Some(message) = self.message_notification() {
            return vec![message];
        }
        let Some(first) = self.notification().or_else(|| self.report_notification()) else {
            return Vec::new();
        };
        let mut batch = vec![first];
        let completion = |n: &Notification| n.workflow || n.ended.launched.is_some();
        if completion(&batch[0]) {
            while let Some(end) = self.workflows.next_end() {
                let told = self.workflow_notification(end);
                self.taken.push_back(told);
            }
            // The reference limits the notices held for a following request to f1l UTF-16
            // units. Only the task markup counts, before adding the Model's reminder.
            let mut held = 0;
            while self.taken.front().is_some_and(completion) {
                let notice = &batch.last().unwrap().notice;
                let start = notice.find("<task-notification>").unwrap_or(0);
                held += bash::utf16_len(&notice[start..]);
                if held > 100_000 {
                    break;
                }
                batch.push(self.taken.pop_front().unwrap());
            }
        } else if batch[0].event.is_some() && self.judged().entrypoint == Entrypoint::Shell {
            while let Some(next) = self.notification() {
                let watched = |told: &Notification| told.ended.task.id == next.ended.task.id;
                let ends = next.told == Told::Ended && batch.iter().any(watched);
                if next.event.is_none() && !ends {
                    self.taken.push_front(next);
                    break;
                }
                batch.push(next);
            }
        } else if batch[0].told == Told::Report {
            // Reports that wait together are told together (observer-review-120x40.json, two).
            batch.extend(std::iter::from_fn(|| self.report_notification()));
        }
        batch
    }

    /// How many notifications wait to be taken, those of the tasks that ended by now included.
    pub fn waiting_notifications(&mut self) -> usize {
        self.taken = std::iter::from_fn(|| self.notification()).collect();
        self.taken.len() + self.agents.to_main.waiting()
    }

    /// Takes the next notification without blocking. Clients wait between
    /// polls after releasing the Session's Actions.
    pub fn notification(&mut self) -> Option<Notification> {
        loop {
            self.take_arrivals();
            if let Some(taken) = self.taken.pop_front() {
                return Some(taken);
            }
            if self.watch(Instant::now()) {
                continue;
            }
            if let Some(ended) = self.workflows.next_end() {
                return Some(self.workflow_notification(ended));
            }
            if let Some(ended) = self.mcp_ended() {
                return Some(ended);
            }
            let (id, code) = self.effects.ended_task(None)?;
            let Some(at) = self.tasks.iter().position(|started| started.task.id == id) else {
                continue;
            };
            // A monitor's end comes after the events that were still due, and carries the lines
            // that waited when its command ended; its notice holds its summary as an event's
            // holds its description (fixtures/background/bg-monitor-print.json).
            let (summary, shown, event) = match self.tasks[at].watch.take() {
                Some(watch) => {
                    let end = monitor::locked(&watch).end(Instant::now());
                    for event in &end.events {
                        let event = self.event(at, event, Told::Event, None);
                        self.taken.push_back(event);
                    }
                    let description = &self.tasks[at].shell.description;
                    let summary = monitor::end_summary(description, code, end.wrote);
                    let body = end.body.map(|body| monitor::escape(&body));
                    let shown = monitor::escape(&summary);
                    (summary, shown, body)
                }
                None => {
                    // Written with entities too (fixtures/terminal/
                    // reopened-call-kinds-120x100.json, told).
                    let summary = bash::summary(&self.tasks[at].shell.description, code);
                    let shown = monitor::escape(&summary);
                    (summary, shown, None)
                }
            };
            let started = self.tasks.remove(at);
            let mut event: Vec<String> = (event.iter())
                .map(|event| format!("<event>{event}</event>"))
                .collect();
            if code == bash::BACKGROUND_TIMEOUT {
                event.push(format!("<note>{}</note>", bash::DEADLINE_NOTE));
            }
            let notice = bash::notice(
                bash::NOTICE,
                &started.task.id,
                &started.call,
                &started.task.file,
                bash::status(code),
                &shown,
                &event,
            );
            let prompt = bash::notification(&notice);
            let ended = Background {
                task: started.task,
                call: started.call,
                shell: started.shell,
                running: self.running_tasks(),
                launched: None,
                owner: started.owner.as_ref().map(|owner| owner.id.clone()),
                mcp: None,
            };
            let notification = Notification {
                told: Told::Ended,
                notice,
                prompt,
                summary,
                code,
                ended,
                agent: started.owner.is_some(),
                workflow: false,
                event: None,
            };
            // If the process finished before the foreground owner's cleanup reached
            // it, report the natural end without delivering it to the parent Model.
            if started.owner.as_ref().is_some_and(|owner| owner.foreground) {
                if self.judged().entrypoint == Entrypoint::Print {
                    self.untold.push(notification);
                }
                continue;
            }
            self.taken.push_back(notification);
            return self.taken.pop_front();
        }
    }

    /// Looks at the monitors at `now`: queues the events due by then for
    /// [`Actions::notification`] to give, and stops a monitor whose timeout is reached, or that
    /// left events out for too long, through the shell's own stop, as a TaskStop call does: the
    /// lines that wait and the notice of the stop are its last events, and its end sends nothing
    /// more. The shell that keeps a monitor's command stops it at that moment by itself, also
    /// while a request is out or a call runs; the stop here then only takes that up. A monitor
    /// whose command ended before the stop reached it is left to that end. Whether anything was
    /// queued.
    fn watch(&mut self, now: Instant) -> bool {
        let queued = self.taken.len();
        let mut at = 0;
        while at < self.tasks.len() {
            let Some(watch) = self.tasks[at].watch.clone() else {
                at += 1;
                continue;
            };
            let id = self.tasks[at].task.id.clone();
            let file = self.tasks[at].task.file.clone();
            // The watch is not held while the shell stops the command: the threads that copy
            // what the command wrote tell the watch, and the stop waits for them.
            let stop = monitor::locked(&watch).look(now);
            if stop && self.effects.stop_task(&id) {
                monitor::locked(&watch).stopped(&file);
            }
            let (events, last) = monitor::locked(&watch).told();
            for event in &events {
                let event = self.event(at, event, Told::Event, None);
                self.taken.push_back(event);
            }
            match last {
                Some(text) => {
                    let guidance = (self.judged().entrypoint == Entrypoint::Shell)
                        .then(|| monitor::locked(&watch).shell_stop(&file));
                    let mut stopped = self.event(
                        at,
                        guidance.as_deref().unwrap_or(&text),
                        Told::Expired,
                        Some(&file),
                    );
                    stopped.event = Some(text);
                    self.tasks.remove(at);
                    stopped.ended.running = self.running_tasks();
                    self.taken.push_back(stopped);
                }
                None => at += 1,
            }
        }
        self.taken.len() > queued
    }

    /// The notification of the event `text` of the monitor at `at` among the background
    /// commands, which is held as running: the event's notice, with the path `exact` as it is
    /// written, and the description as the summary a stop's records give.
    fn event(&self, at: usize, text: &str, told: Told, exact: Option<&Path>) -> Notification {
        let started = &self.tasks[at];
        let summary = monitor::event_summary(&started.shell.description);
        let event = monitor::body(text, exact);
        let notice = bash::event_notice(&started.task.id, &summary, &event);
        Notification {
            told,
            prompt: bash::notification(&notice),
            notice,
            summary: started.shell.description.clone(),
            code: 0,
            ended: Background {
                task: started.task.clone(),
                call: started.call.clone(),
                shell: started.shell.clone(),
                running: self.running_tasks(),
                launched: None,
                owner: started.owner.as_ref().map(|owner| owner.id.clone()),
                mcp: None,
            },
            agent: started.owner.is_some(),
            workflow: false,
            event: Some(text.to_owned()),
        }
    }

    /// The answer to the question about `call`: a script the user edited in the review of a
    /// Workflow call takes the place of the one reviewed, since it is what was allowed.
    pub(super) fn reviewed_answer(&mut self, call: &str, answer: Answer) -> Answer {
        let Answer::Edited(answer, script) = answer else {
            return answer;
        };
        if let Some((_, reviewed)) = self.reviewed.as_mut().filter(|(id, _)| id == call) {
            reviewed.edited = Some(script);
        }
        *answer
    }

    /// Runs the Workflow `call`, allowed under `grant`: launches its inline script, or the script
    /// its name or its path found when it was checked, as a background Task, or gives the result
    /// of a script that did not compile, which starts nothing ([`workflow::launch`]). Its agent()
    /// calls start agents on the shared child runner the client set, at most the client's limit
    /// of them at once ([`workflow::agents`]).
    pub(super) fn run_workflow(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let refused = |text: String| {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
            (ToolResult::not_run(&call.id, text), Report::Refused)
        };
        let Some(runner) = self.effects.workflow_runner() else {
            return refused(format!("No such tool available: {}", workflow::SPEC.name));
        };
        let reviewed = self.reviewed.take().filter(|(id, _)| *id == call.id);
        let Some((_, mut reviewed)) = reviewed else {
            return refused("The workflow was not checked before its launch".to_owned());
        };
        reviewed.mask = self
            .workflow_records
            .as_ref()
            .map(|keeping| keeping.mask.clone());
        let resumes = workflow::input(call).ok().and_then(|input| input.resume);
        if let Some(run) = resumes {
            // An end that waits is told as the earlier run's before this one takes its place,
            // and the run is checked again as it is now (chunk-8d7sd4x9.js, `call`).
            self.take_up_ends();
            match self.resumable(&run) {
                Ok(journal) => reviewed.resume = Some(workflow::resume::Resumed::new(&journal)),
                Err(text) => return refused(text),
            }
        }
        let session = self.session.as_ref().map(|(id, _)| id.clone());
        let folder = self.session_folder();
        let cwd = self.cwd();
        let agents = self.workflow_agents.clone().map(|(spawner, limit)| {
            let (start, isolate) = spawner(self.workflow_template(&call.id));
            let agents = workflow::agents::Agents::new(start, limit, None, self.agents.stall())
                .choosing(self.workflow_choice(self.workflows.on_ignored_model))
                .reading(self.effects.patterns());
            agents.warm_with(self.workflows.warmth.clone());
            agents.isolate_with(isolate);
            let template = std::sync::Mutex::new(self.workflow_template(&call.id));
            agents.refuse_with(Box::new(move |asked| {
                let template = template.lock();
                template
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .refusal(asked)
            }));
            agents
        });
        if let (Some(agents), Some(keeping), Some(folder), Some(session)) =
            (&agents, &self.workflow_records, &folder, &session)
        {
            let place = workflow::records::Place {
                folder: folder.clone(),
                session: session.clone(),
                cwd: cwd.clone(),
                persisted: self.tool_results.is_some(),
            };
            agents.keep_records(keeping.clone(), place);
        }
        let shell = self.judged().entrypoint == Entrypoint::Shell;
        let effects = &mut self.effects;
        let output = |task: &str| {
            effects
                .agent_output(task, &cwd, session.as_deref().unwrap_or_default())
                .map_err(|error| format!("The workflow could not be launched: {error}"))
        };
        let runs = &mut self.workflows;
        match workflow::launch(
            call,
            runner,
            runs,
            folder.as_deref(),
            agents,
            output,
            reviewed,
        ) {
            Ok(mut launch) => {
                if shell && !launch.error {
                    launch.text.push_str(workflow::PANEL);
                }
                (
                    ToolResult::ran(&call.id, launch.text, Some(launch.error)),
                    Report::Workflow {
                        grant,
                        record: launch.record,
                    },
                )
            }
            Err(text) => refused(text),
        }
    }

    /// The Session's folder, named by its ID, among its project's: it holds what a workflow run
    /// records and the scripts the Session's launches save. A Session that is not saved has one
    /// all the same (workflow-journal-print.json, no-persist; workflow-paths-print.json,
    /// nopersist).
    pub(super) fn session_folder(&self) -> Option<PathBuf> {
        let results = self.tool_results.as_deref();
        let results = results.or(self.session.as_ref().map(|(_, results)| results.as_path()));
        results.and_then(Path::parent).map(Path::to_path_buf)
    }

    /// What this Session reads script files with, under the rules and folders of `judged`, or
    /// none without a file system.
    pub(super) fn script_reader(&self, judged: &Judgement) -> Option<workflow::paths::Reader> {
        let files = self.effects.script_files()?;
        let resolved = |dir: &PathBuf| self.effects.resolved(dir).unwrap_or_else(|| dir.clone());
        let project = self
            .session_folder()
            .and_then(|folder| folder.parent().map(Path::to_path_buf))
            .map(|project| {
                let there = resolved(&project);
                (project, there)
            });
        Some(workflow::paths::Reader {
            files,
            policy: judged.policy.clone(),
            places: judged.places.clone(),
            resolved: Places {
                working: judged.places.working.iter().map(resolved).collect(),
                home: judged.places.home.clone(),
            },
            project,
            read_offered: !judged.disabled("Read"),
            live: (self.agents.live.clone()).unwrap_or_else(|| self.judgement()),
        })
    }

    /// The notification of a workflow run's end: its notice as a system reminder, its summary,
    /// and the run as a task that runs no command. The Session counts the usage of the run's
    /// agents once its end is taken up, as a background sub-agent's
    /// (fixtures/background/workflow-agents-print.json, one: modelUsage), each under the Model it
    /// ran on (workflow-model-print.json).
    fn workflow_notification(&mut self, ended: workflow::End) -> Notification {
        for (model, usage) in &ended.usage {
            self.agents.stats.spent(model.as_deref(), usage);
        }
        let mut task = workflow_task(ended.task, ended.file, ended.call, ended.description);
        task.shell.started = ended.started;
        task.running = self.running_tasks();
        Notification {
            told: Told::Ended,
            prompt: bash::notification(&ended.notice),
            notice: ended.notice,
            summary: ended.summary,
            code: i32::from(!ended.completed),
            ended: task,
            agent: false,
            workflow: true,
            event: None,
        }
    }

    /// Whether the Turn that runs on these Actions is the main conversation's outside the
    /// interactive shell: the one that takes up background commands' ends as they come.
    fn takes_up_ends(&self) -> bool {
        let judged = self.judged();
        judged.entrypoint == Entrypoint::Print && !matches!(judged.agents, agent::Scope::Child(_))
    }

    /// The notifications of the background commands, sub-agents and workflows whose ends were
    /// taken up while a Turn runs ([`Actions::ended_now`] just before), in the order they ended,
    /// whose notices the Turn's next request carries with the results of `calls` (evidence
    /// 59e84004-62b1-43e6-8509-a3f22015d2aa, o19; a sub-agent's:
    /// fixtures/background/print-concurrency-print.json, in-turn-tool; a workflow's:
    /// workflow-names-print.json, n-repo-trusted). A workflow that one of `calls` launched is
    /// told later, however soon it ended: no recorded request carries both a launch's result and
    /// its run's end. The interactive shell gets none: it notifies once the Turn has ended
    /// (interactive.json, narrowed.interactiveNotificationTurn). A teammate gets those of its own
    /// background commands. A sub-agent gets the ends of the
    /// runs its messages started (sub-agent-messages-print.json, p-ended-round), a foreground one
    /// those that arrived on these Actions since (sub-agent-senders-print.json, p-sender-fg).
    pub(super) fn ended_within_turn(&mut self, calls: &[ToolUse]) -> Vec<Notification> {
        if !self.takes_up_ends() {
            if self.inbox().is_none() {
                return Vec::new();
            }
            self.take_up_agents();
            let mut ends = self.own_ends();
            ends.extend(self.ends_of_a_teammate());
            return ends;
        }
        let (kept, within): (Vec<_>, Vec<_>) = (self.taken.drain(..))
            .partition(|told| told.workflow && calls.iter().any(|call| call.id == told.ended.call));
        self.taken.extend(kept);
        within
    }

    /// The ends of the background commands the teammate whose own Turn runs here started, each once:
    /// nobody else is told of them. One that ended while the teammate waited wakes nobody, and
    /// comes with the results of the next Turn's first tool round
    /// (fixtures/background/team-lifecycle-120x40.json, t-command-idle, t-command-next and
    /// t-command-busy).
    fn ends_of_a_teammate(&mut self) -> Vec<Notification> {
        let teammate = self.judged().teammate.clone();
        let Some((name, own)) = teammate.zip(self.agent_owner.clone()) else {
            return Vec::new();
        };
        if !self.agents.team.is(&own.id, &name) {
            return Vec::new();
        }
        self.take_up_ends();
        let its = |told: &Notification| {
            told.ended.launched.is_none() && told.ended.owner.as_ref() == Some(&own.id)
        };
        let (its, others) = self.taken.drain(..).partition(its);
        self.taken = others;
        Vec::from(its)
    }

    /// Takes up the ends of the background commands that ended by now, as the Turn does between
    /// its steps ([`Actions::take_up_ends`]), and gives the notifications of every end taken up
    /// since the last call, wherever it was taken up (TaskStop's lookup takes some up too), each
    /// once; they are still delivered where any is. The interactive shell and a sub-agent's Turn
    /// take up none here, and a sub-agent's Turn leaves what was taken up to the main one.
    pub fn ended_now(&mut self) -> Vec<Notification> {
        if !self.takes_up_ends() {
            return Vec::new();
        }
        self.take_up_ends();
        std::mem::take(&mut self.untold)
    }

    /// Between print mode's Turns, or while no Turn of the shell holds the Actions, the starts and
    /// ends that no Turn of the main conversation is to tell: those of the runs a sub-agent's
    /// messages started, which that sub-agent hears of (sub-agent-messages-print.json, p-ended,
    /// taskRecords).
    pub fn noted(&mut self) -> Vec<Notification> {
        self.take_arrivals();
        std::mem::take(&mut self.untold)
    }

    /// A start reported in print mode: the main conversation's command or launched
    /// Agent, or a foreground Agent's own command or send. In the interactive shell, the main
    /// conversation's monitor, whose start the journal keeps
    /// (fixtures/background/bg-monitor-tty-120x40.json, expected.journal.toolUseResults[1]).
    pub(super) fn began(&self, call: &str) -> Option<Background> {
        let foreground = self
            .agent_owner
            .as_ref()
            .is_some_and(|owner| owner.foreground);
        let shell_monitor = self.judged().entrypoint == Entrypoint::Shell
            && self.agent_owner.is_none()
            && (self.tasks.iter()).any(|started| started.call == call && started.watch.is_some());
        if !(self.takes_up_ends()
            || foreground && self.judged().entrypoint == Entrypoint::Print
            || shell_monitor)
        {
            return None;
        }
        // Of a sub-agent's own calls, a send that resumed another (sub-agent-senders-print.json,
        // p-sender-fg): the start of one it launched is not told yet (R6).
        let main = self.agent_owner.is_none();
        let resumed = |task: &Background| {
            let launched = task.launched.as_ref();
            launched.is_some_and(|launched| launched.resumed.is_some())
        };
        let launched = self.agents.began(call, self.running_tasks());
        if let Some(launched) = launched.filter(|task| main || resumed(task)) {
            return Some(launched);
        }
        if main {
            if let Some(moved) = self.mcp_began(call) {
                return Some(moved);
            }
        }
        let started = self
            .tasks
            .iter()
            .find(|started| started.call == call && started.owner == self.agent_owner)?;
        Some(Background {
            task: started.task.clone(),
            call: started.call.clone(),
            shell: started.shell.clone(),
            running: self.running_tasks(),
            launched: None,
            owner: started.owner.as_ref().map(|owner| owner.id.clone()),
            mcp: None,
        })
    }

    /// Takes up the ends of the background commands that already ended, as the Turn does between
    /// its steps ([`Actions::ended_now`]), so that none is held as running any more. Their
    /// notifications are kept, in order, for [`Actions::notification`] to deliver where it
    /// delivers any: the Turn's next request, or the notification Turn once the Turn has ended;
    /// outside the interactive shell they are also kept for [`Actions::ended_now`] to give.
    pub fn take_up_ends(&mut self) {
        // The ends of sub-agents that arrived since are new ends here too
        // ([`Actions::notification`] takes them up).
        let mut taken = std::mem::take(&mut self.taken);
        let ended: Vec<Notification> = std::iter::from_fn(|| self.notification()).collect();
        if self.judged().entrypoint == Entrypoint::Print {
            // A monitor's event ends nothing: it is delivered, and no end is told for it.
            let ends = ended.iter().filter(|ended| ended.told != Told::Event);
            self.untold.extend(ends.cloned());
        }
        taken.extend(ended);
        self.taken = taken;
    }
}

/// A workflow run's task `task`, with its output file `file`, started by the call `call` and
/// summarized by `description`: a task that runs no command, started now.
fn workflow_task(task: String, file: PathBuf, call: String, description: String) -> Background {
    Background {
        shell: RunningShell {
            id: task.clone(),
            description,
            command: String::new(),
            started: Instant::now(),
            moved_at_timeout: None,
            monitor: false,
        },
        task: Task { id: task, file },
        call,
        running: Vec::new(),
        launched: None,
        owner: None,
        mcp: None,
    }
}

/// What answers the TaskStop call that stopped the sub-agent `id`, whose task `about` describes and
/// which `left` this worktree.
fn stopped_agent(id: &str, about: &str, left: Option<agent::LeftWorktree>) -> String {
    let may_go = match &left {
        Some(left) if !left.stays => "; its worktree is kept only if it holds changes",
        _ => "",
    };
    let mut text = serde_json::json!({
        "message": format!("Successfully stopped task: {id} ({about}){may_go}"),
        "task_id": id,
        "task_type": "local_agent",
    });
    if let Some((folder, branch)) = left.map(|left| left.place) {
        text["worktreePath"] = folder.display().to_string().into();
        text["worktreeBranch"] = branch.into();
    }
    text.to_string()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{
        exited, monitor, notifications, places, start_monitor, wrote, Memory,
    };
    use super::*;

    /// The answer to a TaskStop names the worktree the sub-agent left, and says of one whose run goes
    /// on after the wait that it stays only if it holds changes.
    #[test]
    fn the_answer_to_a_stop_says_of_a_worktree_that_may_go_that_it_may() {
        let answer = |stays| {
            let place = (r"D:\w\a1".into(), "worktree-a1".into());
            let left = agent::LeftWorktree { place, stays };
            let answer = stopped_agent("a1", "Say it", Some(left));
            let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
            assert_eq!(answer["worktreePath"], r"D:\w\a1");
            assert_eq!(answer["worktreeBranch"], "worktree-a1");
            answer["message"].as_str().unwrap().to_owned()
        };
        let stopped = "Successfully stopped task: a1 (Say it)";
        assert_eq!(answer(true), stopped);
        let may_go = format!("{stopped}; its worktree is kept only if it holds changes");
        assert_eq!(answer(false), may_go);
    }

    /// A monitor's start registers its command as a background command with the call's
    /// description; each line it wrote is an event, in order, while it is held as running, and
    /// its end comes last (fixtures/background/bg-monitor-print.json, expected.notifications).
    #[test]
    fn a_monitors_lines_are_events_in_order_and_its_end_comes_last() {
        let command = "for i in 1 2 3; do echo MON_$i; sleep 1; done";
        let watch = monitor("m1", command);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &watch, 5_000, 10_000.0);
        assert_eq!(task, "b1");
        let began = actions.began("m1").unwrap();
        assert_eq!(began.shell.description, "m");
        assert_eq!(began.shell.command, command);
        assert_eq!(
            start_record(&watch, &began, "", Entrypoint::Print).to_string(),
            r#"{"taskId":"b1","timeoutMs":10000,"persistent":false}"#
        );
        assert_eq!(notifications(&mut actions), [], "nothing written yet");
        assert!(actions.running());

        let lines = [(0, "MON_1\n"), (1_000, "MON_2\n"), (2_000, "MON_3\n")];
        wrote(&mut actions, "b1", &lines, Some(3_000));
        exited(&mut actions, "b1", 0);
        let told = notifications(&mut actions);
        let [events @ .., last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(events.len(), 3);
        for (event, line) in events.iter().zip(["MON_1", "MON_2", "MON_3"]) {
            let notice = bash::event_notice("b1", "Monitor event: \"m\"", line);
            assert_eq!(event.told, Told::Event);
            assert_eq!(event.notice, notice);
            assert_eq!(event.prompt, bash::notification(&notice));
            assert_eq!(event.ended.running.len(), 1, "still held as running");
        }
        let file = Path::new(r"D:\t\b1.output");
        let summary = "Monitor \"m\" stream ended";
        assert_eq!(last.told, Told::Ended);
        assert_eq!(
            last.notice,
            bash::notice(bash::NOTICE, "b1", "m1", file, "completed", summary, &[])
        );
        assert_eq!((last.summary.as_str(), last.code), (summary, 0));
        assert!(last.ended.running.is_empty());
        assert!(!actions.running());
    }

    /// In the interactive shell, the main conversation's monitor gives the start the journal
    /// keeps, and the events and the end that wait together once the Turn is over are one
    /// notification Turn, in order (fixtures/background/bg-monitor-tty-120x40.json,
    /// expected.journal.toolUseResults[1] and request 4); the row of each event shows it as the
    /// monitor gave it.
    #[test]
    fn a_shells_monitor_is_journaled_and_what_waits_together_is_one_batch() {
        let command = "for i in 1 2 3; do echo MON_$i; sleep 1; done";
        let watch = monitor("m1", command);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let task = start_monitor(&mut actions, &watch, 5_000, 10_000.0);
        let began = actions
            .began("m1")
            .expect("the shell's monitor start is journaled");
        assert_eq!(
            start_record(&watch, &began, "", Entrypoint::Shell).to_string(),
            r#"{"taskId":"b1","timeoutMs":10000,"persistent":false}"#
        );
        let lines = [(0, "MON_1\n"), (1_000, "MON_2\n"), (2_000, "a < b\n")];
        wrote(&mut actions, &task, &lines, Some(3_000));
        exited(&mut actions, &task, 0);
        let batch = actions.notification_batch();
        let told: Vec<(Told, Option<&str>)> = (batch.iter())
            .map(|told| (told.told, told.event.as_deref()))
            .collect();
        assert_eq!(
            told,
            [
                (Told::Event, Some("MON_1")),
                (Told::Event, Some("MON_2")),
                (Told::Event, Some("a < b")),
                (Told::Ended, None)
            ]
        );
        assert_eq!(batch[3].summary, "Monitor \"m\" stream ended");
        assert!(actions.notification_batch().is_empty());
    }

    /// Print mode keeps a Turn for each of its monitor's events and one for the end
    /// (fixtures/background/bg-monitor-print.json): the shell's batching is not print's.
    #[test]
    fn print_modes_monitor_events_are_one_notification_each() {
        let watch = monitor("m1", "for i in 1 2; do echo MON_$i; sleep 1; done");
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::none(), Entrypoint::Print);
        let task = start_monitor(&mut actions, &watch, 5_000, 10_000.0);
        wrote(
            &mut actions,
            &task,
            &[
                (
                    0, "MON_1
",
                ),
                (
                    1_000, "MON_2
",
                ),
            ],
            Some(2_000),
        );
        exited(&mut actions, &task, 0);
        let batches: Vec<Vec<Told>> = std::iter::from_fn(|| {
            let batch = actions.notification_batch();
            (!batch.is_empty()).then(|| batch.iter().map(|told| told.told).collect())
        })
        .collect();
        assert_eq!(
            batches,
            [vec![Told::Event], vec![Told::Event], vec![Told::Ended]]
        );
    }
}
