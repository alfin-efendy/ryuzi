//! Sign in with ChatGPT for open-source clients. All endpoints are fixed.
//! https://developers.openai.com/siwc/token-sharing-open-source/sign-in
use super::{
    http::{self, Endpoint},
    profile,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
    signature,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ISSUER: &str = "https://auth.openai.com";
const RESOURCE: &str = "https://api.openai.com/v1";
const REGISTER: &str = "dynamic_agent_client";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const INVALID: &str = "Could not validate the ChatGPT authorization. Sign in again.";
const TRANSPORT: &str = "Could not reach the ChatGPT sign-in service.";
type Result<T, E = String> = std::result::Result<T, E>;

fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| INVALID)?
        .as_secs())
}
pub(super) fn random() -> Result<String> {
    let mut b = [0u8; 32];
    SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| "No secure random source.")?;
    Ok(B64.encode(b))
}
fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .ok_or_else(|| INVALID.into())
}
pub(super) fn form(fields: &[(&str, &str)]) -> String {
    form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}
fn read(reply: http::Response) -> Result<Value> {
    if reply.status != 200 {
        return Err(format!(
            "ChatGPT authorization failed (HTTP {}). Sign in again.",
            reply.status
        ));
    }
    serde_json::from_reader(reply.body().take(1024 * 1024)).map_err(|_| INVALID.into())
}
fn exchange(fields: &[(&str, &str)]) -> Result<Value> {
    let origin = Endpoint::parse(ISSUER).unwrap();
    let headers = [
        ("Content-Type", "application/x-www-form-urlencoded"),
        ("Accept", "application/json"),
    ];
    read(
        http::post(
            &origin,
            "/api/accounts/oauth/token",
            &headers,
            form(fields).as_bytes(),
            &mut |_| {},
        )
        .map_err(|_| TRANSPORT)?,
    )
}
fn decode(s: &str) -> Result<Vec<u8>> {
    B64.decode(s).map_err(|_| INVALID.into())
}
fn claims(raw: &str, client: &str, nonce: Option<&str>) -> Result<String> {
    let (signed, sig) = raw.rsplit_once('.').ok_or(INVALID)?;
    let (head, payload) = signed.split_once('.').ok_or(INVALID)?;
    let header: Value = serde_json::from_slice(&decode(head)?).map_err(|_| INVALID)?;
    if header["alg"] != "RS256" {
        return Err(INVALID.into());
    }
    let kid = field(&header, "kid")?;
    let origin = Endpoint::parse(ISSUER).unwrap();
    let jwks = read(
        http::get(
            &origin,
            "/.well-known/jwks.json",
            &[("Accept", "application/json")],
        )
        .map_err(|_| TRANSPORT)?,
    )?;
    let key = jwks["keys"]
        .as_array()
        .and_then(|keys| {
            keys.iter().find(|k| {
                k["kty"] == "RSA" && k["kid"] == kid && (k["use"].is_null() || k["use"] == "sig")
            })
        })
        .ok_or(INVALID)?;
    let rsa = signature::RsaPublicKeyComponents {
        n: decode(field(key, "n")?)?,
        e: decode(field(key, "e")?)?,
    };
    rsa.verify(
        &signature::RSA_PKCS1_2048_8192_SHA256,
        signed.as_bytes(),
        &decode(sig)?,
    )
    .map_err(|_| INVALID)?;
    let data: Value = serde_json::from_slice(&decode(payload)?).map_err(|_| INVALID)?;
    validate(&data, client, nonce, now()?)
}
fn validate(data: &Value, client: &str, nonce: Option<&str>, time: u64) -> Result<String> {
    let aud = &data["aud"];
    if data["iss"] != ISSUER
        || !(aud == client
            || aud.as_array().is_some_and(|a| {
                a.iter().any(|v| v == client) && (a.len() == 1 || data["azp"] == client)
            }))
        || (!data["azp"].is_null() && data["azp"] != client)
        || data["exp"].as_u64().unwrap_or(0) <= time
        || data["nbf"].as_u64().unwrap_or(0) > time
        || nonce.is_some_and(|s| data["nonce"] != s)
    {
        return Err(INVALID.into());
    }
    Ok(field(data, "sub")?.into())
}

