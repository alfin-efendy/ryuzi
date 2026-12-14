//! A single approved web search via Exa's MCP endpoint.
use std::io::Read;
use std::net::{IpAddr, Shutdown, SocketAddr};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use url::{Position, Url};

use super::http::{self, Endpoint, Failure};
use crate::application::retry::Interrupt;
use crate::application::tools::web_search::{Domains, Hit, Search, LIMIT};

const INVALID_URL: &str =
    "RYUZI_EXA_URL must use HTTP with a loopback IP address and no user info or fragment.";
const REQUEST_ID: u64 = 1;
const FAILED: &str = "The request to Exa failed.";
const INVALID: &str = "Exa returned an invalid search response.";
const MAX_BODY: u64 = 256 * 1024;

pub(super) fn search(search: &Search<'_>, interrupt: &Interrupt) -> Result<Vec<Hit>, String> {
    let url = match std::env::var("RYUZI_EXA_URL") {
        Ok(url) => Some(url),
        Err(std::env::VarError::NotPresent) => None,
        Err(_) => return Err(INVALID_URL.into()),
    };
    let key = std::env::var("EXA_API_KEY")
        .ok()
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty());
    search_with(
        search,
        interrupt,
        url.as_deref(),
        key,
        Duration::from_secs(25),
    )
}

// Check the literal before URL parsing can expand shorthand IPv4 addresses.
fn loopback_http(address: &str) -> bool {
    let Some((scheme, rest)) = address.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let ip = authority
        .parse::<SocketAddr>()
        .map(|socket| socket.ip())
        .or_else(|_| authority.trim_matches(['[', ']']).parse::<IpAddr>());
    scheme.eq_ignore_ascii_case("http") && ip.is_ok_and(|ip| ip.is_loopback())
}

fn endpoint(address: Option<&str>, advanced: bool) -> Result<(Endpoint, String), String> {
    if address.is_some_and(|url| !loopback_http(url)) {
        return Err(INVALID_URL.into());
    }
    let address = address.unwrap_or("https://mcp.exa.ai/mcp");
    let mut url = Url::parse(address).map_err(|_| INVALID_URL)?;
    if url.fragment().is_some() {
        return Err(INVALID_URL.into());
    }
    let endpoint = Endpoint::parse(&url[..Position::BeforePath]).ok_or(INVALID_URL)?;
    if advanced {
        url.query_pairs_mut()
            .append_pair("tools", "web_search_advanced_exa");
    }
    Ok((endpoint, url[Position::BeforePath..].into()))
}

fn search_with(
    search: &Search<'_>,
    interrupt: &Interrupt,
    url: Option<&str>,
    key: Option<String>,
    timeout: Duration,
) -> Result<Vec<Hit>, String> {
    let deadline = Instant::now() + timeout;
    let advanced = search.domains.is_some();
    let (endpoint, target) = endpoint(url, advanced)?;
    if key
        .as_ref()
        .is_some_and(|key| key.chars().any(char::is_control))
    {
        return Err("EXA_API_KEY is not a valid header value.".into());
    }
    let mut arguments = json!({"query":search.query,"numResults":LIMIT});
    match &search.domains {
        Some(Domains::Allowed(names)) => arguments["includeDomains"] = json!(names),
        Some(Domains::Blocked(names)) => arguments["excludeDomains"] = json!(names),
        None => {}
    }
    let name = if advanced {
        "web_search_advanced_exa"
    } else {
        "web_search_exa"
    };
    let body = json!({"jsonrpc":"2.0","id":REQUEST_ID,"method":"tools/call","params":{"name":name,"arguments":arguments}}).to_string();

    // DNS and connect can block before a socket exists. A late connection must
    // close before writing, even after the Turn has returned or timed out.
    let (tx, rx) = mpsc::channel();
    let stop = Interrupt::default();
    let cancel = stop.clone();
    let wake = tx.clone();
    interrupt.on_set(Box::new(move || {
        cancel.set();
        let _ = wake.send(Err("Web search cancelled.".into()));
    }));
    let request = stop.clone();
    std::thread::spawn(move || {
        if request.is_set() {
            return;
        }
        let mut headers = vec![
            ("Content-Type", "application/json"),
            ("Accept", "application/json, text/event-stream"),
            ("User-Agent", concat!("ryuzi/", env!("CARGO_PKG_VERSION"))),
        ];
        if let Some(key) = key.as_deref() {
            headers.push(("x-api-key", key));
        }
        let result = http::post(
            &endpoint,
            &target,
            &headers,
            body.as_bytes(),
            &mut |socket| {
                if let Ok(socket) = socket.try_clone() {
                    request.on_set(Box::new(move || {
                        let _ = socket.shutdown(Shutdown::Both);
                    }));
                } else {
                    let _ = socket.shutdown(Shutdown::Both);
                }
            },
        )
        .map_err(transport_error)
        .and_then(|reply| response(reply.status, reply.body(), advanced, key.as_deref()));
        let _ = tx.send(result);
    });
    let answer = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    interrupt.clear_close();
    answer.unwrap_or_else(|_| {
        stop.set();
        Err("The request to Exa timed out.".into())
    })
}

