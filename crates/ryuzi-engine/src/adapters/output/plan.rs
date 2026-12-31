//! Subscription usage with a plan grant or a saved OpenCode Go personal key.
//! No discovery, refresh or retry here, especially after a potentially successful POST.
use super::{
    anthropic::identity as claude,
    history,
    http::{self, Endpoint},
    openai::identity::{self as openai, CONSUME, CREDITS},
    opencode::identity as opencode,
    profile,
};
use crate::application::{
    chat::Credential,
    combo::{QuotaSnapshot, QuotaWindow},
    retry::Interrupt,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

mod usage;
use usage::{read_snapshot, timestamp};
pub use usage::{render_account_usage, AccountUsage, ResetCredit};
#[cfg(any(test, feature = "testing"))]
pub mod tests;

const CACHE_ERROR: &str = "Cannot save subscription usage.";
const CHANGED: &str = "Missing or changed reset credit. Refresh usage and confirm again.";
const UNAVAILABLE: &str = "Subscription usage unavailable.";

fn now() -> u64 {
    #[cfg(feature = "testing")]
    if let Some(now) = std::env::var("RYUZI_TEST_PLAN_NOW")
        .ok()
        .and_then(|s| s.parse().ok())
    {
        return now;
    }
    super::process::unix_now()
}

fn digest(fields: Value) -> String {
    URL_SAFE_NO_PAD.encode(ring::digest::digest(
        &ring::digest::SHA256,
        fields.to_string().as_bytes(),
    ))
}

fn scope(provider: &str, key: &Credential) -> Option<String> {
    if provider == "opencode-go" && super::opencode::device::reconnect(key) {
        return None;
    }
    let account = key.account_id.as_deref().filter(|v| !v.is_empty())?;
    let revision = key.revision.as_deref().filter(|v| !v.is_empty())?;
    Some(cache_file(provider, account, revision))
}

fn cache_file(provider: &str, account: &str, revision: &str) -> String {
    format!("plan-{}.json", digest(json!([provider, account, revision])))
}

pub(super) fn forget_go(key: &Credential) {
    if let (Some(id), Some(revision)) = (key.account_id.as_deref(), key.revision.as_deref()) {
        forget_go_revision(id, revision);
    }
}

pub(super) fn forget_go_revision(account: &str, revision: &str) {
    if let Some(root) = profile::data_dir() {
        let _ = fs::remove_file(root.join(cache_file("opencode-go", account, revision)));
    }
}

/// Header observations share the usage cache. Cache failures never fail a reply.
/// `answered` is true for a successful (200) reply. `provider` is `openai` for a ChatGPT row,
/// whose windows show as Codex's, or `anthropic` for a Claude row, as `ryuzi usage` writes them.
pub(super) fn observe(
    provider: &str,
    key: &Credential,
    answered: bool,
    session: Option<Value>,
    weekly: Option<Value>,
) {
    if !answered && session.is_none() && weekly.is_none() {
        return;
    }
    let Some(file) = scope(provider, key) else {
        return;
    };
    let Some(root) = profile::data_dir() else {
        return;
    };
    observe_at(&root.join(file), provider, answered, session, weekly);
}

fn observe_at(
    path: &Path,
    provider: &str,
    answered: bool,
    session: Option<Value>,
    weekly: Option<Value>,
) {
    let codex = provider == "openai";
    let at = now();
    let _ = profile::update_object(path, |row| {
        // A redemption in flight owns the row until the usage endpoint answers again.
        if row.get("redeeming") == Some(&Value::Bool(true)) {
            return;
        }
        let full = |w: &Value| w["used"].as_f64().is_some_and(|used| used >= 100.0);
        if session.is_none() && weekly.is_none() {
            // The account just answered, so a claimed exhaustion no longer stands.
            let claimed = row.get("exhausted") == Some(&Value::Bool(true))
                || ["session", "weekly"]
                    .iter()
                    .any(|&k| row.get(k).is_some_and(full));
            if answered && row.get("codex") == Some(&Value::Bool(codex)) && claimed {
                row.remove("exhausted");
                for k in ["session", "weekly"] {
                    if row.get(k).is_some_and(full) {
                        row.insert(k.into(), Value::Null);
                    }
                }
            }
            return;
        }
        // Later replies must not renew a reset offer from the usage endpoint.
        if row.get("choices").is_some_and(Value::is_array) {
            let offered = row.get("at").cloned().unwrap_or_default();
            row.entry("choices_at").or_insert(offered);
        }
        row.remove(BEYOND);
        row.insert("at".into(), json!(at));
        row.insert("codex".into(), Value::Bool(codex));
        for (k, window) in [("session", session), ("weekly", weekly)] {
            // A successful reply with a full window used extra usage, or left
            // none of the plan. Keep its reset separately so the Combo still
            // sees an available account. A missing window says nothing about
            // that limit.
            if let Some(level) = &window {
                let field = format!("{k}_overage_until");
                if answered && full(level) {
                    row.insert(field, level["reset"].clone());
                } else {
                    row.remove(&field);
                }
            }
            // Once the account answered, a window that claims the limit, carried or saved, is
            // not current: an answer at the limit is served from extra usage.
            if answered && window.as_ref().or(row.get(k)).is_some_and(full) {
                row.insert(k.into(), Value::Null);
                continue;
            }
            match window {
                Some(window) => {
                    row.insert(k.into(), window);
                }
                // A window the reply did not carry stays as saved.
                None => {
                    row.entry(k).or_insert(Value::Null);
                }
            }
        }
        row.remove("stale");
        // Headers report individual windows, not an account-wide refusal.
        row.remove("exhausted");
    });
}

/// Until when the last reply said that the account goes on beyond its plan.
const BEYOND: &str = "beyond_plan_until";

/// Keeps a reply's own word that the account goes on beyond its plan until `until`, on extra usage.
pub(super) fn observe_beyond(provider: &str, key: &Credential, until: u64) {
    if let (Some(root), Some(file)) = (profile::data_dir(), scope(provider, key)) {
        observe_beyond_at(&root.join(file), until);
    }
}

fn observe_beyond_at(path: &Path, until: u64) {
    let _ = profile::update_object(path, |row| {
        if row.get("redeeming") != Some(&Value::Bool(true)) {
            row.insert(BEYOND.into(), json!(until));
        }
    });
}

/// Missing observations and expired resets do not establish overage.
pub(super) fn claude_overage(key: &Credential) -> bool {
    extra_usage("anthropic", key).is_some()
}

/// The window of the plan that is used up while the account goes on answering: the claim it goes by,
/// where that is known, and when it resets. Claude's and ChatGPT's replies tell it. And whether the
/// account is known to go on on extra usage that is billed, by a reply's own word or that of the
/// usage page: a full window alone may be the last of the plan.
pub(super) fn extra_usage(provider: &str, key: &Credential) -> Option<(&'static str, u64, bool)> {
    extra_usage_at(&profile::data_dir()?.join(scope(provider, key)?), provider)
}

fn extra_usage_at(path: &Path, provider: &str) -> Option<(&'static str, u64, bool)> {
    let row = usage::load(path).filter(|row| row["stale"] != true)?;
    let ahead = |field: &str| row[field].as_u64().filter(|reset| *reset > now());
    let beyond = ahead(BEYOND);
    let windows = [
        ("session_overage_until", "five_hour"),
        ("weekly_overage_until", "seven_day"),
    ];
    let full = windows.iter().filter_map(|(field, claim)| {
        let reset = ahead(field)?;
        // ChatGPT's windows have the length of its plan.
        let claim = if provider == "anthropic" { claim } else { &"" };
        Some((*claim, reset))
    });
    let full = full.max_by_key(|(_, reset)| *reset);
    let (claim, reset) = full.or(beyond.map(|reset| ("", reset)))?;
    let on = row["extra_usage"] == true || row["credits"]["has_credits"] == true;
    Some((claim, reset, on || beyond.is_some()))
}

pub fn snapshot(provider: &str, key: &Credential) -> Option<QuotaSnapshot> {
    read_snapshot(&profile::data_dir()?.join(scope(provider, key)?))
}

/// When the levels last read for the account were read, in seconds since the Unix epoch.
pub(super) fn read_at(provider: &str, key: &Credential) -> Option<u64> {
    usage::load(&profile::data_dir()?.join(scope(provider, key)?))?["at"].as_u64()
}

pub fn cached(account: AccountUsage, key: &Credential) -> Option<AccountUsage> {
    let path = profile::data_dir()?.join(scope(&account.provider, key)?);
    Some(account.with_row(&usage::load(&path)?))
}

pub fn snapshot_for(provider: &str, key: &Credential, model: &str) -> Option<QuotaSnapshot> {
    if provider != "antigravity" {
        return snapshot(provider, key);
    }
    read_antigravity_snapshot(&profile::data_dir()?.join(scope(provider, key)?), model)
}

pub(crate) fn read_antigravity_snapshot(path: &Path, model: &str) -> Option<QuotaSnapshot> {
    let row = usage::load(path)?;
    let group = row["groups"].as_object().and_then(|groups| {
        let mut matches = groups.iter().filter(|(name, _)| covers(name, model));
        let (_, group) = matches.next()?;
        matches.next().is_none().then_some(group)
    });
    let Some(group) = group else {
        return read_snapshot(path);
    };

    let now = now();
    let reading = |key: &str| {
        let window = &group[key];
        let used = window["used"]
            .as_f64()
            .filter(|p| (0.0..=100.0).contains(p))?;
        let reset = timestamp(&window["reset"]);
        if reset.is_some_and(|t| t <= now) {
            return None;
        }
        Some(QuotaWindow {
            remaining: Some((100.0 - used) / 100.0),
            reset_at: reset.and_then(|t| UNIX_EPOCH.checked_add(Duration::from_secs(t))),
            saturated: used >= 90.0,
        })
    };
    let session = reading("session");
    let weekly = reading("weekly");
    let mut overall = [session, weekly]
        .into_iter()
        .flatten()
        .min_by(|a, b| {
            a.remaining
                .partial_cmp(&b.remaining)
                .unwrap()
                .then_with(|| b.reset_at.cmp(&a.reset_at))
        })
        .unwrap_or_default();
    // Both exhausted windows must reset before requests can resume.
    if let (Some(a), Some(b)) = (session, weekly) {
        if a.remaining == Some(0.0) && b.remaining == Some(0.0) {
            overall.reset_at = a.reset_at.zip(b.reset_at).map(|(x, y)| x.max(y));
        }
    }
    Some(QuotaSnapshot {
        session,
        weekly,
        overall,
        exhausted: overall.remaining == Some(0.0),
        stale: !usage::fresh(&row),
        ..Default::default()
    })
}

fn covers(name: &str, model: &str) -> bool {
    let family = model.split('-').next().unwrap_or_default().to_lowercase();
    !family.is_empty()
        && name
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == family)
}

