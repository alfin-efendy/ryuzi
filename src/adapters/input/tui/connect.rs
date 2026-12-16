//! Provider selection and sign-in in the recorded Login frame.
pub mod accounts;

use super::keys::Key;
use super::wrap;
use crate::adapters::input::accounts::CLAUDE_ACCESS;
use crate::adapters::output::credentials::label_ok;

pub(super) const LABEL_TAKEN: &str = "Account already exists. Choose another label.";

pub(super) enum State {
    NotSignedIn,
    NotInUse,
    Account { label: String, kind: &'static str },
    Public,
}

pub(super) struct Provider {
    pub id: String,
    pub name: String,
    pub state: State,
    pub available: bool,
    pub saved_labels: Vec<String>,
}

impl Provider {
    fn state_text(&self) -> String {
        let state = match &self.state {
            State::NotSignedIn => "Not signed in".into(),
            State::NotInUse => "Not in use here".into(),
            State::Account { label, kind } => format!("{label} · {kind}"),
            State::Public => "Public catalog".into(),
        };
        format!("{state} · {} saved", self.saved_labels.len())
    }

    fn methods(&self) -> Vec<Method> {
        let key = || Method {
            title: format!("{} API key", self.name),
            auth: None,
            unavailable: None,
        };
        let browser = |title: &str, auth, reason| Method {
            title: title.into(),
            auth: Some(auth),
            unavailable: (!self.available).then_some(reason),
        };
        match self.id.as_str() {
            "anthropic" => vec![browser("Claude subscription", "oauth", CLAUDE_ACCESS), key()],
            "openai" => vec![
                browser("Codex subscription", "codex",
                    "Codex OAuth is unavailable. This build needs a Ryuzi registration."),
                key(),
            ],
            "antigravity" => vec![browser("Antigravity browser sign-in", "oauth",
                "Antigravity sign-in is unavailable without a registration. Antigravity does not accept API keys.")],
            _ => vec![key()],
        }
    }
}

struct Method {
    title: String,
    auth: Option<&'static str>,
    unavailable: Option<&'static str>,
}

// A completed key must never be included in debug output.
pub(super) enum Action {
    None,
    Interrupted {
        line: String,
    },
    OpenAccounts {
        provider: String,
    },
    Public,
    StartBrowser {
        provider: String,
        label: String,
        auth: &'static str,
        line: String,
    },
    CompleteKey {
        provider: String,
        label: String,
        secret: String,
        line: String,
    },
    CancelBrowser,
}

enum Screen {
    Providers,
    Methods { reason: Option<&'static str> },
    Label { error: Option<String> },
    Key(String),
    Browser,
}

pub(super) struct Panel {
    providers: Vec<Provider>,
    pub line: String,
    screen: Screen,
    provider: usize,
    method: usize,
    label: String,
    pub adding: bool,
}

impl Panel {
    pub(super) fn open(providers: Vec<Provider>, line: impl Into<String>) -> Panel {
        Panel {
            providers,
            line: line.into(),
            screen: Screen::Providers,
            provider: 0,
            method: 0,
            label: String::new(),
            adding: false,
        }
    }

    pub(super) fn return_from_accounts(&mut self, provider: &str, add: bool) {
        if let Some(index) = self.providers.iter().position(|p| p.id == provider) {
            self.provider = index;
            if add && !matches!(self.providers[index].state, State::Public) {
                self.adding = true;
                self.open_methods();
            }
        }
    }

    fn open_methods(&mut self) {
        self.method = 0;
        self.label.clear();
        self.screen = match self.providers[self.provider].methods().as_slice() {
            [method] if method.unavailable.is_none() => Screen::Label { error: None },
            [method] => Screen::Methods {
                reason: method.unavailable,
            },
            _ => Screen::Methods { reason: None },
        };
    }

    fn back_to_list(&mut self) -> Action {
        if self.adding {
            return Action::OpenAccounts {
                provider: self.providers[self.provider].id.clone(),
            };
        }
        self.screen = Screen::Providers;
        Action::None
    }

    pub(super) fn browser_failed(&mut self) {
        self.screen = Screen::Label {
            error: Some("Could not obtain a subscription grant. Try signing in again.".into()),
        };
    }

    pub(super) fn paste(&mut self, text: &str) {
        match &mut self.screen {
            Screen::Label { error } => {
                if self.label.len() + text.len() <= 64
                    && text
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                {
                    self.label.push_str(text);
                    *error = None;
                } else {
                    *error =
                        Some("Use up to 64 letters, digits, dots, underscores or hyphens.".into());
                }
            }
            Screen::Key(value) => value.extend(text.chars().filter(|c| !c.is_control())),
            _ => {}
        }
    }

