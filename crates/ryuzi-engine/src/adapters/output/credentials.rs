//! Where credentials are kept. `Protected` saves each Provider's credential in
//! `credentials.json` in the global data directory (ADR 0004), protected for the current user
//! by DPAPI or the macOS Keychain (ADRs 0002 and 0102). An unprotected secret is not saved. One that
//! cannot be unprotected is an error, never read as plaintext. `Memory` keeps credentials for the
//! process only, as tests seed them. The fingerprint names an environment key the user answered
//! about without keeping any part of it (ADR 0010).

use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Map, Value};

use super::enrollment::GrantError;
use crate::adapters::output::profile;
use crate::application::chat::accounts::SavedAccounts;
use crate::application::chat::Delta;
use crate::application::chat::{Credential, CredentialStore, StoreError};
use crate::application::retry::Interrupt;
use crate::domain::turn::{Answer, Event, Reply, TurnError};

#[derive(Default)]
pub struct Memory {
    limits: super::quota::Deadlines,
    credentials: Vec<(String, Credential)>,
    saved: Option<Arc<dyn SavedAccounts>>,
}

impl Memory {
    /// The store with `credential` for `provider`.
    pub fn with(mut self, provider: &str, credential: Credential) -> Memory {
        self.credentials.retain(|(id, _)| id != provider);
        self.credentials.push((provider.to_owned(), credential));
        self
    }

    /// The store of a run that keeps one credential for each Provider, and goes on at a limit with
    /// the accounts of `saved`.
    pub fn beside(mut self, saved: Option<Arc<dyn SavedAccounts>>) -> Memory {
        self.saved = saved;
        self
    }
}

impl CredentialStore for Memory {
    fn saved_accounts(&self) -> Option<Arc<dyn SavedAccounts>> {
        self.saved.clone()
    }

    fn combo_limits(&self) -> Option<Box<dyn crate::application::chat::ComboLimits>> {
        Some(Box::new(self.limits.clone()))
    }

    fn quota(
        &self,
        provider: &str,
        key: &Credential,
        model: &str,
    ) -> Option<crate::application::combo::QuotaSnapshot> {
        if key.is_plan() {
            super::plan::snapshot_for(provider, key, model)
        } else {
            super::quota::snapshot(provider, key, model)
        }
    }

    fn load(&self, provider: &str) -> Result<Option<Credential>, StoreError> {
        Ok(self
            .credentials
            .iter()
            .find(|(id, _)| id == provider)
            .map(|(_, credential)| credential.clone()))
    }

    #[cfg(any(test, feature = "testing"))]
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
pub trait Protect: Clone + Send + Sync + 'static {
    fn protect(&self, secret: &[u8], scope: &str) -> Result<Vec<u8>, String>;
    fn unprotect(&self, blob: &[u8], scope: &str) -> Result<Vec<u8>, String>;
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::Keychain as UserProtection;
#[cfg(not(target_os = "macos"))]
pub use Dpapi as UserProtection;

/// Current-user DPAPI (ADR 0002). The adapter refuses access where DPAPI is unavailable.
#[derive(Clone, Default)]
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
#[derive(Clone)]
pub struct Protected<P: Protect = UserProtection> {
    file: Option<PathBuf>,
    protector: P,
}

/// Check only the parsed provider fields. A diagnostic may echo arbitrary prompt text.
pub(super) fn refused(status: u16, kind: Option<&str>, code: Option<&str>) -> bool {
    matches!(status, 400 | 401 | 403)
        && [kind, code].into_iter().flatten().any(|tag| {
            matches!(
                tag,
                "token_revoked"
                    | "access_token_revoked"
                    | "refresh_token_revoked"
                    | "grant_revoked"
                    | "session_revoked"
            ) || status == 401
                && matches!(
                    tag,
                    "authentication_error" | "invalid_api_key" | "invalid_token" | "token_expired"
                )
        })
}

/// A failed sign-in or refresh as the Turn's error: in a Combo, a refusal of
/// the account itself moves the Combo on and is not retried.
pub(super) fn grant_failure(combo: bool, error: GrantError) -> TurnError {
    let (status, message) = match error {
        GrantError::Interrupted => return TurnError::Interrupted,
        GrantError::Invalid(message) | GrantError::Unanswered(message) => {
            return TurnError::Invalid(message)
        }
        GrantError::Forbidden(message) => (403, message),
        GrantError::Refused(status, message) => (status, message),
    };
    if !combo {
        return TurnError::Invalid(message);
    }
    TurnError::Answered(Box::new(Answer {
        status,
        message,
        account_refused: true,
        should_retry: Some("false".into()),
        ..Default::default()
    }))
}

/// [`grant_failure`] of the sign-in that a request goes out on: outside a Combo it says whether the
/// sign-in itself was refused, by its service or as one that lacks what requests need, changed or is
/// gone, for the switch between the accounts (ADR 0101).
pub(super) fn sign_in_failure(combo: bool, error: GrantError) -> TurnError {
    let refused = match &error {
        GrantError::Refused(..) | GrantError::Forbidden(_) | GrantError::Invalid(_) => true,
        GrantError::Unanswered(_) => false,
        GrantError::Interrupted => return grant_failure(combo, error),
    };
    match (combo, grant_failure(combo, error)) {
        (true, error) => error,
        (false, error) => TurnError::SignIn {
            refused,
            error: Box::new(error),
        },
    }
}

/// A subscription's 401 that remains after its token was refreshed refuses the account, whatever
/// the body's tags, which only give the reason shown; it is final.
pub(super) fn refuse_refreshed(answer: &mut Answer) {
    answer.account_refused = true;
    answer.should_retry = Some("false".into());
}

/// Refresh at most once, and never replay a request after output or a follow-up, nor a short
/// helper's beyond its attempts.
pub(super) fn send_authorized<T>(
    combo: bool,
    mut load: impl FnMut(Option<&Credential>) -> Result<(Credential, bool), GrantError>,
    mut send: impl FnMut(
        &Credential,
        &mut dyn FnMut(Delta),
        &mut dyn FnMut(Event),
    ) -> Result<T, TurnError>,
    delta: &mut dyn FnMut(Delta),
    event: &mut dyn FnMut(Event),
    stop: &Interrupt,
) -> Result<T, TurnError> {
    let failure = |error| sign_in_failure(combo, error);
    let (mut key, mut refreshed) = load(None).map_err(failure)?;
    loop {
        if stop.is_set() {
            return Err(TurnError::Interrupted);
        }
        let started = std::cell::Cell::new(false);
        let mut result = send(
            &key,
            &mut |part| {
                if !matches!(part, Delta::Retry(_) | Delta::Resent) {
                    started.set(true);
                }
                delta(part)
            },
            &mut |part| {
                if !matches!(part, Event::Retry(_)) {
                    started.set(true);
                }
                event(part)
            },
        );
        if let Err(TurnError::Answered(answer)) = &mut result {
            if answer.status == 401 && !answer.is_service_restriction() {
                if refreshed {
                    refuse_refreshed(answer);
                } else if !started.get() && !stop.is_set() && !stop.spent() {
                    (key, _) = load(Some(&key)).map_err(failure)?;
                    refreshed = true;
                    delta(Delta::Resent);
                    continue;
                }
            }
        }
        return result;
    }
}

impl Protected<UserProtection> {
    pub(super) fn subscription(
        &self,
        provider: &str,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        stop: &Interrupt,
        send: impl FnMut(
            &Credential,
            &mut dyn FnMut(Delta),
            &mut dyn FnMut(Event),
        ) -> Result<Reply, TurnError>,
    ) -> Result<Reply, TurnError> {
        send_authorized(
            credential.combo,
            |rejected| self.load_plan(provider, credential, stop, rejected),
            send,
            delta,
            event,
            stop,
        )
    }

