use super::*;
use crate::adapters::output::opencode::{device, OpenCodeGo};

impl Conversation {
    /// The OpenCode Go sign-in a launch without Go access would use.
    pub(super) fn launch_go_account(chat: &Chat) -> Option<Credential> {
        let provider = OpenCodeGo::ID;
        if chat.name(provider).is_none() || chat.has_access(provider) {
            return None;
        }
        chat.credential(provider).ok().flatten().map(|(key, _)| key)
    }

    /// A Session pins its credential, but a worker may have since blocked that revision.
    pub(super) fn go_reconnect_required(&self) -> bool {
        let provider = OpenCodeGo::ID;
        if self.chat.name(provider).is_none() {
            return false;
        }
        let Ok(Some((key, _))) = self.chat.credential(provider) else {
            return false;
        };
        // After a logout, a saved default never selected in its place is not in use.
        if !self.chat.has_access(provider)
            && !self.go_lost.as_ref().is_some_and(|lost| {
                lost.account_id == key.account_id && lost.revision == key.revision
            })
        {
            return false;
        }
        device::reconnect(&key)
            || (key.is_plan()
                && key.account_id.as_deref().is_some_and(|id| {
                    self.sign_in_store().by_id(provider, id).is_ok_and(|saved| {
                        saved.revision == key.revision && device::reconnect(&saved)
                    })
                }))
    }

    pub(super) fn check_go_access(&mut self) {
        if self.chat.has_access(OpenCodeGo::ID) && self.go_reconnect_required() {
            self.go_lost = self
                .chat
                .credential(OpenCodeGo::ID)
                .ok()
                .flatten()
                .map(|(key, _)| key);
            self.chat.lose_access(OpenCodeGo::ID);
            self.switch_catalog(OpenCodeGo::ID, None);
            self.settle();
        }
    }

    /// The Provider list for the panel: each Provider's state, saved count and account labels,
    /// never a secret (DECISIONS.md section 1).
    pub(super) fn connect_providers(&self) -> Vec<connect::Provider> {
        let store = self.sign_in_store();
        // Public access is available before its catalog has been registered.
        let mut providers = self.chat.providers();
        if self.chat.name("opencode-free").is_none() {
            providers.push(("opencode-free".into(), "OpenCode Free".into()));
        }
        // Keep Free's numbered shortcut both before and after public registration.
        providers.sort_by_key(|(id, _)| id == OpenCodeGo::ID);
        providers
            .into_iter()
            .map(|(id, name)| {
                let accounts = store.accounts(&id).unwrap_or_default();
                let state = if id == "opencode-free" {
                    connect::State::Public
                } else {
                    match self.chat.credential(&id) {
                        Ok(Some((credential, source))) if self.chat.has_access(&id) => {
                            let label = match source {
                                Source::Environment(_) => "Environment key".into(),
                                Source::Saved | Source::OAuth(..) => self
                                    .chat
                                    .selected_label(&id)
                                    .or_else(|| {
                                        let current = credential.account_id.as_ref()?;
                                        accounts
                                            .iter()
                                            .find(|a| &a.id == current)
                                            .map(|a| a.label.as_str())
                                    })
                                    .unwrap_or("default")
                                    .to_owned(),
                            };
                            let kind = status_account_kind(&id, &credential);
                            connect::State::Account { label, kind }
                        }
                        Ok(Some(_)) => connect::State::NotInUse,
                        _ if !accounts.is_empty() => connect::State::NotInUse,
                        _ => connect::State::NotSignedIn,
                    }
                };
                connect::Provider {
                    available: crate::adapters::output::enrollment::available(&id),
                    id,
                    name,
                    state,
                    saved_labels: accounts.into_iter().map(|a| a.label).collect(),
                }
            })
            .collect()
    }

    /// Opens the Provider panel with `line` as the command the result rows name.
    pub fn open_connect(&mut self, line: String) {
        self.panel = Some(Panel::Connect(connect::Panel::open(
            self.connect_providers(),
            line,
        )));
    }

