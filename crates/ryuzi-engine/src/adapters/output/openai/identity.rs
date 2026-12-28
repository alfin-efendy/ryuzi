//! OpenAI and ChatGPT client identity on the wire.

use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

use serde_json::{json, Value};

use crate::application::chat::{Credential, Request};
use crate::application::retry::RequestTurn;
use crate::identity::USER_AGENT;

/// The base URL of the OpenAI API, which requests go to when `OPENAI_BASE_URL` is unset. As in
/// OpenAI's own clients, a base URL includes the API's `/v1`.
pub(in crate::adapters::output) const DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";
pub(in crate::adapters::output) const CODEX_BASE: &str = "https://chatgpt.com/backend-api/codex";
pub(in crate::adapters::output) const PLAN_BASE: &str = "https://chatgpt.com";
pub(in crate::adapters::output) const USAGE: &str = "/backend-api/wham/usage";
pub(in crate::adapters::output) const CREDITS: &str = "/backend-api/wham/rate-limit-reset-credits";
pub(in crate::adapters::output) const CONSUME: &str =
    "/backend-api/wham/rate-limit-reset-credits/consume";
pub(in crate::adapters::output) const RESPONSES_PATH: &str = "/responses";
pub(super) const CHAT_PATH: &str = "/chat/completions";
pub(super) const TURN_STATE: &str = "x-codex-turn-state";
pub(super) const ACTIVE_LIMIT: &str = "x-codex-active-limit";
pub(super) const REACHED_TYPE: &str = "x-codex-rate-limit-reached-type";
pub(super) const PROMO_MESSAGE: &str = "x-codex-promo-message";

/// The Codex client identity the backend requires on subscription requests.
const CODEX_VERSION: &str = "0.177.4";
const ORIGINATOR: &str = "codex_cli_rs";
pub(in crate::adapters::output) const CODEX_CLIENT: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
pub(in crate::adapters::output) const CODEX_SCOPES: &str = "openid profile email offline_access";
pub(in crate::adapters::output) const AUTHORIZE: &str = "https://auth.openai.com/oauth/authorize";
pub(in crate::adapters::output) const ISSUER: &str = "https://auth.openai.com";
pub(in crate::adapters::output) const TOKEN_PATH: &str = "/oauth/token";
pub(in crate::adapters::output) const PORT: u16 = 1455;
pub(in crate::adapters::output) const CALLBACK: &str = "auth/callback";
pub(in crate::adapters::output) const REVOKE_PATH: &str = "/oauth/revoke";
pub(in crate::adapters::output) const AUTHORIZE_PARAMS: [(&str, &str); 3] = [
    ("id_token_add_organizations", "true"),
    ("codex_cli_simplified_flow", "true"),
    ("originator", ORIGINATOR),
];

pub(super) fn valid_codex_version(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty() && part.len() <= 9 && part.bytes().all(|byte| byte.is_ascii_digit())
        })
}

/// The latest installed Codex client version the backend gates models on can
/// be overridden with a safe dotted triple in `CODEX_CLIENT_VERSION`, as the
/// reference clients allow; otherwise the pinned version is advertised.
pub(in crate::adapters::output) fn codex_version() -> String {
    std::env::var("CODEX_CLIENT_VERSION")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| valid_codex_version(value))
        .unwrap_or_else(|| CODEX_VERSION.to_owned())
}

pub(super) fn codex_os_name(os: &str) -> &str {
    match os {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    }
}

pub(super) fn codex_arch_name(arch: &str) -> &str {
    match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "x86",
        other => other,
    }
}

pub(super) fn os_version() -> String {
    #[cfg(windows)]
    {
        #[link(name = "ntdll")]
        extern "system" {
            fn RtlGetVersion(info: *mut [u32; 69]) -> i32;
        }
        // RTL_OSVERSIONINFOW has five DWORDs followed by 128 WCHARs.
        let mut info = [0; 69];
        info[0] = std::mem::size_of_val(&info) as u32;
        if unsafe { RtlGetVersion(&mut info) } == 0 {
            return format!("{}.{}.{}", info[1], info[2], info[3]);
        }
    }
    #[cfg(unix)]
    {
        let mut info = std::mem::MaybeUninit::uninit();
        // On macOS this is the kernel release. The macOS product version is unmeasured.
        // uname initializes the structure and null terminates its release field.
        if unsafe { libc::uname(info.as_mut_ptr()) } == 0 {
            let info = unsafe { info.assume_init() };
            return unsafe { std::ffi::CStr::from_ptr(info.release.as_ptr()) }
                .to_string_lossy()
                .into_owned();
        }
    }
    "unknown".into()
}

