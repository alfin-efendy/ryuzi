//! Adapt the shell's in-memory catalogs to /model. Only a completed command
//! reaches the journal, including when the existing switch question intervenes.
use std::collections::{BTreeMap, HashSet};

use super::super::combo_builder::Choices;
use super::super::model_picker::{Decision, Model, Picker};
use super::super::{Composer, ModelSources, EXIT_WINDOW};
use super::{
    Conversation, Entry, Interrupt, Levels, ModelRef, Panel, PromptFrame, Switch, SwitchReason,
};
use super::{Instant, Key};
use crate::adapters::output::opencode::{self, OpenCodeGo};
use crate::adapters::output::{catalog, credentials::Protected};
use crate::application::chat::{Catalog, Chat, Credential, Source};

#[derive(Default)]
pub(super) struct State {
    configured: Vec<String>,
    pub(super) listed: BTreeMap<String, Vec<String>>,
    pub(super) pending: Option<Decision>,
    failed: HashSet<String>,
    /// Failed Providers whose account config permits no listed Model.
    no_grant: HashSet<String>,
    reload: Option<Reload>,
    pub(super) post: Option<String>,
    pub(super) picked_default: Option<bool>,
    /// The picker was opened by `chat:modelPicker` (Meta+P), not by a typed /model: closing it
    /// leaves no command result (fixtures/terminal/composer-model-key-120x40.json, run-2).
    pub(super) by_key: bool,
    #[cfg(test)]
    scripted: Option<Scripted>,
}

#[cfg(test)]
type Scripted = fn(&str, &Interrupt) -> Option<Vec<String>>;

#[cfg(test)]
impl Conversation {
    pub(in crate::adapters::input::tui) fn script_catalogs(&mut self, script: Scripted) {
        self.picker.scripted = Some(script);
    }
}

impl Switch {
    pub(super) fn key(&mut self, key: Key, read: Instant) -> Key {
        if key == Key::CtrlD {
            if self
                .last_ctrl_d
                .replace(read)
                .is_some_and(|first| read < first + EXIT_WINDOW)
            {
                return Key::Esc;
            }
            self.cancel = Some((key, read + EXIT_WINDOW));
        } else {
            self.last_ctrl_d = None;
            self.cancel = None;
        }
        key
    }
}

#[derive(Default)]
struct Listing {
    go: Option<(Credential, Vec<catalog::go::Model>)>,
    options: Vec<String>,
    effort: BTreeMap<String, Levels>,
    codex_account: Option<String>,
    no_grant: bool,
}

struct Reload {
    stop: Interrupt,
    results: std::sync::mpsc::Receiver<Vec<(String, Option<Listing>)>>,
}

impl Drop for Reload {
    fn drop(&mut self) {
        self.stop.set();
    }
}

impl State {
    pub(super) fn reloading(&self) -> bool {
        self.reload.is_some()
    }

    pub(super) fn save(&self) -> bool {
        !matches!(self.pending, Some(Decision::Choose { save: false, .. }))
    }

    pub(super) fn adjustment(&self) -> Option<&str> {
        match &self.pending {
            Some(Decision::Choose { effort, .. }) => effort.as_deref(),
            _ => None,
        }
    }
}

fn account(chat: &Chat, provider: &str) -> String {
    if provider == "opencode-free" {
        return "Public".into();
    }
    match chat.credential(provider) {
        Ok(Some((_, Source::Environment(_)))) => "Environment".into(),
        Ok(Some((key, _))) => {
            let Some(id) = key.account_id else {
                return "Default".into();
            };
            Protected::open()
                .accounts(provider)
                .unwrap_or_default()
                .into_iter()
                .find(|a| a.id == id && !a.label.contains('@'))
                .map_or_else(|| "Saved account".into(), |a| a.label)
        }
        _ => "Unavailable".into(),
    }
}

// The compatibility profile supplies a default and a unique ID per family.
// Never synthesize a Model or route a bare alias across Providers.
fn alias(id: &str) -> Option<&str> {
    let family = id.strip_prefix("claude-")?.split('-').next()?;
    matches!(family, "opus" | "fable" | "sonnet" | "haiku").then_some(family)
}

