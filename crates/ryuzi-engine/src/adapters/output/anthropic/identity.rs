//! Anthropic request headers, endpoints and subscription registration.

use serde_json::Value;

use crate::adapters::output::opencode;
use crate::comparator::{RUNTIME_VERSION, SDK_PACKAGE_VERSION, USER_AGENT as PLAN_USER_AGENT};
use crate::identity::USER_AGENT;

/// The Messages API version the request and stream follow.
const API_VERSION: &str = "2023-06-01";
const OAUTH_BETA: &str = "oauth-2025-04-20";
pub(in crate::adapters::output) const VERSION_HEADER: (&str, &str) =
    ("anthropic-version", API_VERSION);

/// The base URL of the Anthropic API, which requests go to when `ANTHROPIC_BASE_URL` is unset.
pub(in crate::adapters::output) const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
pub(in crate::adapters::output) const MODELS: &str = "/v1/models";
pub(in crate::adapters::output) const MESSAGES: &str = "/v1/messages";
pub(in crate::adapters::output) const PLAN_MESSAGES: &str = "/v1/messages?beta=true";
pub(super) const COUNT_TOKENS: &str = "/v1/messages/count_tokens";
pub(super) const BOOTSTRAP: &str = "/api/claude_cli/bootstrap";
pub(in crate::adapters::output) const USAGE: &str = "/api/oauth/usage?cedar_ember=1";
pub(in crate::adapters::output) const SETTINGS: &str = "/v1/settings";

pub(in crate::adapters::output) fn organization_usage(organization: &str) -> String {
    format!("/v1/organizations/{organization}/usage")
}

pub(in crate::adapters::output) const CLAUDE_CLIENT: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
pub(in crate::adapters::output) const CLAUDE_SCOPES: &str = "org:create_api_key user:profile user:inference user:sessions:claude_code user:mcp_servers user:file_upload user:plugins user:privacy_consents:write";
/// Where a Claude manual sign-in sends the browser: the service's own page,
/// which shows the code as `code#state` for the person to paste.
pub(in crate::adapters::output) const CLAUDE_MANUAL_REDIRECT: &str =
    "https://platform.claude.com/oauth/code/callback";
pub(in crate::adapters::output) const CLAUDE_AUTHORIZE: &str =
    "https://claude.com/cai/oauth/authorize";
pub(in crate::adapters::output) const CLAUDE_ISSUER: &str = "https://platform.claude.com";
pub(in crate::adapters::output) const CLAUDE_TOKEN: &str = "/v1/oauth/token";
pub(in crate::adapters::output) const CLAUDE_HOST: &str = "localhost";
pub(in crate::adapters::output) const CLAUDE_PORT: u16 = 0;
pub(in crate::adapters::output) const CLAUDE_CALLBACK: &str = "callback";
pub(in crate::adapters::output) const CLAUDE_CODE: (&str, &str) = ("code", "true");
pub(in crate::adapters::output) const INFERENCE_SCOPE: &str = "user:inference";

pub(in crate::adapters::output) fn revoke_path(token_path: &str) -> String {
    format!("{token_path}/revoke")
}

/// The headers the adapter or the HTTP client sets itself, which a custom header cannot repeat.
pub(super) const OWN_HEADERS: [&str; 9] = [
    "Accept",
    "Content-Type",
    "User-Agent",
    "anthropic-version",
    "x-api-key",
    "Host",
    "Content-Length",
    "Transfer-Encoding",
    "Connection",
];

type Headers<'a> = Vec<(&'a str, &'a str)>;

pub(super) enum Lane<'a> {
    Key {
        key: &'a str,
        beta: Option<&'a str>,
    },
    Plan {
        authorization: &'a str,
        session: &'a str,
        request_id: &'a str,
        beta: &'a str,
    },
    Free {
        authorization: &'a str,
        session: &'a str,
        beta: Option<&'a str>,
    },
}

