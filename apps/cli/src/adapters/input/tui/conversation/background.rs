use super::super::background_exit::{self, Choice};
use super::super::glyphs::glyphs;
use super::super::keys::ONE_GO;
use super::super::subagent_line::{self, AgentTask};
use super::super::{background_panel, printable, worktree_exit, Input};
use super::observers::Observers;
use super::subagent_view::{row_count, Said, Viewed, Watched};
use super::teammates::{Mates, Stopped, STOPPED_ROW};
use super::workflows::KEPT;
use super::*;
use crate::adapters::input::agent_records;
use crate::adapters::output::workflow::records;
use crate::application::driver::launcher::{
    Asked, ChildRequest, Handed, Keep, Nesting, Resuming, Transcript,
};
use crate::application::tools::left_behind::{Kind, Work};
use crate::application::tools::mcp_task::{is_moved_call, McpRow, StoppedByPerson};
use std::collections::HashMap;
use std::path::Path;
use std::sync::MutexGuard;
use unicode_segmentation::UnicodeSegmentation;

impl Conversation {
    // A Turn holds the Actions lock across Provider requests. Never wait on it from input.
    /// The background commands and the moved MCP calls that run, each newest first.
    fn work(&self) -> Option<(Vec<tools::RunningShell>, Vec<McpRow>)> {
        let (actions, _) = self.actions.as_ref()?;
        let actions = actions.try_lock().ok()?;
        // bg-mcp-task-tty-120x40.json (two) lists the later call above.
        Some((
            self.commands(),
            actions.mcp_rows().into_iter().rev().collect(),
        ))
    }

    /// The background commands that run, newest first: two-shells-120x40.json opens A from the
    /// second row after starting A then B.
    fn commands(&self) -> Vec<tools::RunningShell> {
        self.board.commands().into_iter().rev().collect()
    }

    /// [`Self::work`], or while a Turn holds the Actions with the moved MCP calls the footer last
    /// saw.
    fn work_or_last(&self) -> (Vec<tools::RunningShell>, Vec<McpRow>) {
        self.work()
            .unwrap_or_else(|| (self.commands(), self.footer_mcp.clone()))
    }

    /// When the command at `row` of the list started, for a test that says how long it has run.
    #[cfg(test)]
    pub(in super::super) fn command_started(&self, row: usize) -> Instant {
        self.commands()[row].started
    }

    pub(super) fn snapshot_shells(&mut self) {
        if let Some((shells, calls)) = self.work() {
            self.footer_shells = shells;
            self.footer_mcp = calls;
        }
    }

    /// What the footer counts changed: its focus goes.
    pub(super) fn shells_changed(&mut self) {
        self.snapshot_shells();
        self.shell_focus = false;
    }

    /// Ends the last completion row with what the footer counts, while nothing follows it, and
    /// every other one without: a later prompt takes the count away
    /// (shell-turn-footer-120x40.json, turn-running), and each task that ends or is stopped
    /// changes it (mcp-move-servers-120x40.json, stdio-stop-one). It counts all that runs, not
    /// only what the row's own Turn started (exit-dialog-kinds-120x40.json, busy-slash-stay).
    pub(in super::super) fn count_running(&self, transcript: &mut Entries) {
        let counted = (!self.turn_running())
            .then(|| self.counting_row(transcript))
            .flatten()
            .zip(self.footer_counts().said());
        let changed = |(at, entry): (usize, &Entry)| {
            let row = completion_row(entry)?;
            let (own, count) = row.split_at(uncounted(row).len());
            let what = counted.as_ref().filter(|(last, _)| *last == at);
            let now = what.map(|(_, what)| format!(" · {what}{STILL_RUNNING}"));
            let now = now.unwrap_or_default();
            (now != count).then(|| (at, format!("{own}{now}")))
        };
        let changed: Vec<_> = transcript.iter().enumerate().filter_map(changed).collect();
        for (at, row) in changed {
            transcript[at] = Entry::Row(row);
        }
    }

    /// The index of the completion row that nothing follows. A notice or a row that tells of no
    /// Turn follows nothing (chunk-95501bc6.js `Dy`), nor does a command of shell mode while it
    /// runs (exit-dialog-kinds-120x40.json, shell-mode), nor the `/exit` that the classic
    /// renderer prints above its open question (classic-idle there).
    fn counting_row(&self, transcript: &[Entry]) -> Option<usize> {
        let asked = self.classic
            && self.exit_dialog_open()
            && matches!(transcript.last(), Some(Entry::Submitted { .. }));
        let shown = &transcript[..transcript.len() - usize::from(asked)];
        let aside = |entry: &Entry| match entry {
            // A job's Turn shows no prompt of its own, only that it was interrupted.
            Entry::Row(row) => !row.ends_with(INTERRUPTION),
            Entry::Notice(_)
            | Entry::Summary(_)
            | Entry::Summarized(_)
            | Entry::ToolError(_)
            | Entry::Folded(_) => true,
            _ => false,
        };
        let is_completion =
            |entry: &Entry| matches!(entry, Entry::Row(row) if row.starts_with(WORKED));
        let typed = self.user_shell_entry();
        let mut entries = shown.iter().enumerate();
        let at =
            entries.rposition(|(at, e)| is_completion(e) || !(aside(e) || typed == Some(at)))?;
        is_completion(&shown[at]).then_some(at)
    }

    /// What the person stopped or paused is told with the next prompt, under its row.
    pub(super) fn stopped(&mut self, stopped: StoppedByPerson) {
        self.chat.note_prompt_context(Message::System(stopped.note));
        self.stop_rows.push(stopped.row);
    }

    /// The rows of the calls the person stopped, once a Turn started that tells the Model of
    /// them: they follow its prompt (bg-mcp-task-tty-120x40.json, stop).
    pub(super) fn show_stop_rows(&mut self, transcript: &mut Entries) {
        if self.running.is_some() {
            let rows = self.stop_rows.drain(..);
            transcript.extend(rows.map(|row| stop_row(&row)));
        }
    }

    /// The work that ends with the shell, as the question at exit lists it
    /// (exit-dialog-kinds-120x40.json): what runs in the background, not what a call of the
    /// running Turn waits for (agent-front, call-keys).
    pub(super) fn ending_work(&self) -> Vec<Work> {
        self.work_with(self.workflows.running())
    }

    /// What a background Session that takes this conversation over is told of: the work that ends
    /// with the shell, the runs that ended and the sub-agents the person stopped with the Model
    /// not told of it yet (slash-background-state-120x40.json, `untold-workflow` and
    /// `untold-stopped`). A command or a sub-agent that ended runs until the Model is told.
    pub(super) fn untold_work(&self) -> Vec<Work> {
        let mut work = self.work_with(self.workflows.untold());
        work.extend(self.agents.untold.iter().map(|agent| Work {
            kind: Kind::Agent,
            id: agent.task.id.clone(),
            about: agent.shell.description.clone(),
            worktree: None,
        }));
        work
    }

    /// Ends the sub-agents among `work`, which end with the shell, and names the worktree that each
    /// leaves: which are kept is known once their runs have ended (ADR 0096).
    pub(super) fn end_agents(&mut self, work: &mut [Work]) {
        for cancel in self.agents.cancels.values() {
            cancel.stop();
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        let agents: Vec<_> = (self.agents.active.iter())
            .chain(&self.agents.untold)
            .collect();
        for work in work.iter_mut().filter(|work| work.kind == Kind::Agent) {
            let ends = agents.iter().find(|agent| agent.task.id == work.id);
            let own = ends.and_then(|agent| Some(&agent.launched.as_ref()?.choices.worktree));
            let wait = deadline.saturating_duration_since(Instant::now());
            work.worktree = own.and_then(|own| own.left(wait));
        }
    }

    /// The work that runs in the background, with the workflow `runs`.
    fn work_with<'a>(&self, runs: impl Iterator<Item = &'a tools::workflow::Watch>) -> Vec<Work> {
        let work = |kind, id: &str, about: &str| Work {
            kind,
            id: id.to_owned(),
            about: about.to_owned(),
            worktree: None,
        };
        let posted = self.board.tasks();
        let posted = posted.iter().map(|task| {
            let kind = match task.kind {
                tools::board::Kind::Command => Kind::Command,
                tools::board::Kind::Monitor => Kind::Monitor,
                tools::board::Kind::Call => Kind::Call,
            };
            (task.started, work(kind, &task.id, &task.description))
        });
        let agents = (self.agents.active.iter())
            .filter(|agent| !self.agents.awaited.contains(&agent.task.id));
        // An observer at work is one more (observer-review-120x40.json, exit-move).
        let observers = self.agents.observers.rows.iter().filter(|row| row.runs());
        let agents = agents.chain(observers.map(|row| &row.task));
        let agents = agents.map(|tools::Background { task, shell, .. }| {
            let agent = work(Kind::Agent, &task.id, &shell.description);
            (shell.started, agent)
        });
        // A teammate that waits for mail does no work.
        let mates = self.agents.mates.team.members();
        let mates = (mates.iter().filter(|mate| !mate.idle)).map(|mate| {
            let member = work(Kind::Teammate, &mate.task, &mate.description);
            (mate.started, member)
        });
        let runs = runs.map(|run| (run.since(), run.work()));
        let tasks = posted.chain(agents).chain(mates).chain(runs);
        let zone = &crate::adapters::output::process::local_offset_ms;
        let now = crate::adapters::output::process::now_ms() as i64;
        let jobs = tools::judged(&self.judgement).ending_jobs(now, zone);
        let jobs = jobs.into_iter().map(|job| {
            let schedule = job.schedule;
            work(Kind::Job { schedule }, "", &job.prompt)
        });
        background_exit::listed(tasks.collect(), jobs.collect())
    }

    /// Asks what becomes of the work that ends with the shell: `asked` how, `typed` being the line
    /// of the command that did. Whether there is any.
    pub(in super::super) fn ask_background_exit(
        &mut self,
        asked: background_exit::Asked,
        typed: Option<String>,
    ) -> bool {
        if self.modal() {
            return false;
        }
        // The worktree's question, if there is one, takes this one's place
        // (worktree-shell-120x40.json, background-dirty).
        if self.worktree().is_some() && !self.hosted {
            return false;
        }
        let work = self.ending_work();
        if work.is_empty() {
            return false;
        }
        let work = work.iter().map(background_exit::Work::of).collect();
        let dialog = background_exit::Dialog::open(work, asked, typed, self.can_move());
        self.panel = Some(Panel::BackgroundExit(dialog));
        true
    }

    /// Whether the Session can go to the background: there is an agent view to find it in, it is
    /// not there already, and it holds something its journal keeps, or can (chunk-91ax2v50.js
    /// `XCc`).
    fn can_move(&self) -> bool {
        let kept = self.session_kept() || self.journal.is_some() && self.only_local_commands();
        !self.agents.view_off && !self.hosted && kept && self.begun()
    }

    /// Whether a sub-agent's question about a call is open, at which the stop chord works
    /// (agent-modes-120x40.json, the hint of bg-default-none-esc).
    pub(in super::super) fn agent_asks(&self) -> bool {
        self.agents.asks() && matches!(self.panel, Some(Panel::Permission(_)))
    }

    /// Whether a background agent runs: what `chat:killAgents` stops.
    pub(in super::super) fn agents_running(&self) -> bool {
        !self.agents.active.is_empty()
            || !self.agents.mates.is_empty()
            || self.agents.observers.working()
    }

    /// Takes the roster's changes up: the rows, a stopped row whose time is up, and the
    /// completion row that waited for the last teammate to go
    /// (team-in-process-120x40.json, t-kill and t-stop).
    fn poll_mates(&mut self, now: Instant, transcript: &mut Entries) -> bool {
        let mut changed = self.agents.refresh_mates(now);
        // A running Turn's own stop draws the row under its call ([`Self::poll`]).
        if self.running.is_none() {
            if let Some(row) = self.agents.mates.completion(&self.preferences) {
                transcript.push(row);
                changed = true;
            }
        }
        changed
    }

