//! Provider selection and sign-in in the recorded Login frame.
pub mod accounts;

use super::keys::Key;
use super::wrap;
use crate::adapters::input::accounts::{CLAUDE_ACCESS, GO_WARNING};
use crate::adapters::output::credentials::label_ok;
use crate::adapters::output::enrollment::{invalid_answer, Interactive, SignInUpdate};
use crate::adapters::output::loopback::REQUEST_LIMIT;
use std::cell::Cell;
use std::sync::mpsc;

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
            "opencode-go" => vec![Method { title: "OpenCode account".into(), auth: Some("device"), unavailable: None }, key()],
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
    Browser(Option<Box<Browser>>),
}

struct Browser {
    updates: mpsc::Receiver<SignInUpdate>,
    answers: mpsc::Sender<String>,
    address: String,
    device: Option<(String, String)>,
    warn_go: bool,
    input: String,
    notice: Option<&'static str>,
    invalid: &'static str,
    scroll: Cell<usize>,
    max_scroll: Cell<usize>,
}

impl Browser {
    fn channel(provider: &str) -> (Self, Interactive) {
        let (updates, events) = mpsc::channel();
        let (send, answers) = mpsc::channel();
        let wait = Self {
            updates: events,
            answers: send,
            address: String::new(),
            device: None,
            warn_go: false,
            input: String::new(),
            notice: None,
            invalid: invalid_answer(provider),
            scroll: Cell::new(0),
            max_scroll: Cell::new(0),
        };
        (wait, Interactive { updates, answers })
    }

    fn rows(&self, rows: &mut Vec<String>, width: usize) {
        if self.warn_go {
            rows.extend(
                wrap::words(GO_WARNING, width.saturating_sub(4))
                    .into_iter()
                    .map(|line| format!("  {line}")),
            );
        }
        if let Some((link, code)) = &self.device {
            rows.push(if cfg!(target_os = "macos") {
                "  Open this link in your browser (c to copy)".into()
            } else {
                "  Open this link in your browser:".into()
            });
            rows.push(link.clone());
            rows.push(format!("  Enter code: {code}"));
            if let Some(notice) = self.notice {
                rows.push(format!("  {notice}"));
            }
            return;
        }
        if self.address.is_empty() {
            return;
        }
        rows.push("  Browser didn't open? Use the address below to sign in (c to copy)".into());
        rows.push(self.address.clone());
        let prompt = "  Paste code here if prompted > ";
        let shown = self
            .input
            .chars()
            .count()
            .min(width.saturating_sub(prompt.len()).max(1));
        rows.push(format!("{prompt}{}", "•".repeat(shown)));
        if let Some(notice) = self.notice {
            rows.push(format!("  {notice}"));
        }
    }

    fn paste(&mut self, text: &str) {
        if self.address.is_empty() {
            return;
        }
        self.scroll.set(0);
        if text.len() > REQUEST_LIMIT - self.input.len() {
            self.input.clear();
            self.notice = Some(self.invalid);
            return;
        }
        self.input.extend(text.chars().filter(|c| !c.is_control()));
        self.notice = None;
    }

    fn key(&mut self, key: Key, copy: impl FnOnce(&str) -> std::io::Result<()>) {
        if self.address.is_empty() && self.device.is_none() {
            return;
        }
        if !matches!(key, Key::Up | Key::Down) {
            self.scroll.set(0);
        }
        match key {
            Key::Char('c') if self.input.is_empty() => {
                let address = self.device.as_ref().map_or(&self.address, |(link, _)| link);
                self.notice = match copy(address) {
                    Ok(()) => Some("Address copied."),
                    Err(_) => Some("Could not copy the address."),
                };
            }
            Key::Char(c) if !c.is_control() => self.paste(c.encode_utf8(&mut [0; 4])),
            Key::Backspace => {
                self.input.pop();
                self.notice = None;
            }
            Key::Enter if !self.input.is_empty() => {
                let _ = self.answers.send(std::mem::take(&mut self.input));
                self.notice = None;
            }
            Key::Up => self
                .scroll
                .set((self.scroll.get() + 1).min(self.max_scroll.get())),
            Key::Down => self.scroll.set(self.scroll.get().saturating_sub(1)),
            _ => {}
        }
    }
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

    pub(super) fn start_browser(&mut self) -> Option<Interactive> {
        self.start_sign_in(false)
    }

    pub(super) fn start_sign_in(&mut self, warn_go: bool) -> Option<Interactive> {
        let Screen::Browser(wait) = &mut self.screen else {
            return None;
        };
        let (mut browser, worker) = Browser::channel(&self.providers[self.provider].id);
        browser.warn_go = warn_go;
        *wait = Some(Box::new(browser));
        Some(worker)
    }

    pub(super) fn poll(&mut self) -> bool {
        let Screen::Browser(Some(wait)) = &mut self.screen else {
            return false;
        };
        let mut changed = false;
        for update in wait.updates.try_iter() {
            match update {
                SignInUpdate::Address(url) => wait.address = url,
                SignInUpdate::Device { link, code } => wait.device = Some((link, code)),
                SignInUpdate::Invalid(reason) => wait.notice = Some(reason),
            }
            changed = true;
        }
        changed
    }

