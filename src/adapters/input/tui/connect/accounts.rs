//! Saved accounts for one Provider. Only saved rows and Add take focus.
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use super::super::{keys::Key, wrap};
use crate::adapters::output::catalog;
use crate::adapters::output::credentials::{label_ok, Account, Change, Protect, Protected};
use crate::application::chat::{Chat, Credential, Source};
use crate::application::retry::Interrupt;

pub struct Panel {
    pub provider: String,
    name: String,
    saved: Vec<Account>,
    environment: Option<String>,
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
    pub save: bool,
}

pub enum Action {
    Back,
    Add,
    Use(String, Credential, Choice),
    Removed(String),
    Stay,
}

// Item 2 supplies the method picker at integration.
pub fn open_methods(provider: &str) -> String {
    format!("Add account for {provider} is not available yet.")
}

impl Panel {
    pub fn new(chat: &Chat, provider: &str, store: &Protected<impl Protect>) -> Self {
        let accounts = store.accounts(provider);
        let notice = accounts
            .is_err()
            .then(|| "Could not read saved accounts.".into());
        let connected = chat.catalogs().iter().any(|(p, _)| p == provider);
        let active = connected
            .then(|| chat.credential(provider).ok().flatten())
            .flatten();
        let using_environment = matches!(active, Some((_, Source::Environment(_))));
        Self {
            provider: provider.into(),
            name: chat.name(provider).unwrap_or(provider).into(),
            saved: accounts.unwrap_or_default(),
            environment: chat
                .environment_variable(provider)
                .filter(|name| *name != "public")
                .map(str::to_owned),
            current: active.and_then(|(key, _)| key.account_id),
            using_environment,
            focus: 0,
            mode: Mode::List,
            notice,
            #[cfg(test)]
            script: None,
        }
    }

    pub fn restore_focus(&mut self, focus: usize) {
        self.focus = focus.min(self.saved.len());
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
            *self = Self::new(chat, &self.provider, store);
            self.notice = Some("Saved accounts changed. Choose an account again.".into());
            return Action::Stay;
        }
        let count = self.saved.len() + 1;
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
                    let row = &self.saved[self.focus];
                    self.mode = Mode::List;
                    if store
                        .change(&self.provider, Change::Delete(&row.label))
                        .is_ok()
                    {
                        let removed = self.saved.remove(self.focus);
                        self.notice = Some(format!("Removed saved sign-in for {}.", removed.label));
                        return Action::Removed(removed.id);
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
                Key::Enter if self.focus == self.saved.len() => return Action::Add,
                _ if self.focus == self.saved.len() => {}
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
                                    save: key == Key::Enter,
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

    pub fn route_removed(&mut self) {
        self.current = None;
        self.using_environment = false;
        self.notice = Some(format!(
            "No account in use for {} in this Session.",
            self.name
        ));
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
        self.notice = Some(format!("{} · {status}", self.saved[self.focus].label));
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
                    let mark = if self.using_environment {
                        " · ✔ In use here"
                    } else {
                        ""
                    };
                    items.extend(wrap::graphemes(
                        &format!("    Environment key · {variable}{mark}"),
                        width,
                    ));
                }
                if self.focus == self.saved.len() {
                    focused = items.len();
                }
                items.extend(wrap::graphemes(
                    &self.numbered(self.saved.len(), "Add account"),
                    width,
                ));
                let hints = if self.checking() {
                    vec![
                        format!("  Checking {}…", self.name),
                        "  Esc to go back".into(),
                    ]
                } else if self.focus == self.saved.len() {
                    vec!["  ↑/↓ to move · Enter to add · Esc to go back".into()]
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

    fn numbered(&self, i: usize, label: &str) -> String {
        let marker = if self.focus == i { '❯' } else { ' ' };
        format!("  {marker} {}. {label}", i + 1)
    }
}