fn grant(
    mut data: Value,
    client: &str,
    host: &str,
    nonce: Option<&str>,
    previous: Option<&Value>,
) -> Result<Value> {
    let refreshing = nonce.is_none();
    if refreshing {
        let prior = previous.ok_or(INVALID)?;
        for k in ["scope", "refresh_token", "token_type"] {
            if data.get(k).is_none() {
                data[k] = prior[k].clone();
            }
        }
    }
    if !field(&data, "token_type")?.eq_ignore_ascii_case("Bearer")
        || !field(&data, "scope")?
            .split_ascii_whitespace()
            .any(|s| s == "chatgpt.tokens.use.direct")
    {
        return Err("ChatGPT plan access was not granted. No model request was sent.".into());
    }
    let subject = if refreshing && data.get("id_token").is_none() {
        let prior = previous.ok_or(INVALID)?;
        data["id_token"] = prior["id_token"].clone();
        field(prior, "subject")?.to_owned()
    } else {
        claims(field(&data, "id_token")?, client, nonce)?
    };
    if previous.is_some_and(|v| v["subject"] != subject) {
        return Err("ChatGPT returned another account. Add it under a new label.".into());
    }
    let expires = now()?
        .checked_add(
            data["expires_in"]
                .as_u64()
                .filter(|n| *n > 0)
                .ok_or(INVALID)?,
        )
        .ok_or(INVALID)?;
    Ok(
        json!({"subject":subject,"client_id":client,"ext_agent_host_id":host,"access_token":field(&data,"access_token")?,
        "refresh_token":field(&data,"refresh_token")?,"id_token":field(&data,"id_token")?,"scope":data["scope"],"token_type":"Bearer","expires_at":expires}),
    )
}
/// Revoke only the renewable session the user explicitly disconnected.
pub fn revoke(previous: &Value) -> Result<()> {
    let endpoint = Endpoint::parse(ISSUER).unwrap();
    let body = form(&[
        ("client_id", field(previous, "client_id")?),
        ("token_type_hint", "refresh_token"),
        ("token", field(previous, "refresh_token")?),
    ]);
    let headers = [("Content-Type", "application/x-www-form-urlencoded")];
    let response = http::post(
        &endpoint,
        "/api/accounts/oauth/revoke",
        &headers,
        body.as_bytes(),
        &mut |_| {},
    )
    .map_err(|_| TRANSPORT)?;
    if response.status == 200 {
        Ok(())
    } else {
        Err("ChatGPT revocation was not confirmed.".into())
    }
}

pub fn refresh(previous: &Value) -> Result<Value> {
    let client = field(previous, "client_id")?;
    let data = exchange(&[
        ("grant_type", "refresh_token"),
        ("client_id", client),
        ("refresh_token", field(previous, "refresh_token")?),
        ("resource", RESOURCE),
    ])?;
    grant(
        data,
        client,
        field(previous, "ext_agent_host_id")?,
        None,
        Some(previous),
    )
}

fn callback(target: &str, state: &str, registered: &str) -> Option<Result<(String, String)>> {
    let params = target.strip_prefix("/auth/callback?")?;
    let mut values = std::collections::HashMap::new();
    for (key, value) in form_urlencoded::parse(params.as_bytes()) {
        if values.insert(key, value).is_some() {
            return None;
        }
    }
    let get = |key: &str| values.get(key).map(|s| s.as_ref());
    if get("state") != Some(state) {
        return None;
    }
    if get("error").is_some() {
        return Some(Err("OAuth authorization cancelled or refused.".into()));
    }
    let client = get("client_id").unwrap_or(registered);
    if client.is_empty() || client == REGISTER || (registered != REGISTER && registered != client) {
        return Some(Err(INVALID.into()));
    }
    Some(
        get("code")
            .filter(|s| !s.is_empty())
            .map(|code| (code.to_string(), client.to_string()))
            .ok_or_else(|| INVALID.into()),
    )
}

pub(super) fn listen(
    listener: TcpListener,
    state: &str,
    registered: &str,
    cancel: &dyn Fn() -> bool,
) -> Result<(String, String)> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(300) {
        if cancel() {
            return Err("Sign-in cancelled.".into());
        }
        let (mut socket, _) = match listener.accept() {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(75));
                continue;
            }
            Err(_) => return Err("OAuth callback failed.".into()),
        };
        socket.set_nonblocking(false).map_err(|_| INVALID)?;
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .map_err(|_| INVALID)?;
        let mut line = String::new();
        let mut reader = BufReader::new((&socket).take(32768));
        if reader.read_line(&mut line).is_err() {
            continue;
        }
        let result = line
            .strip_prefix("GET ")
            .and_then(|s| s.split_once(' '))
            .and_then(|(path, _)| callback(path, state, registered));
        loop {
            line.clear();
            if !matches!(reader.read_line(&mut line),Ok(n) if n>0) || line == "\r\n" {
                break;
            }
        }
        let (status, message) = match &result {
            None => ("400 Bad Request", "Unrecognized request."),
            Some(Err(_)) => (
                "400 Bad Request",
                "Ryuzi sign-in was not completed. Return to the terminal.",
            ),
            Some(Ok(_)) => (
                "200 OK",
                "Ryuzi received your sign-in response. Return to the terminal to check the result.",
            ),
        };
        let _=write!(socket,"HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{message}",message.len());
        if let Some(result) = result {
            return result;
        }
    }
    Err("Browser sign-in timed out.".into())
}
#[cfg(windows)]
pub(super) fn browser(url: &str) -> Result<()> {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            operation: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let wide: Vec<_> = url.encode_utf16().chain([0]).collect();
    let null = std::ptr::null();
    // The UTF-16 buffer stays alive until ShellExecuteW returns. No shell command is evaluated.
    if unsafe { ShellExecuteW(0, null, wide.as_ptr(), null, null, 1) } <= 32 {
        return Err("Could not open the browser.".into());
    }
    Ok(())
}
#[cfg(not(windows))]
pub(super) fn browser(_: &str) -> Result<()> {
    Err("Browser sign-in requires the Windows credential store.".into())
}