fn body(account: &AccountUsage) -> String {
    render_account_usage(account, true)[1..].join("\n") + "\n"
}

pub fn fetch(
    account: AccountUsage,
    key: &Credential,
    stop: &Interrupt,
) -> Result<AccountUsage, String> {
    let mut client = Client::new(
        &account.provider,
        key,
        profile::data_dir().ok_or(CACHE_ERROR)?,
    )?;
    client.interrupt = stop.clone();
    if account.provider != "antigravity" {
        return client.quota(account);
    }
    let _guard = client.lock()?;
    let result = super::antigravity::project_for(key, stop)
        .and_then(|project| super::antigravity::quota_report(key.secret(), &project, stop));
    if stop.is_set() {
        return Err("Cancelled.".into());
    }
    let windows = match result {
        Ok(result) => result,
        Err(error) => return Err(client.stale(error)?),
    };
    finish_antigravity_quota(&client, account, &windows)
}

fn finish_antigravity_quota(
    client: &Client,
    account: AccountUsage,
    windows: &super::antigravity::AntigravityWindows,
) -> Result<AccountUsage, String> {
    let previous = usage::load(&client.path);
    let (mut snapshot, stale_summary) = antigravity_snapshot(previous.as_ref(), windows);
    client.save(&snapshot)?;
    // Combo retains absent groups. A successful report shows the groups in this answer.
    if !stale_summary && snapshot["stale"] == true {
        snapshot = antigravity_snapshot(None, windows).0;
    }
    Ok(account.with_row(&snapshot))
}