    pub(in super::super) fn exit_confirmed(&self) -> bool {
        self.exit_choice() == Some(Choice::Exit) || self.worktree_answer().is_some()
    }

    /// What the person chose at the question about the running work.
    fn exit_choice(&self) -> Option<Choice> {
        match &self.panel {
            Some(Panel::BackgroundExit(dialog)) => dialog.chosen(),
            _ => None,
        }
    }

    /// Whether the person chose to move the Session to the background there.
    pub(in super::super) fn move_chosen(&self) -> bool {
        self.exit_choice() == Some(Choice::Move)
    }

    /// Asks what becomes of the Session's worktree.
    pub(in super::super) fn ask_worktree_exit(&mut self, dialog: worktree_exit::Dialog) {
        self.panel = Some(Panel::WorktreeExit(dialog));
    }

    /// The person's answer to that question.
    pub(in super::super) fn worktree_answer(&self) -> Option<worktree_exit::Parting> {
        match &self.panel {
            Some(Panel::WorktreeExit(dialog)) => dialog.answer(),
            _ => None,
        }
    }

    pub(in super::super) fn worktree_exit_open(&self) -> bool {
        matches!(self.panel, Some(Panel::WorktreeExit(_)))
    }

    pub(in super::super) fn show_tasks(&mut self, now: Instant) {
        let (shells, calls) = self.work_or_last();
        let agents = &self.agents;
        let observers = agents.observers.rows.iter().map(|row| &row.task);
        let listed = (agents.active.iter())
            .chain(observers.filter(|task| agents.observers.runs(&task.task.id)))
            .chain(agents.finished.iter().rev())
            .chain(agents.left.iter().filter_map(Left::kept));
        // One the person stopped is listed on after its own row went.
        let mut known = agents.known.clone();
        known.retain(|task| !agents.left.iter().any(|left| left.row.id == task.id));
        known.extend(agents.left.iter().map(|left| left.row.clone()));
        let panel = background_panel::Panel::open(shells)
            .with_agents(listed.cloned().collect(), &known)
            .with_calls(calls);
        self.agents.managed = true;
        self.panel = Some(Panel::Background(panel));
        self.refresh_background(now);
    }

    pub(in super::super) fn background_input(
        &mut self,
        input: &Input,
        empty: bool,
        now: Instant,
    ) -> bool {
        // The count leaves the footer with the last task, and the selection with it.
        let focused = std::mem::take(&mut self.shell_focus) && self.footer_counts().total() > 0;
        if self.modal() || !empty {
            self.workflows.unselect();
        }
        // A selected run's row has the keys before the agents' list does.
        let on_run = self.workflows.selected().is_some();
        if on_run && self.workflow_input(input, focused) {
            return true;
        }
        if !self.modal() && self.agent_input(input, empty) {
            return true;
        }
        if self.modal() || !empty {
            return false;
        }
        if !on_run && self.workflow_input(input, focused) {
            return true;
        }
        match input {
            Input::Key(Key::Down) => {
                self.shell_focus = self.footer_counts().total() > 0;
                self.shell_focus
            }
            Input::Key(Key::Enter) if focused => {
                let (shells, calls) = self.work_or_last();
                if shells.is_empty() && calls.is_empty() {
                    return false;
                }
                let panel = background_panel::Panel::open(shells).with_calls(calls);
                self.panel = Some(Panel::Background(panel));
                self.refresh_background(now);
                true
            }
            Input::Key(Key::Esc) if focused => true,
            Input::Key(Key::Left) if focused => {
                self.shell_focus = true;
                true
            }
            _ => false,
        }
    }

    /// Whether a workflow run's row under the composer is selected.
    pub(in super::super) fn run_selected(&self) -> bool {
        self.workflows.selected_runs().is_some()
    }

    /// A key on the workflow runs' rows under the composer, as
    /// fixtures/background/workflow-shell-120x40.json records it: Down selects the first row and
    /// then the next, Up the one before and none from the first, Escape none, Enter opens the
    /// selected run's view in /workflows, and x stops the selected run or clears an ended one's
    /// row ([`workflows::Workflows::close_selected`]). A stop is told with the next prompt, under
    /// its row. Any other key leaves the rows to the composer. Whether the key was taken.
    ///
    /// The count of background commands and moved MCP calls, or the agents' list, comes before
    /// the rows: Down goes on from the count when it is selected (`counted`), and Up goes from
    /// the first row back to it or to the last agent (chunk-7efwbsvy.js, `footer:down` and
    /// `footer:up`; not recorded).
    fn workflow_input(&mut self, input: &Input, counted: bool) -> bool {
        let selected = self.workflows.selected();
        let count = self.footer_counts().total() > 0;
        match input {
            Input::Key(Key::Down) if selected.is_some() || counted || !count => {
                self.workflows.select_next()
            }
            Input::Key(Key::Up) if selected.is_some() => {
                self.workflows.select_previous();
                if self.workflows.selected().is_none() {
                    match self.agents.listed() {
                        last if last > 0 && self.agents.takes_keys() => {
                            self.agents.focus = Some(last);
                        }
                        _ => self.shell_focus = count,
                    }
                }
                true
            }
            Input::Key(Key::Esc) if selected.is_some() => {
                self.workflows.unselect();
                true
            }
            Input::Key(Key::Left) if selected.is_some() => true,
            Input::Key(Key::Enter) => {
                let Some(id) = selected else {
                    return false;
                };
                self.workflows.unselect();
                self.show_workflow(&id);
                true
            }
            Input::Key(Key::Char('x')) if selected.is_some() => {
                let stopped = self.workflows.close_selected();
                self.tell_stopped(stopped);
                true
            }
            _ => {
                self.workflows.unselect();
                false
            }
        }
    }

    /// The next prompt tells of the run the person `stopped`, under a row of its own.
    pub(super) fn tell_stopped(&mut self, stopped: Option<StoppedByPerson>) {
        if let Some(stopped) = stopped {
            self.stopped(stopped);
        }
    }

    pub(super) fn refresh_background(&mut self, now: Instant) {
        let Some(Panel::Background(panel)) = &mut self.panel else {
            return;
        };
        let Some(id) = panel.refresh(now) else {
            return;
        };
        let lines = self.actions.as_ref().and_then(|(actions, _)| {
            actions
                .try_lock()
                .ok()?
                .shell_output(id, background_panel::OUTPUT_ROWS)
        });
        if let Some(lines) = lines {
            panel.output(lines);
        }
    }

    pub(super) fn background_key(&mut self, key: Key, transcript: &mut Entries) {
        let Some(Panel::Background(panel)) = &mut self.panel else {
            return;
        };
        match panel.key(key) {
            background_panel::Action::Stay => self.refresh_background(Instant::now()),
            background_panel::Action::Close => self.panel = None,
            background_panel::Action::Stop(id) if self.agents.observers.runs(&id) => {
                self.agents.end_observer(&id);
                self.panel = None;
            }
            background_panel::Action::Stop(id) => {
                let left = self.actions.as_ref().and_then(|(actions, _)| {
                    let mut actions = actions.try_lock().ok()?;
                    let ended =
                        actions.agents.stop_by_person(&id).is_some() || actions.stop_shell(&id);
                    ended.then(|| actions.shells().cloned().collect())
                });
                if let Some(left) = left {
                    stopped(
                        &mut self.panel,
                        &mut self.footer_shells,
                        &mut self.footer_mcp,
                        &mut self.shell_focus,
                        left,
                    );
                    // The commands left name no moved call.
                    self.snapshot_shells();
                }
            }
            background_panel::Action::StopCall(id) => self.stop_call(&id),
            background_panel::Action::View(id) => self.view_from_tasks(id, transcript),
        }
    }

    /// Opens the view of the agent `id` from its details in /tasks, with no pointer on its row, and
    /// keeps the command, which says so (observer-review-120x40.json, foreground).
    fn view_from_tasks(&mut self, id: String, transcript: &mut Entries) {
        self.panel = None;
        self.agents.focus = None;
        self.agents.view = Some(id);
        let (line, result) = ("/tasks".to_owned(), vec!["Viewing agent".to_owned()]);
        self.command(&line, &result);
        transcript.push(Entry::Submitted { line, result });
    }

    /// Stops the moved MCP call `id` for the person: the panel stays, and the next prompt tells
    /// the Model, under its row. A Turn holds the Actions, so nothing is stopped during one.
    fn stop_call(&mut self, id: &str) {
        let Some((actions, _)) = &self.actions else {
            return;
        };
        let stopped = actions.try_lock().ok().and_then(|mut actions| {
            let stopped = actions.stop_mcp_by_person(id)?;
            Some((stopped, actions.mcp_rows()))
        });
        let Some((stopped, left)) = stopped else {
            return;
        };
        self.stopped(stopped);
        self.footer_mcp = left.into_iter().rev().collect();
        if let Some(Panel::Background(panel)) = &mut self.panel {
            panel.stopped_call(id);
        }
        self.shell_focus = false;
    }
}

/// A background task was stopped, a command by the user in the background panel, or any by the
/// Model's TaskStop during a Turn: the background panel closes, the footer counts what is
/// `left`, as the Actions list it. A Turn holds the Actions, so the stop's own list stands for
/// them.
pub(super) fn stopped(
    panel: &mut Option<Panel>,
    footer: &mut Vec<tools::RunningShell>,
    calls: &mut Vec<McpRow>,
    focus: &mut bool,
    left: Vec<tools::RunningShell>,
) {
    if matches!(panel, Some(Panel::Background(_))) {
        *panel = None;
    }
    calls.retain(|call| left.iter().any(|task| task.id == call.id));
    // two-shells-120x40.json opens A from the second row after starting A then B.
    let commands = left.into_iter().rev().filter(|task| !is_moved_call(task));
    *footer = commands.collect();
    *focus = false;
}

/// How the count at the end of a completion row ends.
const STILL_RUNNING: &str = " still running";

/// The text of a Turn's completion row.
fn completion_row(entry: &Entry) -> Option<&str> {
    match entry {
        Entry::Row(row) if row.starts_with(WORKED) => Some(row),
        _ => None,
    }
}

/// The completion row `row` without the count of what still runs.
fn uncounted(row: &str) -> &str {
    let counted = row.strip_suffix(STILL_RUNNING);
    counted.map_or(row, |row| {
        row.rsplit_once(" · ").map_or(row, |(row, _)| row)
    })
}

/// The completion row that counts what runs, by its index, if one does.
pub(in super::super) fn counted_row(transcript: &[Entry]) -> Option<(usize, &str)> {
    let mut rows = transcript.iter().enumerate().rev();
    rows.find_map(|(at, entry)| match entry {
        Entry::Row(row) if row.starts_with(WORKED) && uncounted(row) != row => Some((at, &**row)),
        _ => None,
    })
}

/// Where a row stands that waited for the Turn that has ended: above its completion row.
pub(in super::super) fn above_completion(transcript: &[Entry]) -> usize {
    let ended = matches!(transcript.last(), Some(Entry::Row(row)) if row.starts_with(WORKED));
    transcript.len() - usize::from(ended)
}

/// The completion row `entry` as it stays once it is out of reach: without a count that would go
/// stale. Any other entry as it is.
pub(in super::super) fn settled(entry: &Entry) -> std::borrow::Cow<'_, Entry> {
    match entry {
        Entry::Row(row) if row.starts_with(WORKED) => {
            std::borrow::Cow::Owned(Entry::Row(uncounted(row).to_owned()))
        }
        _ => std::borrow::Cow::Borrowed(entry),
    }
}

