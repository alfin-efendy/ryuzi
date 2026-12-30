use super::workflow_browser::{Act, Opened};
use super::*;
use crate::adapters::output::workflows::{self, Saving};
use crate::application::workflow::scripts::slug;

/// What the hint of a background sub-agent's question goes on with (agent-modes-120x40.json,
/// bg-default-none-esc).
const STOPS_AGENTS: &str = " · ctrl+x ctrl+k twice to stop background agents";

impl Conversation {
    /// The open panel's rows on a screen `width` columns wide and 40 rows high, the tests' screen.
    #[cfg(test)]
    pub fn panel(&self, width: usize) -> Option<Vec<String>> {
        self.panel_at(width, 40)
    }

    /// The open panel's rows on a screen `width` columns wide and `height` rows high, from the
    /// top rule down.
    #[cfg(test)]
    pub fn panel_at(&self, width: usize, height: usize) -> Option<Vec<String>> {
        self.panel_rows(width, height, false, &mut None)
    }

    /// What the open panel's rows say as it was given, before it was wrapped or cut to the
    /// screen: a call's input, a question, a plan or a sign-in address, and nothing for a panel
    /// that shows no such text. None without a panel.
    pub(in super::super) fn panel_text(&self) -> Option<String> {
        fn strings(value: &serde_json::Value, text: &mut Vec<String>) {
            match value {
                serde_json::Value::String(line) => text.push(line.clone()),
                serde_json::Value::Array(items) => items.iter().for_each(|v| strings(v, text)),
                serde_json::Value::Object(items) => items.values().for_each(|v| strings(v, text)),
                _ => {}
            }
        }
        let mut text = Vec::new();
        match self.panel.as_ref()? {
            Panel::Permission(prompt) => {
                prompt
                    .call
                    .input
                    .values()
                    .for_each(|v| strings(v, &mut text));
            }
            Panel::Collect(dialog) => text.extend(dialog.texts()),
            Panel::Plan(dialog) => text.extend(dialog.text().map(str::to_owned)),
            Panel::Connect(panel) => text.extend(panel.address().map(str::to_owned)),
            _ => {}
        }
        Some(text.join("\n"))
    }

    /// These lists normally clip around the selection. Paging moves the
    /// viewport independently, without changing the selected action.
    pub(in super::super) fn list_rows(&self, width: usize, classic: bool) -> Option<Vec<String>> {
        let height = usize::MAX;
        Some(match self.panel.as_ref()? {
            Panel::Connect(panel) => panel.rows(width, height),
            Panel::Accounts(panel) => panel.rows(width, height),
            Panel::ModelPicker(panel) => panel.rows(width, height, classic || self.picker.by_key),
            Panel::Skills(panel) => panel.rows(width, height),
            Panel::Hooks(panel) => panel.rows(width, height),
            Panel::Plugins(panel) => panel.rows(width, height),
            Panel::Help(panel) => panel.rows(width, height),
            _ => return None,
        })
    }

    /// Scroll boxes constrain a selection horizontally, unlike their tabs
    /// and the full-width question and permission dialogs (screen-selection-120x40).
    pub(in super::super) fn selection_inset(
        &self,
        row: usize,
        column: usize,
        width: usize,
        height: usize,
    ) -> usize {
        if matches!(self.panel, Some(Panel::Help(_) | Panel::Status { .. }))
            && (3..height.saturating_sub(2)).contains(&row)
            && (2..width.saturating_sub(2)).contains(&column)
        {
            2
        } else {
            0
        }
    }

