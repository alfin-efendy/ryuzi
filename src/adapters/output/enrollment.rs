//! Public-client PKCE grants for Ryuzi's registered subscription integrations.
//! Registration metadata belongs to the build. A Workspace cannot choose a client,
//! expand scopes, redirect callbacks, or change the destination of a token.
use super::{
    http::{self, Endpoint},
    loopback,
};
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
    time::{SystemTime, UNIX_EPOCH},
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
const CLAUDE_CLIENT: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const CLAUDE_SCOPES: &str =
    "org:create_api_key user:profile user:inference user:sessions:claude_code user:mcp_servers";
const CODEX_CLIENT: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const CODEX_SCOPES: &str = "openid profile email offline_access";
const ANTIGRAVITY_CLIENT: &str =
    "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com";
const ANTIGRAVITY_SECRET: &str = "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";
const ANTIGRAVITY_SCOPES: &str = "https://www.googleapis.com/auth/cloud-platform https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile https://www.googleapis.com/auth/cclog https://www.googleapis.com/auth/experimentsandconfigs";

fn registration(provider: &str) -> Result<Registration<'_>, String> {
    let (id, secret, scope, authorize, issuer, path, port, callback) = match provider {
        "anthropic" => (
            CLAUDE_CLIENT,
            "",
            CLAUDE_SCOPES,
            "https://claude.ai/oauth/authorize",
            "https://api.anthropic.com",
            "/v1/oauth/token",
            0,
            "callback",
        ),
        "openai" => (
            CODEX_CLIENT,
            "",
            CODEX_SCOPES,
            "https://auth.openai.com/oauth/authorize",
            "https://auth.openai.com",
            "/oauth/token",
            1455,
            "auth/callback",
        ),
        "antigravity" => (
            ANTIGRAVITY_CLIENT,
            ANTIGRAVITY_SECRET,
            ANTIGRAVITY_SCOPES,
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://oauth2.googleapis.com",
            "/token",
            0,
            "",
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

fn field<'a>(data: &'a Value, name: &str) -> Result<&'a str, String> {
    data[name]
        .as_str()
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(|| INVALID.into())
}

/// The OAuth error code and description, bounded and stripped of control
/// characters. A failed refresh can then name `invalid_grant` or
/// `unauthorized_client` instead of only an HTTP status.
fn oauth_error(data: &Value) -> Option<String> {
    let code = data["error"]
        .as_str()
        .or_else(|| data["error"]["code"].as_str())
        .or_else(|| data["error_code"].as_str())?;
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
            vec!["user:inference"]
        } else if self.provider == "antigravity" {
            vec!["https://www.googleapis.com/auth/cloud-platform"]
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
    ) -> Result<Value, String> {
        let endpoint = Endpoint::parse(self.issuer).ok_or(INVALID)?;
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
        let agent = match self.provider {
            "antigravity" => super::antigravity::cli_user_agent().to_owned(),
            "openai" => super::openai::codex_user_agent(),
            _ => concat!("ryuzi/", env!("CARGO_PKG_VERSION")).to_owned(),
        };
        let mut headers = vec![
            ("Accept", "application/json"),
            ("Content-Type", kind),
            ("User-Agent", agent.as_str()),
        ];
        if self.provider == "openai" {
            headers.push(("originator", "codex_cli_rs"));
        }
        let resp = http::discovery(&endpoint, self.path, &headers, Some(body.as_bytes()), stop)
            .map_err(|_| "Could not reach the subscription sign-in service.")?;
        if resp.status != 200 {
            let status = resp.status;
            let mut text = String::new();
            let _ = resp.body().take(8192).read_to_string(&mut text);
            let detail = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|data| oauth_error(&data));
            return Err(match detail {
                Some(detail) => {
                    format!("Subscription authorization failed (HTTP {status}): {detail}.")
                }
                None => format!("Subscription authorization failed (HTTP {status})."),
            });
        }
        let data = serde_json::from_reader(resp.body().take(1024 * 1024)).map_err(|_| INVALID)?;
        match self.grant(&data, previous) {
            Ok(grant) => Ok(grant),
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
                Err(error)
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
pub fn refresh(provider: &str, saved: &Value) -> Result<Value, String> {
    let cfg = registration(provider)?;
    cfg.check(saved)?;
    let mut fields = vec![
        ("grant_type", "refresh_token"),
        ("client_id", cfg.client),
        ("refresh_token", field(saved, "refresh_token")?),
    ];
    if !cfg.secret.is_empty() {
        fields.push(("client_secret", cfg.secret));
    }
    cfg.exchange(&fields, Some(saved), None)
}
pub fn login(provider: &str, manual: bool, stop: &Interrupt) -> Result<Value, String> {
    let cancel = || stop.is_set();
    let cfg = registration(provider)?;
    if cancel() {
        return Err("Sign-in cancelled.".into());
    }
    let listener = TcpListener::bind(("127.0.0.1", cfg.port))
        .map_err(|_| "Cannot start the subscription callback. Check the local port.")?;
    listener.set_nonblocking(true).map_err(|_| INVALID)?;
    let host = if provider == "anthropic" {
        "localhost"
    } else {
        "127.0.0.1"
    };
    let redirect = format!(
        "http://{host}:{}/{}",
        listener.local_addr().map_err(|_| INVALID)?.port(),
        cfg.callback
    );
    let state = loopback::random()?;
    let verifier = loopback::random()?;
    let challenge = B64.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let mut authorize = vec![
        ("client_id", cfg.client),
        ("scope", cfg.scopes),
        ("response_type", "code"),
        ("redirect_uri", redirect.as_str()),
        ("state", state.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ];
    // Force a fresh sign-in per flow: a carried browser session can otherwise
    // rotate a sibling account's refresh family on the shared client. Google
    // instead needs consent, which is what re-issues a refresh token.
    authorize.push((
        "prompt",
        if provider == "antigravity" {
            "consent"
        } else {
            "login"
        },
    ));
    if provider == "antigravity" {
        authorize.push(("access_type", "offline"));
    } else if provider == "anthropic" {
        // Asks Anthropic to show the code on its page, for manual entry.
        authorize.push(("code", "true"));
    } else {
        authorize.extend([
            ("id_token_add_organizations", "true"),
            ("codex_cli_simplified_flow", "true"),
            ("originator", "codex_cli_rs"),
        ]);
    }
    let query = loopback::form(&authorize).replace('+', "%20");
    let url = format!("{}?{query}", cfg.authorize);
    if manual {
        println!("{url}");
        std::io::stdout()
            .flush()
            .map_err(|_| "Cannot display sign-in URL.")?;
    } else {
        loopback::browser(&url)?;
    }
    let (code, _) = loopback::listen(listener, &state, cfg.client, &cancel)?;
    if cancel() {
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
    let mut grant = cfg.exchange(&params, None, Some(stop))?;
    if provider == "antigravity" {
        super::antigravity::bootstrap(&mut grant, stop)?;
    }
    if cancel() {
        return Err("Sign-in cancelled.".into());
    }
    Ok(grant)
}

#[cfg(test)]
mod tests {
    use super::*;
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
            "org:create_api_key user:profile user:inference user:sessions:claude_code user:mcp_servers"
        );
        assert_eq!(claude.port, 0);
        assert_eq!(claude.callback, "callback");
        let codex = registration("openai").unwrap();
        assert_eq!(codex.client, CODEX_CLIENT);
        assert_eq!(codex.scopes, "openid profile email offline_access");
        assert_eq!(codex.port, 1455);
        assert_eq!(codex.callback, "auth/callback");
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
        assert!(available("antigravity"));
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
}