/// The browser chooses its own signed-in account. Never pass an access token or account ID.
pub fn open_usage() -> Result<()> {
    browser("https://chatgpt.com/settings/usage")
}

pub fn login(previous: Option<&Value>, manual: bool) -> Result<Value> {
    login_until(previous, manual, &|| false)
}
pub fn login_until(
    previous: Option<&Value>,
    manual: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<Value> {
    let dir = profile::data_dir().ok_or("Missing profile folder.")?;
    std::fs::create_dir_all(&dir).map_err(|_| "Cannot create the ChatGPT profile folder.")?;
    let path = dir.join("chatgpt-host.json");
    let meta = profile::update_object(&path, |m| {
        m.entry("host")
            .or_insert_with(|| json!(format!("urn:uuid:{}", super::history::new_session_id())));
    })
    .map_err(|_| "Cannot save the ChatGPT host identifier.")?;
    let host = match previous {
        Some(v) => field(v, "ext_agent_host_id")?,
        None => meta["host"].as_str().ok_or(INVALID)?,
    };
    let registered = previous
        .map(|v| field(v, "client_id"))
        .transpose()?
        .unwrap_or(REGISTER);
    let listener =
        TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "Cannot start local ChatGPT sign-in.")?;
    listener.set_nonblocking(true).map_err(|_| INVALID)?;
    let redirect = format!(
        "http://{}/auth/callback",
        listener.local_addr().map_err(|_| INVALID)?
    );
    let (state, nonce, verifier) = (random()?, random()?, random()?);
    let challenge = B64.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let mut params = vec![
        ("client_id", registered),
        ("ext_agent_host_id", host),
        ("response_type", "code"),
        ("redirect_uri", &redirect),
        ("scope", SCOPES),
        ("resource", RESOURCE),
        ("state", &state),
        ("nonce", &nonce),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
    ];
    if previous.is_none() {
        params.push(("agent_name_hint", "Ryuzi"));
    }
    let url = format!("{ISSUER}/api/accounts/authorize?{}", form(&params));
    if manual {
        println!("{url}");
        std::io::stdout()
            .flush()
            .map_err(|_| "Cannot display the sign-in URL.")?;
    } else {
        browser(&url)?;
    }
    let (code, client) = listen(listener, &state, registered, cancel)?;
    if cancel() {
        return Err("Sign-in cancelled.".into());
    }
    let data = exchange(&[
        ("grant_type", "authorization_code"),
        ("client_id", &client),
        ("code", &code),
        ("code_verifier", &verifier),
        ("redirect_uri", &redirect),
        ("resource", RESOURCE),
    ])?;
    grant(data, &client, host, Some(&nonce), previous)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_binds_state_and_client() {
        let target = "/auth/callback?state=s&code=code%2B1&client_id=issued";
        assert!(callback(target, "wrong", REGISTER).is_none());
        assert!(callback(target, "s", "other").unwrap().is_err());
        assert_eq!(
            callback(target, "s", REGISTER).unwrap().unwrap(),
            ("code+1".into(), "issued".into())
        );
        assert!(callback("/auth/callback?state=s&code=x", "s", REGISTER)
            .unwrap()
            .is_err());
        assert!(
            callback("/auth/callback?state=s&error=access_denied", "s", REGISTER)
                .unwrap()
                .is_err()
        );
        assert!(callback(&format!("{target}&code=y"), "s", REGISTER).is_none());
    }
    #[test]
    fn check_identity_before_saving() {
        let claims = json!({"sub":"demo","aud":"client","nonce":"nonce","iss":ISSUER,"exp":300});
        assert_eq!(
            validate(&claims, "client", Some("nonce"), 299).unwrap(),
            "demo"
        );
        assert!(validate(&claims, "bad", Some("nonce"), 299).is_err());
        assert!(validate(&claims, "client", Some("bad"), 299).is_err());
        assert!(validate(&claims, "client", Some("nonce"), 300).is_err());
        assert!(grant(
            json!({"token_type":"bearer","scope":"openid"}),
            "client",
            "host",
            Some("nonce"),
            None
        )
        .is_err());
    }
}