fn terminal_agent(var: impl Fn(&str) -> Option<String>) -> String {
    let value = |name| var(name).filter(|s| !s.is_empty());
    let token = if let Some(program) = value("TERM_PROGRAM") {
        match value("TERM_PROGRAM_VERSION") {
            Some(version) => format!("{program}/{version}"),
            None => program,
        }
    } else if value("WT_SESSION").is_some() {
        "WindowsTerminal".into()
    } else {
        value("TERM").unwrap_or_else(|| "unknown".into())
    };
    token.replace(
        |c: char| !c.is_ascii_alphanumeric() && !"-_./".contains(c),
        "_",
    )
}

pub(in crate::adapters::output) fn codex_user_agent() -> String {
    let os = codex_os_name(std::env::consts::OS);
    let arch = codex_arch_name(std::env::consts::ARCH);
    let terminal = terminal_agent(|name| std::env::var(name).ok());
    format!(
        "{ORIGINATOR}/{} ({os} {}; {arch}) {terminal}",
        codex_version(),
        os_version()
    )
}

pub(in crate::adapters::output) fn models_path() -> String {
    format!("/models?client_version={}", codex_version())
}

pub(in crate::adapters::output) fn authorization(token: &str) -> String {
    format!("Bearer {token}")
}

pub(super) fn chat_headers(authorization: &str) -> Vec<(&str, &str)> {
    vec![
        ("Accept", "application/json"),
        ("Content-Type", "application/json"),
        ("User-Agent", USER_AGENT),
        ("Authorization", authorization),
    ]
}

fn request_headers(authorization: &str, stream: bool) -> Vec<(&str, &str)> {
    let accept = if stream {
        "text/event-stream"
    } else {
        "application/json"
    };
    vec![
        ("Accept", accept),
        ("Content-Type", "application/json"),
        ("Authorization", authorization),
    ]
}

pub(in crate::adapters::output) struct CodexClient {
    user_agent: String,
    version: String,
}

impl CodexClient {
    pub(in crate::adapters::output) fn new() -> Self {
        Self {
            user_agent: codex_user_agent(),
            version: codex_version(),
        }
    }

    fn headers(&self) -> [(&str, &str); 3] {
        [
            ("User-Agent", &self.user_agent),
            ("originator", ORIGINATOR),
            ("version", &self.version),
        ]
    }

    pub(in crate::adapters::output) fn usage_headers<'a>(
        &'a self,
        authorization: &'a str,
        account: Option<&'a str>,
        post: bool,
    ) -> Vec<(&'a str, &'a str)> {
        let mut headers = vec![
            ("Authorization", authorization),
            ("Accept", "application/json"),
        ];
        headers.extend(self.headers());
        headers.push(("OpenAI-Beta", "codex-1"));
        if let Some(account) = account {
            headers.push(("chatgpt-account-id", account));
        }
        if post {
            headers.push(("Content-Type", "application/json"));
        }
        headers
    }
}

pub(in crate::adapters::output) fn catalog_headers<'a>(
    authorization: &'a str,
    stream: bool,
    plan: Option<&'a CodexClient>,
    account: Option<&'a str>,
) -> Vec<(&'a str, &'a str)> {
    let mut headers = request_headers(authorization, stream);
    if let Some(client) = plan {
        headers.extend(client.headers());
        headers.push(("OpenAI-Beta", "responses_websockets=2026-02-06"));
        if let Some(account) = account {
            headers.push(("chatgpt-account-id", account));
        }
    } else {
        headers.push(("User-Agent", USER_AGENT));
    }
    headers
}

