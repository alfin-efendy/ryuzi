//! Combo rows and their draft live inside the Model picker. Only confirmation writes.
use super::{keys::Key, model_picker::Model, view, wrap};
use crate::adapters::{input::combos, output::credentials::Protected};
use crate::application::{
    chat::{Chat, CredentialMask},
    combo::{Combo, Strategy, Target},
};
use std::collections::{BTreeMap, HashSet};

const STRATEGIES: [Strategy; 6] = [
    Strategy::Priority,
    Strategy::Weighted,
    Strategy::RoundRobin,
    Strategy::ResetAware,
    Strategy::QuotaShare,
    Strategy::QuotaWeighted,
];

fn label(strategy: Strategy) -> &'static str {
    match strategy {
        Strategy::Priority => "In order (priority)",
        Strategy::Weighted => "Weighted",
        Strategy::RoundRobin => "Round robin",
        Strategy::ResetAware => "Reset aware",
        Strategy::QuotaShare => "Quota share",
        Strategy::QuotaWeighted => "Quota weighted",
    }
}

/// The Advanced row after the strategies that switches `continueTurn`.
const CONTINUE_TURN: usize = STRATEGIES.len();
const CONTINUE_TURN_HELP: &str = "Continue a Turn on the next target when this one runs out or is refused. The conversation so far is sent to that target.";

fn continue_turn(combo: &Combo) -> &'static str {
    if combo.continue_turn {
        " · Continue Turn"
    } else {
        ""
    }
}

fn weighted(strategy: Strategy) -> bool {
    matches!(
        strategy,
        Strategy::Weighted | Strategy::QuotaShare | Strategy::QuotaWeighted
    )
}

#[derive(Clone)]
struct Member {
    target: Target,
    text: String,
    unavailable: bool,
}

impl Member {
    fn matches(&self, t: &Target) -> bool {
        self.target.provider == t.provider
            && self.target.account == t.account
            && self.target.model == t.model
    }
}

pub(super) struct Choices {
    members: Vec<Member>,
    accounts: HashSet<(String, String)>,
    unloaded: HashSet<String>,
    saved: BTreeMap<String, Combo>,
    mask: CredentialMask,
    occupied: bool,
}