    pub(super) fn subscription_key(
        &self,
        provider: &str,
        credential: &Credential,
        stop: &Interrupt,
    ) -> Result<Credential, TurnError> {
        self.load_plan(provider, credential, stop, None)
            .map(|(key, _)| key)
            .map_err(|error| sign_in_failure(credential.combo, error))
    }

    pub fn plan_key(
        &self,
        provider: &str,
        credential: &Credential,
        stop: &Interrupt,
    ) -> Result<Credential, String> {
        if provider == super::opencode::OpenCodeGo::ID {
            return super::opencode::device::current(self, &Default::default(), credential, stop)
                .map_err(|error| error.message().into());
        }
        self.load_plan(provider, credential, stop, None)
            .map(|(key, _)| key)
            .map_err(GrantError::message)
    }

    fn load_plan(
        &self,
        provider: &str,
        credential: &Credential,
        stop: &Interrupt,
        rejected: Option<&Credential>,
    ) -> Result<(Credential, bool), GrantError> {
        if stop.is_set() {
            return Err(GrantError::Interrupted);
        }
        super::enrollment::validate(
            provider,
            credential
                .authorization
                .as_deref()
                .ok_or("Subscription sign-in required.")?,
        )?;
        let mut refreshed = false;
        let result = self.oauth_key_with(provider, credential, rejected, stop, |data| {
            refreshed = true;
            super::enrollment::refresh(provider, data, stop)
        });
        if stop.is_set() {
            return Err(GrantError::Interrupted);
        }
        let mut key = result?;
        key.combo = credential.combo;
        credential.note_rotation(provider, &key);
        Ok((key, refreshed))
    }

    /// Without a data directory nothing is saved and a save fails.
    pub fn open() -> Self {
        Protected::at(
            profile::data_dir().map(|dir| dir.join(FILE)),
            Default::default(),
        )
    }
}

/// The method of every credential saved here: an API key.
const API_KEY: &str = "api_key";
const LEGACY_ID: &str = "default";

impl<P: Protect> Protected<P> {
    pub fn at(file: Option<PathBuf>, protector: P) -> Protected<P> {
        Protected { file, protector }
    }

    pub fn catalog_cache(&self) -> Option<super::catalog::cache::Cache> {
        Some(super::catalog::cache::Cache::new(self.dir()?))
    }

    /// The data directory it is kept in.
    pub(super) fn dir(&self) -> Option<&Path> {
        self.file.as_ref()?.parent()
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

#[derive(Clone, Debug)]
pub struct Account {
    pub method: &'static str,
    pub id: String,
    pub label: String,
    pub default: bool,
}
pub enum Change<'a> {
    Add(&'a str, &'a Credential, bool),
    Use(&'a str),
    Delete(&'a str),
    DeleteSelected(&'a str, &'a str),
    Rename(&'a str, &'a str),
    Move(&'a str, bool),
    #[cfg(any(test, feature = "testing"))]
    Save(&'a Credential),
    Remove,
}
pub fn label_ok(label: &str) -> Result<(), StoreError> {
    if label.is_empty()
        || label.starts_with('-')
        || label.len() > 64
        || !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(StoreError(
            "Choose a label with 1–64 letters, digits, dots, underscores or hyphens.".into(),
        ));
    }
    Ok(())
}
fn invalid() -> StoreError {
    StoreError("Invalid saved account data".into())
}

fn account_changed(provider: &str) -> StoreError {
    StoreError(format!(
        "The saved {provider} account changed or was removed. Select the account again."
    ))
}

/// Legacy files have no revision. Derive one from the protected value and carry it
/// across migration so changing the label or default does not invalidate the pin.
fn revision(entry: &Value) -> Result<Cow<'_, str>, StoreError> {
    if entry.get("id").is_some() {
        return entry["revision"]
            .as_str()
            .filter(|revision| !revision.is_empty())
            .map(Cow::Borrowed)
            .ok_or_else(invalid);
    }
    let blob = entry["dpapi"].as_str().ok_or_else(invalid)?;
    let mut hash = DefaultHasher::new();
    blob.hash(&mut hash);
    Ok(Cow::Owned(format!("legacy-{:016x}", hash.finish())))
}

fn entry_by_id<'a>(data: &'a Value, id: &str) -> Result<Option<&'a Value>, StoreError> {
    match data.get("accounts") {
        Some(rows) => Ok(rows
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .find(|row| row["id"] == id)),
        None => Ok((id == LEGACY_ID).then_some(data)),
    }
}

impl<P: Protect> Protected<P> {
    fn read(&self, provider: &str) -> Result<Option<Value>, StoreError> {
        #[cfg(feature = "testing")]
        assert!(
            std::env::var_os("RYUZI_TEST_FREE_MODELS").is_none()
                && std::env::var_os("RYUZI_TEST_GO_MODELS").is_none(),
            "the terminal proof must not consult saved credentials"
        );
        let Some(path) = &self.file else {
            return Ok(None);
        };
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Self::failed(path, e)),
        };
        let mut data: Map<String, Value> =
            serde_json::from_slice(&bytes).map_err(|e| Self::failed(path, e))?;
        Ok(data.remove(provider))
    }

