//! The saved accounts as a limit needs them (ADR 0101): the credential store's list, the user's
//! switch, the levels last read for each account and the limits a Combo remembers. All of it is
//! read from the data directory anew each time, for another Ryuzi process writes there too.

use std::collections::HashMap;
use std::io;
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant, UNIX_EPOCH};

use super::antigravity::Antigravity;
use super::credentials::{Protect, Protected};
use super::plan::{self, AccountUsage};
use super::{process, quota, settings};
use crate::application::chat::accounts::{Known, SavedAccounts};
use crate::application::chat::{ComboLimits, Credential, CredentialStore};
use crate::application::retry::Interrupt;
use crate::domain::account_limit::{self, Reached};

pub(super) struct Saved<P: Protect> {
    store: Protected<P>,
    limits: Box<dyn ComboLimits>,
    /// The user's switch of each Provider as it was last read.
    switches: Mutex<HashMap<String, bool>>,
    /// The accounts of each Provider as they were last read.
    accounts: Mutex<HashMap<String, Vec<Credential>>>,
    /// Reads an account's levels ([`antigravity_levels`]), and when it last did for each account.
    levels: fn(&Credential, &Interrupt),
    asked: Mutex<HashMap<String, Instant>>,
}

/// The shortest time between two readings of one account's levels.
const LEVELS_EVERY: Duration = Duration::from_secs(60);
/// How often one that waits for another's reading looks whether it is over.
const TURN: Duration = Duration::from_millis(25);

/// Reads the levels of an Antigravity account as `/usage` does, which keeps them.
fn antigravity_levels(key: &Credential, stop: &Interrupt) {
    let provider = Antigravity::ID;
    let label = key.account_label.as_deref().unwrap_or_default();
    if let Ok(key) = Protected::open().plan_key(provider, key, stop) {
        // Without an answer there is no proof, and the refusal ends the request as any other.
        let _ = plan::fetch(AccountUsage::new(provider, label, true), &key, stop);
    }
}

impl<P: Protect> Saved<P> {
    pub(super) fn new(store: Protected<P>) -> Option<Saved<P>> {
        let limits = quota::combo_limits(store.dir()?.to_owned())?;
        Some(Saved {
            store,
            limits,
            switches: Mutex::default(),
            accounts: Mutex::default(),
            levels: antigravity_levels,
            asked: Mutex::default(),
        })
    }
}

impl<P: Protect> Protected<P> {
    /// Whether the user lets a limit of `provider` move requests between its saved accounts, as
    /// far as the settings can be read.
    pub fn switches(&self, provider: &str) -> bool {
        self.read_switch(provider).unwrap_or(false)
    }

    fn read_switch(&self, provider: &str) -> Option<bool> {
        settings::switches_accounts_in(self.dir()?, provider)
    }

    /// Saves that choice in the user's settings.
    pub fn switch(&self, provider: &str, on: bool) -> io::Result<()> {
        let dir = self.dir().ok_or(io::ErrorKind::NotFound)?;
        settings::switch_accounts_in(dir, provider, on)
    }
}

impl<P: Protect> SavedAccounts for Saved<P> {
    /// Settings that cannot be read take back no consent: the last answer holds.
    fn switches(&self, provider: &str) -> bool {
        let read = self.store.read_switch(provider);
        let mut last = (self.switches.lock()).unwrap_or_else(PoisonError::into_inner);
        if let Some(on) = read {
            last.insert(provider.to_owned(), on);
        }
        last.get(provider).copied().unwrap_or(false)
    }

    /// A list that cannot be read is no answer: the last one holds.
    fn accounts(&self, provider: &str) -> Vec<Credential> {
        let read = self.store.credentials(provider);
        let mut last = (self.accounts.lock()).unwrap_or_else(PoisonError::into_inner);
        match read {
            Ok(accounts) => {
                last.insert(provider.to_owned(), accounts.clone());
                accounts
            }
            Err(_) => last.get(provider).cloned().unwrap_or_default(),
        }
    }

