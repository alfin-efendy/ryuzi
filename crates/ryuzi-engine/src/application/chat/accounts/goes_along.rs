//! The accounts that go along with a Session that another process goes on with, as a background
//! Session's does (ADR 0101).

use super::*;

impl Chat {
    /// The saved account or API key that the person or a limit put the Session on for each Provider,
    /// a move that was not taken up yet ([`Chat::follow_moves`]) included, as the Provider's ID and
    /// the account's identifier. Nothing is read for it.
    pub fn selected_ids(&self) -> Vec<(String, String)> {
        let selected = self.selected_accounts.iter();
        let mut used: Vec<_> = selected.map(|(id, _, key)| (id, key)).collect();
        let stays = |id: &str| {
            let used = self.credential(id).ok().flatten();
            used.is_some_and(|(key, _)| is_apart(id, &key))
        };
        let moves = self.accounts.state().moves.clone();
        for (id, key) in moves.iter().filter(|(id, _)| !stays(id)) {
            used.retain(|(of, _)| *of != id);
            used.push((id, key));
        }
        let used = used.into_iter();
        used.filter_map(|(id, key)| place(id, key)).collect()
    }

    /// Those of [`Chat::selected_ids`] where the user lets a limit move requests between the
    /// Provider's accounts: what the next process of the Session starts on, for nobody is there to
    /// be asked. A Combo chooses its accounts itself.
    pub fn accounts_in_use(&self) -> Vec<(String, String)> {
        let mut selected = self.selected_ids();
        let saved = self
            .accounts
            .0
            .saved
            .as_deref()
            .filter(|_| !self.is_combo());
        selected.retain(|(provider, _)| saved.is_some_and(|saved| saved.switches(provider)));
        selected
    }

    /// Puts the Session on `accounts` ([`Chat::accounts_in_use`]) before it logs in, as the process
    /// before this one had it. One that is saved no longer leaves the saved default, and so does the
    /// switch when the user turned it off since.
    pub fn go_on_with(&mut self, accounts: &[(String, String)]) {
        let Some(saved) = self.accounts.0.saved.clone() else {
            return;
        };
        for (provider, id) in accounts {
            let on = saved.switches(provider);
            let mut keys = (on.then(|| saved.accounts(provider)).into_iter()).flatten();
            let Some(key) = keys.find(|key| key.account_id.as_ref() == Some(id)) else {
                continue;
            };
            let label = key.account_label.clone().unwrap_or_default();
            self.selected_accounts.retain(|(p, _, _)| p != provider);
            self.selected_accounts.push((provider.clone(), label, key));
        }
    }

    /// Whether the Session's requests go out on one of `accounts`, which received the conversation
    /// before: nobody has to be asked about it again.
    pub fn goes_on_with(&self, accounts: &[(String, String)]) -> bool {
        self.active().is_some_and(|model| {
            let key = self.credential(&model.provider).ok().flatten();
            let used = key.and_then(|(key, _)| place(&model.provider, &key));
            used.is_some_and(|used| accounts.contains(&used))
        })
    }
}
