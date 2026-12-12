//! Public-client PKCE grants for Ryuzi's registered subscription integrations.
//! Registration metadata belongs to the build. A Workspace cannot choose a client,
//! expand scopes, redirect callbacks, or change the destination of a token.
use super::{
    chatgpt,
    http::{self, Endpoint},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use ring::digest;
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::TcpListener,
    time::{SystemTime, UNIX_EPOCH},
};

const INVALID: &str = "The provider did not return the required subscription grant. Sign in again.";
pub const WARNING:&str="Claude subscription access may be restricted or billed as extra usage. Check your account terms and usage settings.";

struct Registration<'a> {
    provider: &'a str,
    client: &'a str,
    scopes: &'a str,
    authorize: &'a str,
    issuer: &'a str,
    path: &'a str,
    port: u16,
}

fn registration(provider: &str) -> Result<Registration<'_>, String> {
    let (id, scope, authorize, issuer, path, port) = match provider {
        "anthropic" => (
            option_env!("RYUZI_CLAUDE_CLIENT_ID"),
            option_env!("RYUZI_CLAUDE_SCOPES"),
            "https://claude.ai/oauth/authorize",
            "https://api.anthropic.com",
            "/v1/oauth/token",
            0,
        ),
        "openai" => (
            option_env!("RYUZI_CODEX_CLIENT_ID"),
            option_env!("RYUZI_CODEX_SCOPES"),
            "https://auth.openai.com/oauth/authorize",
            "https://auth.openai.com",
            "/oauth/token",
            1455,
        ),
        _ => return Err("Unknown subscription provider.".into()),
    };
    let name = if provider == "anthropic" {
        "Claude"
    } else {
        "Codex"
    };
    let missing = || {
        format!("{name} subscription OAuth is unavailable. This build has no Ryuzi {name} client registration.")
    };
    let client = id
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(missing)?;
    let scopes = scope
        .filter(|s| !s.trim().is_empty() && s.bytes().all(|b| b == b' ' || b.is_ascii_graphic()))
        .ok_or_else(missing)?;
    Ok(Registration {
        provider,
        client,
        scopes,
        authorize,
        issuer,
        path,
        port,
    })
}

fn field<'a>(data: &'a Value, name: &str) -> Result<&'a str, String> {
    data[name]
        .as_str()
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(|| INVALID.into())
}

impl Registration<'_> {
    fn check(&self, data: &Value) -> Result<(), String> {
        let scopes = data["scope"].as_str().ok_or(INVALID)?;
        if data["plan_provider"] != self.provider
            || data["client_id"] != self.client
            || !self.scopes.split_ascii_whitespace().all(|required| {
                scopes
                    .split_ascii_whitespace()
                    .any(|scope| scope == required)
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
        let grant = json!({"client_id":self.client,"plan_provider":self.provider,"scope":scopes,"expires_at":expiry,
            "access_token":field(data,"access_token")?,"refresh_token":refresh});
        self.check(&grant)?;
        Ok(grant)
    }
    fn exchange(&self, fields: &[(&str, &str)], previous: Option<&Value>) -> Result<Value, String> {
        let endpoint = Endpoint::parse(self.issuer).ok_or(INVALID)?;
        let (kind, body) = if self.provider == "anthropic" {
            let obj: serde_json::Map<String, Value> = fields
                .iter()
                .map(|(k, v)| (k.to_string(), json!(v)))
                .collect();
            ("application/json", Value::Object(obj).to_string())
        } else {
            ("application/x-www-form-urlencoded", chatgpt::form(fields))
        };
        let resp = http::post(
            &endpoint,
            self.path,
            &[
                ("Accept", "application/json"),
                ("Content-Type", kind),
                ("User-Agent", concat!("ryuzi/", env!("CARGO_PKG_VERSION"))),
            ],
            body.as_bytes(),
            &mut |_| {},
        )
        .map_err(|_| "Could not reach the subscription sign-in service.")?;
        if resp.status != 200 {
            return Err(format!(
                "Subscription authorization failed (HTTP {}).",
                resp.status
            ));
        }
        let data = serde_json::from_reader(resp.body().take(1024 * 1024)).map_err(|_| INVALID)?;
        self.grant(&data, previous)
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
    cfg.exchange(
        &[
            ("grant_type", "refresh_token"),
            ("client_id", cfg.client),
            ("refresh_token", field(saved, "refresh_token")?),
        ],
        Some(saved),
    )
}
pub fn login(provider: &str, manual: bool, cancel: &dyn Fn() -> bool) -> Result<Value, String> {
    let cfg = registration(provider)?;
    if cancel() {
        return Err("Sign-in cancelled.".into());
    }
    let listener = TcpListener::bind(("127.0.0.1", cfg.port))
        .map_err(|_| "Cannot start the subscription callback. Check the local port.")?;
    listener.set_nonblocking(true).map_err(|_| INVALID)?;
    let redirect = format!(
        "http://{}/auth/callback",
        listener.local_addr().map_err(|_| INVALID)?
    );
    let state = chatgpt::random()?;
    let verifier = chatgpt::random()?;
    let challenge = B64.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let query = chatgpt::form(&[
        ("client_id", cfg.client),
        ("scope", cfg.scopes),
        ("response_type", "code"),
        ("redirect_uri", &redirect),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ])
    .replace('+', "%20");
    let url = format!("{}?{query}", cfg.authorize);
    if manual {
        println!("{url}");
        std::io::stdout()
            .flush()
            .map_err(|_| "Cannot display sign-in URL.")?;
    } else {
        chatgpt::browser(&url)?;
    }
    let (code, _) = chatgpt::listen(listener, &state, cfg.client, cancel)?;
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
    cfg.exchange(&params, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation_preserves_scope_and_never_changes_the_grant_family() {
        let cfg = Registration {
            provider: "anthropic",
            client: "test-ryuzi",
            scopes: "profile messages",
            authorize: "",
            issuer: "",
            path: "",
            port: 0,
        };
        let mut reply = json!({"access_token":"dummy","refresh_token":"dummy-refresh","expires_in":1000,"token_type":"Bearer","scope":"profile messages"});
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
}
