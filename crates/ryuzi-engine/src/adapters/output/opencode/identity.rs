//! OpenCode endpoints and ordered request headers.

use super::super::{
    catalog::{
        encode_component,
        go::{Api, Model},
    },
    digest, history, profile,
};
use crate::application::{chat::Credential, retry::RequestTurn};
use crate::identity::{COMMAND, USER_AGENT};
use serde_json::Value;

pub(super) struct GoIdentity {
    project: String,
    fallback_session: String,
}

impl GoIdentity {
    pub(super) fn new() -> Self {
        let project = std::env::current_dir()
            .map(|root| digest::sha256_hex(profile::project_key(&root).as_bytes()))
            .unwrap_or_else(|_| history::new_session_id());
        Self {
            project,
            fallback_session: history::new_session_id(),
        }
    }

    pub(super) fn session<'a>(&'a self, turn: Option<&'a RequestTurn>) -> &'a str {
        turn.map_or(self.fallback_session.as_str(), |t| t.session_id.as_str())
    }

    pub(super) fn headers<'a>(
        &'a self,
        turn: Option<&'a RequestTurn>,
        route: &'a GoRoute,
        model: &Model,
        key: &'a Credential,
    ) -> Result<Vec<(&'static str, &'a str)>, &'static str> {
        let session = self.session(turn);
        let parent = turn.and_then(|t| t.parent_session_id.as_deref());
        let affinity = parent.unwrap_or(session);
        let mut headers = vec![
            ("Accept", "text/event-stream"),
            ("Content-Type", "application/json"),
            ("Content-Encoding", "gzip"),
            (route.auth.0, route.auth.1.as_str()),
        ];
        if let Some(grant) = &key.authorization {
            let org = grant["org_id"].as_str().ok_or(ORG_MISMATCH)?;
            for &name in model.org_headers.as_ref().map_err(|&why| why)? {
                headers.push((name, org));
            }
        }
        if let Some(betas) = route.betas.as_deref() {
            headers.extend([
                ("anthropic-version", "2023-06-01"),
                ("anthropic-beta", betas),
            ]);
        }
        headers.extend([
            ("User-Agent", USER_AGENT),
            ("x-opencode-client", COMMAND),
            ("x-opencode-project", &self.project),
            ("x-opencode-session-id", session),
        ]);
        if let Some(parent) = parent {
            headers.extend([
                ("x-opencode-parent-session-id", parent),
                ("x-parent-session-id", parent),
            ]);
        }
        headers.extend([
            ("x-session-affinity", affinity),
            ("X-Session-Id", affinity),
            ("x-opencode-session", affinity),
        ]);
        Ok(headers)
    }
}

const ORG_MISMATCH: &str = "OpenCode Go organization mismatch. Check access with /connect.";

/// Model headers overlay provider headers, and a later name wins regardless of case
/// (`core/src/model.ts L265`, `mergeHeaders`). Only retain canonical names whose
/// effective value is the grant's organization. The grant itself supplies the value at dispatch.
pub(super) fn org_headers(
    provider: &Value,
    id: &str,
    org: &str,
) -> Result<Vec<&'static str>, &'static str> {
    let mut names = Vec::new();
    let overlays = [provider, &provider["models"][id]];
    for allowed in ["x-opencode-org-id", "x-org-id"] {
        let effective = overlays
            .iter()
            .filter_map(|s| s["headers"].as_object())
            .flatten()
            .rfind(|(name, _)| name.eq_ignore_ascii_case(allowed));
        match effective {
            Some((_, value)) if value != org => return Err(ORG_MISMATCH),
            Some(_) => names.push(allowed),
            None => {}
        }
    }
    Ok(names)
}