fn transport_error(error: Failure) -> String {
    // The shared client rejects redirects before returning a response.
    if let Failure::Exchange(error) = error {
        if let Some(code) = error
            .to_string()
            .strip_prefix("HTTP redirects are not supported (HTTP ")
            .and_then(|s| s.strip_suffix(')'))
            .and_then(|s| s.parse::<u16>().ok())
        {
            return format!("Exa returned HTTP {code}.");
        }
    }
    FAILED.into()
}

fn response(
    status: u16,
    body: impl Read,
    advanced: bool,
    key: Option<&str>,
) -> Result<Vec<Hit>, String> {
    match (status,key) {
        (200,_) => {}
        (429,None) => return Err("Set EXA_API_KEY to continue because this IP address has reached the anonymous Exa search limit.".into()),
        (401,Some(_)) => return Err("Exa refused the supplied API key.".into()),
        _ => return Err(format!("Exa returned HTTP {status}.")),
    }
    let mut bytes = Vec::new();
    body.take(MAX_BODY + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| FAILED)?;
    if bytes.len() as u64 > MAX_BODY {
        return Err("The Exa response exceeded 256 KB.".into());
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| INVALID)?;
    let clean = |value: &mut String| {
        value.retain(|c| !c.is_control() || matches!(c, '\n' | '\t'));
        if let Some(key) = key {
            *value = value.replace(key, "[redacted]");
        }
    };
    let mut hits = parse(text, advanced).map_err(|mut error| {
        clean(&mut error);
        error
    })?;
    for hit in &mut hits {
        clean(&mut hit.title);
        clean(&mut hit.url);
        if let Some(date) = &mut hit.published {
            clean(date);
        }
        if let Some(text) = &mut hit.text {
            clean(text);
        }
    }
    Ok(hits)
}

