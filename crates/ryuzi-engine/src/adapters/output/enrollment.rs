//! Public-client PKCE grants for Ryuzi's registered subscription integrations.
//! Registration metadata belongs to the build. A Workspace cannot choose a client,
//! expand scopes, redirect callbacks, or change the destination of a token.
use super::anthropic::identity as claude;
use super::anthropic::identity::{CLAUDE_CLIENT, CLAUDE_MANUAL_REDIRECT, CLAUDE_SCOPES};
use super::antigravity::identity as antigravity;
use super::openai::identity::{self as openai, CODEX_CLIENT, CODEX_SCOPES};
use super::{
    credentials::{Change, Protect, Protected},
    http::{self, Endpoint},
    loopback,
};
use crate::application::chat::accounts::SavedAccounts;
use crate::application::chat::{Credential, CredentialStore, StoreError};
use crate::application::retry::Interrupt;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const INVALID: &str = "The provider did not return the required subscription grant. Sign in again.";
pub const WARNING:&str="Claude subscription access may be restricted or billed as extra usage. Check your account terms and usage settings.";
pub const ANTIGRAVITY_WARNING:&str="Antigravity subscription access may be restricted outside the official Antigravity runtime or billed as extra usage. Check your account terms and usage settings.";

struct Registration<'a> {
    provider: &'a str,
    client: &'a str,
    secret: &'a str,
    scopes: &'a str,
    authorize: &'a str,
    issuer: &'a str,
    path: &'a str,
    port: u16,
    callback: &'a str,
}

// Public first-party subscription registrations (ADR 0017 amendment of
// 2026-12-12). They are fixed in the build: no environment variable, nothing
// in a Workspace, chooses a client, scope, or callback.
/// How long logout waits for the revoke answer before deleting locally.
const REVOKE_TIMEOUT: Duration = Duration::from_secs(5);
#[cfg(test)]
use antigravity::{ANTIGRAVITY_CLIENT, ANTIGRAVITY_SECRET};

fn registration(provider: &str) -> Result<Registration<'_>, String> {
    let (id, secret, scope, authorize, issuer, path, port, callback) = match provider {
        "anthropic" => (
            CLAUDE_CLIENT,
            "",
            CLAUDE_SCOPES,
            claude::CLAUDE_AUTHORIZE,
            claude::CLAUDE_ISSUER,
            claude::CLAUDE_TOKEN,
            claude::CLAUDE_PORT,
            claude::CLAUDE_CALLBACK,
        ),
        "openai" => (
            CODEX_CLIENT,
            "",
            CODEX_SCOPES,
            openai::AUTHORIZE,
            openai::ISSUER,
            openai::TOKEN_PATH,
            openai::PORT,
            openai::CALLBACK,
        ),
        "antigravity" => (
            antigravity::ANTIGRAVITY_CLIENT,
            antigravity::ANTIGRAVITY_SECRET,
            antigravity::ANTIGRAVITY_SCOPES,
            antigravity::AUTHORIZE,
            antigravity::ISSUER,
            antigravity::TOKEN_PATH,
            antigravity::PORT,
            antigravity::CALLBACK,
        ),
        _ => return Err("Unknown subscription provider.".into()),
    };
    let client = Some(id)
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(|| INVALID.to_owned())?;
    let scopes = Some(scope)
        .filter(|s| !s.trim().is_empty() && s.bytes().all(|b| b == b' ' || b.is_ascii_graphic()))
        .ok_or_else(|| INVALID.to_owned())?;
    Ok(Registration {
        provider,
        client,
        secret,
        scopes,
        authorize,
        issuer,
        path,
        port,
        callback,
    })
}

#[cfg(test)]
pub(super) fn antigravity_test_grants(issuer: &str) {
    let cfg = Registration {
        issuer,
        ..registration("antigravity").unwrap()
    };
    for grant in ["authorization_code", "refresh_token"] {
        let _ = cfg.exchange(&[("grant_type", grant)], None, None);
    }
}

#[cfg(test)]
pub(super) fn codex_test_grants(issuer: &str) {
    let cfg = Registration {
        issuer,
        ..registration("openai").unwrap()
    };
    for grant in ["authorization_code", "refresh_token"] {
        let _ = cfg.exchange(&[("grant_type", grant)], None, None);
    }
    revoke_with(&cfg, &cfg.revoke_path().unwrap(), "sample", "refresh_token").unwrap();
}

fn field<'a>(data: &'a Value, name: &str) -> Result<&'a str, String> {
    data[name]
        .as_str()
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(|| INVALID.into())
}

#[derive(Debug)]
pub(super) enum GrantError {
    Interrupted,
    // A legacy 403 may move a Combo on without requiring a new sign-in.
    Forbidden(String),
    Invalid(String),
    /// The service was not reached or gave no usable answer, or the saved accounts could not be
    /// read or written just then: the sign-in may still be good.
    Unanswered(String),
    Refused(u16, String),
}

impl From<String> for GrantError {
    fn from(message: String) -> Self {
        Self::Invalid(message)
    }
}

impl From<&str> for GrantError {
    fn from(message: &str) -> Self {
        Self::Invalid(message.into())
    }
}

impl GrantError {
    pub(super) fn message(self) -> String {
        match self {
            Self::Interrupted => "Interrupted.".into(),
            Self::Refused(_, msg)
            | Self::Invalid(msg)
            | Self::Unanswered(msg)
            | Self::Forbidden(msg) => msg,
        }
    }

    /// A failed exchange that renews a saved sign-in: whatever does not refuse the sign-in itself
    /// says nothing about it.
    fn of_renewal(self) -> Self {
        match self {
            Self::Invalid(message) => Self::Unanswered(message),
            error => error,
        }
    }
}

fn grant_refused(data: &Value) -> bool {
    matches!(
        oauth_code(data),
        Some("invalid_grant" | "refresh_token_revoked" | "grant_revoked")
    )
}

pub(super) fn exchange_error(status: u16, data: &Value, refresh: bool) -> GrantError {
    let message = authorization_error(status, oauth_error(data));
    if refresh && matches!(status, 400 | 401 | 403) && grant_refused(data) {
        GrantError::Refused(status, message)
    } else {
        GrantError::Invalid(message)
    }
}

enum CodexRefusal {
    Expired,
    Reused,
    Revoked,
    InvalidGrant,
    Unauthorized,
}

impl CodexRefusal {
    fn classify(status: u16, data: &Value) -> Option<Self> {
        if !matches!(status, 400 | 401) {
            return None;
        }
        let code = codex_code(data).map(str::to_ascii_lowercase);
        match code.as_deref() {
            Some("refresh_token_expired") => Some(Self::Expired),
            Some("refresh_token_reused") => Some(Self::Reused),
            Some("refresh_token_invalidated") => Some(Self::Revoked),
            Some("invalid_grant") if status == 400 => Some(Self::InvalidGrant),
            _ if status == 401 => Some(Self::Unauthorized),
            _ => None,
        }
    }

    fn reason(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Reused => "already used",
            Self::Revoked => "revoked",
            Self::InvalidGrant => "invalid",
            Self::Unauthorized => "refused",
        }
    }
}

fn codex_code(data: &Value) -> Option<&str> {
    [
        &data["error"],
        &data["error"]["code"],
        &data["error_code"],
        &data["code"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .find(|code| !code.trim().is_empty())
}

/// Only known literal codes may reach the message or Debug. Even a short
/// alphanumeric code can be a token from the request or the response.
fn codex_error(status: u16, data: &Value, refresh: bool) -> GrantError {
    if refresh {
        if let Some(kind) = CodexRefusal::classify(status, data) {
            return GrantError::Refused(status, kind.reason().into());
        }
    }
    let code = codex_code(data).filter(|code| {
        matches!(
            *code,
            "invalid_request"
                | "invalid_client"
                | "invalid_grant"
                | "unauthorized_client"
                | "unsupported_grant_type"
                | "invalid_scope"
                | "access_denied"
                | "server_error"
                | "temporarily_unavailable"
                | "refresh_token_expired"
                | "refresh_token_reused"
                | "refresh_token_invalidated"
                | "refresh_token_revoked"
                | "grant_revoked"
                | "token_expired"
        )
    });
    let message = authorization_error(status, code.map(str::to_owned));
    if refresh && status == 403 && grant_refused(data) {
        return GrantError::Forbidden(message);
    }
    GrantError::Invalid(message)
}

/// The OAuth error code and description, bounded and stripped of control
/// characters. A failed refresh can then name `invalid_grant` or
/// `unauthorized_client` instead of only an HTTP status.
fn oauth_error(data: &Value) -> Option<String> {
    let code = oauth_code(data)?;
    let description = data["error_description"]
        .as_str()
        .or_else(|| data["error"]["message"].as_str())
        .unwrap_or("");
    let text = if description.trim().is_empty() {
        code.to_owned()
    } else {
        format!("{code}: {description}")
    };
    let clean: String = text
        .chars()
        .filter(|character| !character.is_control())
        .take(300)
        .collect();
    Some(clean.trim().to_owned()).filter(|clean| !clean.is_empty())
}

/// The OAuth error code alone, wherever the reply puts it.
fn oauth_code(data: &Value) -> Option<&str> {
    data["error"]
        .as_str()
        .or_else(|| data["error"]["code"].as_str())
        .or_else(|| data["error_code"].as_str())
}

/// A refused token request: the typed error, and the OAuth error code when
/// the reply named one.
struct Refusal {
    error: GrantError,
    code: Option<String>,
}

impl From<String> for Refusal {
    fn from(message: String) -> Self {
        Refusal {
            error: GrantError::Invalid(message),
            code: None,
        }
    }
}

fn authorization_error(status: u16, detail: Option<String>) -> String {
    match detail {
        Some(detail) => format!("Subscription authorization failed (HTTP {status}): {detail}."),
        None => format!("Subscription authorization failed (HTTP {status})."),
    }
}

/// The code from a pasted `code#state`, only when the state is this flow's.
fn manual_code(pasted: &str, state: &str) -> Result<String, String> {
    const FORM: &str =
        "The pasted text is not the code this sign-in shows (code#state). Sign in again.";
    let (code, returned) = pasted.trim().split_once('#').ok_or(FORM)?;
    if state.is_empty()
        || returned != state
        || code.is_empty()
        || !code.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(FORM.into());
    }
    Ok(code.to_owned())
}

/// The JWT is only a scheduling hint. Opaque tokens use the saved expiry,
/// and a missing or unusable expiry is due immediately.
pub(super) fn codex_due(saved: &Value, now: u64) -> bool {
    let expiry = || {
        let mut parts = saved["access_token"].as_str()?.split('.');
        let (header, payload, signature) = (parts.next()?, parts.next()?, parts.next()?);
        if header.is_empty() || signature.is_empty() || parts.next().is_some() {
            return None;
        }
        let claims: Value = serde_json::from_slice(&B64.decode(payload).ok()?).ok()?;
        let exp = &claims["exp"];
        exp.as_u64().or_else(|| {
            let seconds = exp.as_f64()?;
            (0.0..u64::MAX as f64)
                .contains(&seconds)
                .then_some(seconds as u64)
        })
    };
    expiry()
        .or_else(|| saved["expires_at"].as_u64())
        .unwrap_or(0)
        <= now.saturating_add(300)
}

/// The ChatGPT account and plan an OpenAI id_token names, wherever it puts them.
fn codex_claims(data: &Value) -> (Option<String>, Option<String>) {
    let Some(payload) = data["id_token"].as_str().and_then(|t| t.split('.').nth(1)) else {
        return (None, None);
    };
    let Ok(bytes) = B64.decode(payload) else {
        return (None, None);
    };
    let Ok(claims) = serde_json::from_slice::<Value>(&bytes) else {
        return (None, None);
    };
    let auth = claims.get("https://api.openai.com/auth");
    let pick = |top: &str, ns: &str| {
        claims[top]
            .as_str()
            .or_else(|| auth.and_then(|value| value[ns].as_str()))
            .map(str::to_owned)
    };
    (
        pick("chatgpt_account_id", "chatgpt_account_id"),
        pick("plan", "chatgpt_plan_type"),
    )
}

impl Registration<'_> {
    fn check(&self, data: &Value) -> Result<(), String> {
        let scopes = data["scope"].as_str().ok_or(INVALID)?;
        // The server need not grant every scope asked for (a subscription
        // account may not receive org:create_api_key); inference needs its
        // scope, and Codex refresh needs the full requested set.
        let required: Vec<&str> = if self.provider == "anthropic" {
            vec![claude::INFERENCE_SCOPE]
        } else if self.provider == "antigravity" {
            vec![antigravity::REQUIRED_SCOPE]
        } else {
            self.scopes.split_ascii_whitespace().collect()
        };
        if data["plan_provider"] != self.provider
            || data["client_id"] != self.client
            || !required.iter().all(|required| {
                scopes
                    .split_ascii_whitespace()
                    .any(|scope| scope == *required)
            })
        {
            return Err(INVALID.into());
        }
        field(data, "access_token")?;
        field(data, "refresh_token")?;
        Ok(())
    }
    fn grant(&self, data: &Value, previous: Option<&Value>) -> Result<Value, String> {
        if !field(data, "token_type")?.eq_ignore_ascii_case("bearer") {
            return Err(INVALID.into());
        }
        let expires = data["expires_in"]
            .as_u64()
            .filter(|&t| t > 0)
            .ok_or(INVALID)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| INVALID)?
            .as_secs();
        let expiry = now.checked_add(expires).ok_or(INVALID)?;
        // OAuth 2.0 section 5.1 permits omission only for unchanged scopes.
        let scopes = data
            .get("scope")
            .and_then(Value::as_str)
            .or_else(|| previous.and_then(|v| v["scope"].as_str()))
            .unwrap_or(self.scopes);
        if data.get("scope").is_some_and(|s| !s.is_string()) {
            return Err(INVALID.into());
        }
        let refresh = if data.get("refresh_token").is_none() {
            field(previous.ok_or(INVALID)?, "refresh_token")?
        } else {
            field(data, "refresh_token")?
        };
        let mut grant = json!({"client_id":self.client,"plan_provider":self.provider,"scope":scopes,"expires_at":expiry,
            "access_token":field(data,"access_token")?,"refresh_token":refresh});
        if self.provider == "openai" {
            // The Codex backend binds requests to a ChatGPT account; the id_token
            // names it (unverified decode, as legacy Ryuzi and 9router do). A
            // refresh that omits it keeps the saved account.
            let (account, plan) = codex_claims(data);
            let account = account.or_else(|| {
                previous.and_then(|v| v["chatgpt_account_id"].as_str().map(str::to_owned))
            });
            let plan =
                plan.or_else(|| previous.and_then(|v| v["plan"].as_str().map(str::to_owned)));
            if let Some(account) = account {
                grant["chatgpt_account_id"] = json!(account);
            }
            if let Some(plan) = plan {
                grant["plan"] = json!(plan);
            }
        }
        if self.provider == "antigravity" {
            for key in ["project_id", "email"] {
                if let Some(value) = previous.and_then(|v| v[key].as_str()) {
                    grant[key] = json!(value);
                }
            }
        }
        if self.provider == "anthropic" {
            // The device identity the subscription client presents stays
            // stable across refreshes, as the real client's does.
            let device = match previous.and_then(|v| v["device_id"].as_str()) {
                Some(device) => device.to_owned(),
                None => {
                    let mut bytes = [0u8; 32];
                    SystemRandom::new().fill(&mut bytes).map_err(|_| INVALID)?;
                    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
                }
            };
            grant["device_id"] = json!(device);
        }
        self.check(&grant)?;
        Ok(grant)
    }
    fn exchange(
        &self,
        fields: &[(&str, &str)],
        previous: Option<&Value>,
        stop: Option<&Interrupt>,
    ) -> Result<Value, GrantError> {
        self.request(fields, previous, stop)
            .map_err(|refusal| refusal.error)
    }
    /// Where the issuer takes a revoke, as each first-party client asks it;
    /// none for a sign-in whose grants a logout only deletes locally.
    fn revoke_path(&self) -> Option<String> {
        match self.provider {
            "anthropic" => Some(claude::revoke_path(self.path)),
            "openai" => Some(openai::REVOKE_PATH.to_owned()),
            _ => None,
        }
    }
    fn request(
        &self,
        fields: &[(&str, &str)],
        previous: Option<&Value>,
        stop: Option<&Interrupt>,
    ) -> Result<Value, Refusal> {
        let endpoint = Endpoint::parse(self.issuer).ok_or(INVALID.to_owned())?;
        // Anthropic takes JSON for both grants. Codex takes form for the code
        // exchange and JSON for refresh, as legacy Ryuzi and 9router send them.
        let refresh = fields
            .iter()
            .any(|(k, v)| *k == "grant_type" && *v == "refresh_token");
        let (kind, body) = if self.provider == "anthropic" || (self.provider == "openai" && refresh)
        {
            let obj: serde_json::Map<String, Value> = fields
                .iter()
                .map(|(k, v)| (k.to_string(), json!(v)))
                .collect();
            ("application/json", Value::Object(obj).to_string())
        } else {
            ("application/x-www-form-urlencoded", loopback::form(fields))
        };
        let agent;
        let headers = match self.provider {
            "antigravity" => antigravity::token_headers(kind),
            "anthropic" => claude::token_headers(),
            _ => {
                agent = openai::codex_user_agent();
                openai::token_headers(kind, &agent)
            }
        };
        let resp = if self.provider == "openai" && refresh {
            http::post_with_timeout(
                &endpoint,
                self.path,
                &headers,
                body.as_bytes(),
                Duration::from_secs(45),
                stop,
            )
        } else {
            http::discovery(&endpoint, self.path, &headers, Some(body.as_bytes()), stop)
        }
        .map_err(|_| "Could not reach the subscription sign-in service.".to_owned())?;
        if resp.status != 200 {
            let status = resp.status;
            let mut text = String::new();
            let _ = resp.body().take(8192).read_to_string(&mut text);
            let data = serde_json::from_str(&text).unwrap_or(Value::Null);
            if self.provider == "openai" {
                let error = codex_error(status, &data, refresh);
                return Err(Refusal { error, code: None });
            }
            return Err(Refusal {
                code: oauth_code(&data).map(str::to_owned),
                error: exchange_error(status, &data, refresh),
            });
        }
        let data = serde_json::from_reader(resp.body().take(1024 * 1024))
            .map_err(|_| INVALID.to_owned())?;
        match self.grant(&data, previous) {
            Ok(grant) => Ok(grant),
            // Even keys and scope in a malformed response can echo a secret.
            Err(error) if self.provider == "openai" => Err(error.into()),
            Err(error) => {
                // Non-secret shape of the rejected grant, so a failed sign-in
                // can be told apart from a refused one. Tokens never appear.
                let keys = data
                    .as_object()
                    .map(|object| object.keys().cloned().collect::<Vec<_>>().join(","))
                    .unwrap_or_default();
                let scope = data["scope"]
                    .as_str()
                    .map(|scope| scope.chars().take(300).collect::<String>())
                    .unwrap_or_else(|| "<absent or non-string>".into());
                eprintln!(
                    "Subscription grant rejected: keys=[{keys}] scope={scope} token_type={:?} expires_in={:?} access={} refresh={}",
                    data["token_type"].as_str(),
                    data["expires_in"],
                    data["access_token"].as_str().is_some_and(|t| !t.is_empty()),
                    data["refresh_token"].as_str().is_some_and(|t| !t.is_empty()),
                );
                Err(error.into())
            }
        }
    }
}
pub fn available(provider: &str) -> bool {
    registration(provider).is_ok()
}
pub fn validate(provider: &str, saved: &Value) -> Result<(), String> {
    registration(provider)?.check(saved)
}
pub(super) fn refresh(
    provider: &str,
    saved: &Value,
    stop: &Interrupt,
) -> Result<Value, GrantError> {
    refresh_for(&registration(provider)?, saved, false, stop)
}