fn antigravity_snapshot(
    previous: Option<&Value>,
    windows: &super::antigravity::AntigravityWindows,
) -> (Value, bool) {
    let reading = |(fraction, reset): &(f64, Option<String>)| {
        json!({
            "used": super::antigravity::used_percent(*fraction),
            "reset": reset.as_deref().and_then(|r| timestamp(&json!(r))),
        })
    };
    let window = |found: &Option<_>, last: &Value, stale: &mut bool| match found {
        Some(value) => reading(value),
        None if last["used"].is_number() => {
            *stale = true;
            last.clone()
        }
        None => Value::Null,
    };
    let previous = previous.unwrap_or(&Value::Null);
    // Only carried summary windows add the stale notice to the usage report.
    let mut stale_summary = false;
    let session = window(&windows.session, &previous["session"], &mut stale_summary);
    let weekly = window(&windows.weekly, &previous["weekly"], &mut stale_summary);
    let mut stale = stale_summary;
    let mut groups = std::collections::BTreeMap::new();
    for (name, group) in &windows.groups {
        let last = &previous["groups"][name];
        let value = json!({
            "label": windows.names.get(name),
            "session": window(&group.session, &last["session"], &mut stale),
            "weekly": window(&group.weekly, &last["weekly"], &mut stale),
        });
        groups.insert(name, value);
    }
    let mut names = windows.names.clone();
    if let Some(last) = previous["groups"].as_object() {
        for (name, value) in last {
            if !groups.contains_key(name) && value.is_object() {
                names.insert(
                    name.clone(),
                    value["label"].as_str().unwrap_or(name).to_owned(),
                );
                groups.insert(name, value.clone());
                stale = true;
            }
        }
    }
    let exhausted = [&session, &weekly]
        .iter()
        .any(|w| w["used"].as_f64().is_some_and(|used| used >= 100.0));
    let mut snapshot = json!({
        "at": now(),
        "antigravity": true,
        "groups": groups,
        "stale": stale,
        "codex": false,
        "session": session,
        "weekly": weekly,
        "exhausted": exhausted,
    });
    for (model, value) in &windows.models {
        if !names
            .iter()
            .any(|(key, name)| covers(name, model) || covers(key, model))
        {
            snapshot["models"][model] = reading(value);
        }
    }
    (snapshot, stale_summary)
}

