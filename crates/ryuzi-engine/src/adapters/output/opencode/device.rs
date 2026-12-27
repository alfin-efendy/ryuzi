//! Console device authorization, renewal and session checks for Go.
use super::{catalog, identity, Credential, Interrupt, OpenCodeGo};
use crate::adapters::output::credentials::{Protect, Protected};
use crate::adapters::output::http::{self, Endpoint};
use crate::domain::turn::TurnError;
use serde_json::{json, Value};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use url::Url;

mod renewal;
pub use renewal::reconnect;
pub(in crate::adapters::output) use renewal::{current, RenewalError};

pub const RECONNECT: &str = "Reconnect OpenCode Console to continue. Use /connect.";
pub const SSO: &str = "Sign in with SSO again to use your OpenCode Console organization.";

const INVALID: &str = "Incomplete OpenCode account sign-in. Try again.";
const EXPIRED: &str = "The OpenCode device code expired. Sign in again.";
const NO_ORG: &str = "No matching OpenCode organization. Check your membership.";
/// No Go subscription or no permitted Model in the selected organization.
pub const NO_GO: &str =
    "No usable OpenCode Go grant for this organization. Check access and use /connect.";
const UNAVAILABLE: &str = "Could not reach OpenCode Console. Try again.";
const CANCELLED: &str = "OpenCode sign-in cancelled.";

trait Clock {
    fn now(&self) -> Duration;
    fn wait(&self, delay: Duration, stop: &Interrupt);
}

impl Clock for Instant {
    fn now(&self) -> Duration {
        self.elapsed()
    }
    fn wait(&self, delay: Duration, stop: &Interrupt) {
        if let Some(until) = Instant::now().checked_add(delay) {
            stop.sleep_until(until);
        } else {
            stop.set();
        }
    }
}

type Login = (Credential, Vec<catalog::go::Model>);

pub fn login(
    effort: &catalog::Effort,
    stop: &Interrupt,
    challenge: impl FnOnce(String, String),
) -> Result<Login, String> {
    authorize(effort, stop, &Instant::now(), challenge)
}

struct Console<'a> {
    endpoint: Endpoint,
    stop: &'a Interrupt,
    deadline: Option<(&'a dyn Clock, Duration)>,
}

impl<'a> Console<'a> {
    fn new(_effort: &catalog::Effort, stop: &'a Interrupt) -> Self {
        let endpoint = Endpoint::parse(identity::CONSOLE).unwrap();
        #[cfg(any(test, feature = "testing"))]
        let endpoint = match _effort.go_port() {
            Some(port) => Endpoint::parse(&format!("http://127.0.0.1:{port}/console")).unwrap(),
            None => endpoint,
        };
        Self {
            endpoint,
            stop,
            deadline: None,
        }
    }

    fn check(&self) -> Result<(), String> {
        if self.stop.is_set() {
            return Err(CANCELLED.into());
        }
        if self
            .deadline
            .is_some_and(|(clock, until)| clock.now() >= until)
        {
            return Err(EXPIRED.into());
        }
        Ok(())
    }

    fn request(
        &self,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<Value, String> {
        self.check()?;
        let response = http::discovery(&self.endpoint, path, headers, body, Some(self.stop))
            .map_err(|_| UNAVAILABLE)?;
        let status = response.status;
        let data = catalog::read_json(response).map_err(|_| INVALID)?;
        self.check()?;
        if (200..300).contains(&status)
            || (path == identity::DEVICE_TOKEN && status == 400 && data["error"].is_string())
        {
            Ok(data)
        } else {
            Err(INVALID.into())
        }
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.request(
            path,
            &identity::console_headers(None, None),
            Some(body.to_string().as_bytes()),
        )
    }

    fn get(&self, path: &str, token: &str) -> Result<Value, String> {
        let bearer = format!("Bearer {token}");
        self.request(path, &identity::console_headers(Some(&bearer), None), None)
    }
}

fn field<'a>(data: &'a Value, name: &str) -> Result<&'a str, &'static str> {
    data[name]
        .as_str()
        .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
        .ok_or(INVALID)
}

