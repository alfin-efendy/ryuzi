//! OpenCode endpoints and ordered request headers.

use crate::identity::USER_AGENT;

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

pub(in crate::adapters::output) const GO_USAGE_PATH: &str = "/inference/go/v1/usage";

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

pub(in crate::adapters::output) fn go_usage_headers(bearer: &str) -> [(&str, &str); 3] {
    [
        ("Accept", "application/json"),
        ("Authorization", bearer),
        ("User-Agent", USER_AGENT),
    ]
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
