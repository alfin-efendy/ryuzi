//! Streamable HTTP for print-mode MCP peers. Only the corresponding POST
//! supplies a request's answer. The independent GET stays open until shutdown.
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::time::{Duration, Instant};

use ::http::{HeaderName, HeaderValue, Uri};
use serde_json::{json, Value};

use super::{CallResult, Connection, Error, Exchange, Peer, Protocol, Transport, START_LIMIT};
use crate::adapters::output::http::{Endpoint, Persistent};

const BODY_LIMIT: u64 = 16 * 1024 * 1024;
const USER_AGENT: &str = concat!("ryuzi/", env!("CARGO_PKG_VERSION"));

pub struct Config {
    url: String,
    headers: BTreeMap<String, String>,
    timeout: Duration,
}

fn expand(mut text: &str, var: impl Fn(&str) -> Option<String>) -> String {
    // Nested defaults such as ${A:-${B}} are unmeasured.
    let mut result = String::new();
    while let Some((prefix, rest)) = text.split_once("${") {
        let Some((expr, tail)) = rest.split_once('}') else {
            break;
        };
        result.push_str(prefix);
        let (name, fallback) = expr
            .split_once(":-")
            .map_or((expr, None), |(k, v)| (k, Some(v)));
        if let Some(value) = var(name) {
            result.push_str(&value);
        } else if let Some(default) = fallback {
            result.push_str(default);
        } else {
            result.push_str(&text[prefix.len()..text.len() - tail.len()]);
        }
        text = tail;
    }
    result.push_str(text);
    result
}

impl Config {
    pub(super) fn parse(name: &str, entry: &Value) -> Result<super::Config, String> {
        for field in entry.as_object().unwrap().keys() {
            if !matches!(field.as_str(), "type" | "url" | "headers" | "timeout") {
                return Err(format!("unsupported field {field} on server {name}"));
            }
        }
        let env = |key: &str| std::env::var(key).ok();
        let url = entry["url"]
            .as_str()
            .ok_or_else(|| format!("{name}.url must be a nonempty string for type http"))?;
        let invalid_char = |s: &str| s.contains(['\r', '\n', '\0']);
        let expanded = expand(url, env);
        if invalid_char(&expanded) {
            return Ok(super::Config::InvalidHttp("the URL"));
        }
        if url.trim().is_empty() {
            return Err(format!(
                "{name}.url must be a nonempty string for type http"
            ));
        }
        let mut headers = BTreeMap::new();
        if let Some(fields) = entry.get("headers") {
            let fields = fields
                .as_object()
                .ok_or_else(|| format!("{name}.headers must be an object"))?;
            for (key, value) in fields {
                let invalid = || format!("invalid HTTP header on server {name}");
                let key = expand(key, env);
                let value = value
                    .as_str()
                    .ok_or_else(|| format!("{name}.headers values must be strings"))?;
                let value = expand(value, env);
                if invalid_char(&key) || invalid_char(&value) {
                    return Ok(super::Config::InvalidHttp("a header"));
                }
                let key = HeaderName::from_bytes(key.as_bytes()).map_err(|_| invalid())?;
                HeaderValue::from_str(&value).map_err(|_| invalid())?;
                // Framing, identity, and negotiated metadata belong to this transport.
                let key = match key.as_str() {
                    "authorization" => "Authorization",
                    "accept"
                    | "accept-encoding"
                    | "content-type"
                    | "user-agent"
                    | "host"
                    | "connection"
                    | "content-length"
                    | "transfer-encoding"
                    | "proxy-authorization"
                    | "mcp-session-id"
                    | "mcp-protocol-version"
                    | "mcp-method" => return Err(invalid()),
                    other => other,
                };
                headers.insert(key.to_owned(), value);
            }
        }
        let timeout = match entry.get("timeout") {
            Some(ms) => ms
                .as_u64()
                .filter(|&ms| ms > 0)
                .map(Duration::from_millis)
                .filter(|&duration| Instant::now().checked_add(duration).is_some())
                .ok_or_else(|| {
                    format!("{name}.timeout must be a positive number of milliseconds")
                })?,
            None => Duration::from_secs(60),
        };
        Ok(super::Config::Http(Self {
            url: expanded,
            headers,
            timeout,
        }))
    }
}