fn opaque<'a>(data: &'a Value, name: &str) -> Result<&'a str, &'static str> {
    let value = field(data, name)?;
    if !value.bytes().all(|c| c.is_ascii_graphic()) {
        return Err(INVALID);
    }
    Ok(value)
}

fn seconds(data: &Value, name: &str) -> Result<u64, &'static str> {
    data[name].as_u64().filter(|n| *n > 0).ok_or(INVALID)
}

/// OpenCode sorts organizations with `localeCompare`, the root collation: spaces and punctuation
/// come before digits and digits before letters. Accents and then letter case decide only between
/// otherwise equal text, unaccented and lowercase first.
fn collate(a: &str, b: &str) -> std::cmp::Ordering {
    let decomposed = |s: &str| -> Vec<char> {
        icu_normalizer::DecomposingNormalizerBorrowed::new_nfd()
            .normalize_iter(s.chars())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let class = |c: char| u8::from(c.is_numeric()) + 2 * u8::from(c.is_alphabetic());
    let base = |s: &[char]| -> Vec<(u8, char)> {
        s.iter()
            .filter(|c| !('\u{300}'..='\u{36f}').contains(*c))
            .map(|&c| (class(c), c))
            .collect()
    };
    let (x, y) = (decomposed(a), decomposed(b));
    base(&x)
        .cmp(&base(&y))
        .then_with(|| x.cmp(&y))
        .then_with(|| b.cmp(a))
}

fn authorize(
    effort: &catalog::Effort,
    stop: &Interrupt,
    clock: &dyn Clock,
    challenge: impl FnOnce(String, String),
) -> Result<Login, String> {
    let mut console = Console::new(effort, stop);
    let code = console.post(
        identity::DEVICE_CODE,
        &json!({
            "client_id":identity::CLIENT_ID, "supports_org_scope":true
        }),
    )?;
    let deadline = clock
        .now()
        .checked_add(Duration::from_secs(seconds(&code, "expires_in")?))
        .ok_or(INVALID)?;
    let mut delay = Duration::from_secs(seconds(&code, "interval")?);
    console.deadline = Some((clock, deadline));
    let device = opaque(&code, "device_code")?;
    let user = field(&code, "user_code")?;
    let base = Url::parse(&format!("{}/", identity::CONSOLE)).unwrap();
    let link = base
        .join(field(&code, "verification_uri_complete")?)
        .map_err(|_| INVALID)?;
    if link.scheme() != "https"
        || link.origin() != base.origin()
        || !link.username().is_empty()
        || link.password().is_some()
        || link.as_str().contains(device)
        || user.contains(device)
    {
        return Err(INVALID.into());
    }
    challenge(link.into(), user.into());
    let body = json!({"client_id":identity::CLIENT_ID,"device_code":device,
        "grant_type":"urn:ietf:params:oauth:grant-type:device_code"});
    let pair = loop {
        clock.wait(delay.min(deadline.saturating_sub(clock.now())), stop);
        let reply = console.post(identity::DEVICE_TOKEN, &body)?;
        match reply.get("error").map(Value::as_str) {
            Some(Some("authorization_pending")) => continue,
            Some(Some("slow_down")) => delay = delay.saturating_add(Duration::from_secs(5)),
            Some(Some("access_denied")) => return Err("OpenCode sign-in denied.".into()),
            Some(Some("expired_token")) => return Err(EXPIRED.into()),
            Some(_) => return Err(INVALID.into()),
            None => break reply,
        }
    };
    let expires_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| INVALID)?
        .as_secs()
        .checked_add(seconds(&pair, "expires_in")?)
        .ok_or(INVALID)?;
    let access = opaque(&pair, "access_token")?;
    let refresh = opaque(&pair, "refresh_token")?;
    let scoped = if pair["org_id"].is_null() {
        None
    } else {
        Some(opaque(&pair, "org_id")?)
    };
    let user = console.get(identity::USER, access)?;
    let id = field(&user, "id")?;
    field(&user, "email")?;
    let orgs = console.get(identity::ORGS, access)?;
    let (name, org) = organization(&orgs, scoped)?;
    let grant = json!({
        "plan_provider":OpenCodeGo::ID, "client_id":identity::CLIENT_ID,
        "access_token":access, "refresh_token":refresh, "expires_at":expires_at,
        "server":identity::CONSOLE, "user_id":id, "org_id":org, "org_name":name
    });
    let models = console
        .models(effort, &grant, Some(name))
        .map_err(ConfigError::message)?;
    Ok((Credential::oauth(grant, None).map_err(|_| INVALID)?, models))
}