// Public access leaves the single-account profile's aliases and effort keys intact.
fn sole_anthropic_catalog(chat: &Chat) -> Option<&Catalog> {
    let mut accounts = chat.catalogs().iter().filter(|(p, _)| p != "opencode-free");
    let (provider, catalog) = accounts.next()?;
    (provider == "anthropic" && accounts.next().is_none()).then_some(catalog)
}

fn compatible(chat: &Chat, family: &str) -> Option<String> {
    let catalog = sole_anthropic_catalog(chat)?;
    catalog.default.as_ref()?;
    let ids = catalog.models.as_ref()?;
    if ids.iter().any(|id| id == family) {
        return None;
    }
    let mut matches = ids.iter().filter(|id| alias(id) == Some(family));
    let id = matches.next()?;
    matches.next().is_none().then(|| format!("anthropic::{id}"))
}

impl Conversation {
    pub(in crate::adapters::input::tui) fn resolve_saved_alias(
        chat: &Chat,
        sources: &mut ModelSources,
    ) {
        if let Some(id) = sources.settings[2]
            .as_deref()
            .and_then(|alias| compatible(chat, alias))
        {
            sources.settings[2] = Some(id);
        }
    }

    pub(super) fn effort_key(&self, model: &ModelRef) -> String {
        if model.provider == "anthropic"
            && sole_anthropic_catalog(&self.chat).is_some()
            && model.id.starts_with("claude-")
            && !model.id.contains("::")
        {
            model.id.clone()
        } else {
            model.qualified()
        }
    }

    pub(super) fn model_setting(&self, selector: &str) -> String {
        if let Some(Decision::Choose {
            selector: picked, ..
        }) = &self.picker.pending
        {
            if picked.is_empty() {
                return String::new();
            }
            if let Some(family) = selector.strip_prefix("anthropic::").and_then(alias) {
                if compatible(&self.chat, family).as_deref() == Some(selector) {
                    return family.to_owned();
                }
            }
        }
        selector.to_owned()
    }

    pub(in crate::adapters::input::tui) fn with_model_sources(
        mut self,
        sources: ModelSources,
    ) -> Self {
        self.picker.configured = sources
            .option
            .into_iter()
            .chain(sources.environment)
            .chain(sources.settings.into_iter().flatten())
            .collect();
        self
    }

    pub(in crate::adapters::input::tui) fn open_model_picker(&mut self) {
        self.open_models(None);
    }

    /// `chat:modelPicker`: the picker of /model, which Esc closes without a command result.
    pub(in crate::adapters::input::tui) fn open_model_picker_by_key(&mut self) {
        self.open_models(None);
        self.picker.by_key = true;
    }

