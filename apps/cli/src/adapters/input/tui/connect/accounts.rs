//! Saved accounts and approved environment access for one Provider.
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use super::super::{keys::Key, wrap};
use crate::adapters::output::credentials::{label_ok, Account, Change, Protect, Protected};
use crate::adapters::output::{catalog, enrollment, opencode::OpenCodeGo};
use crate::application::chat::{Chat, Credential, Source};
use crate::application::retry::Interrupt;

pub struct Panel {
    pub provider: String,
    pub line: String,
    name: String,
    saved: Vec<Account>,
    environment: Option<String>,
    /// Whether a limit lets the Session go on with the other accounts (ADR 0101).
    switches: bool,
    current: Option<String>,
    using_environment: bool,
    focus: usize,
    mode: Mode,
    notice: Option<String>,
    #[cfg(test)]
    pub script: Option<std::sync::Arc<dyn crate::application::chat::Provider>>,
}

enum Mode {
    List,
    Rename(String),
    Remove(bool),
    Checking(Interrupt, Receiver<bool>),
}

#[derive(Clone, Copy)]
pub struct Choice {
    pub focus: usize,
    pub scope: Scope,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Default,
    Session,
    Environment,
}

pub enum Action {
    Back,
    Add,
    Use(String, Credential, Choice),
    Removed { id: String, route_removed: bool },
    Stay,
}

impl Panel {
    pub fn new(chat: &Chat, provider: &str, store: &Protected<impl Protect>, line: String) -> Self {
        let accounts = store.accounts(provider);
        let notice = accounts
            .is_err()
            .then(|| "Could not read saved accounts.".into());
        let active = chat
            .has_access(provider)
            .then(|| chat.credential(provider).ok().flatten())
            .flatten();
        let using_environment = matches!(active, Some((_, Source::Environment(_))));
        Self {
            provider: provider.into(),
            line,
            name: chat.name(provider).unwrap_or(provider).into(),
            saved: accounts.unwrap_or_default(),
            environment: chat
                .environment_variable(provider)
                .filter(|name| *name != "public")
                .map(str::to_owned),
            switches: store.switches(provider),
            current: active.and_then(|(key, _)| key.account_id),
            using_environment,
            focus: 0,
            mode: Mode::List,
            notice,
            #[cfg(test)]
            script: None,
        }
    }

    /// The row of the switch, once an account is saved.
    fn switch_index(&self) -> Option<usize> {
        let after = self.saved.len() + usize::from(self.environment.is_some());
        (!self.saved.is_empty()).then_some(after)
    }

    fn add_index(&self) -> usize {
        self.saved.len()
            + usize::from(self.environment.is_some())
            + usize::from(self.switch_index().is_some())
    }

    pub fn focus_add(&mut self) {
        self.focus = self.add_index();
    }

    pub fn restore_focus(&mut self, focus: usize) {
        self.focus = focus.min(self.add_index());
    }

    pub fn paste(&mut self, text: &str) {
        if let Mode::Rename(input) = &mut self.mode {
            if text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                && input.len() + text.len() <= 64
            {
                input.push_str(text);
                self.notice = None;
            } else {
                self.notice =
                    Some("Use up to 64 letters, digits, dots, underscores or hyphens.".into());
            }
        }
    }