pub(in crate::adapters::output) fn token_headers<'a>(
    kind: &'a str,
    agent: &'a str,
) -> Vec<(&'a str, &'a str)> {
    vec![
        ("Accept", "application/json"),
        ("Content-Type", kind),
        ("User-Agent", agent),
        ("originator", ORIGINATOR),
    ]
}

pub(in crate::adapters::output) fn revoke_headers(agent: &str) -> Vec<(&str, &str)> {
    token_headers("application/json", agent)
}

fn stable_uuid(seed: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, seed.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest.as_ref()[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Each Ryuzi installation owns its ID across accounts and Sessions.
pub(super) fn stored_installation_id(root: std::path::PathBuf) -> Option<String> {
    std::fs::create_dir_all(&root).ok()?;
    let path = root.join("codex-installation.json");
    let saved = super::super::profile::update_object(&path, |data| {
        if !data
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(crate::application::session::is_uuid)
        {
            data.insert("id".into(), json!(super::super::history::new_session_id()));
        }
    })
    .ok()?;
    Some(saved.get("id")?.as_str()?.to_owned())
}

pub(super) fn installation_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        // Loopback tests exercise persistence only with an explicit scratch directory.
        let root = if cfg!(test) {
            None
        } else {
            super::super::profile::data_dir()
        };
        root.and_then(stored_installation_id)
            .unwrap_or_else(super::super::history::new_session_id)
    })
}

pub(super) struct CodexIdentity {
    pub(super) installation_id: &'static str,
    pub(super) session_id: String,
    pub(super) thread_id: String,
    pub(super) turn_id: String,
    pub(super) turn_state: Option<String>,
    window_id: String,
    turn_started_at_ms: u64,
    pub(super) lite: bool,
}

pub(super) fn is_responses_lite_model(model: &str) -> bool {
    let lower = model.to_ascii_lowercase();
    let base = lower.split('(').next().unwrap_or(&lower).trim();
    let base = base.strip_suffix("[1m]").unwrap_or(base);
    matches!(
        base,
        "gpt-6.2-sol" | "gpt-6.1-sol" | "gpt-6.1-terra" | "gpt-6-sol" | "gpt-6-luna"
    )
}

impl CodexIdentity {
    pub(super) fn for_request(request: &Request, turn: &RequestTurn, key: &Credential) -> Self {
        // Main Sessions already have a UUID. Only role-qualified child IDs need encoding.
        let session_id = if crate::application::session::is_uuid(&turn.session_id) {
            turn.session_id.clone()
        } else {
            stable_uuid(&turn.session_id)
        };
        // Local routing boundary only. Neither account identifier enters a wire UUID.
        let account = key
            .authorization
            .as_deref()
            .and_then(|grant| grant["chatgpt_account_id"].as_str());
        let owner = json!([key.account_id, key.revision, account, request.model]).to_string();
        let (turn_id, turn_state) = turn.for_account(owner, super::super::history::new_session_id);
        Self {
            installation_id: installation_id(),
            thread_id: session_id.clone(),
            window_id: format!("{session_id}:0"),
            session_id,
            turn_id,
            turn_state,
            turn_started_at_ms: turn
                .started
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            lite: is_responses_lite_model(&request.model),
        }
    }

    pub(super) fn turn_metadata(&self) -> String {
        json!({
            "installation_id": self.installation_id,
            "session_id": self.session_id,
            "thread_id": self.thread_id,
            "turn_id": self.turn_id,
            "window_id": self.window_id,
            "turn_started_at_unix_ms": self.turn_started_at_ms,
        })
        .to_string()
    }

    pub(super) fn client_metadata(&self) -> Value {
        json!({
            "x-codex-installation-id": self.installation_id,
            "session_id": self.session_id,
            "thread_id": self.thread_id,
            "turn_id": self.turn_id,
            "x-codex-window-id": self.window_id,
            "x-codex-turn-metadata": self.turn_metadata(),
        })
    }

