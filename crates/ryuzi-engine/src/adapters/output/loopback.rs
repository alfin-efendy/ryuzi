//! The loopback callback listener, browser launch, and form helpers shared by
//! the subscription sign-ins in `enrollment`. All endpoints are fixed by the
//! caller; this module owns no provider protocol.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use ring::rand::{SecureRandom, SystemRandom};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};

const INVALID: &str = "Could not validate the sign-in response. Sign in again.";
pub const REQUEST_LIMIT: usize = 32 * 1024;
type Result<T, E = String> = std::result::Result<T, E>;

pub(super) fn random() -> Result<String> {
    let mut b = [0u8; 32];
    SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| "No secure random source.")?;
    Ok(B64.encode(b))
}

pub(super) fn form(fields: &[(&str, &str)]) -> String {
    form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}

fn callback(target: &str, state: &str, registered: &str) -> Option<Result<(String, String)>> {
    // Registered subscription sign-ins land on /callback (Claude) or
    // /auth/callback (Codex).
    let params = target
        .strip_prefix("/auth/callback?")
        .or_else(|| target.strip_prefix("/callback?"))
        .or_else(|| target.strip_prefix("/?"))?;
    let mut values = HashMap::new();
    // Form decoding treats percent-encoded names as the same code and state
    // parameters, including when checking for duplicates.
    for (key, value) in form_urlencoded::parse(params.as_bytes()) {
        if values.insert(key, value).is_some() {
            return None;
        }
    }
    let get = |key: &str| values.get(key).map(|s| s.as_ref());
    if state.is_empty() || get("state") != Some(state) {
        return None;
    }
    if get("error").is_some() {
        if get("code").is_some() {
            return None;
        }
        return Some(Err("OAuth authorization cancelled or refused.".into()));
    }
    if let Some(client) = get("client_id") {
        if client != registered {
            return Some(Err(INVALID.into()));
        }
    }
    Some(
        get("code")
            .filter(|s| !s.is_empty())
            .map(|code| (code.to_string(), registered.to_string()))
            .ok_or_else(|| INVALID.into()),
    )
}

/// Match the exact bound port and callback path before parsing the query.
/// A pasted address is never opened or fetched.
pub(super) fn pasted_code(
    address: &str,
    redirect: &str,
    state: &str,
    registered: &str,
) -> Option<String> {
    let address = address.trim();
    let (destination, query) = address.split_once('?')?;
    if destination != redirect && destination != redirect.replacen("127.0.0.1", "localhost", 1) {
        return None;
    }
    if !query.bytes().all(|b| b.is_ascii_graphic() && b != b'#')
        || query
            .split('%')
            .skip(1)
            .any(|part| part.len() < 2 || !part.as_bytes()[..2].iter().all(u8::is_ascii_hexdigit))
    {
        return None;
    }
    let local = address.strip_prefix("http://")?;
    let target = &local[local.find('/')?..];
    let (code, _) = callback(target, state, registered)?.ok()?;
    code.bytes().all(|b| b.is_ascii_graphic()).then_some(code)
}

pub(super) fn listen(
    listener: TcpListener,
    state: &str,
    registered: &str,
    cancel: &dyn Fn() -> bool,
    mut pasted: impl FnMut() -> Option<String>,
) -> Result<String> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(300) {
        if cancel() {
            return Err("Sign-in cancelled.".into());
        }
        if let Some(code) = pasted() {
            return Ok(code);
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
        let mut reader = BufReader::new((&socket).take(REQUEST_LIMIT as u64));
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
            return result.map(|(code, _)| code);
        }
    }
    Err("Browser sign-in timed out.".into())
}

/// Whether the environment asks that no browser or other program be started for a sign-in or a
/// link (used by tests, which must never launch one).
pub(super) fn no_browser() -> bool {
    std::env::var_os("RYUZI_NO_BROWSER").is_some()
}

/// Whether the environment asks for the sign-in URL to be printed instead of
/// opening a browser.
fn print_instead_of_browser(url: &str) -> bool {
    if !no_browser() {
        return false;
    }
    println!("{url}");
    use std::io::Write;
    let _ = std::io::stdout().flush();
    true
}