    pub fn key(
        &mut self,
        key: Key,
        chat: &mut Chat,
        store: &mut Protected<impl Protect>,
    ) -> Action {
        // The store's mutations address labels. A second session may have
        // reassigned this label while the confirmation was on screen.
        let committing = matches!(
            (&self.mode, key),
            (Mode::Remove(true) | Mode::Rename(_), Key::Enter)
                | (Mode::List, Key::Enter | Key::Char('s' | 'c'))
        );
        if committing
            && self.saved.get(self.focus).is_some_and(|row| {
                !store
                    .accounts(&self.provider)
                    .is_ok_and(|rows| rows.iter().any(|a| a.id == row.id && a.label == row.label))
            })
        {
            *self = Self::new(chat, &self.provider, store, self.line.clone());
            self.notice = Some("Saved accounts changed. Choose an account again.".into());
            return Action::Stay;
        }
        let add = self.add_index();
        let switch = self.switch_index();
        let count = add + 1;
        match &mut self.mode {
            Mode::Checking(stop, _) => {
                if key == Key::Esc {
                    stop.set();
                    self.mode = Mode::List;
                }
            }
            Mode::Rename(input) => match key {
                Key::Esc => {
                    self.mode = Mode::List;
                    self.notice = None;
                }
                Key::Char(c) => self.paste(&c.to_string()),
                Key::Backspace => {
                    input.pop();
                    self.notice = None;
                }
                Key::Enter => {
                    let row = &mut self.saved[self.focus];
                    if let Err(error) = label_ok(input) {
                        self.notice = Some(error.0);
                    } else if row.label == *input {
                        self.mode = Mode::List;
                        self.notice = None;
                    } else if store
                        .change(&self.provider, Change::Rename(&row.label, input))
                        .is_ok()
                    {
                        chat.account_renamed(&self.provider, &row.id, input);
                        row.label = std::mem::take(input);
                        self.mode = Mode::List;
                        self.notice = None;
                    } else {
                        self.notice = Some(
                            "Could not rename. Check whether the label already exists.".into(),
                        );
                    }
                }
                _ => {}
            },
            Mode::Remove(remove) => match key {
                Key::Up | Key::Down => *remove = !*remove,
                Key::Enter if *remove => {
                    let label = self.saved[self.focus].label.clone();
                    self.mode = Mode::List;
                    // A subscription sign-in is revoked before the local delete.
                    if let Ok(warning) = enrollment::logout(store, &self.provider, &label) {
                        let removed = self.saved.remove(self.focus);
                        let route_removed = chat.account_removed(&self.provider, &removed.id);
                        let done = if route_removed {
                            self.current = None;
                            self.using_environment = false;
                            format!("No account in use for {} in this Session.", self.name)
                        } else {
                            format!("Removed saved sign-in for {}.", removed.label)
                        };
                        self.notice = Some(match warning {
                            Some(warning) => format!("{warning} {done}"),
                            None => done,
                        });
                        return Action::Removed {
                            id: removed.id,
                            route_removed,
                        };
                    }
                    self.notice = Some("Could not remove the saved sign-in.".into());
                }
                Key::Enter | Key::Esc => self.mode = Mode::List,
                _ => {}
            },
            Mode::List => match key {
                Key::Esc => return Action::Back,
                Key::Up | Key::Down => {
                    self.focus = (self.focus + if key == Key::Up { count - 1 } else { 1 }) % count;
                    self.notice = None;
                }
                Key::Enter if self.focus == add => return Action::Add,
                _ if self.focus == add => {}
                Key::Enter if switch == Some(self.focus) => {
                    self.notice = match store.switch(&self.provider, !self.switches) {
                        Ok(()) => None,
                        Err(_) => Some("Could not save the setting.".into()),
                    };
                    self.switches = store.switches(&self.provider);
                }
                _ if switch == Some(self.focus) => {}
                _ if self.focus == self.saved.len() => {
                    let Some(credential) = chat.environment_credential(&self.provider) else {
                        self.notice = Some("Environment key unavailable.".into());
                        return Action::Stay;
                    };
                    match key {
                        Key::Char('c') => {
                            self.notice = None;
                            self.check(credential.clone());
                        }
                        Key::Enter | Key::Char('s') => {
                            return Action::Use(
                                "Environment key".into(),
                                credential.clone(),
                                Choice {
                                    focus: self.focus,
                                    scope: Scope::Environment,
                                },
                            )
                        }
                        _ => {}
                    }
                }
                Key::Char('n') => {
                    self.notice = None;
                    self.mode = Mode::Rename(String::new());
                }
                Key::Char('d') => {
                    self.notice = None;
                    self.mode = Mode::Remove(false);
                }
                Key::Enter | Key::Char('s' | 'c') => {
                    let account = &self.saved[self.focus];
                    self.notice = None;
                    match store.by_id(&self.provider, &account.id) {
                        Err(_) => self.notice = Some("Could not load the saved account.".into()),
                        Ok(credential) if key == Key::Char('c') => self.check(credential),
                        Ok(credential) => {
                            return Action::Use(
                                account.label.clone(),
                                credential,
                                Choice {
                                    focus: self.focus,
                                    scope: if key == Key::Enter {
                                        Scope::Default
                                    } else {
                                        Scope::Session
                                    },
                                },
                            )
                        }
                    }
                }
                _ => {}
            },
        }
        Action::Stay
    }

    fn check(&mut self, credential: Credential) {
        let (tx, result) = mpsc::channel();
        let stop = Interrupt::default();
        self.mode = Mode::Checking(stop.clone(), result);
        let provider = self.provider.clone();
        #[cfg(test)]
        let script = self.script.clone();
        thread::spawn(move || {
            #[cfg(test)]
            if let Some(script) = script {
                let _ = tx.send(script.connect(&credential).is_ok());
                return;
            }
            let result = catalog::interactive(
                &provider,
                &["--connection"],
                Ok(Some(credential)),
                &stop,
                &mut Default::default(),
            );
            let _ = tx.send(result.is_ok());
        });
    }

    pub fn checking(&self) -> bool {
        matches!(self.mode, Mode::Checking(..))
    }

