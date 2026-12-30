//! Antigravity's client identity on the wire.

use serde_json::{json, Value};

pub(in crate::adapters::output) const BASE_URL: &str = "https://daily-cloudcode-pa.googleapis.com";
pub(super) const LOAD_BASE_URL: &str = "https://cloudcode-pa.googleapis.com";
/// The installed Antigravity CLI (`agy`) build. Bump it with the CLI; the
/// `cl` changelist is omitted because it is not derivable from the version.
const CLI_VERSION: &str = "1.5.30";
pub(super) const BODY_USER_AGENT: &str = "antigravity";
pub(super) const STREAM_PATH: &str = "/v1internal:streamGenerateContent?alt=sse";
pub(super) const GENERATE_PATH: &str = "/v1internal:generateContent";
pub(in crate::adapters::output) const MODELS_PATH: &str = "/v1internal:fetchAvailableModels";
pub(super) const QUOTA_PATH: &str = "/v1internal:retrieveUserQuotaSummary";
pub(super) const LOAD_PATH: &str = "/v1internal:loadCodeAssist";
pub(super) const ONBOARD_PATH: &str = "/v1internal:onboardUser";
pub(super) const USERINFO_BASE_URL: &str = "https://www.googleapis.com";
pub(super) const USERINFO_PATH: &str = "/oauth2/v1/userinfo?alt=json";

pub(in crate::adapters::output) const ANTIGRAVITY_CLIENT: &str =
    "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com";
pub(in crate::adapters::output) const ANTIGRAVITY_SECRET: &str =
    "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";
pub(in crate::adapters::output) const ANTIGRAVITY_SCOPES: &str = "https://www.googleapis.com/auth/cloud-platform https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile https://www.googleapis.com/auth/cclog https://www.googleapis.com/auth/experimentsandconfigs";
pub(in crate::adapters::output) const REQUIRED_SCOPE: &str =
    "https://www.googleapis.com/auth/cloud-platform";
pub(in crate::adapters::output) const AUTHORIZE: &str =
    "https://accounts.google.com/o/oauth2/v2/auth";
pub(in crate::adapters::output) const ISSUER: &str = "https://oauth2.googleapis.com";
pub(in crate::adapters::output) const TOKEN_PATH: &str = "/token";
pub(in crate::adapters::output) const PORT: u16 = 0;
pub(in crate::adapters::output) const CALLBACK: &str = "";
pub(in crate::adapters::output) const PROMPT: &str = "consent";
pub(in crate::adapters::output) const ACCESS_TYPE: (&str, &str) = ("access_type", "offline");

pub(super) fn go_os_arch<'a>(os: &'a str, arch: &'a str) -> (&'a str, &'a str) {
    let os = match os {
        "macos" => "darwin",
        other => other,
    };
    let arch = match arch {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "386",
        other => other,
    };
    (os, arch)
}

/// The CLI's User-Agent, with the real host OS and architecture in the Go
/// client's dialect (the shipped `agy` reports `windows`/`amd64`, not Node's
/// `win32`/`x64`). The CLI is the shipped first-party client, so Ryuzi
/// presents the same shape instead of the IDE/hub identity.
pub(in crate::adapters::output) fn cli_user_agent() -> &'static str {
    static AGENT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        let (os, arch) = go_os_arch(std::env::consts::OS, std::env::consts::ARCH);
        format!(
            "antigravity/cli/{CLI_VERSION} (aidev_client; os_type={os}; arch={arch}; \
             auth_method=consumer)"
        )
    })
}

pub(super) fn client_metadata() -> Value {
    // The Go CLI sends the bare string form; the IDE's numeric enums belong
    // to a different client identity, so the whole shape follows the CLI.
    json!({"ideType": "ANTIGRAVITY"})
}

pub(super) fn authorization(token: &str) -> String {
    format!("Bearer {token}")
}

pub(super) fn json_headers(authorization: &str) -> [(&str, &str); 3] {
    [
        ("Content-Type", "application/json"),
        ("Authorization", authorization),
        ("User-Agent", cli_user_agent()),
    ]
}

pub(super) fn generation_headers(authorization: &str, streaming: bool) -> Vec<(&str, &str)> {
    let mut headers = json_headers(authorization).to_vec();
    if streaming {
        headers.push(("Accept", "text/event-stream"));
    }
    headers
}

pub(super) fn project_headers(authorization: &str) -> [(&str, &str); 4] {
    [
        ("Authorization", authorization),
        ("Content-Type", "application/json"),
        ("User-Agent", cli_user_agent()),
        ("x-request-source", "local"),
    ]
}