    pub(in crate::adapters::input::tui) fn open_models(&mut self, provider: Option<&str>) {
        self.picker.by_key = false;
        self.picker.pending = None;
        self.picker.post = None;
        let mut models = Vec::new();
        let mut active = None;
        let mut seen = HashSet::new();
        let current = self.chat.active().filter(|_| !self.chat.is_combo());
        let selected = current.and_then(|m| self.effort.selected(&m.provider, &m.id));
        let configured: Vec<_> = self
            .picker
            .configured
            .iter()
            .filter_map(|s| self.chat.resolve(s).ok())
            .collect();
        for (p, catalog) in self.chat.catalogs() {
            let heading = format!(
                "{} · {}",
                self.chat.name(p).unwrap_or(p),
                account(&self.chat, p)
            );
            let start = models.len();
            let prefix = format!("{p}::");
            let listed = self
                .picker
                .listed
                .get(p)
                .into_iter()
                .flatten()
                .filter_map(|s| s.strip_prefix(&prefix));
            let extra = configured
                .iter()
                .chain(current)
                .filter(|m| m.provider == *p && p != OpenCodeGo::ID)
                .map(|m| m.id.as_str());
            let ids = catalog
                .models
                .iter()
                .flatten()
                .chain(&catalog.default)
                .map(String::as_str)
                .chain(listed)
                .chain(extra);
            for id in ids {
                let selector = format!("{prefix}{id}");
                if id.is_empty()
                    || id.contains('@')
                    || id.chars().any(char::is_control)
                    || !seen.insert(selector.clone())
                    || self.credential_mask().redact(id) != id
                {
                    continue;
                }
                if current.is_some_and(|m| m.provider == *p && m.id == id) {
                    active = Some(models.len());
                }
                let levels = if matches!(p.as_str(), "anthropic" | "openai" | OpenCodeGo::ID) {
                    self.effort.levels(p, id).choices
                } else {
                    Vec::new()
                };
                let carried = selected.as_ref().filter(|level| {
                    current.is_some_and(|m| m.provider == *p) && levels.contains(level)
                });
                let level = self.effort.level(p, id).ok().flatten();
                let default = level.clone().filter(|_| {
                    self.effort.saved(p, id).is_none() && self.effort.selected(p, id).is_none()
                });
                let label = if p == OpenCodeGo::ID {
                    self.effort
                        .go_model(id)
                        .map(|row| self.credential_mask().redact(&row.name))
                } else {
                    None
                };
                let row = Model {
                    heading: heading.clone(),
                    selector: Some(selector),
                    label: label.unwrap_or_else(|| id.into()),
                    current: carried.cloned().or(level),
                    default,
                    levels,
                    ..Default::default()
                };
                if catalog.default.as_deref() == Some(id)
                    && alias(id)
                        .and_then(|name| compatible(&self.chat, name))
                        .is_some()
                {
                    let mut recommended = row.clone();
                    recommended.label = "Default (recommended)".into();
                    recommended.description = id.into();
                    recommended.selector = Some(String::new());
                    models.insert(start, recommended);
                    active = active.map(|i| {
                        if current.is_some_and(|m| m.id == id)
                            && self.picker.picked_default.unwrap_or_else(|| {
                                !self
                                    .picker
                                    .configured
                                    .iter()
                                    .any(|s| s == &format!("{p}::{id}"))
                            })
                        {
                            start
                        } else {
                            i + 1
                        }
                    });
                }
                models.push(row);
            }
            let failed = self.picker.failed.contains(p);
            if failed || models.len() == start {
                let state = if failed && self.picker.no_grant.contains(p) {
                    "OpenCode Go grant unavailable · r to retry or /connect"
                } else if failed {
                    "Catalog unavailable · r to retry"
                } else if self.picker.listed.contains_key(p) {
                    "No eligible models listed."
                } else {
                    "Catalog not loaded · r to reload"
                };
                models.push(Model {
                    heading,
                    label: state.into(),
                    ..Default::default()
                });
            }
        }
        if models.is_empty() {
            models.push(Model {
                label: "Sign in through /connect to load models".into(),
                ..Default::default()
            });
        }
        let choices = Choices::new(
            &self.chat,
            &models,
            &self.picker.listed,
            self.running.is_some(),
        );
        let combos = choices.combo_rows();
        if let Some(name) = self.chat.combo_name() {
            active = combos
                .iter()
                .position(|m| m.label == name)
                .map(|i| models.len() + i);
        }
        models.extend(combos);
        let mut picker = Picker::new(models, choices, active);
        if let Some(p) = provider {
            picker.focus_provider(p);
        }
        self.panel = Some(Panel::ModelPicker(picker));
        // Login and launch stay local. Opening the picker discovers Go without
        // also refreshing other Providers or retrying a failed listing in a loop.
        if provider.is_none()
            && !self.picker.listed.contains_key(OpenCodeGo::ID)
            && !self.picker.failed.contains(OpenCodeGo::ID)
            && self
                .chat
                .catalogs()
                .iter()
                .any(|(p, c)| p == OpenCodeGo::ID && c.models.as_ref().is_some_and(Vec::is_empty))
        {
            self.reload_catalogs(Some(OpenCodeGo::ID));
        }
    }

    pub(super) fn switch_catalog(&mut self, provider: &str, account: Option<&str>) {
        let codex =
            provider == "openai" && (account.is_some() || self.effort.active_codex().is_some());
        self.effort.refresh(provider, BTreeMap::new());
        if provider == OpenCodeGo::ID {
            if !self.chat.has_access(provider) {
                self.effort.refresh_go(Vec::new());
            }
            self.picker.listed.remove(provider);
            self.picker.failed.remove(provider);
            self.picker.no_grant.remove(provider);
        }
        if codex {
            self.picker.listed.remove(provider);
            self.picker.failed.remove(provider);
            if let Some(options) = account.and_then(|id| self.effort.activate_codex(id)) {
                self.picker.listed.insert(provider.to_owned(), options);
            }
        }
    }