pub(super) fn messages_headers<'a>(lane: Lane<'a>, custom: &'a [(String, String)]) -> Headers<'a> {
    let mut headers = vec![
        ("Accept", "application/json"),
        ("Content-Type", "application/json"),
        VERSION_HEADER,
    ];
    match lane {
        Lane::Plan {
            authorization,
            session,
            request_id,
            beta,
        } => {
            headers.push(("Authorization", authorization));
            headers.push(("anthropic-beta", beta));
            headers.push(("User-Agent", PLAN_USER_AGENT));
            headers.push(("anthropic-dangerous-direct-browser-access", "true"));
            headers.push(("x-app", "cli"));
            headers.push(("x-stainless-runtime-version", RUNTIME_VERSION));
            headers.push(("x-stainless-package-version", SDK_PACKAGE_VERSION));
            headers.push(("x-stainless-runtime", "node"));
            headers.push(("x-stainless-lang", "js"));
            headers.push(("x-stainless-arch", stainless_arch()));
            headers.push(("x-stainless-os", stainless_os()));
            headers.push(("x-stainless-timeout", "600"));
            headers.push(("x-stainless-retry-count", "0"));
            headers.push(("x-claude-code-session-id", session));
            headers.push(("x-client-request-id", request_id));
            headers.push(("accept-encoding", "gzip, deflate, br"));
            headers.push(("connection", "keep-alive"));
        }
        Lane::Free {
            authorization,
            session,
            beta,
        } => {
            headers.push(("Authorization", authorization));
            headers.extend(opencode::identity::free_headers(session));
            if let Some(beta) = beta {
                headers.push(("anthropic-beta", beta));
            }
        }
        Lane::Key { key, beta } => {
            headers.push(("User-Agent", USER_AGENT));
            headers.push(("x-api-key", key));
            if let Some(beta) = beta {
                headers.push(("anthropic-beta", beta));
            }
        }
    }
    append_custom(&mut headers, custom);
    headers
}

pub(super) fn count_headers<'a>(key: &'a str, custom: &'a [(String, String)]) -> Headers<'a> {
    let mut headers = vec![
        ("Content-Type", "application/json"),
        VERSION_HEADER,
        ("User-Agent", USER_AGENT),
        ("x-api-key", key),
    ];
    append_custom(&mut headers, custom);
    headers
}

fn append_custom<'a>(headers: &mut Headers<'a>, custom: &'a [(String, String)]) {
    headers.extend(
        custom
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    );
}

pub(in crate::adapters::output) fn catalog_headers(
    auth: &str,
    plan: bool,
    stream: bool,
) -> Headers<'_> {
    let accept = if stream {
        "text/event-stream"
    } else {
        "application/json"
    };
    let mut headers = vec![("Accept", accept), ("Content-Type", "application/json")];
    if plan {
        headers.push(("User-Agent", PLAN_USER_AGENT));
        headers.push(("Authorization", auth));
        headers.push(("anthropic-beta", plan_catalog_beta()));
        headers.push(("anthropic-dangerous-direct-browser-access", "true"));
        headers.push(("x-app", "cli"));
    } else {
        headers.push(("User-Agent", USER_AGENT));
        headers.push(("x-api-key", auth));
    }
    headers.push(VERSION_HEADER);
    headers
}

pub(super) fn bootstrap_headers(bearer: &str) -> Headers<'_> {
    vec![
        ("Authorization", bearer),
        ("Accept", "application/json"),
        ("User-Agent", PLAN_USER_AGENT),
        ("anthropic-beta", OAUTH_BETA),
    ]
}

pub(in crate::adapters::output) fn usage_headers(bearer: &str, beta: bool) -> Headers<'_> {
    let mut headers = vec![
        ("Authorization", bearer),
        ("Accept", "application/json"),
        ("User-Agent", PLAN_USER_AGENT),
    ];
    if beta {
        headers.push(("anthropic-beta", OAUTH_BETA));
    }
    headers.push(VERSION_HEADER);
    headers
}