pub(super) fn userinfo_headers(authorization: &str) -> [(&str, &str); 3] {
    [
        ("Authorization", authorization),
        ("User-Agent", cli_user_agent()),
        ("x-request-source", "local"),
    ]
}

pub(in crate::adapters::output) fn token_headers(kind: &str) -> Vec<(&str, &str)> {
    vec![
        ("Accept", "application/json"),
        ("Content-Type", kind),
        ("User-Agent", cli_user_agent()),
    ]
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::*;
    use crate::adapters::output::enrollment;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    thread_local! {
        pub(in crate::adapters::output::antigravity) static PORT: std::cell::Cell<u16> = const { std::cell::Cell::new(0) };
    }

    // Keep the whole request path, including transport headers, on loopback.
    fn capture(count: usize, send: impl FnOnce(&str)) -> Vec<String> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for _ in 0..count {
                let start = Instant::now();
                let socket = loop {
                    match listener.accept() {
                        Ok((socket, _)) => break socket,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(start.elapsed() < Duration::from_secs(5));
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        Err(e) => panic!("{e}"),
                    }
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(socket);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                }
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("Content-Length: "));
                let mut body = vec![0; length.unwrap_or("0").parse().unwrap()];
                reader.read_exact(&mut body).unwrap();
                let tail = match length {
                    Some(_) => format!("Content-Length: {}\r\n\r\n", body.len()),
                    None => "Connection: close\r\n\r\n".to_owned(),
                };
                let tail = format!("Host: {address}\r\n{tail}");
                requests.push(head.strip_suffix(&tail).unwrap().to_owned());
                reader
                    .get_mut()
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
                    .unwrap();
            }
            requests
        });
        PORT.set(address.port());
        send(&format!("http://{address}"));
        PORT.set(0);
        server.join().unwrap()
    }

    fn agent() -> String {
        let (os, arch) = go_os_arch(std::env::consts::OS, std::env::consts::ARCH);
        format!("User-Agent: antigravity/cli/1.5.30 (aidev_client; os_type={os}; arch={arch}; auth_method=consumer)\r\n")
    }

    fn json_post(action: &str) -> String {
        format!("POST /v1internal:{action} HTTP/1.1\r\nContent-Type: application/json\r\nAuthorization: Bearer sample\r\n{}", agent())
    }

    #[test]
    fn generation_headers() {
        let heads = capture(2, |_| {
            let provider = Antigravity::new();
            let call = Call {
                endpoint: &provider.endpoint,
                token: "sample",
                project: "project",
                seed: "seed",
                request: &Request {
                    model: "model".into(),
                    messages: vec![Message::User("hello".into())],
                    tools: vec![],
                    context: Default::default(),
                },
            };
            for mode in [Streaming::On, Streaming::Off] {
                let _ = exchange(
                    &call,
                    None,
                    mode,
                    &mut |_| {},
                    &mut |_| {},
                    &Interrupt::default(),
                );
            }
        });
        assert_eq!(
            heads,
            [
                json_post("streamGenerateContent?alt=sse") + "Accept: text/event-stream\r\n",
                json_post("generateContent"),
            ]
        );
    }

    #[test]
    fn catalog_probe_and_quota_headers() {
        let heads = capture(4, |_| {
            let stop = &Interrupt::default();
            let _ = models("sample", "project", stop);
            let _ = probe("sample", "project", "model", stop);
            let _ = quota_report("sample", "project", stop);
        });
        assert_eq!(
            heads,
            [
                json_post("fetchAvailableModels"),
                json_post("generateContent"),
                json_post("fetchAvailableModels"),
                json_post("retrieveUserQuotaSummary"),
            ]
        );
    }

    #[test]
    fn bootstrap_headers() {
        let heads = capture(4, |_| {
            let mut grant = json!({"access_token": "sample"});
            bootstrap(&mut grant, &Interrupt::default()).unwrap();
        });
        let local = agent() + "x-request-source: local\r\n";
        let project = |action: &str| {
            format!("POST /v1internal:{action} HTTP/1.1\r\nAuthorization: Bearer sample\r\nContent-Type: application/json\r\n{local}")
        };
        assert_eq!(heads, [
            format!("GET /oauth2/v1/userinfo?alt=json HTTP/1.1\r\nAuthorization: Bearer sample\r\n{local}"),
            project("loadCodeAssist"),
            project("onboardUser"),
            project("loadCodeAssist"),
        ]);
    }

    #[test]
    fn token_and_refresh_headers() {
        let heads = capture(2, enrollment::antigravity_test_grants);
        let expected = format!("POST /token HTTP/1.1\r\nAccept: application/json\r\nContent-Type: application/x-www-form-urlencoded\r\n{}", agent());
        assert_eq!(heads, [expected.clone(), expected]);
    }
}
