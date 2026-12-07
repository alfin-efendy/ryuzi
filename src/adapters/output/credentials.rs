//! Where credentials are kept. `Protected` saves each Provider's credential in
//! `credentials.json` in the global data directory (ADR 0004), protected for the current Windows
//! user with DPAPI (ADR 0002): a secret that cannot be protected is not saved, and one that
//! cannot be unprotected is an error, never read as plaintext. `Memory` keeps credentials for the
//! process only, as tests seed them. The fingerprint names an environment key the user answered
//! about without keeping any part of it (ADR 0010).

use std::path::PathBuf;

use crate::application::chat::{Credential, CredentialStore, StoreError};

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
    fn load(&self, provider: &str) -> Result<Option<Credential>, StoreError> {
        Ok(self
            .credentials
            .iter()
            .find(|(id, _)| id == provider)
            .map(|(_, credential)| credential.clone()))
    }

    fn save(&mut self, provider: &str, credential: &Credential) -> Result<(), StoreError> {
        self.credentials.retain(|(id, _)| id != provider);
        self.credentials
            .push((provider.to_owned(), credential.clone()));
        Ok(())
    }

    fn remove(&mut self, provider: &str) -> Result<bool, StoreError> {
        let before = self.credentials.len();
        self.credentials.retain(|(id, _)| id != provider);
        Ok(self.credentials.len() != before)
    }
}

/// The saved credentials' file in the global data directory.
pub const FILE: &str = "credentials.json";

/// What protects a secret on disk, bound to `scope`, so that a secret protected for one Provider
/// does not unprotect for another.
pub trait Protect: Send {
    fn protect(&self, secret: &[u8], scope: &str) -> Result<Vec<u8>, String>;
    fn unprotect(&self, blob: &[u8], scope: &str) -> Result<Vec<u8>, String>;
}

/// Current-user DPAPI (ADR 0002).
pub struct Dpapi;

impl Protect for Dpapi {
    fn protect(&self, _secret: &[u8], _scope: &str) -> Result<Vec<u8>, String> {
        todo!("P07")
    }

    fn unprotect(&self, _blob: &[u8], _scope: &str) -> Result<Vec<u8>, String> {
        todo!("P07")
    }
}

/// The credentials saved in `file`, one entry per Provider, each protected by `protector`.
pub struct Protected<P: Protect = Dpapi> {
    file: Option<PathBuf>,
    protector: P,
}

impl Protected<Dpapi> {
    /// The store in the global data directory, protected with DPAPI. Without a data directory
    /// nothing is saved and a save fails.
    pub fn open() -> Protected<Dpapi> {
        Protected::at(
            crate::adapters::output::profile::data_dir().map(|dir| dir.join(FILE)),
            Dpapi,
        )
    }
}

impl<P: Protect> Protected<P> {
    pub fn at(file: Option<PathBuf>, protector: P) -> Protected<P> {
        Protected { file, protector }
    }
}

impl<P: Protect> CredentialStore for Protected<P> {
    fn load(&self, _provider: &str) -> Result<Option<Credential>, StoreError> {
        let _ = (&self.file, &self.protector);
        todo!("P07")
    }

    fn save(&mut self, _provider: &str, _credential: &Credential) -> Result<(), StoreError> {
        todo!("P07")
    }

    fn remove(&mut self, _provider: &str) -> Result<bool, StoreError> {
        todo!("P07")
    }
}