/// Both grants and revocation send JSON with the same client identity.
pub(in crate::adapters::output) fn token_headers() -> Headers<'static> {
    vec![
        ("Accept", "application/json"),
        ("Content-Type", "application/json"),
        ("User-Agent", PLAN_USER_AGENT),
    ]
}

fn stainless_arch() -> &'static str {
    stainless_arch_name(std::env::consts::ARCH)
}

pub(super) fn stainless_arch_name(arch: &str) -> &'static str {
    match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "other",
    }
}

fn stainless_os() -> &'static str {
    stainless_os_name(std::env::consts::OS)
}

pub(super) fn stainless_os_name(os: &str) -> &'static str {
    match os {
        "macos" => "MacOS",
        "windows" => "Windows",
        "linux" => "Linux",
        "freebsd" => "FreeBSD",
        _ => "Other",
    }
}

fn canonical_claude_model(model: &str) -> String {
    let lower = model.to_ascii_lowercase();
    let without_bracket = match lower.rfind('[') {
        Some(at) if lower.ends_with(']') => &lower[..at],
        _ => lower.as_str(),
    };
    without_bracket
        .rsplit('/')
        .next()
        .unwrap_or(without_bracket)
        .to_owned()
}

fn body_has_mid_conversation_system(body: &Value) -> bool {
    let Some(messages) = body.get("messages").and_then(Value::as_array) else {
        return false;
    };
    let mut saw_user = false;
    for message in messages {
        match message["role"].as_str() {
            Some("user") => saw_user = true,
            Some("system") if saw_user => return true,
            _ => {}
        }
    }
    false
}

/// Whether a system block, a tool or a message's content block asks for the one-hour cache time,
/// the only case the comparator sends `extended-cache-ttl` for.
pub(super) fn body_has_one_hour_cache(body: &Value) -> bool {
    fn blocks(list: &Value) -> impl Iterator<Item = &Value> {
        list.as_array().into_iter().flatten()
    }
    blocks(&body["system"])
        .chain(blocks(&body["tools"]))
        .chain(blocks(&body["messages"]).flat_map(|message| blocks(&message["content"])))
        .any(|block| block["cache_control"]["ttl"].as_str() == Some("1h"))
}

/// The shape-matched `anthropic-beta` set Claude Code 2.1.337 sends, in its builder's order
/// (AUDIT.md M4; the recorded order in fixtures/print/json-result.json): the base list, then
/// `claude-code` for an agentic Haiku request, then the per-request flags. The full static
/// superset includes flags this build does not carry and omits newer ones; the set is selected
/// from the request shape instead. `mid-conversation-system` is generally available and never
/// sent.
pub(super) fn select_plan_beta(model: &str, body: &Value) -> String {
    let canonical = canonical_claude_model(model);
    let haiku = canonical.contains("haiku");
    let heavy = canonical.starts_with("claude-opus") || canonical.starts_with("claude-sonnet");
    let sonnet5 = canonical == "claude-sonnet-5" || canonical.starts_with("claude-sonnet-5-");
    let has_tools = body
        .get("tools")
        .and_then(Value::as_array)
        .is_some_and(|tools| !tools.is_empty());
    let has_system = match body.get("system") {
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Array(blocks)) => !blocks.is_empty(),
        _ => false,
    };
    let full_agent = has_tools && has_system;
    let mid_conversation = body_has_mid_conversation_system(body);
    let structured = body["output_config"]["format"]["type"].as_str() == Some("json_schema")
        || body.get("response_format").is_some_and(Value::is_object);
    let fast = body["speed"].as_str() == Some("fast");
    let visible_thinking = !matches!(
        body["thinking"]["display"].as_str(),
        Some("summarized" | "updates")
    );

    let mut flags: Vec<&'static str> = Vec::new();
    let mut add = |flag: &'static str| {
        if !flags.contains(&flag) {
            flags.push(flag);
        }
    };
    if !haiku {
        add("claude-code-20250219");
    }
    add(OAUTH_BETA);
    if model.to_ascii_lowercase().contains("[1m]") {
        add("context-1m-2025-08-07");
    }
    add("interleaved-thinking-2025-05-14");
    if visible_thinking {
        add("redact-thinking-2026-02-12");
    }
    add("context-management-2025-06-27");
    if structured {
        add("structured-outputs-2025-12-15");
    }
    add("prompt-caching-scope-2026-01-05");
    // Open point, not built: whether the comparator leaves it off its own Haiku helper requests.
    if haiku {
        add("claude-code-20250219");
    }
    if canonical == "claude-opus-5-5" || canonical.contains("fable-5-1") {
        add("per-turn-control-2026-07-01");
    }
    if !sonnet5 && (heavy || mid_conversation) {
        add("mid-conversation-tool-changes-2026-07-01");
    }
    if heavy {
        add("inline-tools-2026-09-15");
    }
    if heavy || full_agent {
        add("advisor-tool-2026-03-01");
    }
    add("thinking-token-count-2026-05-13");
    if heavy {
        add("advanced-tool-use-2025-11-20");
        add("effort-2025-11-24");
    }
    if fast {
        add("fast-mode-2026-02-01");
    }
    if body_has_one_hour_cache(body) {
        add("extended-cache-ttl-2025-04-11");
    }
    if full_agent {
        add("cache-diagnosis-2026-04-07");
    }
    flags.join(",")
}