    pub fn panel_rows<'a>(
        &'a self,
        width: usize,
        height: usize,
        classic: bool,
        plan: &mut Option<super::super::plan::Layout<'a>>,
    ) -> Option<Vec<String>> {
        match self.panel.as_ref()? {
            Panel::Background(panel) => Some(panel.rows(width)),
            Panel::BackgroundExit(dialog) => Some(dialog.rows(width, height)),
            Panel::WorktreeExit(dialog) => Some(dialog.rows(width)),
            Panel::Offer(offer) => Some(offer.rows(width)),
            Panel::PeerReview(review) => Some(review.rows(width, height)),
            Panel::Status {
                picker: Some(picker),
                plans,
                ..
            } => {
                let mut rows = picker.rows(plans, width);
                rows.resize(rows.len().max(height.saturating_sub(2)), String::new());
                Some(rows)
            }
            Panel::Status { panel, plans, .. } => {
                let mut rows = Vec::new();
                let mut action = None;
                if panel.tab == Tab::Usage && !plans.is_empty() {
                    rows = plan_rows(plans, width);
                    if !plans.iter().any(|p| p.redeeming) && self.redemption.is_none() {
                        if plans.iter().any(|p| !p.account.choices.is_empty()) {
                            action = Some("r to redeem a reset credit");
                        } else if plans.iter().all(|p| p.pending.is_none()) {
                            action = Some("r to refresh");
                        }
                    }
                }
                Some(panel.rows(width, height, rows, action))
            }
            Panel::Rewind(picker) => Some(picker.rows(&self.points, width)),
            Panel::Memory(browser) => Some(browser.rows(&self.memory.files, width, height)),
            Panel::Help(panel) => Some(panel.rows(width, height)),
            Panel::Powerup(panel) => Some(panel.rows(width)),
            Panel::Plugins(panel) => Some(panel.rows(width, height)),
            Panel::Hooks(panel) => Some(panel.rows(width, height)),
            Panel::Workflows(panel) => {
                let runs = self.workflows.seen();
                let model = self.chat.model_id().unwrap_or_default();
                Some(panel.rows(&runs, model, width, height))
            }
            Panel::Backgrounding(handoff) => Some(handoff.rows(width, self.reduced_motion)),
            Panel::Mcp(panel) => Some(panel.rows(width, height)),
            Panel::Accounts(panel) => Some(panel.rows(width, height)),
            Panel::Skills(panel) => Some(panel.rows(width, height)),
            Panel::ModelPicker(picker) => {
                Some(picker.rows(width, height, classic || self.picker.by_key))
            }
            Panel::Effort(panel) => Some(panel.rows(width)),
            Panel::ScrollSpeed(dialog) => Some(dialog.rows(width, height)),
            Panel::Theme(picker) => Some(
                picker
                    .rows(width, self.colours().panel_palette(), self.theme.syntax())
                    .0,
            ),
            Panel::Transfer {
                destination,
                confirm,
                ..
            } => Some(vec![
                "─".repeat(width),
                format!(" Send conversation history to {destination}?"),
                format!(" {} Yes", if *confirm { "❯" } else { " " }),
                format!(" {} No", if *confirm { " " } else { "❯" }),
                " Enter to select · Esc to cancel".into(),
            ]),
            Panel::Account {
                provider,
                label,
                confirm,
                ..
            } => Some(vec![
                "─".repeat(width),
                format!(" Send conversation history to {provider} account {label}?"),
                format!(" {} Yes", if *confirm { "❯" } else { " " }),
                format!(" {} No", if *confirm { " " } else { "❯" }),
                " Enter to select · Esc to cancel".into(),
            ]),
            Panel::Permission(prompt) => {
                let from = self.agents.asking_from().or_else(|| {
                    let judged = tools::judged(&self.judgement);
                    judged
                        .active_agent
                        .as_ref()
                        .map(|name| format!("from the {name} agent"))
                });
                let options = &mut Options::default();
                let mut rows =
                    permission_rows_from(prompt, width, height, from.as_deref(), options);
                // The way out of a sub-agent that asks again after each No.
                if self.agents.asks_in_background() {
                    if let Some(hint) = rows.pop_if(|row| row.starts_with(" Esc to cancel")) {
                        rows.extend(wrap::hard(&format!("{hint}{STOPS_AGENTS}"), width));
                    }
                }
                Some(rows)
            }
            Panel::Collect(dialog) => Some(dialog.rows_in(
                width,
                tools::judged(&self.judgement).plan_path(),
                (!classic).then_some(height / 2),
                &mut Options::default(),
            )),
            Panel::Plan(dialog) => {
                let (rows, layout) = dialog.layout(width, height);
                *plan = Some(layout);
                Some(rows)
            }
            Panel::Switch(switch) => Some(switch_rows(switch, width, &mut Options::default())),
            Panel::Connect(panel) => Some(panel.rows(width, height)),
            Panel::Key { name, secret, .. } => Some(key_rows(name, secret, width)),
            Panel::Permissions { panel, .. } => Some(panel.rows(width, self.host())),
            Panel::AddDir { dialog, .. } => Some(dialog.rows(width)),
        }
    }

    /// The cells the open panel draws in a style of the theme: the theme picker's.
    pub fn panel_styles(&self, width: usize) -> Vec<super::super::theme::Span> {
        match &self.panel {
            Some(Panel::Theme(picker)) => {
                picker
                    .rows(width, self.colours().panel_palette(), self.theme.syntax())
                    .1
            }
            _ => Vec::new(),
        }
    }

    /// The cells the open panel draws in inverse video, as its row from the panel's first, its
    /// first column and their number, for example the active tab of /help.
    pub fn panel_inverse(&self, width: usize) -> Option<(usize, usize, usize)> {
        match self.panel.as_ref()? {
            Panel::Status {
                panel,
                picker: None,
                ..
            } => Some(panel.inverse()),
            Panel::Permissions { panel, .. } => panel.inverse(),
            Panel::Plugins(panel) => Some(panel.inverse(width)),
            Panel::Help(panel) => Some(panel.inverse()),
            Panel::Collect(dialog) => {
                dialog.chip_inverse(tools::judged(&self.judgement).plan_path().is_some())
            }
            _ => None,
        }
    }

    pub fn help_open(&self) -> bool {
        matches!(self.panel, Some(Panel::Help(_)))
    }

    pub fn powerup_open(&self) -> bool {
        matches!(self.panel, Some(Panel::Powerup(_)))
    }

    /// The contexts the open /powerup panel reads its keys from.
    pub fn powerup_contexts(&self) -> Option<&'static [super::super::keybindings::Context]> {
        match &self.panel {
            Some(Panel::Powerup(panel)) => Some(panel.contexts()),
            _ => None,
        }
    }

    /// The open /powerup panel.
    pub fn powerup(&mut self) -> Option<&mut super::super::powerup::Panel> {
        match &mut self.panel {
            Some(Panel::Powerup(panel)) => Some(panel),
            _ => None,
        }
    }

    /// Runs `action`, bound to a key, in the open /powerup panel when the panel runs it: closing
    /// the list leaves the notice its Esc leaves. False when no panel runs it.
    pub fn powerup_action(&mut self, action: &str, transcript: &mut Entries) -> bool {
        let Some(Panel::Powerup(panel)) = &mut self.panel else {
            return false;
        };
        if !panel.handles(action) {
            return false;
        }
        match panel.act(action) {
            Ok(false) => (),
            result => {
                self.panel = None;
                let message = match result {
                    Ok(_) => "Power-ups closed".into(),
                    Err(error) => error.to_string(),
                };
                self.context_notice("/powerup".into(), message, transcript);
            }
        }
        true
    }

    pub fn show_powerup(&mut self) {
        let mut models = Vec::new();
        if let Some(active) = self.chat.active() {
            let catalog = self
                .chat
                .catalogs()
                .iter()
                .find(|(id, _)| id == &active.provider);
            let ids = catalog
                .into_iter()
                .flat_map(|(_, catalog)| catalog.models.iter().flatten().chain(&catalog.default));
            for id in ids.chain([&active.id]) {
                if !id.is_empty()
                    && !id.contains('@')
                    && !id.chars().any(char::is_control)
                    && self.credential_mask().redact(id) == *id
                    && !models.contains(id)
                {
                    models.push(id.clone());
                }
            }
        }
        self.panel = Some(Panel::Powerup(super::super::powerup::Panel::new(
            self.powerup_start,
            models,
        )));
    }

    pub fn show_help(&mut self, panel: super::super::help::Panel) {
        self.panel = Some(Panel::Help(panel));
    }

    pub fn show_hooks(&mut self, panel: hooks_panel::Panel) {
        self.panel = Some(Panel::Hooks(panel));
    }

    /// /workflows: opens the panel of the Session's workflow runs, those this process launched
    /// and those whose snapshots the Session's folder holds.
    pub fn show_workflows(&mut self) {
        self.workflows.take_up();
        // The Session's folder stands beside its journal. The Actions are not asked: a running
        // Turn holds them.
        let folder = (self.journal.as_ref().and_then(transcript_path))
            .map(|journal| journal.with_extension("").join("workflows"));
        let runs = self.workflows.seen();
        let mut panel = super::workflow_browser::Browser::open(&runs, folder.as_deref());
        if self.busy() {
            panel.way = Opened::MidTurn;
        }
        panel.still = self.reduced_motion;
        self.panel = Some(Panel::Workflows(panel));
    }

    /// Opens /workflows on the view of the run `id`, as Enter on its row under the composer does.
    pub(super) fn show_workflow(&mut self, id: &str) {
        self.show_workflows();
        if let Some(Panel::Workflows(panel)) = &mut self.panel {
            panel.view(id);
        }
    }

    /// Brings an open /workflows panel up to the runs, and to the notifications that wait for it
    /// to close ([`Conversation::notify`]; fixtures/background/workflow-browser-120x40.json,
    /// wb-w-live). Whether it changed.
    pub(super) fn follow_workflows(&mut self) -> bool {
        let Some(Panel::Workflows(panel)) = &mut self.panel else {
            return false;
        };
        // While a Turn runs, the notifications wait for it and not for the panel
        // (chunk-7efwbsvy.js `jF`). A sub-agent that holds the Actions for a moment changes
        // nothing.
        let waiting = match &self.actions {
            Some((actions, _)) if self.running.is_none() => match actions.try_lock() {
                Ok(mut actions) => actions.waiting_notifications(),
                Err(_) => panel.waiting,
            },
            _ => 0,
        };
        let changed = panel.follow(&self.workflows.seen(), waiting);
        self.refresh_run_agent() || changed
    }

    pub(super) fn workflows_followed(&self) -> bool {
        matches!(self.panel, Some(Panel::Workflows(_))) && self.workflows.pending() > 0
    }

    /// Takes `key` in the /workflows panel, and does what it asks on a run
    /// (fixtures/background/workflow-panel-actions-120x40.json) or on one of its agents
    /// (workflow-panel-agents-120x40.json).
    pub(super) fn workflows_key(&mut self, key: Key, transcript: &mut Entries) {
        let runs = self.workflows.seen();
        let Some(Panel::Workflows(panel)) = &mut self.panel else {
            return;
        };
        let told = match panel.key(key, &runs) {
            Act::Stay => None,
            Act::Close => {
                self.close_workflows(None, transcript);
                None
            }
            Act::Stop(id) => self.workflows.stop(&id),
            Act::Pause(id) => self.workflows.pause(&id),
            Act::Resume(id) => {
                self.resume_workflow(&id, transcript);
                None
            }
            Act::Restart(id, agent) => {
                self.workflows.restart_agent(&id, &agent);
                None
            }
            Act::Skip(id, agent) => {
                self.workflows.skip_agent(&id, &agent);
                None
            }
            Act::Save(saving) => {
                self.save_workflow(&saving, transcript);
                None
            }
        };
        if let Some(told) = told {
            self.stopped(told);
        }
        self.refresh_run_agent();
    }

    /// Closes the /workflows panel. Gives how it was opened.
    fn leave_workflows(&mut self) -> Opened {
        match self.panel.take() {
            Some(Panel::Workflows(panel)) => panel.way,
            _ => Opened::default(),
        }
    }

    /// Closes the /workflows panel, which leaves `said`: under its command, in a row of its own
    /// where a run's row opened it, or as a notice ([`Opened`]). The Model is not told of that row.
    fn close_workflows(&mut self, said: Option<String>, transcript: &mut Entries) {
        match (self.leave_workflows(), said) {
            (Opened::Typed, Some(said)) => {
                self.context_notice("/workflows".into(), said, transcript);
            }
            (Opened::Row, Some(said)) if !self.busy() => {
                transcript.push(Entry::Wrapped(format!("∷ {said}")));
            }
            (_, Some(said)) => self.workflows_notice(said),
            (Opened::MidTurn, None) => {
                self.workflows_notice("Dynamic workflows dialog dismissed".into());
            }
            (_, None) => {}
        }
    }

    fn workflows_notice(&mut self, said: String) {
        let until = Instant::now() + super::workflow_browser::DISMISSED;
        self.workflows.notice = Some((said, until));
    }

    /// Resumes the paused run `id`: the panel closes, and a Turn asks the Model for the call that
    /// does. While a Turn runs that one waits for its end. The panel of /workflows typed with no
    /// Turn running shows the call; from any other, and during a Turn, only a notice says so.
    fn resume_workflow(&mut self, id: &str, transcript: &mut Entries) {
        let Some(resume) = self.workflows.resume(id) else {
            return;
        };
        let typed = self.leave_workflows() == Opened::Typed;
        self.workflows.resuming.push(resume.prompt);
        if typed && !self.busy() {
            let said = format!(
                "Resume the paused workflow by calling: {} — agent() calls return cached results \
                 up to the first one that failed, no longer matches or never started.",
                resume.call
            );
            self.context_notice("/workflows".into(), said, transcript);
        } else {
            self.workflows_notice("Workflow resume queued".into());
        }
        self.send_resumes(Instant::now(), transcript);
    }

    /// Asks the Model to resume the runs the person resumed, once no Turn runs and no panel is
    /// open. Whether there were any.
    pub(super) fn send_resumes(&mut self, now: Instant, transcript: &mut Entries) -> bool {
        if self.workflows.resuming.is_empty() || self.busy() || self.panel.is_some() {
            return false;
        }
        let prompts = std::mem::take(&mut self.workflows.resuming);
        let hooks = self.turn_hooks();
        self.send_unprompted(prompts, transcript.len(), hooks, now);
        self.show_stop_rows(transcript);
        true
    }

    /// Saves a run's script as a workflow of its own. The form stays open where that failed.
    fn save_workflow(&mut self, saving: &Saving, transcript: &mut Entries) {
        let root = self.places.as_ref().and_then(Places::root);
        match workflows::save(root.unwrap_or_else(|| ".".as_ref()), saving) {
            Ok(path) => {
                self.workflow_saved = true;
                let name = slug(&saving.name);
                let said = format!(
                    "Saved workflow to {}. Run it as /{name} or Workflow({{name: \"{name}\"}}) in \
                     future sessions.",
                    path.display()
                );
                self.close_workflows(Some(said), transcript);
            }
            Err(why) => {
                if let Some(Panel::Workflows(panel)) = &mut self.panel {
                    panel.unsaved(why);
                }
            }
        }
    }

    pub fn show_mcp(&mut self, workspace: &std::path::Path) {
        self.panel = Some(Panel::Mcp(mcp_panel::Panel::open(
            &self.started_servers,
            workspace,
            self.mcp_state.clone(),
        )));
    }

    pub fn show_status(&mut self, snapshot: status::Snapshot) {
        self.open_status(snapshot, Tab::Status, Vec::new(), false);
    }

    pub fn show_usage(&mut self, snapshot: status::Snapshot, effort_notice: bool) {
        self.open_status(
            snapshot,
            Tab::Usage,
            Self::plan_usage(&self.chat),
            self.turn_running() || !effort_notice,
        );
    }

    pub(super) fn open_status(
        &mut self,
        snapshot: status::Snapshot,
        tab: Tab,
        plans: Vec<PlanUsage>,
        notify_on_close: bool,
    ) {
        self.panel = Some(Panel::Status {
            panel: Box::new(status::Panel::new(snapshot, tab)),
            plans,
            picker: None,
            first_frame: (tab != Tab::Usage).then_some(0),
            notify_on_close,
        });
    }

    /// The `/status` snapshot for the Session, its active route and its saved configuration.
    pub fn status_snapshot(
        &self,
        workspace: &std::path::Path,
        session: &str,
        data_dir: Option<&std::path::Path>,
        now: Instant,
    ) -> super::super::status::Snapshot {
        let active = self.chat.active();
        let credential =
            active.and_then(|model| self.chat.credential(&model.provider).ok().flatten());
        let api_key = match credential.as_ref() {
            Some((_, Source::Environment(variable))) if variable != "public" => {
                Some(variable.clone())
            }
            _ => self.chat.providers().iter().find_map(|(provider, _)| {
                match self.chat.credential(provider) {
                    Ok(Some((_, Source::Environment(variable)))) if variable != "public" => {
                        Some(variable)
                    }
                    _ => None,
                }
            }),
        };
        let provider_account = active.map(|model| {
            let name = self
                .chat
                .name(&model.provider)
                .unwrap_or(&model.provider)
                .to_owned();
            match &credential {
                Some((credential, source)) => {
                    let label = self.status_account_label(&model.provider, credential, source);
                    format!(
                        "{name} / {label} · {}",
                        status_account_kind(&model.provider, credential)
                    )
                }
                None => format!("{name} / Not signed in"),
            }
        });
        let combo = self
            .chat
            .active_combo()
            .map(|(name, strategy)| format!("{name} · {strategy}"));
        let model = if combo.is_some() {
            None
        } else {
            self.chat.model_id().map(|id| {
                let effort = active
                    .and_then(|model| self.effort.level(&model.provider, &model.id).ok().flatten());
                match effort {
                    Some(level) => format!("{id} · {} effort", status_effort_label(&level)),
                    None => id.to_owned(),
                }
            })
        };
        let mut warnings = Vec::new();
        if let Some(error) = &self.launch_error {
            warnings.push(error.clone());
        }
        if self.go_reconnect_required() {
            warnings.push(crate::adapters::output::opencode::device::RECONNECT.into());
        }
        if active.is_none() && self.chat.model_id().is_none() {
            warnings.push("No model selected · Run /model to choose one".into());
        }
        let mut snapshot = super::super::status::Snapshot::empty();
        snapshot.session_id = session.to_owned();
        // The header keeps the launch's folder; this names the worktree the Session moved to
        // (fixtures/background/worktree-shell-120x40.json, tools, status).
        let entered = self.worktree().map(|entered| entered.path);
        let cwd = entered.as_deref().unwrap_or(workspace);
        snapshot.cwd = cwd.to_string_lossy().into_owned();
        snapshot.api_key = api_key;
        snapshot.provider_account = provider_account;
        snapshot.model = model;
        snapshot.combo = combo;
        snapshot.setting_sources = super::super::status::settings_sources(workspace, data_dir);
        snapshot.mcp_servers = self
            .started_servers
            .iter()
            .map(|server| server.name.clone())
            .collect();
        snapshot.warnings = warnings;
        snapshot.usage = self.usage.rows(now);
        snapshot
    }

    /// The account label the Status tab shows: the Session choice, or the stored label of the
    /// Provider's saved account. Never a secret or an id when a label is known.
    fn status_account_label(
        &self,
        provider: &str,
        credential: &Credential,
        source: &Source,
    ) -> String {
        if let Some(label) = self.chat.selected_label(provider) {
            return label.to_owned();
        }
        match source {
            Source::Environment(variable) if variable == "public" => "Public access".into(),
            Source::Environment(_) => "Environment key".into(),
            Source::Saved | Source::OAuth(..) => credential
                .account_id
                .as_deref()
                .map(|id| {
                    self.chat
                        .saved_account_label(provider, id)
                        .unwrap_or_else(|| "Saved account".into())
                })
                .unwrap_or_else(|| "default".into()),
        }
    }

    pub fn show_plugins(&mut self, panel: plugin_panel::Panel) {
        self.panel = Some(Panel::Plugins(panel));
    }

    pub fn show_skills(&mut self, panel: super::super::skill_panel::Panel) {
        self.panel = Some(Panel::Skills(panel));
    }

    pub(super) fn plan_usage(chat: &Chat) -> Vec<PlanUsage> {
        let store = Protected::open();
        let mut plans = Vec::new();
        for (provider, _) in chat.providers() {
            let accounts =
                accounts::subscriptions(&provider, store.accounts(&provider).unwrap_or_default());
            if accounts.is_empty() {
                continue;
            }
            // A Combo can dispatch through a different account than this Provider's default.
            let selected = chat
                .active()
                .filter(|model| !chat.is_combo() && model.provider == provider)
                .and_then(|_| chat.credential(&provider).ok()?)
                .and_then(|(key, _)| key.account_id);
            for account in accounts {
                let saved = store
                    .by_id(&provider, &account.id)
                    .ok()
                    .filter(|key| accounts::has_usage(&provider, key.method()));
                let usage = AccountUsage::new(
                    &provider,
                    &account.label,
                    selected.as_ref() == Some(&account.id),
                );
                let initial = saved
                    .as_ref()
                    .and_then(|key| plan::cached(usage.clone(), key))
                    .unwrap_or_else(|| usage.clone());
                plans.push(PlanUsage::start(
                    initial,
                    move |choice, stop| match choice {
                        None => read_plan(
                            &Protected::open(),
                            usage.clone(),
                            saved.as_ref().ok_or("unavailable")?,
                            stop,
                            plan::fetch,
                        ),
                        Some(choice) if usage.provider == "openai" => {
                            let key = accounts::codex_key(&Protected::open(), &usage.label, stop)?;
                            plan::redeem(&key, choice, false).map(PlanReply::Redeemed)
                        }
                        Some(_) => Err("Reset credits require a Codex subscription.".into()),
                    },
                ));
            }
        }
        plans
    }

    pub fn dismissal(&self) -> Option<String> {
        self.usage
            .dismissed_until
            .filter(|until| Instant::now() < *until)
            .map(|_| "Settings dialog dismissed".into())
            .or_else(|| {
                let notice = self.workflows.notice.as_ref();
                notice
                    .filter(|(_, until)| Instant::now() < *until)
                    .map(|(said, _)| said.clone())
            })
    }

    /// The Session as the panel reads it, changing nothing.
    pub(super) fn host(&self) -> &dyn View {
        match &self.policy {
            Some(policy) => policy,
            None => &NoPolicy,
        }
    }

    /// /permissions, typed as `line`: opens the panel on Allow.
    pub fn permissions(&mut self, line: String) {
        self.panel = Some(Panel::Permissions {
            panel: Box::new(Permissions::new()),
            line,
        });
    }

    /// /add-dir with `path`, typed as `line`: the path form or the trust question, or the row
    /// that says why the folder cannot be added.
    pub fn add_directory(&mut self, path: &str, line: String, transcript: &mut Entries) {
        match AddDir::start(path, self.host()) {
            Ok(dialog) => self.panel = Some(Panel::AddDir { dialog, line }),
            Err(refusal) => transcript.push(Entry::Submitted {
                line,
                result: vec![refusal],
            }),
        }
    }

    /// The cursor cell the open panel draws on a screen `width` columns wide and `height` rows
    /// high, as its row from the panel's first and its column: in the permission prompt's
    /// focused input, and after the typed text of the /permissions panel's and /add-dir's text
    /// fields.
    pub fn panel_cursor(&self, width: usize, height: usize) -> Option<(usize, usize)> {
        let prompt = match self.panel.as_ref()? {
            Panel::Help(panel) => return panel.cursor(),
            Panel::Rewind(picker) => return picker.cursor(&self.points, width),
            Panel::Collect(dialog) => {
                return dialog.cursor(width, tools::judged(&self.judgement).plan_path().is_some())
            }
            Panel::Plan(dialog) => return dialog.cursor(width, height),
            Panel::Permission(prompt) => prompt,
            Panel::Permissions { panel, .. } => return panel.cursor(width, self.host()),
            Panel::AddDir { dialog, .. } => return dialog.cursor(width),
            Panel::Theme(picker) => return picker.cursor(width),
            Panel::Workflows(panel) => return panel.cursor(width),
            _ => return None,
        };
        prompt_cursor(prompt, width, height)
    }
}