fn organization<'a>(
    orgs: &'a Value,
    scoped: Option<&str>,
) -> Result<(&'a str, &'a str), &'static str> {
    let mut members = Vec::new();
    for org in orgs.as_array().ok_or(INVALID)? {
        members.push((field(org, "name")?, opaque(org, "id")?));
    }
    members
        .into_iter()
        .filter(|(_, id)| scoped.is_none_or(|target| target == *id))
        .min_by(|a, b| collate(a.0, b.0).then_with(|| collate(a.1, b.1)))
        .ok_or(NO_ORG)
}

pub(in crate::adapters::output) fn binding(grant: &Value) -> Result<&str, &'static str> {
    if grant["server"] != identity::CONSOLE
        || grant["plan_provider"] != OpenCodeGo::ID
        || grant["client_id"] != identity::CLIENT_ID
    {
        return Err(INVALID);
    }
    opaque(grant, "org_id")
}

/// Import only effective Model IDs and the names of matching organization headers.
pub(in crate::adapters::output) fn permitted<P: Protect>(
    store: &Protected<P>,
    effort: &catalog::Effort,
    key: &Credential,
    stop: &Interrupt,
) -> Result<Vec<catalog::go::Model>, String> {
    // Process-only test accounts have no saved label or protected store.
    #[cfg(any(test, feature = "testing"))]
    if key.account_label.is_none() && effort.go_port().is_some() {
        return reload(store, effort, key, stop);
    }
    let fresh = current(store, effort, key, stop).map_err(|e| e.message())?;
    reload(store, effort, &fresh, stop)
}

pub(super) fn reload<P: Protect>(
    store: &Protected<P>,
    effort: &catalog::Effort,
    key: &Credential,
    stop: &Interrupt,
) -> Result<Vec<catalog::go::Model>, String> {
    Console::new(effort, stop)
        .models(effort, key.authorization.as_deref().ok_or(INVALID)?, None)
        .map_err(|error| {
            effort.forget_go(key);
            error.for_account(store, effort, key)
        })
}

/// What a request on `key` fails with when the account cannot be used: outside a Combo it says
/// whether `why` is a refusal of the account or only no answer for now (ADR 0101).
pub(super) fn unusable(key: &Credential, why: &str, error: TurnError) -> TurnError {
    if key.combo {
        return error;
    }
    let refusals = [RECONNECT, SSO, NO_ORG, NO_GO];
    TurnError::SignIn {
        refused: refusals.iter().any(|refusal| why.starts_with(refusal)),
        error: Box::new(error),
    }
}

enum ConfigError {
    SignedOut,
    SsoRequired,
    Other(String),
}

impl From<String> for ConfigError {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl From<&str> for ConfigError {
    fn from(message: &str) -> Self {
        Self::Other(message.into())
    }
}

impl ConfigError {
    fn message(self) -> String {
        match self {
            Self::SignedOut => RECONNECT.into(),
            Self::SsoRequired => SSO.into(),
            Self::Other(why) => why,
        }
    }