    pub(super) fn connect_action(&mut self, action: connect::Action, transcript: &mut Vec<Entry>) {
        match action {
            connect::Action::None => {}
            connect::Action::Interrupted { line } => {
                self.panel = None;
                interrupted(line, transcript);
            }
            connect::Action::OpenAccounts { provider } => self.open_accounts(&provider),
            connect::Action::Public => {
                self.chat
                    .register_public(Arc::new(crate::adapters::output::opencode::OpenCode));
                transcript.push(Entry::Notice("Public requests may be refused".into()));
                self.open_models(Some("opencode-free"));
            }
            connect::Action::StartBrowser {
                provider,
                label,
                auth,
                line,
            } => {
                if provider == OpenCodeGo::ID && auth == "device" {
                    let Some(Panel::Connect(panel)) = &mut self.panel else {
                        return;
                    };
                    let Some(worker) = panel.start_sign_in(self.effort.show_go_warning()) else {
                        return;
                    };
                    let effort = self.effort.clone();
                    self.sign_in = Some(Operation::start(
                        line,
                        "Waiting for approval · Esc cancels".into(),
                        move |stop| {
                            let (key, models) = crate::adapters::output::opencode::device::login(
                                &effort,
                                &stop,
                                |link, code| {
                                    if worker
                                        .updates
                                        .send(enrollment::SignInUpdate::Device { link, code })
                                        .is_err()
                                    {
                                        stop.set();
                                    }
                                },
                            )?;
                            Ok((provider, label, key, Some(models)))
                        },
                    ));
                    return;
                }
                let route = format!("{provider} {label} {auth}");
                self.login(&route, line, transcript);
            }
            connect::Action::CompleteKey {
                provider,
                label,
                secret,
                line,
            } => {
                self.panel = None;
                self.complete_sign_in(
                    &provider,
                    &label,
                    Credential::api_key(secret),
                    None,
                    line,
                    transcript,
                );
            }
            connect::Action::CancelBrowser => {
                self.stop_sign_in();
            }
        }
    }

    /// Whether a sign-in through a browser or a device's code goes on.
    pub(in super::super) fn signing_in(&self) -> bool {
        self.sign_in.is_some()
    }

    /// Stops a sign-in and drops its result: the command line that began it.
    pub(super) fn stop_sign_in(&mut self) -> Option<String> {
        let sign_in = self.sign_in.take()?;
        sign_in.interrupt.set();
        self.track_interrupted(sign_in.worker);
        Some(sign_in.line)
    }

    /// Esc during a sign-in without a panel of its own stops that alone, also beside a Turn or a
    /// summary that waits for an account: whether there was one.
    pub(in super::super) fn withdraw_sign_in(&mut self, transcript: &mut Vec<Entry>) -> bool {
        let Some(line) = self.stop_sign_in() else {
            return false;
        };
        self.stop_departure();
        let result = vec!["Operation cancelled.".into()];
        transcript.push(Entry::Submitted { line, result });
        true
    }

    /// Takes the end of a sign-in: its account is saved, or its panel says that there is none.
    pub(super) fn poll_sign_in(&mut self, transcript: &mut Vec<Entry>) {
        let Some(response) = self.sign_in.as_ref().and_then(Operation::response) else {
            return;
        };
        let line = self.sign_in.take().unwrap().line;
        match (response, &mut self.panel) {
            (Ok((provider, label, key, go_models)), panel) => {
                if matches!(panel, Some(Panel::Connect(_))) {
                    *panel = None;
                }
                self.complete_sign_in(&provider, &label, key, go_models, line, transcript);
            }
            (Err(error), Some(Panel::Connect(panel))) => panel.browser_failed(error),
            (Err(error), _) => {
                let result = error.lines().map(str::to_owned).collect();
                transcript.push(Entry::Submitted { line, result });
            }
        }
    }

    #[cfg(test)]
    pub(in super::super) fn use_sign_in_file(&mut self, file: std::path::PathBuf) {
        self.sign_in_file = Some(file);
    }

    #[cfg(test)]
    pub(super) fn sign_in_store(
        &self,
    ) -> Protected<crate::adapters::output::credentials::tests::Scrambling> {
        Protected::at(
            self.sign_in_file.clone(),
            crate::adapters::output::credentials::tests::Scrambling,
        )
    }

