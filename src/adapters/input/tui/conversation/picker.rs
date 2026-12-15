//! Adapt the shell's in-memory catalogs to /model. Only a completed command
//! reaches the journal, including when the existing switch question intervenes.
use std::collections::{BTreeMap, HashSet};

use super::super::model_picker::{display, Decision, Model, Picker};
use super::super::{Composer, ModelSources};
use super::{Conversation, Entry, ModelRef, Panel, PromptFrame, Switch, SwitchReason};

#[derive(Default)]
pub(super) struct State {
    configured: Vec<String>,
    pub(super) listed: BTreeMap<String, Vec<String>>,
    pending: Option<Decision>,
}

impl Conversation {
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

    pub(super) fn open_model_picker(&mut self) {
        self.picker.pending = None;
        let mut models = Vec::new();
        let mut active = None;
        let mut seen = HashSet::new();
        let current = self.chat.active();
        let selected = current.and_then(|m| self.effort.selected(&m.provider, &m.id));
        let mut add = |model: ModelRef| {
            let selector = model.qualified();
            if model.id.is_empty() || !seen.insert(selector.clone()) {
                return;
            }
            if Some(&model) == current && !self.chat.is_combo() {
                active = Some(models.len());
            }
            let provider = &model.provider;
            let levels = if matches!(provider.as_str(), "anthropic" | "openai") {
                self.effort.levels(provider, &model.id).choices
            } else {
                Vec::new()
            };
            let default = self
                .effort
                .level(provider, &model.id)
                .ok()
                .flatten()
                .filter(|_| self.effort.selected(provider, &model.id).is_none());
            let carried = selected.as_ref().filter(|level| {
                current.is_some_and(|m| m.provider == *provider) && levels.contains(level)
            });
            models.push(Model {
                selector,
                description: self.chat.name(provider).unwrap_or(provider).to_owned(),
                label: model.id,
                current: carried.cloned().or_else(|| default.clone()),
                default,
                levels,
            });
        };
        for (provider, catalog) in self.chat.catalogs() {
            for id in catalog.models.iter().flatten().chain(&catalog.default) {
                add(ModelRef {
                    provider: provider.clone(),
                    id: id.clone(),
                });
            }
        }
        // Some Providers accept qualified IDs without enumerating them at login.
        for selector in self
            .picker
            .listed
            .values()
            .flatten()
            .chain(&self.picker.configured)
        {
            if let Ok(model) = self.chat.resolve(selector) {
                add(model);
            }
        }
        if let Some(model) = current {
            if self.chat.resolve(&model.qualified()).is_ok() {
                add(model.clone());
            }
        }
        self.panel = Some(Panel::ModelPicker(Picker::new(models, active)));
    }

    pub(super) fn pick_model(&mut self, decision: Decision, transcript: &mut Vec<Entry>) {
        self.panel = None;
        let line = "/model".to_owned();
        match &decision {
            Decision::Cancel => transcript.push(Entry::Submitted {
                line,
                result: vec![self.kept()],
            }),
            Decision::Choose(selector, _) => {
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
                        .resolve(selector)
                        .ok()
                        .filter(|target| target.provider == model.provider && target.id != model.id)
                }) {
                    self.panel = Some(Panel::Switch(Switch {
                        drawn: PromptFrame::Pending,
                        reason: SwitchReason::Cache,
                        target,
                        line,
                        selector: selector.clone(),
                        focus: 0,
                    }));
                } else {
                    self.model(selector, line, transcript);
                }
            }
        }
        self.picker.pending = Some(decision);
    }

    pub(in crate::adapters::input::tui) fn finish_model_pick(
        &mut self,
        transcript: &mut [Entry],
        composer: &mut Composer,
    ) {
        if self.panel.is_some() {
            return;
        }
        let Some(decision) = self.picker.pending.take() else {
            return;
        };
        let Some(Entry::Submitted { line, result }) = transcript.last_mut() else {
            return;
        };
        let mut notice = None;
        if let Decision::Choose(selector, Some(level)) = decision {
            if self
                .chat
                .active()
                .is_some_and(|m| m.qualified() == selector)
                && !self.chat.is_combo()
            {
                let mut receipt = Vec::new();
                self.effort(&level, line.clone(), &mut receipt);
                if let Some(Entry::Submitted { result: effort, .. }) = receipt.pop() {
                    result.extend(effort);
                }
                let (icon, _) = display(&level);
                notice = Some(format!("{icon}{level} · /effort"));
            }
        }
        composer.after_picker(notice);
        self.command(line, result);
    }
}