    fn reload_catalogs(&mut self, only: Option<&str>) {
        let Some(Panel::ModelPicker(panel)) = &mut self.panel else {
            return;
        };
        let jobs: Vec<_> = self
            .chat
            .catalogs()
            .iter()
            .filter(|(p, _)| only.is_none_or(|id| id == p))
            .map(|(p, _)| (p.clone(), self.chat.catalog_credential(p)))
            .collect();
        let catalogs = self.effort.clone();
        let (tx, results) = std::sync::mpsc::channel();
        let stop = Interrupt::default();
        self.picker.reload = Some(Reload {
            stop: stop.clone(),
            results,
        });
        panel.loading = true;
        #[cfg(test)]
        let scripted = self.picker.scripted;
        std::thread::spawn(move || {
            let mut batch = Vec::new();
            for (provider, selected) in jobs {
                if stop.is_set() {
                    return;
                }
                let codex_account = selected
                    .as_ref()
                    .ok()
                    .and_then(Option::as_ref)
                    .filter(|_| provider == "openai")
                    .and_then(catalog::codex_account)
                    .map(str::to_owned);
                #[cfg(test)]
                if let Some(list) = scripted {
                    let listing = list(&provider, &stop).map(|options| Listing {
                        codex_account,
                        options,
                        ..Listing::default()
                    });
                    batch.push((provider, listing));
                    continue;
                }
                if provider == OpenCodeGo::ID {
                    let listing = selected.ok().flatten().and_then(|key| {
                        let rows = match catalogs.discover_go_for(&key, &stop) {
                            Ok(rows) => rows,
                            Err(error) => {
                                return (error == opencode::device::NO_GO).then(|| Listing {
                                    no_grant: true,
                                    ..Listing::default()
                                })
                            }
                        };
                        Some(Listing {
                            options: rows
                                .iter()
                                .map(|row| format!("{provider}::{}", row.id))
                                .collect(),
                            go: Some((key, rows)),
                            ..Listing::default()
                        })
                    });
                    batch.push((provider, listing));
                    continue;
                }
                let mut effort = BTreeMap::new();
                let listing =
                    catalog::interactive(&provider, &["--refresh"], selected, &stop, &mut effort)
                        .ok()
                        .map(|text| {
                            let prefix = format!("{provider}::");
                            let options = text
                                .lines()
                                .filter_map(|s| s.split_whitespace().next())
                                .filter(|id| id.starts_with(&prefix))
                                .map(str::to_owned)
                                .collect();
                            Listing {
                                codex_account,
                                options,
                                effort,
                                ..Listing::default()
                            }
                        });
                batch.push((provider, listing));
            }
            let _ = tx.send(batch);
        });
    }

    pub(super) fn poll_catalogs(&mut self) -> bool {
        let Some(worker) = &self.picker.reload else {
            return false;
        };
        if !matches!(self.panel, Some(Panel::ModelPicker(_))) {
            self.picker.reload = None;
            return false;
        }
        let batch = match worker.results.try_recv() {
            Ok(batch) => batch,
            Err(super::TryRecvError::Empty) => return false,
            Err(_) => self
                .chat
                .catalogs()
                .iter()
                .map(|(p, _)| (p.clone(), None))
                .collect(),
        };
        self.picker.reload = None;
        for (provider, listing) in batch {
            let no_grant = listing.as_ref().is_some_and(|l| l.no_grant);
            let Some(Listing {
                go,
                options,
                effort,
                codex_account,
                ..
            }) = listing.filter(|_| !no_grant)
            else {
                if provider == OpenCodeGo::ID {
                    self.effort.refresh_go(Vec::new());
                    self.chat.update_listing(&provider, Vec::new());
                    self.picker.listed.remove(&provider);
                }
                if no_grant {
                    self.picker.no_grant.insert(provider.clone());
                } else {
                    self.picker.no_grant.remove(&provider);
                }
                self.picker.failed.insert(provider);
                continue;
            };
            self.picker.failed.remove(&provider);
            if let Some((key, rows)) = go {
                if self
                    .chat
                    .catalog_credential(&provider)
                    .ok()
                    .flatten()
                    .as_ref()
                    != Some(&key)
                {
                    continue;
                }
                self.chat
                    .update_listing(&provider, rows.iter().map(|m| m.id.clone()).collect());
                self.effort.refresh_go_for(&key, rows);
            } else if provider == "antigravity" {
                self.chat.update_listing(
                    &provider,
                    options
                        .iter()
                        .filter_map(|s| s.strip_prefix("antigravity::").map(str::to_owned))
                        .collect(),
                );
            }
            if let Some(account) = codex_account {
                self.effort.refresh_codex(account, options.clone(), effort);
            } else {
                self.effort.refresh(&provider, effort);
            }
            self.picker.listed.insert(provider, options);
        }
        self.effort.switch(self.chat.active());
        let Some(Panel::ModelPicker(old)) = self.panel.take() else {
            return false;
        };
        self.open_model_picker();
        if let Some(Panel::ModelPicker(panel)) = &mut self.panel {
            panel.restore(old);
        }
        true
    }

