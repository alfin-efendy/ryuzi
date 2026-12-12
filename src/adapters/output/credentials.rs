//! Where credentials are kept. `Protected` saves each Provider's credential in
//! `credentials.json` in the global data directory (ADR 0004), protected for the current Windows
//! user with DPAPI (ADR 0002): a secret that cannot be protected is not saved, and one that
//! cannot be unprotected is an error, never read as plaintext. `Memory` keeps credentials for the
//! process only, as tests seed them. The fingerprint names an environment key the user answered
//! about without keeping any part of it (ADR 0010).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::adapters::output::profile;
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

/// Current-user DPAPI (ADR 0002): `CryptProtectData` with the scope as its entropy and no UI.
/// Off Windows nothing can be protected, so every save fails.
pub struct Dpapi;

impl Protect for Dpapi {
    fn protect(&self, secret: &[u8], scope: &str) -> Result<Vec<u8>, String> {
        windows::protect(secret, scope)
    }

    fn unprotect(&self, blob: &[u8], scope: &str) -> Result<Vec<u8>, String> {
        windows::unprotect(blob, scope)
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
        Protected::at(profile::data_dir().map(|dir| dir.join(FILE)), Dpapi)
    }
}

/// The method of every credential saved here: an API key.
const API_KEY: &str = "api_key";

impl<P: Protect> Protected<P> {
    pub fn at(file: Option<PathBuf>, protector: P) -> Protected<P> {
        Protected { file, protector }
    }

    /// What a failure with the file at `path` reads as, naming the file.
    fn failed(path: &Path, why: impl fmt::Display) -> StoreError {
        StoreError(format!("{}: {why}", path.display()))
    }
}

/// The scope a Provider's secret is protected for.
fn scope(provider: &str) -> String {
    format!("ryuzi credential: {provider}")
}

impl<P: Protect> CredentialStore for Protected<P> {
    fn load(&self, provider: &str) -> Result<Option<Credential>, StoreError> {
        let Some(path) = &self.file else {
            return Ok(None);
        };
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Self::failed(path, error)),
        };
        let saved: Map<String, Value> =
            serde_json::from_slice(&bytes).map_err(|error| Self::failed(path, error))?;
        let Some(entry) = saved.get(provider) else {
            return Ok(None);
        };
        let unreadable = |why: &str| Self::failed(path, format!("the {provider} key {why}"));
        if entry.get("method").and_then(Value::as_str) != Some(API_KEY) {
            return Err(unreadable("has an unknown method"));
        }
        let blob = entry
            .get("dpapi")
            .and_then(Value::as_str)
            .and_then(from_hex)
            .ok_or_else(|| unreadable("is not a protected value"))?;
        let secret = self
            .protector
            .unprotect(&blob, &scope(provider))
            .map_err(|why| unreadable(&format!("cannot be unprotected: {why}")))?;
        let secret = String::from_utf8(secret).map_err(|_| unreadable("is not text"))?;
        Ok(Some(Credential::api_key(secret)))
    }

    fn save(&mut self, provider: &str, credential: &Credential) -> Result<(), StoreError> {
        let path = self
            .file
            .as_ref()
            .ok_or_else(|| StoreError("no profile folder to save it in".into()))?;
        // Protected first: a secret that cannot be protected leaves the file as it was.
        let blob = self
            .protector
            .protect(credential.secret().as_bytes(), &scope(provider))
            .map_err(StoreError)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|error| Self::failed(path, error))?;
        }
        profile::update_object(path, |saved| {
            let entry = json!({ "method": API_KEY, "dpapi": to_hex(&blob) });
            saved.insert(provider.to_owned(), entry);
        })
        .map_err(|error| StoreError(error.to_string()))?;
        Ok(())
    }

    fn remove(&mut self, provider: &str) -> Result<bool, StoreError> {
        let Some(path) = &self.file else {
            return Ok(false);
        };
        if !path.exists() {
            return Ok(false);
        }
        let mut removed = false;
        profile::update_object(path, |saved| removed = saved.remove(provider).is_some())
            .map_err(|error| StoreError(error.to_string()))?;
        Ok(removed)
    }
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

/// The label under which an environment key is digested.
const FINGERPRINT_LABEL: &[u8] = b"ryuzi environment key approval";

/// A name for the environment key `secret`, trimmed, that keeps no part of it: the hex
/// HMAC-SHA256 of the key under a fixed label. `None` where the platform's hash is not
/// available.
pub fn fingerprint(secret: &str) -> Option<String> {
    windows::hmac_sha256(FINGERPRINT_LABEL, secret.trim().as_bytes()).map(|digest| to_hex(&digest))
}