pub fn redeem(key: &Credential, confirmation: &str, include_usage: bool) -> Result<String, String> {
    Client::new("openai", key, profile::data_dir().ok_or(CACHE_ERROR)?)?
        .redeem(confirmation, include_usage)
}

#[cfg(test)]
pub(super) fn exercise_anthropic(endpoint: Endpoint) {
    let client = Client {
        interrupt: Interrupt::default(),
        endpoint,
        path: PathBuf::from("synthetic-usage"),
        bearer: "Bearer synthetic".into(),
        codex: false,
        account: None,
    };
    client.claude_usage().unwrap();
}

/// The held lock of a subscription operation. It is released by hand: a process that another
/// thread starts holds the open file until it runs its program, so closing the file alone would
/// leave the lock held that long.
struct Pending(fs::File);

impl Drop for Pending {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

struct Client {
    interrupt: Interrupt,
    endpoint: Endpoint,
    path: PathBuf,
    bearer: String,
    codex: bool,
    // ChatGPT account ID or the validated organization of an OpenCode grant.
    account: Option<String>,
}

#[cfg(test)]
pub(super) fn codex_test_usage(base: &str, key: &Credential) {
    let mut client = Client::new("openai", key, PathBuf::new()).unwrap();
    client.endpoint = Endpoint::parse(base).unwrap();
    client.request(openai::USAGE, None);
    client.request(CREDITS, None);
    client.request(CONSUME, Some(json!({})));
}

impl Client {
    fn new(provider: &str, key: &Credential, root: PathBuf) -> Result<Self, String> {
        let origin = match provider {
            "opencode-go" => &opencode::go_usage_origin(),
            "openai" => openai::PLAN_BASE,
            "anthropic" => claude::DEFAULT_BASE_URL,
            "antigravity" => super::antigravity::identity::BASE_URL,
            _ => return Err("Subscription quota unsupported.".into()),
        };
        if key.secret().is_empty() || !key.secret().bytes().all(|b| b.is_ascii_graphic()) {
            return Err("Missing subscription access.".into());
        }
        let account = match (provider, key.authorization.as_deref()) {
            ("opencode-go", Some(grant)) => Some(super::opencode::device::binding(grant)?),
            ("openai", Some(grant)) => grant["chatgpt_account_id"].as_str(),
            _ => None,
        };
        Ok(Self {
            interrupt: Interrupt::default(),
            endpoint: Endpoint::parse(origin).unwrap(),
            path: root.join(scope(provider, key).ok_or("Missing account revision.")?),
            bearer: format!("Bearer {}", key.secret()),
            codex: provider == "openai",
            account: account.map(str::to_owned),
        })
    }