/// The row of what the notification `prompt` tells, when it comes and in a reopened Session
/// (fixtures/terminal/reopened-call-kinds-120x100.json, told), or none for any other prompt: the
/// summary of the end of a command, a monitor or a call, a workflow's failure with its lines
/// joined (fixtures/background/workflow-shell-120x40.json, t-inline and t-throw), with how long an
/// agent or a workflow took; a monitor's event, or the notice of its stop, as one row cut at the
/// screen's edge, its lines joined by spaces (not measured), before the monitor's description
/// (fixtures/background/bg-monitor-tty-120x40.json, MON_END: '● Monitor event: MON_1 · m';
/// bg-monitor-persistent-120x40.json, PER_END: the expiry notice), and in the detailed transcript
/// as its lines under the monitor's name; and an observer's report (observer-120x40.json,
/// report-idle).
pub(super) fn told_row(prompt: &str) -> Option<Entry> {
    if let Some(report) = observers::replayed(prompt, false) {
        return Some(report);
    }
    let summary = tools::monitor::unescape(bash::summary_of(prompt)?);
    if let Some(event) = bash::event_of(prompt) {
        let event = tools::monitor::shown_event(&tools::monitor::unescape(event));
        let named = summary.strip_prefix("Monitor event: \"");
        let description = named.and_then(|named| named.strip_suffix('"'));
        let shown = |text: &str| web_permission_text(text, false).into_owned();
        let mut whole = format!("● {}", shown(&summary));
        for line in event.lines() {
            whole.push('\n');
            whole += &shown(line);
        }
        let row = format!(
            "● Monitor event: {} · {}",
            shown(&event.replace('\n', " ")),
            shown(description.unwrap_or(&summary))
        );
        return Some(Entry::Event { row, whole });
    }
    let notice = prompt.strip_prefix("<system-reminder>\n")?;
    let row = match notice.starts_with(tools::workflow::NOTICE) {
        true => super::workflows::end_row(&summary),
        false => format!("● {}", web_permission_text(&summary, false)),
    };
    let took = (prompt.rsplit_once("<duration_ms>"))
        .and_then(|(_, rest)| rest.split_once('<')?.0.parse().ok());
    Some(Entry::Wrapped(match took {
        Some(took) => format!("{row} · {}", duration(Duration::from_millis(took))),
        None => row,
    }))
}

/// The rows of what the blocks of `message` tell.
pub(super) fn told_rows(message: &Message) -> Vec<Entry> {
    let Message::UserBlocks(blocks) = message else {
        return Vec::new();
    };
    let text = |block: &Content| match block {
        Content::Text(text) => told_row(text),
        _ => None,
    };
    blocks.iter().filter_map(text).collect()
}

/// The row of a call the person stopped, as the transcript shows it: its server named the tool,
/// so a control character stays visible.
fn stop_row(row: &str) -> Entry {
    Entry::Wrapped(format!("● {}", web_permission_text(row, false)))
}

impl Agents {
    /// Stops the teammate `id`. The row of one at work stays for a moment as stopped, that of one
    /// that waits goes at once (teammate-view-tools-120x40.json, mate-work-other-x-run-1 and
    /// mate-idle-x-run-1).
    fn stop_mate(&mut self, id: &str) {
        let Some(member) = self.mates.team.stop(id) else {
            return;
        };
        let now = Instant::now();
        if !member.idle {
            let stopped = Stopped {
                elapsed: member.turn_started.elapsed(),
                until: now + STOPPED_ROW,
            };
            self.mates.stopped.insert(member.id, stopped);
        }
        self.refresh_mates(now);
    }

    /// Reads the roster again, with the pointer kept on its row: whether the screen changes. A
    /// view closes with its teammate's row, once TaskStop removed the teammate or the stopped
    /// row's time was up.
    pub(super) fn refresh_mates(&mut self, now: Instant) -> bool {
        let viewing = (self.view.clone()).filter(|id| self.mates.lists(id));
        let on = self.pointed();
        // Taken up before the roster is read, which a teammate joins before it starts.
        let started = self.started_mates.iter().flat_map(Receiver::try_iter);
        self.mates.said.extend(started);
        let changed = self.mates.refresh(now);
        let Mates { rows, said, .. } = &mut self.mates;
        said.retain(|id, _| rows.iter().any(|row| row.task.id == *id));
        self.point_or_main(on);
        if viewing.is_some_and(|id| !self.mates.lists(&id)) {
            self.view = None;
            if self.pointed().is_none() {
                self.focus = None;
            }
        }
        changed
    }

    /// The agent the footer's pointer is on, for [`Self::point`] once rows came or went.
    pub(super) fn pointed(&self) -> Option<String> {
        self.selected().map(|task| task.task.id.clone())
    }

    /// The teammate the pointer is on.
    fn pointed_mate(&self) -> Option<String> {
        self.pointed().filter(|id| self.mates.lists(id))
    }

    /// Puts the pointer on agent `on` again, wherever its row is now: none without the row.
    fn point(&mut self, on: Option<String>) {
        if let Some(id) = on {
            let at = self.visible().position(|task| task.task.id == id);
            self.focus = at.map(|at| at + 1);
        }
    }

    /// Takes away the rows of the stopped sub-agents whose time is up at `now`, and says whether
    /// it did. An open view holds its row, whose time begins again
    /// (subagent-row-ends-120x40.json, stopped-lasts-run-1 and stopped-view-lasts-run-1).
    fn drop_stopped(&mut self, now: Instant) -> bool {
        let on = self.pointed();
        let Self {
            stopped,
            known,
            view,
            ..
        } = self;
        let rows = stopped.len();
        stopped.retain_mut(|(row, stopped)| {
            let id = &row.task.id;
            if view.as_ref() == Some(id) {
                stopped.until = now + KEPT;
            }
            let stays = now < stopped.until;
            if !stays {
                known.retain(|task| task.id != *id);
            }
            stays
        });
        let gone = stopped.len() < rows;
        if gone {
            self.point_or_main(on);
        }
        gone
    }

    /// When the next row of a stopped sub-agent goes by itself.
    pub(super) fn deadline(&self) -> Option<Instant> {
        let stopped = self.stopped.iter().map(|(_, stopped)| stopped.until);
        stopped.chain(self.observers.deadline()).min()
    }

    /// As [`Self::point`], but on `main` once the row went by itself, and nowhere with no row left
    /// (subagent-row-ends-120x40.json, two-lasts-run-1 and stopped-lasts-run-1;
    /// teammate-view-tools-120x40.json, mate-work-other-x-run-1 and mate-idle-x-run-1).
    pub(super) fn point_or_main(&mut self, on: Option<String>) {
        if on.is_some() {
            self.point(on);
            self.focus = self.focus.or(Some(0));
        }
        self.focus = self.focus.filter(|_| self.listed() > 0);
    }
}

/// What a listed agent said and did so far, as [`Agents::said_by`] gives it.
pub(super) struct SaidBy(Arc<Mutex<Said>>);

impl SaidBy {
    pub(super) fn lock(&self) -> MutexGuard<'_, Said> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

type AgentEffects = Arc<dyn Fn() -> Box<dyn Effects + Send> + Send + Sync>;

/// Each launch owns its provider interrupt, effects and inventory. Only the
/// main thread draws and answers questions, including between main Turns.
pub(super) struct Agents {
    factory: Option<AgentEffects>,
    pub(super) active: Vec<tools::Background>,
    pub(super) managed: bool,
    /// The agent view is off: the footer offers no way to it.
    pub(super) view_off: bool,
    focus: Option<usize>,
    /// The agent the pointer was on when it ended with a view open, until its row is back as a
    /// finished one or a key moves the pointer.
    returning: Option<String>,
    pub(super) view: Option<String>,
    /// The sub-agents stopped here, whose rows stay as stopped for [`KEPT`] or until `x` clears
    /// them.
    stopped: Vec<(tools::Background, Stopped)>,
    /// The agents `x` stopped, until the main conversation is told once no Turn runs.
    pub(super) untold: Vec<tools::Background>,
    pub(super) finished: Vec<tools::Background>,
    /// The stopped agents that worked in a worktree of their own.
    left: Vec<Left>,
    // Failed agents remain selectable after their notification Turn. Freeze their
    // displayed duration when the notification arrives.
    failed_elapsed: HashMap<String, Duration>,
    send: Sender<Asked>,
    events: Receiver<Asked>,
    pub(super) asking: Option<String>,
    /// The workflow whose agent asks, when the one that asks is a workflow's.
    asking_workflow: Option<String>,
    pub(super) deferred: Option<Panel>,
    /// Command input survives the removal of a row without retaining a copy of its prompt.
    known: Vec<AgentTask>,
    /// What `subagentStatusLine` printed for a row, by Task id.
    decorations: HashMap<String, String>,
    /// Each running agent's own stop handle, by Task id: a Turn holds Actions while it runs.
    cancels: HashMap<String, tools::Cancel>,
    /// The Session's teammates, listed after the sub-agents.
    pub(super) mates: Mates,
    /// The Session's observers, listed among the sub-agents.
    pub(super) observers: Observers,
    /// Each teammate that started since the roster was last read, by agent ID, with what is kept
    /// of its conversation.
    started_mates: Option<Receiver<(String, Arc<Mutex<Said>>)>>,
    /// What the last agents were launched on, which one a message resumes outside a Turn is
    /// launched on too.
    outgoing: Option<Arc<Outgoing>>,
    /// The background agents a Turn hands over at the calls that launch them, and the agents that
    /// another one's message resumes, to launch at once ([`Conversation::take_handed_agents`]).
    handed: Option<Receiver<Handed<Box<dyn Effects + Send>>>>,
    /// What an agent hands over those with that its messages resume.
    resuming: Option<Resuming<Box<dyn Effects + Send>>>,
    /// The description of each agent launched since their launch rows were last drawn.
    launched: Vec<String>,
    /// The Task ids of the agents whose calls wait for them, which may still go on in the
    /// background.
    awaited: Vec<String>,
    /// The progress summaries of each launched agent, by Task id, which its row then shows.
    summaries: HashMap<String, tools::agent::Summaries>,
    /// What each listed agent said and did so far, for its view, by Task id.
    pub(super) said: HashMap<String, Arc<Mutex<Said>>>,
    /// What the row of each agent whose `said` was dropped counted ([`Said::counted`]).
    counted: HashMap<String, Following>,
    /// The viewed agent's conversation as laid out.
    pub(super) viewed: Viewed,
}

/// A stopped agent with a worktree of its own, which is kept when it changed something there:
/// `/tasks` lists the agent then.
struct Left {
    task: tools::Background,
    /// It as it was listed, stopped.
    row: AgentTask,
    worktree: tools::agent::OwnWorktree,
    /// Whether the transcript has yet to name the worktree, as it does where the person stopped
    /// the agent: the result of a TaskStop call names it to the Model.
    untold: bool,
}

impl Left {
    fn kept(&self) -> Option<&tools::Background> {
        let kept = self.worktree.settled() && self.worktree.folder().is_some();
        kept.then_some(&self.task)
    }
}

impl Default for Agents {
    fn default() -> Self {
        let (send, events) = mpsc::channel();
        Self {
            handed: None,
            resuming: None,
            launched: Vec::new(),
            awaited: Vec::new(),
            summaries: HashMap::new(),
            said: HashMap::new(),
            counted: HashMap::new(),
            viewed: Viewed::default(),
            factory: None,
            active: Vec::new(),
            managed: false,
            view_off: false,
            focus: None,
            returning: None,
            view: None,
            stopped: Vec::new(),
            untold: Vec::new(),
            finished: Vec::new(),
            left: Vec::new(),
            failed_elapsed: HashMap::new(),
            send,
            events,
            asking: None,
            asking_workflow: None,
            deferred: None,
            known: Vec::new(),
            decorations: HashMap::new(),
            cancels: HashMap::new(),
            mates: Mates::default(),
            observers: Observers::default(),
            started_mates: None,
            outgoing: None,
        }
    }
}

impl AgentTask {
    fn ended(&mut self, agent: Option<&tools::agent::Launched>) {
        self.status = match agent.and_then(|a| a.end.as_ref()) {
            Some(Ok(report)) => {
                self.tokens = report.tokens;
                "completed"
            }
            Some(Err(_)) => "failed",
            None => "killed",
        };
    }
}

impl Agents {
    /// The agents whose calls wait for them no longer: one that went on in the background is a
    /// launched one from now on, and one that ended within its call leaves nothing but the rows
    /// of that call (fixtures/background/agent-switches-120x40.json, auto-agent and auto-short).
    /// The Turn holds the Actions, so the wait itself says so. Whether any left.
    fn settle_awaited(&mut self) -> bool {
        let count = self.active.len();
        let on = self.pointed();
        for id in std::mem::take(&mut self.awaited) {
            let Some(task) = self.active.iter().find(|task| task.task.id == id) else {
                continue;
            };
            let wait = (task.launched.as_ref()).and_then(|agent| agent.awaited.clone());
            let wait = wait.as_ref();
            if wait.is_some_and(tools::agent::Awaited::moved) {
                let title = web_permission_text(&task.shell.description, false).into_owned();
                self.launched.push(title);
            } else if wait.is_some_and(tools::agent::Awaited::ended_within) {
                // The person stopped the Turn, and the sub-agent with it.
                if wait.is_some_and(tools::agent::Awaited::stopped) {
                    let task = task.clone();
                    self.leave(task, true);
                }
                self.forget(&id);
            } else {
                self.awaited.push(id);
            }
        }
        let left = count != self.active.len();
        if left {
            self.point(on);
            self.focus = self.focus.filter(|_| self.listed() > 0);
        }
        left
    }