    pub(super) fn codex_headers<'a>(
        &'a self,
        client: &'a CodexClient,
        authorization: &'a str,
        streaming: bool,
        turn_metadata: &'a str,
        account: Option<&'a str>,
    ) -> Vec<(&'a str, &'a str)> {
        let mut headers = request_headers(authorization, streaming);
        headers.extend(client.headers());
        headers.push(("x-codex-exclude", "tools,usage.attribution"));
        headers.push((
            "x-codex-exclude-stream-fields",
            "delta.sequence_number,reasoning.added.encrypted_content",
        ));
        headers.push(("session-id", self.session_id.as_str()));
        headers.push(("thread-id", self.thread_id.as_str()));
        headers.push(("x-client-request-id", self.thread_id.as_str()));
        headers.push(("x-codex-installation-id", self.installation_id));
        headers.push(("x-codex-window-id", self.window_id.as_str()));
        headers.push(("x-codex-turn-metadata", turn_metadata));
        if self.lite {
            headers.push(("x-openai-internal-codex-responses-lite", "true"));
        }
        if let Some(state) = &self.turn_state {
            headers.push((TURN_STATE, state.as_str()));
        }
        if let Some(account) = account {
            headers.push(("chatgpt-account-id", account));
        }
        headers
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::adapters::output::{catalog, enrollment, opencode, plan};
    use crate::application::retry::RequestTurn;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::time::{Duration, UNIX_EPOCH};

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
                let reply = if head.starts_with("GET /models?") {
                    r#"{"models":[{"slug":"model","visibility":"list"}]}"#
                } else {
                    "{}"
                };
                write!(
                    reader.get_mut(),
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{reply}",
                    reply.len()
                )
                .unwrap();
            }
            requests
        });
        send(&format!("http://{address}"));
        server.join().unwrap()
    }

    fn key() -> Credential {
        let mut key = Credential::oauth(
            json!({"access_token":"sample","chatgpt_account_id":"account"}),
            Some("local".into()),
        )
        .unwrap()
        .with_access_token("sample".into());
        key.revision = Some("revision".into());
        key
    }

    fn request() -> Request {
        Request {
            model: "gpt-6-sol".into(),
            messages: vec![Message::User("hello".into())],
            tools: vec![],
            context: Default::default(),
        }
    }

    fn codex() -> String {
        format!(
            "User-Agent: {}\r\noriginator: codex_cli_rs\r\nversion: {}\r\n",
            codex_user_agent(),
            codex_version()
        )
    }

    fn free(session: &str) -> String {
        format!(
            "x-opencode-client: cli\r\nx-opencode-session: {session}\r\n\
             x-opencode-session-id: {session}\r\nx-session-affinity: {session}\r\n\
             x-session-id: {session}\r\nx-opencode-project: global\r\n"
        )
    }

    #[test]
    fn chat_headers() {
        let heads = capture(2, |base| {
            let mut provider = OpenAi::new(|name| (name == BASE_URL).then(|| base.to_owned()));
            for session in [None, Some("session".into())] {
                provider.free_session = session;
                let _ = provider.exchange(
                    Exchange {
                        effort: None,
                        request: &request(),
                        credential: &Credential::api_key("sample"),
                        follow_up: None,
                    },
                    Streaming::On,
                    &mut |_| {},
                    &mut |_| {},
                    &Interrupt::default(),
                );
            }
        });
        let chat = |agent: &str| {
            format!(
                "POST /chat/completions HTTP/1.1\r\nAccept: application/json\r\n\
                 Content-Type: application/json\r\nUser-Agent: {agent}\r\nAuthorization: Bearer sample\r\n"
            )
        };
        assert_eq!(
            heads,
            [
                chat(USER_AGENT),
                chat(opencode::FREE_USER_AGENT) + &free("session")
            ]
        );
    }

    #[test]
    fn responses_headers() {
        let session = "12345678-1234-4123-8123-123456789abc";
        let mut turn = RequestTurn::new(session.into());
        turn.started = UNIX_EPOCH;
        let key = key();
        let request = request();
        let owner = json!([key.account_id, key.revision, "account", request.model]);
        turn.for_account(owner.to_string(), || "turn".into());
        turn.remember_state("turn", "previous");
        let stop = Interrupt::default().for_turn(Some(Arc::new(turn)));
        let mut installation = "";
        let heads = capture(3, |base| {
            for mode in [Streaming::On, Streaming::Off] {
                installation = responses::test_responses(
                    base,
                    &request,
                    responses::Access::Codex(&key, None),
                    &stop,
                    mode,
                );
            }
            responses::test_responses(base, &request, responses::Access::Zen, &stop, Streaming::On);
        });
        let post = |accept: &str| {
            format!(
                "POST /responses HTTP/1.1\r\nAccept: {accept}\r\nContent-Type: application/json\r\n"
            )
        };
        let metadata = json!({
            "installation_id": installation, "session_id": session, "thread_id": session,
            "turn_id": "turn", "window_id": format!("{session}:0"), "turn_started_at_unix_ms": 0,
        });
        let plan = format!(
            "Authorization: Bearer sample\r\n{}x-codex-exclude: tools,usage.attribution\r\n\
             x-codex-exclude-stream-fields: delta.sequence_number,reasoning.added.encrypted_content\r\n\
             session-id: {session}\r\nthread-id: {session}\r\nx-client-request-id: {session}\r\n\
             x-codex-installation-id: {installation}\r\nx-codex-window-id: {session}:0\r\n\
             x-codex-turn-metadata: {metadata}\r\nx-openai-internal-codex-responses-lite: true\r\n\
             x-codex-turn-state: previous\r\nchatgpt-account-id: account\r\n",
            codex()
        );
        let zen = format!(
            "Authorization: Bearer public\r\nUser-Agent: {}\r\n{}",
            opencode::FREE_USER_AGENT,
            free(&opencode::free_session())
        );
        assert_eq!(
            heads,
            [
                post("text/event-stream") + &plan,
                post("application/json") + &plan,
                post("text/event-stream") + &zen,
            ]
        );
    }

    #[test]
    fn catalog_headers() {
        let heads = capture(7, |base| catalog::openai_test_catalog(base, &key()));
        let head = |target: &str, accept: &str| {
            format!(
                "{target} HTTP/1.1\r\nAccept: {accept}\r\nContent-Type: application/json\r\n\
                 Authorization: Bearer sample\r\n"
            )
        };
        let api = format!("User-Agent: {USER_AGENT}\r\n");
        let plan = codex()
            + "OpenAI-Beta: responses_websockets=2026-02-06\r\nchatgpt-account-id: account\r\n";
        let list = format!("GET /models?client_version={}", codex_version());
        let json = "application/json";
        assert_eq!(
            heads,
            [
                head("GET /models", json) + &api,
                head("POST /chat/completions", json) + &api,
                head("POST /responses", json) + &api,
                head("POST /chat/completions", json) + &plan,
                head("POST /responses", json) + &plan,
                head(&list, json) + &plan,
                head("POST /responses", "text/event-stream") + &plan,
            ]
        );
    }

    #[test]
    fn usage_headers() {
        let heads = capture(3, |base| plan::codex_test_usage(base, &key()));
        let headers = format!(
            " HTTP/1.1\r\nAuthorization: Bearer sample\r\nAccept: application/json\r\n{}\
             OpenAI-Beta: codex-1\r\nchatgpt-account-id: account\r\n",
            codex()
        );
        let credits = "/backend-api/wham/rate-limit-reset-credits";
        assert_eq!(
            heads,
            [
                format!("GET /backend-api/wham/usage{headers}"),
                format!("GET {credits}{headers}"),
                format!("POST {credits}/consume{headers}Content-Type: application/json\r\n"),
            ]
        );
    }

    #[test]
    fn token_refresh_and_revoke_headers() {
        let heads = capture(3, enrollment::codex_test_grants);
        let post = |action: &str, kind: &str| {
            format!(
                "POST /oauth/{action} HTTP/1.1\r\nAccept: application/json\r\nContent-Type: {kind}\r\n\
                 User-Agent: {}\r\noriginator: codex_cli_rs\r\n",
                codex_user_agent()
            )
        };
        assert_eq!(
            heads,
            [
                post("token", "application/x-www-form-urlencoded"),
                post("token", "application/json"),
                post("revoke", "application/json"),
            ]
        );
    }
}