    fn request_status(&self, path: &str, body: Option<Value>, beta: bool) -> Option<(u16, Value)> {
        let client;
        let headers = if self.codex {
            client = openai::CodexClient::new();
            client.usage_headers(&self.bearer, self.account.as_deref(), body.is_some())
        } else {
            let mut headers = claude::usage_headers(&self.bearer, beta);
            if body.is_some() {
                headers.push(("Content-Type", "application/json"));
            }
            headers
        };
        let response = if let Some(body) = body {
            http::post(
                &self.endpoint,
                path,
                &headers,
                body.to_string().as_bytes(),
                &self.interrupt,
            )
            .ok()?
        } else {
            http::discovery(&self.endpoint, path, &headers, None, Some(&self.interrupt)).ok()?
        };
        let status = response.status;
        Some((status, Self::response_json(response)?))
    }

    fn response_json(response: http::Response) -> Option<Value> {
        let mut bytes = Vec::new();
        response
            .body()
            .take(1_048_577)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > 1_048_576 {
            return None;
        }
        let data: Value = serde_json::from_slice(&bytes).ok()?;
        if !data.is_object() {
            return None;
        }
        Some(data)
    }

    fn request(&self, path: &str, body: Option<Value>) -> Option<Value> {
        let (status, data) = self.request_status(path, body, true)?;
        match status {
            200..=299 => Some(data),
            400 | 402 | 403 | 409 | 422
                if path == CONSUME
                    && matches!(
                        data["code"].as_str(),
                        Some("no_credit" | "already_redeemed" | "nothing_to_reset")
                    ) =>
            {
                Some(data)
            }
            _ => None,
        }
    }

    fn claude_usage(&self) -> Option<Value> {
        const TTL: std::time::Duration = std::time::Duration::from_secs(5 * 60);
        const COOLDOWN: std::time::Duration = std::time::Duration::from_secs(3 * 60);
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        type Cache = HashMap<String, (std::time::Instant, Value)>;
        type Cooldowns = HashMap<String, std::time::Instant>;
        static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
        static COOLDOWNS: OnceLock<Mutex<Cooldowns>> = OnceLock::new();
        let key = self.path.to_string_lossy().into_owned();
        if let Ok(guard) = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock() {
            if let Some((at, data)) = guard.get(&key) {
                if at.elapsed() < TTL {
                    return Some(data.clone());
                }
            }
        }
        let now = std::time::Instant::now();
        let cooling = COOLDOWNS
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .ok()
            .and_then(|guard| guard.get(&key).copied())
            .is_some_and(|until| now < until);
        if !cooling {
            if let Some((status, data)) = self.request_status(claude::USAGE, None, true) {
                if status == 200 && data.get("error").is_none() {
                    if let Ok(mut guard) = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock() {
                        guard.insert(key.clone(), (std::time::Instant::now(), data.clone()));
                    }
                    if let Ok(mut guard) =
                        COOLDOWNS.get_or_init(|| Mutex::new(HashMap::new())).lock()
                    {
                        guard.remove(&key);
                    }
                    return Some(data);
                }
                if status == 429 {
                    if let Ok(mut guard) =
                        COOLDOWNS.get_or_init(|| Mutex::new(HashMap::new())).lock()
                    {
                        guard.insert(key.clone(), std::time::Instant::now() + COOLDOWN);
                    }
                }
            }
        }
        let data = self.claude_legacy_usage()?;
        if let Ok(mut guard) = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock() {
            guard.insert(key, (std::time::Instant::now(), data.clone()));
        }
        Some(data)
    }

    fn claude_legacy_usage(&self) -> Option<Value> {
        let (status, settings) = self.request_status(claude::SETTINGS, None, false)?;
        if !(200..=299).contains(&status) {
            return None;
        }
        let organization = settings["organization_id"].as_str()?.trim();
        if organization.is_empty()
            || !organization
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        {
            return None;
        }
        let path = claude::organization_usage(organization);
        let (status, mut usage) = self.request_status(&path, None, false)?;
        if !(200..=299).contains(&status) || !usage.is_object() {
            return None;
        }
        if usage.get("plan").is_none() {
            if let Some(plan) = settings.get("plan") {
                usage["plan"] = plan.clone();
            }
        }
        Some(usage)
    }