/// The credential kind the Status Provider/account row shows, never a secret or id.
pub(super) fn status_account_kind(provider: &str, credential: &Credential) -> &'static str {
    if provider == "opencode-free" {
        return "Public catalog";
    }
    if credential.is_plan() || credential.authorization.is_some() {
        return match provider {
            "anthropic" => "Claude subscription",
            "openai" => "Codex subscription",
            "antigravity" => "Antigravity subscription",
            "opencode-go" => "OpenCode account",
            _ => "Subscription",
        };
    }
    "API key"
}

/// An effort level as the Status Model row shows it.
fn status_effort_label(level: &str) -> String {
    let (_, label) = super::super::model_picker::display(level);
    if label == level {
        let mut chars = level.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    } else {
        label.to_owned()
    }
}

/// No policy to show or change: a shell without Actions.
struct NoPolicy;

impl View for NoPolicy {
    fn rules(&self, _: permission::Kind) -> Vec<(Rule, permission::Source)> {
        Vec::new()
    }

    fn working(&self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    fn folder(&self, entry: &str) -> tools::Folder {
        tools::Folder::Missing(entry.into())
    }

    fn home(&self) -> Option<std::path::PathBuf> {
        None
    }
}

/// The Session as the /permissions panel and /add-dir change it: its policy and working
/// directories, which a running Turn judges its calls against, and the chat that offers the
/// tools a deny rule leaves and tells the Model of a folder added or removed.
pub(super) struct PanelHost<'a> {
    pub(super) policy: Option<&'a mut Editor>,
    pub(super) chat: &'a mut Chat,
}