    pub(super) fn key(&mut self, key: Key) -> Action {
        match &mut self.screen {
            Screen::Providers => {
                if key == Key::Esc {
                    return Action::Interrupted {
                        line: self.line.clone(),
                    };
                }
                if choose(key, &mut self.provider, self.providers.len()) {
                    let p = &self.providers[self.provider];
                    if matches!(p.state, State::Public) {
                        return Action::Public;
                    }
                    if !matches!(p.state, State::NotSignedIn) || !p.saved_labels.is_empty() {
                        return Action::OpenAccounts {
                            provider: p.id.clone(),
                        };
                    }
                    self.open_methods();
                }
            }
            Screen::Methods { reason } => {
                if key == Key::Esc {
                    return self.back_to_list();
                }
                let methods = self.providers[self.provider].methods();
                if choose(key, &mut self.method, methods.len()) {
                    *reason = methods[self.method].unavailable;
                    if reason.is_none() {
                        self.label.clear();
                        self.screen = Screen::Label { error: None };
                    }
                } else if methods.len() > 1 && matches!(key, Key::Up | Key::Down) {
                    *reason = None;
                }
            }
            Screen::Label { error } => match key {
                Key::Char(c) => self.paste(&c.to_string()),
                Key::Backspace => {
                    self.label.pop();
                    *error = None;
                }
                Key::Esc => {
                    if self.providers[self.provider].methods().len() == 1 {
                        return self.back_to_list();
                    }
                    self.screen = Screen::Methods { reason: None };
                }
                Key::Enter => {
                    let p = &self.providers[self.provider];
                    if let Err(why) = label_ok(&self.label) {
                        *error = Some(why.0);
                    } else if p.saved_labels.contains(&self.label) {
                        *error = Some(LABEL_TAKEN.into());
                    } else if let Some(auth) = p.methods()[self.method].auth {
                        self.screen = Screen::Browser;
                        return Action::StartBrowser {
                            provider: p.id.clone(),
                            label: self.label.clone(),
                            auth,
                            line: self.line.clone(),
                        };
                    } else {
                        self.screen = Screen::Key(String::new());
                    }
                }
                _ => {}
            },
            Screen::Key(value) => match key {
                Key::Char(c) if !c.is_control() => value.push(c),
                Key::Backspace => {
                    value.pop();
                }
                Key::Enter if !value.trim().is_empty() => {
                    return Action::CompleteKey {
                        provider: self.providers[self.provider].id.clone(),
                        label: self.label.clone(),
                        secret: value.trim().to_owned(),
                        line: self.line.clone(),
                    };
                }
                Key::Esc => self.screen = Screen::Label { error: None },
                _ => {}
            },
            Screen::Browser if key == Key::Esc => {
                self.screen = Screen::Label { error: None };
                return Action::CancelBrowser;
            }
            Screen::Browser => {}
        }
        Action::None
    }

    pub(super) fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width)];
        let label = &self.label;
        match &self.screen {
            Screen::Providers => {
                rows.extend(["  Login".into(), String::new()]);
                let about = "Ryuzi adds access to one provider at a time. A key you enter is saved for this Windows account only.";
                rows.extend(
                    wrap::words(about, width.saturating_sub(4))
                        .into_iter()
                        .map(|row| format!("  {row}")),
                );
                rows.extend([String::new(), "  Select a provider:".into(), String::new()]);
                for (index, p) in self.providers.iter().enumerate() {
                    let marker = if index == self.provider { '❯' } else { ' ' };
                    rows.push(format!(
                        "  {marker} {}. {} · {}",
                        index + 1,
                        p.name,
                        p.state_text()
                    ));
                }
                rows.extend([String::new(), "  Esc to cancel".into()]);
            }
            Screen::Methods { reason } => {
                let p = &self.providers[self.provider];
                rows.extend([format!("  Sign in to {}", p.name), String::new()]);
                for (index, method) in p.methods().iter().enumerate() {
                    let marker = if index == self.method { '❯' } else { ' ' };
                    rows.push(format!("  {marker} {}", method.title));
                }
                if let Some(reason) = reason {
                    rows.push(String::new());
                    rows.push(format!("  {reason}"));
                }
                rows.extend([
                    String::new(),
                    "  ↑/↓ move · Enter continue · Esc to go back".into(),
                ]);
            }
            Screen::Label { error } => {
                rows.extend([
                    "  Name this account".into(),
                    String::new(),
                    format!("  ❯ Account label  {label}▏"),
                ]);
                if let Some(reason) = error {
                    rows.push(format!("  {reason}"));
                }
                rows.extend([String::new(), "  Enter continue · Esc to go back".into()]);
            }
            Screen::Key(value) => {
                let name = &self.providers[self.provider].name;
                let shown = value.chars().count().min(width.saturating_sub(4));
                rows.extend([
                    format!("  {name} key for {label}"),
                    String::new(),
                    format!("  ❯ {}", "•".repeat(shown)),
                    String::new(),
                    "  Enter save for this Windows user · Esc to go back".into(),
                ]);
            }
            Screen::Browser => {
                let title = &self.providers[self.provider].methods()[self.method].title;
                rows.extend([
                    "  Finish sign-in in your browser".into(),
                    format!("  {title} · {label} · Waiting for approval"),
                    String::new(),
                    "  Esc to go back".into(),
                ]);
            }
        }
        let mut rows = rows
            .into_iter()
            .flat_map(|row| wrap::graphemes(&row, width))
            .collect::<Vec<_>>();
        if rows.len() > height && height > 0 {
            let focus = rows
                .iter()
                .position(|row| row.starts_with("  ❯"))
                .unwrap_or(0);
            let start = focus
                .saturating_sub((height - 1) / 2)
                .min(rows.len() - height);
            if height == 1 {
                return vec![rows.swap_remove(focus)];
            }
            let hint = rows.pop().unwrap();
            rows = rows.into_iter().skip(start).take(height - 1).collect();
            rows.push(hint);
        }
        rows
    }
}

/// Move focus in place. Return true only when the user chooses a row.
fn choose(key: Key, focus: &mut usize, count: usize) -> bool {
    if count == 0 {
        return false;
    }
    match key {
        Key::Up => *focus = (*focus + count - 1) % count,
        Key::Down => *focus = (*focus + 1) % count,
        Key::Enter => return true,
        Key::Char(digit @ '1'..='9') => {
            let index = digit as usize - '1' as usize;
            if index < count {
                *focus = index;
                return true;
            }
        }
        _ => {}
    }
    false
}