    #[cfg(not(test))]
    pub(super) fn sign_in_store(&self) -> Protected {
        Protected::open()
    }

    fn save_sign_in(
        &self,
        provider: &str,
        label: &str,
        key: &Credential,
    ) -> Result<Credential, String> {
        let mut store = self.sign_in_store();
        store
            .change(provider, Change::Add(label, key, false))
            .map_err(|e| e.0)?;
        let failed = |why: &str| {
            format!(
                "Saved {provider} account {label}. Activation failed: {why}. Account not in use."
            )
        };
        // Add assigns the first default. Removing a default can also leave
        // a nonempty account list without one.
        let accounts = store
            .accounts(provider)
            .map_err(|_| failed("Could not read saved accounts"))?;
        if !accounts.iter().any(|a| a.default) {
            store
                .change(provider, Change::Use(label))
                .map_err(|_| failed("Could not set the default account"))?;
        }
        // Use the stored ID and revision for dispatch and grant renewal.
        store
            .named(provider, label)
            .map_err(|_| failed("Could not load the saved account"))
    }

    /// Only the UI commits a sign-in. Withdrawing a browser operation drops its result.
    pub(in super::super) fn complete_sign_in(
        &mut self,
        provider: &str,
        label: &str,
        key: Credential,
        go_models: Option<Vec<GoModel>>,
        line: String,
        transcript: &mut Vec<Entry>,
    ) {
        let result = match self.save_sign_in(provider, label, &key) {
            Err(reason) => reason,
            Ok(key) if self.chat.history().is_empty() => {
                self.finish_sign_in(provider, label, key, go_models, true)
            }
            Ok(key) => {
                self.panel = Some(Panel::Account {
                    drawn: PromptFrame::Pending,
                    choice: None,
                    just_saved: true,
                    go_models,
                    line,
                    provider: provider.into(),
                    label: label.into(),
                    key,
                    confirm: false,
                });
                return;
            }
        };
        transcript.push(Entry::Submitted {
            line,
            result: vec![result],
        });
    }

    pub(super) fn finish_sign_in(
        &mut self,
        provider: &str,
        label: &str,
        key: Credential,
        go_models: Option<Vec<GoModel>>,
        accepted: bool,
    ) -> String {
        let saved = format!("Saved {provider} account {label}.");
        if !accepted {
            return format!("{saved} Account unchanged.");
        }
        if let Some(models) = &go_models {
            if !self
                .sign_in_store()
                .named(provider, label)
                .is_ok_and(|current| current == key)
            {
                return "Saved accounts changed. Choose an account again.".into();
            }
            self.effort.refresh_go_for(&key, models.clone());
        }
        self.expect_reports();
        if let Err(error) = self.chat.select_account(provider, label, key.clone()) {
            let mut reason = match error {
                LoginError::Failed { reason, .. } => self.credential_mask().redact(&reason),
                other => login_failed(other),
            };
            // The journal mask intentionally permits short words in ordinary prose.
            // A connection failure can quote even a short input verbatim.
            let grant = key.authorization.as_deref();
            for secret in [
                Some(key.secret()),
                grant.and_then(|g| g["access_token"].as_str()),
                grant.and_then(|g| g["refresh_token"].as_str()),
            ]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            {
                reason = reason.replace(secret, "<token>");
            }
            if reason.contains('@') || reason.contains(char::is_control) {
                reason = "The provider refused the connection".into();
            }
            let reason = reason.trim_end_matches('.');
            return format!("{saved} Activation failed: {reason}. Account not in use.");
        }
        self.switch_catalog(provider, codex_account(&key));
        if self
            .chat
            .active()
            .is_some_and(|model| model.provider == provider)
        {
            self.effort.clear();
        }
        self.settle();
        if let Some(models) = go_models {
            let listing = crate::adapters::output::catalog::cache::Listing::go(key, models);
            self.remember_listing(provider.to_owned(), listing);
        }
        self.open_models(Some(provider));
        format!("{saved} Using it for this Session.")
    }