    /// Drops what is kept of the agent `id`, which ended within its call: its row, its view and
    /// the pointer on either (agent-switch-rows-120x40.json, row-end and view-end).
    fn forget(&mut self, id: &str) {
        self.active.retain(|task| task.task.id != id);
        self.awaited.retain(|waiting| waiting != id);
        self.cancels.remove(id);
        self.said.remove(id);
        self.known.retain(|known| known.id != id);
        self.view.take_if(|view| view == id);
    }

    /// Whether the open question is a sub-agent's. While that one waits, the Turn's can be open.
    pub(super) fn asks(&self) -> bool {
        self.asking.is_some() && self.deferred.is_none()
    }

    /// Whose the open question is, as its title says it: a sub-agent's type, or the workflow of
    /// its agent (workflow-shell-120x40.json, w-yes).
    pub(super) fn asking_from(&self) -> Option<String> {
        if !self.asks() {
            return None;
        }
        match &self.asking_workflow {
            Some(workflow) => Some(format!("from the \"{workflow}\" workflow")),
            None => self
                .asking_name()
                .map(|kind| format!("from the {kind} agent")),
        }
    }

    /// Whether the open question is of a sub-agent that works beside the main conversation, no
    /// call waiting for it: its hint names the stop chord (agent-modes-120x40.json,
    /// bg-default-none-esc and fg-default-none-esc).
    pub(super) fn asks_in_background(&self) -> bool {
        let asking = self.asking.as_ref().filter(|_| self.asks());
        asking.is_some_and(|id| {
            self.active.iter().any(|task| task.task.id == *id) && !self.awaited.contains(id)
        })
    }

    /// An open question of the agent `id` of the workflow `name`.
    #[cfg(test)]
    pub(super) fn ask_of_workflow(&mut self, id: &str, name: &str) {
        self.asking = Some(id.to_owned());
        self.asking_workflow = Some(name.to_owned());
    }

    fn asking_name(&self) -> Option<&str> {
        let id = self.asking.as_ref()?;
        if let Some(member) = self.mates.member(id) {
            return Some(&member.name);
        }
        let task = self.active.iter().find(|a| a.task.id == *id)?;
        Some(&task.launched.as_ref()?.kind)
    }

    pub(super) fn enabled(&self) -> bool {
        self.factory.is_some()
    }

    /// The agent `id` runs again: its ended row is not one of the finished ones anymore, nor one of
    /// the running ones, where a Turn still kept its end from being taken up.
    fn runs_again(&mut self, id: &str) {
        self.active.retain(|task| task.task.id != id);
        self.finished.retain(|task| task.task.id != id);
        self.left.retain(|left| left.task.task.id != id);
        self.stopped.retain(|(task, _)| task.task.id != id);
        self.failed_elapsed.remove(id);
    }

    /// The agent of `task` was stopped, `by_person` or by a TaskStop call. What becomes of its
    /// worktree, if it has one, is known once its run has ended ([`Agents::tell_left`]).
    fn leave(&mut self, task: tools::Background, by_person: bool) {
        let Some(agent) = &task.launched else {
            return;
        };
        let worktree = agent.choices.worktree.clone();
        let row = self.known.iter().find(|known| known.id == task.task.id);
        if let (Some(row), true) = (row.cloned(), worktree.folder().is_some()) {
            self.left.push(Left {
                worktree,
                untold: by_person,
                task,
                row: AgentTask {
                    status: "killed",
                    ..row
                },
            });
        }
    }

    /// Whether the run of the agent `task`, which `x` stopped, has yet to leave its worktree at
    /// `now`: for 10 seconds, as the answer to a TaskStop waits for that (ADR 0096).
    pub(super) fn winds_down(&self, task: &tools::Background, now: Instant) -> bool {
        let agent = task.launched.as_ref();
        let ran = self.stopped_at(&task.task.id);
        agent.is_some_and(|agent| agent.choices.worktree.in_use())
            && ran.is_some_and(|ran| {
                let stopped = task.shell.started + ran;
                now.saturating_duration_since(stopped) < Duration::from_secs(10)
            })
    }

    /// Whether the run of an agent that was stopped has yet to end, or the transcript to name the
    /// worktree it left.
    pub(super) fn leaving(&self) -> bool {
        let mut left = self.left.iter();
        left.any(|left| left.untold || !left.worktree.settled())
    }

    /// Names the worktree each agent the person stopped has left, a row each, once its run has
    /// ended and what shows its stop stands above: the row of the call that waited for it, which
    /// the running Turn has still `shown` as its own until then, or what tells of the stop of a
    /// background one. Whether there was one.
    fn tell_left(&mut self, shown: impl Fn(&str) -> bool, transcript: &mut Entries) -> bool {
        let before = transcript.len();
        self.left.retain_mut(|left| {
            let id = &left.task.task.id;
            let stop_waits = shown(&left.task.call) || self.untold.iter().any(|t| t.task.id == *id);
            if !left.worktree.settled() || left.untold && stop_waits {
                return true;
            }
            let Some(folder) = left.worktree.folder() else {
                return false;
            };
            if std::mem::take(&mut left.untold) {
                let title = &left.task.shell.description;
                let row = format!("  ⎿  {title} left its worktree: {}", folder.display());
                let row = web_permission_text(&row, false).into_owned();
                transcript.push(Entry::Wrapped(row));
            }
            true
        });
        transcript.len() > before
    }

    pub(super) fn finish(&mut self, task: tools::Background, elapsed: Duration) {
        // One that goes on at once with a waiting message keeps its row with that run, and one
        // the person stopped has its row already.
        let launched = task.launched.as_ref();
        if launched.is_some_and(|agent| agent.continued.is_some() || agent.end.is_none()) {
            return;
        }
        // One that a message resumed before that end was taken up has the row of its new run.
        let later = |row: &tools::Background| {
            let run = |task: &tools::Background| task.launched.as_ref().map(|agent| agent.run);
            row.task.id == task.task.id && run(row) > run(&task)
        };
        if self.active.iter().any(later) {
            return;
        }
        // Its run had ended before the person's stop reached it.
        self.stopped.retain(|(row, _)| row.task.id != task.task.id);
        self.left.retain(|left| left.task.task.id != task.task.id);
        if task
            .launched
            .as_ref()
            .and_then(|agent| agent.end.as_ref())
            .is_some_and(Result::is_err)
        {
            self.failed_elapsed.insert(task.task.id.clone(), elapsed);
        }
        if let Some(known) = self.known.iter_mut().find(|t| t.id == task.task.id) {
            known.ended(task.launched.as_ref());
        }
        // A failed or a viewed one has a row, before the teammates'.
        let back = self.returning.take_if(|id| *id == task.task.id);
        let on = back.or_else(|| self.pointed_mate());
        self.finished.push(task);
        self.point(on);
    }

    pub(super) fn reset_finished(&mut self) {
        let gone = (self.view.as_ref()).is_some_and(|id| {
            self.mates.lists(id)
                || self.stopped_at(id).is_some()
                || self.observers.row(id).is_some()
        });
        if gone || self.viewing_failed() {
            self.view = None;
        }
        if !self.failed_elapsed.is_empty()
            || !self.stopped.is_empty()
            || !self.mates.rows.is_empty()
            || !self.observers.rows.is_empty()
        {
            self.focus = None;
        }
        self.stopped.clear();
        self.untold.clear();
        self.failed_elapsed.clear();
        self.finished.clear();
        self.left.clear();
        self.known.clear();
        self.mates = Mates::new(self.mates.team.clone());
    }

    /// The latest progress summary of the agent `id`, as the Model wrote it.
    fn summary(&self, id: &str) -> Option<String> {
        self.summaries.get(id)?.summary()
    }

    /// Drops what is kept for the view of each agent whose view cannot be opened anymore: one
    /// that neither runs nor is viewed, and has no failed or stopped row. The summaries stay with
    /// the agents `subagentStatusLine` reads too.
    pub(super) fn forget_cleared(&mut self) {
        let listed = self.active.iter();
        let listed = listed.chain(self.stopped.iter().map(|(task, _)| task));
        let listed = listed.map(|task| &task.task.id).chain(&self.view);
        let failed = self.known.iter().filter(|task| task.status == "failed");
        let kept: Vec<&String> = listed.chain(failed.map(|task| &task.id)).collect();
        // A message may resume one of the others, whose row goes on from its count.
        for (id, said) in self.said.iter().filter(|(id, _)| !kept.contains(id)) {
            let said = said.lock().unwrap_or_else(|p| p.into_inner());
            self.counted.insert(id.clone(), said.counted());
        }
        self.said.retain(|id, _| kept.contains(&id));
        self.summaries
            .retain(|id, _| kept.contains(&id) || self.known.iter().any(|task| task.id == *id));
    }

    /// What the listed agent `id`, a sub-agent, a teammate or an observer, said and did so far.
    pub(super) fn said_by(&self, id: &str) -> Option<SaidBy> {
        let said = self.said.get(id).or_else(|| self.mates.said.get(id));
        let said = said.cloned().or_else(|| self.observers.said_by(id));
        said.map(SaidBy)
    }

    /// Whether the listed agent `task` is at rest: a sub-agent that ended or was stopped, or a
    /// teammate with no Turn running.
    pub(super) fn at_rest(&self, task: &tools::Background) -> bool {
        let id = &task.task.id;
        if self.mates.lists(id) {
            return self.mates.member(id).is_none_or(|mate| mate.idle);
        }
        if self.observers.row(id).is_some() {
            return !self.observers.runs(id);
        }
        let ended = |child: &tools::agent::Launched| child.end.is_some();
        task.launched.as_ref().is_none_or(ended) || self.stopped_at(id).is_some()
    }

    /// The running sub-agent or observer whose view is open.
    fn viewed_running(&self) -> Option<String> {
        let id = self.view.as_ref()?;
        let mut running = self.active.iter();
        let runs = running.any(|task| task.task.id == *id) || self.observers.runs(id);
        runs.then(|| id.clone())
    }

    fn viewing_failed(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|id| self.failed_elapsed.contains_key(id))
    }

    fn selected(&self) -> Option<&tools::Background> {
        self.visible().nth(self.focus?.checked_sub(1)?)
    }

    /// Whether the agents' rows take the keys.
    fn takes_keys(&self) -> bool {
        self.takes_escape() || !self.stopped.is_empty() || !self.observers.rows.is_empty()
    }

    /// Whether they take Escape without a pointer or a view, too: the rows of stopped sub-agents
    /// alone leave it to the composer.
    fn takes_escape(&self) -> bool {
        !self.active.is_empty()
            || self.observers.working()
            || !self.failed_elapsed.is_empty()
            || self.view.is_some()
            || !self.mates.is_empty()
            || !self.mates.stopped.is_empty()
    }

