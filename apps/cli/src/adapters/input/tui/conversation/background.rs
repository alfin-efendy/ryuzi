use super::super::glyphs::glyphs;
use super::super::subagent_line::{self, AgentTask};
use super::super::{background_panel, Input};
use super::*;
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

impl Conversation {
    // A Turn holds the Actions lock across Provider requests. Never wait on it from input.
    fn shells(&self) -> Option<Vec<tools::RunningShell>> {
        let (actions, _) = self.actions.as_ref()?;
        let actions = actions.try_lock().ok()?;
        // two-shells-120x40.json opens A from the second row after starting A then B.
        Some(actions.shells().rev().cloned().collect())
    }

    pub(super) fn snapshot_shells(&mut self) {
        if let Some(shells) = self.shells() {
            self.footer_shells = shells;
        }
    }

    pub(super) fn shells_changed(&mut self, transcript: &mut [Entry]) {
        self.snapshot_shells();
        shells_left(&self.footer_shells, &mut self.shell_focus, transcript);
    }

    pub(in super::super) fn ask_background_exit(&mut self) -> bool {
        if self.turn_running() || self.modal() {
            return false;
        }
        self.snapshot_shells();
        if self.footer_shells.is_empty() {
            return false;
        }
        self.panel = Some(Panel::BackgroundExit(
            super::super::background_exit::Dialog::open(&self.footer_shells),
        ));
        true
    }

    /// Whether a background agent runs: what `chat:killAgents` stops.
    pub(in super::super) fn agents_running(&self) -> bool {
        !self.agents.active.is_empty()
    }

    pub(in super::super) fn exit_confirmed(&self) -> bool {
        matches!(&self.panel, Some(Panel::BackgroundExit(dialog)) if dialog.confirmed)
    }