#[derive(Debug, PartialEq)]
pub enum Fault {
    InvalidCharacter(&'static str),
    NeedsAuth,
    Status(u16),
    ServerError(String),
    SessionExpired,
    Malformed,
    Dropped,
    Timeout,
}

impl From<io::Error> for Fault {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Self::Timeout,
            io::ErrorKind::InvalidData => Self::Malformed,
            _ => Self::Dropped,
        }
    }
}

pub(super) struct Session {
    name: String,
    config: Config,
    endpoint: Endpoint,
    target: String,
    first_request: bool,
    post: Option<Persistent>,
    stream: Option<Persistent>,
    version: Option<String>,
    id: Option<String>,
    relist: bool,
    failed: bool,
}

pub(super) fn connect(name: String, config: Config) -> Connection {
    let invalid = || Error::Failed("Invalid MCP URL".into());
    let url = &config.url;
    if url.contains(['#', '\\']) || url.chars().any(|ch| ch.is_control() || ch.is_whitespace()) {
        return Err(invalid());
    }
    let (base, query) = url.split_at(url.find('?').unwrap_or(url.len()));
    let endpoint = Endpoint::parse(base).ok_or_else(invalid)?;
    let (_, rest) = base.split_once("://").ok_or_else(invalid)?;
    let path = rest.find('/').map_or("/", |start| &rest[start..]);
    let target = format!("{path}{query}");
    let io = Session {
        name,
        config,
        endpoint,
        target,
        first_request: true,
        post: None,
        stream: None,
        version: None,
        id: None,
        relist: false,
        failed: false,
    };
    let mut protocol = Protocol { io, next_id: 0 };
    let (info, tools) = protocol.handshake(Instant::now() + START_LIMIT)?;
    Ok((
        Peer {
            info,
            transport: Transport::Http(Box::new(protocol)),
        },
        tools,
    ))
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn content_length(headers: &[(String, String)]) -> Result<Option<u64>, Fault> {
    let mut length = None;
    for (_, value) in headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case("content-length"))
    {
        let size = value.parse::<u64>().map_err(|_| Fault::Malformed)?;
        if length.replace(size).is_some_and(|old| old != size) {
            return Err(Fault::Malformed);
        }
    }
    Ok(length)
}

fn bearer_params(challenge: &str) -> Option<&str> {
    let (scheme, params) = challenge.split_once([' ', '\t']).unwrap_or((challenge, ""));
    scheme.eq_ignore_ascii_case("Bearer").then_some(params)
}

// Only follow an unambiguous quoted resource_metadata parameter. A broken
// parameter list does not undo the Bearer challenge.
fn resource_metadata(mut params: &str) -> Option<&str> {
    let mut resource = None;
    loop {
        let (name, value) = params.trim_start().split_once('=')?;
        HeaderName::from_bytes(name.trim_end().as_bytes()).ok()?;
        let (value, rest) = value.trim_start().strip_prefix('"')?.split_once('"')?;
        if value.contains('\\') {
            return None;
        }
        if name.trim_end().eq_ignore_ascii_case("resource_metadata") {
            if resource.is_some() {
                return None;
            }
            resource = Some(value);
        }
        let rest = rest.trim_start();
        if rest.is_empty() {
            return resource;
        }
        params = rest.strip_prefix(',')?;
    }
}

impl Session {
    // Keep the configured socket destination and take only the checked request target.
    fn metadata_target(&self, url: &str) -> Option<String> {
        let uri = url.parse::<Uri>().ok()?;
        let (scheme, _) = self.config.url.split_once("://")?;
        if !uri.scheme_str()?.eq_ignore_ascii_case(scheme) || url.contains('#') {
            return None;
        }
        let endpoint = Endpoint::parse(url.split('?').next()?)?;
        if !endpoint
            .host_header()
            .eq_ignore_ascii_case(&self.endpoint.host_header())
        {
            return None;
        }
        Some(uri.path_and_query()?.to_string())
    }