    pub fn accounts(&self, provider: &str) -> Result<Vec<Account>, StoreError> {
        let Some(data) = self.read(provider)? else {
            return Ok(vec![]);
        };
        if data.get("accounts").is_none() {
            return Ok(vec![Account {
                method: API_KEY,
                id: LEGACY_ID.into(),
                label: "default".into(),
                default: true,
            }]);
        }
        data["accounts"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .map(|a| {
                let label = a["label"].as_str().ok_or_else(invalid)?;
                label_ok(label)?;
                let id = a["id"].as_str().ok_or_else(invalid)?;
                label_ok(id)?;
                Ok(Account {
                    method: match a["method"].as_str() {
                        Some("oauth") if provider == "openai" => "oauth",
                        Some("plan")
                            if matches!(
                                provider,
                                "openai" | "anthropic" | "antigravity" | "opencode-go"
                            ) =>
                        {
                            "plan"
                        }
                        Some(API_KEY) => API_KEY,
                        _ => return Err(invalid()),
                    },
                    id: id.to_owned(),
                    label: label.to_owned(),
                    default: data["default"] == id,
                })
            })
            .collect()
    }

    /// The credentials of the accounts of `provider` in the list's order, all from one look at the
    /// file: without one that cannot be read itself. An error is about the file.
    pub(super) fn credentials(&self, provider: &str) -> Result<Vec<Credential>, StoreError> {
        let Some(data) = self.read(provider)? else {
            return Ok(Vec::new());
        };
        let entries = match data.get("accounts") {
            Some(entries) => entries.as_array().ok_or_else(invalid)?.as_slice(),
            None => std::slice::from_ref(&data),
        };
        let entries = entries.iter();
        Ok(entries
            .filter_map(|entry| self.decode(provider, entry).ok())
            .collect())
    }

    fn decode(&self, provider: &str, entry: &Value) -> Result<Credential, StoreError> {
        let fail = |why: &str| {
            Self::failed(
                self.file.as_deref().unwrap_or(Path::new(FILE)),
                format!("the {provider} key {why}"),
            )
        };
        let plan = matches!(
            provider,
            "openai" | "anthropic" | "antigravity" | "opencode-go"
        ) && entry["method"] == "plan";
        let oauth = plan || (provider == "openai" && entry["method"] == "oauth");
        if !oauth && entry["method"] != API_KEY {
            return Err(fail("has an unknown method"));
        }
        // The legacy field name denotes the protected bytes. Each platform accepts only
        // its own format, so an unreadable value never falls back to plaintext.
        let blob = entry["dpapi"]
            .as_str()
            .and_then(from_hex)
            .ok_or_else(|| fail("is not a protected value"))?;
        let id = match entry.get("id") {
            Some(value) => value.as_str().ok_or_else(invalid)?,
            None => LEGACY_ID,
        };
        let mut binding = scope(provider);
        if entry.get("id").is_some() {
            binding.push_str(&format!(":{id}"));
        }
        if oauth {
            binding.push_str(if plan { ":plan" } else { ":oauth" });
        }
        let secret = self
            .protector
            .unprotect(&blob, &binding)
            .map_err(|why| fail(&format!("cannot be unprotected: {why}")))?;
        let mut credential = if oauth {
            let data: Value = serde_json::from_slice(&secret).map_err(|_| invalid())?;
            if data.get("plan_provider").is_some() != plan
                || (plan && data["plan_provider"] != provider)
            {
                return Err(invalid());
            }
            Credential::oauth(data, None)?
        } else {
            Credential::api_key(String::from_utf8(secret).map_err(|_| fail("is not text"))?)
        };
        credential.account_id = Some(id.to_owned());
        credential.account_label = entry["label"].as_str().map(str::to_owned);
        credential.revision = Some(revision(entry)?.into_owned());
        Ok(credential)
    }

    fn protect_account(
        &self,
        provider: &str,
        id: &str,
        key: &Credential,
    ) -> Result<String, StoreError> {
        let mut binding = scope(&format!("{provider}:{id}"));
        let data;
        let bytes = if let Some(auth) = &key.authorization {
            if key.is_plan() {
                if !matches!(
                    provider,
                    "anthropic" | "openai" | "antigravity" | "opencode-go"
                ) || auth["plan_provider"] != provider
                {
                    return Err(invalid());
                }
                binding.push_str(":plan");
            } else if provider == "openai" {
                binding.push_str(":oauth");
            } else {
                return Err(invalid());
            }
            data = serde_json::to_vec(auth.as_ref()).map_err(|_| invalid())?;
            data.as_slice()
        } else {
            key.secret().as_bytes()
        };
        self.protector
            .protect(bytes, &binding)
            .map(|blob| to_hex(&blob))
            .map_err(StoreError)
    }

    fn encode(
        &self,
        provider: &str,
        id: &str,
        label: &str,
        revision: &str,
        key: &Credential,
    ) -> Result<Value, StoreError> {
        Ok(json!({
            "id": id,
            "label": label,
            "method": key.method(),
            "dpapi": self.protect_account(provider, id, key)?,
            "revision": revision,
        }))
    }

    pub fn named(&self, provider: &str, label: &str) -> Result<Credential, StoreError> {
        let missing = || StoreError(format!("No saved account named {label} for {provider}."));
        let data = self.read(provider)?.ok_or_else(missing)?;
        if let Some(rows) = data["accounts"].as_array() {
            return self.decode(
                provider,
                rows.iter()
                    .find(|a| a["label"] == label)
                    .ok_or_else(missing)?,
            );
        }
        if label != "default" {
            return Err(missing());
        }
        self.decode(provider, &data)
    }

    pub fn by_id(&self, provider: &str, id: &str) -> Result<Credential, StoreError> {
        self.account_by_id(provider, id, true)
    }

    fn account_by_id(
        &self,
        provider: &str,
        id: &str,
        combo: bool,
    ) -> Result<Credential, StoreError> {
        let missing = || {
            if !combo {
                return account_changed(provider);
            }
            StoreError(format!(
                "Missing account for {provider}. Edit the Combo to select a saved account."
            ))
        };
        let data = self.read(provider)?.ok_or_else(missing)?;
        let entry = entry_by_id(&data, id)?.ok_or_else(missing)?;
        self.decode(provider, entry)
    }

    /// Recheck the protected account before dispatch. Process-only credentials have no pin.
    pub(crate) fn validate(
        &self,
        provider: &str,
        credential: &Credential,
    ) -> Result<(), StoreError> {
        self.current(provider, credential).map(|_| ())
    }

    fn current(
        &self,
        provider: &str,
        credential: &Credential,
    ) -> Result<Option<Credential>, StoreError> {
        let changed = || account_changed(provider);
        match (&credential.account_id, &credential.revision) {
            (Some(id), Some(expected)) => {
                let data = self.read(provider)?.ok_or_else(changed)?;
                let entry = entry_by_id(&data, id)?.ok_or_else(changed)?;
                if revision(entry)?.as_ref() != expected {
                    return Err(changed());
                }
                self.decode(provider, entry).map(Some)
            }
            (None, None) => Ok(None),
            _ => Err(changed()),
        }
    }

    pub(super) fn oauth_key_with(
        &self,
        provider: &str,
        credential: &Credential,
        rejected: Option<&Credential>,
        stop: &Interrupt,
        refresh: impl FnOnce(&Value) -> Result<Value, GrantError>,
    ) -> Result<Credential, GrantError> {
        let due = |auth: &Value| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|error| error.to_string())?
                .as_secs();
            // On a Codex 401 a concurrent rotation wins even if its expiry is close.
            Ok(
                if provider == "openai" && auth["plan_provider"] == "openai" {
                    rejected.map_or_else(
                        || super::enrollment::codex_due(auth, now),
                        |key| auth["access_token"] == key.secret(),
                    )
                } else {
                    rejected.is_some_and(|key| auth["access_token"] == key.secret())
                        || auth["expires_at"].as_u64().unwrap_or(0) <= now + 60
                },
            )
        };
        self.oauth_key_if(provider, credential, stop, due, refresh)
    }

    /// Decide whether to renew only after rereading the pinned account under its lock.
    pub(super) fn oauth_key_if(
        &self,
        provider: &str,
        credential: &Credential,
        stop: &Interrupt,
        due: impl FnOnce(&Value) -> Result<bool, GrantError>,
        refresh: impl FnOnce(&Value) -> Result<Value, GrantError>,
    ) -> Result<Credential, GrantError> {
        let id = credential
            .account_id
            .as_deref()
            .ok_or("No saved OAuth account.")?;
        label_ok(id).map_err(|error| error.0)?;
        let path = self.file.as_deref().ok_or("No profile folder.")?;
        let expected = credential
            .authorization
            .as_deref()
            .ok_or("Expected an OAuth sign-in.")?;
        let guard = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_file_name(format!("refresh-{id}.lock")))
            .map_err(|error| GrantError::Unanswered(error.to_string()))?;
        loop {
            if stop.is_set() {
                return Err(GrantError::Interrupted);
            }
            match guard.try_lock() {
                Ok(()) => break,
                Err(fs::TryLockError::WouldBlock) => {
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
                Err(fs::TryLockError::Error(error)) => {
                    return Err(GrantError::Unanswered(error.to_string()))
                }
            }
        }

        // Saved accounts that cannot be read just then say nothing against this one.
        self.read(provider)
            .map_err(|error| GrantError::Unanswered(error.0))?;
        let codex = provider == "openai" && expected["plan_provider"] == "openai";
        // Only a known ChatGPT account can establish continuity across sign-ins.
        let mut saved = if codex
            && credential.revision.is_some()
            && expected["chatgpt_account_id"]
                .as_str()
                .is_some_and(|id| !id.is_empty())
        {
            self.account_by_id(provider, id, credential.combo)
                .map_err(|error| error.0)?
        } else {
            self.current(provider, credential)
                .map_err(|error| error.0)?
                .ok_or("No saved OAuth account.")?
        };
        let auth = saved
            .authorization
            .as_deref()
            .ok_or("The account changed. Sign in again.")?;
        if stop.is_set() {
            return Err(GrantError::Interrupted);
        }
        if expected["plan_provider"] != auth["plan_provider"]
            || (codex && expected["chatgpt_account_id"] != auth["chatgpt_account_id"])
            || expected["client_id"] != auth["client_id"]
            || auth["client_id"].as_str().is_none_or(str::is_empty)
        {
            return Err("The subscription account changed. Select it again.".into());
        }
        if !due(auth)? {
            let token = auth["access_token"]
                .as_str()
                .ok_or("Missing OAuth authorization.")?
                .to_owned();
            return Ok(saved.with_access_token(token));
        }

        // Persist a complete rotation even if Escape races the successful reply.
        let updated = match refresh(auth) {
            Err(_) if stop.is_set() => return Err(GrantError::Interrupted),
            Err(GrantError::Refused(status, reason)) if codex => {
                // A sign-in may replace this account during the exchange. Only
                // recommend replacing the grant the service actually refused.
                let current = self.current(provider, &saved).map_err(|error| error.0)?;
                let current = current
                    .filter(|key| key == &saved)
                    .ok_or("The subscription account changed. Select it again.")?;
                let label = current
                    .account_label
                    .as_deref()
                    .ok_or("Missing account label.")?;
                label_ok(label).map_err(|error| error.0)?;
                let label = crate::domain::secret::masked(label);
                return Err(GrantError::Refused(
                    status,
                    format!(
                        "OpenAI ChatGPT subscription sign-in {reason} (HTTP {status}). Sign in again with ryuzi auth login openai --account {label} --method codex --replace"
                    ),
                ));
            }
            result => result?,
        };
        if updated["plan_provider"] != auth["plan_provider"]
            || updated["client_id"] != auth["client_id"]
            || (codex && updated["chatgpt_account_id"] != auth["chatgpt_account_id"])
        {
            return Err("Authorization changed during refresh.".into());
        }
        let renewed = Credential::oauth(updated, None).map_err(|error| error.0)?;
        let protected = self
            .protect_account(provider, id, &renewed)
            .map_err(|error| error.0)?;
        let mut stored = false;
        profile::update_object(path, |data| {
            let row = data
                .get_mut(provider)
                .and_then(|provider| provider.get_mut("accounts"))
                .and_then(Value::as_array_mut)
                .and_then(|rows| rows.iter_mut().find(|row| row["id"] == id));
            if let Some(row) = row {
                // A rename can commit while the refresh runs. A changed credential cannot.
                if self.decode(provider, row).as_ref() == Ok(&saved) {
                    row["dpapi"] = json!(protected);
                    saved.account_label = row["label"].as_str().map(str::to_owned);
                    stored = true;
                }
            }
        })
        .map_err(|error| GrantError::Unanswered(error.to_string()))?;
        if !stored {
            return Err("The saved subscription account changed or was removed during refresh. Select the account again.".into());
        }

        let token = renewed
            .authorization
            .as_deref()
            .and_then(|auth| auth["access_token"].as_str())
            .ok_or("Missing OAuth authorization.")?
            .to_owned();
        if stop.is_set() {
            return Err(GrantError::Interrupted);
        }
        saved.authorization = renewed.authorization;
        Ok(saved.with_access_token(token))
    }

    /// Updates fields of a saved grant in place (for example a discovered
    /// project ID), under the same lock and compare-and-swap as a refresh:
    /// if the saved grant changed since the caller read it, nothing is
    /// written. The account's revision is preserved.
    pub fn update_authorization(
        &self,
        provider: &str,
        credential: &Credential,
        mutate: impl FnOnce(&mut Map<String, Value>),
    ) -> Result<(), StoreError> {
        let id = credential
            .account_id
            .as_deref()
            .ok_or_else(|| StoreError("No saved OAuth account.".into()))?;
        label_ok(id)?;
        let path = self
            .file
            .as_deref()
            .ok_or_else(|| StoreError("No profile folder.".into()))?;
        let expected = credential
            .authorization
            .clone()
            .ok_or_else(|| StoreError("Expected an OAuth sign-in.".into()))?;
        let guard = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_file_name(format!("refresh-{id}.lock")))
            .map_err(|error| StoreError(error.to_string()))?;
        guard
            .lock()
            .map_err(|error| StoreError(error.to_string()))?;
        let saved = self
            .current(provider, credential)?
            .ok_or_else(|| StoreError("No saved OAuth account.".into()))?;
        if saved.authorization.as_deref() != Some(expected.as_ref()) {
            return Err(StoreError(
                "The saved subscription account changed or was removed. Select the account again."
                    .into(),
            ));
        }
        let mut grant = (*expected).clone();
        let Some(object) = grant.as_object_mut() else {
            return Err(invalid());
        };
        mutate(object);
        let updated = Credential::oauth(grant, None)?;
        let protected = self.protect_account(provider, id, &updated)?;
        let mut stored = false;
        profile::update_object(path, |data| {
            let row = data
                .get_mut(provider)
                .and_then(|provider| provider.get_mut("accounts"))
                .and_then(Value::as_array_mut)
                .and_then(|rows| rows.iter_mut().find(|row| row["id"] == id));
            if let Some(row) = row {
                if self.decode(provider, row).as_ref() == Ok(&saved) {
                    row["dpapi"] = json!(protected);
                    stored = true;
                }
            }
        })
        .map_err(|error| StoreError(error.to_string()))?;
        if !stored {
            return Err(StoreError(
                "The saved subscription account changed or was removed. Select the account again."
                    .into(),
            ));
        }
        Ok(())
    }

    pub fn change(&mut self, provider: &str, change: Change<'_>) -> Result<bool, StoreError> {
        let path = self
            .file
            .as_ref()
            .ok_or_else(|| StoreError("no profile folder to save it in".into()))?;
        let deleting = matches!(
            change,
            Change::Remove | Change::Delete(_) | Change::DeleteSelected(..)
        );
        let mut result = Ok(false);
        let mut removed = None;
        if !matches!(change, Change::Remove) || path.exists() {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).map_err(|e| Self::failed(path, e))?;
            }
            profile::update_object(path, |saved| {
                result = self.mutate(provider, saved, change, &mut removed);
            })
            .map_err(|e| StoreError(e.to_string()))?;
        }
        if deleting && result.is_ok() {
            // Only the row actually removed under the lock can identify the old revision.
            if provider == super::opencode::OpenCodeGo::ID {
                if let Some(row) = removed.as_ref().filter(|row| row["method"] == "plan") {
                    if let (Some(id), Some(revision)) =
                        (row["id"].as_str(), row["revision"].as_str())
                    {
                        super::plan::forget_go_revision(id, revision);
                    }
                }
            }
            if let Some(cache) = self.catalog_cache() {
                let codex = removed
                    .as_ref()
                    .filter(|row| provider == "openai" && row["method"] == "plan")
                    .and_then(|row| row["id"].as_str());
                cache.remove(provider, codex);
            }
        }
        result
    }

    fn mutate(
        &self,
        provider: &str,
        saved: &mut Map<String, Value>,
        change: Change<'_>,
        removed: &mut Option<Value>,
    ) -> Result<bool, StoreError> {
        let (mut rows, mut default) = match saved.get(provider) {
            None => (vec![], Value::Null),
            Some(data) if data.get("accounts").is_some() => (
                data["accounts"].as_array().ok_or_else(invalid)?.clone(),
                data["default"].clone(),
            ),
            Some(_) if matches!(change, Change::Remove) => {
                saved.remove(provider);
                return Ok(true);
            }
            Some(data) => {
                let key = self.decode(provider, data)?;
                let revision = key.revision.as_deref().ok_or_else(invalid)?;
                (
                    vec![self.encode(provider, LEGACY_ID, "default", revision, &key)?],
                    json!(LEGACY_ID),
                )
            }
        };
        let find = |label: &str| {
            rows.iter()
                .position(|a| a["label"] == label)
                .ok_or_else(|| StoreError(format!("Unknown account: {label}")))
        };
        let active = rows.iter().position(|a| a["id"] == default);
        let conflict =
            || StoreError("Account already exists. Choose another label or use --replace.".into());
        match change {
            Change::Add(label, key, replace) => {
                label_ok(label)?;
                if let Ok(i) = find(label) {
                    if !replace {
                        return Err(conflict());
                    }
                    rows[i] = self.encode(
                        provider,
                        rows[i]["id"].as_str().ok_or_else(invalid)?,
                        label,
                        &super::history::new_session_id(),
                        key,
                    )?;
                } else {
                    let id = super::history::new_session_id();
                    if rows.is_empty() {
                        default = json!(id);
                    }
                    rows.push(self.encode(
                        provider,
                        &id,
                        label,
                        &super::history::new_session_id(),
                        key,
                    )?);
                }
            }
            #[cfg(any(test, feature = "testing"))]
            Change::Save(key) => {
                if let Some(i) = active {
                    rows[i] = self.encode(
                        provider,
                        rows[i]["id"].as_str().ok_or_else(invalid)?,
                        rows[i]["label"].as_str().ok_or_else(invalid)?,
                        &super::history::new_session_id(),
                        key,
                    )?;
                } else {
                    if !rows.is_empty() {
                        return Err(StoreError(
                            "Choose a default account with ryuzi auth use.".into(),
                        ));
                    }
                    let id = super::history::new_session_id();
                    default = json!(id);
                    rows.push(self.encode(
                        provider,
                        &id,
                        "default",
                        &super::history::new_session_id(),
                        key,
                    )?);
                }
            }
            Change::Use(label) => default = rows[find(label)?]["id"].clone(),
            Change::Rename(label, new) => {
                label_ok(new)?;
                let i = find(label)?;
                if find(new).is_ok() {
                    return Err(conflict());
                }
                rows[i]["label"] = json!(new);
            }
            Change::Move(label, up) => {
                let i = find(label)?;
                let j = if up {
                    i.saturating_sub(1)
                } else {
                    (i + 1).min(rows.len() - 1)
                };
                rows.swap(i, j);
            }
            Change::Delete(_) | Change::DeleteSelected(..) | Change::Remove => {
                let i = match change {
                    Change::Delete(label) => find(label)?,
                    Change::DeleteSelected(id, revision) => rows
                        .iter()
                        .position(|row| row["id"] == id && row["revision"] == revision)
                        .ok_or_else(|| {
                            StoreError("Saved account changed or was removed.".into())
                        })?,
                    _ => match active {
                        Some(i) => i,
                        None if rows.is_empty() => return Ok(false),
                        None => return Err(StoreError("Name the account with --account.".into())),
                    },
                };
                if Some(i) == active {
                    default = Value::Null;
                }
                *removed = Some(rows.remove(i));
            }
        }
        if rows.is_empty() {
            saved.remove(provider);
        } else {
            saved.insert(provider.into(), json!({"default":default,"accounts":rows}));
        }
        Ok(true)
    }
}