    fn for_account<P: Protect>(
        self,
        store: &Protected<P>,
        effort: &catalog::Effort,
        key: &Credential,
    ) -> String {
        if matches!(self, Self::SignedOut) {
            // A late challenge must not sign out a new login or even a rotated pair.
            effort.forget_go(key);
            super::super::plan::forget_go(key);
            if store
                .update_authorization(OpenCodeGo::ID, key, |grant| {
                    grant.insert("reconnect_required".into(), json!(true));
                })
                .is_err()
            {
                return format!("{RECONNECT} Could not update the saved sign-in.");
            }
        }
        self.message()
    }
}

/// Explain a refused device request without repeating discovery or sending Session content.
pub(super) fn recheck(
    store: &Protected,
    effort: &catalog::Effort,
    key: &Credential,
    stop: &Interrupt,
) -> Option<String> {
    let grant = key.authorization.as_deref()?;
    let org = binding(grant).ok()?;
    let error = Console::new(effort, stop).config(key.secret(), org).err()?;
    match error {
        ConfigError::Other(_) => None,
        _ => Some(error.for_account(store, effort, key)),
    }
}

pub(super) fn grant_tag(grant: &Value) -> String {
    let fields = json!([grant["access_token"], grant["expires_at"], grant["org_id"]]);
    super::super::digest::sha256_hex(fields.to_string().as_bytes())
}

impl Console<'_> {
    fn config(&self, access: &str, org: &str) -> Result<Value, ConfigError> {
        self.check()?;
        let bearer = format!("Bearer {access}");
        let response = http::request_with_timeout(
            &self.endpoint,
            identity::CONFIG,
            &identity::console_headers(Some(&bearer), Some(org)),
            None,
            Duration::from_secs(5),
            Some(self.stop),
        )
        .map_err(|_| UNAVAILABLE)?;
        let status = response.status;
        if status == 404 {
            self.check()?;
            return Ok(json!({}));
        }
        let data = catalog::read_json(response).map_err(|_| INVALID)?;
        self.check()?;
        match status {
            200..=299 => Ok(data),
            401 if data["_tag"] == "Unauthorized" => Err(ConfigError::SignedOut),
            403 if data["_tag"] == "SsoRequired"
                && data["orgId"].is_string()
                && data["connectionId"].is_string() =>
            {
                Err(ConfigError::SsoRequired)
            }
            _ => Err(INVALID.into()),
        }
    }

    fn check_go(&self, access: &str, org: &str, login_name: Option<&str>) -> Result<(), String> {
        self.check()?;
        let bearer = format!("Bearer {access}");
        let response = http::discovery(
            &self.endpoint.origin(),
            identity::GO_WORKSPACE_USAGE,
            &identity::workspace_usage_headers(&bearer, org),
            None,
            Some(self.stop),
        );
        self.check()?;
        match (response.map_err(|_| UNAVAILABLE)?.status, login_name) {
            (200..=299, _) => Ok(()),
            (403, Some(name)) => Err(format!(
                r#"No OpenCode Go subscription in the "{name}" workspace. Approve the sign-in for the workspace that has Go, or connect with a key."#
            )),
            (403, None) => Err(NO_GO.into()),
            (401, Some(_)) => Err(INVALID.into()),
            _ => Err(UNAVAILABLE.into()),
        }
    }

    fn models(
        &self,
        effort: &catalog::Effort,
        grant: &Value,
        login_name: Option<&str>,
    ) -> Result<Vec<catalog::go::Model>, ConfigError> {
        let access = opaque(grant, "access_token")?;
        let org = binding(grant)?;
        self.check_go(access, org, login_name)?;
        let config = self.config(access, org)?;
        let rows = effort.discover_go(self.stop);
        self.check()?;
        let mut rows = rows?;
        let provider = &config["providers"][OpenCodeGo::ID];
        if let Some(models) = provider["models"].as_object() {
            rows.retain(|row| {
                models
                    .get(&row.id)
                    .is_none_or(|model| model["disabled"] != true)
            });
        }
        if rows.is_empty() {
            return Err(NO_GO.into());
        }
        let tag = grant_tag(grant);
        for row in &mut rows {
            row.grant_tag = Some(tag.clone());
            row.org_headers = identity::org_headers(provider, &row.id, org);
        }
        Ok(rows)
    }
}

#[cfg(test)]
mod tests;