    fn limits(&self, provider: &str, key: &Credential, model: &str) -> Vec<Known> {
        let mut known = self.limits.known(provider, key, model);
        let levels = self.store.quota(provider, key, model);
        let until = levels.and_then(|levels| levels.used_up_until());
        let until = until.and_then(|until| until.duration_since(UNIX_EPOCH).ok());
        known.extend(until.map(|until| Known {
            until: until.as_secs(),
            seen: plan::read_at(provider, key).unwrap_or_default(),
            levels: true,
            of_model: true,
        }));
        known
    }

    fn extra_usage(&self, provider: &str, key: &Credential) -> Option<(Reached, bool)> {
        let (claim, reset, known) = plan::extra_usage(provider, key)?;
        Some((quota::reached(claim, Some(reset)), known))
    }

    /// Only Antigravity tells its levels in no reply. Those refused while one reads them wait for
    /// what it finds.
    fn read_levels(&self, provider: &str, key: &Credential, stop: &Interrupt) {
        let Some(id) = (key.account_id.as_ref()).filter(|_| provider == Antigravity::ID) else {
            return;
        };
        let mut asked = loop {
            match self.asked.try_lock() {
                Ok(asked) => break asked,
                Err(TryLockError::Poisoned(asked)) => break asked.into_inner(),
                Err(TryLockError::WouldBlock) if stop.sleep_until(Instant::now() + TURN) => return,
                Err(TryLockError::WouldBlock) => {}
            }
        };
        if (asked.get(id)).is_none_or(|last| last.elapsed() >= LEVELS_EVERY) {
            asked.insert(id.clone(), Instant::now());
            (self.levels)(key, stop);
        }
    }

    fn remember(&self, provider: &str, key: &Credential, model: &str, reached: &Reached) {
        if let Some(reset) = reached.reset {
            let family = reached.family();
            let one = family.map(|_| model);
            (self.limits).remember_of(provider, key, one, family, reset);
        }
    }

    fn now(&self) -> u64 {
        process::unix_now()
    }