impl<P: Protect> CredentialStore for Protected<P> {
    fn saved_accounts(&self) -> Option<Arc<dyn SavedAccounts>> {
        Some(Arc::new(super::saved_accounts::Saved::new(self.clone())?))
    }

    fn combo_limits(&self) -> Option<Box<dyn crate::application::chat::ComboLimits>> {
        super::quota::combo_limits(self.dir()?.to_owned())
    }

    fn quota(
        &self,
        provider: &str,
        key: &Credential,
        model: &str,
    ) -> Option<crate::application::combo::QuotaSnapshot> {
        if key.is_plan() {
            super::plan::snapshot_for(provider, key, model)
        } else {
            super::quota::snapshot(provider, key, model)
        }
    }
    fn account_label(&self, provider: &str, id: &str) -> Option<String> {
        self.accounts(provider)
            .ok()?
            .into_iter()
            .find(|account| account.id == id)
            .map(|account| account.label)
    }
    fn load(&self, provider: &str) -> Result<Option<Credential>, StoreError> {
        let Some(data) = self.read(provider)? else {
            return Ok(None);
        };
        if let Some(accounts) = data.get("accounts") {
            if data["default"].is_null() {
                return Ok(None);
            }
            let entry = accounts
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .find(|v| v["id"] == data["default"])
                .ok_or_else(invalid)?;
            return self.decode(provider, entry).map(Some);
        }
        self.decode(provider, &data).map(Some)
    }
    #[cfg(any(test, feature = "testing"))]
    fn save(&mut self, provider: &str, credential: &Credential) -> Result<(), StoreError> {
        self.change(provider, Change::Save(credential)).map(|_| ())
    }
    fn remove_selected(&mut self, provider: &str, key: &Credential) -> Result<(), StoreError> {
        let id = key.account_id.as_deref().ok_or_else(invalid)?;
        let revision = key.revision.as_deref().ok_or_else(invalid)?;
        self.change(provider, Change::DeleteSelected(id, revision))
            .map(|_| ())
    }
    fn remove(&mut self, provider: &str) -> Result<bool, StoreError> {
        if self.file.is_none() {
            return Ok(false);
        }
        self.change(provider, Change::Remove)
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
        let mut digest = [0u8; 32];
        // SAFETY: the pseudo-handle needs no opening; key and message are live slices CNG only
        // reads, and the output buffer holds the 32 bytes of the digest.
        let status = unsafe {
            BCryptHash(
                HMAC_SHA256 as *mut c_void,
                key.as_ptr(),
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
}

#[cfg(any(test, feature = "testing"))]
pub mod tests {
    #[cfg(target_os = "macos")]
    pub use super::macos::{TestKeychain, TEST_KEYCHAIN};
    #[cfg(test)]
    use std::fs;

    use super::*;
    #[cfg(test)]
    use crate::adapters::output::profile::tests::Scratch;

    #[test]
    fn combo_subscription_retries_one_401_only_before_output() {
        for (second_ok, proactive, partial, revoked) in [
            (true, false, false, false),
            (false, false, false, false),
            (false, true, false, false),
            (false, false, true, false),
            (false, false, false, true),
        ] {
            let mut sent = Vec::new();
            let mut loads = 0;
            let result = send_authorized(
                true,
                |rejected| {
                    loads += 1;
                    let fresh = proactive || rejected.is_some();
                    Ok((
                        Credential::api_key(if fresh { "fresh" } else { "old" }),
                        fresh,
                    ))
                },
                |key, delta, _| {
                    sent.push(key.secret().to_owned());
                    if partial {
                        delta(Delta::Text("started".into()));
                    }
                    if second_ok && key.secret() == "fresh" {
                        return Ok(());
                    }
                    Err(TurnError::Answered(Box::new(Answer {
                        status: if revoked { 403 } else { 401 },
                        account_refused: !partial,
                        ..Default::default()
                    })))
                },
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            );
            if proactive {
                assert_eq!(sent, ["fresh"]);
            } else if partial || revoked {
                assert_eq!(sent, ["old"]);
            } else {
                assert_eq!(sent, ["old", "fresh"]);
            }
            assert_eq!(loads, sent.len());
            if second_ok {
                assert_eq!(result, Ok(()));
            } else {
                assert!(
                    matches!(result, Err(TurnError::Answered(a)) if a.account_refused != partial)
                );
            }
        }
    }

    /// The resend with a refreshed token counts among the sends a short helper request may have.
    #[test]
    fn a_bounded_request_is_resent_after_a_refresh_only_within_its_attempts() {
        use crate::application::retry::{self, Bounds, RequestTurn};
        for (cut_first, loaded) in [(true, 1), (false, 2)] {
            let turn = RequestTurn::child("s", "agent-summary").bounded(Bounds {
                effort: "low",
                max_output: 2108,
                attempts: 2,
            });
            let stop = Interrupt::default().for_turn(Some(std::sync::Arc::new(turn)));
            let (mut loads, mut sent) = (0, 0);
            let result = send_authorized::<()>(
                false,
                |rejected| {
                    loads += 1;
                    Ok((Credential::api_key("synthetic"), rejected.is_some()))
                },
                |_, _, _| {
                    let mut exchange = |_| {
                        sent += 1;
                        if cut_first && sent == 1 {
                            return Err(TurnError::Cut);
                        }
                        Err(TurnError::Answered(Box::new(Answer {
                            status: 401,
                            should_retry: Some("false".into()),
                            ..Default::default()
                        })))
                    };
                    retry::send(&stop, &mut exchange, &mut |_| {})
                },
                &mut |_| {},
                &mut |_| {},
                &stop,
            );
            assert!(matches!(result, Err(TurnError::Answered(answer)) if answer.status == 401));
            assert_eq!((loads, sent), (loaded, 2));
        }
    }

    #[test]
    fn combo_follow_up_and_service_restriction_prevent_refresh() {
        for follow_up in [true, false] {
            let result = send_authorized::<()>(
                true,
                |rejected| {
                    assert!(rejected.is_none());
                    Ok((Credential::api_key("synthetic"), false))
                },
                |_, _, event| {
                    if follow_up {
                        event(Event::FollowUp("continue"));
                    }
                    Err(TurnError::Answered(Box::new(Answer {
                        status: 401,
                        kind: (!follow_up).then(|| "FreeTierError".into()),
                        ..Default::default()
                    })))
                },
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            );
            assert!(matches!(result, Err(TurnError::Answered(_))));
        }
    }

    #[test]
    fn combo_refresh_refusal_precedes_inference() {
        for error in [
            GrantError::Refused(400, "invalid_grant".into()),
            GrantError::Invalid("temporary".into()),
        ] {
            let refused = matches!(error, GrantError::Refused(..));
            let mut failure = Some(error);
            let result = send_authorized::<()>(
                true,
                |_| Err(failure.take().unwrap()),
                |_, _, _| panic!("sent before authorization"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            );
            if refused {
                assert!(
                    matches!(result, Err(TurnError::Answered(a)) if a.account_refused && a.message == "invalid_grant")
                );
            } else {
                assert!(matches!(result, Err(TurnError::Invalid(_))));
            }
        }
    }

    #[test]
    fn named_accounts_survive_restart_and_rename() {
        let scratch = Scratch::new("named-accounts");
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), Scrambling);
        let blob = Scrambling
            .protect(KEY.as_bytes(), &scope("openai"))
            .unwrap();
        fs::write(
            &file,
            json!({"openai":{"method":"api_key","dpapi":to_hex(&blob)}}).to_string(),
        )
        .unwrap();
        store
            .change(
                "openai",
                Change::Add("work", &Credential::api_key(OTHER), false),
            )
            .unwrap();
        assert_eq!(store.load("openai").unwrap().unwrap().secret(), KEY);
        assert!(store
            .change(
                "openai",
                Change::Add("work", &Credential::api_key(KEY), false)
            )
            .is_err());
        store.change("openai", Change::Use("work")).unwrap();
        let id = store.accounts("openai").unwrap()[1].id.clone();
        store
            .change("openai", Change::Rename("work", "office"))
            .unwrap();
        let mut store = Protected::at(Some(file.clone()), Scrambling);
        assert_eq!(store.accounts("openai").unwrap()[1].id, id);
        assert_eq!(store.load("openai").unwrap().unwrap().secret(), OTHER);
        store.change("openai", Change::Delete("office")).unwrap();
        assert_eq!(store.load("openai").unwrap(), None);
        assert_eq!(store.named("openai", "default").unwrap().secret(), KEY);
        assert!(!fs::read_to_string(file).unwrap().contains(OTHER));
    }

    #[test]
    fn a_pin_survives_rename_and_default_changes_but_not_replacement_or_logout() {
        let scratch = Scratch::new("credential-pin");
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), Scrambling);
        let key = Credential::api_key(KEY);
        store.save("openai", &key).unwrap();
        let pinned = store.load("openai").unwrap().unwrap();
        let id = store.accounts("openai").unwrap().remove(0).id;
        assert_eq!(pinned.account_id.as_deref(), Some(id.as_str()));
        assert!(pinned.revision.is_some());
        assert_eq!(store.named("openai", "default").unwrap(), pinned);
        assert_eq!(store.by_id("openai", &id).unwrap(), pinned);

        let mut writer = Protected::at(Some(file), Scrambling);
        writer
            .change("openai", Change::Rename("default", "office"))
            .unwrap();
        writer
            .change(
                "openai",
                Change::Add("personal", &Credential::api_key(OTHER), false),
            )
            .unwrap();
        writer.change("openai", Change::Use("personal")).unwrap();
        store.validate("openai", &pinned).unwrap();
        assert_eq!(writer.named("openai", "office").unwrap(), pinned);

        // Replacement changes the revision even when the API key stays the same.
        writer
            .change("openai", Change::Add("office", &key, true))
            .unwrap();
        let replacement = writer.named("openai", "office").unwrap();
        assert_eq!(replacement.account_id, pinned.account_id);
        assert_ne!(replacement.revision, pinned.revision);
        assert!(store.validate("openai", &pinned).is_err());
        store.validate("openai", &replacement).unwrap();

        writer.change("openai", Change::Delete("office")).unwrap();
        assert!(store.validate("openai", &replacement).is_err());
        writer
            .change("openai", Change::Add("office", &key, false))
            .unwrap();
        assert_ne!(
            writer.named("openai", "office").unwrap().account_id,
            replacement.account_id
        );
        assert!(store.validate("openai", &replacement).is_err());
        store.validate("openai", &key).unwrap();
        assert_eq!(store.load("openai").unwrap().unwrap().secret(), OTHER);
    }