    fn discovery_body(
        &mut self,
        mut connection: Persistent,
        headers: &[(String, String)],
    ) -> Result<Vec<u8>, Fault> {
        let length = content_length(headers)?;
        let chunked =
            header(headers, "transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
        let body = connection.finish(length, chunked, BODY_LIMIT)?;
        if (length.is_some() || chunked)
            && !header(headers, "connection").is_some_and(|v| v.eq_ignore_ascii_case("close"))
        {
            self.post = Some(connection);
        }
        Ok(body)
    }

    fn metadata(&mut self, target: &str, resource: bool, deadline: Instant) -> Option<Value> {
        // These GETs have their own headers, independent of the configured MCP headers.
        let (first, last) = if resource {
            ("", "Accept: */*\r\n")
        } else {
            ("Accept: application/json\r\n", "")
        };
        let request = format!(
            "GET {target} HTTP/1.1\r\n{first}Accept-Encoding: identity\r\n\
             MCP-Protocol-Version: 2025-11-25\r\nUser-Agent: {USER_AGENT}\r\n\
             Connection: keep-alive\r\n{last}Host: {}\r\n\r\n",
            self.endpoint.host_header()
        );
        let mut connection = match self.post.take() {
            Some(c) => c,
            None => Persistent::connect(&self.endpoint, deadline).ok()?,
        };
        let (status, headers) = connection.request(request.as_bytes(), deadline).ok()?;
        if status != 200 {
            return None;
        }
        let bytes = self.discovery_body(connection, &headers).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn discover_auth(
        &mut self,
        params: &str,
        connection: Persistent,
        headers: &[(String, String)],
        deadline: Instant,
    ) -> Option<Value> {
        let target = self.metadata_target(resource_metadata(params)?)?;
        self.discovery_body(connection, headers).ok()?;
        let resource = self.metadata(&target, true, deadline)?;
        let issuer = resource["authorization_servers"]
            .as_array()?
            .first()?
            .as_str()?;
        let path = self.metadata_target(issuer)?;
        if path.contains('?') {
            return None;
        }
        let target = format!(
            "/.well-known/oauth-authorization-server{}",
            path.trim_end_matches('/')
        );
        self.metadata(&target, false, deadline)
    }

    fn request(&self, message: Option<&Value>) -> String {
        let mut headers =
            BTreeMap::from([("Accept-Encoding", "identity"), ("User-Agent", USER_AGENT)]);
        let method = if let Some(message) = message {
            headers.insert("Accept", "application/json, text/event-stream");
            headers.insert("Content-Type", "application/json");
            if message["method"] == "server/discover" {
                headers.insert("mcp-method", "server/discover");
                headers.insert("mcp-protocol-version", "2026-07-28");
            }
            "POST"
        } else {
            headers.insert("Accept", "text/event-stream");
            "GET"
        };
        if let Some(version) = &self.version {
            headers.insert("mcp-protocol-version", version);
        }
        if let Some(id) = &self.id {
            headers.insert("mcp-session-id", id);
        }
        for (key, value) in &self.config.headers {
            headers.insert(key, value);
        }
        let mut request = format!("{method} {} HTTP/1.1\r\n", self.target);
        for (name, value) in headers {
            request.push_str(&format!("{name}: {value}\r\n"));
        }
        request.push_str(&format!(
            "Connection: keep-alive\r\nHost: {}\r\n",
            self.endpoint.host_header()
        ));
        if let Some(message) = message {
            let body = message.to_string();
            request.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
        } else {
            request.push_str("\r\n");
        }
        request
    }

    fn send(&mut self, message: Option<&Value>, deadline: Instant) -> Result<Value, Fault> {
        let first = std::mem::take(&mut self.first_request);
        let mut connection = match self.post.take() {
            Some(c) => c,
            None => Persistent::connect(&self.endpoint, deadline)?,
        };
        let (status, headers) = connection
            .request(self.request(message).as_bytes(), deadline)
            .map_err(|error| {
                // The shared head reader reports EOF both at the byte limit and
                // at a real disconnect. Only the former has more input.
                if error.kind() == io::ErrorKind::UnexpectedEof && connection.has_more() {
                    Fault::Malformed
                } else {
                    Fault::from(error)
                }
            })?;
        let header = |name: &str| header(&headers, name);
        if first && status == 401 && message.is_some_and(|m| m["method"] == "server/discover") {
            if let Some(params) = header("www-authenticate").and_then(bearer_params) {
                // The challenge determines the status even if discovery fails.
                let _ = self.discover_auth(params, connection, &headers, deadline);
                return Err(Fault::NeedsAuth);
            }
        }
        let length = content_length(&headers)?;
        if matches!(status, 401 | 403) {
            self.failed = true;
            self.stream = None;
            return Err(Fault::Status(status));
        }
        if message.is_none() && status == 200 {
            self.stream = Some(connection);
            return Ok(Value::Null);
        }
        let chunked =
            header("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
        let media = header("content-type")
            .unwrap_or_default()
            .split(';')
            .next()
            .unwrap_or_default()
            .trim();
        let request = message.filter(|m| m.get("id").is_some());
        let empty = status == 204 || (status == 202 && !chunked && length.is_none());
        let mut reusable = chunked || length.is_some() || status == 204;
        let mut event = None;
        let bytes = if empty {
            Vec::new()
        } else if let Some(request) = request.filter(|_| {
            (200..300).contains(&status) && media.eq_ignore_ascii_case("text/event-stream")
        }) {
            let (reply, complete) = connection.read_stream(length, chunked, |reader| {
                event_answer(reader, &request["id"])
            });
            reusable = complete;
            event = Some(reply?);
            Vec::new()
        } else {
            connection.finish(length, chunked, BODY_LIMIT)?
        };
        if reusable && !header("connection").is_some_and(|v| v.eq_ignore_ascii_case("close")) {
            self.post = Some(connection);
        }
        if message.is_none() && status == 405 {
            return Ok(Value::Null);
        }
        if status == 404
            && self.id.is_some()
            && message.is_some_and(|m| m["method"] == "tools/call")
            && media.eq_ignore_ascii_case("application/json")
            && session_not_found(&bytes)
        {
            return Err(Fault::SessionExpired);
        }
        if status == 500 {
            let body = String::from_utf8_lossy(&bytes);
            // The recording quotes the whole small body. Larger sizes are
            // unmeasured, so quote at most the first 2,000 characters.
            let mut quote: String = body.chars().take(2000).collect();
            if self
                .config
                .headers
                .values()
                .any(|v| !v.is_empty() && body.contains(v))
            {
                quote = "[REDACTED]".into();
            }
            return Err(Fault::ServerError(quote));
        }
        if !(200..300).contains(&status) {
            return Err(Fault::Status(status));
        }
        let Some(request) = request else {
            return Ok(Value::Null);
        };
        let answer = match event {
            Some(reply) => reply,
            None => answer(media, &bytes, &request["id"])?,
        };
        if request["method"] == "initialize" {
            if let Some(id) = header("mcp-session-id") {
                HeaderValue::from_str(id).map_err(|_| Fault::Malformed)?;
                self.id = Some(id.to_owned());
            }
            self.version = answer["result"]["protocolVersion"]
                .as_str()
                .map(str::to_owned);
        }
        Ok(answer)
    }

    fn close(&mut self) {
        self.stream = None;
        self.post = None;
        self.version = None;
        self.id = None;
    }
}

fn session_not_found(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Value>(bytes).is_ok_and(|body| {
        body == json!({"jsonrpc":"2.0","id":null,
            "error":{"code":-32001,"message":"Session not found"}})
    })
}

fn matching_reply(bytes: &[u8], id: &Value) -> Option<Value> {
    let reply = serde_json::from_slice::<Value>(bytes).ok()?;
    (reply["jsonrpc"] == "2.0"
        && reply["id"] == *id
        && (reply.get("result").is_some() || reply.get("error").is_some()))
    .then_some(reply)
}

fn answer(media: &str, bytes: &[u8], id: &Value) -> Result<Value, Fault> {
    if media.eq_ignore_ascii_case("application/json") {
        return matching_reply(bytes, id).ok_or(Fault::Malformed);
    }
    Err(Fault::Malformed)
}

fn event_answer(reader: impl Read, id: &Value) -> Result<Value, Fault> {
    let mut line = Vec::new();
    let mut data = Vec::new();
    let mut message = true;
    let mut first = true;
    let mut cr = false;
    for byte in io::BufReader::new(reader).bytes() {
        let byte = byte?;
        let skip = cr && byte == b'\n';
        cr = byte == b'\r';
        if skip {
            continue;
        }
        if !matches!(byte, b'\r' | b'\n') {
            if line.len() + data.len() >= 16 * 1024 * 1024 {
                return Err(Fault::Malformed);
            }
            line.push(byte);
            continue;
        }
        let field = if first {
            first = false;
            line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&line)
        } else {
            &line
        };
        if field.is_empty() {
            if message && !data.is_empty() {
                if let Some(reply) = matching_reply(&data, id) {
                    return Ok(reply);
                }
            }
            message = true;
            data.clear();
        } else {
            let mut parts = field.splitn(2, |&b| b == b':');
            let name = parts.next().unwrap();
            let value = parts.next().unwrap_or_default();
            let value = value.strip_prefix(b" ").unwrap_or(value);
            match name {
                b"event" => message = matches!(value, b"" | b"message"),
                b"data" => {
                    data.extend_from_slice(value);
                    data.push(b'\n');
                }
                _ => {}
            }
        }
        line.clear();
    }
    // EOF does not dispatch an unterminated event.
    Err(Fault::Malformed)
}

impl Exchange for Session {
    fn exchange(&mut self, message: &Value, deadline: Option<Instant>) -> Result<Value, Error> {
        let deadline = deadline.unwrap_or_else(|| Instant::now() + self.config.timeout);
        let result = self.send(Some(message), deadline).map_err(Error::Http)?;
        if message["method"] == "notifications/initialized" {
            self.send(None, deadline).map_err(Error::Http)?;
        }
        Ok(result)
    }
}

impl Protocol<Session> {
    fn reconnect(&mut self) {
        self.io.close();
        self.next_id = 0;
        self.io.failed = self.initialize(Some(Instant::now() + START_LIMIT)).is_err();
    }

    pub(super) fn call_http(
        &mut self,
        name: &str,
        arguments: Value,
        tool_use_id: &str,
    ) -> Result<CallResult, Error> {
        let server = self.io.name.clone();
        if self.io.failed {
            return Err(Error::Failed(format!("MCP server {server:?} failed")));
        }
        let mut id = self.next_id;
        let mut result = self.call_tool(name, &arguments, tool_use_id, None);
        let relist = std::mem::take(&mut self.io.relist);
        let expired = matches!(result, Err(Error::Http(Fault::SessionExpired)));
        if expired {
            self.reconnect();
            if !self.io.failed && self.io.id.is_some() {
                id = self.next_id;
                // The server refused the request for lack of a session before running
                // the tool, so it is safe to repeat this call once.
                result = self.call_tool(name, &arguments, tool_use_id, None);
            }
        }
        let problem = match result {
            Ok(mut result) => {
                if expired {
                    result.reconnected_server = Some(server);
                } else if relist {
                    let _ = self.list_tools(None);
                }
                return Ok(result);
            }
            Err(Error::Http(Fault::Timeout)) => {
                let _ = self.io.exchange(
                    &json!({"jsonrpc":"2.0","method":"notifications/cancelled",
                    "params":{"requestId":id,"reason":"SdkError: Request timed out"}}),
                    None,
                );
                format!(
                    "MCP server {server:?} tool {name:?} timed out after {}s",
                    self.io.config.timeout.as_secs_f64()
                )
            }
            Err(Error::Http(Fault::Dropped)) =>
                "ECONNRESET: The socket connection was closed unexpectedly. For more information, pass `verbose: true` in the second argument to fetch()".into(),
            Err(Error::Http(Fault::ServerError(body))) => format!("Error POSTing to endpoint: {body}"),
            Err(Error::Http(Fault::Status(status))) => {
                return Err(Error::Failed(format!("MCP server {server:?} failed with HTTP {status}")));
            }
            Err(Error::Http(Fault::SessionExpired)) => {
                return Err(Error::Failed(format!("MCP server {server:?} session expired (HTTP 404)")));
            }
            Err(Error::Rpc(_)) => return Err(Error::Failed(format!("MCP server {server:?} returned a JSON-RPC error"))),
            Err(_) => {
                self.reconnect();
                self.io.relist = true;
                format!("The connection to MCP server {server:?} was closed because a message from the server was too large or could not be parsed, so the result of tool {name:?} was not read. The tool may have run: check whether it did before running it again. If its result may have been too large, ask for less data when you run it again.")
            }
        };
        Ok(CallResult {
            content: vec![json!({"type":"text","text":problem})],
            is_error: true,
            reconnected_server: (self.io.relist && !self.io.failed).then_some(server),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::mcp::{Client, Config as EntryConfig, Entry};

    fn session(response: String) -> Session {
        let url = "http://localhost/mcp";
        let EntryConfig::Http(config) =
            Config::parse("peer", &json!({"type":"http","url":url})).unwrap()
        else {
            unreachable!()
        };
        Session {
            name: "peer".into(),
            config,
            endpoint: Endpoint::parse(url).unwrap(),
            target: "/mcp".into(),
            first_request: true,
            post: Some(Persistent::with_response(response.into_bytes())),
            stream: None,
            version: None,
            id: None,
            relist: false,
            failed: false,
        }
    }

    #[test]
    fn metadata_requires_the_same_scheme_host_and_effective_port() {
        let io = session(String::new());
        assert_eq!(
            io.metadata_target("http://LOCALHOST:80/resource?x=1")
                .as_deref(),
            Some("/resource?x=1")
        );
        for url in [
            "https://localhost:80/resource",
            "http://localhost:81/resource",
            "http://127.0.0.1/resource",
            "http://user@localhost/resource",
            "http://localhost/resource#fragment",
            "/resource",
        ] {
            assert_eq!(io.metadata_target(url), None);
        }
    }

    #[test]
    fn broken_bearer_challenges_still_require_sign_in_only_on_the_initial_probe() {
        let probe = json!({"method":"server/discover"});
        for params in [
            "",
            "error=\"invalid_token\"",
            "resource_metadata=\"http://localhost/unclosed",
            "resource_metadata=\"http://localhost/a\", resource_metadata=\"http://localhost/b\"",
        ] {
            assert_eq!(resource_metadata(params), None);
            let reply = format!(
                "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: bearer {params}\r\nContent-Length: 0\r\n\r\n"
            );
            for first in [true, false] {
                let mut io = session(reply.clone());
                io.first_request = first;
                let fault = io
                    .send(Some(&probe), Instant::now() + START_LIMIT)
                    .unwrap_err();
                assert_eq!(
                    fault,
                    if first {
                        Fault::NeedsAuth
                    } else {
                        Fault::Status(401)
                    }
                );
            }
        }
    }

    #[test]
    fn conflicting_lengths_discard_the_connection() {
        for second in [2, 3] {
            let mut io = session(format!(
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\ncontent-length: {second}\r\n\r\nOK"
            ));
            let result = io.send(Some(&json!({})), Instant::now() + START_LIMIT);
            if second == 2 {
                assert_eq!(result, Ok(Value::Null));
                assert!(io.post.is_some());
            } else {
                assert_eq!(result, Err(Fault::Malformed));
                assert!(io.post.is_none());
            }
        }
    }

    #[test]
    fn oversized_heads_are_malformed_but_empty_disconnects_are_dropped() {
        let send = |head| session(head).send(Some(&json!({})), Instant::now() + START_LIMIT);
        assert_eq!(send(String::new()), Err(Fault::Dropped));
        for fields in [
            "X: a\r\n".repeat(12000),
            format!("X: {}\r\n", "a".repeat(65536)),
        ] {
            assert_eq!(
                send(format!("HTTP/1.1 200 OK\r\n{fields}\r\n")),
                Err(Fault::Malformed)
            );
        }
    }

    #[test]
    fn invalid_characters_fail_only_the_affected_server() {
        for ch in ['\r', '\n', '\0'] {
            let bad = format!("${{RYUZI_UNSET_C11:-private{ch}text}}");
            let entries = json!({
                "address":{"type":"http","url":format!("http://localhost/{bad}")},
                "key":{"type":"http","url":"http://localhost","headers":{(bad.clone()):"private"}},
                "value":{"type":"http","url":"http://localhost","headers":{"x":bad}}
            });
            for (name, entry) in entries.as_object().unwrap() {
                assert!(EntryConfig::parse(name, entry).is_ok());
            }
            let mut notices = Vec::new();
            let client = Client::start(
                entries.as_object().unwrap().clone(),
                vec![],
                vec![],
                std::path::Path::new("."),
                "sdk-cli",
                &mut notices,
            );
            assert_eq!(client.servers.len(), 3);
            for server in &client.servers {
                assert!(server.tools.is_empty() && server.display_name.is_none());
                let field = if server.name == "address" {
                    "the URL"
                } else {
                    "a header"
                };
                assert!(notices.iter().any(|n| n.contains(&server.name)
                    && n.contains(&format!("invalid character in {field}"))));
            }
            assert!(!notices.join("").contains("private"));
        }
    }

    #[test]
    fn event_stream_skips_unrelated_events_and_requires_a_blank_line() {
        let reply = r#"{"jsonrpc":"2.0","id":2,"result":42}"#;
        let read = |data: &str| event_answer(data.as_bytes(), &json!(2));
        for end in ["\n", "\r\n", "\r"] {
            let input = [
                "\u{feff}data: {\"jsonrpc\":\"2.0\",",
                "data: \"id\":2,\"result\":42}",
                "",
                "",
            ]
            .join(end);
            assert_eq!(read(&input).unwrap()["result"], 42);
            assert_eq!(read(&format!("data: {reply}{end}")), Err(Fault::Malformed));
            let input = [
                "id: 1",
                "data:",
                "",
                "data",
                "",
                "data: ping",
                "",
                "data: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":false}",
                "",
                "event:  message",
                "data: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":false}",
                "",
                "event: other",
                "event",
                &format!("data: {reply}"),
                "",
                "",
            ]
            .join(end);
            assert_eq!(read(&input).unwrap()["result"], 42);
        }
    }

    #[test]
    fn event_stream_returns_before_the_last_chunk() {
        let data = "data: ping\r\rdata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":42}\r\r";
        let mut io = session(format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{data}\r\n", data.len()
        ));
        let reply = io
            .send(Some(&json!({"id":2})), Instant::now() + START_LIMIT)
            .unwrap();
        assert_eq!(reply["result"], 42);
        assert!(io.post.is_none());
    }

    #[test]
    fn status_body_is_bounded_and_does_not_echo_headers() {
        for body in ["é".repeat(2001), "echo secret".into()] {
            let mut io = session(format!(
                "HTTP/1.1 500 Error\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ));
            io.config.headers.insert("x-test".into(), "secret".into());
            let mut protocol = Protocol { io, next_id: 2 };
            let result = protocol.call_http("echo", json!({}), "test").unwrap();
            assert!(result.is_error);
            let text = result.content[0]["text"].as_str().unwrap();
            assert!(!text.contains("secret"));
            if body.starts_with('é') {
                assert_eq!(
                    text,
                    format!("Error POSTing to endpoint: {}", "é".repeat(2000))
                );
            }
        }
    }

    #[test]
    fn reject_invalid_http_entries() {
        for (entry, problem) in [
            (json!({"type":"http"}), "peer.url"),
            (
                json!({"type":"http","url":"http://localhost","other":1}),
                "unsupported field other",
            ),
            (
                json!({"type":"http","url":"http://localhost","headers":{"x":1}}),
                "values must be strings",
            ),
            (
                json!({"type":"http","url":"http://localhost","headers":{"x":"private\u{7f}bad"}}),
                "invalid HTTP header",
            ),
            (
                json!({"type":"http","url":"http://localhost","timeout":-1}),
                "peer.timeout",
            ),
        ] {
            let message = EntryConfig::parse("peer", &entry).err().unwrap();
            assert!(message.contains(problem) && !message.contains("private"));
        }
    }

    #[test]
    fn expansion_is_single_pass_and_preserves_unknown_names() {
        let text = "${HOST}:${PORT:-80}/${MISSING}/${HOST:-unused}/${OPEN";
        assert_eq!(
            expand(text, |name| (name == "HOST").then(|| "${value}".into())),
            "${value}:80/${MISSING}/${value}/${OPEN"
        );
    }

    #[test]
    fn session_not_found_requires_the_whole_recorded_error() {
        let recorded =
            r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32001,"message":"Session not found"}}"#;
        assert!(session_not_found(recorded.as_bytes()));
        for other in [
            recorded.replace("2.0", "1.0"),
            recorded.replace("null", "2"),
            recorded.replace(r#""id":null,"#, ""),
            recorded.replace("-32001", "-32000"),
            recorded.replace("Session not found", "Tool not found"),
            recorded.replace(r#""error":"#, r#""result":{},"error":"#),
        ] {
            assert!(!session_not_found(other.as_bytes()));
        }
    }

    #[test]
    fn event_stream_selects_the_matching_answer() {
        let data = b": ping\r\n\r\nevent: message\r\ndata: {\"method\":\"progress\"}\r\n\r\nevent: message\r\ndata: {\"jsonrpc\":\"2.0\",\r\ndata: \"id\":2,\"result\":{}}\r\n\r\n";
        assert_eq!(
            event_answer(&data[..], &json!(2)).unwrap()["result"],
            json!({})
        );
        assert_eq!(event_answer(&data[..], &json!(1)), Err(Fault::Malformed));
    }
}