    fn when(&self, at: u64) -> String {
        account_limit::when(at, self.now(), process::local_offset_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::credentials::{tests::Scrambling, Change, FILE};
    use crate::adapters::output::profile::tests::Scratch;

    /// Three saved accounts in a data directory of their own.
    fn saved(name: &str) -> (Scratch, Saved<Scrambling>) {
        let scratch = Scratch::new(name);
        let mut store = Protected::at(Some(scratch.0.join(FILE)), Scrambling);
        for label in ["work", "spare", "third"] {
            let key = Credential::api_key(format!("key-{label}"));
            store
                .change("anthropic", Change::Add(label, &key, false))
                .unwrap();
        }
        let saved = Saved::new(store).unwrap();
        (scratch, saved)
    }

    /// The list is the store's, in its order, and a change to it is seen at once.
    #[test]
    fn the_accounts_are_the_stores_as_it_stands() {
        let (_scratch, saved) = saved("saved-accounts");
        let labels = |saved: &Saved<Scrambling>| -> Vec<String> {
            let accounts = saved.accounts("anthropic").into_iter();
            accounts.map(|key| key.account_label.unwrap()).collect()
        };
        assert_eq!(labels(&saved), ["work", "spare", "third"]);
        assert!(saved.accounts("openai").is_empty());
        (saved.store.clone())
            .change("anthropic", Change::Delete("spare"))
            .unwrap();
        assert_eq!(labels(&saved), ["work", "third"]);
    }

    /// Only the user's own file turns the switch on, only with `true`, for the Provider it names.
    #[test]
    fn the_switch_is_read_from_the_users_file_as_it_stands() {
        let (scratch, saved) = saved("saved-switch");
        let on = || (saved.switches("anthropic"), saved.switches("openai"));
        assert_eq!(on(), (false, false));
        let file = scratch.0.join("settings.json");
        for (text, expected) in [
            (r#"{"switchAccountAtLimit":{"anthropic":true}}"#, true),
            (r#"{"switchAccountAtLimit":{"anthropic":"true"}}"#, false),
            (r#"{"switchAccountAtLimit":true}"#, false),
            ("not json", false),
        ] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(on(), (expected, false), "{text}");
        }
        std::fs::write(&file, r#"{"theme":"dark"}"#).unwrap();
        saved.store.switch("anthropic", true).unwrap();
        saved.store.switch("openai", true).unwrap();
        assert_eq!(on(), (true, true));
        saved.store.switch("anthropic", false).unwrap();
        assert_eq!(on(), (false, true));
        saved.store.switch("openai", false).unwrap();
        let left: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(left, serde_json::json!({"theme": "dark"}));
    }

    /// Settings that cannot be read or parsed are no answer: what they said last holds, before any
    /// they say Off, and turning it off holds at once.
    #[test]
    fn settings_that_cannot_be_read_leave_the_switch_as_it_was() {
        let (scratch, saved) = saved("saved-unread");
        let file = scratch.0.join("settings.json");
        std::fs::write(&file, "{").unwrap();
        assert!(!saved.switches("anthropic"));
        std::fs::remove_file(&file).unwrap();
        saved.store.switch("anthropic", true).unwrap();
        assert!(saved.switches("anthropic"));
        for unread in ["", r#"{"switchAccountAtLimit":{"anthropic":fal"#, "[]"] {
            std::fs::write(&file, unread).unwrap();
            assert!(saved.switches("anthropic"), "{unread}");
            assert!(!saved.switches("openai"));
        }
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(saved.switches("anthropic"));
        std::fs::remove_dir(&file).unwrap();
        for off in [r#"{"switchAccountAtLimit":{"anthropic":false}}"#, "{}"] {
            std::fs::write(&file, off).unwrap();
            assert!(!saved.switches("anthropic"), "{off}");
            saved.store.switch("anthropic", true).unwrap();
            assert!(saved.switches("anthropic"));
        }
        std::fs::remove_file(&file).unwrap();
        assert!(!saved.switches("anthropic"));
    }

    /// A list that cannot be read for a moment, as while a backup or a virus scanner holds the file,
    /// says nothing of the accounts: those read last hold. One that is gone says that there are
    /// none, and an account that cannot be read itself is left out alone.
    #[test]
    fn accounts_that_cannot_be_read_are_still_there() {
        let (scratch, saved) = saved("saved-held");
        let labels = |saved: &Saved<Scrambling>| -> Vec<String> {
            let accounts = saved.accounts("anthropic").into_iter();
            accounts.map(|key| key.account_label.unwrap()).collect()
        };
        let all = ["work", "spare", "third"];
        let file = scratch.0.join(FILE);
        let whole = std::fs::read_to_string(&file).unwrap();
        assert_eq!(labels(&saved), all);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let alone = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&file);
            assert_eq!(labels(&saved), all);
            drop(alone.unwrap());
        }
        std::fs::write(&file, &whole[..whole.len() / 2]).unwrap();
        assert_eq!(labels(&saved), all);
        assert!(saved.accounts("openai").is_empty());
        let mut some: serde_json::Value = serde_json::from_str(&whole).unwrap();
        some["anthropic"]["accounts"][1]["dpapi"] = "00".into();
        std::fs::write(&file, some.to_string()).unwrap();
        assert_eq!(labels(&saved), ["work", "third"]);
        std::fs::remove_file(&file).unwrap();
        assert!(labels(&saved).is_empty());
    }

    /// Another setting saved meanwhile, in this process or another, never shows a reader a part of
    /// the file.
    #[test]
    fn the_switch_stays_on_while_another_setting_is_saved() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let (scratch, saved) = saved("saved-meanwhile");
        saved.store.switch("anthropic", true).unwrap();
        let file = scratch.0.join("settings.json");
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for n in 0..200 {
                    let theme = if n % 2 == 0 { "dark" } else { "light" };
                    let edit = settings::change(&file, |all| {
                        all.insert("theme".into(), theme.into());
                        Ok(true)
                    });
                    edit.unwrap();
                }
                done.store(true, Ordering::SeqCst);
            });
            while !done.load(Ordering::SeqCst) {
                assert!(saved.store.read_switch("anthropic") != Some(false));
                assert!(saved.switches("anthropic"));
            }
        });
    }

    /// Antigravity's levels are read for a refusal, once a minute for each account, however many
    /// were refused at the same moment. Every other Provider's replies carry them.
    #[test]
    fn levels_are_read_at_most_once_a_minute_for_an_account() {
        use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
        static READ: AtomicU32 = AtomicU32::new(0);
        let (_scratch, mut saved) = saved("saved-levels");
        saved.levels = |_, stop| {
            READ.fetch_add(1, SeqCst);
            stop.sleep_until(Instant::now() + Duration::from_millis(50));
        };
        let accounts = saved.accounts("anthropic");
        let stop = Interrupt::default();
        saved.read_levels("anthropic", &accounts[0], &stop);
        assert_eq!(READ.load(SeqCst), 0);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| saved.read_levels("antigravity", &accounts[0], &stop));
            }
        });
        assert_eq!(READ.load(SeqCst), 1);
        saved.read_levels("antigravity", &accounts[1], &stop);
        assert_eq!(READ.load(SeqCst), 2);
        let last = Instant::now().checked_sub(LEVELS_EVERY).unwrap();
        *saved.asked.lock().unwrap().values_mut().next().unwrap() = last;
        for account in &accounts[..2] {
            saved.read_levels("antigravity", account, &stop);
        }
        assert_eq!(READ.load(SeqCst), 3);
    }

    /// A limit is remembered in a Combo's file, and one that a Combo or another run wrote there is
    /// known without asking again.
    #[test]
    fn limits_are_shared_with_the_combos_in_one_file() {
        let (scratch, saved) = saved("saved-limits");
        let [work, spare, third]: [Credential; 3] =
            (saved.accounts("anthropic").try_into()).ok().unwrap();
        let reset = saved.now() + 600;
        let weekly = |window, reset| Reached {
            window: Some(window),
            reset,
            at: None,
        };
        saved.remember("anthropic", &work, "any", &weekly("weekly", Some(reset)));
        saved.remember("anthropic", &third, "any", &weekly("weekly", None));
        let combo = quota::combo_limits(scratch.0.clone()).unwrap();
        assert!(combo.blocked("anthropic", &work, "any"));
        combo.remember("anthropic", &spare, Some("opus"), reset + 60);
        let until = |key: &Credential, model: &str| {
            let known = saved.limits("anthropic", key, model).into_iter();
            known.map(|known| known.until).max()
        };
        assert_eq!(until(&work, "any"), Some(reset));
        assert_eq!(until(&spare, "opus"), Some(reset + 60));
        assert_eq!(until(&spare, "sonnet"), None);
        assert_eq!(until(&third, "any"), None);
        // One of a Model family is that family's in a Combo's file too.
        let opus = weekly("weekly Opus", Some(reset));
        saved.remember("anthropic", &third, "claude-opus-5-5", &opus);
        assert_eq!(until(&third, "claude-opus-4-8"), Some(reset));
        assert_eq!(until(&third, "claude-sonnet-5"), None);
        let names = std::fs::read_dir(&scratch.0).unwrap();
        let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut limits: Vec<String> = names.filter(|name| name.contains("limit")).collect();
        limits.retain(|name| !name.ends_with(".lock"));
        assert_eq!(limits, ["combo-limits.json"]);
    }
}