/// The hex SHA-256 of `bytes`. `None` where the platform's hash is not available.
pub fn sha256_hex(bytes: &[u8]) -> Option<String> {
    windows::sha256(bytes).map(|digest| to_hex(&digest))
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::{io, ptr, slice};

    #[repr(C)]
    struct Blob {
        size: u32,
        data: *mut u8,
    }

    impl Blob {
        fn of(bytes: &[u8]) -> Blob {
            Blob {
                size: bytes.len() as u32,
                data: bytes.as_ptr().cast_mut(),
            }
        }
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
    /// The pseudo-handle of CNG's HMAC-SHA256 provider (`BCRYPT_HMAC_SHA256_ALG_HANDLE`).
    const HMAC_SHA256: usize = 0xb1;
    /// The pseudo-handle of CNG's SHA-256 provider (`BCRYPT_SHA256_ALG_HANDLE`).
    const SHA256: usize = 0x41;

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            data_in: *const Blob,
            description: *const u16,
            entropy: *const Blob,
            reserved: *mut c_void,
            prompt: *const c_void,
            flags: u32,
            data_out: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            data_in: *const Blob,
            description: *mut *mut u16,
            entropy: *const Blob,
            reserved: *mut c_void,
            prompt: *const c_void,
            flags: u32,
            data_out: *mut Blob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }

    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptHash(
            algorithm: *mut c_void,
            secret: *const u8,
            secret_size: u32,
            input: *const u8,
            input_size: u32,
            output: *mut u8,
            output_size: u32,
        ) -> i32;
    }

    /// Copies the output blob and frees it. An empty output, which may come without a buffer,
    /// is an empty secret.
    ///
    /// # Safety
    /// `blob` must have been filled by a successful DPAPI call.
    unsafe fn take(blob: Blob) -> Vec<u8> {
        if blob.data.is_null() {
            return Vec::new();
        }
        let bytes = match blob.size {
            0 => Vec::new(),
            // SAFETY: DPAPI filled `blob` with `size` readable bytes it allocated with
            // LocalAlloc, and the pointer is not null.
            size => unsafe { slice::from_raw_parts(blob.data, size as usize) }.to_vec(),
        };
        // SAFETY: the memory came from LocalAlloc and is freed once.
        unsafe { LocalFree(blob.data.cast()) };
        bytes
    }

    pub fn protect(secret: &[u8], scope: &str) -> Result<Vec<u8>, String> {
        let input = Blob::of(secret);
        let entropy = Blob::of(scope.as_bytes());
        let mut output = Blob {
            size: 0,
            data: ptr::null_mut(),
        };
        // SAFETY: the input and entropy blobs point at live slices DPAPI only reads; the output
        // blob is written by DPAPI; the optional pointers are null.
        let done = unsafe {
            CryptProtectData(
                &input,
                ptr::null(),
                &entropy,
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if done == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        // SAFETY: the call succeeded.
        Ok(unsafe { take(output) })
    }

    pub fn unprotect(blob: &[u8], scope: &str) -> Result<Vec<u8>, String> {
        let input = Blob::of(blob);
        let entropy = Blob::of(scope.as_bytes());
        let mut output = Blob {
            size: 0,
            data: ptr::null_mut(),
        };
        // SAFETY: as in `protect`; no description is asked for.
        let done = unsafe {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                &entropy,
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if done == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        // SAFETY: the call succeeded.
        Ok(unsafe { take(output) })
    }

    pub fn hmac_sha256(key: &[u8], message: &[u8]) -> Option<[u8; 32]> {
        hash(HMAC_SHA256, key, message)
    }

    pub fn sha256(message: &[u8]) -> Option<[u8; 32]> {
        hash(SHA256, &[], message)
    }

    fn hash(algorithm: usize, key: &[u8], message: &[u8]) -> Option<[u8; 32]> {
        let mut digest = [0u8; 32];
        let key_ptr = if key.is_empty() {
            ptr::null()
        } else {
            key.as_ptr()
        };
        // SAFETY: the pseudo-handle needs no opening; key and message are live slices CNG only
        // reads (a hash without a key takes a null one), and the output buffer holds the 32 bytes
        // of the digest.
        let status = unsafe {
            BCryptHash(
                algorithm as *mut c_void,
                key_ptr,
                key.len() as u32,
                message.as_ptr(),
                message.len() as u32,
                digest.as_mut_ptr(),
                digest.len() as u32,
            )
        };
        (status == 0).then_some(digest)
    }
}

#[cfg(not(windows))]
mod windows {
    pub fn protect(_secret: &[u8], _scope: &str) -> Result<Vec<u8>, String> {
        Err("DPAPI is available only on Windows".into())
    }

    pub fn unprotect(_blob: &[u8], _scope: &str) -> Result<Vec<u8>, String> {
        Err("DPAPI is available only on Windows".into())
    }

    pub fn hmac_sha256(_key: &[u8], _message: &[u8]) -> Option<[u8; 32]> {
        None
    }

    pub fn sha256(_message: &[u8]) -> Option<[u8; 32]> {
        None
    }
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

    /// An empty secret protects and unprotects to an empty secret, whether or not DPAPI's empty
    /// output comes with a buffer.
    #[cfg(windows)]
    #[test]
    fn an_empty_secret_round_trips_through_dpapi() {
        let blob = Dpapi.protect(b"", &scope("anthropic")).unwrap();
        assert!(!blob.is_empty());
        assert_eq!(Dpapi.unprotect(&blob, &scope("anthropic")), Ok(Vec::new()));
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

    #[cfg(windows)]
    #[test]
    fn sha256_is_the_standard_digest() {
        // FIPS 180-2's examples.
        assert_eq!(
            sha256_hex(b"abc").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(
            sha256_hex(b"").as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
    }
}
