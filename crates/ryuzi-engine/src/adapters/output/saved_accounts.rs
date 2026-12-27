//! The saved accounts as a limit needs them (ADR 0101): the credential store's list, the user's
//! switch, the levels last read for each account and the limits a Combo remembers. All of it is
//! read from the data directory anew each time, for another Ryuzi process writes there too.

use std::io;
use std::time::UNIX_EPOCH;

use super::credentials::{Protect, Protected};
use super::{process, quota, settings};
use crate::application::chat::accounts::SavedAccounts;
use crate::application::chat::{ComboLimits, Credential, CredentialStore};
use crate::domain::account_limit;

pub(super) struct Saved<P: Protect> {
    store: Protected<P>,
    limits: Box<dyn ComboLimits>,
}

impl<P: Protect> Saved<P> {
    pub(super) fn new(store: Protected<P>) -> Option<Saved<P>> {
        let limits = quota::combo_limits(store.dir()?.to_owned())?;
        Some(Saved { store, limits })
    }
}

impl<P: Protect> Protected<P> {
    /// Whether the user lets a limit of `provider` move requests between its saved accounts.
    pub fn switches(&self, provider: &str) -> bool {
        (self.dir()).is_some_and(|dir| settings::switches_accounts_in(dir, provider))
    }

    /// Saves that choice in the user's settings.
    pub fn switch(&self, provider: &str, on: bool) -> io::Result<()> {
        let dir = self.dir().ok_or(io::ErrorKind::NotFound)?;
        settings::switch_accounts_in(dir, provider, on)
    }
}

impl<P: Protect> SavedAccounts for Saved<P> {
    fn switches(&self, provider: &str) -> bool {
        self.store.switches(provider)
    }

    fn accounts(&self, provider: &str) -> Vec<Credential> {
        let accounts = self.store.accounts(provider).unwrap_or_default();
        (accounts.iter())
            .filter_map(|account| self.store.by_id(provider, &account.id).ok())
            .collect()
    }

    fn limited(&self, provider: &str, key: &Credential, model: &str) -> Option<u64> {
        let now = self.now();
        let seconds =
            |at: std::time::SystemTime| Some(at.duration_since(UNIX_EPOCH).ok()?.as_secs());
        let levels = self.store.quota(provider, key, model);
        let level = levels
            .and_then(|levels| levels.used_up_until())
            .and_then(seconds);
        let remembered = self.limits.until(provider, key, model);
        level.filter(|until| *until > now).max(remembered)
    }

    fn remember(&self, provider: &str, key: &Credential, model: Option<&str>, reset: u64) {
        self.limits.remember(provider, key, model, reset);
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

    /// A limit is remembered in a Combo's file, and one that a Combo or another run wrote there is
    /// known without asking again.
    #[test]
    fn limits_are_shared_with_the_combos_in_one_file() {
        let (scratch, saved) = saved("saved-limits");
        let [work, spare, third]: [Credential; 3] =
            (saved.accounts("anthropic").try_into()).ok().unwrap();
        let reset = saved.now() + 600;
        saved.remember("anthropic", &work, None, reset);
        let combo = quota::combo_limits(scratch.0.clone()).unwrap();
        assert!(combo.blocked("anthropic", &work, "any"));
        combo.remember("anthropic", &spare, Some("opus"), reset + 60);
        assert_eq!(saved.limited("anthropic", &work, "any"), Some(reset));
        assert_eq!(saved.limited("anthropic", &spare, "opus"), Some(reset + 60));
        assert_eq!(saved.limited("anthropic", &spare, "sonnet"), None);
        assert_eq!(saved.limited("anthropic", &third, "any"), None);
        let names = std::fs::read_dir(&scratch.0).unwrap();
        let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut limits: Vec<String> = names.filter(|name| name.contains("limit")).collect();
        limits.retain(|name| !name.ends_with(".lock"));
        assert_eq!(limits, ["combo-limits.json"]);
    }
}