impl Choices {
    pub fn new(
        chat: &Chat,
        models: &[Model],
        listed: &BTreeMap<String, Vec<String>>,
        running: bool,
    ) -> Self {
        let mask = chat.credential_mask().clone();
        let mut members = Vec::new();
        let mut saved_accounts = HashSet::new();
        let mut unloaded = HashSet::new();
        let store = Protected::open();
        let saved = combos::read().unwrap_or_default();
        for p in ["anthropic", "openai", "antigravity"] {
            if saved
                .values()
                .any(|c| c.targets.iter().any(|t| t.provider == p))
                && !chat.catalogs().iter().any(|(id, _)| id == p)
            {
                unloaded.insert(p.to_owned());
                saved_accounts.extend(
                    store
                        .accounts(p)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|a| (p.to_owned(), a.id)),
                );
            }
        }
        for (p, catalog) in chat.catalogs() {
            let provider = chat.name(p).unwrap_or(p);
            if !listed.contains_key(p)
                && catalog.default.is_none()
                && catalog.models.as_ref().is_none_or(Vec::is_empty)
            {
                unloaded.insert(p.clone());
            }
            let public = p == "opencode-free";
            let mut accounts = Vec::new();
            if public {
                accounts.push((None, "Public".to_owned()));
            } else if matches!(p.as_str(), "anthropic" | "openai" | "antigravity") {
                let current = chat
                    .credential(p)
                    .ok()
                    .flatten()
                    .and_then(|(key, _)| key.account_id);
                accounts.extend(
                    store
                        .accounts(p)
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|a| a.id != "default")
                        .map(|a| (Some(a.id), mask.redact(&a.label))),
                );
                accounts.sort_by_key(|(id, _)| *id != current);
                saved_accounts.extend(
                    accounts
                        .iter()
                        .filter_map(|(id, _)| Some((p.clone(), id.clone()?))),
                );
            }
            let prefix = format!("{p}::");
            for selector in models.iter().filter_map(|m| m.selector.as_deref()) {
                let Some(id) = selector.strip_prefix(&prefix) else {
                    continue;
                };
                // A configured or previously active ID may still be in the picker after removal.
                let present = listed.get(p).map_or_else(
                    || {
                        catalog.default.as_deref() == Some(id)
                            || catalog
                                .models
                                .as_ref()
                                .is_none_or(|ids| ids.iter().any(|m| m == id))
                    },
                    |ids| ids.iter().any(|s| s == selector),
                );
                if !present || id.starts_with("combo::") {
                    continue;
                }
                let mut add = |account, name: &str, unavailable| {
                    members.push(Member {
                        target: Target {
                            provider: p.clone(),
                            model: id.into(),
                            account,
                            weight: 1,
                        },
                        text: format!("{provider} / {id} · {name}"),
                        unavailable,
                    })
                };
                if accounts.is_empty() {
                    add(None, "Saved account required", true);
                }
                for (account, name) in &accounts {
                    add(account.clone(), name, false);
                }
            }
        }
        Self {
            members,
            saved,
            accounts: saved_accounts,
            unloaded,
            mask,
            occupied: running || !chat.history().is_empty(),
        }
    }

    fn missing(&self, t: &Target) -> Option<&'static str> {
        if self.members.iter().any(|m| !m.unavailable && m.matches(t)) {
            None
        } else if t.provider != "opencode-free"
            && !t
                .account
                .as_ref()
                .is_some_and(|id| self.accounts.contains(&(t.provider.clone(), id.clone())))
        {
            Some("Missing account")
        } else if self.unloaded.contains(&t.provider) {
            Some("Catalog not loaded · r to reload")
        } else {
            Some("Model unavailable")
        }
    }

    pub fn combo_rows(&self) -> Vec<Model> {
        let mut rows = Vec::new();
        for combo in self.saved.values() {
            if !combos::valid_name(&combo.name) || self.mask.redact(&combo.name) != combo.name {
                continue;
            }
            let n = combo.targets.len();
            let noun = if n == 1 { "member" } else { "members" };
            let mut description = format!(
                "{n} {noun} · {}{}",
                label(combo.strategy),
                continue_turn(combo)
            );
            let missing = combo.targets.iter().find_map(|t| self.missing(t));
            if let Some(reason) = missing {
                description.push_str(&format!(" · {reason} · e to repair"));
            }
            if self.occupied {
                description.push_str(" · Requires an empty Session");
            }
            rows.push(Model {
                heading: "Combos".into(),
                selector: Some(format!("combo::{}", combo.name)),
                label: combo.name.clone(),
                description,
                blocked: missing.is_some() || self.occupied,
                ..Default::default()
            });
        }
        rows.push(Model {
            heading: "Combos".into(),
            selector: Some("combo::".into()),
            label: "New combo…".into(),
            ..Default::default()
        });
        rows
    }

    pub fn get(&self, name: &str) -> Option<&Combo> {
        self.saved.get(name)
    }

    pub fn open(&self, name: &str, remove: bool) -> Builder {
        let original = self.saved.get(name);
        let draft = original.cloned().unwrap_or_else(|| Combo {
            name: String::new(),
            strategy: Strategy::Priority,
            targets: Vec::new(),
            continue_turn: false,
        });
        let mut members = self.members.clone();
        for target in &draft.targets {
            if let Some(reason) = self.missing(target) {
                members.retain(|m| !m.matches(target));
                members.push(Member {
                    target: target.clone(),
                    text: format!("{reason} · Space to remove"),
                    unavailable: true,
                });
            }
        }
        Builder {
            original: original.cloned(),
            draft,
            members,
            step: if remove {
                Step::Remove(false)
            } else {
                Step::Draft
            },
            focus: 0,
            error: None,
            names: self.saved.keys().cloned().collect(),
            mask: self.mask.clone(),
        }
    }
}