    /// How long the stopped agent `id` had run at its stop, a teammate in its last Turn.
    pub(super) fn stopped_at(&self, id: &str) -> Option<Duration> {
        let row = self.stopped.iter().find(|(row, _)| row.task.id == id);
        let stopped = row.map(|(_, stopped)| stopped);
        let stopped = stopped.or_else(|| self.mates.stopped.get(id));
        let stopped = stopped.map(|stopped| stopped.elapsed);
        stopped.or_else(|| self.observers.stopped_at(id))
    }

    /// Stops the running sub-agent `agent` for the person, whose row stays as a stopped one: the
    /// agent, unless it had ended or that Turn's TaskStop had stopped it, whose result tells of it
    /// (subagent-row-ends-120x40.json, taskstop-x-run-1). A running Turn holds Actions: without
    /// them the agent is stopped through its own handle, and its worker leaves Actions, with no
    /// notification, once the Turn lets go. One whose call waits for it leaves no row: that call
    /// tells of the stop (agent-switch-rows-120x40.json, row-x and view-esc).
    fn stop_agent<E: Effects>(
        &mut self,
        actions: Option<&mut tools::Actions<E>>,
        agent: tools::Background,
    ) -> Option<&tools::Background> {
        let id = agent.task.id.clone();
        let cancel = self.cancels.remove(&id);
        let wait = (agent.launched.as_ref()).and_then(|agent| agent.awaited.as_ref());
        if wait.is_some_and(tools::agent::Awaited::stop_by_person) {
            if let Some(cancel) = cancel {
                cancel.stop();
            }
            self.leave(agent, true);
            self.forget(&id);
            return None;
        }
        let earlier = (cancel.as_ref()).is_some_and(tools::Cancel::is_cancelled);
        let task = match actions {
            Some(actions) => {
                // It may have been handed over a moment ago.
                actions.take_arrivals();
                actions.agents.stop_by_person(&id)?
            }
            None => {
                if let Some(launched) = agent.launched.as_ref().filter(|_| !earlier) {
                    launched.inbox.stop_by_person();
                }
                cancel?.stop();
                agent
            }
        };
        if let Some(known) = self.known.iter_mut().find(|known| known.id == id) {
            known.status = "killed";
        }
        let stopped = Stopped {
            elapsed: task.shell.started.elapsed(),
            until: Instant::now() + KEPT,
        };
        self.leave(task.clone(), !earlier);
        self.stopped.push((task, stopped));
        let told = self.stopped.last().filter(|_| !earlier);
        told.map(|(task, _)| task)
    }

    /// How many agents have a row under `main`.
    pub(super) fn listed(&self) -> usize {
        self.visible().count()
    }

    /// The agents with a row, the sub-agents in the order they were launched
    /// (subagent-row-ends-120x40.json, two-rows-run-1 and stopped-launch-run-1) with the
    /// observers in the order their rows came (observer-120x40.json, sub-bg), then the teammates.
    fn visible(&self) -> impl Iterator<Item = &tools::Background> {
        let mut agents: Vec<&tools::Background> = (self.active.iter())
            .chain(self.finished.iter().filter(|task| {
                self.view.as_ref() == Some(&task.task.id)
                    || self.failed_elapsed.contains_key(&task.task.id)
            }))
            .chain(self.stopped.iter().map(|(task, _)| task))
            .chain(self.observers.rows.iter().map(|row| &row.task))
            .collect();
        agents.sort_by_key(|task| task.shell.started);
        agents
            .into_iter()
            .chain(self.mates.rows.iter())
            // Empty content hides a row from both drawing and selection (Mg).
            .filter(|task| {
                !self
                    .decorations
                    .get(&task.task.id)
                    .is_some_and(String::is_empty)
            })
    }

    /// What ends the footer row of the agent `task`: its state, its time and its count.
    fn row_status(&self, task: &tools::Background) -> String {
        let Some(agent) = &task.launched else {
            return String::new();
        };
        let mate = self.mates.member(&task.task.id);
        // The tokens of its last reply, whether it runs or has ended.
        let count = (self.said_by(&task.task.id)).and_then(|said| said.lock().count());
        if let Some(watcher) = self.observers.row(&task.task.id) {
            let (elapsed, word) = watcher.time();
            return format!("{word}{}", timed(duration(elapsed), count));
        }
        match &agent.end {
            // A teammate between Turns. The time of one at work is its Turn's
            // (team-in-process-120x40.json, t-life `again`).
            _ if mate.is_some_and(|mate| mate.idle) => "idle".to_owned(),
            Some(Ok(_)) if agent.name.is_some() => "idle".to_owned(),
            // The time stands still from the end on (subagent-view-activity-120x40.json, the steps
            // ended and ended-later; subagent-row-ends-120x40.json, resume-unnamed-run-1).
            Some(Ok(report)) => {
                let elapsed = duration(Duration::from_millis(report.duration_ms));
                timed(elapsed, row_count(report.tokens, report.tool_uses > 0))
            }
            Some(Err(_)) if self.failed_elapsed.contains_key(&task.task.id) => {
                let elapsed = duration(self.failed_elapsed[&task.task.id]);
                format!("failed · {}", timed(elapsed, count))
            }
            _ => match self.stopped_at(&task.task.id) {
                Some(elapsed) => format!("stopped · {}", timed(duration(elapsed), count)),
                None => {
                    let elapsed = duration(task.shell.started.elapsed());
                    let status = timed(elapsed, count);
                    // The messages that wait for its next tool round, after the count
                    // (fixtures/background/send-message-delivery-120x40.json, t-send), its
                    // observers' reports too (observer-120x40.json, sub-fg).
                    match agent.inbox.waiting() + self.observers.queued(&task.task.id) {
                        0 => status,
                        queued => format!("{status} · {queued} queued"),
                    }
                }
            },
        }
    }

    pub(super) fn footer(
        &self,
        mode: &str,
        empty: bool,
        busy: bool,
        width: usize,
    ) -> Option<String> {
        let viewing = self.view.is_some();
        if self.visible().next().is_none() {
            return (!busy && !self.finished.is_empty())
                .then(|| format!("{mode} · /tasks to see subagents"));
        }
        let mut rows = match self.focus {
            Some(0) if viewing => "  ↑/↓ to select · enter to view".into(),
            Some(0) => "  ↑/↓ to select".into(),
            Some(_) if self.pointed() == self.view => "  ↑/↓ to select".into(),
            Some(_)
                if self.selected().is_some_and(|task| {
                    self.failed_elapsed.contains_key(&task.task.id)
                        || self.stopped_at(&task.task.id).is_some()
                        || self.observers.rests(&task.task.id)
                }) =>
            {
                "  enter to view · x to clear".into()
            }
            Some(_) => "  enter to view · x to stop".into(),
            None => mode.to_owned(),
        };
        let stops = self.focus.is_none() && self.viewed_running().is_some();
        if stops {
            // Escape stops the viewed sub-agent, with a draft too.
            rows.push_str(" · esc to stop");
            if empty {
                rows.push_str(" · ↓ to manage");
            }
        } else if self.focus.is_none() && empty && self.mates.stopped.is_empty() {
            // A view shows no main Turn for Escape to interrupt (subagent-row-ends-120x40.json,
            // view-escape-busy-run-1 and stopped-interrupt-run-2).
            rows.push_str(if busy && !viewing {
                " · esc to interrupt"
            } else {
                " · ? for shortcuts"
            });
            if !self.managed && !self.view_off {
                rows.push_str(" · ← for agents");
            }
            rows.push_str(" · ↓ to manage");
        }
        let pointer = |index| {
            if self.focus == Some(index) {
                "❯"
            } else {
                " "
            }
        };
        let main = if viewing { glyphs().circle } else { "●" };
        rows.push_str(&format!("\n\n{} {main} main", pointer(0)));
        // Titles are cut for the widest status of the rows drawn, the word of a stopped or a
        // failed one left out of it, or for the row's own whole status where that is wider
        // (subagent-row-ends-120x40.json, two-rows-run-1 and two-rows-failed-run-1;
        // chunk-7efwbsvy.js, `slt` and `axe`).
        let statuses: Vec<(&tools::Background, String)> = (self.visible())
            .map(|task| (task, self.row_status(task)))
            .collect();
        let widest = (statuses.iter())
            .filter(|(task, _)| !self.decorations.contains_key(&task.task.id))
            .map(|(_, status)| wrap::cells(after_word(status)))
            .max()
            .unwrap_or(0);
        for (index, (task, status)) in statuses.into_iter().enumerate() {
            let agent = task.launched.as_ref()?;
            // A sub-agent given a name goes by it on its row, and reads `idle` once it ended
            // (subagent-row-ends-120x40.json, resume-named-run-1 and named-ended-run-1).
            let named = agent.name.as_ref();
            let mut kind = web_permission_text(named.unwrap_or(&agent.kind), false).into_owned();
            // Teammates' names are padded to the widest (team-in-process-120x40.json, t-names).
            if self.mates.lists(&task.task.id) {
                let pad = self.mates.name_width().saturating_sub(wrap::cells(&kind));
                kind.push_str(&" ".repeat(pad));
            }
            // Its latest progress summary takes the description's place, unless it has nothing to
            // draw (subagent-view-activity-120x40.json, the step returned; chunk-7efwbsvy.js,
            // `axe`). Both are Model text.
            let title = (self.summary(&task.task.id).map(printable::line))
                .filter(|summary| !summary.trim().is_empty())
                .unwrap_or_else(|| {
                    web_permission_text(&task.shell.description, false).into_owned()
                });
            let icon = if self.view.as_ref() == Some(&task.task.id) {
                "●"
            } else {
                glyphs().circle
            };
            if let Some(content) = self.decorations.get(&task.task.id) {
                let room = width.saturating_sub(subagent_line::MARGIN);
                rows.push_str(&format!(
                    "\n{} {icon} {}",
                    pointer(index + 1),
                    decoration(content, room)
                ));
                continue;
            }
            let mut left = format!("{} {icon} {kind}  ", pointer(index + 1));
            // A long title is cut before the status (`axe`), a cell apart.
            let taken = wrap::cells(&left) + widest.max(wrap::cells(&status)) + 2;
            left.push_str(&decoration(&title, width.saturating_sub(taken + 1)));
            let pad = width.saturating_sub(wrap::cells(&left) + wrap::cells(&status) + 2);
            rows.push_str(&format!("\n{left}{}{status}", " ".repeat(pad)));
        }
        Some(rows)
    }
}

/// A footer row's status without the word that says it ended early.
fn after_word(status: &str) -> &str {
    (["failed · ", "stopped · "].iter())
        .find_map(|word| status.strip_prefix(word))
        .unwrap_or(status)
}

/// The time of a footer row, followed by its count where it has one.
fn timed(elapsed: String, count: Option<String>) -> String {
    match count {
        Some(count) => format!("{elapsed} · {count}"),
        None => elapsed,
    }
}

fn launched_summaries(task: &tools::Background) -> Option<tools::agent::Summaries> {
    task.launched.as_ref()?.summaries.clone()
}

/// A row's decoration as one line of at most `room` cells: escape sequences and other controls
/// left out, cut with an ellipsis (fixtures/terminal/subagent-status-line-120x40.json `main`).
pub(super) fn decoration(content: &str, room: usize) -> String {
    let plain = printable::line(content.replace('\n', ""));
    if wrap::cells(&plain) <= room {
        return plain;
    }
    let mut left = room.saturating_sub(1);
    let mut cut: String = plain
        .graphemes(true)
        .take_while(|g| {
            let Some(n) = left.checked_sub(wrap::cells(g)) else {
                return false;
            };
            left = n;
            true
        })
        .collect();
    cut.push('…');
    cut
}