/// The minimal beta set for subscription catalog requests (no model/tools/
/// system shape). Matches `select_plan_beta("", &json!({}))`.
pub(super) fn plan_catalog_beta() -> &'static str {
    "claude-code-20250219,oauth-2025-04-20,interleaved-thinking-2025-05-14,redact-thinking-2026-02-12,context-management-2025-06-27,prompt-caching-scope-2026-01-05,thinking-token-count-2026-05-13"
}

#[cfg(test)]
mod tests {
    use super::super::client::custom_headers;
    use super::super::request::Outbound;
    use super::super::subscription::fetch_plan_account_uuid;
    use super::super::Anthropic;
    use super::{stainless_arch_name, stainless_os_name, Value};
    use crate::adapters::output::catalog::tests::{serve, WireRequest};
    use crate::adapters::output::http::Endpoint;
    use crate::adapters::output::{catalog, enrollment, opencode, plan};
    use crate::application::chat::{Credential, Provider};
    use crate::application::retry::Interrupt;
    use crate::domain::context::Context;
    use crate::domain::session::Message;
    use crate::{comparator, identity};
    use serde_json::json;

    const BASE_BETA: &str = "claude-code-20250219,oauth-2025-04-20,interleaved-thinking-2025-05-14,redact-thinking-2026-02-12,context-management-2025-06-27,prompt-caching-scope-2026-01-05,thinking-token-count-2026-05-13";

    fn reply(value: Value) -> (&'static str, &'static str, String) {
        ("200 OK", "application/json", value.to_string())
    }

    fn check(request: &WireRequest, host: &str, headers: &[(&str, &str)]) {
        let mut expected = String::new();
        for (name, value) in headers {
            expected.push_str(&format!("{name}: {value}\r\n"));
        }
        expected.push_str(&format!("Host: {host}\r\n"));
        if request.body.is_null() {
            expected.push_str("Connection: close\r\n");
        } else {
            let length = request.body.to_string().len();
            expected.push_str(&format!("Content-Length: {length}\r\n"));
        }
        assert_eq!(request.head, expected);
    }