pub(super) enum Action {
    Stay,
    Back,
    Saved(String),
    Removed(String),
    Stale(combos::Stale),
}

enum Step {
    Draft,
    Strategy(usize),
    Weights {
        strategy: Strategy,
        values: Vec<String>,
        index: usize,
    },
    Review {
        billing: &'static str,
        scroll: usize,
    },
    Remove(bool),
}

pub(super) struct Builder {
    original: Option<Combo>,
    draft: Combo,
    members: Vec<Member>,
    names: Vec<String>,
    mask: CredentialMask,
    step: Step,
    focus: usize,
    error: Option<&'static str>,
}

impl Builder {
    fn name_error(&self) -> Option<&'static str> {
        let name = &self.draft.name;
        if name.is_empty() {
            Some("Enter a name.")
        } else if !combos::valid_name(name) || self.mask.redact(name) != *name {
            Some("Choose another name.")
        } else if self.original.as_ref().map(|c| &c.name) != Some(name) && self.names.contains(name)
        {
            Some("Name already taken.")
        } else {
            None
        }
    }

    pub fn paste(&mut self, text: &str) {
        match &mut self.step {
            Step::Draft if self.focus == 0 => {
                if text
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
                {
                    self.draft.name.push_str(text);
                    self.error = None;
                } else {
                    self.error = Some("Use letters, digits, dots, underscores or hyphens.");
                }
            }
            Step::Weights { values, index, .. } if text.bytes().all(|b| b.is_ascii_digit()) => {
                values[*index].push_str(text);
                self.error = None;
            }
            _ => {}
        }
    }

    fn member(&self, t: &Target) -> &Member {
        self.members
            .iter()
            .find(|m| m.matches(t))
            .expect("draft includes unavailable members")
    }

    fn review(&mut self) {
        if let Some(error) = self.name_error() {
            self.focus = 0;
            self.error = Some(error);
        } else if self.draft.targets.len() < 2 {
            self.error = Some("Choose at least two members.");
        } else if self
            .draft
            .targets
            .iter()
            .any(|t| self.member(t).unavailable)
        {
            self.error = Some("Remove unavailable members first.");
        } else if let Ok(keys) = combos::credentials(&self.draft) {
            self.step = Step::Review {
                billing: view::billing(Chat::combo_billing(&self.draft, &keys)),
                scroll: 0,
            };
        } else {
            self.error = Some("Member account unavailable. Check saved accounts.");
        }
    }

    fn save(&mut self) -> Action {
        if combos::credentials(&self.draft).is_err() {
            self.error = Some("Member account unavailable.");
        } else {
            match combos::save(&self.draft, self.original.as_ref()) {
                Ok(None) => return Action::Saved(self.draft.name.clone()),
                Ok(Some(reason)) => return Action::Stale(reason),
                Err(_) => self.error = Some("Could not save. Check the name and user settings."),
            }
        }
        Action::Stay
    }

    pub fn key(&mut self, key: Key) -> Action {
        self.error = None;
        match &mut self.step {
            Step::Remove(remove) => match key {
                Key::Up | Key::Down => *remove = !*remove,
                Key::Esc => return Action::Back,
                Key::Enter if !*remove => return Action::Back,
                Key::Enter => match combos::delete(&self.draft) {
                    Ok(None) => return Action::Removed(self.draft.name.clone()),
                    Ok(Some(reason)) => return Action::Stale(reason),
                    Err(_) => self.error = Some("Could not remove Combo. Check user settings."),
                },
                _ => {}
            },
            Step::Review { scroll, .. } => match key {
                Key::Esc => self.step = Step::Draft,
                Key::Enter => return self.save(),
                Key::Up => *scroll = scroll.saturating_sub(1),
                Key::Down => *scroll = (*scroll + 1).min(self.draft.targets.len() - 1),
                _ => {}
            },
            Step::Strategy(i) => match key {
                Key::Esc => self.step = Step::Draft,
                Key::Up => *i = (*i + CONTINUE_TURN) % (CONTINUE_TURN + 1),
                Key::Down => *i = (*i + 1) % (CONTINUE_TURN + 1),
                Key::Enter if *i == CONTINUE_TURN => {
                    self.draft.continue_turn = !self.draft.continue_turn;
                }
                Key::Enter => {
                    let strategy = STRATEGIES[*i];
                    if weighted(strategy) && !self.draft.targets.is_empty() {
                        self.step = Step::Weights {
                            strategy,
                            values: self
                                .draft
                                .targets
                                .iter()
                                .map(|t| t.weight.to_string())
                                .collect(),
                            index: 0,
                        };
                    } else {
                        self.draft.strategy = strategy;
                        self.step = Step::Draft;
                    }
                }
                _ => {}
            },
            Step::Weights {
                strategy,
                values,
                index,
            } => match key {
                Key::Esc => {
                    self.step =
                        Step::Strategy(STRATEGIES.iter().position(|s| s == strategy).unwrap())
                }
                Key::Char(c) if c.is_ascii_digit() => values[*index].push(c),
                Key::Backspace => {
                    values[*index].pop();
                }
                Key::Up => *index = index.saturating_sub(1),
                Key::Enter | Key::Down => {
                    if !values[*index].parse::<u64>().is_ok_and(|v| v > 0) {
                        self.error = Some("Enter a positive whole number.");
                    } else if *index + 1 < values.len() {
                        *index += 1;
                    } else if key == Key::Enter {
                        self.draft.strategy = *strategy;
                        for (t, value) in self.draft.targets.iter_mut().zip(values) {
                            t.weight = value.parse().unwrap();
                        }
                        self.step = Step::Draft;
                    }
                }
                _ => {}
            },
            Step::Draft => {
                let last = self.members.len() + 2;
                match key {
                    Key::Esc => return Action::Back,
                    Key::Char(c) if self.focus == 0 => self.paste(&c.to_string()),
                    Key::Backspace if self.focus == 0 => {
                        self.draft.name.pop();
                    }
                    Key::Enter | Key::Down | Key::Up
                        if self.focus == 0 && self.name_error().is_some() =>
                    {
                        self.error = self.name_error()
                    }
                    Key::Up => self.focus = (self.focus + last) % (last + 1),
                    Key::Down => self.focus = (self.focus + 1) % (last + 1),
                    Key::Enter if self.focus == 0 => self.focus = 1,
                    Key::Enter if self.focus == last => self.review(),
                    Key::Enter if self.focus == last - 1 => {
                        self.step = Step::Strategy(
                            STRATEGIES
                                .iter()
                                .position(|s| *s == self.draft.strategy)
                                .unwrap(),
                        );
                    }
                    Key::Char(c @ (' ' | '+' | '-')) if self.focus <= self.members.len() => {
                        let m = &self.members[self.focus - 1];
                        let targets = &mut self.draft.targets;
                        match (c, targets.iter().position(|t| m.matches(t))) {
                            (' ', Some(i)) => {
                                targets.remove(i);
                            }
                            (' ', None) if m.unavailable => {
                                self.error = Some("Choose an available member.")
                            }
                            (' ', None) => targets.push(m.target.clone()),
                            ('+', Some(i)) if i + 1 < targets.len() => targets.swap(i, i + 1),
                            ('-', Some(i)) if i > 0 => targets.swap(i, i - 1),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
        Action::Stay
    }

    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let mut body = Vec::new();
        let mut focus = 0;
        let mut row = |focused: bool, text: String| {
            let mark = if focused {
                focus = body.len();
                "❯"
            } else {
                " "
            };
            let error = if focused {
                self.error.map(|e| format!(" · {e}")).unwrap_or_default()
            } else {
                String::new()
            };
            body.extend(wrap::graphemes(
                &format!("  {mark} {text}{error}"),
                width.max(1),
            ));
        };
        let (title, hint) = match &self.step {
            Step::Draft => {
                let caret = if self.focus == 0 { "▏" } else { "" };
                row(
                    self.focus == 0,
                    format!("Name  {}{caret}", self.mask.redact(&self.draft.name)),
                );
                row(false, "Members".into());
                if self.members.is_empty() {
                    row(false, "Sign in or reload catalogs to add members.".into());
                }
                for (i, m) in self.members.iter().enumerate() {
                    let pos = self.draft.targets.iter().position(|t| m.matches(t));
                    let tick = pos.map_or_else(|| " ".into(), |n| (n + 1).to_string());
                    let weight = pos
                        .filter(|_| weighted(self.draft.strategy))
                        .map(|n| format!(" · weight {}", self.draft.targets[n].weight))
                        .unwrap_or_default();
                    row(self.focus == i + 1, format!("[{tick}] {}{weight}", m.text));
                }
                row(
                    self.focus == self.members.len() + 1,
                    format!(
                        "Advanced › {}{}",
                        label(self.draft.strategy),
                        continue_turn(&self.draft)
                    ),
                );
                row(self.focus == self.members.len() + 2, "Save combo".into());
                let title = if self.original.is_some() {
                    "Edit combo"
                } else {
                    "New combo"
                };
                (
                    title.to_owned(),
                    "↑/↓ move · Space tick · + later · - earlier · Enter open or save · Esc back",
                )
            }
            Step::Strategy(index) => {
                for (i, s) in STRATEGIES.iter().enumerate() {
                    let tick = if *s == self.draft.strategy {
                        " ✔"
                    } else {
                        ""
                    };
                    row(*index == i, format!("{}{tick}", label(*s)));
                }
                let state = if self.draft.continue_turn {
                    "On"
                } else {
                    "Off"
                };
                row(*index == CONTINUE_TURN, format!("Continue Turn › {state}"));
                row(false, format!("  {CONTINUE_TURN_HELP}"));
                (
                    "Combo strategy".into(),
                    "↑/↓ move · Enter choose · Esc back",
                )
            }
            Step::Weights {
                strategy,
                values,
                index,
            } => {
                for (i, t) in self.draft.targets.iter().enumerate() {
                    let caret = if i == *index { "▏" } else { "" };
                    row(
                        i == *index,
                        format!("{}  {}{caret}", self.member(t).text, values[i]),
                    );
                }
                let hint = if *strategy == Strategy::QuotaWeighted {
                    "Weights saved · Routing uses quota · Enter next · Esc back"
                } else {
                    "↑/↓ move · Enter next or finish · Esc back"
                };
                (format!("{} · Member weights", label(*strategy)), hint)
            }
            Step::Review { billing, scroll } => {
                for (i, t) in self.draft.targets.iter().enumerate() {
                    let weight = if weighted(self.draft.strategy) {
                        format!(" · weight {}", t.weight)
                    } else {
                        String::new()
                    };
                    row(
                        i == *scroll,
                        format!("{}. {}{weight}", i + 1, self.member(t).text),
                    );
                }
                (
                    format!(
                        "Save combo {} for this user? · {}{} · {billing}",
                        self.draft.name,
                        label(self.draft.strategy),
                        continue_turn(&self.draft)
                    ),
                    "↑/↓ review recipients · Enter save · Esc back",
                )
            }
            Step::Remove(remove) => {
                row(!*remove, "Keep".into());
                row(*remove, "Remove".into());
                (
                    format!("Remove combo {}?", self.draft.name),
                    "↑/↓ move · Enter choose · Esc back",
                )
            }
        };
        let mut rows = vec!["▔".repeat(width)];
        rows.extend(wrap::graphemes(&format!("  {title}"), width.max(1)));
        let footer = wrap::graphemes(&format!("  {hint}"), width.max(1));
        let room = height.saturating_sub(rows.len() + footer.len() + 1).max(1);
        let first = focus
            .saturating_sub(room / 2)
            .min(body.len().saturating_sub(room));
        rows.extend(body.into_iter().skip(first).take(room));
        rows.extend(footer);
        rows
    }
}