pub(super) struct GoRoute {
    pub path: String,
    auth: (&'static str, String),
    betas: Option<String>,
}

pub(super) fn go_route(model: &Model, credential: &Credential, body: &Value) -> GoRoute {
    let key = credential.secret();
    match model.api {
        Api::ChatCompletions | Api::Responses => GoRoute {
            path: if model.api == Api::Responses {
                "/openai/v1/responses".into()
            } else {
                "/openai/v1/chat/completions".into()
            },
            auth: ("Authorization", format!("Bearer {key}")),
            betas: None,
        },
        Api::Messages => GoRoute {
            path: "/anthropic/v1/messages".into(),
            auth: if credential.is_plan() {
                ("Authorization", format!("Bearer {key}"))
            } else {
                ("x-api-key", key.into())
            },
            betas: Some(go_betas(body)),
        },
        Api::GenerateContent => GoRoute {
            path: format!(
                "/google/v1beta/models/{}:streamGenerateContent?alt=sse",
                encode_component(&model.id)
            ),
            auth: ("x-goog-api-key", key.into()),
            betas: None,
        },
    }
}

fn go_betas(body: &Value) -> String {
    let mut compact = body["context_management"]["edits"]
        .as_array()
        .is_some_and(|edits| !edits.is_empty());
    let mut output_config = false;
    let mut tools = false;
    for message in body["messages"].as_array().into_iter().flatten() {
        let system = message["role"] == "system";
        output_config |= system && message.get("output_config").is_some();
        for block in message["content"].as_array().into_iter().flatten() {
            compact |= block["type"] == "compaction";
            tools |= system
                && matches!(
                    block["type"].as_str(),
                    Some("tool_addition" | "tool_removal")
                );
        }
    }
    let thinking = &body["thinking"];
    let binding = thinking["type"] != "disabled" && !thinking["block_binding"].is_null();
    let mut betas = vec!["interleaved-thinking-2025-05-14"];
    for (needed, beta) in [
        (compact, "compact-2026-01-12"),
        (output_config, "mid-conversation-output-config-2026-07-01"),
        (tools, "inline-tools-2026-09-15"),
        (body.get("speed").is_some(), "fast-mode-2026-02-01"),
        (binding, "thinking-binding-controls-2026-08-01"),
    ] {
        if needed {
            betas.push(beta);
        }
    }
    betas.join(",")
}

pub(super) const CONSOLE: &str = "https://opencode.ai/console";
pub(super) const CLIENT_ID: &str = "opencode-cli";
pub(super) const DEVICE_CODE: &str = "/auth/device/code";
pub(super) const DEVICE_TOKEN: &str = "/auth/device/token";
pub(super) const USER: &str = "/api/user";
pub(super) const ORGS: &str = "/api/orgs";
pub(super) const CONFIG: &str = "/api/v2/config";
pub(super) const GO_WORKSPACE_USAGE: &str = "/zen/go/v1/usage";

pub(super) fn workspace_usage_headers<'a>(
    bearer: &'a str,
    org: &'a str,
) -> Vec<(&'static str, &'a str)> {
    let mut headers = console_headers(Some(bearer), None);
    headers.push(("x-opencode-org-id", org));
    headers
}

pub(super) fn console_headers<'a>(
    bearer: Option<&'a str>,
    org: Option<&'a str>,
) -> Vec<(&'static str, &'a str)> {
    let mut headers = vec![("Accept", "application/json"), ("User-Agent", USER_AGENT)];
    if let Some(bearer) = bearer {
        headers.push(("Authorization", bearer));
        if let Some(org) = org {
            headers.push(("x-org-id", org));
        }
    } else {
        headers.push(("Content-Type", "application/json"));
    }
    headers
}

pub(in crate::adapters::output) const GO_BASE: &str = "https://opencode.ai/inference/go";
pub(in crate::adapters::output) const GO_MODELS: &str = "/v1/models";
pub(in crate::adapters::output) const GO_CATALOG_HEADERS: [(&str, &str); 2] =
    [("Accept", "application/json"), ("User-Agent", USER_AGENT)];

const GO_USAGE_PATH: &str = "/inference/go/v1/usage";

pub(in crate::adapters::output) fn go_usage_origin() -> String {
    #[cfg(feature = "testing")]
    if let Some(port) = std::env::var("RYUZI_TEST_GO_USAGE_PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
    {
        return format!("http://127.0.0.1:{port}");
    }
    "https://opencode.ai".into()
}

pub(in crate::adapters::output) fn go_usage_request<'a>(
    bearer: &'a str,
    org: Option<&'a str>,
) -> (&'static str, Vec<(&'static str, &'a str)>) {
    if let Some(org) = org {
        return (GO_WORKSPACE_USAGE, workspace_usage_headers(bearer, org));
    }
    (
        GO_USAGE_PATH,
        vec![
            ("Accept", "application/json"),
            ("Authorization", bearer),
            ("User-Agent", USER_AGENT),
        ],
    )
}