    // A separate OS lock spans the network operation, including the follow-up read.
    fn lock(&self) -> Result<Pending, String> {
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.path.with_extension("pending"))
            .map_err(|_| CACHE_ERROR)?;
        lock.try_lock()
            .map_err(|_| "Subscription operation already pending.")?;
        Ok(Pending(lock))
    }

    fn save(&self, row: &Value) -> Result<(), String> {
        profile::update_object(&self.path, |cache| {
            cache.clone_from(row.as_object().unwrap())
        })
        .map_err(|_| CACHE_ERROR)?;
        Ok(())
    }

    fn quota(&self, account: AccountUsage) -> Result<AccountUsage, String> {
        let _guard = self.lock()?;
        if account.provider == "opencode-go" {
            return self.go_usage(account);
        }
        self.refresh(account, true)
    }

    fn go_usage(&self, account: AccountUsage) -> Result<AccountUsage, String> {
        let (path, headers) = opencode::go_usage_request(&self.bearer, self.account.as_deref());
        let Ok(response) =
            http::discovery(&self.endpoint, path, &headers, None, Some(&self.interrupt))
        else {
            return Err(self.stale(UNAVAILABLE.into())?);
        };
        let status = response.status;
        if matches!(status, 401 | 403) {
            // A refusal must replace even the reading already on screen.
            let mut cleared = Ok(());
            if let Err(error) = fs::remove_file(&self.path) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    cleared = self.save(&json!({}));
                }
            }
            let mut reason =
                super::opencode::go_refusal(response, false, self.account.is_some()).message;
            if let Err(error) = cleared {
                reason += &format!(" {error}");
            }
            return Ok(account.refused(reason));
        }
        if status == 429 {
            self.stale(UNAVAILABLE.into())?;
            let reason =
                super::opencode::go_refusal(response, false, self.account.is_some()).message;
            let row = usage::load(&self.path).unwrap_or_default();
            return Ok(account.with_row(&row).refused(reason));
        }
        let data = Self::response_json(response).unwrap_or_default();
        let Some(row) = usage::parse_go(&data).filter(|_| status == 200) else {
            return Err(self.stale(UNAVAILABLE.into())?);
        };
        if self.interrupt.is_set() {
            return Err("Cancelled.".into());
        }
        self.save(&row)?;
        Ok(account.with_row(&row))
    }

    fn stale(&self, error: String) -> Result<String, String> {
        if self.interrupt.is_set() {
            return Ok("Cancelled.".into());
        }
        if let Some(mut previous) = usage::load(&self.path) {
            previous["stale"] = json!(true);
            previous["choices"] = Value::Null;
            self.save(&previous)?;
        }
        Ok(error)
    }

    fn refresh(&self, mut account: AccountUsage, offer: bool) -> Result<AccountUsage, String> {
        let data = if self.codex {
            let Some(data) = self
                .request(openai::USAGE, None)
                .filter(|value| value.get("error").is_none())
            else {
                return Err(self.stale(UNAVAILABLE.to_owned())?);
            };
            data
        } else {
            let Some(data) = self.claude_usage() else {
                return Err(self.stale(UNAVAILABLE.to_owned())?);
            };
            data
        };
        let mut row = usage::parse(&data, self.codex);
        if self.codex {
            let details = self.request(CREDITS, None).unwrap_or_default();
            let summary = count(&data["rate_limit_reset_credits"]);
            let available = count(&details);
            row["credit_count"] = json!(available.or(summary));
            let nonce = history::new_session_id();
            let mut choices = Vec::new();
            if let Some(items) = details["credits"].as_array() {
                for item in items {
                    if offer && summary != Some(0) && eligible(&details, item) {
                        let choice = self.token(&nonce, item);
                        choices.push(choice.clone());
                        account.choices.push(ResetCredit {
                            choice,
                            granted: timestamp(&item["granted_at"]),
                            expires: timestamp(&item["expires_at"]),
                        });
                    }
                }
            }
            row["nonce"] = json!(nonce);
            row["choices"] = json!(choices);
        }
        if self.interrupt.is_set() {
            return Err("Cancelled.".into());
        }
        self.save(&row)?;
        Ok(account.with_row(&row))
    }

    fn token(&self, nonce: &str, item: &Value) -> String {
        digest(json!([
            self.path.file_name().and_then(|s| s.to_str()),
            nonce,
            item["id"],
            item["reset_type"],
            item["granted_at"],
            item["expires_at"],
            item["title"],
            item["description"]
        ]))
    }

    fn redeem(&self, choice: &str, include_usage: bool) -> Result<String, String> {
        if !self.codex || choice.is_empty() {
            return Err(CHANGED.into());
        }
        let _guard = self.lock()?;
        let mut row = usage::load(&self.path).ok_or(CHANGED)?;
        if !usage::fresh(&row)
            || row.get("choices_at").is_some_and(|at| !usage::recent(at))
            || !row["choices"]
                .as_array()
                .is_some_and(|list| list.iter().any(|v| v == choice))
        {
            return Err(CHANGED.into());
        }
        // Burn this offer before any network I/O. A crash or ambiguous response cannot replay it.
        row["choices"] = Value::Null;
        self.save(&row)?;
        let nonce = row["nonce"].as_str().ok_or(CHANGED)?;
        let details = self
            .request(CREDITS, None)
            .ok_or("Cannot verify reset credit.")?;
        let credit = details["credits"]
            .as_array()
            .ok_or(CHANGED)?
            .iter()
            .find(|item| self.token(nonce, item) == choice && eligible(&details, item))
            .ok_or(CHANGED)?;
        // Replies sent before the reset leave this row alone until usage is read again.
        row["stale"] = json!(true);
        row["redeeming"] = json!(true);
        self.save(&row)?;
        let result = self.request(
            CONSUME,
            Some(json!({"credit_id":credit["id"],"redeem_request_id":history::new_session_id()})),
        );
        let account = AccountUsage::new("openai", "", false);
        // The panel starts its own read for new choices after a redemption.
        let refreshed = self.refresh(account.clone(), false);
        let report = if include_usage {
            let rows = match refreshed {
                Ok(updated) => body(&updated),
                Err(error) => {
                    usage::load(&self.path).map_or(error, |row| body(&account.with_row(&row)))
                }
            };
            format!("\n{rows}")
        } else {
            String::new()
        };
        let message = match result.as_ref().and_then(|v| v["code"].as_str()) {
            Some("reset") => "Reset credit applied.",
            Some("already_redeemed") => "Reset credit already redeemed.",
            Some("no_credit") => "No reset credits available.",
            Some("nothing_to_reset") => "Nothing to reset.",
            _ => {
                return Err(format!(
                    "Redemption uncertain. Check usage before confirming again.{report}"
                ))
            }
        };
        Ok(format!("{message}{report}"))
    }
}