/// Says how to manage the background agents a Turn launched, whose rows end `transcript`, each named
/// by one of the `titles`: a run of more than one becomes one row that names them all. Rows that
/// the classic renderer has printed stay as they are there
/// (fixtures/background/classic-launches-120x40.json, classic-two).
pub(super) fn launches(titles: Vec<String>, transcript: &mut Entries) {
    let mut remaining = titles.len();
    let mut end = transcript.len();
    while remaining > 0 && end > 0 {
        let mut start = end;
        while start > 0 && end - start < remaining {
            match &mut transcript[start - 1] {
                Entry::Agent {
                    managed,
                    result: None,
                    ..
                } if !*managed => *managed = true,
                _ => break,
            }
            start -= 1;
        }
        let count = end - start;
        if count > 1 && transcript.printed() <= start {
            let mut rows = vec![format!(
                "● {count} background agents launched (↓ to manage)"
            )];
            for (index, title) in titles[remaining - count..remaining].iter().enumerate() {
                let branch = if index + 1 == count { "└" } else { "├" };
                rows.push(format!("   {branch} {title}"));
            }
            transcript.splice(start..end, [Entry::Rows(rows)]);
        }
        remaining -= count;
        end = start.saturating_sub(1);
    }
}

impl Conversation {
    /// The background agents `subagentStatusLine` reads, in launch order.
    pub(in super::super) fn agent_tasks(&self) -> &[AgentTask] {
        &self.agents.known
    }

    /// What `subagentStatusLine` reads as the label of `task`: its latest progress summary, or
    /// its description (chunk-7efwbsvy.js, `WHo`).
    pub(in super::super) fn agent_label(&self, task: &AgentTask) -> String {
        let summary = self.agents.summary(&task.id);
        summary.unwrap_or_else(|| task.description.clone())
    }

    /// What `subagentStatusLine` printed for each row, by Task id.
    pub(in super::super) fn decorate_agents(&mut self, decorations: &HashMap<String, String>) {
        if &self.agents.decorations != decorations {
            // An empty one hides its row.
            let on = self.agents.pointed_mate();
            self.agents.decorations = decorations.clone();
            self.agents.point(on);
        }
    }

    pub(in super::super) fn agent_view(&self) -> Option<&tools::Background> {
        let id = self.agents.view.as_ref()?;
        self.agents.visible().find(|a| &a.task.id == id)
    }

    /// Ctrl+C's stop, with no Turn running or while a stopped one still winds down. An observer
    /// goes on with the next digest (observer-120x40.json, exit-stay).
    pub(in super::super) fn stop_agents(&mut self, transcript: &mut Entries) -> bool {
        (!self.busy() || self.stopping()) && self.stop_all_agents(transcript, false)
    }

    /// The stop chord's stop, also while a Turn runs
    /// (fixtures/terminal/background-controls-120x40.json, busy-agent-*). That Turn holds Actions,
    /// so each agent is stopped through its own handle, and its worker leaves Actions, with no
    /// notification, once the Turn lets go. An observer at work is stopped for good
    /// (observer-120x40.json, chord).
    pub(in super::super) fn stop_agents_by_chord(&mut self, transcript: &mut Entries) -> bool {
        self.stop_all_agents(transcript, true)
    }

    fn stop_all_agents(&mut self, transcript: &mut Entries, for_good: bool) -> bool {
        // One that a message resumes now is stopped too.
        self.take_handed_agents();
        let observers = self.agents.stop_observers(for_good);
        if self.agents.active.is_empty() && self.agents.mates.is_empty() && !observers {
            return false;
        }
        let mates: Vec<String> = (self.agents.mates.rows.iter())
            .map(|task| task.task.id.clone())
            .collect();
        for id in mates {
            self.agents.stop_mate(&id);
        }
        let Some((shared, _)) = &self.actions else {
            return false;
        };
        let mut actions = shared.try_lock().ok();
        for agent in std::mem::take(&mut self.agents.active) {
            self.agents.stop_agent(actions.as_deref_mut(), agent);
        }
        self.agents.focus = None;
        self.agents.view = None;
        transcript.push(Entry::Row("∷ Background agents stopped".into()));
        true
    }

    /// Ctrl+C in an agent's view: the agent stops, or the row of one that does not run goes, and
    /// the view closes. The others run on (fixtures/background/draft-interrupt-120x40.json,
    /// viewedtwo-*-late). Whether a view was open.
    pub(in super::super) fn interrupt_viewed(&mut self) -> bool {
        let Some(id) = self.viewed_agent().map(str::to_owned) else {
            return false;
        };
        // One that a message resumes now is stopped too.
        self.take_handed_agents();
        self.stop_or_clear(&id);
        true
    }

    /// `x` on the row of the agent `id`, or Ctrl+C in its view, which closes: one that runs
    /// stops, any other's row goes.
    fn stop_or_clear(&mut self, id: &str) {
        let agents = &mut self.agents;
        let (at, on) = (agents.focus, agents.pointed());
        agents.view.take_if(|view| view == id);
        // A stopped teammate's row keeps the pointer; x again clears it
        // (team-in-process-120x40.json, t-kill).
        if agents.mates.member(id).is_some() {
            agents.stop_mate(id);
            return;
        }
        if agents.mates.clear(id) {
            // Nothing of it is left to stop.
        } else if agents.observers.rests(id) {
            // The row goes, and nothing more is told to it (x-ended).
            agents.end_observer(id);
        } else if agents.failed_elapsed.remove(id).is_some() {
            agents.finished.retain(|task| task.task.id != id);
            agents.known.retain(|task| task.id != id);
        } else if agents.stopped_at(id).is_some() {
            agents.stopped.retain(|(row, _)| row.task.id != id);
            agents.known.retain(|task| task.id != id);
        } else if !agents.finished.iter().any(|task| task.task.id == id) {
            self.stop_sub_agent(id);
            return;
        }
        // The pointer goes from the row to the one above, `main`'s for the first, while there is
        // one (subagent-row-ends-120x40.json, view-other-x-run-2 and two-clear-run-1).
        agents.focus = at;
        match on.as_deref() == Some(id) {
            true => agents.focus = at.and_then(|at| at.checked_sub(1)),
            false => agents.point(on),
        }
        agents.focus = agents.focus.filter(|_| agents.listed() > 0);
    }

    /// `x` on the row of the running sub-agent `id`: it stops, also while a Turn runs, its row
    /// stays, and the main conversation hears of it once no Turn runs
    /// (subagent-row-ends-120x40.json, stopped-run-2 and stopped-busy-run-2).
    fn stop_sub_agent(&mut self, id: &str) {
        let agents = &mut self.agents;
        if agents.observers.runs(id) {
            agents.end_observer(id);
            return;
        }
        let at = agents.active.iter().position(|task| task.task.id == id);
        let (Some(at), Some((shared, _))) = (at, &self.actions) else {
            return;
        };
        let on = agents.pointed();
        let agent = agents.active.remove(at);
        let mut actions = shared.try_lock().ok();
        if let Some(told) = agents.stop_agent(actions.as_deref_mut(), agent).cloned() {
            agents.untold.push(told);
        }
        agents.point(on);
    }

    pub(super) fn agent_input(&mut self, input: &Input, empty: bool) -> bool {
        let busy = self.busy();
        let agents = &mut self.agents;
        agents.returning = None;
        if !agents.takes_keys() {
            return false;
        }
        // A line typed in a teammate's view is submitted, for the composer to hand to it.
        let viewing = agents.view.as_ref();
        if *input == Input::Key(Key::Enter)
            && !empty
            && agents.focus.is_none()
            && viewing.is_some_and(|id| agents.mates.member(id).is_some())
        {
            return false;
        }
        // The agent on whose row `x` is a key: on the viewed one's own, on `main` and without a
        // pointer it is a letter for the composer (subagent-row-ends-120x40.json,
        // view-other-x-run-2 and view-stopped-run-1; teammate-view-tools-120x40.json,
        // mate-view-other-x-run-1 and mate-view-x-run-1).
        let other = (agents.pointed()).filter(|id| agents.view.as_ref() != Some(id));
        match input {
            Input::Key(Key::Esc)
                if agents.focus.is_none()
                    && agents.view.is_none()
                    && empty
                    && !busy
                    && agents.takes_escape() =>
            {
                agents.managed = true;
            }
            Input::Key(Key::Down) if empty => {
                let count = agents.listed();
                // The workflow runs' rows come after the last agent's.
                agents.focus = match agents.focus {
                    Some(at) if at >= count && self.workflows.select_next() => None,
                    at => Some(at.map_or(0, |at| (at + 1).min(count))),
                };
                agents.managed = true;
            }
            Input::Key(Key::Up) if agents.focus.is_some() => {
                agents.focus = agents.focus.and_then(|i| i.checked_sub(1));
            }
            // In a view too, the first Escape drops the pointer alone. The next one stops a
            // running sub-agent or interrupts a teammate's Turn, and the view stays, as it does
            // over a teammate at rest. It closes any other view (subagent-row-ends-120x40.json,
            // view-escape-run-1 and stopped-view-run-1; team-interrupt-120x40.json, t-escape).
            Input::Key(Key::Esc) if agents.focus.is_some() => agents.focus = None,
            Input::Key(Key::Esc) if agents.view.is_some() => match agents.viewed_running() {
                Some(id) => self.stop_sub_agent(&id),
                None => match self.viewed_teammate().map(|mate| mate.id.clone()) {
                    Some(id) => {
                        self.agents.mates.team.interrupt(&id);
                    }
                    None => self.agents.view = None,
                },
            },
            Input::Key(Key::Enter) if agents.focus.is_some() || agents.view.is_some() => {
                match agents.focus {
                    Some(0) if agents.view.is_some() => {
                        if !agents.viewing_failed() {
                            agents.focus = None;
                        }
                        agents.view = None;
                    }
                    Some(index) if index > 0 => {
                        let id = agents.visible().nth(index - 1).map(|a| a.task.id.clone());
                        agents.view.clone_from(&id);
                        // The row of a completed agent goes with its view.
                        agents.point(id);
                    }
                    _ => {}
                }
            }
            // Left does not leave the Session from here (agent-view-leaving-120x40.json, `listed`).
            Input::Key(Key::Left) if empty && (agents.view.is_some() || agents.focus.is_some()) => {
            }
            // The detailed transcript of a view leaves the list's pointer
            // (subagent-view-activity-120x40.json and teammate-view-tools-120x40.json).
            Input::Key(Key::CtrlO) if agents.view.is_some() => return false,
            Input::Key(Key::Char('x')) if other.is_some() => {
                if let Some(id) = other {
                    self.stop_or_clear(&id);
                }
            }
            _ => {
                agents.focus = None;
                return false;
            }
        }
        true
    }

    /// The team of the Session's Actions starts its teammates on `effects` at their calls, keeps
    /// what each says and does for its view, and asks the shell what a sub-agent asks it
    /// (ADR 0093).
    fn start_team(&mut self) {
        let (Some((shared, _)), Some(factory)) = (&self.actions, &self.agents.factory) else {
            return;
        };
        let team = shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .agents
            .team
            .clone();
        self.agents.mates = Mates::new(team);
        let factory = factory.clone();
        let ask = self.agents.send.clone();
        let (send, started) = mpsc::channel();
        self.agents.started_mates = Some(started);
        let preferences = self.preferences.clone();
        let root = self.places.as_ref().and_then(Places::root);
        let root = root.map(Path::to_owned);
        // No journal holds a teammate's conversation, so nothing else is kept of it. One that a
        // message starts again goes on in the view it had (fixtures/background/
        // team-lifecycle-120x40.json, t-resumed-view).
        let kept: Mutex<HashMap<String, Arc<Mutex<Said>>>> = Mutex::default();
        let keep = move |task: &tools::Background, outgoing: &Outgoing| {
            let mut kept = kept.lock().unwrap_or_else(|p| p.into_inner());
            let since = task.shell.started;
            let new = || {
                let said = Said::new(task, outgoing, &preferences, root.as_deref(), since);
                Arc::new(Mutex::new(said.of_a_teammate()))
            };
            let said = match kept.get(&task.task.id) {
                Some(said) => {
                    let mut earlier = said.lock().unwrap_or_else(|p| p.into_inner());
                    let counted = earlier.counted();
                    earlier.go_on_from(counted);
                    if let Some(agent) = &task.launched {
                        earlier.goes_on(agent, outgoing);
                    }
                    said.clone()
                }
                None => kept.entry(task.task.id.clone()).or_insert_with(new).clone(),
            };
            let _ = send.send((task.task.id.clone(), said.clone()));
            let follows = subagent_view::follows(&said);
            let watched: Box<dyn Transcript> = Box::new(Watched { said, kept: None });
            (watched, follows)
        };
        self.turns
            .start_teammates_at_launch(move || factory(), Box::new(keep), ask);
    }