    #[test]
    fn a_legacy_pin_survives_migration_and_rename() {
        let scratch = Scratch::new("credential-pin-legacy");
        let file = scratch.0.join(FILE);
        let blob = Scrambling
            .protect(KEY.as_bytes(), &scope("anthropic"))
            .unwrap();
        fs::write(
            &file,
            json!({"anthropic":{"method":"api_key","dpapi":to_hex(&blob)}}).to_string(),
        )
        .unwrap();
        let store = Protected::at(Some(file.clone()), Scrambling);
        let pinned = store.by_id("anthropic", LEGACY_ID).unwrap();
        assert_eq!(store.load("anthropic").unwrap(), Some(pinned.clone()));
        store.validate("anthropic", &pinned).unwrap();

        let mut writer = Protected::at(Some(file), Scrambling);
        writer
            .change("anthropic", Change::Rename("default", "office"))
            .unwrap();
        assert_eq!(writer.named("anthropic", "office").unwrap(), pinned);
        store.validate("anthropic", &pinned).unwrap();
        writer.remove("anthropic").unwrap();
        assert!(store.validate("anthropic", &pinned).is_err());
    }

    #[test]
    fn both_provider_streams_reject_an_incomplete_pin_before_sending() {
        use crate::adapters::output::{anthropic::Anthropic, openai::OpenAi};
        use crate::application::{
            chat::{Provider, Request},
            retry::Interrupt,
        };
        use crate::domain::turn::TurnError;

        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let anthropic = Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| url.clone()));
        let openai = OpenAi::new(|name| (name == "OPENAI_BASE_URL").then(|| url.clone()));
        let mut key = Credential::api_key(KEY);
        key.account_id = Some("removed-account".into());
        let request = Request {
            model: "fixture-model".into(),
            messages: vec![],
            tools: vec![],
            context: Default::default(),
        };
        for provider in [&anthropic as &dyn Provider, &openai] {
            let result = provider.stream(
                &request,
                &key,
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            );
            assert!(
                matches!(result, Err(TurnError::Invalid(message)) if message.contains("changed or was removed"))
            );
        }
        assert!(
            matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
        );
    }

    /// A sign-in that lacks what requests need is refused by Ryuzi itself, before anything is sent:
    /// the switch between the accounts passes it over as one that its service refuses. What the
    /// request ends with without the switch, and in a Combo, is the same as ever (ADR 0101).
    #[test]
    fn a_sign_in_that_lacks_what_it_needs_is_refused() {
        let scratch = Scratch::new("lacking-plan");
        let store = Protected::at(
            Some(scratch.0.join(FILE)),
            <UserProtection as Default>::default(),
        );
        for provider in ["anthropic", "openai"] {
            let mut grant = authorization(KEY, OTHER, u64::MAX);
            grant["plan_provider"] = json!(provider);
            grant["client_id"] = json!("old");
            let mut key = Credential::oauth(grant, None).unwrap();
            key.account_id = Some("one".into());
            let ended = |key: &Credential| {
                let ended = store.subscription_key(provider, key, &Interrupt::default());
                ended.err().unwrap()
            };
            let TurnError::SignIn { refused, error } = ended(&key) else {
                panic!("no word of the sign-in")
            };
            assert!(refused && matches!(*error, TurnError::Invalid(_)));
            key.combo = true;
            assert_eq!(ended(&key), *error);
        }
    }

    /// Saved accounts that cannot be read for a moment, as while another program holds the file, say
    /// nothing against a sign-in, while one that changed or is gone is refused (ADR 0101).
    #[test]
    fn accounts_that_cannot_be_read_refuse_no_sign_in() {
        let scratch = Scratch::new("unread-plan");
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), Scrambling);
        let mut grant = authorization(KEY, OTHER, u64::MAX);
        grant["plan_provider"] = json!("anthropic");
        let key = Credential::oauth(grant, None).unwrap();
        store
            .change("anthropic", Change::Add("one", &key, false))
            .unwrap();
        let saved = store.named("anthropic", "one").unwrap();
        let ended = |text: &str| {
            fs::write(&file, text).unwrap();
            let stop = Interrupt::default();
            let ended = store.oauth_key_with("anthropic", &saved, None, &stop, |_| unreachable!());
            sign_in_failure(false, ended.unwrap_err())
        };
        let TurnError::SignIn { refused, error } = ended("{") else {
            panic!("no word of the sign-in")
        };
        assert!(!refused && matches!(*error, TurnError::Invalid(_)));
        let TurnError::SignIn { refused, error } = ended("{}") else {
            panic!("no word of the sign-in")
        };
        let gone = |why: &str| why.contains("changed or was removed");
        assert!(refused && matches!(*error, TurnError::Invalid(why) if gone(&why)));
    }

    #[test]
    fn plan_accounts_keep_their_own_provider() {
        for (provider, other) in [
            ("opencode-go", "openai"),
            ("anthropic", "openai"),
            ("openai", "anthropic"),
            ("antigravity", "openai"),
        ] {
            let scratch = Scratch::new("registered-plan");
            let mut store = Protected::at(Some(scratch.0.join(FILE)), Scrambling);
            let mut grant = authorization(KEY, OTHER, 0);
            grant["plan_provider"] = json!(provider);
            let key = Credential::oauth(grant, None).unwrap();
            assert!(store
                .change(other, Change::Add("wrong", &key, false))
                .is_err());
            store
                .change(provider, Change::Add("one", &key, false))
                .unwrap();
            let saved = store.named(provider, "one").unwrap();
            assert!(saved.is_plan());
            assert_eq!(store.accounts(provider).unwrap()[0].method, "plan");
            let renewed = store
                .oauth_key_with(provider, &saved, None, &Interrupt::default(), |data| {
                    let mut fresh = data.clone();
                    fresh["access_token"] = json!(OTHER);
                    fresh["expires_at"] = json!(u64::MAX);
                    Ok(fresh)
                })
                .unwrap();
            assert_eq!(renewed.secret(), OTHER);
            assert_eq!(
                store.named(provider, "one").unwrap().revision,
                saved.revision
            );
        }
    }

    #[cfg(test)]
    fn authorization(access: &str, refresh: &str, expires_at: u64) -> Value {
        json!({
            "access_token": access,
            "refresh_token": refresh,
            "expires_at": expires_at,
            "client_id": "fixture-client",
        })
    }

    #[test]
    fn combo_refreshes_the_rejected_token_but_reuses_a_concurrent_rotation() {
        let scratch = Scratch::new("combo-rejected-token");
        let mut store = Protected::at(Some(scratch.0.join(FILE)), Scrambling);
        let initial = Credential::oauth(authorization(KEY, OTHER, u64::MAX), None).unwrap();
        store
            .change("openai", Change::Add("work", &initial, false))
            .unwrap();
        let saved = store.named("openai", "work").unwrap();
        let stop = Interrupt::default();
        let rejected = store
            .oauth_key_with("openai", &saved, None, &stop, |_| panic!("still fresh"))
            .unwrap();
        assert_eq!(rejected.secret(), KEY);
        let refreshed = store
            .oauth_key_with("openai", &saved, Some(&rejected), &stop, |_| {
                Ok(authorization(OTHER, KEY, u64::MAX))
            })
            .unwrap();
        assert_eq!(refreshed.secret(), OTHER);
        let concurrent = store
            .oauth_key_with("openai", &saved, Some(&rejected), &stop, |_| {
                panic!("already refreshed")
            })
            .unwrap();
        assert_eq!(concurrent.secret(), OTHER);
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn subscription_tokens_round_trip_through_the_store_and_refresh_keeps_the_revision() {
        let scratch = Scratch::new("credential-subscription");
        #[cfg(target_os = "macos")]
        let keychain = TestKeychain::new(&scratch.0);
        #[cfg(target_os = "macos")]
        let protector = keychain.protector();
        #[cfg(windows)]
        let protector = Dpapi;
        let file = scratch.0.join(FILE);
        let initial = authorization(KEY, OTHER, 0);
        let rotated = authorization(OTHER, KEY, u64::MAX);
        let mut writer = Protected::at(Some(file.clone()), protector.clone());
        writer
            .change(
                "openai",
                Change::Add(
                    "work",
                    &Credential::oauth(initial.clone(), None).unwrap(),
                    false,
                ),
            )
            .unwrap();

        let reopened = Protected::at(Some(file.clone()), protector.clone());
        let pinned = reopened.named("openai", "work").unwrap();
        assert_eq!(pinned.authorization.as_deref(), Some(&initial));
        assert!(pinned.revision.is_some());
        assert_eq!(format!("{pinned:?}"), "Credential(..)");
        let before = fs::read_to_string(&file).unwrap();
        assert!(holds_no_part_of(&before, KEY));
        assert!(holds_no_part_of(&before, OTHER));

        let stop = Interrupt::default();
        let key = reopened
            .oauth_key_with("openai", &pinned, None, &stop, |auth| {
                assert_eq!(auth["refresh_token"], OTHER);
                writer
                    .change("openai", Change::Rename("work", "office"))
                    .unwrap();
                Ok(rotated.clone())
            })
            .unwrap();
        assert_eq!(key.secret(), OTHER);
        assert_eq!(key.authorization.as_deref(), Some(&rotated));
        assert_eq!(format!("{key:?}"), "Credential(..)");
        let current = reopened.named("openai", "office").unwrap();
        assert_eq!(current.authorization.as_deref(), Some(&rotated));
        assert_eq!(current.account_id, pinned.account_id);
        assert_eq!(current.revision, pinned.revision);
        assert_eq!(key.account_label, current.account_label);
        assert_eq!(format!("{current:?}"), "Credential(..)");
        let cached = reopened
            .oauth_key_with("openai", &pinned, None, &stop, |_| {
                panic!("fresh token needs no refresh")
            })
            .unwrap();
        assert_eq!(cached.secret(), OTHER);
        assert_eq!(cached.authorization.as_deref(), Some(&rotated));
        let after = fs::read_to_string(&file).unwrap();
        assert!(holds_no_part_of(&after, KEY));
        assert!(holds_no_part_of(&after, OTHER));
    }

    #[test]
    fn subscription_refresh_never_overwrites_or_uses_a_replacement() {
        let scratch = Scratch::new("credential-subscription-replaced");
        let file = scratch.0.join(FILE);
        let mut writer = Protected::at(Some(file.clone()), Scrambling);
        let expired = Credential::oauth(authorization(KEY, OTHER, 0), None).unwrap();
        writer
            .change("openai", Change::Add("work", &expired, false))
            .unwrap();
        let reader = Protected::at(Some(file), Scrambling);
        let pinned = reader.named("openai", "work").unwrap();

        let saved = authorization(OTHER, KEY, u64::MAX);
        let stop = Interrupt::default();
        let result = reader.oauth_key_with("openai", &pinned, None, &stop, |_| {
            let replacement = Credential::oauth(saved.clone(), None).unwrap();
            writer
                .change("openai", Change::Add("work", &replacement, true))
                .unwrap();
            Ok(authorization("discarded", "discarded-refresh", u64::MAX))
        });
        assert!(result
            .unwrap_err()
            .message()
            .contains("changed or was removed during refresh"));
        let replacement = reader.named("openai", "work").unwrap();
        assert_eq!(replacement.account_id, pinned.account_id);
        assert_ne!(replacement.revision, pinned.revision);
        assert_eq!(replacement.authorization.as_deref(), Some(&saved));
        assert!(reader
            .oauth_key_with("openai", &pinned, None, &stop, |_| panic!(
                "stale account attempted refresh"
            ))
            .is_err());

        writer.change("openai", Change::Delete("work")).unwrap();
        assert!(reader
            .oauth_key_with("openai", &replacement, None, &stop, |_| panic!(
                "deleted account attempted refresh"
            ))
            .is_err());
    }

    #[cfg(test)]
    const KEY: &str = "sk-ant-api03-p07-unit-key-NOT-REAL-0123456789abcdefghijklmnopqrstuvwxyz";
    #[cfg(test)]
    const OTHER: &str = "sk-p07-unit-openai-key-NOT-REAL-9876543210zyxwvutsrqponmlkjihgfedcba";

    /// A protector that refuses, as DPAPI does when it cannot protect.
    #[cfg(test)]
    #[derive(Clone)]
    pub(crate) struct Refusing;

    #[cfg(test)]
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
    #[derive(Clone)]
    pub struct Scrambling;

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
    #[cfg(test)]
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

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn a_saved_key_is_protected_and_a_new_store_reloads_it() {
        let scratch = Scratch::new("credentials-reload");
        #[cfg(target_os = "macos")]
        let keychain = TestKeychain::new(&scratch.0);
        #[cfg(target_os = "macos")]
        let protector = keychain.protector();
        #[cfg(windows)]
        let protector = Dpapi;
        let file = scratch.0.join("profile").join(FILE);
        let mut store = Protected::at(Some(file.clone()), protector.clone());
        assert_eq!(store.load("anthropic"), Ok(None));
        assert!(!file.exists(), "loading wrote the file");

        store.save("anthropic", &Credential::api_key(KEY)).unwrap();
        store.save("openai", &Credential::api_key(OTHER)).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(holds_no_part_of(&text, KEY), "{text}");
        assert!(holds_no_part_of(&text, OTHER), "{text}");

        // A restart opens the file afresh.
        let reopened = Protected::at(Some(file.clone()), protector.clone());
        let credential = reopened.load("anthropic").unwrap().unwrap();
        assert_eq!(credential.secret(), KEY);
        assert!(credential.revision.is_some());
        let credential = reopened.load("openai").unwrap().unwrap();
        assert_eq!(credential.secret(), OTHER);
        assert!(credential.revision.is_some());
        assert_eq!(reopened.load("nowhere"), Ok(None));
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn a_damaged_or_moved_saved_key_is_an_error_and_never_read_as_plaintext() {
        let scratch = Scratch::new("credentials-damaged");
        #[cfg(target_os = "macos")]
        let keychain = TestKeychain::new(&scratch.0);
        #[cfg(target_os = "macos")]
        let protector = keychain.protector();
        #[cfg(windows)]
        let protector = Dpapi;
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), protector.clone());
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
    fn go_key_protection_failure_preserves_existing_accounts() {
        let scratch = Scratch::new("go-protection-refused");
        let file = scratch.0.join(FILE);
        let mut store = Protected::at(Some(file.clone()), Scrambling);
        for label in ["home", "work"] {
            let key = Credential::api_key(format!("test-go-key-{label}"));
            store
                .change("opencode-go", Change::Add(label, &key, false))
                .unwrap();
        }
        let before = fs::read(&file).unwrap();
        let mut refusing = Protected::at(Some(file.clone()), Refusing);
        let secret = "test-go-key-rejected-by-protector-0001";
        let key = Credential::api_key(secret);
        for change in [
            Change::Add("new", &key, false),
            Change::Add("work", &key, true),
        ] {
            let error = refusing.change("opencode-go", change).unwrap_err();
            assert_eq!(error.0, "the protector refused");
            assert_eq!(fs::read(&file).unwrap(), before);
            assert!(holds_no_part_of(&String::from_utf8_lossy(&before), secret));
        }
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
        let credential = reopened.load("openai").unwrap().unwrap();
        assert_eq!(credential.secret(), OTHER);
        assert!(credential.revision.is_some());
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
}