    pub(super) fn browser_failed(&mut self, error: String) {
        self.screen = Screen::Label {
            error: Some(if self.providers[self.provider].id == "opencode-go" {
                error
            } else {
                "Could not obtain a subscription grant. Try signing in again.".into()
            }),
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
            Screen::Browser(Some(wait)) => wait.paste(text),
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
                        self.screen = Screen::Browser(None);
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
            Screen::Browser(_) if key == Key::Esc => {
                self.screen = Screen::Label { error: None };
                return Action::CancelBrowser;
            }
            Screen::Browser(Some(wait)) => wait.key(key, super::process::copy_to_clipboard),
            Screen::Browser(None) => {}
        }
        Action::None
    }

    /// The address the sign-in screen shows.
    pub(super) fn address(&self) -> Option<&str> {
        match &self.screen {
            Screen::Browser(Some(wait)) => Some(match &wait.device {
                Some((link, _)) => link,
                None => &wait.address,
            }),
            _ => None,
        }
    }

    pub(super) fn rows(&self, width: usize, height: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width)];
        let label = &self.label;
        match &self.screen {
            Screen::Providers => {
                rows.extend(["  Login".into(), String::new()]);
                let about = if cfg!(target_os = "macos") {
                    "Ryuzi adds access to one provider at a time. Your macOS Keychain protects saved keys."
                } else {
                    "Ryuzi adds access to one provider at a time. A key you enter is saved for this Windows account only."
                };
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
                    if cfg!(target_os = "macos") {
                        "  Enter save for this Mac user · Esc to go back".into()
                    } else {
                        "  Enter save for this Windows user · Esc to go back".into()
                    },
                ]);
            }
            Screen::Browser(wait) => {
                let title = &self.providers[self.provider].methods()[self.method].title;
                rows.extend([
                    "  Finish sign-in in your browser".into(),
                    format!("  {title} · {label} · Waiting for approval"),
                    String::new(),
                    "  Esc to go back".into(),
                ]);
                if let Some(wait) = wait {
                    wait.rows(&mut rows, width);
                }
            }
        }
        let mut rows = rows
            .into_iter()
            .flat_map(|row| wrap::graphemes(&row, width))
            .collect::<Vec<_>>();
        if let Screen::Browser(Some(wait)) = &self.screen {
            let max = rows.len().saturating_sub(height);
            wait.max_scroll.set(max);
            wait.scroll.set(wait.scroll.get().min(max));
            if max > 0 && height > 0 {
                let start = max - wait.scroll.get();
                return rows.into_iter().skip(start).take(height).collect();
            }
        } else if rows.len() > height && height > 0 {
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

#[test]
fn copy_uses_the_whole_address_only_on_an_empty_input() {
    let (mut wait, _worker) = Browser::channel("openai");
    wait.address = "https://example.invalid/?scope=a%20b&state=private".into();
    let mut copied = String::new();
    wait.key(Key::Char('c'), |address| {
        copied.push_str(address);
        Ok(())
    });
    assert_eq!(copied, wait.address);
    assert!(wait.input.is_empty());
    wait.input.push('a');
    wait.key(Key::Char('c'), |_| panic!("copied while editing"));
    assert_eq!(wait.input, "ac");
}

#[cfg(target_os = "macos")]
#[test]
fn device_sign_in_copies_the_link_alone_and_confirms_it() {
    let (mut wait, worker) = Browser::channel("opencode-go");
    let link = "https://example.invalid/device";
    wait.device = Some((link.into(), "TEST-1234".into()));
    let mut copied = String::new();
    wait.key(Key::Char('c'), |text| {
        copied.push_str(text);
        Ok(())
    });
    assert_eq!(copied, link);
    let mut rows = Vec::new();
    wait.rows(&mut rows, 120);
    assert!(rows.join("").contains("Address copied."));
    assert!(wait.input.is_empty());
    assert!(worker.answers.try_recv().is_err());
}

#[test]
fn failed_copy_reports_only_in_the_panel_and_never_prints_the_address() {
    const CHILD: &str = "RYUZI_TEST_COPY_FAILURE";
    const ADDRESS: &str = "https://example.invalid/?state=private-copy-state";
    if std::env::var_os(CHILD).is_none() {
        // Include uncaptured stdout and stderr in the check, even on a passing test.
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && stdout.contains("1 passed"));
        assert!(!stdout.contains("private-copy-state"));
        assert!(!String::from_utf8_lossy(&output.stderr).contains("private-copy-state"));
        return;
    }
    let (mut wait, worker) = Browser::channel("openai");
    wait.address = ADDRESS.into();
    wait.key(Key::Char('c'), |address| {
        assert_eq!(address, ADDRESS);
        Err(std::io::Error::other(ADDRESS))
    });
    let mut rows = Vec::new();
    wait.rows(&mut rows, 120);
    assert_eq!(rows[1], ADDRESS);
    assert_eq!(rows[3], "  Could not copy the address.");
    assert_eq!(rows.join("").matches("private-copy-state").count(), 1);
    assert!(wait.input.is_empty());
    assert!(worker.answers.try_recv().is_err());
}

/// Move focus in place. Return true only when the user chooses a row.
fn choose(key: Key, focus: &mut usize, count: usize) -> bool {
    if count == 0 {
        return false;
    }
    match key.folded_digit() {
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