#[cfg(windows)]
pub fn browser(url: &str) -> Result<()> {
    if print_instead_of_browser(url) {
        return Ok(());
    }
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

#[cfg(target_os = "macos")]
pub fn browser(url: &str) -> Result<()> {
    if print_instead_of_browser(url) {
        return Ok(());
    }
    use std::process::{Command, Stdio};
    let status = Command::new("/usr/bin/open")
        .args(["--", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if status.is_ok_and(|exit| exit.success()) {
        Ok(())
    } else {
        Err("Could not open the sign-in page. Try manual sign-in.".into())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn browser(url: &str) -> Result<()> {
    if print_instead_of_browser(url) {
        return Ok(());
    }
    Err("Browser sign-in requires the Windows credential store.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_address_requires_the_exact_local_destination() {
        let redirect = "http://127.0.0.1:1455/auth/callback";
        let parse = |address: &str| pasted_code(address, redirect, "s", "reg");
        for destination in [
            "https://127.0.0.1:1455/auth/callback",
            "http://example.invalid:1455/auth/callback",
            "http://LOCALHOST:1455/auth/callback",
            "http://localhost.:1455/auth/callback",
            "http://[::1]:1455/auth/callback",
            "http://user@127.0.0.1:1455/auth/callback",
            "http://127.0.0.1:01455/auth/callback",
            "http://127.0.0.1:+1455/auth/callback",
            "http://127.0.0.1:1455/auth/callback-extra",
        ] {
            assert!(
                parse(&format!("{destination}?code=x&state=s")).is_none(),
                "{destination}"
            );
        }
        assert!(parse(&format!("{redirect}?state=s&code=x#fragment")).is_none());
    }

    #[test]
    fn callback_and_paste_require_one_code_and_one_nonempty_matching_state() {
        let redirect = "http://127.0.0.1:1455/auth/callback";
        for (query, state) in [
            ("code=x&state=s&state=s", "s"),
            ("code=x&state=s&code=x", "s"),
            ("code=x&state=s&%63ode=y", "s"),
            ("code=x&state=s&%73tate=s", "s"),
            ("state=s", "s"),
            ("code=x&state=s&error=denied", "s"),
            ("code=x&state=", "s"),
            ("code=x&state=s", ""),
            ("code=x&state=", ""),
        ] {
            assert!(
                pasted_code(&format!("{redirect}?{query}"), redirect, state, "reg").is_none(),
                "{query}"
            );
            let result = callback(&format!("/auth/callback?{query}"), state, "reg");
            if query == "state=s" {
                assert!(matches!(result, Some(Err(_))), "{query}");
            } else {
                assert!(result.is_none(), "{query}");
            }
        }
        let address = format!("{redirect}?%63ode=x&%73tate=s");
        assert_eq!(
            pasted_code(&address, redirect, "s", "reg").as_deref(),
            Some("x")
        );
    }

    #[test]
    fn callback_binds_state_path_and_client() {
        let target = "/auth/callback?state=s&code=code%2B1&client_id=issued";
        assert!(callback(target, "wrong", "issued").is_none());
        assert!(callback(target, "s", "other").unwrap().is_err());
        assert_eq!(
            callback(target, "s", "issued").unwrap().unwrap(),
            ("code+1".into(), "issued".into())
        );
        // Claude's callback path; the client defaults to the registered one.
        assert_eq!(
            callback("/callback?state=s&code=x", "s", "reg")
                .unwrap()
                .unwrap(),
            ("x".into(), "reg".into())
        );
        // Google's loopback redirect lands on the root path.
        assert_eq!(
            callback("/?state=s&code=x&scope=granted", "s", "reg")
                .unwrap()
                .unwrap(),
            ("x".into(), "reg".into())
        );
        assert!(
            callback("/auth/callback?state=s&error=access_denied", "s", "reg")
                .unwrap()
                .is_err()
        );
        assert!(callback(&format!("{target}&code=y"), "s", "issued").is_none());
    }
}