    /// Enter in the key panel: a key, trimmed, is saved and then logged in with. A key that
    /// cannot be saved changes nothing, and its row says so with no word of saving it (ADR 0002).
    pub(super) fn save_key(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Key {
            label,
            line,
            provider,
            name,
            secret,
        }) = self.panel.take()
        else {
            return;
        };
        let key = secret.trim();
        if key.is_empty() {
            self.panel = Some(Panel::Key {
                label,
                line,
                provider,
                name,
                secret,
            });
            return;
        }
        self.complete_sign_in(
            &provider,
            &label,
            Credential::api_key(key),
            None,
            line,
            transcript,
        );
    }

    /// Consent given: the target becomes the Active Model and is saved as the default. A consent
    /// the Session no longer accepts, because its content changed, leaves the selection as it
    /// was.
    pub(super) fn accept(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Switch(panel)) = self.panel.take() else {
            return;
        };
        if let SwitchReason::SubAgents(release) = &panel.reason {
            return self.chat.answer_elsewhere(release, true);
        }
        if matches!(panel.reason, SwitchReason::Cache) {
            self.usage.cached = None;
            self.model(&panel.selector, panel.line, transcript);
            return;
        }
        if let SwitchReason::Combo { route, .. } = panel.reason {
            let (combo, keys) = *route;
            let result = self.chat.select_combo(combo, keys);
            return self.combo_selected(result, &panel.selector, panel.line, transcript);
        }
        let result = match self.chat.confirm() {
            Some(model) => self.set(&model, &panel.selector),
            None => vec![self.kept()],
        };
        transcript.push(Entry::Submitted {
            line: panel.line,
            result,
        });
    }

    /// Consent refused: the selection stays.
    pub(super) fn refuse(&mut self, transcript: &mut Vec<Entry>) {
        let Some(Panel::Switch(panel)) = self.panel.take() else {
            return;
        };
        if let SwitchReason::SubAgents(release) = &panel.reason {
            return self.chat.answer_elsewhere(release, false);
        }
        if matches!(panel.reason, SwitchReason::Cache) {
            self.open_model_picker();
            return;
        }
        self.chat.cancel();
        if self.picker.pending.is_some() {
            self.open_model_picker();
            return;
        }
        transcript.push(Entry::Submitted {
            line: panel.line,
            result: vec![self.kept()],
        });
    }

    /// The result row of a selection that left the Active Model as it was, as the comparator's
    /// Esc result names it (fixtures/selection/env-model-120x40.json).
    pub(super) fn kept(&self) -> String {
        match self.chat.active() {
            Some(model) => format!("Kept model as {}", model.id),
            None => "Kept no model selected".to_owned(),
        }
    }

    /// Both names share the Provider list. A Provider operand opens its focused row.
    pub fn login(&mut self, provider: &str, line: String, transcript: &mut Vec<Entry>) {
        if provider.is_empty() {
            self.open_connect(line);
            return;
        }
        if !provider.contains(char::is_whitespace) {
            if provider != "opencode-free" && self.chat.name(provider).is_none() {
                transcript.push(Entry::Submitted {
                    line,
                    result: vec![format!("Unknown provider: {provider}")],
                });
                return;
            }
            let mut panel = connect::Panel::open(self.connect_providers(), line);
            panel.return_from_accounts(provider, false);
            let action = panel.key(Key::Enter);
            self.panel = Some(Panel::Connect(panel));
            self.connect_action(action, transcript);
            return;
        }
        if let [p @ ("anthropic" | "openai" | "antigravity"), label, method @ ("oauth" | "codex")] =
            provider.split_whitespace().collect::<Vec<_>>().as_slice()
        {
            let p = p.to_string();
            let label = label.to_string();
            if !crate::adapters::output::enrollment::available(&p)
                || ((p == "anthropic" || p == "antigravity") && *method != "oauth")
            {
                let message = if p == "anthropic" {
                    accounts::CLAUDE_ACCESS
                } else if p == "antigravity" {
                    accounts::ANTIGRAVITY_ACCESS
                } else {
                    "Codex OAuth is unavailable. This build needs a Ryuzi registration."
                };
                transcript.push(Entry::Submitted {
                    line,
                    result: vec![message.into()],
                });
                return;
            }
            if p == "anthropic" {
                transcript.push(Entry::Notice(
                    crate::adapters::output::enrollment::WARNING.into(),
                ));
            }
            if p == "antigravity" {
                transcript.push(Entry::Notice(
                    crate::adapters::output::enrollment::ANTIGRAVITY_WARNING.into(),
                ));
            }
            let status = "Continue in your browser · Esc cancels";
            let store = self.sign_in_store();
            #[cfg(test)]
            let opened = self.sign_in_browser.take();
            let panel = match &mut self.panel {
                Some(Panel::Connect(panel)) => panel.start_browser(),
                _ => None,
            };
            self.sign_in = Some(Operation::start(line, status.into(), move |stop| {
                crate::adapters::output::credentials::label_ok(&label).map_err(|e| e.0)?;
                if store
                    .accounts(&p)
                    .map_err(|e| e.0)?
                    .iter()
                    .any(|a| a.label == label)
                {
                    return Err(connect::LABEL_TAKEN.into());
                }
                let data = match panel {
                    #[cfg(test)]
                    Some(panel) if opened.is_some() => {
                        let (opened, port) = opened.unwrap();
                        enrollment::panel_wait(&p, &stop, panel, opened, port)
                    }
                    Some(panel) => enrollment::interactive_login(&p, &stop, panel),
                    None => enrollment::login(&p, false, &stop, &mut |_| {
                        Err("The shell signs in through the browser.".into())
                    }),
                }?;
                let key = Credential::oauth(data, None).map_err(|e| e.0)?;
                Ok((p, label, key, None))
            }));
            return;
        }
        let notice = match provider.split_whitespace().next() {
            Some("antigravity") => {
                Some("Antigravity does not accept API keys. Sign in through /connect.")
            }
            Some("opencode-free") => {
                Some("Public requests may be refused. Open /model to choose a Model.")
            }
            _ => None,
        };
        if let Some(result) = notice {
            transcript.push(Entry::Submitted {
                line,
                result: vec![result.into()],
            });
            return;
        }
        if let Some((id, label)) = provider.split_once(' ') {
            if let Some(name) = self.chat.name(id) {
                self.panel = Some(Panel::Key {
                    label: label.trim().into(),
                    line,
                    provider: id.into(),
                    name: format!("{name} ({label})"),
                    secret: String::new(),
                });
                return;
            }
        }
        transcript.push(Entry::Submitted {
            line,
            result: vec!["Choose a Provider in /connect.".into()],
        });
    }

    #[cfg(test)]
    pub(in super::super) fn login_recording(
        &mut self,
        provider: &str,
    ) -> crate::domain::session::Login {
        self.expect_reports();
        let logged = self.chat.login(provider).unwrap();
        self.settle();
        logged.login
    }

    /// Adds `provider`, and access to it.
    #[cfg(test)]
    pub(in super::super) fn add_provider(
        &mut self,
        provider: Arc<dyn crate::application::chat::Provider>,
    ) {
        self.chat.register_public(provider);
    }

    /// `/logout <provider>`, typed as `line`: the Provider's saved credential and access go, and
    /// so does an Active Model there; the history and the other Providers stay. Bare `/logout`,
    /// with `provider` empty, does so for the active Provider (ADR 0035), or names the connected
    /// Providers when none is active.
    pub fn logout(&mut self, provider: &str, line: String, transcript: &mut Vec<Entry>) {
        if let Some((p, label)) = provider.split_once(' ') {
            let label = label.trim();
            let mut store = self.sign_in_store();
            let result = store
                .accounts(p)
                .map_err(|e| e.0)
                .and_then(|rows| {
                    let id = rows.iter().find(|a| a.label == label).map(|a| a.id.clone());
                    let warning = enrollment::logout(&mut store, p, label)?;
                    if let Some(id) = id {
                        if p == "openai" {
                            self.effort.forget_codex(&id);
                        }
                        if self.chat.account_removed(p, &id)
                            || !matches!(p, "openai" | OpenCodeGo::ID)
                        {
                            self.switch_catalog(p, None);
                        }
                    }
                    self.settle();
                    let done = format!("Disconnected {p} account {label} locally.");
                    Ok(warning.into_iter().chain([done]).collect())
                })
                .unwrap_or_else(|e| vec![e]);
            transcript.push(Entry::Submitted { line, result });
            return;
        }
        // A second logout must not remove a saved default that was never
        // selected in place of the disconnected Session account.
        if provider == OpenCodeGo::ID
            && !self.chat.has_access(provider)
            && !self.go_reconnect_required()
        {
            transcript.push(Entry::Submitted {
                line,
                result: vec!["No account in use for OpenCode Go in this Session.".into()],
            });
            return;
        }
        let removed = if provider.is_empty() {
            self.chat.active().map(|model| model.provider.clone())
        } else {
            Some(provider.to_owned())
        };
        let outcome = match provider {
            "" => self.chat.logout_active(),
            _ => self.chat.logout(provider).map(|()| {
                BareLogout::LoggedOut(self.chat.name(provider).unwrap_or_default().to_owned())
            }),
        };
        let result = match outcome {
            Ok(BareLogout::LoggedOut(name)) => {
                if let Some(provider) = removed {
                    if provider == "openai" {
                        if let Some(id) = self.effort.active_codex() {
                            self.effort.forget_codex(&id);
                        }
                    }
                    self.switch_catalog(&provider, None);
                }
                self.settle();
                vec![selection::logged_out(&name)]
            }
            Ok(BareLogout::Unnamed(providers)) => selection::no_active_provider(&providers),
            Err(LogoutError::UnknownProvider(id)) => vec![format!("Unknown provider: {id}")],
            Err(LogoutError::NotRemoved { name, reason }) => {
                vec![format!("Couldn't log out of {name}: {reason}")]
            }
        };
        // A subscription revoke that failed is named before the outcome.
        let mut lines = enrollment::revoke_notices();
        lines.extend(result);
        transcript.push(Entry::Submitted {
            line,
            result: lines,
        });
    }

    /// The effort levels the Active Model accepts now; none without a Model, for a Combo, for a
    /// Provider that cannot set effort, or for a Model without levels.
    pub fn effort_levels(&self) -> Vec<String> {
        if self.chat.is_combo() {
            return Vec::new();
        }
        let Some(model) = self.chat.active() else {
            return Vec::new();
        };
        if !matches!(
            model.provider.as_str(),
            "anthropic" | "openai" | OpenCodeGo::ID
        ) {
            return Vec::new();
        }
        self.effort.levels(&model.provider, &model.id).choices
    }

    pub fn effort(&mut self, level: &str, line: String, transcript: &mut Vec<Entry>) {
        let previous = self.effort_notice();
        self.apply_effort(level, line, transcript, true);
        let notice = self.effort_notice();
        if previous != notice {
            self.picker.post = notice;
        }
    }

    pub(in super::super) fn take_effort_notice(&mut self) -> Option<String> {
        self.picker.post.take()
    }

    pub(super) fn apply_effort(
        &mut self,
        level: &str,
        line: String,
        transcript: &mut Vec<Entry>,
        save: bool,
    ) {
        let message = match self.chat.active() {
            _ if self.chat.is_combo() => "Effort not supported for a Combo".into(),
            None => "Choose a model with /model before setting effort.".into(),
            Some(model) => {
                let (provider, id) = (&model.provider, &model.id);
                let choices = self.effort.levels(provider, id).choices;
                if !matches!(provider.as_str(), "anthropic" | "openai" | OpenCodeGo::ID)
                    || choices.is_empty()
                {
                    format!("Effort not supported for {id}")
                } else if level.is_empty() {
                    let current = self.effort.selected(provider, id);
                    let effective = self.effort.level(provider, id).ok().flatten();
                    self.panel = Some(Panel::Effort(effort_panel::Panel::new(
                        choices,
                        current.as_deref(),
                        effective.as_deref(),
                    )));
                    return;
                } else if matches!(level, "ultracode" | "ultracode on" | "ultracode off") {
                    effort_panel::UNAVAILABLE.into()
                } else {
                    let applied = if level == "auto" {
                        self.effort.clear();
                        self.effort.remember(model, None);
                        Ok("auto".to_owned())
                    } else {
                        self.effort.select(provider, id, level)
                    };
                    match applied {
                        Err(_) => format!(
                            "Unknown option: {level}. Options: {}, auto, ultracode [on|off]",
                            choices.join(", ")
                        ),
                        Ok(level) if level == "max" || !save => {
                            effort_panel::receipt(&level, false)
                        }
                        Ok(level) => {
                            let key = self.effort_key(model);
                            let saved = (self.save)(ModelEdit {
                                model: None,
                                effort: Some((&key, &level)),
                            });
                            let mut result = if level == "auto" {
                                "Effort level set to auto".to_owned()
                            } else {
                                if saved.is_ok() {
                                    self.effort.remember(model, Some(level.clone()));
                                }
                                effort_panel::receipt(&level, saved.is_ok())
                            };
                            if let Err(why) = saved {
                                result.push_str(&format!(
                                    " · couldn't save it as your default: {why}"
                                ));
                            }
                            result
                        }
                    }
                }
            }
        };
        transcript.push(Entry::Submitted {
            line,
            result: vec![message],
        });
    }

    /// `/model <selector>`, typed as `line`: sets the Model, or opens the consent panel when the
    /// history would go to a new destination.
    pub fn model(&mut self, selector: &str, line: String, transcript: &mut Vec<Entry>) {
        if selector.is_empty() {
            self.open_model_picker();
            return;
        }
        if selector.starts_with("opencode-free::") || selector.starts_with("combo::") {
            self.chat
                .register_public(Arc::new(crate::adapters::output::opencode::OpenCode));
        }
        if let Some(name) = selector.strip_prefix("combo::") {
            let route = match &self.panel {
                Some(Panel::ModelPicker(panel)) => panel
                    .combo(name)
                    .ok_or_else(|| "Combo no longer exists.".to_owned())
                    .and_then(|combo| combos::credentials(combo).map(|keys| (combo.clone(), keys))),
                _ => combos::resolve(name),
            };
            if let Ok((combo, keys)) = &route {
                self.expect_reports();
                let names = self.chat.combo_reports_to(combo);
                if let (false, Some(first)) = (names.is_empty(), combo.targets.first()) {
                    let target = ModelRef {
                        provider: first.provider.clone(),
                        id: first.model.clone(),
                    };
                    let route = Box::new((combo.clone(), keys.clone()));
                    self.panel = Some(Panel::Switch(Switch {
                        drawn: PromptFrame::Pending,
                        reason: SwitchReason::Combo { names, route },
                        target,
                        line,
                        selector: selector.to_owned(),
                        focus: 0,
                    }));
                    return;
                }
            }
            let result = route.and_then(|(combo, keys)| self.chat.select_combo(combo, keys));
            return self.combo_selected(result, selector, line, transcript);
        }
        self.expect_reports();
        let result = match self.chat.choose(selector) {
            Ok(Choice::Selected(model)) => self.set(&model, selector),
            Ok(Choice::Confirm(consent)) => {
                let name = self.chat.name(&consent.target.provider).unwrap_or_default();
                self.panel = Some(Panel::Switch(Switch {
                    drawn: PromptFrame::Pending,
                    reason: SwitchReason::Transfer {
                        name: name.to_owned(),
                        messages: consent.messages,
                        reports: consent.reports,
                    },
                    target: consent.target,
                    line,
                    selector: selector.to_owned(),
                    focus: 0,
                }));
                return;
            }
            Ok(Choice::Wait(_)) => vec![format!(
                "{} · Run /model again once the reply ends",
                self.kept()
            )],
            Err(unresolved) => vec![selection::unresolved(&unresolved)],
        };
        transcript.push(Entry::Submitted { line, result });
    }

    /// Tells the Chat whether earlier work has something to report yet, before it is asked for
    /// another Model or a login gives it one. The end of a sub-agent that the person stopped counts,
    /// and so does a wake-up whose time passed, which the next prompt tells of.
    pub(super) fn expect_reports(&mut self) {
        let shared = self.actions.as_ref().map(|(shared, _)| shared);
        let awaits = shared.is_some_and(|shared| {
            let actions = match shared.try_lock() {
                // What runs holds them, and what it does is content of the conversation.
                Err(TryLockError::WouldBlock) if self.busy() => return true,
                Err(TryLockError::WouldBlock) => shared.lock(),
                Err(TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
                Ok(actions) => Ok(actions),
            };
            actions.unwrap_or_else(|e| e.into_inner()).awaits_reports()
        });
        let passed = self.job_reports.passed.is_some();
        let reports = awaits || passed || !self.agents.untold.is_empty();
        self.chat.expect_reports(reports);
    }

    /// What `result`, of selecting the Combo `selector` typed as `line`, shows: the row of it, or
    /// in the open picker why it was not selected.
    fn combo_selected(
        &mut self,
        result: Result<ModelRef, String>,
        selector: &str,
        line: String,
        transcript: &mut Vec<Entry>,
    ) {
        let result = match result {
            Ok(_) => {
                self.effort.clear();
                self.settle();
                let billing = self.chat.billing().map(view::billing).unwrap_or_default();
                let scope = if self.picker.pending.is_some() && self.picker.save() {
                    match (self.save)(ModelEdit {
                        model: Some(selector),
                        effort: None,
                    }) {
                        Ok(()) => "and saved as your default for new sessions".into(),
                        Err(why) => format!(
                            "for this session only · couldn't save it as your default: {why}"
                        ),
                    }
                } else {
                    "for this Session".into()
                };
                self.panel = None;
                format!("Using {selector} {scope} · {billing}. Quota strategies use recent rate-limit headers when available.")
            }
            Err(e) => {
                if let Some(Panel::ModelPicker(panel)) = &mut self.panel {
                    panel.message = Some(self.chat.credential_mask().redact(&e));
                    self.picker.pending = None;
                    return;
                }
                e
            }
        };
        transcript.push(Entry::Submitted {
            line,
            result: vec![result],
        });
    }

    /// Saves `selector` as the default for new sessions, and returns the result rows of /model
    /// setting `model`, worded as the comparator's (evidence
    /// 9073b279-a8ab-44a8-8a15-b92411b8c6d4; a failed save as its bundle words it, static
    /// reading): the setting the local or project file pins is named when it differs, whether or
    /// not the save succeeded. The notice under the header goes with the Model it named.
    fn set(&mut self, model: &ModelRef, selector: &str) -> Vec<String> {
        self.settle();
        let effort = self
            .picker
            .adjustment()
            .and_then(|level| self.effort.select(&model.provider, &model.id, level).ok());
        self.picker.post = effort.as_deref().map(super::super::model_picker::notice);
        let key = self.effort_key(model);
        let choice = self.model_setting(selector);
        self.picker.picked_default = Some(choice.is_empty());
        let saved = self.picker.save().then(|| {
            (self.save)(ModelEdit {
                model: Some(&choice),
                effort: effort
                    .as_deref()
                    .filter(|level| *level != "max")
                    .map(|level| (key.as_str(), level)),
            })
        });
        let scope = match saved {
            Some(Ok(())) => {
                if let Some(level) = effort.as_ref().filter(|s| *s != "max") {
                    self.effort.remember(model, Some(level.clone()));
                }
                "and saved as your default for new sessions".to_owned()
            }
            Some(Err(why)) => {
                format!("for this session only · couldn't save it as your default: {why}")
            }
            None => "for this session only".to_owned(),
        };
        let mut row = format!("Set model to {} {scope}", model.id);
        if let Some(level) = effort {
            row.push_str(&format!(" with {level} effort"));
            if level == "max" && self.picker.save() {
                row.push_str(" (this session only)");
            }
        }
        let mut rows = vec![row];
        if let Some(pin) = self.pin.as_ref().filter(|pin| pin.model != selector) {
            rows.push(format!(
                "     {} pins {} — that applies on restart",
                pin.file, pin.model
            ));
        }
        rows
    }
}