    pub fn poll(&mut self) -> bool {
        let Mode::Checking(_, result) = &self.mode else {
            return false;
        };
        let status = match result.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(true) => "connection OK.",
            _ => "connection failed.",
        };
        let label = self
            .saved
            .get(self.focus)
            .map_or("Environment key", |a| &a.label);
        self.notice = Some(format!("{label} · {status}"));
        self.mode = Mode::List;
        true
    }

    pub fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width), "  Login".into(), String::new()];
        let notice = self
            .notice
            .iter()
            .flat_map(|message| wrap::graphemes(&format!("  {message}"), width))
            .collect::<Vec<_>>();
        match &self.mode {
            Mode::Rename(input) => {
                rows.push(format!(
                    "  Rename account · {}",
                    self.saved[self.focus].label
                ));
                rows.push(format!("  ❯ Account label  {input}▏"));
                rows.push("  Enter to rename · Esc to go back".into());
            }
            Mode::Remove(remove) => {
                rows[0] = "─".repeat(width);
                rows.push(format!(
                    "  Remove saved sign-in for {}?",
                    self.saved[self.focus].label
                ));
                rows.push(format!("  {} Keep", if *remove { ' ' } else { '❯' }));
                rows.push(format!("  {} Remove", if *remove { '❯' } else { ' ' }));
                rows.push("  ↑/↓ to move · Enter to select · Esc to go back".into());
            }
            Mode::List | Mode::Checking(..) => {
                rows.extend(wrap::graphemes(&format!("  {} accounts", self.name), width));
                let mut items = Vec::new();
                let mut focused = 0;
                for (i, account) in self.saved.iter().enumerate() {
                    let kind = match (self.provider.as_str(), account.method) {
                        (_, "api_key") => "API key",
                        ("anthropic", _) => "Claude subscription",
                        ("openai", "plan") => "Codex subscription",
                        ("antigravity", _) => "Antigravity subscription",
                        ("opencode-go", _) => "OpenCode account",
                        _ => "Browser sign-in",
                    };
                    let mut label = format!("{} · {kind}", account.label);
                    if self.current.as_ref() == Some(&account.id) {
                        label.push_str(" · ✔ In use here");
                    }
                    if account.default {
                        label.push_str(" · User default");
                    }
                    if self.focus == i {
                        focused = items.len();
                    }
                    items.extend(wrap::graphemes(&self.numbered(i, &label), width));
                }
                if let Some(variable) = &self.environment {
                    if self.focus == self.saved.len() {
                        focused = items.len();
                    }
                    let mark = if self.using_environment {
                        " · ✔ In use here"
                    } else {
                        ""
                    };
                    items.extend(wrap::graphemes(
                        &self.numbered(
                            self.saved.len(),
                            &format!("Environment key · {variable}{mark}"),
                        ),
                        width,
                    ));
                }
                if let Some(switch) = self.switch_index() {
                    if self.focus == switch {
                        focused = items.len();
                    }
                    let state = if self.switches { "On" } else { "Off" };
                    let label = format!("When an account reaches its limit › {state}");
                    items.extend(wrap::graphemes(&self.numbered(switch, &label), width));
                }
                if self.focus == self.add_index() {
                    focused = items.len();
                }
                items.extend(wrap::graphemes(
                    &self.numbered(self.add_index(), "Add account"),
                    width,
                ));
                let hints = if self.checking() {
                    vec![
                        format!("  Checking {}…", self.name),
                        "  Esc to go back".into(),
                    ]
                } else if self.focus == self.add_index() {
                    vec!["  ↑/↓ to move · Enter to add · Esc to go back".into()]
                } else if self.switch_index() == Some(self.focus) {
                    self.switch_help(width)
                } else if self.focus == self.saved.len() {
                    vec![
                        "  ↑/↓ to move · Enter to use this Session".into(),
                        "  c to check connection · Esc to go back".into(),
                    ]
                } else {
                    vec![
                        "  ↑/↓ to move · Enter to use and set default · s to use this Session only"
                            .into(),
                        "  n to rename · d to remove · c to check connection · Esc to go back"
                            .into(),
                    ]
                };
                let footer: Vec<_> = hints
                    .iter()
                    .flat_map(|s| wrap::graphemes(s, width))
                    .collect();
                let room = height
                    .saturating_sub(rows.len() + footer.len() + notice.len() + 2)
                    .max(1);
                let start = focused
                    .saturating_sub(room / 2)
                    .min(items.len().saturating_sub(room));
                rows.extend(items.into_iter().skip(start).take(room));
                rows.extend(footer);
                rows.extend(notice);
                return rows;
            }
        }
        rows.into_iter()
            .flat_map(|row| wrap::graphemes(&row, width))
            .chain(notice)
            .collect()
    }

    /// What the switch does when it is on, and what it allows.
    fn switch_help(&self, width: usize) -> Vec<String> {
        let mut text = format!(
            "On: this conversation, and the sub-agents' own, go on with the other saved {} \
             accounts, one after the other, and wait when all are used up.",
            self.name
        );
        // A personal key of OpenCode Go belongs to a subscription.
        let keys = self.provider != OpenCodeGo::ID;
        if keys && self.saved.iter().any(|account| account.method == "api_key") {
            text.push_str(" An API key is billed by use and is passed over.");
        }
        let lines = wrap::words(&text, width.saturating_sub(4));
        let mut help: Vec<String> = lines.iter().map(|line| format!("  {line}")).collect();
        help.push("  ↑/↓ to move · Enter to switch · Esc to go back".into());
        help
    }

    fn numbered(&self, i: usize, label: &str) -> String {
        let marker = if self.focus == i { '❯' } else { ' ' };
        format!("  {marker} {}. {label}", i + 1)
    }
}