/// OpenCode's wait: `retry-after-ms`, else `Retry-After` in seconds or as an HTTP date. A finite
/// number is rounded up and kept between zero and JavaScript's largest exact integer
/// (OpenCode 2.5.1 `packages/ai/src/route/executor.ts` L56–69).
pub(super) fn go_wait(response: &http::Response) -> Option<u64> {
    let millis = |text: &str, scale: f64| {
        let number = text.trim().parse::<f64>().ok().filter(|n| n.is_finite())?;
        Some((number * scale).ceil().clamp(0.0, 9_007_199_254_740_991.0) as u64)
    };
    if let Some(ms) = response
        .header("retry-after-ms")
        .and_then(|s| millis(s, 1.0))
    {
        return Some(ms);
    }
    let after = response.header("retry-after")?;
    if let Some(ms) = millis(after, 1000.0) {
        return Some(ms);
    }
    let date =
        time::OffsetDateTime::parse(after, &time::format_description::well_known::Rfc2822).ok()?;
    let until: u64 = date.unix_timestamp().try_into().ok()?;
    until.saturating_sub(now()).checked_mul(1000)
}

fn count(data: &Value) -> Option<u64> {
    data["available_count"]
        .as_u64()
        .or_else(|| data["availableCount"].as_u64())
}

fn eligible(data: &Value, item: &Value) -> bool {
    count(data).is_some_and(|n| n > 0)
        && item["status"] == "available"
        && item["reset_type"] == "codex_rate_limits"
        && item["id"]
            .as_str()
            .is_some_and(|id| !id.trim().is_empty() && !id.chars().any(char::is_control))
        && (item["expires_at"].is_null()
            || timestamp(&item["expires_at"]).is_some_and(|t| t > now()))
        && data["credits"].as_array().is_some_and(|items| {
            items
                .iter()
                .filter(|other| other["id"] == item["id"])
                .count()
                == 1
        })
}