pub(in crate::adapters::output) const ZEN_BASE: &str = "https://opencode.ai/zen/v1";
pub(super) const MESSAGES_BASE: &str = "https://opencode.ai/inference";
pub(in crate::adapters::output) const FREE_BASE: &str = "https://opencode.ai/inference/v1";
pub(in crate::adapters::output) const DECLARED_OPENAI_BASE: &str =
    "https://opencode.ai/inference/openai/v1";
pub(in crate::adapters::output) const DECLARED_ANTHROPIC_BASE: &str =
    "https://opencode.ai/inference/anthropic/v1";
pub(in crate::adapters::output) const PUBLIC_KEY: &str = "public";
pub(in crate::adapters::output) const FREE_USER_AGENT: &str = "opencode/latest/2.0.26/cli";

pub(in crate::adapters::output) fn free_headers(session: &str) -> [(&'static str, &str); 7] {
    [
        ("User-Agent", FREE_USER_AGENT),
        ("x-opencode-client", "cli"),
        ("x-opencode-session", session),
        ("x-opencode-session-id", session),
        ("x-session-affinity", session),
        ("x-session-id", session),
        ("x-opencode-project", "global"),
    ]
}

pub(in crate::adapters::output) fn catalog_headers(
    authorization: &str,
    stream: bool,
) -> Vec<(&str, &str)> {
    let accept = if stream {
        "text/event-stream"
    } else {
        "application/json"
    };
    vec![
        ("Accept", accept),
        ("Content-Type", "application/json"),
        ("Authorization", authorization),
        ("User-Agent", USER_AGENT),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::adapters::output::catalog::tests::{serve, WireRequest};
    use crate::adapters::output::openai::responses::{self, Access};
    use crate::application::retry::Streaming;
    use crate::identity::USER_AGENT;

    const AGENT: &str = "User-Agent: opencode/latest/2.0.26/cli\r\n";
    const AUTH: &str = "Authorization: Bearer public\r\n";
    const JSON: &str = "Accept: application/json\r\nContent-Type: application/json\r\n";
    const STREAM: &str = "Accept: text/event-stream\r\nContent-Type: application/json\r\n";
    const VERSION: &str = "anthropic-version: 2023-06-01\r\n";

    #[test]
    fn go_messages_only_adds_betas_for_features_in_the_body() {
        use serde_json::json;
        let base = "interleaved-thinking-2025-05-14";
        let compact = "compact-2026-01-12";
        for (body, beta) in [
            (json!({"context_management":{"edits":[{}]}}), compact),
            (
                json!({"messages":[{"content":[{"type":"compaction"}]}]}),
                compact,
            ),
            (
                json!({"messages":[{"role":"system","output_config":{}}]}),
                "mid-conversation-output-config-2026-07-01",
            ),
            (
                json!({"messages":[{"role":"system","content":[{"type":"tool_removal"}]}]}),
                "inline-tools-2026-09-15",
            ),
            (
                json!({"messages":[{"role":"system","content":[{"type":"tool_addition"}]}]}),
                "inline-tools-2026-09-15",
            ),
            (json!({"speed":"fast"}), "fast-mode-2026-02-01"),
            (
                json!({"thinking":{"type":"enabled","block_binding":{}}}),
                "thinking-binding-controls-2026-08-01",
            ),
        ] {
            assert_eq!(identity::go_betas(&body), format!("{base},{beta}"));
        }
        assert_eq!(
            identity::go_betas(&json!({"context_management":{"edits":[]},
            "messages":[{"role":"user","output_config":{},"content":[{"type":"tool_addition"}]}],
            "thinking":{"type":"disabled","block_binding":{}}})),
            base
        );
    }

    fn session_headers(id: &str) -> String {
        format!(
            "x-opencode-client: cli\r\nx-opencode-session: {id}\r\n\
             x-opencode-session-id: {id}\r\nx-session-affinity: {id}\r\n\
             x-session-id: {id}\r\nx-opencode-project: global\r\n"
        )
    }

    fn check(request: &WireRequest, host: &str, target: &str, headers: &str) {
        assert_eq!(request.line, format!("{target} HTTP/1.1\r\n"));
        let tail = if request.body.is_null() {
            "Connection: close".to_owned()
        } else {
            format!("Content-Length: {}", request.body.to_string().len())
        };
        let mut expected = format!("{headers}Host: {host}\r\n{tail}\r\n");
        if matches!(
            target,
            "POST /inference/v1/messages" | "POST /inference/v1/chat/completions"
        ) {
            expected = expected
                .lines()
                .map(|line| {
                    let (name, value) = line.split_once(':').unwrap();
                    format!("{}:{value}\r\n", name.to_ascii_lowercase())
                })
                .collect();
        }
        assert_eq!(request.head, expected);
    }

    fn request() -> Request {
        Request {
            model: "fixture".into(),
            messages: vec![Message::User("hello".into())],
            tools: vec![],
            context: Default::default(),
        }
    }

    fn stream(provider: impl Provider) {
        provider
            .stream(
                &request(),
                &Credential::api_key("public"),
                &mut |_| {},
                &mut |_| {},
                &Interrupt::default(),
            )
            .unwrap();
    }

    #[test]
    fn free_messages() {
        let reply = concat!(
            "data: {\"type\":\"message_start\",\"message\":{}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"OK\"}}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n"
        );
        let (endpoint, worker) = serve(vec![("200 OK", "text/event-stream", reply.into())]);
        let host = endpoint.host_header();
        let client = Anthropic::new(|key| {
            (key == "ANTHROPIC_BASE_URL").then(|| format!("http://{host}/inference"))
        });
        stream(client.opencode_free("session".into()));
        check(
            &worker.join().unwrap()[0],
            &host,
            "POST /inference/v1/messages",
            &format!("{JSON}{VERSION}{AUTH}{AGENT}{}", session_headers("session")),
        );
    }

    #[test]
    fn free_chat() {
        let reply = "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"OK\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
        let (endpoint, worker) = serve(vec![("200 OK", "text/event-stream", reply.into())]);
        let host = endpoint.host_header();
        let client = OpenAi::new(|key| {
            (key == "OPENAI_BASE_URL").then(|| format!("http://{host}/inference/v1"))
        });
        stream(client.opencode_free("session".into()));
        check(
            &worker.join().unwrap()[0],
            &host,
            "POST /inference/v1/chat/completions",
            &format!("{JSON}{AGENT}{AUTH}{}", session_headers("session")),
        );
    }

    #[test]
    fn free_responses() {
        let (endpoint, worker) = serve(vec![("200 OK", "application/json", "{}".into())]);
        let host = endpoint.host_header();
        responses::test_responses(
            &format!("http://{host}/inference/v1"),
            &request(),
            Access::Zen,
            &Interrupt::default(),
            Streaming::On,
        );
        check(
            &worker.join().unwrap()[0],
            &host,
            "POST /inference/v1/responses",
            &format!("{STREAM}{AUTH}{AGENT}{}", session_headers(&free_session())),
        );
    }

    const MODELS: &str = r#"{"data":[
        {"id":"a","free":true,"format":"chat"},
        {"id":"b","free":true,"format":"messages"},
        {"id":"c","free":true,"format":"responses"}
    ]}"#;

    fn check_models(request: &WireRequest, host: &str) {
        check(
            request,
            host,
            "GET /api/models",
            &format!("{JSON}{AUTH}User-Agent: {USER_AGENT}\r\n"),
        );
    }

    #[test]
    fn model_list() {
        let (endpoint, worker) = serve(vec![("200 OK", "application/json", MODELS.into())]);
        catalog::exercise_zen(&endpoint, &[]);
        check_models(&worker.join().unwrap()[0], &endpoint.host_header());
    }

    #[test]
    fn zen_probes() {
        let json = |body: &str| ("200 OK", "application/json", body.to_owned());
        let (endpoint, worker) = serve(vec![
            json(MODELS),
            json(r#"{"choices":[{"message":{"content":"OK"}}]}"#),
            json(r#"{"content":[{"type":"text","text":"OK"}]}"#),
            json(r#"{"output":[{"content":[{"type":"output_text","text":"OK"}]}]}"#),
        ]);
        catalog::exercise_zen(&endpoint, &["--test-all"]);
        let requests = worker.join().unwrap();
        let host = endpoint.host_header();
        check_models(&requests[0], &host);
        let headers = format!("{STREAM}{AUTH}User-Agent: {USER_AGENT}\r\n");
        check(&requests[1], &host, "POST /api/chat/completions", &headers);
        check(
            &requests[2],
            &host,
            "POST /api/messages",
            &format!("{headers}{VERSION}"),
        );
        check(&requests[3], &host, "POST /api/responses", &headers);
    }
}