impl PanelHost<'_> {
    /// Runs `change` on the policy, then offers the tools offered now, as a deny rule without
    /// content removes its tool. Without a policy nothing changes.
    fn change(
        &mut self,
        change: impl FnOnce(&mut Editor) -> Result<(), NotSaved>,
    ) -> Result<(), NotSaved> {
        let Some(policy) = self.policy.as_deref_mut() else {
            return Ok(());
        };
        change(policy)
    }

    fn view(&self) -> &dyn View {
        match self.policy.as_deref() {
            Some(policy) => policy,
            None => &NoPolicy,
        }
    }
}

impl View for PanelHost<'_> {
    fn mcp_server(&self, name: &str) -> Option<permission::McpServer<'static>> {
        self.view().mcp_server(name)
    }

    fn rules(&self, kind: permission::Kind) -> Vec<(Rule, permission::Source)> {
        self.view().rules(kind)
    }

    fn working(&self) -> Vec<std::path::PathBuf> {
        self.view().working()
    }

    fn folder(&self, entry: &str) -> tools::Folder {
        self.view().folder(entry)
    }

    fn home(&self) -> Option<std::path::PathBuf> {
        self.view().home()
    }
}

impl Host for PanelHost<'_> {
    fn directory_completions(&self, entry: &str) -> Vec<std::path::PathBuf> {
        self.policy
            .as_ref()
            .map(|policy| policy.directory_completions(entry))
            .unwrap_or_default()
    }

    fn add_rule(
        &mut self,
        kind: permission::Kind,
        rule: &Rule,
        source: permission::Source,
    ) -> Result<(), NotSaved> {
        self.change(|policy| policy.add_rule(kind, rule, source))
    }

    fn delete_rule(
        &mut self,
        kind: permission::Kind,
        rule: &Rule,
        source: permission::Source,
    ) -> Result<(), NotSaved> {
        self.change(|policy| policy.delete_rule(kind, rule, source))
    }

    fn add_directory(&mut self, folder: &std::path::Path) {
        if let Some(policy) = self.policy.as_deref_mut() {
            if policy.add_directory(folder) {
                self.chat.add_directory(folder);
            }
        }
    }

    fn remember_directory(&mut self, folder: &std::path::Path) -> Result<(), NotSaved> {
        match self.policy.as_deref_mut() {
            Some(policy) => policy.remember_directory(folder),
            None => Ok(()),
        }
    }

    fn remove_directory(&mut self, folder: &std::path::Path) {
        if let Some(policy) = self.policy.as_deref_mut() {
            if policy.remove_directory(folder) {
                self.chat.remove_directory(folder);
            }
        }
    }
}