    #[cfg(test)]
    pub(in super::super) fn agent_count(&self) -> usize {
        self.actions
            .as_ref()
            .unwrap()
            .0
            .lock()
            .unwrap()
            .agents
            .active()
            .count()
    }

    /// How many agents' conversations, or labels, are kept for their views and rows.
    #[cfg(test)]
    pub(in super::super) fn kept_agent_views(&self) -> usize {
        let agents = self.agents.said.len().max(self.agents.summaries.len());
        agents + self.agents.mates.said.len()
    }

    /// Before a Turn on `outgoing`: each sub-agent it launches has its chosen Model resolved as
    /// print mode's is, among the Session's Providers, on the Provider of the Turn's Model (spec
    /// f12-background-and-delegated-work R12). A Model of another Provider waits for the person's
    /// answer (ADR 0100), which a background Session has nobody to give, and is refused there in
    /// the shell's words. Without it the Model went out as named, and a Provider that does not
    /// serve it failed the sub-agent's first request (dogfood finding 2026-12-22 22:30: `sonnet`
    /// on OpenCode Go). No Turn holds the Actions here.
    pub(super) fn resolve_agent_models(&self, outgoing: &Outgoing) {
        let Some((shared, _)) = &self.actions else {
            return;
        };
        let person = !self.hosted && self.job.is_none();
        let models = (self.chat).agent_models(outgoing, selection::sub_agent_refused, person);
        let mut actions = match shared.try_lock() {
            Ok(actions) => actions,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        actions.resolve_subagent_models(models);
        actions.release_subagents(self.chat.elsewhere().clone());
    }

    /// The open question of a sub-agent that is to go to another Provider.
    pub(super) fn release_open(&self) -> Option<u64> {
        match &self.panel {
            Some(Panel::Switch(Switch {
                reason: SwitchReason::SubAgents(release),
                ..
            })) => Some(release.id),
            _ => None,
        }
    }

    /// Whether that question had not stood for a moment yet when the key read at `read` was
    /// pressed: the key was meant for something else, and does nothing (ADR 0100).
    pub(in super::super) fn release_unsettled(&self, read: Instant) -> bool {
        let settled = |(shown, at): (u64, Instant)| {
            self.release_open() == Some(shown) && read.saturating_duration_since(at) >= SETTLE
        };
        self.release_open().is_some() && !self.release_shown.is_some_and(settled)
    }

    /// Asks the question of a sub-agent that is to go to another Provider, once no other panel is
    /// open, the input read before it is handled and the person presses nothing, and closes it
    /// when no sub-agent waits for its answer anymore (ADR 0100). Whether the panel changed.
    pub(in super::super) fn poll_release(&mut self, now: Instant, input_pending: bool) -> bool {
        let asked = self.chat.elsewhere().question();
        let shown = self.release_open();
        if shown.is_some() && shown == asked.as_ref().map(|release| release.id) {
            return false;
        }
        if shown.is_some() {
            self.panel = None;
        }
        let pressing = |read| now.saturating_duration_since(read) < ONE_GO;
        let pressing = self.last_key.is_some_and(pressing) || self.typing.holds(now);
        if input_pending || self.panel.is_some() || pressing {
            return shown.is_some();
        }
        let Some(release) = asked else {
            return shown.is_some();
        };
        self.panel = Some(Panel::Switch(Switch {
            drawn: PromptFrame::Pending,
            target: release.to.model.clone(),
            reason: SwitchReason::SubAgents(release),
            line: String::new(),
            selector: String::new(),
            // What sends nothing has the focus.
            focus: 1,
        }));
        true
    }

    /// The background sub-agents launched from now on get `summaries`, when the shell has them
    /// (spec f12-background-and-delegated-work R22).
    pub(in super::super) fn summarize_agents(
        &mut self,
        summaries: Option<tools::agent::Summaries>,
    ) {
        if let Some((shared, _)) = &self.actions {
            let mut actions = shared.lock().unwrap_or_else(|p| p.into_inner());
            actions.set_progress_summaries(summaries);
        }
    }

    pub(in super::super) fn background_agents(
        &mut self,
        effects: impl Fn() -> Box<dyn Effects + Send> + Send + Sync + 'static,
    ) {
        let factory: AgentEffects = Arc::new(effects);
        // Each background agent starts at the call that launches it, beside the Turn, as the
        // comparator's does (fixtures/background/subagent-escape-120x40.json, run-1: its request
        // is answered while the main conversation's follow-up is held).
        let (hand, handed) = mpsc::channel();
        let effects = factory.clone();
        self.agents.resuming = (self.turns).hand_over_agents_at_launch(move || effects(), hand);
        self.agents.handed = Some(handed);
        let effects = factory.clone();
        self.agents.factory = Some(factory);
        self.start_team();
        self.start_observers(move || effects(), self.agents.send.clone());
    }

    /// What the shell keeps of each background agent it launches, its own sub-agents included:
    /// its conversation and its metadata beside the Session's transcript ([`agent_records`]).
    /// What cannot be written at its end is a notice.
    fn agent_keeper(&self) -> Option<Keep> {
        let path = self.journal.as_ref()?.lock().ok()?.transcript_path()?;
        let send = self.agents.send.clone();
        let records = agent_records::Records {
            folder: path.with_extension("").join("subagents"),
            cwd: self.places.as_ref()?.root()?.to_owned(),
            entrypoint: Entrypoint::Shell,
            mask: self.credential_mask().clone(),
            failed: Arc::new(move |id, why| {
                let _ = send.send((id.to_owned(), driver::Event::Notice(why)));
            }),
        };
        Some(records.keep())
    }

    /// Launches each background agent the running Turn handed over at its call, and each that
    /// another one's message resumed, on the `Outgoing` it came with: it runs from now on, beside
    /// the Turn, and the footer lists it. Reports whether it launched any.
    pub(super) fn take_handed_agents(&mut self) -> bool {
        let handed: Vec<_> = (self.agents.handed.iter())
            .flat_map(Receiver::try_iter)
            .collect();
        let took = !handed.is_empty();
        for Handed {
            child,
            cancel,
            outgoing,
        } in handed
        {
            self.launch_agent(child, cancel, &outgoing);
        }
        took
    }

    /// Launches each background agent handed over or still queued, as /subtask's fork is, on
    /// `outgoing`, then draws the launch rows of the agents launched since they were last drawn.
    pub(super) fn launch_agents(&mut self, outgoing: Arc<Outgoing>, transcript: &mut Entries) {
        self.take_handed_agents();
        let queued: Vec<_> = match (&self.actions, &self.agents.factory) {
            (Some((shared, _)), Some(factory)) => {
                let mut actions = shared.lock().unwrap_or_else(|p| p.into_inner());
                std::iter::from_fn(|| ChildRequest::next(&mut actions, || factory())).collect()
            }
            _ => Vec::new(),
        };
        for (child, cancel) in queued {
            self.launch_agent(child, cancel, &outgoing);
        }
        self.draw_launches(transcript);
    }

    /// Launches `child`, stopped by `cancel`, whose requests go out on `outgoing`: the footer lists
    /// it as running from now on. A message of the main conversation that resumes an agent outside
    /// a Turn launches it on the same `outgoing`; one of another agent resumes it on that one's.
    fn launch_agent(
        &mut self,
        child: ChildRequest<Box<dyn Effects + Send>>,
        cancel: tools::Cancel,
        outgoing: &Arc<Outgoing>,
    ) {
        let (Some((shared, _)), Some(factory)) = (&self.actions, self.agents.factory.clone())
        else {
            return;
        };
        let launcher = self.turns.launcher(shared, outgoing.clone());
        let keep = self.agent_keeper();
        // Its row comes before the teammates'.
        let on = self.agents.pointed();
        let task = child.task.clone();
        let id = task.task.id.clone();
        let journal = keep.as_ref().and_then(|keep| keep(&task, outgoing));
        // A sub-agent a message resumed has no launch row of its own.
        let launched = task.launched.as_ref();
        if launched.is_none_or(|agent| agent.resumer.is_none()) {
            self.agents.outgoing = Some(outgoing.clone());
        }
        let route = launched.map(|agent| outgoing.start_agent(&agent.turn));
        let own = launched.map(|agent| outgoing.for_agent(&agent.turn));
        let own = own.unwrap_or_else(|| outgoing.clone());
        let mut started = task.shell.started;
        if launched.is_some_and(|agent| agent.resumed.is_some()) {
            self.agents.runs_again(&id);
            started = Instant::now();
        } else if launched.is_some_and(|agent| agent.awaited.is_some()) {
            self.agents.awaited.push(id.clone());
        } else {
            let title = web_permission_text(&task.shell.description, false).into_owned();
            self.agents.launched.push(title);
        }
        let start = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        if let (Some(agent), Some(route)) = (&task.launched, &route) {
            let row = AgentTask {
                id: id.clone(),
                kind: agent.kind.clone(),
                status: "running",
                description: task.shell.description.clone(),
                start,
                model: Some(outgoing.told(route)),
                effort: route.effort.clone(),
                context_window: own.context_window(&route.model.id),
                tokens: 0,
            };
            match self.agents.known.iter_mut().find(|known| known.id == id) {
                Some(known) => *known = row,
                None => self.agents.known.push(row),
            }
        }
        // A run a message resumed has summaries of its own.
        match launched_summaries(&task) {
            Some(summaries) => self.agents.summaries.insert(id.clone(), summaries),
            None => self.agents.summaries.remove(&id),
        };
        let root = self.places.as_ref().and_then(Places::root);
        let mut said = Said::new(&task, outgoing, &self.preferences, root, started);
        self.agents.active.push(task);
        self.agents.point(on);
        self.agents.cancels.insert(id.clone(), cancel.clone());
        // Its own sub-agents' ends come back to it, and it waits for them
        // (nested-agents-120x40.json). The runs its messages start have rows of their own, and go
        // on without it (sub-agent-senders-120x40.json, t-sender-panel).
        let nesting = Nesting {
            effects: factory.clone(),
            main: None,
            resumed: self.agents.resuming.clone(),
            keep: keep.clone(),
            ask: Some(self.agents.send.clone()),
            asker: None,
        };
        let mut child = child
            .with_hooks(self.turn_hooks())
            .with_nesting(nesting)
            .with_label_writer(self.chat.label_writer(&own));
        // A resumed run counts what its earlier one did until a reply of its own
        // (subagent-row-ends-120x40.json, resume-called-run-1; chunk-7efwbsvy.js, `slt`).
        let earlier = match self.agents.said.get(&id) {
            Some(said) => Some(said.lock().unwrap_or_else(|p| p.into_inner()).counted()),
            None => self.agents.counted.remove(&id),
        };
        if let Some(earlier) = earlier {
            said.go_on_from(earlier);
        }
        let said = Arc::new(Mutex::new(said));
        self.agents.said.insert(id, said.clone());
        child = child.followed(subagent_view::follows(&said));
        child = child.with_transcript(Box::new(Watched {
            said,
            kept: journal,
        }));
        launcher.launch(child, self.agents.send.clone(), cancel);
    }

    /// Once the Turn that launched them has ended, or at /subtask: the rows of the background
    /// agents launched since they were last drawn say how to manage them, and a run of more than
    /// one becomes one row that names them all.
    pub(super) fn draw_launches(&mut self, transcript: &mut Entries) {
        self.agents.settle_awaited();
        launches(std::mem::take(&mut self.agents.launched), transcript);
    }

    /// Closes the question of a worker that is gone.
    fn withdraw_question(&mut self) {
        if self.agents.asking.take().is_some() && self.agents.deferred.take().is_none() {
            self.panel = None;
        }
    }

    /// Starts the agents of each workflow run on the Session's shared child runner, at most
    /// `limit` of a run's agents at once, each waiting at most `hold` for a sibling's reply;
    /// their questions come to the shell (F12 R66).
    pub(in super::super) fn workflow_agents(
        &mut self,
        effects: impl Fn() -> Box<dyn Effects + Send> + Send + Sync + 'static,
        limit: usize,
        hold: Duration,
    ) {
        let mask = self.credential_mask().clone();
        if let Some((actions, _)) = &self.actions {
            let mut actions = actions.lock().unwrap_or_else(|p| p.into_inner());
            actions.hold_workflow_agents_for(hold);
        }
        self.turns.start_workflow_agents(
            effects,
            limit,
            Arc::new(records::Disk),
            mask,
            Some(self.agents.send.clone()),
        );
    }

    /// Starts the sub-agents that messages resumed and no Turn's end started: one whose run
    /// ended with a message waiting, and one a stopped Turn's send resumed. Whether it did.
    pub(super) fn launch_resumed(&mut self, transcript: &mut Entries) -> bool {
        if self.running.is_some() {
            return false;
        }
        let (Some((shared, _)), Some(outgoing)) = (&self.actions, &self.agents.outgoing) else {
            return false;
        };
        let outgoing = outgoing.clone();
        {
            let Ok(mut actions) = shared.try_lock() else {
                return false;
            };
            if !actions.agents.has_resumed() {
                return false;
            }
            // What a stopped Turn launched is dropped here, as the next Turn would drop it.
            actions.agents.discard_launches();
        }
        self.launch_agents(outgoing, transcript);
        true
    }

    pub(super) fn poll_agents(&mut self, now: Instant, transcript: &mut Entries) -> bool {
        // The pointer stays on a teammate, whichever other row comes or goes.
        let mates = self.poll_mates(now, transcript);
        let went = self.agents.drop_stopped(now) || mates;
        let went = self.agents.refresh_observers(now) || went;
        let on = self.agents.pointed();
        let mut changed = self.agents.settle_awaited();
        let mut noted = Vec::new();
        if let Some((shared, _)) = self
            .actions
            .as_ref()
            .filter(|_| !self.agents.active.is_empty())
        {
            if let Ok(mut actions) = shared.try_lock() {
                noted = actions.noted();
                let runs = |task: &tools::Background| {
                    actions.agents.active().any(|a| a.task.id == task.task.id)
                };
                let (active, gone): (Vec<_>, Vec<_>) = self.agents.active.drain(..).partition(runs);
                self.agents.active = active;
                changed |= !gone.is_empty();
                let active = &self.agents.active;
                self.agents
                    .cancels
                    .retain(|id, _| active.iter().any(|a| &a.task.id == id));
                if changed {
                    // A stop removes a Task without queuing a notification.
                    let mut killed = Vec::new();
                    for task in &mut self.agents.known {
                        if task.status == "running"
                            && !self.agents.active.iter().any(|a| a.task.id == task.id)
                        {
                            task.ended(actions.pending_agent(&task.id));
                            killed.extend((task.status == "killed").then(|| task.id.clone()));
                        }
                    }
                    // The sub-agent whose message started a run took its end.
                    killed.retain(|id| !noted.iter().any(|told| told.ended.task.id == *id));
                    for task in gone {
                        if killed.contains(&task.task.id) {
                            // `x` in /tasks, or a TaskStop call.
                            let agent = task.launched.as_ref();
                            let by_person =
                                agent.is_some_and(|agent| agent.inbox.stopped_by_person());
                            self.agents.leave(task, by_person);
                        }
                    }
                }
            }
        }
        if changed {
            let mate = (on.as_ref()).is_some_and(|id| self.agents.mates.lists(id));
            if self.agents.view.is_none() && !mate {
                self.agents.focus = None;
            } else if on.is_some() {
                self.agents.point(on.clone());
                if self.agents.focus.is_none() {
                    self.agents.returning = on;
                }
            }
        }
        // The agent whose message started a run hears of its end, not the main conversation.
        for told in (noted.into_iter()).filter(|told| told.told == tools::Told::Ended) {
            let elapsed = told.ended.shell.started.elapsed();
            self.agents.finish(told.ended, elapsed);
        }
        // TaskStop or the stop chord may have removed a worker while its prompt was visible, and
        // a stopped run leaves its agent's question with nobody to answer it.
        let gone =
            (self.agents.asking.as_ref()).is_some_and(|id| match self.agents.asking_workflow {
                Some(_) => self.workflows.owner(id).is_none(),
                None => self.agents.asking_name().is_none() && !self.agents.observers.runs(id),
            });
        if gone {
            self.withdraw_question();
            changed = true;
        }
        changed |= self.launch_resumed(transcript);
        let calls = self.running.as_ref().map(|running| &running.calls);
        let shown = |id: &str| {
            let calls = calls.into_iter();
            let mut shown = calls.flat_map(|calls| calls.call.iter().chain(&calls.pending));
            shown.any(|call| call.id == id)
        };
        changed |= self.agents.tell_left(shown, transcript);
        if self.panel.is_some() || self.agents.deferred.is_some() {
            return changed || went;
        }
        while let Ok((id, event)) = self.agents.events.try_recv() {
            // A run that just launched is listed before its agents can ask.
            self.workflows.take_up();
            let Some(event) = Event::shown(event) else {
                continue;
            };
            if let Event::Notice(text) = event {
                transcript.push(Entry::Notice(text));
                changed = true;
                continue;
            }
            let workflow = self.workflows.owner(&id).map(str::to_owned);
            let listed = self.agents.active.iter().any(|task| task.task.id == id);
            let listed = listed || self.agents.observers.runs(&id);
            if workflow.is_none() && !listed && self.agents.mates.member(&id).is_none() {
                continue;
            }
            let asked = Some(match event {
                Event::Ask(call, question, reply) => {
                    if question.mode_revision != tools::judged(&self.judgement).mode_revision {
                        let _ = reply.send(Answer::Recheck);
                        continue;
                    }
                    self.agents.asking = Some(id);
                    self.agents.asking_workflow = workflow;
                    Panel::Permission(Box::new(Prompt {
                        file: from_root(call.file_path().unwrap_or_default(), self.places.as_ref()),
                        hunks: preview_hunks(&call, question.change.as_ref()),
                        mcp: None,
                        call,
                        search: None,
                        question,
                        focus: 0,
                        past: 0,
                        drawn: false,
                        description_expanded: false,
                        amend: [None, None],
                        workflow: None,
                        reply,
                    }))
                }
                Event::Collect(dialog) => Panel::Collect(Box::new(dialog)),
                Event::Plan(plan, reply) => {
                    Panel::Plan(PlanDialog::new(plan, self.places.as_ref(), reply))
                }
                _ => unreachable!(),
            });
            match self.typing.holds(now) {
                true => self.agents.deferred = asked,
                false => self.panel = asked,
            }
            return true;
        }
        changed || went
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fixtures/terminal/reopened-call-kinds-120x100.json, told: what a notification holds as
    /// entities reads as it was written, and the detailed transcript has a monitor's event under
    /// the monitor's name.
    #[test]
    fn a_notification_reads_as_the_row_of_what_it_tells() {
        use tools::monitor::{escape, event_summary};
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/reopened-call-kinds-120x100.json"
        ))
        .unwrap();
        let mut cases = fixture["cases"].as_array().unwrap().iter();
        let told = cases.find(|case| case["case"] == "told").unwrap();
        let recorded = |view: &str| -> Vec<&str> {
            let rows = told[view].as_array().unwrap().iter();
            rows.map(|row| row.as_str().unwrap())
                .skip_while(|row| !row.starts_with("● Monitor event: "))
                .take_while(|row| !row.is_empty())
                .collect()
        };
        let event = |said: &str| {
            let named = event_summary("watch <b> & c");
            let event = bash::event_notice("m1", &named, &escape(said));
            told_row(&bash::notification(&event)).unwrap()
        };
        let one = event("MON_1 & <x>");
        assert_eq!(one.transcript_rows(120, false, false), recorded("ended"));
        assert_eq!(one.transcript_rows(120, true, false), recorded("detail"));
        let two = event("MON_1\nMON_2");
        assert_eq!(
            two.transcript_rows(120, false, false),
            ["● Monitor event: MON_1 MON_2 · watch <b> & c"]
        );
        assert_eq!(
            two.transcript_rows(120, true, false),
            [recorded("detail")[0], "  MON_1", "  MON_2"]
        );
        let ended = |summary: &str, after: &str| {
            let (file, after) = (Path::new("a1.output"), [after.to_owned()]);
            let notice = bash::notice(bash::NOTICE, "a1", "", file, "completed", summary, &after);
            told_row(&bash::notification(&notice))
        };
        let took = "<usage><duration_ms>65000</duration_ms></usage>";
        let summary = "Agent \"Later &lt;task&gt; &amp; more\" finished";
        assert_eq!(
            ended(summary, took),
            Some(Entry::Wrapped(
                "● Agent \"Later <task> & more\" finished · 1m 5s".into()
            ))
        );
        assert_eq!(
            ended("Monitor \"m\" stream ended", "<event>last</event>"),
            Some(Entry::Wrapped("● Monitor \"m\" stream ended".into()))
        );
        assert_eq!(told_row("Monitor event: typed"), None);
    }