fn parse(body: &str, advanced: bool) -> Result<Vec<Hit>, String> {
    let answer = |line: &str| {
        serde_json::from_str::<Value>(line)
            .ok()
            .filter(|v| v["id"] == REQUEST_ID && v.get("method").is_none())
    };
    let message = answer(body)
        .or_else(|| {
            body.lines()
                .filter_map(|line| line.strip_prefix("data:"))
                .find_map(answer)
        })
        .ok_or(INVALID)?;
    if let Some(error) = message.get("error") {
        return Err(error["message"].as_str().unwrap_or(INVALID).into());
    }
    let result = &message["result"];
    let mut items = result["content"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .filter(|item| item["type"] == "text")
        .filter_map(|item| item["text"].as_str());
    if result["isError"] == true {
        let message = items.collect::<Vec<_>>().join("\n");
        return Err(if message.is_empty() {
            INVALID.into()
        } else {
            message
        });
    }
    let text = items.next().ok_or(INVALID)?;
    if advanced {
        let document: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
        Ok(document["results"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter_map(|item| {
                Some(Hit {
                    url: field(item["url"].as_str())?,
                    title: field(item["title"].as_str()).unwrap_or_default(),
                    published: field(item["publishedDate"].as_str()),
                    text: field(item["text"].as_str()),
                })
            })
            .take(LIMIT)
            .collect())
    } else {
        Ok(text
            .replace("\r\n", "\n")
            .split("\n\n---\n\n")
            .filter_map(block)
            .take(LIMIT)
            .collect())
    }
}

fn field(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "N/A")
        .map(str::to_owned)
}

fn block(block: &str) -> Option<Hit> {
    let mut title = None;
    let mut url = None;
    let mut published = None;
    let mut text = None;
    let mut rest = block;
    while !rest.is_empty() {
        if let Some(body) = rest
            .strip_prefix("Highlights:")
            .or_else(|| rest.strip_prefix("Text:"))
        {
            text = field(Some(body));
            break;
        }
        let (line, next) = rest.split_once('\n').unwrap_or((rest, ""));
        rest = next;
        if let Some(value) = line.strip_prefix("Title: ") {
            title = field(Some(value));
        } else if let Some(value) = line.strip_prefix("URL: ") {
            url = field(Some(value));
        } else if let Some(value) = line.strip_prefix("Published: ") {
            published = field(Some(value));
        }
    }
    Some(Hit {
        title: title.unwrap_or_default(),
        url: url?,
        published,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    #[test]
    fn websearch_stream_skips_notifications_requests_and_missing_urls() {
        let blocks = "Title: No URL\n\n---\n\nTitle: N/A\nURL: https://a.org\nPublished: N/A\nAuthor: A\nText: first\nsecond\n\n---\n\nTitle: Bird\nURL: https://b.org\nPublished: 2026-12-01\nAuthor: N/A\nHighlights:\nFound.";
        let answer =
            json!({"id":1,"result":{"content":[{"type":"image"},{"type":"text","text":blocks}]}});
        let stream = format!("event: message\ndata: {{\"method\":\"x\"}}\ndata: {{\"id\":2,\"method\":\"y\"}}\r\ndata: {answer}\r\n\r\n");
        let hits = response(200, stream.as_bytes(), false, None).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].url, "https://a.org");
        assert_eq!(hits[0].title, "");
        assert_eq!(hits[0].published, None);
        assert_eq!(hits[0].text.as_deref(), Some("first\nsecond"));
        assert_eq!(hits[1].title, "Bird");
        assert_eq!(hits[1].published.as_deref(), Some("2026-12-01"));
        assert_eq!(hits[1].text.as_deref(), Some("Found."));
    }

    #[test]
    fn websearch_advanced_json_reads_only_result_fields() {
        let text = json!({"requestId":"ignore","results":[{"url":"https://example.org","title":"Title",
            "publishedDate":"2026-12-14","author":"ignored","text":"First"},{"url":"https://a.org"}]});
        let answer = json!({"id":1,"result":{"content":[{"type":"text","text":text.to_string()}]}});
        let hits = response(200, answer.to_string().as_bytes(), true, None).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].title, "Title");
        assert_eq!(hits[0].published.as_deref(), Some("2026-12-14"));
        assert_eq!(hits[0].text.as_deref(), Some("First"));
        assert_eq!(hits[1].text, None);
    }

    #[test]
    fn websearch_errors_keep_the_message_but_never_the_key() {
        for (answer, message) in [
            (json!({"id":1,"error":{"message":"No quota"}}), "No quota"),
            (
                json!({"id":1,"result":{"isError":true,"content":[
                {"type":"text","text":"Bad input"},{"type":"text","text":"Try again"}]}}),
                "Bad input\nTry again",
            ),
        ] {
            let body = answer.to_string();
            assert_eq!(
                response(200, body.as_bytes(), false, None).unwrap_err(),
                message
            );
        }
        let echoed = br#"{"id":1,"error":{"message":"refused dummy-secret"}}"#;
        assert!(!response(200, &echoed[..], false, Some("dummy-secret"))
            .unwrap_err()
            .contains("dummy-secret"));
    }

    #[test]
    fn websearch_limits_and_http_failures() {
        for (code, key, expected) in [
            (429, None, "EXA_API_KEY"),
            (429, Some("dummy"), "429"),
            (401, Some("dummy"), "refused"),
            (503, None, "503"),
            (302, None, "302"),
        ] {
            let error = response(code, &b"private body"[..], false, key).unwrap_err();
            assert!(
                error.contains(expected) && !error.contains("private body"),
                "{error}"
            );
        }
        let body = vec![b' '; 256 * 1024 + 1];
        assert!(response(200, body.as_slice(), false, None)
            .unwrap_err()
            .contains("256"));
    }

    #[test]
    fn websearch_requires_the_request_id_in_json_and_streams() {
        for id in [json!(2), json!("1"), Value::Null] {
            let answer = json!({"id":id,"result":{"content":[{"type":"text","text":"URL: https://example.org"}]}});
            for body in [answer.to_string(), format!("data: {answer}\n\n")] {
                assert_eq!(
                    response(200, body.as_bytes(), false, None).unwrap_err(),
                    INVALID
                );
            }
        }
    }

    #[test]
    fn websearch_cleans_all_fields_and_service_errors_without_a_key() {
        let text = json!({"results":[{"title":"Her\u{1b}on","url":"https://example.org/\u{7f}birds",
            "publishedDate":"2026-\u{80}12-01","text":"A\tvisitor\n\u{1b}[31mred\r\0\u{9f}."}]});
        let answer = json!({"id":1,"result":{"content":[{"type":"text","text":text.to_string()}]}});
        let hits = response(200, answer.to_string().as_bytes(), true, None).unwrap();
        assert_eq!(hits[0].title, "Heron");
        assert_eq!(hits[0].url, "https://example.org/birds");
        assert_eq!(hits[0].published.as_deref(), Some("2026-12-01"));
        assert_eq!(hits[0].text.as_deref(), Some("A\tvisitor\n[31mred."));
        let error = json!({"id":1,"error":{"message":"\u{1b}[31mNo\u{9f} quota"}});
        assert_eq!(
            response(200, error.to_string().as_bytes(), false, None).unwrap_err(),
            "[31mNo quota"
        );
    }

    #[test]
    fn websearch_override_requires_an_http_loopback_literal() {
        for url in [
            "https://example.org/mcp",
            "https://127.0.0.1/mcp",
            "http://localhost/mcp",
            "http://127.0.0.1.example.org/mcp",
            "http://user@127.0.0.1/mcp",
            "http://@127.0.0.1/mcp",
            "http://127.0.0.1/mcp#fragment",
            "http://127.1/mcp",
        ] {
            assert!(endpoint(Some(url), false).is_err(), "{url}");
        }
        let (server, path) = endpoint(Some("HTTP://[::1]:8080/test/mcp?q=1"), true).unwrap();
        assert_eq!(server.host_header(), "[::1]:8080");
        assert_eq!(path, "/test/mcp?q=1&tools=web_search_advanced_exa");
    }

    #[test]
    fn websearch_uses_exa_by_default_and_loopback_for_tests() {
        let (server, path) = endpoint(None, false).unwrap();
        assert_eq!(server.host_header(), "mcp.exa.ai");
        assert_eq!(path, "/mcp");
        for url in ["http://127.0.0.1:1234/proxy", "http://[::1]/mcp"] {
            assert!(endpoint(Some(url), false).is_ok(), "{url}");
        }
        for url in [
            "http://example.org",
            "https://user:password@example.org",
            "http://127.0.0.1@example.org",
            "file:///mcp",
        ] {
            assert!(endpoint(Some(url), false).is_err(), "{url}");
        }
    }

    #[test]
    fn websearch_interrupt_closes_a_pending_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        let stop = Interrupt::default();
        let interrupt = stop.clone();
        let worker = std::thread::spawn(move || {
            let search = Search {
                query: "birds",
                domains: None,
            };
            search_with(
                &search,
                &interrupt,
                Some(&url),
                None,
                Duration::from_secs(5),
            )
        });
        listener.set_nonblocking(true).unwrap();
        let end = Instant::now() + Duration::from_secs(3);
        let socket = loop {
            if let Ok((socket, _)) = listener.accept() {
                break socket;
            }
            assert!(Instant::now() < end && !worker.is_finished());
            std::thread::sleep(Duration::from_millis(10));
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut reader = BufReader::new(socket);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert_ne!(reader.read_line(&mut head).unwrap(), 0);
        }
        let now = Instant::now();
        stop.set();
        assert!(worker.join().unwrap().is_err());
        assert!(now.elapsed() < Duration::from_secs(1));
        let mut rest = Vec::new();
        if let Err(error) = reader.read_to_end(&mut rest) {
            assert!(matches!(
                error.kind(),
                std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted
            ));
        }
    }
}