/// The key panel: Ryuzi's own, in the pattern of the login menu, with one bullet for each
/// character entered and never the key itself.
fn key_rows(name: &str, secret: &str, width: usize) -> Vec<String> {
    let mut rows = vec![
        "▔".repeat(width),
        format!("  Log in to {name}"),
        String::new(),
    ];
    let about = if cfg!(target_os = "macos") {
        format!(
            "Paste your {name} API key and press Enter. Your macOS Keychain protects saved keys."
        )
    } else {
        format!(
            "Paste your {name} API key and press Enter. It is saved for this Windows account only."
        )
    };
    rows.extend(
        wrap::words(&about, width.saturating_sub(4).max(1))
            .into_iter()
            .map(|row| format!("  {row}")),
    );
    let shown = secret.chars().count().min(width.saturating_sub(4));
    rows.extend([
        String::new(),
        format!("  ❯ {}", "•".repeat(shown)),
        String::new(),
        "  Enter to save · Esc to cancel".into(),
    ]);
    rows
}

/// The fewest cells of a call's words for which the row that names its sub-agent and the Model
/// stays one.
const FEW_WORDS: usize = 24;

/// The sub-agent that asks for another Provider and the Model it is to run on, in rows of at most
/// `room` cells, the Model's name in full. A call's words are the Model's: they stay on the first
/// row, cut to what the rest leaves of it, or where that is little, to what the type does.
fn leaving(release: &Release, room: usize) -> Vec<String> {
    let agent = &release.agent;
    let kind = match agent.run {
        Some(_) => "workflow".to_owned(),
        None => background::decoration(&agent.kind, 40),
    };
    let asks = match agent.resumed {
        true => "asks to go on with its conversation on",
        false => "asks to run on",
    };
    let model = background::decoration(&release.to.model.qualified(), usize::MAX);
    let words = background::decoration(&agent.description, usize::MAX);
    let first = room.saturating_sub(wrap::cells(&kind) + " agent \"\"".len());
    let one = first.saturating_sub(wrap::cells(asks) + wrap::cells(&model) + 2);
    let whole = one >= wrap::cells(&words).min(FEW_WORDS);
    let said = background::decoration(&words, if whole { one } else { first }.max(1));
    wrap::words(&format!("{kind} agent \"{said}\" {asks} {model}"), room)
}

