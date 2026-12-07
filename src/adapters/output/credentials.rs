//! Credentials kept in memory for the process only: the environment's key (ADR 0010, never
//! persisted) and the credentials tests seed. The protected store is P07's.

use crate::application::chat::{Credential, CredentialStore};

#[derive(Debug, Default)]
pub struct Memory {
    credentials: Vec<(String, Credential)>,
}

impl Memory {
    /// The store with `credential` for `provider`.
    pub fn with(mut self, provider: &str, credential: Credential) -> Memory {
        self.credentials.retain(|(id, _)| id != provider);
        self.credentials.push((provider.to_owned(), credential));
        self
    }
}

impl CredentialStore for Memory {
    fn load(&self, provider: &str) -> Option<Credential> {
        self.credentials
            .iter()
            .find(|(id, _)| id == provider)
            .map(|(_, credential)| credential.clone())
    }

    fn remove(&mut self, provider: &str) {
        self.credentials.retain(|(id, _)| id != provider);
    }
}