pub(super) fn recover_codex(saved: &Value, stop: &Interrupt) -> Result<Value, GrantError> {
    refresh_for(&registration("openai")?, saved, true, stop)
}

/// A Claude invalid_scope refusal is asked once more without scope.
fn refresh_for(
    cfg: &Registration,
    saved: &Value,
    unauthorized: bool,
    stop: &Interrupt,
) -> Result<Value, GrantError> {
    cfg.check(saved)?;
    let mut fields = vec![
        ("grant_type", "refresh_token"),
        ("client_id", cfg.client),
        ("refresh_token", field(saved, "refresh_token")?),
    ];
    if !cfg.secret.is_empty() {
        fields.push(("client_secret", cfg.secret));
    }
    if cfg.provider == "openai" {
        let reason = if unauthorized {
            "unauthorized_recovery"
        } else {
            "proactive_expiry"
        };
        fields.push(("refresh_reason", reason));
    }
    // Claude asks for the stored scopes again, as the first-party client
    // does; refused as invalid_scope, it asks once more without them.
    if cfg.provider == "anthropic" {
        if let Some(scope) = saved["scope"].as_str() {
            let mut scoped = fields.clone();
            scoped.push(("scope", scope));
            match cfg.request(&scoped, Some(saved), None) {
                Err(refusal) if refusal.code.as_deref() == Some("invalid_scope") => {}
                result => return result.map_err(|refusal| refusal.error.of_renewal()),
            }
        }
    }
    let interrupt = (cfg.provider == "openai").then_some(stop);
    (cfg.exchange(&fields, Some(saved), interrupt)).map_err(GrantError::of_renewal)
}
/// Ends a saved account. A Claude or ChatGPT subscription grant is revoked at
/// the service first, with a short time-out; the local delete happens whatever
/// the answer. Gives back the warning to show when the revoke failed.
pub fn logout<P: Protect>(
    store: &mut Protected<P>,
    provider: &str,
    label: &str,
) -> Result<Option<String>, String> {
    #[cfg(any(test, feature = "testing"))]
    if let Some(issuer) = tests::PANEL_ISSUER.get() {
        return logout_with(&tests::revoking_at(issuer), store, provider, label);
    }
    logout_with(&revoking(), store, provider, label)
}
/// The registrations whose grants a logout revokes at their sign-in service.
fn revoking() -> Vec<Registration<'static>> {
    ["anthropic", "openai"]
        .into_iter()
        .filter_map(|provider| registration(provider).ok())
        .collect()
}
fn logout_with<P: Protect>(
    revoking: &[Registration],
    store: &mut Protected<P>,
    provider: &str,
    label: &str,
) -> Result<Option<String>, String> {
    let warning = store
        .named(provider, label)
        .ok()
        .and_then(|credential| revoke_saved(revoking, provider, &credential));
    store
        .change(provider, Change::Delete(label))
        .map_err(|error| error.0)?;
    Ok(warning.map(after_removal))
}
/// Revokes `credential` at the service when it is a subscription grant saved
/// for `provider` that one of `revoking` made; the warning to show when the
/// revoke failed.
fn revoke_saved(
    revoking: &[Registration],
    provider: &str,
    credential: &Credential,
) -> Option<String> {
    let cfg = revoking.iter().find(|cfg| cfg.provider == provider)?;
    let path = cfg.revoke_path()?;
    let grant = credential.authorization.as_deref()?;
    let (token, hint) = if cfg.provider == "openai" {
        // The first-party client revokes the refresh token, and the access
        // token when no refresh token is saved.
        if grant["plan_provider"] != cfg.provider || grant["client_id"] != cfg.client {
            return None;
        }
        match field(grant, "refresh_token") {
            Ok(token) => (token, "refresh_token"),
            Err(_) => (field(grant, "access_token").ok()?, "access_token"),
        }
    } else {
        cfg.check(grant).ok()?;
        (field(grant, "refresh_token").ok()?, "refresh_token")
    };
    revoke_with(cfg, &path, token, hint).err()
}
fn after_removal(error: String) -> String {
    format!("{error} The account is removed from this computer.")
}
fn record_revoke_warning(warning: Option<String>, removed: bool) {
    if let Some(error) = warning {
        let message = if removed { after_removal(error) } else { error };
        notices(|notices| notices.push(message));
    }
}
/// Hands `act` the warnings of failed revokes that the chat's logout could not
/// return: one list for the process.
#[cfg(not(test))]
fn notices<R>(act: impl FnOnce(&mut Vec<String>) -> R) -> Option<R> {
    static NOTICES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    NOTICES.lock().ok().map(|mut notices| act(&mut notices))
}
/// In the unit tests every thread has its own list: the tests run side by
/// side, and a logout in one must not take the warning another one waits for.
#[cfg(test)]
fn notices<R>(act: impl FnOnce(&mut Vec<String>) -> R) -> Option<R> {
    thread_local! {
        static NOTICES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    Some(NOTICES.with(|notices| act(&mut notices.borrow_mut())))
}
/// The warnings of revokes that failed since the last call.
pub fn revoke_notices() -> Vec<String> {
    notices(std::mem::take).unwrap_or_default()
}
/// The saved credentials the chat logs out of: removing a Claude or ChatGPT
/// subscription account revokes its grant first, as `logout` does.
pub struct Revoking<P: Protect> {
    store: Protected<P>,
    revoking: Vec<Registration<'static>>,
}
impl<P: Protect> Revoking<P> {
    pub fn new(store: Protected<P>) -> Self {
        Revoking {
            store,
            revoking: revoking(),
        }
    }
}
impl<P: Protect> CredentialStore for Revoking<P> {
    fn saved_accounts(&self) -> Option<std::sync::Arc<dyn SavedAccounts>> {
        self.store.saved_accounts()
    }

    fn combo_limits(&self) -> Option<Box<dyn crate::application::chat::ComboLimits>> {
        self.store.combo_limits()
    }
    fn quota(
        &self,
        provider: &str,
        key: &Credential,
        model: &str,
    ) -> Option<crate::application::combo::QuotaSnapshot> {
        self.store.quota(provider, key, model)
    }
    fn account_label(&self, provider: &str, id: &str) -> Option<String> {
        self.store.account_label(provider, id)
    }
    fn load(&self, provider: &str) -> Result<Option<Credential>, StoreError> {
        self.store.load(provider)
    }
    #[cfg(any(test, feature = "testing"))]
    fn save(&mut self, provider: &str, credential: &Credential) -> Result<(), StoreError> {
        self.store.save(provider, credential)
    }
    fn remove(&mut self, provider: &str) -> Result<bool, StoreError> {
        let warning = self
            .store
            .load(provider)
            .ok()
            .flatten()
            .and_then(|saved| revoke_saved(&self.revoking, provider, &saved));
        let result = self.store.remove(provider);
        record_revoke_warning(warning, matches!(result, Ok(true)));
        result
    }
    fn remove_selected(&mut self, provider: &str, key: &Credential) -> Result<(), StoreError> {
        // Only the saved revision the store is about to remove is revoked.
        let warning = key
            .account_id
            .as_deref()
            .and_then(|id| self.store.by_id(provider, id).ok())
            .filter(|saved| saved.revision == key.revision)
            .and_then(|saved| revoke_saved(&self.revoking, provider, &saved));
        let result = self.store.remove_selected(provider, key);
        record_revoke_warning(warning, result.is_ok());
        result
    }
}

#[cfg(test)]
pub(super) fn exercise_anthropic(issuer: &str) {
    let cfg = Registration {
        issuer,
        ..registration("anthropic").unwrap()
    };
    for grant in ["authorization_code", "refresh_token"] {
        let _ = cfg.request(&[("grant_type", grant)], None, None);
    }
    revoke_with(
        &cfg,
        &cfg.revoke_path().unwrap(),
        "synthetic",
        "refresh_token",
    )
    .unwrap();
}

/// One revoke request for `token`, of the kind `hint` names, given up after
/// `REVOKE_TIMEOUT`.
fn revoke_with(cfg: &Registration, path: &str, token: &str, hint: &str) -> Result<(), String> {
    let mut body = json!({"token": token, "token_type_hint": hint});
    // An access token goes without the client, as the first-party ChatGPT
    // client sends it.
    if hint == "refresh_token" {
        body["client_id"] = json!(cfg.client);
    }
    let body = body.to_string();
    let issuer = cfg.issuer.to_owned();
    let path = path.to_owned();
    let codex_agent = (cfg.provider == "openai").then(openai::codex_user_agent);
    let stop = Interrupt::default();
    let worker = stop.clone();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .spawn(move || {
            let status = Endpoint::parse(&issuer).and_then(|endpoint| {
                let headers = if let Some(agent) = codex_agent.as_deref() {
                    openai::revoke_headers(agent)
                } else {
                    claude::token_headers()
                };
                http::discovery(
                    &endpoint,
                    &path,
                    &headers,
                    Some(body.as_bytes()),
                    Some(&worker),
                )
                .ok()
                .map(|resp| resp.status)
            });
            let _ = send.send(status);
        })
        .map_err(|_| "Could not start the revoke request.".to_owned())?;
    match receive.recv_timeout(REVOKE_TIMEOUT) {
        Ok(Some(status)) if (200..300).contains(&status) => Ok(()),
        Ok(Some(status)) => Err(format!(
            "The sign-in service did not revoke the sign-in (HTTP {status})."
        )),
        Ok(None) => Err("Could not reach the subscription sign-in service.".into()),
        Err(_) => {
            stop.set();
            Err("The sign-in service did not answer the revoke in time.".into())
        }
    }
}

pub enum SignInUpdate {
    Address(String),
    Device { link: String, code: String },
    Invalid(&'static str),
}

pub fn invalid_answer(provider: &str) -> &'static str {
    if provider == "anthropic" {
        "Expected code#state from this sign-in."
    } else {
        "That is not the address the sign-in page sent the browser to."
    }
}

pub struct Interactive {
    pub updates: mpsc::Sender<SignInUpdate>,
    pub answers: mpsc::Receiver<String>,
}

enum Login<'a> {
    Browser,
    Manual(&'a mut dyn FnMut(&str) -> Result<String, String>),
    Panel(Interactive),
}

pub fn interactive_login(
    provider: &str,
    stop: &Interrupt,
    panel: Interactive,
) -> Result<Value, String> {
    login_with(&registration(provider)?, Login::Panel(panel), stop, |url| {
        // The CLI's no-browser hook prints to stdout. Keep the panel URL private.
        if loopback::no_browser() {
            return Ok(());
        }
        loopback::browser(url)
    })
}

/// `paste` shows the URL and returns the pasted `code#state`; only a Claude
/// manual sign-in calls it.
pub fn login(
    provider: &str,
    manual: bool,
    stop: &Interrupt,
    paste: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Result<Value, String> {
    let mode = if manual {
        Login::Manual(paste)
    } else {
        Login::Browser
    };
    login_with(&registration(provider)?, mode, stop, loopback::browser)
}

/// Exercise the panel with a recording opener and an optional loopback exchange.
#[cfg(any(test, feature = "testing"))]
pub fn panel_wait(
    provider: &str,
    stop: &Interrupt,
    panel: Interactive,
    opened: mpsc::Sender<String>,
    token_port: Option<u16>,
) -> Result<Value, String> {
    let mut cfg = Registration {
        port: 0,
        ..registration(provider)?
    };
    let open = |url: &str| {
        opened.send(url.to_owned()).unwrap();
        Err("No browser".into())
    };
    if let Some(port) = token_port {
        let issuer = format!("http://127.0.0.1:{port}");
        cfg.issuer = &issuer;
        return login_with(&cfg, Login::Panel(panel), stop, open);
    }
    authorize(
        &cfg,
        Login::Panel(panel),
        stop,
        "private-state",
        "challenge",
        open,
    )?;
    Err("Unexpected authorization".into())
}

fn authorize(
    cfg: &Registration,
    mode: Login<'_>,
    stop: &Interrupt,
    state: &str,
    challenge: &str,
    open: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(String, String), String> {
    let cancel = || stop.is_set();
    let provider = cfg.provider;
    if cancel() {
        return Err("Sign-in cancelled.".into());
    }
    // A Claude manual sign-in lands on the service's code page, so the
    // browser may run on another machine; the others keep the loopback.
    let listener = if matches!(mode, Login::Manual(_)) && provider == "anthropic" {
        None
    } else {
        let listener = TcpListener::bind(("127.0.0.1", cfg.port))
            .map_err(|_| "Cannot start the subscription callback. Check the local port.")?;
        listener.set_nonblocking(true).map_err(|_| INVALID)?;
        Some(listener)
    };
    let host = if provider == "anthropic" {
        claude::CLAUDE_HOST
    } else {
        "127.0.0.1"
    };
    let mut redirect = match &listener {
        Some(listener) => format!(
            "http://{host}:{}/{}",
            listener.local_addr().map_err(|_| INVALID)?.port(),
            cfg.callback
        ),
        None => CLAUDE_MANUAL_REDIRECT.to_owned(),
    };
    let address = |redirect: &str| {
        let mut authorize = vec![
            ("client_id", cfg.client),
            ("scope", cfg.scopes),
            ("response_type", "code"),
            ("redirect_uri", redirect),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
        ];
        // Force a fresh sign-in per flow: a carried browser session can otherwise
        // rotate a sibling account's refresh family on the shared client. Google
        // instead needs consent, which is what re-issues a refresh token.
        authorize.push((
            "prompt",
            if provider == "antigravity" {
                antigravity::PROMPT
            } else {
                "login"
            },
        ));
        if provider == "antigravity" {
            authorize.push(antigravity::ACCESS_TYPE);
        } else if provider == "anthropic" {
            // Asks Anthropic to show the code on its page, for manual entry.
            authorize.push(claude::CLAUDE_CODE);
        } else {
            authorize.extend(openai::AUTHORIZE_PARAMS);
        }
        let query = loopback::form(&authorize).replace('+', "%20");
        format!("{}?{query}", cfg.authorize)
    };
    let url = address(&redirect);
    let panel = match mode {
        Login::Manual(paste) => {
            if listener.is_none() {
                return Ok((manual_code(&paste(&url)?, state)?, redirect));
            }
            println!("{url}");
            std::io::stdout()
                .flush()
                .map_err(|_| "Cannot display sign-in URL.")?;
            None
        }
        Login::Browser => {
            open(&url)?;
            None
        }
        Login::Panel(panel) => {
            let shown = if provider == "anthropic" {
                address(CLAUDE_MANUAL_REDIRECT)
            } else {
                url.clone()
            };
            panel
                .updates
                .send(SignInUpdate::Address(shown))
                .map_err(|_| "Sign-in cancelled.")?;
            let _ = open(&url);
            Some(panel)
        }
    };
    // One wait owns both inputs. Returning drops the listener and answer
    // receiver before any exchange, even if both answers are already queued.
    let listener = listener.ok_or(INVALID)?;
    let code = loopback::listen(listener, state, cfg.client, &cancel, || {
        let panel = panel.as_ref()?;
        let text = panel.answers.try_recv().ok()?;
        if provider == "anthropic" {
            if let Ok(code) = manual_code(&text, state) {
                redirect = CLAUDE_MANUAL_REDIRECT.to_owned();
                return Some(code);
            }
        } else if let Some(code) = loopback::pasted_code(&text, &redirect, state, cfg.client) {
            return Some(code);
        }
        let _ = panel
            .updates
            .send(SignInUpdate::Invalid(invalid_answer(provider)));
        None
    })?;
    Ok((code, redirect))
}

fn login_with(
    cfg: &Registration,
    mode: Login<'_>,
    stop: &Interrupt,
    open: impl FnOnce(&str) -> Result<(), String>,
) -> Result<Value, String> {
    let provider = cfg.provider;
    let state = loopback::random()?;
    let verifier = loopback::random()?;
    let challenge = B64.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let (code, redirect) = authorize(cfg, mode, stop, &state, &challenge, open)?;
    if stop.is_set() {
        return Err("Sign-in cancelled.".into());
    }
    let mut params = vec![
        ("client_id", cfg.client),
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("code_verifier", &verifier),
        ("redirect_uri", &redirect),
    ];
    if provider == "anthropic" {
        params.push(("state", &state));
    }
    if !cfg.secret.is_empty() {
        params.push(("client_secret", cfg.secret));
    }
    let mut grant = cfg
        .exchange(&params, None, Some(stop))
        .map_err(GrantError::message)?;
    if provider == "antigravity" {
        super::antigravity::bootstrap(&mut grant, stop)?;
    }
    if stop.is_set() {
        return Err("Sign-in cancelled.".into());
    }
    Ok(grant)
}

#[cfg(any(test, feature = "testing"))]
pub use tests::with_panel_revoke;

#[cfg(any(test, feature = "testing"))]
pub(super) mod tests {
    use super::*;
    #[cfg(test)]
    use crate::adapters::output::{credentials::tests::Scrambling, profile::tests::Scratch};
    #[test]
    fn rotation_preserves_scope_and_never_changes_the_grant_family() {
        let cfg = Registration {
            provider: "anthropic",
            client: "test-ryuzi",
            secret: "",
            scopes: "user:inference profile",
            authorize: "",
            issuer: "",
            path: "",
            port: 0,
            callback: "callback",
        };
        let mut reply = json!({"access_token":"dummy","refresh_token":"dummy-refresh","expires_in":1000,"token_type":"Bearer","scope":"user:inference profile"});
        let grant = cfg.grant(&reply, None).unwrap();
        reply["scope"] = json!("profile");
        assert!(cfg.grant(&reply, None).is_err());
        reply.as_object_mut().unwrap().remove("scope");
        reply.as_object_mut().unwrap().remove("refresh_token");
        let rotated = cfg.grant(&reply, Some(&grant)).unwrap();
        assert_eq!(rotated["refresh_token"], "dummy-refresh");
        assert!(Registration {
            provider: "openai",
            ..cfg
        }
        .check(&rotated)
        .is_err());
    }

    #[cfg(windows)]
    #[test]
    fn plan_key_masks_a_rotated_saved_grant() {
        use crate::adapters::output::{
            credentials::{Change, Dpapi, Protected},
            profile::tests::Scratch,
            recording::Recording,
        };
        use crate::application::chat::{Chat, Credential};

        const OLD_ACCESS: &str = "old-access-token-for-plan-fixture";
        const OLD_REFRESH: &str = "old-refresh-token-for-plan-fixture";
        const NEW_ACCESS: &str = "new-access-token-for-plan-fixture";
        const NEW_REFRESH: &str = "new-refresh-token-for-plan-fixture";
        let cfg = registration("anthropic").unwrap();
        let stored = Credential::oauth(
            json!({
                "plan_provider": cfg.provider,
                "client_id": cfg.client,
                "scope": cfg.scopes,
                "expires_at": u64::MAX,
                "access_token": OLD_ACCESS,
                "refresh_token": OLD_REFRESH,
            }),
            None,
        )
        .unwrap();
        let scratch = Scratch::new("plan-key-mask");
        let path = Some(scratch.0.join("credentials.json"));
        let mut store = Protected::at(path.clone(), Dpapi);
        store
            .change(cfg.provider, Change::Add("work", &stored, false))
            .unwrap();
        let provider = Recording::new(cfg.provider, "Anthropic", &["fixture"], Some("fixture"));
        let mut chat = Chat::new(vec![provider.shared()], Box::new(store));
        chat.login(cfg.provider).unwrap();
        let pinned = chat.catalog_credential(cfg.provider).unwrap().unwrap();
        let mask = chat.credential_mask();
        assert_eq!(mask.redact(OLD_ACCESS), "<token>");
        assert_eq!(mask.redact(OLD_REFRESH), "<token>");
        assert_eq!(mask.redact(NEW_ACCESS), NEW_ACCESS);
        assert_eq!(mask.redact(NEW_REFRESH), NEW_REFRESH);

        // A second process rotated the saved grant after the catalog obtained its credential.
        let other = Protected::at(path, Dpapi);
        other
            .update_authorization(cfg.provider, &pinned, |grant| {
                grant.insert("access_token".into(), json!(NEW_ACCESS));
                grant.insert("refresh_token".into(), json!(NEW_REFRESH));
            })
            .unwrap();
        let key = other
            .plan_key(cfg.provider, &pinned, &Interrupt::default())
            .unwrap();
        assert_eq!(key.secret(), NEW_ACCESS);
        assert_eq!(key.account_id, pinned.account_id);
        assert_eq!(key.revision, pinned.revision);
        assert_eq!(mask.redact(NEW_ACCESS), "<token>");
        assert_eq!(mask.redact(NEW_REFRESH), "<token>");
        assert_eq!(mask.redact(OLD_ACCESS), "<token>");
        assert_eq!(mask.redact(OLD_REFRESH), "<token>");
    }

    #[test]
    fn public_subscription_registrations_are_the_first_party_clients() {
        let claude = registration("anthropic").unwrap();
        assert_eq!(claude.client, CLAUDE_CLIENT);
        assert_eq!(
            claude.scopes,
            "org:create_api_key user:profile user:inference user:sessions:claude_code user:mcp_servers user:file_upload user:plugins user:privacy_consents:write"
        );
        assert_eq!(claude.authorize, "https://claude.com/cai/oauth/authorize");
        assert_eq!(claude.issuer, "https://platform.claude.com");
        assert_eq!(claude.path, "/v1/oauth/token");
        assert_eq!(claude.port, 0);
        assert_eq!(claude.callback, "callback");
        let codex = registration("openai").unwrap();
        assert_eq!(codex.client, CODEX_CLIENT);
        assert_eq!(codex.scopes, "openid profile email offline_access");
        assert_eq!(codex.issuer, "https://auth.openai.com");
        assert_eq!(codex.path, "/oauth/token");
        assert_eq!(codex.port, 1455);
        assert_eq!(codex.callback, "auth/callback");
        assert_eq!(
            claude.revoke_path().as_deref(),
            Some("/v1/oauth/token/revoke")
        );
        assert_eq!(codex.revoke_path().as_deref(), Some("/oauth/revoke"));
        assert!(available("anthropic") && available("openai"));
        let antigravity = registration("antigravity").unwrap();
        assert_eq!(antigravity.client, ANTIGRAVITY_CLIENT);
        assert_eq!(antigravity.secret, ANTIGRAVITY_SECRET);
        assert_eq!(
            antigravity.authorize,
            "https://accounts.google.com/o/oauth2/v2/auth"
        );
        assert_eq!(antigravity.port, 0);
        assert_eq!(antigravity.callback, "");
        assert_eq!(antigravity.revoke_path(), None);
        assert!(available("antigravity"));
    }

    /// Each request's head and body, and the listener that took them.
    type Served = (Vec<(String, Value)>, TcpListener);

    /// A loopback token server answering each request with the next of
    /// `replies` (status, JSON body); `served` hands back what it took.
    fn token_server(
        replies: Vec<(&'static str, String)>,
    ) -> (&'static str, std::thread::JoinHandle<Served>) {
        token_server_with(replies, || {})
    }

    fn token_server_with(
        replies: Vec<(&'static str, String)>,
        mut received: impl FnMut() + Send + 'static,
    ) -> (&'static str, std::thread::JoinHandle<Served>) {
        use std::io::{BufRead, BufReader};
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let issuer = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let worker = std::thread::spawn(move || {
            let requests = replies
                .into_iter()
                .map(|(status, reply)| {
                    let (socket, _) = listener.accept().unwrap();
                    socket
                        .set_read_timeout(Some(Duration::from_secs(10)))
                        .unwrap();
                    let mut reader = BufReader::new(socket);
                    let mut head = String::new();
                    while !head.ends_with("\r\n\r\n") {
                        assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                    }
                    let length = head
                        .lines()
                        .find_map(|line| line.strip_prefix("Content-Length: "))
                        .map_or(0, |value| value.trim().parse().unwrap());
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    received();
                    write!(
                        reader.get_mut(),
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                        reply.len()
                    )
                    .unwrap();
                    let fields = if head.contains("application/x-www-form-urlencoded") {
                        let form: std::collections::HashMap<_, _> =
                            form_urlencoded::parse(&body).into_owned().collect();
                        json!(form)
                    } else {
                        serde_json::from_slice(&body).unwrap()
                    };
                    (head, fields)
                })
                .collect();
            (requests, listener)
        });
        // Leaked so that a `Revoking` store can hold the registration.
        (Box::leak(issuer.into_boxed_str()), worker)
    }

    /// The requests the server answered, once no further one waits for it.
    fn served(server: std::thread::JoinHandle<Served>) -> Vec<(String, Value)> {
        let (requests, listener) = server.join().unwrap();
        listener.set_nonblocking(true).unwrap();
        let further = listener.accept().map(|_| ()).map_err(|error| error.kind());
        assert_eq!(further, Err(std::io::ErrorKind::WouldBlock));
        requests
    }

    #[cfg(test)]
    fn refresh_with(cfg: &Registration, saved: &Value) -> Result<Value, GrantError> {
        refresh_for(cfg, saved, false, &Interrupt::default())
    }

    fn claude_at(issuer: &str) -> Registration<'_> {
        Registration {
            issuer,
            ..registration("anthropic").unwrap()
        }
    }

    /// The scopes a saved grant holds: not those the build asks for at sign-in.
    #[cfg(test)]
    const STORED_SCOPE: &str = "user:inference user:profile";

    #[cfg(test)]
    fn claude_grant(refresh: &str) -> Value {
        json!({"plan_provider":"anthropic","client_id":CLAUDE_CLIENT,"scope":STORED_SCOPE,
            "expires_at":1,"access_token":"old-access","refresh_token":refresh})
    }

    #[cfg(test)]
    fn saved_claude() -> Value {
        claude_grant("old-refresh")
    }

    #[cfg(test)]
    fn plan_agent(head: &str) -> bool {
        head.contains(&format!(
            "\r\nUser-Agent: {}\r\n",
            crate::adapters::output::anthropic::PLAN_USER_AGENT
        ))
    }

    #[cfg(test)]
    fn scratch_store(name: &str) -> (Scratch, std::path::PathBuf, Protected<Scrambling>) {
        let scratch = Scratch::new(name);
        let path = scratch.0.join("credentials.json");
        let store = Protected::at(Some(path.clone()), Scrambling);
        (scratch, path, store)
    }

    #[cfg(test)]
    fn claude_reply() -> String {
        json!({"access_token":"new-access","refresh_token":"new-refresh","expires_in":3600,
            "token_type":"Bearer","scope":"user:inference user:profile"})
        .to_string()
    }

    #[test]
    fn claude_refresh_asks_for_the_stored_scopes_with_the_model_identity() {
        assert_ne!(STORED_SCOPE, CLAUDE_SCOPES);
        let (issuer, server) = token_server(vec![("200 OK", claude_reply())]);
        let renewed = refresh_with(&claude_at(issuer), &saved_claude()).unwrap();
        assert_eq!(renewed["access_token"], "new-access");
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        let (head, body) = &requests[0];
        assert!(
            head.starts_with("POST /v1/oauth/token HTTP/1.1\r\n"),
            "{head}"
        );
        assert!(plan_agent(head), "{head}");
        assert_eq!(
            body,
            &json!({"grant_type":"refresh_token","client_id":CLAUDE_CLIENT,
                "refresh_token":"old-refresh","scope":STORED_SCOPE})
        );
    }

    #[test]
    fn claude_refresh_refused_as_invalid_scope_asks_once_more_without_it() {
        let invalid_scope =
            || json!({"error":"invalid_scope","error_description":"Bad scope"}).to_string();
        let (issuer, server) = token_server(vec![
            ("400 Bad Request", invalid_scope()),
            ("200 OK", claude_reply()),
        ]);
        refresh_with(&claude_at(issuer), &saved_claude()).unwrap();
        let requests = served(server);
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].1["scope"], STORED_SCOPE);
        assert!(requests[1].1.get("scope").is_none(), "{:?}", requests[1].1);
        assert_eq!(requests[1].1["refresh_token"], "old-refresh");

        // Refused as invalid_scope again, the refresh ends after two requests.
        let (issuer, server) = token_server(vec![
            ("400 Bad Request", invalid_scope()),
            ("400 Bad Request", invalid_scope()),
        ]);
        // It is not a refusal of the account.
        let error = refresh_with(&claude_at(issuer), &saved_claude()).unwrap_err();
        assert!(
            matches!(&error, GrantError::Unanswered(message) if message.contains("invalid_scope")),
            "{error:?}"
        );
        assert_eq!(served(server).len(), 2);

        // Any other refusal is final; invalid_grant refuses the account.
        let refused = || json!({"error":"invalid_grant"}).to_string();
        let (issuer, server) = token_server(vec![("400 Bad Request", refused())]);
        let error = refresh_with(&claude_at(issuer), &saved_claude()).unwrap_err();
        assert!(
            matches!(&error, GrantError::Refused(400, message) if message.contains("invalid_grant")),
            "{error:?}"
        );
        assert_eq!(served(server).len(), 1);

        // Asked again without scope, invalid_grant still refuses the account.
        let (issuer, server) = token_server(vec![
            ("400 Bad Request", invalid_scope()),
            ("400 Bad Request", refused()),
        ]);
        let error = refresh_with(&claude_at(issuer), &saved_claude()).unwrap_err();
        assert!(matches!(error, GrantError::Refused(400, _)), "{error:?}");
        assert_eq!(served(server).len(), 2);
    }

    #[test]
    fn a_pasted_code_needs_this_flows_whole_state_and_a_plain_code() {
        let state = "Zm9vYmFyYmF6cXV4";
        assert_eq!(
            manual_code(&format!(" \tpasted-code#{state} \r\n"), state).as_deref(),
            Ok("pasted-code")
        );
        for pasted in [
            "pasted-code#other".to_owned(),
            "pasted-code".to_owned(),
            format!("#{state}"),
            format!("pasted-code#{}", &state[..8]),
            format!("pasted-code#{state}{state}"),
            format!("pasted-code#{state}#extra"),
            format!("pasted\u{7}code#{state}"),
            format!("pasted code#{state}"),
            format!("pasted\tcode#{state}"),
        ] {
            assert!(manual_code(&pasted, state).is_err(), "{pasted:?}");
        }
        assert!(manual_code("pasted-code#", "").is_err());
    }

    #[test]
    fn panel_claude_paste_uses_one_grant_and_closes_the_callback() {
        let (issuer, server) = token_server(vec![("200 OK", claude_reply())]);
        let (updates, events) = mpsc::channel();
        let (send, answers) = mpsc::channel();
        let (opened, browser) = mpsc::channel();
        let stop = Interrupt::default();
        let worker_stop = stop.clone();
        let worker = std::thread::spawn(move || {
            login_with(
                &claude_at(issuer),
                Login::Panel(Interactive { updates, answers }),
                &worker_stop,
                |url| {
                    opened.send(url.to_owned()).unwrap();
                    Ok(())
                },
            )
        });
        let timeout = Duration::from_secs(5);
        let SignInUpdate::Address(shown) = events.recv_timeout(timeout).unwrap() else {
            panic!("expected sign-in address")
        };
        let fields = |url: &str| {
            form_urlencoded::parse(url.split_once('?').unwrap().1.as_bytes())
                .into_owned()
                .collect::<std::collections::HashMap<_, _>>()
        };
        let manual = fields(&shown);
        let automatic = fields(&browser.recv_timeout(timeout).unwrap());
        assert_eq!(manual["redirect_uri"], CLAUDE_MANUAL_REDIRECT);
        let redirect = url::Url::parse(&automatic["redirect_uri"]).unwrap();
        assert_eq!(redirect.host_str(), Some("localhost"));
        assert_eq!(redirect.path(), "/callback");
        assert_eq!(manual["state"], automatic["state"]);
        assert_eq!(manual["code_challenge"], automatic["code_challenge"]);
        send.send("wrong#stale".into()).unwrap();
        assert!(matches!(
            events.recv_timeout(timeout),
            Ok(SignInUpdate::Invalid(
                "Expected code#state from this sign-in."
            ))
        ));
        assert!(!server.is_finished());
        send.send(format!("right#{}", manual["state"])).unwrap();
        if !matches!(
            events.recv_timeout(timeout),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ) {
            stop.set();
            panic!("unexpected rejection");
        }
        assert_eq!(
            worker.join().unwrap().unwrap()["access_token"],
            "new-access"
        );
        assert!(send.send("late".into()).is_err());
        let socket = ([127, 0, 0, 1], redirect.port().unwrap()).into();
        assert!(std::net::TcpStream::connect_timeout(&socket, Duration::from_millis(200)).is_err());
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        let body = &requests[0].1;
        assert_eq!(body["code"], "right");
        assert_eq!(body["state"], manual["state"]);
        assert_eq!(body["redirect_uri"], CLAUDE_MANUAL_REDIRECT);
        let verifier = body["code_verifier"].as_str().unwrap();
        assert_eq!(
            B64.encode(digest::digest(&digest::SHA256, verifier.as_bytes())),
            manual["code_challenge"]
        );
    }

    #[test]
    fn simultaneous_panel_answers_exchange_only_the_winning_code_and_redirect() {
        for provider in ["openai", "anthropic"] {
            let reply = json!({"access_token":"new-access","refresh_token":"new-refresh",
                "expires_in":3600,"token_type":"Bearer"});
            let (issuer, server) = token_server(vec![("200 OK", reply.to_string())]);
            let cfg = Registration {
                issuer,
                port: 0,
                ..registration(provider).unwrap()
            };
            let (updates, events) = mpsc::channel();
            let (send, answers) = mpsc::channel();
            let mut redirect = String::new();
            login_with(
                &cfg,
                Login::Panel(Interactive { updates, answers }),
                &Interrupt::default(),
                |address| {
                    let SignInUpdate::Address(shown) = events.try_recv().unwrap() else {
                        panic!("expected address")
                    };
                    let fields: std::collections::HashMap<_, _> =
                        form_urlencoded::parse(address.split_once('?').unwrap().1.as_bytes())
                            .collect();
                    redirect = fields["redirect_uri"].to_string();
                    let url = url::Url::parse(&redirect).unwrap();
                    let state = &fields["state"];
                    // Queue both before the opener returns and the listener can poll either.
                    let mut socket =
                        std::net::TcpStream::connect(("127.0.0.1", url.port().unwrap())).unwrap();
                    write!(
                        socket,
                        "GET {}?code=browser&state={state} HTTP/1.1\r\n\r\n",
                        url.path()
                    )
                    .unwrap();
                    let paste = if provider == "anthropic" {
                        format!("pasted#{state}")
                    } else {
                        assert_eq!(shown, address);
                        format!("{redirect}?code=pasted&state={state}")
                    };
                    send.send(paste).unwrap();
                    Ok(())
                },
            )
            .unwrap();
            assert!(send.send("late".into()).is_err());
            assert!(events.try_recv().is_err());
            let requests = served(server);
            assert_eq!(requests.len(), 1);
            let body = &requests[0].1;
            let expected = match body["code"].as_str().unwrap() {
                "pasted" if provider == "anthropic" => CLAUDE_MANUAL_REDIRECT,
                "pasted" | "browser" => &redirect,
                other => panic!("unexpected code {other}"),
            };
            assert_eq!(body["redirect_uri"], expected);
        }
    }

    #[test]
    fn cli_browser_addresses_keep_the_original_parameter_order_and_encoding() {
        for provider in ["openai", "antigravity"] {
            let mut cfg = registration(provider).unwrap();
            assert_eq!(cfg.port, if provider == "openai" { 1455 } else { 0 });
            cfg.port = 0;
            let state = "test-state";
            let challenge = "test-challenge";
            let result = authorize(
                &cfg,
                Login::Browser,
                &Interrupt::default(),
                state,
                challenge,
                |address| {
                    let fields: std::collections::HashMap<_, _> =
                        form_urlencoded::parse(address.split_once('?').unwrap().1.as_bytes())
                            .collect();
                    let redirect = url::Url::parse(&fields["redirect_uri"]).unwrap();
                    let port = redirect.port().unwrap();
                    let expected = if provider == "openai" {
                        format!(
                            "https://auth.openai.com/oauth/authorize?client_id=app_EMoamEEZ73f0CkXaXp7hrann\
                             &scope=openid%20profile%20email%20offline_access&response_type=code\
                             &redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2Fauth%2Fcallback\
                             &state={state}&code_challenge={challenge}&code_challenge_method=S256\
                             &prompt=login&id_token_add_organizations=true&codex_cli_simplified_flow=true\
                             &originator=codex_cli_rs"
                        )
                    } else {
                        format!(
                            "https://accounts.google.com/o/oauth2/v2/auth?client_id=\
                             1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com\
                             &scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcloud-platform\
                             %20https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fuserinfo.email\
                             %20https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fuserinfo.profile\
                             %20https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcclog\
                             %20https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fexperimentsandconfigs\
                             &response_type=code&redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2F\
                             &state={state}&code_challenge={challenge}&code_challenge_method=S256\
                             &prompt=consent&access_type=offline"
                        )
                    };
                    assert_eq!(address, expected);
                    Err("checked".into())
                },
            );
            assert_eq!(result, Err("checked".into()));
        }
    }

    #[test]
    fn panel_opener_failure_still_accepts_the_browser_callback() {
        let (issuer, server) = token_server(vec![("200 OK", claude_reply())]);
        let (updates, events) = mpsc::channel();
        let (send, answers) = mpsc::channel();
        let mut redirect = String::new();
        let grant = login_with(
            &claude_at(issuer),
            Login::Panel(Interactive { updates, answers }),
            &Interrupt::default(),
            |url| {
                assert!(matches!(events.try_recv(), Ok(SignInUpdate::Address(_))));
                let fields: std::collections::HashMap<_, _> =
                    form_urlencoded::parse(url.split_once('?').unwrap().1.as_bytes()).collect();
                redirect = fields["redirect_uri"].to_string();
                let port = url::Url::parse(&redirect).unwrap().port().unwrap();
                let mut socket = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
                write!(
                    socket,
                    "GET /callback?code=browser&state={} HTTP/1.1\r\n\r\n",
                    fields["state"]
                )
                .unwrap();
                Err("No browser".into())
            },
        )
        .unwrap();
        assert_eq!(grant["access_token"], "new-access");
        assert!(send.send("late".into()).is_err());
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].1["code"], "browser");
        assert_eq!(requests[0].1["redirect_uri"], redirect);
    }

    #[test]
    fn panel_redirect_pastes_bind_the_listener_path_and_state() {
        for provider in ["openai", "antigravity"] {
            for host in ["127.0.0.1", "localhost"] {
                let cfg = Registration {
                    port: 0,
                    ..registration(provider).unwrap()
                };
                let (updates, events) = mpsc::channel();
                let (send, answers) = mpsc::channel();
                let mut redirect = String::new();
                let (code, exchanged) = authorize(
                    &cfg,
                    Login::Panel(Interactive { updates, answers }),
                    &Interrupt::default(),
                    "fresh",
                    "challenge",
                    |url| {
                        let SignInUpdate::Address(shown) = events.try_recv().unwrap() else {
                            panic!("expected sign-in address")
                        };
                        assert_eq!(shown, url);
                        let fields: std::collections::HashMap<_, _> =
                            form_urlencoded::parse(url.split_once('?').unwrap().1.as_bytes())
                                .collect();
                        redirect = fields["redirect_uri"].to_string();
                        let local = redirect.replace("127.0.0.1", host);
                        let wrong = if provider == "openai" {
                            ""
                        } else {
                            "auth/callback"
                        };
                        let root = local.strip_suffix(cfg.callback).unwrap();
                        for bad in [
                            format!("http://{host}:1/{}?code=x&state=fresh", cfg.callback),
                            format!("{root}{wrong}?code=x&state=fresh"),
                            format!("{local}?code=x&state=stale"),
                            format!("{local}?code=x&state=fresh&code=y"),
                            format!("{local}?code=x&state=fresh&client_id=wrong"),
                            format!("{local}?code=&state=fresh"),
                            format!("{local}?code=%zz&state=fresh"),
                            format!("{local}?error=denied&state=fresh"),
                            "plain-code".to_owned(),
                        ] {
                            send.send(bad).unwrap();
                        }
                        send.send(format!("{local}?code=right%2Bcode&state=fresh"))
                            .unwrap();
                        Ok(())
                    },
                )
                .unwrap();
                assert_eq!(code, "right+code");
                assert_eq!(exchanged, redirect);
                assert_eq!(
                    events
                        .try_iter()
                        .filter(|update| matches!(
                            update,
                            SignInUpdate::Invalid(
                                "That is not the address the sign-in page sent the browser to."
                            )
                        ))
                        .count(),
                    9
                );
            }
        }
    }

    #[test]
    fn claude_manual_sign_in_uses_the_code_page_in_both_requests() {
        let (issuer, server) = token_server(vec![("200 OK", claude_reply())]);
        let mut state = String::new();
        let grant = login_with(
            &claude_at(issuer),
            Login::Manual(&mut |url| {
                let query = url
                    .strip_prefix("https://claude.com/cai/oauth/authorize?")
                    .unwrap();
                let fields: std::collections::HashMap<String, String> =
                    form_urlencoded::parse(query.as_bytes())
                        .into_owned()
                        .collect();
                assert_eq!(fields["redirect_uri"], CLAUDE_MANUAL_REDIRECT);
                assert_eq!(fields["scope"], CLAUDE_SCOPES);
                state.clone_from(&fields["state"]);
                Ok(format!("pasted-code#{state}\r\n"))
            }),
            &Interrupt::default(),
            |_| panic!("manual login opened a browser"),
        )
        .unwrap();
        assert_eq!(grant["access_token"], "new-access");
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        let (head, body) = &requests[0];
        assert!(plan_agent(head), "{head}");
        assert_eq!(body["grant_type"], "authorization_code");
        assert_eq!(body["code"], "pasted-code");
        assert_eq!(body["redirect_uri"], CLAUDE_MANUAL_REDIRECT);
        assert_eq!(body["state"], state.as_str());
    }

    #[test]
    fn claude_logout_revokes_then_deletes_even_when_the_service_refuses() {
        let (_scratch, _, mut store) = scratch_store("claude-logout-revoke");
        let credential = Credential::oauth(saved_claude(), None).unwrap();
        store
            .change("anthropic", Change::Add("work", &credential, false))
            .unwrap();
        let (issuer, server) = token_server(vec![("500 Internal Server Error", "{}".into())]);
        let warning = logout_with(&[claude_at(issuer)], &mut store, "anthropic", "work");
        assert!(warning.unwrap().unwrap().contains("HTTP 500"));
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        let (head, body) = &requests[0];
        assert!(
            head.starts_with("POST /v1/oauth/token/revoke HTTP/1.1\r\n"),
            "{head}"
        );
        assert!(plan_agent(head), "{head}");
        assert!(!has_header(head, "originator"), "{head}");
        assert_eq!(
            body,
            &json!({"token":"old-refresh","token_type_hint":"refresh_token","client_id":CLAUDE_CLIENT})
        );
        assert!(store.accounts("anthropic").unwrap().is_empty());
    }

    fn codex_at(issuer: &str) -> Registration<'_> {
        Registration {
            issuer,
            ..registration("openai").unwrap()
        }
    }

    /// The registrations that revoke, both asking the loopback `issuer`.
    pub(super) fn revoking_at(issuer: &'static str) -> Vec<Registration<'static>> {
        vec![claude_at(issuer), codex_at(issuer)]
    }

    thread_local! {
        pub(super) static PANEL_ISSUER: std::cell::Cell<Option<&'static str>> =
            const { std::cell::Cell::new(None) };
    }

    pub fn with_panel_revoke(status: &'static str, remove: impl FnOnce(Credential)) {
        let (issuer, server) = token_server(vec![(status, "{}".into())]);
        PANEL_ISSUER.set(Some(issuer));
        remove(Credential::oauth(fake_codex(), None).unwrap());
        PANEL_ISSUER.set(None);
        assert_eq!(served(server).len(), 1);
    }

    #[cfg(test)]
    fn codex_grant(refresh: &str) -> Value {
        let mut grant = fake_codex();
        grant["refresh_token"] = json!(refresh);
        grant
    }

    #[cfg(test)]
    fn save_account(store: &mut Protected<Scrambling>, provider: &str, label: &str, grant: Value) {
        let credential = Credential::oauth(grant, None).unwrap();
        store
            .change(provider, Change::Add(label, &credential, false))
            .unwrap();
    }

    #[cfg(test)]
    fn has_header(head: &str, name: &str) -> bool {
        head.to_ascii_lowercase()
            .contains(&format!("\r\n{}:", name.to_ascii_lowercase()))
    }

    /// A revoke warning names neither token of the grant it was for.
    #[cfg(test)]
    fn assert_names_no_token(warning: &str) {
        for token in ["fake-old-refresh", "fake-old-access"] {
            assert!(!warning.contains(token), "{warning}");
        }
    }

    #[cfg(test)]
    const REMOVED: &str = "The account is removed from this computer.";

    #[test]
    fn chatgpt_logout_revokes_the_refresh_token_then_deletes() {
        let (_scratch, _, mut store) = scratch_store("chatgpt-logout-revoke");
        save_account(&mut store, "openai", "work", fake_codex());
        let (issuer, server) = token_server(vec![("200 OK", "{}".into())]);
        let removed = logout_with(&[codex_at(issuer)], &mut store, "openai", "work");
        assert_eq!(removed, Ok(None));
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        let (head, body) = &requests[0];
        assert!(
            head.starts_with("POST /oauth/revoke HTTP/1.1\r\n"),
            "{head}"
        );
        for header in [
            "Content-Type: application/json".to_owned(),
            "originator: codex_cli_rs".to_owned(),
            format!(
                "User-Agent: {}",
                crate::adapters::output::openai::codex_user_agent()
            ),
        ] {
            assert!(head.contains(&format!("\r\n{header}\r\n")), "{head}");
        }
        assert!(!has_header(head, "Authorization"), "{head}");
        assert!(!has_header(head, "Cookie"), "{head}");
        assert_eq!(
            body,
            &json!({"token":"fake-old-refresh","token_type_hint":"refresh_token",
                "client_id":"app_EMoamEEZ73f0CkXaXp7hrann"})
        );
        assert!(store.accounts("openai").unwrap().is_empty());
    }

    #[test]
    fn chatgpt_logout_deletes_and_warns_with_the_status_alone_when_the_service_refuses() {
        let (_scratch, _, mut store) = scratch_store("chatgpt-logout-refused");
        for status in [
            "500 Internal Server Error",
            "400 Bad Request",
            "401 Unauthorized",
        ] {
            save_account(&mut store, "openai", "work", fake_codex());
            let echo = json!({"error":{"message":"fake-old-refresh"}}).to_string();
            let (issuer, server) = token_server(vec![(status, echo)]);
            let warning = logout_with(&[codex_at(issuer)], &mut store, "openai", "work")
                .unwrap()
                .unwrap();
            assert_eq!(
                warning,
                format!(
                    "The sign-in service did not revoke the sign-in (HTTP {}). {REMOVED}",
                    &status[..3]
                )
            );
            assert_names_no_token(&warning);
            assert_eq!(served(server).len(), 1, "{status}");
            assert!(store.accounts("openai").unwrap().is_empty(), "{status}");
        }
    }

    #[test]
    fn chatgpt_logout_deletes_and_warns_when_the_service_is_unreachable() {
        let (_scratch, _, mut store) = scratch_store("chatgpt-logout-unreachable");
        save_account(&mut store, "openai", "work", fake_codex());
        // The server's port of an open connection: nothing listens on it, and no other test gets it.
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let _client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        drop(listener);
        let issuer = format!("http://{}", server.local_addr().unwrap());
        let warning = logout_with(&[codex_at(&issuer)], &mut store, "openai", "work")
            .unwrap()
            .unwrap();
        assert_eq!(
            warning,
            format!("Could not reach the subscription sign-in service. {REMOVED}")
        );
        assert_names_no_token(&warning);
        assert!(store.accounts("openai").unwrap().is_empty());
    }

    #[test]
    fn chatgpt_logout_gives_a_silent_service_the_revoke_time_out_then_deletes() {
        let (_scratch, _, mut store) = scratch_store("chatgpt-logout-silent");
        save_account(&mut store, "openai", "work", fake_codex());
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let issuer = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let (release, held) = mpsc::channel::<()>();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            while !(request.windows(4).any(|bytes| bytes == b"\r\n\r\n") && request.ends_with(b"}"))
            {
                let read = socket.read(&mut chunk).unwrap();
                assert_ne!(read, 0);
                request.extend_from_slice(&chunk[..read]);
            }
            // The request is read and never answered.
            let _ = held.recv();
            listener.set_nonblocking(true).unwrap();
            let further = listener.accept().map(|_| ()).map_err(|error| error.kind());
            assert_eq!(further, Err(std::io::ErrorKind::WouldBlock));
        });
        let started = std::time::Instant::now();
        let warning = logout_with(&[codex_at(&issuer)], &mut store, "openai", "work")
            .unwrap()
            .unwrap();
        let waited = started.elapsed();
        assert_eq!(
            warning,
            format!("The sign-in service did not answer the revoke in time. {REMOVED}")
        );
        assert_names_no_token(&warning);
        assert!(waited >= REVOKE_TIMEOUT, "{waited:?}");
        assert!(
            waited < REVOKE_TIMEOUT + Duration::from_secs(30),
            "{waited:?}"
        );
        assert!(store.accounts("openai").unwrap().is_empty());
        drop(release);
        server.join().unwrap();
    }

    #[test]
    fn chatgpt_logout_revokes_the_access_token_when_no_refresh_token_is_saved() {
        let (_scratch, _, mut store) = scratch_store("chatgpt-logout-access");
        let without = json!({"plan_provider":"openai","client_id":CODEX_CLIENT,
            "scope":CODEX_SCOPES,"expires_at":1,"access_token":"fake-only-access"});
        let mut empty = without.clone();
        empty["refresh_token"] = json!("");
        let mut null = without.clone();
        null["refresh_token"] = Value::Null;
        for grant in [without, empty, null] {
            save_account(&mut store, "openai", "work", grant.clone());
            let (issuer, server) = token_server(vec![("200 OK", "{}".into())]);
            let removed = logout_with(&[codex_at(issuer)], &mut store, "openai", "work");
            assert_eq!(removed, Ok(None), "{grant}");
            let requests = served(server);
            assert_eq!(requests.len(), 1, "{grant}");
            let (head, body) = &requests[0];
            assert!(
                head.starts_with("POST /oauth/revoke HTTP/1.1\r\n"),
                "{head}"
            );
            assert_eq!(
                body,
                &json!({"token":"fake-only-access","token_type_hint":"access_token"})
            );
            assert!(store.accounts("openai").unwrap().is_empty(), "{grant}");
        }
    }

    /// Saved accounts that no registration of this build revokes.
    #[cfg(test)]
    fn silent_accounts() -> Vec<(&'static str, Credential)> {
        let grant = |data: Value| Credential::oauth(data, None).unwrap();
        let mut another = fake_codex();
        another["client_id"] = json!("another-client");
        let mut plain = fake_codex();
        plain.as_object_mut().unwrap().remove("plan_provider");
        vec![
            ("openai", Credential::api_key("synthetic-key")),
            (
                "openai",
                grant(json!({"plan_provider":"openai","access_token":"synthetic"})),
            ),
            ("openai", grant(another)),
            ("openai", grant(plain)),
            ("anthropic", Credential::api_key("synthetic-key")),
            (
                "antigravity",
                grant(
                    json!({"plan_provider":"antigravity","client_id":ANTIGRAVITY_CLIENT,
                    "scope":"https://www.googleapis.com/auth/cloud-platform","expires_at":1,
                    "access_token":"quiet-access","refresh_token":"quiet-refresh"}),
                ),
            ),
        ]
    }

    #[test]
    fn logout_sends_no_revoke_for_an_account_this_builds_sign_in_did_not_make() {
        let (_scratch, path, mut store) = scratch_store("logout-no-revoke");
        let (issuer, server) = token_server(Vec::new());
        let mut chat_store = Revoking {
            store: Protected::at(Some(path), Scrambling),
            revoking: revoking_at(issuer),
        };
        for (case, (provider, credential)) in silent_accounts().iter().enumerate() {
            for label in ["one", "two"] {
                store
                    .change(provider, Change::Add(label, credential, false))
                    .unwrap();
            }
            // The chat's logout removes the default account, "one".
            assert_eq!(chat_store.remove(provider), Ok(true), "{case}");
            let removed = logout_with(&revoking_at(issuer), &mut store, provider, "two");
            assert_eq!(removed, Ok(None), "{case}");
            assert!(store.accounts(provider).unwrap().is_empty(), "{case}");
        }
        // A label that is not saved removes nothing, whatever else is saved.
        save_account(&mut store, "openai", "kept", fake_codex());
        let refused = logout_with(&revoking_at(issuer), &mut store, "openai", "missing");
        assert_eq!(refused, Err("Unknown account: missing".into()));
        let kept = store.accounts("openai").unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].label, "kept");
        assert!(served(server).is_empty());
    }

    #[test]
    fn chatgpt_logout_revokes_the_selected_account_and_leaves_its_siblings_usable() {
        let (_scratch, path, mut store) = scratch_store("chatgpt-logout-siblings");
        save_account(&mut store, "openai", "work", codex_grant("refresh-work"));
        save_account(&mut store, "openai", "home", codex_grant("refresh-home"));
        store
            .change(
                "openai",
                Change::Add("key", &Credential::api_key("synthetic-key"), false),
            )
            .unwrap();
        let siblings = || {
            let file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let rows = file["openai"]["accounts"].as_array().unwrap().clone();
            rows.into_iter()
                .filter(|row| row["label"] != "work")
                .collect::<Vec<_>>()
        };
        let before = siblings();
        assert_eq!(before.len(), 2);
        let (issuer, server) = token_server(vec![("200 OK", "{}".into())]);
        let removed = logout_with(&[codex_at(issuer)], &mut store, "openai", "work");
        assert_eq!(removed, Ok(None));
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].1["token"], "refresh-work");
        assert_eq!(siblings(), before);
        let home = store.named("openai", "home").unwrap();
        let grant = home.authorization.as_deref().unwrap();
        assert_eq!(grant, &codex_grant("refresh-home"));
        assert_eq!(validate("openai", grant), Ok(()));
        let key = store.named("openai", "key").unwrap();
        assert_eq!(key.secret(), "synthetic-key");
        let labels: Vec<_> = store
            .accounts("openai")
            .unwrap()
            .into_iter()
            .map(|account| account.label)
            .collect();
        assert_eq!(labels, ["home", "key"]);
    }

    /// Removes the subscription accounts `a` to `d` of one Provider, each by
    /// another logout path, and gives back the requests the service took.
    #[cfg(test)]
    fn logout_by_each_path(
        scratch: &str,
        (id, name): (&'static str, &'static str),
        at: fn(&str) -> Registration<'_>,
        grant: fn(&str) -> Value,
    ) -> Vec<(String, Value)> {
        use crate::adapters::output::recording::Recording;
        use crate::application::chat::{BareLogout, Chat};
        let (_scratch, path, mut store) = scratch_store(scratch);
        for label in ["a", "b", "c", "d"] {
            save_account(&mut store, id, label, grant(&format!("refresh-{label}")));
        }
        let (issuer, server) = token_server(vec![("200 OK", "{}".into()); 4]);
        // `auth logout PROVIDER --account`, `/logout PROVIDER LABEL` and the
        // remove action of `/connect` remove a named account.
        let removed = logout_with(&[at(issuer)], &mut store, id, "d");
        assert_eq!(removed, Ok(None));
        let chat_store = Revoking {
            store: Protected::at(Some(path), Scrambling),
            revoking: vec![at(issuer)],
        };
        let provider = Recording::new(id, name, &["fixture"], Some("fixture"));
        let mut chat = Chat::new(vec![provider.shared()], Box::new(chat_store));
        // `auth logout PROVIDER` and `/logout PROVIDER`: the default account.
        chat.logout(id).unwrap();
        // The account this Session selected.
        let selected = store.named(id, "b").unwrap();
        chat.select_account(id, "b", selected).unwrap();
        chat.logout(id).unwrap();
        // Bare `auth logout` and `/logout`: the active Provider's default account.
        store.change(id, Change::Use("c")).unwrap();
        assert!(matches!(chat.logout_active(), Ok(BareLogout::LoggedOut(_))));
        let requests = served(server);
        assert!(store.accounts(id).unwrap().is_empty());
        requests
    }

    #[test]
    fn each_logout_path_revokes_each_removed_claude_subscription_once() {
        let requests = logout_by_each_path(
            "logout-paths-revoke",
            ("anthropic", "Anthropic"),
            claude_at,
            claude_grant,
        );
        let tokens: Vec<_> = requests
            .into_iter()
            .map(|(head, body)| {
                assert!(head.starts_with("POST /v1/oauth/token/revoke HTTP/1.1\r\n"));
                assert!(!has_header(&head, "originator"), "{head}");
                body["token"].clone()
            })
            .collect();
        assert_eq!(tokens, ["refresh-d", "refresh-a", "refresh-b", "refresh-c"]);
    }

    #[test]
    fn each_logout_path_revokes_each_removed_chatgpt_subscription_once() {
        let requests = logout_by_each_path(
            "chatgpt-logout-paths",
            ("openai", "OpenAI"),
            codex_at,
            codex_grant,
        );
        let tokens: Vec<_> = requests
            .into_iter()
            .map(|(head, body)| {
                assert!(head.starts_with("POST /oauth/revoke HTTP/1.1\r\n"));
                body["token"].clone()
            })
            .collect();
        assert_eq!(tokens, ["refresh-d", "refresh-a", "refresh-b", "refresh-c"]);
    }

    #[test]
    fn revoke_warning_reflects_the_local_delete_result() {
        let failure = "The sign-in service did not revoke the sign-in (HTTP 500).";
        for (provider, grant) in [("anthropic", saved_claude()), ("openai", fake_codex())] {
            for selected in [false, true] {
                for (status, block_delete, expected) in [
                    ("200 OK", true, vec![]),
                    (
                        "500 Internal Server Error",
                        false,
                        vec![format!("{failure} {REMOVED}")],
                    ),
                    ("500 Internal Server Error", true, vec![failure.to_owned()]),
                ] {
                    let (_scratch, path, mut store) = scratch_store("revoke-delete");
                    save_account(&mut store, provider, "work", grant.clone());
                    let key = store.named(provider, "work").unwrap();
                    if block_delete {
                        // Keep the saved account readable but block profile::replace's write.
                        let temp = format!("credentials.json.{}.tmp", std::process::id());
                        std::fs::create_dir(path.with_file_name(temp)).unwrap();
                    }
                    let (issuer, server) = token_server(vec![(status, "private reply".into())]);
                    let mut chat = Revoking {
                        store,
                        revoking: revoking_at(issuer),
                    };
                    let result = if selected {
                        chat.remove_selected(provider, &key)
                    } else {
                        chat.remove(provider).map(|removed| assert!(removed))
                    };
                    assert_eq!(served(server).len(), 1);
                    if block_delete {
                        let error = result.unwrap_err();
                        assert_eq!(error, chat.store.remove(provider).unwrap_err());
                        assert!(!error.0.contains(REMOVED));
                        assert!(chat.store.named(provider, "work").is_ok());
                    } else {
                        result.unwrap();
                        assert!(chat.store.accounts(provider).unwrap().is_empty());
                    }
                    assert_eq!(revoke_notices(), expected, "{provider} selected={selected}");
                }
            }
        }
    }

    #[test]
    fn a_failed_chatgpt_revoke_in_the_chat_is_one_notice_after_silent_logouts_gave_none() {
        use crate::adapters::output::recording::Recording;
        use crate::application::chat::Chat;
        let (_scratch, path, mut store) = scratch_store("chatgpt-logout-notice");
        let reply = ("503 Service Unavailable", "{}".to_owned());
        let (issuer, server) = token_server(vec![reply]);
        let mut chat_store = Revoking {
            store: Protected::at(Some(path), Scrambling),
            revoking: revoking_at(issuer),
        };
        for (case, (provider, credential)) in silent_accounts().iter().enumerate() {
            store
                .change(provider, Change::Add("quiet", credential, false))
                .unwrap();
            assert_eq!(chat_store.remove(provider), Ok(true), "{case}");
        }
        assert!(revoke_notices().is_empty());
        save_account(&mut store, "openai", "work", fake_codex());
        let provider = Recording::new("openai", "OpenAI", &["fixture"], Some("fixture"));
        let mut chat = Chat::new(vec![provider.shared()], Box::new(chat_store));
        chat.logout("openai").unwrap();
        assert!(store.accounts("openai").unwrap().is_empty());
        // Another test's logout runs on another thread and reads the warnings
        // there: it must not take this one.
        let elsewhere = std::thread::spawn(revoke_notices).join().unwrap();
        assert!(elsewhere.is_empty(), "{elsewhere:?}");
        let notices = revoke_notices();
        assert_eq!(
            notices,
            [format!(
                "The sign-in service did not revoke the sign-in (HTTP 503). {REMOVED}"
            )]
        );
        assert_names_no_token(&notices[0]);
        assert!(revoke_notices().is_empty());
        assert_eq!(served(server).len(), 1);
    }

    #[test]
    fn chatgpt_logout_follows_no_redirect_with_the_token() {
        let (_scratch, _, mut store) = scratch_store("chatgpt-logout-redirect");
        save_account(&mut store, "openai", "work", fake_codex());
        let elsewhere = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let status: &'static str = Box::leak(
            format!(
                "307 Temporary Redirect\r\nLocation: http://127.0.0.1:{}/oauth/revoke",
                elsewhere.local_addr().unwrap().port()
            )
            .into_boxed_str(),
        );
        let (issuer, server) = token_server(vec![(status, "{}".into())]);
        let warning = logout_with(&[codex_at(issuer)], &mut store, "openai", "work")
            .unwrap()
            .unwrap();
        assert!(warning.ends_with(REMOVED), "{warning}");
        assert_names_no_token(&warning);
        assert_eq!(served(server).len(), 1);
        elsewhere.set_nonblocking(true).unwrap();
        let followed = elsewhere.accept().map(|_| ()).map_err(|error| error.kind());
        assert_eq!(followed, Err(std::io::ErrorKind::WouldBlock));
        assert!(store.accounts("openai").unwrap().is_empty());
    }

    #[test]
    fn chatgpt_logout_takes_every_status_from_200_to_299_as_a_done_revoke() {
        let (_scratch, _, mut store) = scratch_store("chatgpt-logout-done");
        for status in ["201 Created", "204 No Content", "299 Done"] {
            save_account(&mut store, "openai", "work", fake_codex());
            let (issuer, server) = token_server(vec![(status, String::new())]);
            let removed = logout_with(&[codex_at(issuer)], &mut store, "openai", "work");
            assert_eq!(removed, Ok(None), "{status}");
            assert_eq!(served(server).len(), 1, "{status}");
            assert!(store.accounts("openai").unwrap().is_empty(), "{status}");
        }
    }

    #[test]
    fn chatgpt_logout_keeps_the_account_saved_until_the_revoke_is_answered() {
        let (_scratch, path, mut store) = scratch_store("chatgpt-logout-order");
        save_account(&mut store, "openai", "work", fake_codex());
        let (saw, seen) = mpsc::channel();
        // The service looks at the store while its answer is still owed.
        let (issuer, server) = token_server_with(vec![("200 OK", "{}".into())], move || {
            let open = Protected::at(Some(path.clone()), Scrambling);
            let labels: Vec<_> = open
                .accounts("openai")
                .unwrap()
                .into_iter()
                .map(|account| account.label)
                .collect();
            saw.send(labels).unwrap();
        });
        let removed = logout_with(&[codex_at(issuer)], &mut store, "openai", "work");
        assert_eq!(removed, Ok(None));
        assert_eq!(seen.recv().unwrap(), ["work"]);
        assert_eq!(served(server).len(), 1);
        assert!(store.accounts("openai").unwrap().is_empty());
    }

    #[test]
    fn chatgpt_logout_takes_no_address_or_client_from_the_environment() {
        const CHILD: &str = "RYUZI_TEST_REVOKE_ISSUER";
        const STORE: &str = "RYUZI_TEST_REVOKE_STORE";
        const TEST: &str = "adapters::output::enrollment::tests::chatgpt_logout_takes_no_address_or_client_from_the_environment";
        if let Ok(issuer) = std::env::var(CHILD) {
            // This process holds the first-party client's overrides.
            let path = std::env::var_os(STORE).unwrap();
            let mut store = Protected::at(Some(path.into()), Scrambling);
            let built = registration("openai").unwrap();
            assert_eq!(built.issuer, "https://auth.openai.com");
            assert_eq!(built.client, CODEX_CLIENT);
            assert_eq!(built.revoke_path().as_deref(), Some("/oauth/revoke"));
            let removed = logout_with(&[codex_at(&issuer)], &mut store, "openai", "work");
            assert_eq!(removed, Ok(None));
            return;
        }

        let (_scratch, path, mut store) = scratch_store("chatgpt-logout-environment");
        save_account(&mut store, "openai", "work", fake_codex());
        let (issuer, server) = token_server(vec![("200 OK", "{}".into())]);
        let elsewhere = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let other = format!(
            "http://127.0.0.1:{}",
            elsewhere.local_addr().unwrap().port()
        );
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env(CHILD, issuer)
            .env(STORE, path)
            .env(
                "CODEX_REVOKE_TOKEN_URL_OVERRIDE",
                format!("{other}/elsewhere/revoke"),
            )
            .env(
                "CODEX_REFRESH_TOKEN_URL_OVERRIDE",
                format!("{other}/elsewhere/token"),
            )
            .env("CODEX_APP_SERVER_LOGIN_CLIENT_ID", "another-client")
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        // Judged before the server is joined: a logout that sent nothing
        // would leave it waiting.
        assert!(child.success());
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        let (head, body) = &requests[0];
        assert!(
            head.starts_with("POST /oauth/revoke HTTP/1.1\r\n"),
            "{head}"
        );
        assert_eq!(
            body,
            &json!({"token":"fake-old-refresh","token_type_hint":"refresh_token",
                "client_id":"app_EMoamEEZ73f0CkXaXp7hrann"})
        );
        elsewhere.set_nonblocking(true).unwrap();
        let asked = elsewhere.accept().map(|_| ()).map_err(|error| error.kind());
        assert_eq!(asked, Err(std::io::ErrorKind::WouldBlock));
        assert!(store.accounts("openai").unwrap().is_empty());
    }

    #[test]
    fn revoking_answers_combo_limits_as_the_store_it_wraps() {
        let (_scratch, path, store) = scratch_store("revoking-combo-limits");
        let wrapped = Revoking {
            store: Protected::at(Some(path), Scrambling),
            revoking: Vec::new(),
        };
        let (Some(direct), Some(forwarded)) = (store.combo_limits(), wrapped.combo_limits()) else {
            panic!("the wrapped store keeps Combo limits");
        };
        let mut first = Credential::api_key("synthetic-first");
        first.account_id = Some("first".into());
        first.revision = Some("rev".into());
        let mut second = first.clone();
        second.account_id = Some("second".into());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        forwarded.remember("openai", &first, None, now + 300);
        direct.remember("anthropic", &second, Some("alpha"), now + 300);
        for (provider, key, model) in [
            ("openai", &first, "alpha"),
            ("openai", &second, "alpha"),
            ("anthropic", &second, "alpha"),
            ("anthropic", &second, "beta"),
        ] {
            let saved = store.combo_limits().unwrap().blocked(provider, key, model);
            let through = wrapped
                .combo_limits()
                .unwrap()
                .blocked(provider, key, model);
            assert_eq!(saved, through, "{provider} {model}");
        }
        assert!(store
            .combo_limits()
            .unwrap()
            .blocked("openai", &first, "alpha"));
        assert!(wrapped
            .combo_limits()
            .unwrap()
            .blocked("anthropic", &second, "alpha"));
    }

    #[test]
    fn combo_invalid_grant_requires_a_definitive_refresh_error() {
        let invalid = json!({"error":"invalid_grant","error_description":"Revoked by owner"});
        assert!(
            matches!(exchange_error(400, &invalid, true), GrantError::Refused(400, reason) if reason.contains("Revoked by owner"))
        );
        for (status, data, refresh) in [
            (503, invalid.clone(), true),
            (400, invalid, false),
            (
                400,
                json!({"error":"temporarily_unavailable","error_description":"invalid_grant"}),
                true,
            ),
        ] {
            assert!(matches!(
                exchange_error(status, &data, refresh),
                GrantError::Invalid(_)
            ));
        }
    }

    #[test]
    fn a_refused_exchange_names_the_oauth_error() {
        assert_eq!(
            oauth_error(&json!({"error":"invalid_grant","error_description":"Bad Request"}))
                .as_deref(),
            Some("invalid_grant: Bad Request")
        );
        assert_eq!(
            oauth_error(&json!({"error":{"code":"unauthorized_client"}})).as_deref(),
            Some("unauthorized_client")
        );
        assert_eq!(
            oauth_error(&json!({"error":"access_denied\nforged"})).as_deref(),
            Some("access_deniedforged")
        );
        assert!(oauth_error(&json!({"ok":true})).is_none());
    }

    #[test]
    fn codex_deadline_includes_a_stalled_response_body() {
        use std::io::BufRead;
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let endpoint =
            Endpoint::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let (release, wait) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut reader = std::io::BufReader::new(&socket);
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut head).unwrap(), 0);
            }
            reader.read_exact(&mut [0; 2]).unwrap();
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n")
                .unwrap();
            wait.recv_timeout(Duration::from_secs(2)).unwrap();
        });
        let Ok(response) = http::post_with_timeout(
            &endpoint,
            "/oauth/token",
            &[],
            b"{}",
            Duration::from_millis(500),
            None,
        ) else {
            panic!("missing response head")
        };
        assert!(response.body().read_exact(&mut [0; 2]).is_err());
        release.send(()).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn codex_interrupt_stops_stalled_refresh_on_both_paths() {
        use crate::adapters::output::credentials::grant_failure;
        use crate::domain::turn::TurnError;
        use std::io::BufRead;

        for recovery in [false, true] {
            let (_scratch, path, mut store) = scratch_store("codex-stalled");
            let initial = Credential::oauth(fake_codex(), None).unwrap();
            store
                .change("openai", Change::Add("sample", &initial, false))
                .unwrap();
            let key = store.named("openai", "sample").unwrap();
            let key = key.with_access_token("fake-old-access".into());
            let original = std::fs::read(&path).unwrap();
            let stop = Interrupt::default();
            let escape = stop.clone();
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let issuer = format!("http://{}", listener.local_addr().unwrap());
            let (release, wait) = std::sync::mpsc::channel();
            let server = std::thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                let mut reader = std::io::BufReader::new(socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                }
                let len = head
                    .lines()
                    .find_map(|line| line.strip_prefix("Content-Length: "))
                    .unwrap()
                    .parse()
                    .unwrap();
                reader.read_exact(&mut vec![0; len]).unwrap();
                if recovery {
                    reader
                        .get_mut()
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{")
                        .unwrap();
                }
                escape.set();
                wait.recv_timeout(Duration::from_secs(2)).unwrap();
            });
            let cfg = Registration {
                issuer: &issuer,
                ..registration("openai").unwrap()
            };
            let rejected = recovery.then_some(&key);
            let result = store
                .oauth_key_with("openai", &key, rejected, &stop, |saved| {
                    refresh_for(&cfg, saved, recovery, &stop)
                })
                .map_err(|error| grant_failure(false, error));
            release.send(()).unwrap();
            server.join().unwrap();
            assert!(matches!(result, Err(TurnError::Interrupted)));
            assert!(std::fs::read(&path).unwrap() == original);
        }
    }

    #[test]
    fn codex_expiry_window_is_inclusive() {
        for (end, due) in [(999, true), (1299, true), (1300, true), (1301, false)] {
            let mut saved = json!({"expires_at":end});
            assert_eq!(codex_due(&saved, 1000), due);
            let payload = B64.encode(json!({"exp":end}).to_string());
            saved["access_token"] = json!(format!("fake.{payload}.fake"));
            saved["expires_at"] = json!(u64::MAX);
            assert_eq!(codex_due(&saved, 1000), due);
        }
        assert!(codex_due(&json!({}), 1000));
        for (claims, suffix, saved, due) in [
            (json!({"exp":1300.99}), "", json!(2000), true),
            (json!({"exp":1301.1}), "", json!(1), false),
            (json!({"exp":1}), ".extra", json!(2000), false),
            (json!({"exp":1}), ".", json!(2000), false),
            (json!({"exp":-1}), "", json!(2000), false),
            (json!({"exp":-0.5}), "", json!(2000), false),
            (json!({"exp":"1"}), "", json!(2000), false),
            (json!({}), "", json!(2000), false),
            (json!({"exp":null}), "", json!("bad"), true),
        ] {
            let payload = B64.encode(claims.to_string());
            let token = format!("fake.{payload}.fake{suffix}");
            let grant = json!({"access_token":token,"expires_at":saved});
            assert_eq!(codex_due(&grant, 1000), due, "{claims} {suffix}");
        }
    }

    #[cfg(windows)]
    #[cfg(test)]
    pub(in crate::adapters::output) fn codex_proactive(grant: &Value) -> Result<Value, GrantError> {
        let response = json!({"access_token":"synthetic-first","refresh_token":"first-rotation",
            "token_type":"Bearer","expires_in":3600});
        let (issuer, server) = token_server(vec![("200 OK", response.to_string())]);
        let cfg = Registration {
            issuer,
            ..registration("openai").unwrap()
        };
        let result = refresh_with(&cfg, grant);
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].1["refresh_reason"], "proactive_expiry");
        assert_eq!(requests[0].1["refresh_token"], grant["refresh_token"]);
        result
    }

    #[cfg(test)]
    pub(in crate::adapters::output) fn codex_rotation(
        grant: &Value,
        received: impl FnMut() + Send + 'static,
    ) -> Result<Value, GrantError> {
        let response = json!({"access_token":"synthetic-renewed","refresh_token":"fake-new-refresh",
            "token_type":"Bearer","expires_in":120});
        let (issuer, server) = token_server_with(vec![("200 OK", response.to_string())], received);
        let cfg = Registration {
            issuer,
            ..registration("openai").unwrap()
        };
        let result = refresh_for(&cfg, grant, true, &Interrupt::default());
        let requests = served(server);
        assert_eq!(requests.len(), 1);
        assert!(requests[0].0.starts_with("POST /oauth/token HTTP/1.1"));
        let expected = json!({"grant_type":"refresh_token","client_id":CODEX_CLIENT,
            "refresh_token":grant["refresh_token"],"refresh_reason":"unauthorized_recovery"});
        assert!(requests[0].1 == expected);
        result
    }

    fn fake_codex() -> Value {
        json!({"plan_provider":"openai","client_id":CODEX_CLIENT,"scope":CODEX_SCOPES,
            "expires_at":1,"access_token":"fake-old-access","refresh_token":"fake-old-refresh"})
    }

    #[test]
    fn codex_refusals_preserve_the_saved_grant() {
        use crate::adapters::output::credentials::grant_failure;
        use crate::domain::turn::TurnError;

        let (_scratch, path, mut store) = scratch_store("codex-refusals");
        let initial = Credential::oauth(fake_codex(), None).unwrap();
        store
            .change("openai", Change::Add("sample", &initial, false))
            .unwrap();
        let key = store.named("openai", "sample").unwrap();
        let original = std::fs::read(&path).unwrap();
        for (status, mut data, reason) in [
            (
                "400 Bad Request",
                json!({"error_code":"refresh_token_expired"}),
                Some("expired"),
            ),
            (
                "400 Bad Request",
                json!({"error":{"code":"Refresh_Token_Reused"}}),
                Some("already used"),
            ),
            (
                "401 Unauthorized",
                json!({"code":"refresh_token_invalidated"}),
                Some("revoked"),
            ),
            ("401 Unauthorized", json!({}), Some("refused")),
            (
                "400 Bad Request",
                json!({"error":"INVALID_GRANT"}),
                Some("invalid"),
            ),
            ("400 Bad Request", json!({"error":"other"}), None),
            (
                "403 Forbidden",
                json!({"error":"refresh_token_expired"}),
                None,
            ),
            (
                "429 Too Many Requests",
                json!({"error":"refresh_token_reused"}),
                None,
            ),
            (
                "500 Server Error",
                json!({"error":"refresh_token_invalidated"}),
                None,
            ),
            (
                "503 Unavailable",
                json!({"error":"temporarily_unavailable"}),
                None,
            ),
        ] {
            data["error_description"] = json!("fake-old-refresh\nfake-returned");
            data["access_token"] = json!("fake-returned");
            let (issuer, server) = token_server(vec![(status, data.to_string())]);
            let cfg = Registration {
                issuer,
                ..registration("openai").unwrap()
            };
            let stop = Interrupt::default();
            let result = store.oauth_key_with("openai", &key, None, &stop, |saved| {
                refresh_with(&cfg, saved)
            });
            let Err(error) = result else {
                panic!("unexpected success")
            };
            let requests = served(server);
            assert_eq!(requests.len(), 1);
            assert!(requests[0].1["refresh_reason"] == "proactive_expiry");
            assert!(std::fs::read(&path).unwrap() == original);
            let message = match (reason, grant_failure(true, error)) {
                (Some(reason), TurnError::Answered(answer)) => {
                    assert!(
                        answer.account_refused && answer.should_retry.as_deref() == Some("false")
                    );
                    assert!(answer.message.contains(reason));
                    assert!(answer.message.contains("OpenAI"));
                    let command =
                        "ryuzi auth login openai --account sample --method codex --replace";
                    assert!(answer.message.contains(command));
                    answer.message
                }
                (None, TurnError::Invalid(message)) => {
                    assert!(message.contains("Subscription authorization failed"));
                    message
                }
                _ => panic!("unexpected classification"),
            };
            assert!(message.contains(&format!("HTTP {}", &status[..3])));
            assert!(!message.contains("fake-") && !message.contains(char::is_control));
        }
    }

    #[test]
    fn codex_skips_blank_codes_and_prompts_once_outside_a_combo() {
        use crate::adapters::output::credentials::grant_failure;
        use crate::domain::turn::TurnError;

        let (_scratch, _, mut store) = scratch_store("codex-expired");
        let initial = Credential::oauth(fake_codex(), None).unwrap();
        store
            .change("openai", Change::Add("sample", &initial, false))
            .unwrap();
        let key = store.named("openai", "sample").unwrap();
        for body in [
            json!({"error":"","code":"refresh_token_expired"}),
            json!({"error":{"code":" \t"},"error_code":"refresh_token_expired","code":"other"}),
            json!({"error_code":" ","code":"refresh_token_expired"}),
        ] {
            let (issuer, server) = token_server(vec![("400 Bad Request", body.to_string())]);
            let cfg = Registration {
                issuer,
                ..registration("openai").unwrap()
            };
            let error = store
                .oauth_key_with("openai", &key, None, &Interrupt::default(), |saved| {
                    refresh_with(&cfg, saved)
                })
                .unwrap_err();
            assert_eq!(served(server).len(), 1);
            assert!(matches!(error, GrantError::Refused(400, _)));
            assert_eq!(
                grant_failure(false, error),
                TurnError::Invalid("OpenAI ChatGPT subscription sign-in expired (HTTP 400). Sign in again with ryuzi auth login openai --account sample --method codex --replace".into())
            );
        }
    }

    #[test]
    fn codex_refresh_cannot_change_the_saved_chatgpt_account() {
        let (_scratch, path, mut store) = scratch_store("codex-account-mismatch");
        let mut grant = fake_codex();
        grant["chatgpt_account_id"] = json!("acct-1");
        let initial = Credential::oauth(grant, None).unwrap();
        store
            .change("openai", Change::Add("sample", &initial, false))
            .unwrap();
        let key = store.named("openai", "sample").unwrap();
        let original = std::fs::read(&path).unwrap();
        let payload =
            B64.encode(br#"{"https://api.openai.com/auth":{"chatgpt_account_id":"acct-2"}}"#);
        let body = json!({"access_token":"new","refresh_token":"rotated","token_type":"Bearer",
            "expires_in":3600,"id_token":format!("x.{payload}.y")});
        let (issuer, server) = token_server(vec![("200 OK", body.to_string())]);
        let cfg = Registration {
            issuer,
            ..registration("openai").unwrap()
        };
        let error = store
            .oauth_key_with("openai", &key, None, &Interrupt::default(), |saved| {
                refresh_with(&cfg, saved)
            })
            .unwrap_err();
        assert_eq!(served(server).len(), 1);
        assert_eq!(error.message(), "Authorization changed during refresh.");
        assert!(std::fs::read(&path).unwrap() == original);
    }

    #[test]
    fn codex_legacy_forbidden_only_moves_a_combo_on() {
        use crate::adapters::output::credentials::grant_failure;
        use crate::domain::turn::TurnError;

        let (_scratch, path, mut store) = scratch_store("codex-forbidden");
        let initial = Credential::oauth(fake_codex(), None).unwrap();
        store
            .change("openai", Change::Add("sample", &initial, false))
            .unwrap();
        let key = store.named("openai", "sample").unwrap();
        let original = std::fs::read(&path).unwrap();
        for code in ["invalid_grant", "refresh_token_revoked", "grant_revoked"] {
            let data = json!({"error":code});
            assert!(CodexRefusal::classify(403, &data).is_none());
            for combo in [false, true] {
                let (issuer, server) = token_server(vec![("403 Forbidden", data.to_string())]);
                let cfg = Registration {
                    issuer,
                    ..registration("openai").unwrap()
                };
                let stop = Interrupt::default();
                let error = store
                    .oauth_key_with("openai", &key, None, &stop, |saved| {
                        refresh_with(&cfg, saved)
                    })
                    .unwrap_err();
                assert_eq!(served(server).len(), 1);
                assert!(std::fs::read(&path).unwrap() == original);
                match grant_failure(combo, error) {
                    TurnError::Answered(a) if combo => {
                        assert!(a.account_refused && a.status == 403);
                        assert_eq!(a.should_retry.as_deref(), Some("false"));
                    }
                    TurnError::Invalid(message) if !combo => {
                        assert!(message.contains("HTTP 403") && message.contains(code));
                        assert!(!message.contains("Sign in again"));
                    }
                    error => panic!("{error:?}"),
                }
            }
        }
    }

    #[test]
    fn codex_malformed_success_keeps_the_body_out_of_errors() {
        for body in [
            r#"{"secret-key":true,"scope":"secret-scope","access_token":"returned-token"}"#,
            r#"{"access_token":"returned-token""#,
        ] {
            let (issuer, server) = token_server(vec![("200 OK", body.into())]);
            let cfg = Registration {
                issuer,
                ..registration("openai").unwrap()
            };
            let error = refresh_with(&cfg, &fake_codex()).unwrap_err();
            assert_eq!(format!("{error:?}"), format!("Unanswered({INVALID:?})"));
            assert_eq!(error.message(), INVALID);
            assert_eq!(served(server).len(), 1);
        }
    }

    #[test]
    fn codex_exchange_and_refresh_only_show_safe_codes() {
        let echoes = r"fake-secret fake-verifier a/b c+ a%2fb%20c%2b a%2Fb+c%2B a\/b c+";
        for refresh in [false, true] {
            for (code, secret, allowed) in [
                ("invalid_scope", "a/b c+", true),
                ("Invalid_scope", "fake-secret", false),
                ("clean.CODE-3_ok", "a/b c+", false),
                (&"x".repeat(64), "fake-secret", false),
                (&"x".repeat(65), "fake-secret", false),
                ("", "fake-secret", false),
                ("two words", "fake-secret", false),
                ("non/standard", "fake-secret", false),
                ("fake-secret", "fake-secret", false),
                ("prefix_fake-secret", "fake-secret", false),
                ("secret", "fake-secret", false),
                ("fake-verifier", "fake-secret", false),
                ("returned-token", "fake-secret", false),
                ("FAKE-SECRET", "fake-secret", false),
                ("prefix_FAKE-SECRET", "fake-secret", false),
            ] {
                let fields = if refresh {
                    vec![("grant_type", "refresh_token"), ("refresh_token", secret)]
                } else {
                    vec![
                        ("grant_type", "authorization_code"),
                        ("code", secret),
                        ("code_verifier", "fake-verifier"),
                    ]
                };
                let response = json!({
                    "error":{"code":code,"message":echoes,"nested":{"value":echoes}},
                    "error_description":echoes,"message":echoes,"access_token":"returned-token",
                    "refresh_token":echoes,"id_token":echoes,"other":[{"echo":echoes}]
                });
                let body = response.to_string();
                let (issuer, server) = token_server(vec![("400 Bad Request", body)]);
                let cfg = Registration {
                    issuer,
                    ..registration("openai").unwrap()
                };
                let error = cfg.exchange(&fields, None, None).unwrap_err();
                let expected = authorization_error(400, allowed.then(|| code.into()));
                assert_eq!(format!("{error:?}"), format!("Invalid({expected:?})"));
                assert_eq!(error.message(), expected);
                assert_eq!(served(server).len(), 1);
            }
        }
    }

    #[test]
    fn codex_concurrent_recovery_rotates_once() {
        use std::net::TcpStream;
        const RENEWED: &str = "synthetic-renewed";
        const REPLACEMENT: &str = "fake-replacement";
        const CHILD: &str = "RYUZI_TEST_CODEX_BARRIER";
        const TEST: &str =
            "adapters::output::enrollment::tests::codex_concurrent_recovery_rotates_once";
        if let Ok(port) = std::env::var(CHILD) {
            let port: u16 = port.parse().unwrap();
            let mut ready = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let path = std::env::var_os("RYUZI_TEST_CODEX_STORE").unwrap();
            let mut store = Protected::at(Some(path.into()), Scrambling);
            let key = store.named("openai", "sample").unwrap();
            ready.write_all(&[1]).unwrap();
            let mut start = [0];
            ready.read_exact(&mut start).unwrap();
            let key = key.with_access_token("fake-old-access".into());
            let stop = Interrupt::default();
            let result = store.oauth_key_with("openai", &key, Some(&key), &stop, |_| {
                panic!("second exchange")
            });
            assert!(result.is_ok_and(|key| key.secret() == RENEWED));
            ready.write_all(&[1]).unwrap();

            // Replace the account during the next exchange.
            ready.read_exact(&mut start).unwrap();
            let mut replacement = fake_codex();
            replacement["access_token"] = json!(REPLACEMENT);
            let key = Credential::oauth(replacement, None).unwrap();
            store
                .change("openai", Change::Add("sample", &key, true))
                .unwrap();
            ready.write_all(&[1]).unwrap();
            return;
        }

        let (_scratch, path, mut store) = scratch_store("codex-race");
        let original = Credential::oauth(fake_codex(), None).unwrap();
        store
            .change("openai", Change::Add("sample", &original, false))
            .unwrap();
        let saved = store.named("openai", "sample").unwrap();
        let barrier = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env(CHILD, barrier.local_addr().unwrap().port().to_string())
            .env("RYUZI_TEST_CODEX_STORE", path)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let (mut ready, _) = barrier.accept().unwrap();
        ready.read_exact(&mut [0]).unwrap();
        let mut start = ready.try_clone().unwrap();
        let stop = Interrupt::default();
        let saved = saved.with_access_token("fake-old-access".into());
        let result = store.oauth_key_with("openai", &saved, Some(&saved), &stop, |grant| {
            // Both processes hold the old grant. Let the second try while the POST is in flight.
            codex_rotation(grant, move || start.write_all(&[1]).unwrap())
        });
        assert!(result.is_ok_and(|key| key.secret() == RENEWED));
        ready.read_exact(&mut [0]).unwrap();

        let rotated = store.named("openai", "sample").unwrap();
        let rotated = rotated.with_access_token(RENEWED.into());
        let result = store.oauth_key_with("openai", &rotated, Some(&rotated), &stop, |grant| {
            codex_rotation(grant, move || {
                ready.write_all(&[1]).unwrap();
                ready.read_exact(&mut [0]).unwrap();
            })
        });
        assert!(result.is_err());
        assert!(child.wait().unwrap().success());
        let current = store.named("openai", "sample").unwrap();
        assert!(current.authorization.as_deref().unwrap()["access_token"] == REPLACEMENT);
    }

    #[test]
    fn codex_grant_keeps_the_account_the_id_token_names() {
        let payload = B64.encode(br#"{"https://api.openai.com/auth":{"chatgpt_account_id":"acct-1","chatgpt_plan_type":"plus"}}"#);
        let cfg = registration("openai").unwrap();
        let grant = cfg
            .grant(
                &json!({"access_token":"a","refresh_token":"r","expires_in":1000,"token_type":"Bearer",
                    "scope":"openid profile email offline_access","id_token":format!("x.{payload}.y")}),
                None,
            )
            .unwrap();
        assert_eq!(grant["chatgpt_account_id"], "acct-1");
        assert_eq!(grant["plan"], "plus");
        // A refresh that omits the id_token keeps the saved account.
        let renewed = cfg
            .grant(
                &json!({"access_token":"a2","expires_in":1000,"token_type":"Bearer"}),
                Some(&grant),
            )
            .unwrap();
        assert_eq!(renewed["chatgpt_account_id"], "acct-1");
        assert_eq!(renewed["refresh_token"], "r");
    }

    /// Only a refused grant says that the sign-in is no longer good. Without a network, and while the
    /// sign-in service is at a limit of its own or fails, it may be; what the request ends with is
    /// the same as ever, and a Combo sees no difference (ADR 0101).
    #[test]
    fn only_a_refused_grant_rules_a_sign_in_out() {
        use crate::adapters::output::credentials::{grant_failure, sign_in_failure};
        use crate::domain::turn::TurnError;
        for provider in ["anthropic", "openai"] {
            let refresh = |issuer: &'static str| {
                let cfg = Registration {
                    issuer,
                    ..registration(provider).unwrap()
                };
                let mut saved = fake_codex();
                saved["plan_provider"] = json!(provider);
                saved["client_id"] = json!(cfg.client);
                saved["scope"] = json!(cfg.scopes);
                refresh_for(&cfg, &saved, false, &Interrupt::default()).unwrap_err()
            };
            let answers = [
                (None, false),
                (Some(("429 Too Many Requests", "slow_down")), false),
                (Some(("500 Server Error", "server_error")), false),
                (Some(("503 Unavailable", "temporarily_unavailable")), false),
                (Some(("400 Bad Request", "invalid_grant")), true),
            ];
            for (answer, for_good) in answers {
                let error = || match answer {
                    None => refresh("http://127.0.0.1:1"),
                    Some((status, code)) => {
                        let body = json!({"error": code}).to_string();
                        let (issuer, server) = token_server(vec![(status, body)]);
                        let error = refresh(issuer);
                        served(server);
                        error
                    }
                };
                let TurnError::SignIn {
                    refused,
                    error: told,
                } = sign_in_failure(false, error())
                else {
                    panic!("{provider} {answer:?}")
                };
                assert_eq!(refused, for_good, "{provider} {answer:?}");
                assert_eq!(*told, grant_failure(false, error()));
                assert!(matches!(*told, TurnError::Invalid(_)));
                assert_eq!(sign_in_failure(true, error()), grant_failure(true, error()));
            }
        }
    }
}