/// The consent panel's rows, in the pattern of the comparator's model switch confirmation
/// (fixtures/selection/model-picker-populated-120x40.json). `options` takes the cells of the
/// two choices.
pub(super) fn switch_rows(panel: &Switch, width: usize, options: &mut Options) -> Vec<String> {
    let target = &panel.target;
    let (title, yes, no) = match &panel.reason {
        SwitchReason::SubAgents(release) => {
            let name = &release.to.name;
            (
                format!("Send sub-agents to {name}?"),
                format!("Yes, allow {name} for sub-agents in this session"),
                "No, do not send",
            )
        }
        SwitchReason::Combo { .. } => (
            "Switch model?".to_owned(),
            format!("Yes, switch to {}", panel.selector),
            "No, go back",
        ),
        _ => (
            "Switch model?".to_owned(),
            format!("Yes, switch to {}", target.id),
            "No, go back",
        ),
    };
    let room = width.saturating_sub(4).max(1);
    let (subtitle, explanation) = match &panel.reason {
        SwitchReason::SubAgents(release) => (
            leaving(release, room),
            format!(
                "{0} gets each sub-agent's own conversation: its task and instructions, the \
                 messages sent to it, and whatever it reads and gets back from its tools. This \
                 conversation is not sent. A yes holds for every sub-agent on {0}, in workflows \
                 too, until this session ends.",
                release.to.name
            ),
        ),
        SwitchReason::Cache => (
            vec!["Your next response will be slower and use more tokens".to_owned()],
            format!("This conversation is cached for the current model. Switching to {} means the full history gets re-read.", target.id),
        ),
        SwitchReason::Transfer { name, messages: 0, .. } => (
            wrap::words(&format!("{name} gets what earlier work still reports"), room),
            format!(
                "Work from before still runs or is scheduled, or something of it waits to be \
                 told. On {} that goes to {name}, perhaps before your next prompt, and a workflow \
                 that goes on starts its next agents there, with what the ones before them found.",
                target.id
            ),
        ),
        SwitchReason::Transfer { name, messages, reports: true } => (
            wrap::words(&format!("{name} receives this conversation, and what earlier work still reports"), room),
            format!(
                "Switching to {} on {name} sends it the {messages} messages of this conversation \
                 with your next prompt, or before that with what work that still runs or is \
                 scheduled reports. A workflow that goes on starts its next agents there, with \
                 what the ones before them found.",
                target.id
            ),
        ),
        SwitchReason::Combo { names, .. } => (
            wrap::words(&format!("{} can get what earlier work still reports", names.join(", ")), room),
            format!(
                "Work from before still runs or is scheduled, or something of it waits to be \
                 told. On {} that can go to {}, perhaps before your next prompt, and a workflow \
                 that goes on can start its next agents there, with what the ones before them \
                 found.",
                panel.selector,
                names.join(", ")
            ),
        ),
        SwitchReason::Transfer { name, messages, .. } => (
            vec![format!("{name} receives this conversation with your next prompt")],
            format!("Switching to {} on {name} sends it the {messages} messages of this conversation with your next \
                prompt. Nothing is sent until then.", target.id),
        ),
    };
    // No digit answers a sub-agent's question, so its choices have none.
    let numbered = !matches!(panel.reason, SwitchReason::SubAgents(_));
    let choice = |index, words: &str| {
        let marker = if panel.focus == index { '❯' } else { ' ' };
        match numbered {
            true => format!("  {marker} {}. {words}", index + 1),
            false => format!("  {marker} {words}"),
        }
    };
    let indented = |row| format!("  {row}");
    let mut rows = vec!["▔".repeat(width), indented(title)];
    rows.extend(subtitle.into_iter().map(indented));
    rows.push(String::new());
    rows.extend(wrap::words(&explanation, room).into_iter().map(indented));
    rows.push(String::new());
    options.draw(&mut rows, choice(0, &yes), width, 2, 0);
    options.draw(&mut rows, choice(1, no), width, 2, 1);
    rows.push(String::new());
    let keys = match numbered {
        true => "  Enter to confirm · Esc to cancel",
        false => "  ↑/↓ to navigate · Enter to confirm · Esc to cancel",
    };
    rows.push(keys.into());
    #[cfg(test)]
    super::super::option_clicks::row_below(&mut rows);
    rows
}