/// A name for the environment key `secret` that keeps no part of it: the hex HMAC-SHA256 of the
/// key under a fixed label. `None` where the platform's hash is not available.
pub fn fingerprint(_secret: &str) -> Option<String> {
    todo!("P07")
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;

    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    const KEY: &str = "sk-ant-api03-p07-unit-key-NOT-REAL-0123456789abcdefghijklmnopqrstuvwxyz";
    const OTHER: &str = "sk-p07-unit-openai-key-NOT-REAL-9876543210zyxwvutsrqponmlkjihgfedcba";

    /// A protector that refuses, as DPAPI does when it cannot protect.
    pub(crate) struct Refusing;

    impl Protect for Refusing {
        fn protect(&self, _secret: &[u8], _scope: &str) -> Result<Vec<u8>, String> {
            Err("the protector refused".into())
        }

        fn unprotect(&self, _blob: &[u8], _scope: &str) -> Result<Vec<u8>, String> {
            Err("the protector refused".into())
        }
    }

    /// A reversible stand-in for DPAPI on any platform: each byte XORed with the scope's length
    /// and 0x5a, behind the scope itself.
    pub(crate) struct Scrambling;

    impl Protect for Scrambling {
        fn protect(&self, secret: &[u8], scope: &str) -> Result<Vec<u8>, String> {
            let mask = 0x5a ^ scope.len() as u8;
            let mut blob = scope.as_bytes().to_vec();
            blob.extend(secret.iter().map(|byte| byte ^ mask));
            Ok(blob)
        }

        fn unprotect(&self, blob: &[u8], scope: &str) -> Result<Vec<u8>, String> {
            let mask = 0x5a ^ scope.len() as u8;
            let secret = blob
                .strip_prefix(scope.as_bytes())
                .ok_or("protected for another scope")?;
            Ok(secret.iter().map(|byte| byte ^ mask).collect())
        }
    }

    /// No part of `secret` a reader could use: the whole, its first or last 20 or 8 characters.
    fn holds_no_part_of(text: &str, secret: &str) -> bool {
        let n = secret.len();
        [
            secret,
            &secret[..20],
            &secret[n - 20..],
            &secret[n - 8..],
            &secret[13..33],
        ]
        .iter()
        .all(|part| !text.contains(part))
    }

    #[cfg(windows)]
    #[test]
    fn a_saved_key_is_protected_and_a_new_store_reloads_it() {
        let scratch = Scratch::new("credentials-reload");
        let file = scratch.0.join("profile").join(FILE);
        let mut store = Protected::at(Some(file.clone()), Dpapi);
        assert_eq!(store.load("anthropic"), Ok(None));
        assert!(!file.exists(), "loading wrote the file");

        store.save("anthropic", &Credential::api_key(KEY)).unwrap();
        store.save("openai", &Credential::api_key(OTHER)).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(holds_no_part_of(&text, KEY), "{text}");
        assert!(holds_no_part_of(&text, OTHER), "{text}");

        // A restart opens the file afresh.
        let reopened = Protected::at(Some(file.clone()), Dpapi);
        assert_eq!(
            reopened.load("anthropic"),
            Ok(Some(Credential::api_key(KEY)))
        );
        assert_eq!(
            reopened.load("openai"),
            Ok(Some(Credential::api_key(OTHER)))
        );
        assert_eq!(reopened.load("nowhere"), Ok(None));
    }

    #[cfg(windows)]
    #[test]
    fn a_damaged_or_moved_saved_key_is_an_error_and_never_read_as_plaintext() {
        let scratch = Scratch::new("credentials-damaged");
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), Dpapi);
        store.save("anthropic", &Credential::api_key(KEY)).unwrap();
        let text = fs::read_to_string(&file).unwrap();

        // The Anthropic blob copied under another Provider does not unprotect there.
        let moved = text.replacen("\"anthropic\"", "\"openai\"", 1);
        fs::write(&file, &moved).unwrap();
        let error = store.load("openai").unwrap_err();
        assert!(error.0.contains(FILE), "{error:?} does not name the file");

        // A changed byte, and plaintext in place of the blob, are errors too.
        let value = |text: &str| {
            let start = text.find("\"dpapi\": \"").unwrap() + "\"dpapi\": \"".len();
            let end = start + text[start..].find('"').unwrap();
            (start, end)
        };
        let (start, end) = value(&text);
        let mut damaged = text.clone();
        let flipped = if &text[end - 1..end] == "0" { "1" } else { "0" };
        damaged.replace_range(end - 1..end, flipped);
        fs::write(&file, &damaged).unwrap();
        assert!(store.load("anthropic").is_err());
        let hex: String = KEY.bytes().map(|byte| format!("{byte:02x}")).collect();
        let mut plain = text.clone();
        plain.replace_range(start..end, &hex);
        fs::write(&file, &plain).unwrap();
        assert!(store.load("anthropic").is_err());
        let mut raw = text;
        raw.replace_range(start..end, KEY);
        fs::write(&file, &raw).unwrap();
        assert!(store.load("anthropic").is_err());
    }

    #[test]
    fn a_secret_that_cannot_be_protected_is_not_saved() {
        let scratch = Scratch::new("credentials-refused");
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), Refusing);
        let error = store
            .save("anthropic", &Credential::api_key(KEY))
            .unwrap_err();
        assert!(error.0.contains("the protector refused"), "{error:?}");
        assert!(!file.exists(), "a file was written");

        // An existing file is left as it was.
        let mut scrambling = Protected::at(Some(file.clone()), Scrambling);
        scrambling
            .save("openai", &Credential::api_key(OTHER))
            .unwrap();
        let before = fs::read(&file).unwrap();
        assert!(store.save("anthropic", &Credential::api_key(KEY)).is_err());
        assert_eq!(fs::read(&file).unwrap(), before);
        assert!(holds_no_part_of(&String::from_utf8_lossy(&before), KEY));

        // Without a data directory nothing can be saved.
        let mut nowhere = Protected::at(None, Scrambling);
        assert!(nowhere
            .save("anthropic", &Credential::api_key(KEY))
            .is_err());
        assert_eq!(nowhere.load("anthropic"), Ok(None));
        assert_eq!(nowhere.remove("anthropic"), Ok(false));
    }

    #[test]
    fn removing_one_provider_keeps_the_other() {
        let scratch = Scratch::new("credentials-remove");
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), Scrambling);
        assert_eq!(store.remove("anthropic"), Ok(false));
        assert!(!file.exists(), "removing nothing wrote the file");
        store.save("anthropic", &Credential::api_key(KEY)).unwrap();
        store.save("openai", &Credential::api_key(OTHER)).unwrap();

        assert_eq!(store.remove("anthropic"), Ok(true));
        assert_eq!(store.remove("anthropic"), Ok(false));
        let reopened = Protected::at(Some(file.clone()), Scrambling);
        assert_eq!(reopened.load("anthropic"), Ok(None));
        assert_eq!(
            reopened.load("openai"),
            Ok(Some(Credential::api_key(OTHER)))
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_fingerprint_is_a_keyed_digest_that_holds_no_part_of_the_key() {
        // HMAC-SHA256 under the label 'ryuzi environment key approval', computed independently.
        assert_eq!(
            fingerprint("abc").as_deref(),
            Some("4c7e2b7cde95654cf0a648b2a0fe12f723f9ea4225fcefff5018c92f1ce94c7a")
        );
        let print = fingerprint(KEY).unwrap();
        assert_eq!(print.len(), 64);
        assert!(holds_no_part_of(&print, KEY));
        assert_ne!(fingerprint(OTHER), Some(print));
    }
}