    pub(super) fn pick_model(&mut self, decision: Decision, transcript: &mut Vec<Entry>) {
        match decision {
            Decision::Changed(action) => {
                let by_key = self.picker.by_key;
                self.open_model_picker();
                self.picker.by_key = by_key;
                if let Some(Panel::ModelPicker(panel)) = &mut self.panel {
                    panel.combo_changed(action, self.chat.combo_name());
                }
                return;
            }
            Decision::Reload => {
                self.reload_catalogs(None);
                return;
            }
            Decision::Stop => {
                self.picker.reload = None;
                if let Some(Panel::ModelPicker(panel)) = &mut self.panel {
                    panel.loading = false;
                }
                return;
            }
            _ => {}
        }
        let line = "/model".to_owned();
        if std::mem::take(&mut self.picker.by_key) && matches!(decision, Decision::Cancel) {
            self.panel = None;
            return;
        }
        self.picker.pending = Some(decision);
        match &self.picker.pending {
            Some(Decision::Cancel) => {
                self.panel = None;
                transcript.push(Entry::Submitted {
                    line,
                    result: vec![self.kept()],
                });
            }
            Some(Decision::Choose { selector, .. }) => {
                let selector = if selector.is_empty() {
                    let Some(id) =
                        sole_anthropic_catalog(&self.chat).and_then(|c| c.default.as_ref())
                    else {
                        return;
                    };
                    format!("anthropic::{id}")
                } else {
                    selector.clone()
                };
                if !selector.starts_with("combo::") {
                    self.panel = None;
                }
                // model-picker-cold-cache-120x40.json, staticOnly. Only the
                // five-minute cache is recorded. Transfer consent never expires.
                let warm = self.usage.cached.as_ref().filter(|(model, finished)| {
                    self.chat.active() == Some(model)
                        && !self.chat.is_combo()
                        && self.running.is_none()
                        && finished.elapsed() < std::time::Duration::from_secs(300)
                });
                if let Some(target) = warm.and_then(|(model, _)| {
                    self.chat
                        .resolve(&selector)
                        .ok()
                        .filter(|target| target.provider == model.provider && target.id != model.id)
                }) {
                    self.panel = Some(Panel::Switch(Switch {
                        drawn: PromptFrame::Pending,
                        reason: SwitchReason::Cache,
                        cancel: None,
                        last_ctrl_d: None,
                        target,
                        line,
                        selector: selector.clone(),
                        focus: 0,
                    }));
                } else {
                    self.model(&selector, line, transcript);
                }
            }
            _ => unreachable!(),
        }
    }

    pub(in crate::adapters::input::tui) fn finish_model_pick(
        &mut self,
        transcript: &mut [Entry],
        composer: &mut Composer,
    ) {
        if self.panel.is_some() {
            return;
        }
        if self.picker.pending.take().is_none() {
            return;
        }
        let Some(Entry::Submitted { line, result }) = transcript.last_mut() else {
            return;
        };
        composer.post_effort(self.picker.post.take());
        self.command(line, result);
    }
}
