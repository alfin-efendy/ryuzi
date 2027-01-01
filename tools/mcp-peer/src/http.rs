//! The loopback HTTP transports, for clients that connect by URL.
//!
//! One listener serves the Streamable HTTP transport on one path (`POST`,
//! `GET` and `DELETE`) and the legacy HTTP+SSE transport (`GET /sse` and
//! `POST /messages?sessionId=`). The answers come from [`Peer`]; every
//! request, response, stream event and connection is logged.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::process::{self, ExitCode};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

use crate::peer::{Action, Peer, Tool};
use crate::{await_file, Log};

/// The only bearer token that `--auth` accepts. No endpoint ever issues it.
pub const TOKEN: &str = "mcp-peer-token";

/// How a `POST` that carries a request is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostResponse {
    /// One `application/json` body.
    Json,
    /// A `text/event-stream` with one `message` event per line, then its end.
    Sse,
}

impl PostResponse {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "json" => Ok(Self::Json),
            "sse" => Ok(Self::Sse),
            _ => Err(format!(
                "unknown post response '{value}' (expected json or sse)"
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HttpOptions {
    /// A loopback address; port 0 picks a free port.
    pub addr: SocketAddr,
    /// The Streamable HTTP path.
    pub path: String,
    pub post_response: PostResponse,
    /// Whether `initialize` opens a session (`Mcp-Session-Id`).
    pub sessions: bool,
    /// Whether `GET` on the path opens a notification stream (else 405).
    pub get_stream: bool,
    /// Whether every MCP request needs `Authorization: Bearer <TOKEN>`.
    pub auth: bool,
    /// When this `tools/call` arrives (counted from 1), send
    /// `notifications/tools/list_changed` on every open stream before answering it.
    pub list_changed_at: Option<u64>,
    /// The tools `tools/list` offers after that notification.
    pub tools_after_change: Option<Vec<Tool>>,
    /// (JSON-RPC method, HTTP status) pairs: a `POST` carrying that method
    /// gets the status instead of an answer, and the peer never sees it.
    pub method_status: Vec<(String, u16)>,
    /// Headers added to every status answer, of a fault or a method.
    pub status_headers: Vec<(String, String)>,
}

impl HttpOptions {
    pub fn new(addr: SocketAddr) -> Self {
        Self {
            addr,
            path: "/mcp".to_owned(),
            post_response: PostResponse::Json,
            sessions: true,
            get_stream: true,
            auth: false,
            list_changed_at: None,
            tools_after_change: None,
            method_status: Vec::new(),
            status_headers: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StreamKind {
    /// A Streamable HTTP `GET` stream.
    Get,
    /// A legacy `GET /sse` stream, which also carries the answers.
    Legacy,
}

/// An open event stream that other requests may write to.
struct Stream {
    seq: u64,
    kind: StreamKind,
    session: Option<String>,
    writer: TcpStream,
    /// Set once the server has ended the stream.
    ended: Arc<AtomicBool>,
}

/// Whether the connection takes another request.
#[derive(Debug, PartialEq)]
enum Flow {
    Keep,
    Close,
}

struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or("")
    }

    fn query(&self, name: &str) -> Option<&str> {
        let (_, query) = self.target.split_once('?')?;
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v)
    }
}

struct Server {
    options: HttpOptions,
    /// `http://<listening address>`.
    base: String,
    peer: Mutex<Peer>,
    log: Mutex<Log>,
    seq: AtomicU64,
    conns: AtomicU64,
    next_session: AtomicU64,
    /// Live Streamable HTTP sessions.
    sessions: Mutex<Vec<String>>,
    streams: Mutex<Vec<Stream>>,
    changed: AtomicBool,
}

/// Serves until the process is ended. Prints `listening http://<addr>` first.
pub fn serve(options: HttpOptions, peer: Peer, mut log: Log) -> ExitCode {
    let listener = match TcpListener::bind(options.addr) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("mcp-peer: cannot bind {}: {error}", options.addr);
            return ExitCode::FAILURE;
        }
    };
    let local = match listener.local_addr() {
        Ok(local) => local,
        Err(error) => {
            eprintln!("mcp-peer: no local address: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("listening http://{local}");
    let _ = io::stdout().flush();
    log.record("listening", json!({"addr": local.to_string()}));
    let server = Arc::new(Server {
        base: format!("http://{local}"),
        options,
        peer: Mutex::new(peer),
        log: Mutex::new(log),
        seq: AtomicU64::new(0),
        conns: AtomicU64::new(0),
        next_session: AtomicU64::new(0),
        sessions: Mutex::new(Vec::new()),
        streams: Mutex::new(Vec::new()),
        changed: AtomicBool::new(false),
    });
    for stream in listener.incoming().flatten() {
        let server = Arc::clone(&server);
        thread::spawn(move || Server::connection(server, stream));
    }
    ExitCode::SUCCESS
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Server {
    fn record(&self, kind: &str, fields: Value) {
        lock(&self.log).record(kind, fields);
    }

    fn connection(me: Arc<Self>, stream: TcpStream) {
        let this = &*me;
        this.serve_connection(&me, stream);
    }

    fn serve_connection(&self, me: &Arc<Server>, stream: TcpStream) {
        let conn = self.conns.fetch_add(1, Ordering::SeqCst) + 1;
        let from = stream
            .peer_addr()
            .map(|a| a.to_string())
            .unwrap_or_default();
        self.record("connect", json!({"conn": conn, "from": from}));
        let _ = stream.set_nodelay(true);
        let Ok(read_half) = stream.try_clone() else {
            return;
        };
        let mut reader = BufReader::new(read_half);
        let mut writer = stream;
        loop {
            match read_request(&mut reader) {
                Ok(Some(request)) => {
                    let close = request
                        .header("connection")
                        .is_some_and(|v| v.eq_ignore_ascii_case("close"));
                    match self.handle(me, conn, &request, &mut writer) {
                        Ok(Flow::Keep) if !close => {}
                        Ok(_) => break,
                        Err(error) => {
                            self.record(
                                "writeError",
                                json!({"conn": conn, "error": error.to_string()}),
                            );
                            break;
                        }
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    self.record(
                        "readError",
                        json!({"conn": conn, "error": error.to_string()}),
                    );
                    break;
                }
            }
        }
        let _ = writer.shutdown(Shutdown::Both);
        self.record("disconnect", json!({"conn": conn}));
    }

    fn handle(
        &self,
        me: &Arc<Server>,
        conn: u64,
        request: &Request,
        w: &mut TcpStream,
    ) -> io::Result<Flow> {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let body = String::from_utf8_lossy(&request.body).into_owned();
        let mut entry = json!({
            "seq": seq,
            "conn": conn,
            "method": request.method,
            "target": request.target,
            "headers": request.headers.iter().map(|(n, v)| json!([n, v])).collect::<Vec<_>>(),
            "bodyUtf8": body,
        });
        if !body.is_empty() {
            match serde_json::from_str::<Value>(&body) {
                Ok(message) => entry["msg"] = message,
                Err(error) => entry["parseError"] = json!(error.to_string()),
            }
        }
        self.record("request", entry);
        let path = request.path();
        if path.starts_with("/.well-known/") {
            return self.well_known(seq, path, w);
        }
        if path == self.options.path {
            return self.streamable(seq, request, &body, w);
        }
        match (request.method.as_str(), path) {
            ("GET", "/sse") => self.legacy_stream(seq, request, w),
            ("POST", "/messages") => self.legacy_post(me, seq, request, &body, w),
            ("POST", "/register") if self.options.auth => self.register(seq, &body, w),
            ("POST", "/token") if self.options.auth => self.respond(
                seq,
                w,
                400,
                &[],
                "application/json",
                r#"{"error":"invalid_grant","error_description":"mcp-peer issues no tokens"}"#,
            ),
            _ => self.respond(seq, w, 404, &[], "text/plain", "Not Found"),
        }
    }

    // ---------------------------------------------------------------- authorization

    fn authorized(&self, request: &Request) -> bool {
        !self.options.auth
            || request.header("authorization") == Some(format!("Bearer {TOKEN}").as_str())
    }

    fn unauthorized(&self, seq: u64, w: &mut TcpStream) -> io::Result<Flow> {
        let challenge = format!(
            r#"Bearer error="invalid_token", resource_metadata="{}/.well-known/oauth-protected-resource{}""#,
            self.base, self.options.path
        );
        self.respond(
            seq,
            w,
            401,
            &[("www-authenticate", challenge)],
            "application/json",
            r#"{"error":"invalid_token","error_description":"Missing or invalid access token"}"#,
        )
    }

    fn well_known(&self, seq: u64, path: &str, w: &mut TcpStream) -> io::Result<Flow> {
        let resource = "/.well-known/oauth-protected-resource";
        let server = "/.well-known/oauth-authorization-server";
        let body = if !self.options.auth {
            None
        } else if path == resource || path == format!("{resource}{}", self.options.path) {
            Some(json!({
                "resource": format!("{}{}", self.base, self.options.path),
                "authorization_servers": [self.base],
                "bearer_methods_supported": ["header"],
                "resource_name": "mcp-peer"
            }))
        } else if path == server || path.starts_with(&format!("{server}/")) {
            Some(json!({
                "issuer": self.base,
                "authorization_endpoint": format!("{}/authorize", self.base),
                "token_endpoint": format!("{}/token", self.base),
                "registration_endpoint": format!("{}/register", self.base),
                "response_types_supported": ["code"],
                "grant_types_supported": ["authorization_code", "refresh_token"],
                "code_challenge_methods_supported": ["S256"],
                "token_endpoint_auth_methods_supported": ["none"]
            }))
        } else {
            None
        };
        match body {
            Some(body) => self.respond(seq, w, 200, &[], "application/json", &body.to_string()),
            None => self.respond(seq, w, 404, &[], "text/plain", "Not Found"),
        }
    }

    /// Dynamic client registration: the submitted metadata with a client ID.
    fn register(&self, seq: u64, body: &str, w: &mut TcpStream) -> io::Result<Flow> {
        let mut client = match serde_json::from_str::<Value>(body) {
            Ok(Value::Object(fields)) => fields,
            _ => serde_json::Map::new(),
        };
        client.insert("client_id".to_owned(), json!("mcp-peer-client"));
        client.insert("client_id_issued_at".to_owned(), json!(0));
        let body = Value::Object(client).to_string();
        self.respond(seq, w, 201, &[], "application/json", &body)
    }

    // ---------------------------------------------------------------- Streamable HTTP

    fn streamable(
        &self,
        seq: u64,
        request: &Request,
        body: &str,
        w: &mut TcpStream,
    ) -> io::Result<Flow> {
        if !self.authorized(request) {
            return self.unauthorized(seq, w);
        }
        let session = request.header("mcp-session-id").map(str::to_owned);
        match request.method.as_str() {
            "POST" => self.post(seq, session, body, w),
            "GET" if !self.options.get_stream => self.respond(
                seq,
                w,
                405,
                &[("allow", "POST, DELETE".to_owned())],
                "text/plain",
                "Method Not Allowed",
            ),
            "GET" => {
                if !self.session_live(session.as_deref()) {
                    return self.session_not_found(seq, w);
                }
                self.hold_stream(seq, StreamKind::Get, session, w, None)
            }
            "DELETE" => match session {
                None => self.respond(
                    seq,
                    w,
                    400,
                    &[],
                    "text/plain",
                    "Bad Request: Mcp-Session-Id header is required",
                ),
                Some(id) if self.end_session(&id) => {
                    self.respond(seq, w, 200, &[], "text/plain", "")
                }
                Some(_) => self.session_not_found(seq, w),
            },
            _ => self.respond(
                seq,
                w,
                405,
                &[("allow", "GET, POST, DELETE".to_owned())],
                "text/plain",
                "Method Not Allowed",
            ),
        }
    }

    /// Without sessions, or without a session header, every request is
    /// served; a session ID the server does not know is not.
    fn session_live(&self, session: Option<&str>) -> bool {
        match session {
            Some(id) if self.options.sessions => lock(&self.sessions).iter().any(|s| s == id),
            _ => true,
        }
    }

    fn session_not_found(&self, seq: u64, w: &mut TcpStream) -> io::Result<Flow> {
        self.respond(
            seq,
            w,
            404,
            &[],
            "application/json",
            r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32001,"message":"Session not found"}}"#,
        )
    }

    fn new_session(&self) -> String {
        let n = self.next_session.fetch_add(1, Ordering::SeqCst) + 1;
        let id = format!("mcp-peer-session-{n}");
        lock(&self.sessions).push(id.clone());
        id
    }

    /// Forgets a session and ends its `GET` streams. False if it was unknown.
    fn end_session(&self, id: &str) -> bool {
        let known = {
            let mut sessions = lock(&self.sessions);
            let before = sessions.len();
            sessions.retain(|s| s != id);
            sessions.len() != before
        };
        let mut streams = lock(&self.streams);
        streams.retain_mut(|stream| {
            if stream.kind != StreamKind::Get || stream.session.as_deref() != Some(id) {
                return true;
            }
            let _ = stream.writer.write_all(b"0\r\n\r\n");
            stream.ended.store(true, Ordering::SeqCst);
            self.record("streamEnd", json!({"seq": stream.seq, "by": "server"}));
            false
        });
        known
    }

    fn post(
        &self,
        seq: u64,
        session: Option<String>,
        body: &str,
        w: &mut TcpStream,
    ) -> io::Result<Flow> {
        let message = serde_json::from_str::<Value>(body).ok();
        let method = message
            .as_ref()
            .and_then(|m| m.get("method"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(code) = self.method_status(method.as_deref()) {
            return self.status(seq, w, code);
        }
        let initialize = method.as_deref() == Some("initialize");
        if !initialize && !self.session_live(session.as_deref()) {
            return self.session_not_found(seq, w);
        }
        let Some(message) = message else {
            return self.respond(
                seq,
                w,
                400,
                &[],
                "application/json",
                r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#,
            );
        };
        let actions = lock(&self.peer).handle(body).1;
        if !expects_answer(&message) {
            return self.respond(seq, w, 202, &[], "text/plain", "");
        }
        if method.as_deref() == Some("tools/call") {
            self.maybe_change_tools();
        }
        let mut lines = Vec::new();
        for action in actions {
            match action {
                Action::Delay(ms) => thread::sleep(Duration::from_millis(ms)),
                Action::Hold(file) => await_file(&file),
                Action::Send(line) => lines.push(line),
                Action::Exit(code) => self.exit(code),
                Action::Status(code) => return self.status(seq, w, code),
                Action::Expire => {
                    if let Some(id) = &session {
                        self.end_session(id);
                    }
                    return self.session_not_found(seq, w);
                }
                Action::Drop => {
                    self.record("dropped", json!({"seq": seq}));
                    return Ok(Flow::Close);
                }
            }
        }
        if lines.is_empty() {
            return self.hold(seq, w);
        }
        let mut extra = Vec::new();
        if initialize && self.options.sessions {
            extra.push(("mcp-session-id", self.new_session()));
        }
        match self.options.post_response {
            PostResponse::Json => self.respond(seq, w, 200, &extra, "application/json", &lines[0]),
            PostResponse::Sse => {
                self.start_stream(seq, w, &extra)?;
                for line in &lines {
                    self.event(seq, w, "message", line)?;
                }
                w.write_all(b"0\r\n\r\n")?;
                self.record("streamEnd", json!({"seq": seq, "by": "server"}));
                Ok(Flow::Keep)
            }
        }
    }

    fn exit(&self, code: i32) -> ! {
        self.record("exit", json!({"code": code}));
        process::exit(code)
    }

    /// The status configured for this JSON-RPC method, if any.
    fn method_status(&self, method: Option<&str>) -> Option<u16> {
        let method = method?;
        self.options
            .method_status
            .iter()
            .find(|(m, _)| m == method)
            .map(|(_, code)| *code)
    }

    /// A status answer instead of a JSON-RPC answer, with the status headers.
    fn status(&self, seq: u64, w: &mut TcpStream, code: u16) -> io::Result<Flow> {
        let headers: Vec<(&str, String)> = self
            .options
            .status_headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()))
            .collect();
        let text = format!("mcp-peer status {code}");
        self.respond(seq, w, code, &headers, "text/plain", &text)
    }

    /// No answer: keep the request open until the client gives up.
    fn hold(&self, seq: u64, w: &mut TcpStream) -> io::Result<Flow> {
        self.record("held", json!({"seq": seq}));
        while !peer_closed(w) {
            thread::sleep(Duration::from_millis(25));
        }
        self.record("clientClosed", json!({"seq": seq}));
        Ok(Flow::Close)
    }

    /// Once the named `tools/call` has arrived, and before it is answered,
    /// changes the tools and says so on every open stream.
    fn maybe_change_tools(&self) {
        let Some(at) = self.options.list_changed_at else {
            return;
        };
        let mut peer = lock(&self.peer);
        if peer.calls() < at || self.changed.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(tools) = &self.options.tools_after_change {
            peer.set_tools(tools.clone());
        }
        drop(peer);
        let note = json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"});
        self.broadcast(&note.to_string());
    }

    /// Writes one `message` event to every open stream.
    fn broadcast(&self, line: &str) {
        let mut streams = lock(&self.streams);
        if streams.is_empty() {
            self.record("notDelivered", json!({"line": line}));
        }
        streams.retain_mut(|stream| {
            match self.event(stream.seq, &mut stream.writer, "message", line) {
                Ok(_) => true,
                Err(_) => {
                    stream.ended.store(true, Ordering::SeqCst);
                    false
                }
            }
        });
    }

    // ---------------------------------------------------------------- legacy HTTP+SSE

    fn legacy_stream(&self, seq: u64, request: &Request, w: &mut TcpStream) -> io::Result<Flow> {
        if !self.authorized(request) {
            return self.unauthorized(seq, w);
        }
        let n = self.next_session.fetch_add(1, Ordering::SeqCst) + 1;
        let id = format!("legacy-{n}");
        let endpoint = format!("/messages?sessionId={id}");
        self.hold_stream(
            seq,
            StreamKind::Legacy,
            Some(id),
            w,
            Some(("endpoint", endpoint)),
        )
    }

    fn legacy_post(
        &self,
        me: &Arc<Server>,
        seq: u64,
        request: &Request,
        body: &str,
        w: &mut TcpStream,
    ) -> io::Result<Flow> {
        if !self.authorized(request) {
            return self.unauthorized(seq, w);
        }
        let session = request.query("sessionId").map(str::to_owned);
        let open = lock(&self.streams)
            .iter()
            .any(|s| s.kind == StreamKind::Legacy && s.session == session);
        if session.is_none() || !open {
            return self.respond(seq, w, 404, &[], "text/plain", "Could not find session");
        }
        let Ok(message) = serde_json::from_str::<Value>(body) else {
            return self.respond(seq, w, 400, &[], "text/plain", "Invalid message");
        };
        if let Some(code) = self.method_status(message.get("method").and_then(Value::as_str)) {
            return self.status(seq, w, code);
        }
        let actions = lock(&self.peer).handle(body).1;
        let delayed = (actions.iter()).any(|a| matches!(a, Action::Delay(_) | Action::Hold(_)));
        if message.get("method").and_then(Value::as_str) == Some("tools/call")
            && expects_answer(&message)
        {
            self.maybe_change_tools();
        }
        if let Some(action) = actions.iter().find(|a| {
            matches!(
                a,
                Action::Status(_) | Action::Expire | Action::Drop | Action::Exit(_)
            )
        }) {
            return match action {
                Action::Status(code) => self.status(seq, w, *code),
                Action::Expire => {
                    self.end_legacy(session.as_deref().unwrap_or_default());
                    self.respond(seq, w, 404, &[], "text/plain", "Could not find session")
                }
                Action::Exit(code) => self.exit(*code),
                _ => {
                    self.record("dropped", json!({"seq": seq}));
                    Ok(Flow::Close)
                }
            };
        }
        self.respond(seq, w, 202, &[], "text/plain", "Accepted")?;
        let session = session.unwrap_or_default();
        let answer = move |server: &Server| {
            for action in actions {
                match action {
                    Action::Delay(ms) => thread::sleep(Duration::from_millis(ms)),
                    Action::Hold(file) => await_file(&file),
                    Action::Send(line) => server.send_legacy(&session, &line),
                    _ => {}
                }
            }
        };
        if delayed {
            // The answer comes later on the stream; the POST connection stays free.
            let me = Arc::clone(me);
            thread::spawn(move || answer(&me));
        } else {
            answer(self);
        }
        Ok(Flow::Keep)
    }

    fn send_legacy(&self, session: &str, line: &str) {
        let mut streams = lock(&self.streams);
        streams.retain_mut(|stream| {
            if stream.kind != StreamKind::Legacy || stream.session.as_deref() != Some(session) {
                return true;
            }
            match self.event(stream.seq, &mut stream.writer, "message", line) {
                Ok(_) => true,
                Err(_) => {
                    stream.ended.store(true, Ordering::SeqCst);
                    false
                }
            }
        });
    }

    fn end_legacy(&self, session: &str) {
        lock(&self.streams).retain_mut(|stream| {
            if stream.kind != StreamKind::Legacy || stream.session.as_deref() != Some(session) {
                return true;
            }
            let _ = stream.writer.write_all(b"0\r\n\r\n");
            stream.ended.store(true, Ordering::SeqCst);
            self.record("streamEnd", json!({"seq": stream.seq, "by": "server"}));
            false
        });
    }

    // ---------------------------------------------------------------- writing

    /// Opens an event stream, registers it, and waits until either side ends it.
    fn hold_stream(
        &self,
        seq: u64,
        kind: StreamKind,
        session: Option<String>,
        w: &mut TcpStream,
        first: Option<(&str, String)>,
    ) -> io::Result<Flow> {
        let ended = Arc::new(AtomicBool::new(false));
        {
            // Held from before the headers go out: a client that answers them,
            // or the endpoint event, at once finds the stream registered.
            let mut streams = lock(&self.streams);
            self.start_stream(seq, w, &[])?;
            streams.push(Stream {
                seq,
                kind,
                session,
                writer: w.try_clone()?,
                ended: Arc::clone(&ended),
            });
            if let Some((event, data)) = first {
                self.event(seq, w, event, &data)?;
            }
        }
        loop {
            if ended.load(Ordering::SeqCst) {
                return Ok(Flow::Keep);
            }
            // Writers take the same lock, so the peek never meets a write.
            let mut streams = lock(&self.streams);
            if peer_closed(w) {
                streams.retain(|s| s.seq != seq);
                drop(streams);
                self.record("streamEnd", json!({"seq": seq, "by": "client"}));
                return Ok(Flow::Close);
            }
            drop(streams);
            thread::sleep(Duration::from_millis(25));
        }
    }

    fn start_stream(
        &self,
        seq: u64,
        w: &mut TcpStream,
        extra: &[(&str, String)],
    ) -> io::Result<()> {
        let mut headers = vec![
            ("content-type", "text/event-stream".to_owned()),
            ("cache-control", "no-cache".to_owned()),
        ];
        headers.extend(extra.iter().cloned());
        headers.push(("transfer-encoding", "chunked".to_owned()));
        headers.push(("connection", "keep-alive".to_owned()));
        let mut head = "HTTP/1.1 200 OK\r\n".to_owned();
        for (name, value) in &headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        w.write_all(head.as_bytes())?;
        self.record(
            "response",
            json!({"seq": seq, "status": 200, "headers": header_pairs(&headers), "stream": true}),
        );
        Ok(())
    }

    fn event(&self, seq: u64, w: &mut TcpStream, event: &str, data: &str) -> io::Result<()> {
        let payload = format!("event: {event}\ndata: {data}\n\n");
        // Held from before the event goes out: whatever a client asks for because of it is logged
        // after it.
        let mut log = lock(&self.log);
        w.write_all(format!("{:x}\r\n{payload}\r\n", payload.len()).as_bytes())?;
        w.flush()?;
        log.record("event", json!({"seq": seq, "event": event, "data": data}));
        Ok(())
    }

    fn respond(
        &self,
        seq: u64,
        w: &mut TcpStream,
        status: u16,
        extra: &[(&str, String)],
        content_type: &str,
        body: &str,
    ) -> io::Result<Flow> {
        let mut headers = Vec::new();
        if !body.is_empty() {
            headers.push(("content-type", content_type.to_owned()));
        }
        headers.extend(extra.iter().cloned());
        headers.push(("content-length", body.len().to_string()));
        headers.push(("connection", "keep-alive".to_owned()));
        let mut head = format!("HTTP/1.1 {status} {}\r\n", reason(status));
        for (name, value) in &headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        w.write_all(head.as_bytes())?;
        w.write_all(body.as_bytes())?;
        w.flush()?;
        self.record(
            "response",
            json!({"seq": seq, "status": status, "headers": header_pairs(&headers), "bodyUtf8": body}),
        );
        Ok(Flow::Keep)
    }
}

/// Requests carry a method and an ID; notifications and responses do not
/// get an answer of their own.
fn expects_answer(message: &Value) -> bool {
    match message.as_object() {
        Some(m) => m.contains_key("method") && m.contains_key("id"),
        None => true,
    }
}

fn header_pairs(headers: &[(&str, String)]) -> Vec<Value> {
    headers.iter().map(|(n, v)| json!([n, v])).collect()
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

fn read_request(reader: &mut impl BufRead) -> io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.trim_end().splitn(3, ' ');
    let method = parts.next().unwrap_or("").to_owned();
    let target = parts.next().unwrap_or("").to_owned();
    let mut headers = Vec::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let text = line.trim_end_matches(['\r', '\n']);
        if text.is_empty() {
            break;
        }
        if let Some((name, value)) = text.split_once(':') {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let mut request = Request {
        method,
        target,
        headers,
        body: Vec::new(),
    };
    if request
        .header("transfer-encoding")
        .is_some_and(|v| v.eq_ignore_ascii_case("chunked"))
    {
        loop {
            line.clear();
            reader.read_line(&mut line)?;
            let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or("0"), 16)
                .unwrap_or(0);
            let mut chunk = vec![0; size + 2];
            reader.read_exact(&mut chunk)?;
            if size == 0 {
                break;
            }
            request.body.extend_from_slice(&chunk[..size]);
        }
    } else if let Some(length) = request
        .header("content-length")
        .and_then(|v| v.parse::<usize>().ok())
    {
        request.body = vec![0; length];
        reader.read_exact(&mut request.body)?;
    }
    Ok(Some(request))
}

/// True once the client has closed or reset its side of the connection.
fn peer_closed(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return true;
    }
    let mut byte = [0u8; 1];
    let closed = match stream.peek(&mut byte) {
        Ok(0) => true,
        Ok(_) => false,
        Err(error) => error.kind() != io::ErrorKind::WouldBlock,
    };
    let _ = stream.set_nonblocking(false);
    closed
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::peer::Options;

    fn request(target: &str, headers: &[(&str, &str)]) -> Request {
        Request {
            method: "POST".to_owned(),
            target: target.to_owned(),
            headers: headers
                .iter()
                .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
                .collect(),
            body: Vec::new(),
        }
    }

    #[test]
    fn requests_parse_with_chunked_and_sized_bodies() {
        let raw = b"POST /mcp?x=1 HTTP/1.1\r\nMcp-Session-Id: s1\r\nContent-Length: 2\r\n\r\n{}";
        let parsed = read_request(&mut &raw[..]).unwrap().unwrap();
        assert_eq!(parsed.path(), "/mcp");
        assert_eq!(parsed.query("x"), Some("1"));
        assert_eq!(parsed.header("mcp-session-id"), Some("s1"));
        assert_eq!(parsed.body, b"{}");
        let raw = b"POST /mcp HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n";
        let parsed = read_request(&mut &raw[..]).unwrap().unwrap();
        assert_eq!(parsed.body, b"abc");
        assert!(read_request(&mut &b""[..]).unwrap().is_none());
    }

    #[test]
    fn queries_name_their_values() {
        let r = request("/messages?a=b&sessionId=legacy-1", &[]);
        assert_eq!(r.query("sessionId"), Some("legacy-1"));
        assert_eq!(r.query("c"), None);
        assert_eq!(request("/messages", &[]).query("sessionId"), None);
    }

    #[test]
    fn only_requests_expect_an_answer() {
        assert!(expects_answer(
            &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})
        ));
        assert!(!expects_answer(
            &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
        ));
        assert!(!expects_answer(
            &json!({"jsonrpc": "2.0", "id": 1, "result": {}})
        ));
        assert!(expects_answer(&json!([1, 2])));
    }

    /// A client may answer an event at once with a request on another connection. The log has that
    /// request after the event, so an event does not go out while something else is being logged.
    #[test]
    fn nothing_is_logged_between_an_event_and_its_record() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut writer, _) = listener.accept().unwrap();
        let server = Server {
            base: String::new(),
            options: HttpOptions::new(([127, 0, 0, 1], 0).into()),
            peer: Mutex::new(Peer::new(Options::default())),
            log: Mutex::new(Log {
                out: Box::new(io::sink()),
                started: Instant::now(),
            }),
            seq: AtomicU64::new(0),
            conns: AtomicU64::new(0),
            next_session: AtomicU64::new(0),
            sessions: Mutex::default(),
            streams: Mutex::default(),
            changed: AtomicBool::new(false),
        };
        let arrives = |within: Duration| {
            client.set_read_timeout(Some(within)).unwrap();
            client.peek(&mut [0]).is_ok()
        };
        thread::scope(|scope| {
            let another = lock(&server.log);
            scope.spawn(|| server.event(1, &mut writer, "message", "{}"));
            let early = arrives(Duration::from_millis(500));
            drop(another);
            assert!(!early, "the event went out before it could be logged");
            assert!(arrives(Duration::from_secs(20)));
        });
    }

    #[test]
    fn post_responses_parse() {
        assert_eq!(PostResponse::parse("sse"), Ok(PostResponse::Sse));
        assert_eq!(PostResponse::parse("json"), Ok(PostResponse::Json));
        assert!(PostResponse::parse("xml").is_err());
    }
}