    #[test]
    fn a_decoration_holds_no_sequence_and_no_direction_mark() {
        let content = "\x1b[31mred\x1b[0m \x1b]0;title\x07t \u{202e}rlo a\x07b";
        assert_eq!(decoration(content, 40), "red t \u{fffd}rlo ab");
        assert_eq!(decoration(content, 6), "red t…");
    }

    /// A server names its tools: a control character in one stays visible in the row of its
    /// stopped call instead of reaching the terminal.
    #[test]
    fn a_stopped_calls_row_shows_the_controls_in_its_tools_name() {
        let Entry::Wrapped(row) = stop_row("Task \"peer/sl\u{1b}[2Jow\nx\" was stopped") else {
            panic!("a wrapped row");
        };
        assert_eq!(row, r#"● Task "peer/sl\u{1b}[2Jow\nx" was stopped"#);
    }

    /// A TaskStop during a Turn lists every task left, a moved call among them without a
    /// command, one that moved in that Turn too: none is counted as a command, the stopped call
    /// leaves the footer's.
    #[test]
    fn a_task_stop_keeps_moved_calls_apart_from_commands() {
        let task = |id: &str, command: &str| tools::RunningShell {
            id: id.into(),
            description: String::new(),
            command: command.into(),
            started: Instant::now(),
            moved_at_timeout: None,
            monitor: false,
        };
        let call = |id: &str| McpRow {
            id: id.into(),
            description: "peer/slow".into(),
            server_task: None,
            started: Instant::now(),
        };
        let mut panel = None;
        let mut footer = Vec::new();
        let mut calls = vec![call("kaaaaaaaa"), call("kbbbbbbbb")];
        let mut focus = true;
        let left = vec![
            task("b1", "sleep 40"),
            task("kbbbbbbbb", ""),
            task("kcccccccc", ""),
        ];
        stopped(&mut panel, &mut footer, &mut calls, &mut focus, left);
        let commands: Vec<_> = footer.iter().map(|task| task.id.as_str()).collect();
        assert_eq!(commands, ["b1"]);
        let calls: Vec<_> = calls.iter().map(|call| call.id.as_str()).collect();
        assert_eq!(calls, ["kbbbbbbbb"]);
        assert!(!focus);
    }
}