    #[test]
    fn messages() {
        let stream = || {
            ("200 OK", "text/event-stream", concat!(
                "data: {\"type\":\"message_start\",\"message\":{}}\n\n",
                "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
                "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"OK\"}}\n\n",
                "data: {\"type\":\"message_stop\"}\n\n"
            ).into())
        };
        let (endpoint, worker) = serve(vec![stream(), stream(), stream()]);
        let host = endpoint.host_header();
        let mut key = Anthropic::new(|_| None);
        key.betas = Some("test-beta".into());
        key.custom_headers = custom_headers("X-First: one\nX-Last: two");
        let mut plan = key.subscription();
        plan.bootstrap_account_uuid = Some("fixture".into());
        let mut free = Anthropic::new(|_| None).opencode_free("session".into());
        free.betas = Some("test-beta".into());
        for mut client in [key, plan, free] {
            // Use the same plain HTTP transport to observe adapter order and casing.
            client.endpoint = Ok(Endpoint::parse(&format!("http://{host}")).unwrap());
            client
                .send(
                    &Outbound {
                        search: None,
                        model: "fixture",
                        messages: &[Message::User("hello".into())],
                        tools: &[],
                        context: &Context::default(),
                    },
                    &Credential::api_key("synthetic"),
                    &mut |_| {},
                    &mut |_| {},
                    &Interrupt::default(),
                )
                .unwrap();
        }
        let requests = worker.join().unwrap();
        check(
            &requests[0],
            &host,
            &[
                ("Accept", "application/json"),
                ("Content-Type", "application/json"),
                ("anthropic-version", "2023-06-01"),
                ("User-Agent", identity::USER_AGENT),
                ("x-api-key", "synthetic"),
                ("anthropic-beta", "test-beta"),
                ("X-First", "one"),
                ("X-Last", "two"),
            ],
        );
        let plan = &requests[1];
        let user: Value =
            serde_json::from_str(plan.body["metadata"]["user_id"].as_str().unwrap()).unwrap();
        let session = user["session_id"].as_str().unwrap();
        let id = plan
            .head
            .lines()
            .find_map(|line| line.strip_prefix("x-client-request-id: "))
            .unwrap();
        let uuid = regex::Regex::new(
            "^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$",
        )
        .unwrap();
        assert!(uuid.is_match(id) && uuid.is_match(session));
        assert_ne!(id, session);
        check(
            plan,
            &host,
            &[
                ("Accept", "application/json"),
                ("Content-Type", "application/json"),
                ("anthropic-version", "2023-06-01"),
                ("Authorization", "Bearer synthetic"),
                ("anthropic-beta", BASE_BETA),
                ("User-Agent", comparator::USER_AGENT),
                ("anthropic-dangerous-direct-browser-access", "true"),
                ("x-app", "cli"),
                ("x-stainless-runtime-version", comparator::RUNTIME_VERSION),
                (
                    "x-stainless-package-version",
                    comparator::SDK_PACKAGE_VERSION,
                ),
                ("x-stainless-runtime", "node"),
                ("x-stainless-lang", "js"),
                (
                    "x-stainless-arch",
                    stainless_arch_name(std::env::consts::ARCH),
                ),
                ("x-stainless-os", stainless_os_name(std::env::consts::OS)),
                ("x-stainless-timeout", "600"),
                ("x-stainless-retry-count", "0"),
                ("x-claude-code-session-id", session),
                ("x-client-request-id", id),
                ("accept-encoding", "gzip, deflate, br"),
                ("connection", "keep-alive"),
            ],
        );
        check(
            &requests[2],
            &host,
            &[
                ("Accept", "application/json"),
                ("Content-Type", "application/json"),
                ("anthropic-version", "2023-06-01"),
                ("Authorization", "Bearer synthetic"),
                ("User-Agent", opencode::FREE_USER_AGENT),
                ("x-opencode-client", "cli"),
                ("x-opencode-session", "session"),
                ("x-opencode-session-id", "session"),
                ("x-session-affinity", "session"),
                ("x-session-id", "session"),
                ("x-opencode-project", "global"),
                ("anthropic-beta", "test-beta"),
            ],
        );
    }