    pub(in super::super) fn show_tasks(&mut self, now: Instant) {
        let shells = self.shells().unwrap_or_else(|| self.footer_shells.clone());
        let agents = self
            .agents
            .active
            .iter()
            .chain(self.agents.finished.iter().rev());
        let panel = background_panel::Panel::open(shells).with_agents(
            agents.cloned().collect(),
            self.chat.model_id().unwrap_or_default(),
        );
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
        let focused = std::mem::take(&mut self.shell_focus);
        if !self.modal() && self.agent_input(input, empty) {
            return true;
        }
        if self.modal() || !empty || self.mode() != Mode::Default {
            return false;
        }
        match input {
            Input::Key(Key::Down) => {
                self.shell_focus = self.background_count().unwrap_or(self.footer_shells.len()) > 0;
                self.shell_focus
            }
            Input::Key(Key::Enter) if focused => {
                let shells = self.shells().unwrap_or_else(|| self.footer_shells.clone());
                if shells.is_empty() {
                    return false;
                }
                self.panel = Some(Panel::Background(background_panel::Panel::open(shells)));
                self.refresh_background(now);
                true
            }
            Input::Key(Key::Esc) if focused => true,
            _ => false,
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

    pub(super) fn background_key(&mut self, key: Key, transcript: &mut [Entry]) {
        let Some(Panel::Background(panel)) = &mut self.panel else {
            return;
        };
        match panel.key(key) {
            background_panel::Action::Stay => self.refresh_background(Instant::now()),
            background_panel::Action::Close => self.panel = None,
            background_panel::Action::Stop(id) => {
                let left = self.actions.as_ref().and_then(|(actions, _)| {
                    let mut actions = actions.try_lock().ok()?;
                    let ended = actions.agents.stop(&id).is_some() || actions.stop_shell(&id);
                    ended.then(|| actions.shells().cloned().collect())
                });
                if let Some(left) = left {
                    stopped(
                        &mut self.panel,
                        &mut self.footer_shells,
                        &mut self.shell_focus,
                        left,
                        transcript,
                    );
                }
            }
        }
    }
}

/// A background command was stopped, by the user in the background panel or by the Model's
/// TaskStop during a Turn: the background panel closes, the footer counts the commands `left`,
/// as the Actions list them, and with none left the completion rows lose their tail. A Turn
/// holds the Actions, so the stop's own list stands for them.
pub(super) fn stopped(
    panel: &mut Option<Panel>,
    footer: &mut Vec<tools::RunningShell>,
    focus: &mut bool,
    left: Vec<tools::RunningShell>,
    transcript: &mut [Entry],
) {
    if matches!(panel, Some(Panel::Background(_))) {
        *panel = None;
    }
    // two-shells-120x40.json opens A from the second row after starting A then B.
    *footer = left.into_iter().rev().collect();
    shells_left(footer, focus, transcript);
}

/// The footer's shells changed to `left`: its focus goes, and with none left the completion
/// rows lose their tail.
fn shells_left(left: &[tools::RunningShell], focus: &mut bool, transcript: &mut [Entry]) {
    *focus = false;
    if left.is_empty() {
        for entry in transcript.iter_mut().rev() {
            if let Entry::Row(row) = entry {
                if row.starts_with("✻ Worked for ") && row.ends_with(STILL_RUNNING) {
                    row.truncate(row.len() - STILL_RUNNING.len());
                }
            }
        }
    }
}

type AgentEffects = Box<dyn Fn() -> Box<dyn Effects + Send>>;

/// Each launch owns its provider interrupt, effects and inventory. Only the
/// main thread draws and answers questions, including between main Turns.
pub(super) struct Agents {
    factory: Option<AgentEffects>,
    pub(super) active: Vec<tools::Background>,
    pub(super) managed: bool,
    focus: Option<usize>,
    view: Option<String>,
    /// Each stopped row keeps the duration it showed at the stop, even while a Turn continues.
    stopped: Vec<(tools::Background, Duration)>,
    pub(super) finished: Vec<tools::Background>,
    // Failed agents remain selectable after their notification Turn. Freeze their
    // displayed duration when the notification arrives.
    failed_elapsed: HashMap<String, Duration>,
    send: Sender<(String, Event)>,
    events: Receiver<(String, Event)>,
    pub(super) asking: Option<String>,
    pub(super) deferred: Option<Panel>,
    /// Command input survives the removal of a row without retaining a copy of its prompt.
    known: Vec<AgentTask>,
    /// What `subagentStatusLine` printed for a row, by Task id.
    decorations: HashMap<String, String>,
    /// Each running agent's own stop handle, by Task id: a Turn holds Actions while it runs.
    cancels: HashMap<String, tools::Cancel>,
}

impl Default for Agents {
    fn default() -> Self {
        let (send, events) = mpsc::channel();
        Self {
            factory: None,
            active: Vec::new(),
            managed: false,
            focus: None,
            view: None,
            stopped: Vec::new(),
            finished: Vec::new(),
            failed_elapsed: HashMap::new(),
            send,
            events,
            asking: None,
            deferred: None,
            known: Vec::new(),
            decorations: HashMap::new(),
            cancels: HashMap::new(),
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
    pub(super) fn asking_name(&self) -> Option<&str> {
        let id = self.asking.as_ref()?;
        let task = self.active.iter().find(|a| a.task.id == *id)?;
        Some(&task.launched.as_ref()?.kind)
    }

    pub(super) fn enabled(&self) -> bool {
        self.factory.is_some()
    }

    pub(super) fn waiting(&self) -> Option<String> {
        let count = self.active.len();
        let noun = if count == 1 { "agent" } else { "agents" };
        (count > 0).then(|| format!("✻ Waiting for {count} background {noun} to finish"))
    }

    pub(super) fn finish(&mut self, task: tools::Background, elapsed: Duration) {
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
        self.finished.push(task);
    }

    pub(super) fn reset_finished(&mut self) {
        if self.viewing_failed() {
            self.view = None;
        }
        if !self.failed_elapsed.is_empty() {
            self.focus = None;
        }
        self.failed_elapsed.clear();
        self.finished.clear();
        self.known.clear();
    }

    fn viewing_failed(&self) -> bool {
        self.view
            .as_ref()
            .is_some_and(|id| self.failed_elapsed.contains_key(id))
    }

    fn selected(&self) -> Option<&tools::Background> {
        self.visible().nth(self.focus?.checked_sub(1)?)
    }

    fn visible(&self) -> impl Iterator<Item = &tools::Background> {
        self.active
            .iter()
            .chain(self.finished.iter().filter(|task| {
                self.view.as_ref() == Some(&task.task.id)
                    || self.failed_elapsed.contains_key(&task.task.id)
            }))
            .chain(self.stopped.iter().map(|(task, _)| task))
            // Empty content hides a row from both drawing and selection (Mg).
            .filter(|task| {
                !self
                    .decorations
                    .get(&task.task.id)
                    .is_some_and(String::is_empty)
            })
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
            Some(_) if viewing => "  ↑/↓ to select".into(),
            Some(_)
                if self
                    .selected()
                    .is_some_and(|task| self.failed_elapsed.contains_key(&task.task.id)) =>
            {
                "  enter to view · x to clear".into()
            }
            Some(_) => "  enter to view · x to stop".into(),
            None => mode.to_owned(),
        };
        if self.focus.is_none()
            && empty
            && (!viewing || self.viewing_failed())
            && self.stopped.is_empty()
            && (!busy || !self.failed_elapsed.is_empty())
        {
            rows.push_str(if busy {
                " · esc to interrupt"
            } else {
                " · ? for shortcuts"
            });
            if !self.managed {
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
        for (index, task) in self.visible().enumerate() {
            let agent = task.launched.as_ref()?;
            let kind = web_permission_text(&agent.kind, false);
            let title = web_permission_text(&task.shell.description, false);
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
            let status = match &agent.end {
                Some(Ok(report)) => {
                    let elapsed = duration(task.shell.started.elapsed());
                    format!("{elapsed} · ↑ {} tokens", report.tokens)
                }
                Some(Err(_)) if self.failed_elapsed.contains_key(&task.task.id) => {
                    format!("failed · {}", duration(self.failed_elapsed[&task.task.id]))
                }
                _ => match self
                    .stopped
                    .iter()
                    .find(|(row, _)| row.task.id == task.task.id)
                {
                    Some((_, elapsed)) => format!("stopped · {}", duration(*elapsed)),
                    None => duration(task.shell.started.elapsed()),
                },
            };
            let left = format!("{} {icon} {kind}  {title}", pointer(index + 1));
            let pad = width.saturating_sub(wrap::cells(&left) + wrap::cells(&status) + 2);
            rows.push_str(&format!("\n{left}{}{status}", " ".repeat(pad)));
        }
        Some(rows)
    }
}

/// A row's decoration as one line of at most `room` cells: escape sequences and other controls
/// left out, cut with an ellipsis (fixtures/terminal/subagent-status-line-120x40.json `main`).
fn decoration(content: &str, room: usize) -> String {
    let mut plain = String::new();
    let mut chars = content.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.next_if_eq(&'[').is_some() {
                while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
            }
        } else if !c.is_control() {
            plain.push(c);
        }
    }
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

impl Conversation {
    /// The background agents `subagentStatusLine` reads, in launch order.
    pub(in super::super) fn agent_tasks(&self) -> &[AgentTask] {
        &self.agents.known
    }

    /// What `subagentStatusLine` printed for each row, by Task id.
    pub(in super::super) fn decorate_agents(&mut self, decorations: &HashMap<String, String>) {
        if &self.agents.decorations != decorations {
            self.agents.decorations = decorations.clone();
        }
    }

    pub(in super::super) fn agent_view(&self) -> Option<&tools::Background> {
        let id = self.agents.view.as_ref()?;
        self.agents.visible().find(|a| &a.task.id == id)
    }

    pub(in super::super) fn stop_agents(&mut self, transcript: &mut Vec<Entry>) -> bool {
        !self.busy() && self.stop_agents_by_chord(transcript)
    }

    /// The stop chord's stop, also while a Turn runs
    /// (fixtures/terminal/background-controls-120x40.json, busy-agent-*). That Turn holds Actions,
    /// so each agent is stopped through its own handle, and its worker leaves Actions, with no
    /// notification, once the Turn lets go.
    pub(in super::super) fn stop_agents_by_chord(&mut self, transcript: &mut Vec<Entry>) -> bool {
        if self.agents.active.is_empty() {
            return false;
        }
        let Some((shared, _)) = &self.actions else {
            return false;
        };
        let mut actions = shared.try_lock().ok();
        for agent in self.agents.active.drain(..) {
            let id = agent.task.id.clone();
            let task = match &mut actions {
                Some(actions) => actions.agents.stop(&id),
                None => self.agents.cancels.get(&id).map(|cancel| {
                    cancel.stop();
                    agent
                }),
            };
            self.agents.cancels.remove(&id);
            if let Some(task) = task {
                if let Some(known) = self.agents.known.iter_mut().find(|t| t.id == id) {
                    known.status = "killed";
                }
                let elapsed = task.shell.started.elapsed();
                self.agents.stopped.push((task, elapsed));
            }
        }
        self.agents.focus = None;
        self.agents.view = None;
        transcript.push(Entry::Row("∷ Background agents stopped".into()));
        true
    }

    pub(super) fn agent_input(&mut self, input: &Input, empty: bool) -> bool {
        let busy = self.busy();
        let agents = &mut self.agents;
        if agents.active.is_empty() && agents.failed_elapsed.is_empty() && agents.view.is_none() {
            return false;
        }
        match input {
            Input::Key(Key::Esc)
                if agents.focus.is_none() && agents.view.is_none() && empty && !busy =>
            {
                agents.managed = true;
            }
            Input::Key(Key::Down) if empty => {
                let count = agents.visible().count();
                agents.focus = Some(agents.focus.map_or(0, |i| (i + 1).min(count)));
                agents.managed = true;
            }
            Input::Key(Key::Up) if agents.focus.is_some() => {
                agents.focus = agents.focus.and_then(|i| i.checked_sub(1));
            }
            Input::Key(Key::Esc) if agents.focus.is_some() || agents.view.is_some() => {
                if !agents.viewing_failed() {
                    agents.view = None;
                }
                agents.focus = None;
            }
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
                        agents.view = id;
                    }
                    _ => {}
                }
            }
            Input::Key(Key::Left) if agents.view.is_some() && empty => {}
            Input::Key(Key::Char('x')) if agents.focus.is_some_and(|i| i > 0) => {
                if let Some(id) = agents.selected().map(|task| task.task.id.clone()) {
                    if agents.failed_elapsed.remove(&id).is_some() {
                        agents.finished.retain(|task| task.task.id != id);
                        agents.known.retain(|task| task.id != id);
                    } else if let Some((shared, _)) = &self.actions {
                        if let Ok(mut actions) = shared.try_lock() {
                            actions.agents.stop(&id);
                        }
                    }
                }
                agents.focus = None;
                agents.view = None;
            }
            _ => {
                agents.focus = None;
                return false;
            }
        }
        true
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

    pub(in super::super) fn background_agents(
        &mut self,
        effects: impl Fn() -> Box<dyn Effects + Send> + 'static,
    ) {
        tools::judged(&self.judgement).background_agents = true;
        self.agents.factory = Some(Box::new(effects));
    }

    pub(super) fn launch_agents(&mut self, outgoing: Arc<Outgoing>, transcript: &mut Vec<Entry>) {
        let (Some((shared, _)), Some(factory)) = (&self.actions, &self.agents.factory) else {
            return;
        };
        let mut actions = shared.lock().unwrap_or_else(|p| p.into_inner());
        self.agents.stopped.clear();
        let mut titles = Vec::new();
        while let Some((mut worker, cancel)) = actions.next_agent(factory) {
            let task = actions.agents.active().last().unwrap().clone();
            let id = task.task.id.clone();
            let journal = self.journal.as_ref().and_then(|journal| {
                let path = journal.lock().ok()?.transcript_path()?;
                let folder = path.with_extension("").join("subagents");
                let cwd = self.places.as_ref()?.root()?.to_owned();
                let agent = task.launched.clone()?;
                let mask = self.credential_mask().clone();
                let model = outgoing.model().id;
                let meta = serde_json::json!({
                    "agentType": mask.redact(&agent.kind),
                    "isBuiltIn": agent.built_in,
                    "launchedWithDefaults": true,
                    "description": mask.redact(&task.shell.description),
                    "toolUseId": mask.redact(&task.call),
                    "spawnDepth": 1,
                    "requestShape": "background",
                    "requestNonInteractive": true,
                    "model": model,
                    "modelNotNamed": true,
                    "pickedEffortModel": model,
                    "finished": false,
                });
                Some((folder, cwd, agent, mask, meta))
            });
            titles.push(web_permission_text(&task.shell.description, false).into_owned());
            // The sub-agent starts now: Ryuzi launches it once the Turn that called it ends.
            let start = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            if let Some(agent) = &task.launched {
                self.agents.known.push(AgentTask {
                    id: id.clone(),
                    kind: agent.kind.clone(),
                    status: "running",
                    description: task.shell.description.clone(),
                    start,
                    model: Some(outgoing.model().id),
                    context_window: self.chat.context_window(),
                    tokens: 0,
                });
            }
            self.agents.active.push(task);
            self.agents.cancels.insert(id.clone(), cancel.clone());
            let parent = Arc::downgrade(shared);
            let send = self.agents.send.clone();
            let outgoing = outgoing.clone();
            let hooks = self.turn_hooks();
            thread::spawn(move || {
                let mut log = TurnLog::default();
                let mut metadata = None;
                let journal = journal
                    .map(|(folder, cwd, agent, mask, meta)| {
                        use crate::adapters::output::journal::{Entrypoint, Writer};
                        let path = folder.join(format!("agent-{id}.jsonl"));
                        let mut recorder = Recorder::new(Box::new(Writer::create(
                            path.clone(),
                            &cwd,
                            Entrypoint::Shell,
                        )));
                        recorder.protect(&mask);
                        recorder.prompt_message(
                            &[],
                            &Message::User(agent.prompt),
                            &outgoing.model(),
                            None,
                        )?;
                        let mut file = std::fs::File::create_new(path.with_extension("meta.json"))
                            .map_err(|e| e.to_string())?;
                        serde_json::to_writer(&mut file, &meta).map_err(|e| e.to_string())?;
                        metadata = Some((file, meta));
                        Ok::<_, String>(Arc::new(Mutex::new(recorder)))
                    })
                    .transpose();
                let end = worker.run_agent(
                    &cancel,
                    &mut |request, agent, interrupt| {
                        if let Err(why) = &journal {
                            return Err(TurnError::Failed(why.clone()));
                        }
                        outgoing.isolated(request, agent, &mut |_| {}, interrupt)
                    },
                    &mut |message, detail| {
                        log.append(
                            journal.as_ref().ok().and_then(Option::as_ref),
                            message,
                            detail,
                        )
                    },
                    &mut |call, question| {
                        let (reply, answer) = mpsc::channel();
                        let event = match question {
                            tools::Inquiry::Permission(q) => {
                                Event::Ask(call.clone(), q.clone(), reply)
                            }
                            tools::Inquiry::Collect(item) => {
                                Event::Collect(Dialog::new(item, reply))
                            }
                            tools::Inquiry::Plan(plan) => Event::Plan(plan.clone(), reply),
                        };
                        if send.send((id.clone(), event)).is_err() {
                            return Answer::No;
                        }
                        while !cancel.is_cancelled() {
                            match answer.recv_timeout(Duration::from_millis(50)) {
                                Ok(answer) => return answer,
                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                                Err(mpsc::RecvTimeoutError::Timeout) => {}
                            }
                        }
                        Answer::No
                    },
                    &mut |call, mode, child| {
                        hooks
                            .as_ref()?
                            .before(call, mode, child, cancel.hooks(), &mut |text| {
                                let _ = send.send((id.clone(), Event::Notice(text)));
                            })
                    },
                );
                if let Some((mut file, mut meta)) = metadata {
                    use std::io::Seek;
                    if cancel.is_cancelled() {
                        meta.as_object_mut().unwrap().remove("finished");
                        meta["stoppedByUser"] = true.into();
                    } else {
                        meta["finished"] = true.into();
                    }
                    let result = file.rewind().and_then(|_| {
                        serde_json::to_writer(&mut file, &meta)?;
                        let size = file.stream_position()?;
                        file.set_len(size)
                    });
                    if let Err(error) = result {
                        let _ = send.send((id.clone(), Event::Notice(error.to_string())));
                    }
                }
                drop(worker);
                if let Some(parent) = parent.upgrade() {
                    parent
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        // A stopped agent ends with no notification, as when its stop removed it.
                        .finish_agent(&id, end.filter(|_| !cancel.is_cancelled()));
                }
            });
        }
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
            if count > 1 {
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

    pub(super) fn poll_agents(&mut self, transcript: &mut Vec<Entry>) -> bool {
        let mut changed = false;
        if let Some((shared, _)) = self
            .actions
            .as_ref()
            .filter(|_| !self.agents.active.is_empty())
        {
            if let Ok(actions) = shared.try_lock() {
                let count = self.agents.active.len();
                self.agents
                    .active
                    .retain(|task| actions.agents.active().any(|a| a.task.id == task.task.id));
                changed = count != self.agents.active.len();
                let active = &self.agents.active;
                self.agents
                    .cancels
                    .retain(|id, _| active.iter().any(|a| &a.task.id == id));
                if changed {
                    // A stop removes a Task without queuing a notification.
                    for task in &mut self.agents.known {
                        if task.status == "running"
                            && !self.agents.active.iter().any(|a| a.task.id == task.id)
                        {
                            task.ended(actions.pending_agent(&task.id));
                        }
                    }
                }
            }
        }
        if changed {
            if self.agents.view.is_none() {
                self.agents.focus = None;
            }
            // TaskStop may have removed a worker while its prompt was visible.
            if self.agents.asking.is_some() && self.agents.asking_name().is_none() {
                self.agents.asking = None;
                if self.agents.deferred.take().is_none() {
                    self.panel = None;
                }
            }
        }
        if self.panel.is_some() {
            return changed;
        }
        while let Ok((id, event)) = self.agents.events.try_recv() {
            if let Event::Notice(text) = event {
                transcript.push(Entry::Notice(text));
                changed = true;
                continue;
            }
            if !self.agents.active.iter().any(|task| task.task.id == id) {
                continue;
            }
            self.panel = Some(match event {
                Event::Ask(call, question, reply) => {
                    if question.mode_revision != tools::judged(&self.judgement).mode_revision {
                        let _ = reply.send(Answer::Recheck);
                        continue;
                    }
                    self.agents.asking = Some(id);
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
                        reply,
                    }))
                }
                Event::Collect(dialog) => Panel::Collect(Box::new(dialog)),
                Event::Plan(plan, reply) => {
                    Panel::Plan(PlanDialog::new(plan, self.places.as_ref(), reply))
                }
                _ => unreachable!(),
            });
            return true;
        }
        changed
    }
}