    #[test]
    fn count_and_bootstrap() {
        let (endpoint, worker) = serve(vec![
            reply(json!({"input_tokens":1})),
            reply(json!({"oauth_account":{"account_uuid":"fixture"}})),
        ]);
        let host = endpoint.host_header();
        let mut client = Anthropic::new(|_| None);
        client.custom_headers = custom_headers("X-Extra: test");
        client.endpoint = Ok(endpoint);
        client
            .count_tokens(
                "fixture",
                &[],
                &[],
                &Credential::api_key("synthetic"),
                &Interrupt::default(),
                None,
            )
            .unwrap();
        fetch_plan_account_uuid("synthetic", None, client.endpoint.as_ref().ok());
        let requests = worker.join().unwrap();
        check(
            &requests[0],
            &host,
            &[
                ("Content-Type", "application/json"),
                ("anthropic-version", "2023-06-01"),
                ("User-Agent", identity::USER_AGENT),
                ("x-api-key", "synthetic"),
                ("X-Extra", "test"),
            ],
        );
        check(
            &requests[1],
            &host,
            &[
                ("Authorization", "Bearer synthetic"),
                ("Accept", "application/json"),
                ("User-Agent", comparator::USER_AGENT),
                ("anthropic-beta", "oauth-2025-04-20"),
            ],
        );
    }

    #[test]
    fn models() {
        let list = || reply(json!({"data":[{"id":"fixture"}]}));
        let probe = || reply(json!({"content":[{"type":"text","text":"OK"}]}));
        let (endpoint, worker) = serve(vec![list(), probe(), list(), probe()]);
        catalog::exercise_anthropic(&endpoint);
        let host = endpoint.host_header();
        let requests = worker.join().unwrap();
        for request in &requests[..2] {
            check(
                request,
                &host,
                &[
                    ("Accept", "application/json"),
                    ("Content-Type", "application/json"),
                    ("User-Agent", identity::USER_AGENT),
                    ("x-api-key", "synthetic"),
                    ("anthropic-version", "2023-06-01"),
                ],
            );
        }
        for request in &requests[2..] {
            check(
                request,
                &host,
                &[
                    ("Accept", "application/json"),
                    ("Content-Type", "application/json"),
                    ("User-Agent", comparator::USER_AGENT),
                    ("Authorization", "Bearer synthetic"),
                    ("anthropic-beta", BASE_BETA),
                    ("anthropic-dangerous-direct-browser-access", "true"),
                    ("x-app", "cli"),
                    ("anthropic-version", "2023-06-01"),
                ],
            );
        }
    }

    #[test]
    fn usage_and_plan() {
        let (endpoint, worker) = serve(vec![
            reply(json!({"error":"fallback"})),
            reply(json!({"organization_id":"fixture"})),
            reply(json!({})),
        ]);
        let host = endpoint.host_header();
        plan::exercise_anthropic(endpoint);
        let requests = worker.join().unwrap();
        check(
            &requests[0],
            &host,
            &[
                ("Authorization", "Bearer synthetic"),
                ("Accept", "application/json"),
                ("User-Agent", comparator::USER_AGENT),
                ("anthropic-beta", "oauth-2025-04-20"),
                ("anthropic-version", "2023-06-01"),
            ],
        );
        for request in &requests[1..] {
            check(
                request,
                &host,
                &[
                    ("Authorization", "Bearer synthetic"),
                    ("Accept", "application/json"),
                    ("User-Agent", comparator::USER_AGENT),
                    ("anthropic-version", "2023-06-01"),
                ],
            );
        }
    }

    #[test]
    fn token_refresh_revoke() {
        let (endpoint, worker) = serve(vec![reply(json!({})); 3]);
        let host = endpoint.host_header();
        enrollment::exercise_anthropic(&format!("http://{host}"));
        for request in worker.join().unwrap() {
            check(
                &request,
                &host,
                &[
                    ("Accept", "application/json"),
                    ("Content-Type", "application/json"),
                    ("User-Agent", comparator::USER_AGENT),
                ],
            );
        }
    }
}
