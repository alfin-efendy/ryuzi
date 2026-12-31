//! Streamable HTTP and legacy SSE for print-mode MCP peers. Streamable HTTP
//! answers on the POST itself. Legacy SSE answers on the original GET stream.
//! Calls to one server go beside each other, each on a connection of its own.
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use ::http::{HeaderName, HeaderValue, Uri};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

use super::{
    cancelled_question, cleaned, lock, CallResult, Connection, Error, Exchange, Mark, Peer,
    Protocol, Relisted, Tool, Transport, Waiting, ABORTED, BODY_LIMIT, CANCELLED, PIPE_POLL,
    START_LIMIT, USER_CANCEL,
};
use crate::adapters::output::http::{Endpoint, PageClock, Persistent};
use crate::application::tools::Cancel;
use crate::identity::USER_AGENT;

#[derive(Clone)]
pub struct Config {
    legacy: bool,
    url: String,
    headers: BTreeMap<String, String>,
    /// The server's own limit of a call.
    timeout: Option<Duration>,
    /// Whether nobody can answer a question the server asks inside a call: so for print mode's
    /// connection, not for the shell's.
    pub(super) unattended: bool,
    #[cfg(test)]
    first_change_pending: Arc<std::sync::OnceLock<bool>>,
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
        let legacy = entry["type"] == "sse";
        for field in entry.as_object().unwrap().keys() {
            if !matches!(field.as_str(), "type" | "url")
                && (legacy || !matches!(field.as_str(), "headers" | "timeout"))
            {
                return Err(format!("unsupported field {field} on server {name}"));
            }
        }
        let env = |key: &str| std::env::var(key).ok();
        let kind = if legacy { "sse" } else { "http" };
        let url = entry["url"]
            .as_str()
            .filter(|url| !url.trim().is_empty())
            .ok_or_else(|| format!("{name}.url must be a nonempty string for type {kind}"))?;
        let invalid_char = |s: &str| s.contains(['\r', '\n', '\0']);
        let expanded = if legacy {
            url.to_owned()
        } else {
            expand(url, env)
        };
        if invalid_char(&expanded) {
            return Ok(super::Config::InvalidHttp("the URL"));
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
                    | "mcp-name"
                    | "mcp-method" => return Err(invalid()),
                    other => other,
                };
                headers.insert(key.to_owned(), value);
            }
        }
        let timeout = match entry.get("timeout") {
            Some(ms) => Some(
                ms.as_u64()
                    .filter(|&ms| ms > 0)
                    .map(Duration::from_millis)
                    .filter(|&duration| Instant::now().checked_add(duration).is_some())
                    .ok_or_else(|| {
                        format!("{name}.timeout must be a positive number of milliseconds")
                    })?,
            ),
            None => None,
        };
        Ok(super::Config::Http(Self {
            legacy,
            url: expanded,
            headers,
            timeout,
            unattended: false,
            #[cfg(test)]
            first_change_pending: Arc::default(),
        }))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    ProxyAuth(bool),
    Tunnel(u16),
    SseTunnelForbidden,
    Refused,
    InvalidCharacter(&'static str),
    NeedsAuth,
    Forbidden(String),
    InsufficientScope(String),
    Status(u16),
    ServerError(String),
    /// The legacy transport's POST was refused, with its status and body.
    NotAccepted(u16, String),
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
    proxy: Option<Endpoint>,
    retries: Option<Retries>,
    name: String,
    config: Config,
    endpoint: Endpoint,
    target: String,
    first_request: bool,
    retry: Option<PageClock>,
    retry_after: Option<(Instant, String)>,
    post: Option<Persistent>,
    stream: Option<Stream>,
    version: Option<String>,
    id: Option<String>,
    relist: bool,
    failed: bool,
    /// Whether initialize answered capabilities.tools.listChanged true.
    list_changed: bool,
    /// Start-up has listed the tools; it lasts across sessions.
    listed: bool,
    /// The session's next request ID, which every request of it takes, its stream's listing too.
    ids: Arc<AtomicU64>,
    /// The tools the session's stream listed again. Each session has its own, so that a list of
    /// an ended session is never taken up.
    relisted: Relisted,
    /// Legacy SSE: the requests that wait for their answers on the session's stream, and where
    /// the answer to this hold's last one comes.
    answers: Arc<Waiting<Value, Fault>>,
    answer: Option<mpsc::Receiver<Value>>,
    /// Gives up what waits here. A call's is its own.
    cancel: Cancel,
    /// A call runs here apart, so that its stop says it was aborted.
    apart: bool,
    /// A call's hold: its server's session ([`take_part`]).
    home: Home,
}

/// The session of a server, which its calls share but do not keep: it ends with its [`Peer`].
/// None while the next one opens ([`renew`]).
type Home = Weak<Mutex<Option<Protocol<Session>>>>;

/// The independent GET stream: held unread, read for list changes, or read for the legacy
/// transport's answers. Each only keeps the stream open until it is dropped.
#[allow(dead_code)]
enum Stream {
    Legacy(Watch),
    Held(Persistent),
    Read(Watch),
}

/// The threads that read a GET stream and, for list changes, list the tools again. Dropping it
/// ends both: the reader is joined, which closes the stream before print mode ends
/// (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1].expect.peer: at
/// exit no DELETE, conn 1 reaches end of stream); a listing is left to give up on its own, so
/// that nothing waits for it.
struct Watch {
    mark: Arc<Mark>,
    cancel: Cancel,
    reader: Option<thread::JoinHandle<()>>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.mark.update(|state| state.closed = true);
        // Each read and each listing gives up within a poll of the cancel (100 ms).
        self.cancel.cancel();
        if let Some(thread) = self.reader.take() {
            let _ = thread.join();
        }
    }
}

/// How long a call of a server without a `timeout` waits for the head of its response
/// (fixtures/background/mcp-move-servers-120x40.json, http-default).
const HEAD_LIMIT: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 60 });
/// How long a call that is given up waits for the server to take its cancellation, which a server
/// at work on the call may not. The caller waits for it, up to a second when it stops a call.
const TOLD_LIMIT: Duration = Duration::from_millis(500);

// A held stream has no deadline of its own: the session's end closes it.
const HELD: Duration = Duration::from_secs(365 * 24 * 60 * 60);

fn session_for(name: String, config: Config) -> Result<Session, Error> {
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
    let proxy = crate::adapters::output::http::proxy_for(&endpoint, |key| std::env::var(key).ok())
        .map_err(|_| Error::Failed("Invalid MCP proxy".into()))?;
    Ok(Session {
        proxy,
        retries: None,
        name,
        config,
        endpoint,
        target,
        first_request: true,
        retry: None,
        retry_after: None,
        post: None,
        stream: None,
        version: None,
        id: None,
        relist: false,
        failed: false,
        list_changed: false,
        listed: false,
        ids: Arc::default(),
        relisted: Relisted::default(),
        answers: Arc::default(),
        answer: None,
        cancel: Cancel::default(),
        apart: false,
        home: Home::new(),
    })
}

// A tool request waits for the next scheduled attempt, never starting one
// itself. Dropping the failed session stops the worker even between attempts.
struct Retries {
    cancel: Cancel,
    finished: std::sync::mpsc::Receiver<()>,
    /// Held while a failed attempt is logged and told, so that whoever saw it in the log and
    /// then waits, waits for the next one.
    telling: std::sync::Arc<std::sync::Mutex<()>>,
    #[cfg(test)]
    step: Option<Step>,
}

/// Told where an attempt and a wait are, so that a test can hold them there.
#[cfg(test)]
type Step = Arc<dyn Fn(&'static str) + Send + Sync>;

#[cfg(test)]
thread_local! {
    /// Taken by the next [`Retries`] that this thread starts.
    static STEP: std::cell::RefCell<Option<Step>> = const { std::cell::RefCell::new(None) };
}

impl Drop for Retries {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl Retries {
    fn start(
        name: String,
        last_only: bool,
        attempt: impl Fn(&Cancel) -> bool + Send + 'static,
    ) -> Self {
        let cancel = Cancel::default();
        let stop = cancel.clone();
        let (send, finished) = std::sync::mpsc::channel();
        let telling = std::sync::Arc::new(std::sync::Mutex::new(()));
        let told = telling.clone();
        #[cfg(test)]
        let step = STEP.take();
        #[cfg(test)]
        let worker_step = step.clone();
        let _ = thread::Builder::new().spawn(move || {
            for (index, delay) in [500, 1500, 4000].into_iter().enumerate() {
                let until = Instant::now() + Duration::from_millis(delay);
                while Instant::now() < until {
                    if stop.is_cancelled() {
                        return;
                    }
                    thread::sleep(
                        until
                            .saturating_duration_since(Instant::now())
                            .min(Duration::from_millis(50)),
                    );
                }
                if last_only && index < 2 {
                    continue;
                }
                if stop.is_cancelled() || !attempt(&stop) {
                    break;
                }
                let _telling = told.lock().unwrap_or_else(|e| e.into_inner());
                super::stdio::record(
                    &name,
                    &Error::Failed(format!("Retry attempt {} failed", index + 1)),
                );
                #[cfg(test)]
                if let Some(step) = &worker_step {
                    step("logged");
                }
                if send.send(()).is_err() {
                    break;
                }
            }
        });
        Self {
            cancel,
            finished,
            telling,
            #[cfg(test)]
            step,
        }
    }

    fn wait(&self, cancel: &Cancel) {
        {
            #[cfg(test)]
            if let (Some(step), Err(_)) = (&self.step, self.telling.try_lock()) {
                step("held back");
            }
            let _told = self.telling.lock().unwrap_or_else(|e| e.into_inner());
            while self.finished.try_recv().is_ok() {}
        }
        #[cfg(test)]
        if let Some(step) = &self.step {
            step("looks for the next");
        }
        while !cancel.is_cancelled() {
            match self.finished.recv_timeout(Duration::from_millis(50)) {
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                _ => break,
            }
        }
    }
}

// A reconnect negotiates a fresh session with the same proxy and retry policy.
fn startup_fault(io: &mut Session, fault: Fault) -> Fault {
    match fault {
        Fault::Refused => {
            let endpoint = io.endpoint.clone();
            io.retries = Some(Retries::start(io.name.clone(), false, move |cancel| {
                let clock =
                    PageClock::new(Instant::now() + START_LIMIT, START_LIMIT, cancel.clone());
                // Recovery is unrecorded. Stop at a successful TCP connection
                // without sending headers or changing the inventory.
                (0..2).all(|_| {
                    matches!(Persistent::connect(&endpoint, &clock),
                    Err(e) if e.kind() == io::ErrorKind::ConnectionRefused)
                })
            }));
            Fault::Refused
        }
        Fault::Tunnel(status @ (403 | 407)) if status == 403 || !io.config.legacy => {
            let endpoint = io.endpoint.clone();
            let proxy = io.proxy.clone().unwrap();
            let legacy = io.config.legacy;
            let last_only = status == 403 && !legacy;
            io.retries = Some(Retries::start(io.name.clone(), last_only, move |cancel| {
                let clock =
                    PageClock::new(Instant::now() + START_LIMIT, START_LIMIT, cancel.clone());
                let attempts = if status == 407 { 2 } else { 1 };
                (0..attempts).all(|_| matches!(tunnel(&proxy, &endpoint, &clock), Err(Fault::Tunnel(code)) if code == status))
            }));
            if legacy {
                Fault::SseTunnelForbidden
            } else {
                Fault::Tunnel(status)
            }
        }
        other => other,
    }
}

pub(super) fn connect(name: String, config: Config, refused: &mut super::Refused) -> Connection {
    let io = session_for(name, config)?;
    let mut protocol = Protocol {
        io,
        next_id: 0,
        meta: None,
    };
    let (info, tools) = match protocol.handshake(Instant::now() + START_LIMIT) {
        Ok(connected) => connected,
        Err(Error::Http(fault)) => {
            let fault = startup_fault(&mut protocol.io, fault);
            if protocol.io.retries.is_some()
                || matches!(
                    fault,
                    Fault::Forbidden(_) | Fault::InsufficientScope(_) | Fault::ProxyAuth(_)
                )
            {
                // Keep the retry worker or POST socket until a call names this server.
                let name = protocol.io.name.clone();
                refused.insert(name, Arc::new(Mutex::new(protocol)));
            }
            return Err(Error::Http(fault));
        }
        Err(error) => return Err(protocol.io.mask(error)),
    };
    protocol.io.listed();
    Ok((
        Peer {
            launch: None,
            info,
            transport: Transport::Http(Arc::new(Mutex::new(Some(protocol)))),
            relisted: None,
            apart: Default::default(),
            again: Default::default(),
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

// Only follow an unambiguous quoted parameter. A broken
// parameter list does not undo the Bearer challenge.
fn bearer_param<'a>(mut params: &'a str, key: &str) -> Option<&'a str> {
    let mut found = None;
    loop {
        let (name, value) = params.trim_start().split_once('=')?;
        HeaderName::from_bytes(name.trim_end().as_bytes()).ok()?;
        let (value, rest) = value.trim_start().strip_prefix('"')?.split_once('"')?;
        if value.contains('\\') {
            return None;
        }
        if name.trim_end().eq_ignore_ascii_case(key) && found.replace(value).is_some() {
            return None;
        }
        let rest = rest.trim_start();
        if rest.is_empty() {
            return found;
        }
        params = rest.strip_prefix(',')?;
    }
}

fn tunnel(proxy: &Endpoint, endpoint: &Endpoint, clock: &PageClock) -> Result<Persistent, Fault> {
    let mut connection = Persistent::connect(proxy, clock)?;
    let host = endpoint.authority();
    let request =
        format!("CONNECT {host} HTTP/1.1\r\nHost: {host}\r\nProxy-Connection: Keep-Alive\r\n\r\n");
    let (status, _) = connection.request(request.as_bytes(), clock.clone())?;
    if !(200..300).contains(&status) {
        return Err(Fault::Tunnel(status));
    }
    Ok(connection.start_tls(endpoint)?)
}

/// Makes the call of `name` over the session `home`, on a hold of its own beside the calls that
/// wait there: its result, and the tools listed again that it took up. The call follows `cancel`;
/// one that runs `apart` says that its stop aborted it.
pub(super) fn call(
    home: &Home,
    name: &str,
    arguments: Value,
    tool_use_id: &str,
    cancel: Option<&Cancel>,
    apart: bool,
) -> (Result<CallResult, Error>, Option<Vec<Tool>>) {
    let cancel = cancel.cloned().unwrap_or_default();
    let Some(mut held) = take_part(home, &cancel, None) else {
        return (Err(Error::Failed(CANCELLED.into())), None);
    };
    held.io.apart = apart;
    let result = held.call_http(name, arguments, tool_use_id);
    let result = result.map_err(|error| held.io.mask(error));
    let result = result.map(|result| cleaned(result, |text| held.io.clean(text)));
    // A session that failed (401 or 403, or no reconnect) gives none.
    let relisted = held.io.relisted.after_call(held.io.live());
    if let Some(server) = home.upgrade() {
        if let Some(session) = &mut *lock(&server) {
            session.io.settle(held.io);
        }
    }
    (result, relisted)
}

/// A hold on the server's session for a call that follows `cancel`. It waits while the next
/// session opens, and while the one that `ended` for the call still stands. None once `cancel` is
/// set or the server is gone.
fn take_part(
    home: &Home,
    cancel: &Cancel,
    ended: Option<&Arc<AtomicU64>>,
) -> Option<Protocol<Session>> {
    while !cancel.is_cancelled() {
        let server = home.upgrade()?;
        let mut session = lock(&server);
        let stands = |session: &&mut Protocol<Session>| {
            ended.is_none_or(|ended| !Arc::ptr_eq(&session.io.ids, ended))
        };
        if let Some(session) = session.as_mut().filter(stands) {
            let mut held = session.hold(home);
            held.io.cancel = cancel.clone();
            return Some(held);
        }
        drop(session);
        drop(server);
        thread::sleep(PIPE_POLL);
    }
    None
}

/// Opens a session in the place of the one whose requests took their IDs from `ended`, unless
/// another call had that done.
fn renew(home: &Home, ended: &Arc<AtomicU64>) {
    let Some(server) = home.upgrade() else {
        return;
    };
    let over = lock(&server).take_if(|session| Arc::ptr_eq(&session.io.ids, ended));
    if let Some(mut session) = over {
        session.reconnect();
        *lock(&server) = Some(session);
    }
}

impl Session {
    /// Another hold on the same session, for requests of its own beside the others.
    fn fork(&self) -> Self {
        Self {
            proxy: self.proxy.clone(),
            retries: None,
            name: self.name.clone(),
            config: self.config.clone(),
            endpoint: self.endpoint.clone(),
            target: self.target.clone(),
            first_request: false,
            retry: None,
            retry_after: None,
            post: None,
            stream: None,
            version: self.version.clone(),
            id: self.id.clone(),
            relist: false,
            failed: self.failed,
            list_changed: self.list_changed,
            listed: self.listed,
            ids: self.ids.clone(),
            relisted: self.relisted.clone(),
            answers: self.answers.clone(),
            answer: None,
            cancel: Cancel::default(),
            apart: false,
            home: Home::new(),
        }
    }

    /// Takes up what a call found on its `held` session, unless another session took this one's
    /// place: its failure, a pending listing and, where none is kept, its open connection.
    fn settle(&mut self, held: Self) {
        if !Arc::ptr_eq(&self.ids, &held.ids) {
            return;
        }
        self.relist |= held.relist;
        if held.failed {
            self.failed = true;
            self.stream = None;
        }
        if self.post.is_none() {
            self.post = held.post;
        }
    }

    /// The connection kept from an earlier exchange, taken out, unless the server has ended it
    /// since. No byte of the next request has gone out on such a one, so sending that request on
    /// a new connection sends it once. From the first byte on nothing says whether the server
    /// acted on a request: one that fails after it is never sent again.
    fn kept(&mut self) -> Option<Persistent> {
        self.post.take().filter(Persistent::is_open)
    }

    fn dial(&self, clock: &PageClock) -> Result<Persistent, Fault> {
        match &self.proxy {
            Some(proxy) if self.endpoint.secure() => tunnel(proxy, &self.endpoint, clock),
            Some(proxy) => Ok(Persistent::connect(proxy, clock)?),
            None => Persistent::connect(&self.endpoint, clock).map_err(|e| {
                if e.kind() == io::ErrorKind::ConnectionRefused {
                    Fault::Refused
                } else {
                    e.into()
                }
            }),
        }
    }

    fn request_line(&self, method: &str, target: &str) -> String {
        if self.proxy.is_some() && !self.endpoint.secure() {
            format!(
                "{method} http://{}{target} HTTP/1.1\r\nProxy-Connection: Keep-Alive\r\n",
                self.endpoint.host_header()
            )
        } else {
            format!("{method} {target} HTTP/1.1\r\n")
        }
    }

    fn clock(&self, deadline: Instant) -> PageClock {
        self.retry.clone().unwrap_or_else(|| {
            PageClock::new(
                deadline,
                deadline.saturating_duration_since(Instant::now()),
                self.cancel.clone(),
            )
        })
    }

    pub(super) fn clean(&self, text: &str) -> String {
        let values = self.config.headers.values().flat_map(|value| {
            let token = value.split_once(' ').and_then(|(scheme, token)| {
                (!scheme.is_empty()
                    && !scheme.contains(char::is_whitespace)
                    && !token.contains(char::is_whitespace))
                .then_some(token)
            });
            std::iter::once(value.as_str()).chain(token)
        });
        super::stdio::clean(text, values)
    }

    pub(super) fn mask(&self, error: Error) -> Error {
        match error {
            Error::Failed(_) | Error::Rpc(_) => {
                Error::Failed(self.clean(&super::stdio::reason(&error)))
            }
            other => other,
        }
    }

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

    /// What a failed call quotes of the server's answer: the recordings quote the whole small
    /// body. Larger sizes are unmeasured, so quote at most the first 2,000 characters.
    fn quote(&self, bytes: &[u8]) -> String {
        let body = self.clean(&String::from_utf8_lossy(bytes));
        body.chars().take(2000).collect()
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

    fn metadata(
        &mut self,
        target: &str,
        resource: bool,
        deadline: Instant,
    ) -> Option<(u16, Vec<u8>)> {
        // These GETs have their own headers, independent of the configured MCP headers.
        let (first, last) = if resource {
            ("", "Accept: */*\r\n")
        } else {
            ("Accept: application/json\r\n", "")
        };
        let request = format!(
            "{}{first}Accept-Encoding: identity\r\n\
             MCP-Protocol-Version: 2025-11-25\r\nUser-Agent: {USER_AGENT}\r\n\
             Connection: keep-alive\r\n{last}Host: {}\r\n\r\n",
            self.request_line("GET", target),
            self.endpoint.host_header()
        );
        let clock = self.clock(deadline);
        let mut connection = match self.kept() {
            Some(c) => c,
            None => self.dial(&clock).ok()?,
        };
        let (status, headers) = connection.request(request.as_bytes(), clock).ok()?;
        let bytes = self.discovery_body(connection, &headers).ok()?;
        Some((status, bytes))
    }

    // Only the all-404 fallback is recorded. Stop on metadata, redirects or
    // transport errors. Registration is not available in this client.
    fn discover_scope(&mut self, deadline: Instant) {
        let path = self.target.split('?').next().unwrap().trim_end_matches('/');
        let resource = "/.well-known/oauth-protected-resource";
        if !path.is_empty()
            && !matches!(
                self.metadata(&format!("{resource}{path}"), true, deadline),
                Some((404, _))
            )
        {
            return;
        }
        for (target, resource) in [
            (resource, true),
            ("/.well-known/oauth-authorization-server", false),
            ("/.well-known/openid-configuration", false),
        ] {
            if !matches!(self.metadata(target, resource, deadline), Some((404, _))) {
                break;
            }
        }
    }

    fn discover_auth(
        &mut self,
        params: &str,
        connection: Persistent,
        headers: &[(String, String)],
        deadline: Instant,
    ) -> Option<Value> {
        let target = self.metadata_target(bearer_param(params, "resource_metadata")?)?;
        self.discovery_body(connection, headers).ok()?;
        let (200, bytes) = self.metadata(&target, true, deadline)? else {
            return None;
        };
        let resource: Value = serde_json::from_slice(&bytes).ok()?;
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
        let (200, bytes) = self.metadata(&target, false, deadline)? else {
            return None;
        };
        serde_json::from_slice(&bytes).ok()
    }

    fn request(&self, message: Option<&Value>) -> Result<String, Fault> {
        let mut headers =
            BTreeMap::from([("Accept-Encoding", "identity"), ("User-Agent", USER_AGENT)]);
        let encoded;
        let method = if let Some(message) = message {
            headers.insert("Accept", "application/json, text/event-stream");
            headers.insert("Content-Type", "application/json");
            if message["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"]
                == super::MODERN
            {
                headers.insert("mcp-method", message["method"].as_str().unwrap());
                headers.insert("mcp-protocol-version", super::MODERN);
                if let Some(name) = message["params"]["name"].as_str() {
                    let plain = name.trim() == name
                        && name.bytes().all(|b| (32..=126).contains(&b))
                        && !(name.starts_with("=?base64?") && name.ends_with("?="));
                    headers.insert(
                        "mcp-name",
                        if plain {
                            name
                        } else {
                            encoded = format!("=?base64?{}?=", STANDARD.encode(name));
                            &encoded
                        },
                    );
                }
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
            headers.entry(key).or_insert(value);
        }
        let mut request = self.request_line(method, &self.target);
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
        Ok(request)
    }

    fn open_legacy(&mut self, deadline: Instant) -> Result<(), Fault> {
        let clock = self.clock(deadline);
        let mut get = self.dial(&clock)?;
        let (status, headers) = get.request(self.request(None)?.as_bytes(), clock.clone())?;
        if status == 403 && self.proxy.is_some() {
            return Err(Fault::Forbidden(String::new()));
        }
        if status == 407 && self.proxy.is_some() {
            return Err(Fault::ProxyAuth(true));
        }
        let media = header(&headers, "content-type").unwrap_or_default();
        if status != 200
            || !media
                .split(';')
                .next()
                .unwrap()
                .trim()
                .eq_ignore_ascii_case("text/event-stream")
        {
            return Err(Fault::Malformed);
        }
        let chunked = header(&headers, "transfer-encoding")
            .is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
        let mut stream = get.into_stream(content_length(&headers)?, chunked);
        let target = read_events(stream.reader(clock), b"endpoint", |data| {
            Some(
                std::str::from_utf8(data)
                    .ok()?
                    .strip_suffix('\n')?
                    .to_owned(),
            )
        })?;
        // The recording gives an origin-relative path. Never follow a supplied authority.
        if !target.starts_with('/')
            || target.starts_with("//")
            || target.contains(['\\', '#'])
            || target.parse::<::http::uri::PathAndQuery>().is_err()
        {
            return Err(Fault::Malformed);
        }
        self.target = target;
        let cancel = Cancel::default();
        let clock = PageClock::new(Instant::now() + HELD, HELD, cancel.clone());
        let answers = Arc::new(Waiting::default());
        self.answers = answers.clone();
        let reader = thread::Builder::new().spawn(move || {
            let end = read_events(stream.reader(clock), b"message", |data| {
                if let Some(reply) = reply(data) {
                    if let Some(waiting) = answers.take(&reply["id"]) {
                        let _ = waiting.send(reply);
                    }
                }
                None::<()>
            });
            answers.end(end.err().unwrap_or(Fault::Malformed));
        })?;
        self.stream = Some(Stream::Legacy(Watch {
            mark: Arc::default(),
            cancel,
            reader: Some(reader),
        }));
        Ok(())
    }

    /// The answer over the legacy stream to the request sent last, by `deadline`.
    fn legacy_answer(&mut self, deadline: Instant) -> Result<Value, Fault> {
        let clock = self.clock(deadline);
        let answer = self.answer.take().ok_or(Fault::Dropped)?;
        loop {
            match answer.recv_timeout(clock.wait(deadline)?.min(PIPE_POLL)) {
                Ok(answer) => return Ok(answer),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(self.answers.ended().unwrap_or(Fault::Dropped));
                }
            }
        }
    }

    /// Sends `message`, or the GET that opens the session's stream, and takes its answer, all by
    /// `deadline`.
    fn send(&mut self, message: Option<&Value>, deadline: Instant) -> Result<Value, Fault> {
        self.send_until(message, deadline, deadline)
    }

    /// As [`Session::send`], with the head of the response by `deadline` and the answer by
    /// `answered_by`.
    fn send_until(
        &mut self,
        message: Option<&Value>,
        deadline: Instant,
        answered_by: Instant,
    ) -> Result<Value, Fault> {
        let first = std::mem::take(&mut self.first_request);
        let clock = self.clock(deadline);
        let mut connection = match self.kept() {
            Some(c) => c,
            None => match self.dial(&clock) {
                Err(Fault::Tunnel(407)) if first => self.dial(&clock)?,
                Err(Fault::Refused) if first && !self.config.legacy && !self.endpoint.secure() => {
                    // One fallback after the refused negotiation probe.
                    return match Persistent::connect(&self.endpoint, &clock) {
                        Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                            Err(Fault::Refused)
                        }
                        _ => Err(Fault::Dropped),
                    };
                }
                Err(Fault::Refused) => return Err(Fault::Dropped),
                other => other?,
            },
        };
        if self.config.legacy {
            // The answer can come before the POST is acknowledged.
            let id = message.and_then(|message| message.get("id"));
            self.answer = id.map(|id| self.answers.enter(id));
        }
        let (status, headers) = connection
            .request(self.request(message)?.as_bytes(), clock)
            .map_err(|error| {
                // The shared head reader reports EOF both at the byte limit and
                // at a real disconnect. Only the former has more input.
                if error.kind() == io::ErrorKind::UnexpectedEof && connection.has_more() {
                    Fault::Malformed
                } else {
                    Fault::from(error)
                }
            })?;
        // A legacy POST only delivers its message, which any 2xx acknowledges. A refused one
        // fails its own call alone and leaves the stream to the others
        // (fixtures/background/mcp-move-trouble-print.json, sse-refused and sse-ack-200). In
        // particular, do not run Streamable HTTP sign-in discovery or retries on this endpoint.
        if self.config.legacy && !(200..300).contains(&status) {
            let body = self.discovery_body(connection, &headers);
            let body = self.quote(&body.unwrap_or_default());
            return Err(Fault::NotAccepted(status, body));
        }
        let header = |name: &str| header(&headers, name);
        let probe =
            message.is_some_and(|m| m["method"] == "server/discover" && m.get("id").is_some());
        if status == 407 && self.proxy.is_some() && !self.endpoint.secure() {
            if probe {
                return Ok(Value::Null);
            }
            if message.is_some_and(|m| m["method"] == "initialize") {
                // Check the same URL once for legacy SSE. Never answer a proxy
                // challenge or send configured server headers on this fallback.
                if self.config.headers.is_empty() {
                    let _ = self.open_legacy(deadline);
                }
                return Err(Fault::ProxyAuth(false));
            }
        }
        if first && probe && status == 401 {
            if let Some(params) = header("www-authenticate").and_then(bearer_params) {
                // The challenge determines the status even if discovery fails.
                let _ = self.discover_auth(params, connection, &headers, deadline);
                return Err(Fault::NeedsAuth);
            }
        }
        if status == 403 && probe {
            // Static headers with a start-up 403 are still to be measured.
            // Keep them configured: a peer may refuse only the probe.
            let _ = self.discovery_body(connection, &headers);
            return Ok(Value::Null);
        }
        if status == 403
            && message.is_some_and(|m| {
                m["method"] == "initialize"
                    || (m["method"] == "tools/call" && self.version.is_some())
            })
        {
            let bytes = self.discovery_body(connection, &headers)?;
            if let Some(params) = header("www-authenticate")
                .and_then(bearer_params)
                .filter(|params| bearer_param(params, "error") == Some("insufficient_scope"))
            {
                if self.retry.is_none() {
                    self.discover_scope(deadline);
                }
                let message = match bearer_param(params, "scope") {
                    Some(scope) => format!("Insufficient scope: required {scope}"),
                    None => "Insufficient scope".into(),
                };
                return Err(Fault::InsufficientScope(
                    self.clean(&message).chars().take(2000).collect(),
                ));
            }
            return Err(Fault::Forbidden(self.quote(&bytes)));
        }
        if matches!(status, 401 | 403) {
            self.failed = true;
            self.stream = None;
            return Err(Fault::Status(status));
        }
        // Only a received HTTP response can trigger fallback. A lost connection
        // before the response head or a timeout is a transport failure.
        if (200..300).contains(&status) {
            connection.hold(self.clock(answered_by));
        }
        match self.response(connection, status, &headers, message, probe, answered_by) {
            Err(Fault::Malformed | Fault::Dropped) if probe => Ok(Value::Null),
            result => result,
        }
    }

    fn response(
        &mut self,
        mut connection: Persistent,
        status: u16,
        headers: &[(String, String)],
        message: Option<&Value>,
        probe: bool,
        deadline: Instant,
    ) -> Result<Value, Fault> {
        let header = |name: &str| header(headers, name);
        let length = content_length(headers)?;
        let chunked =
            header("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
        if message.is_none() && status == 200 && !self.config.legacy {
            self.stream = Some(if self.list_changed {
                self.watch(connection, length, chunked)
            } else {
                Stream::Held(connection)
            });
            return Ok(Value::Null);
        }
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
            !self.config.legacy
                && (probe || (200..300).contains(&status))
                && media.eq_ignore_ascii_case("text/event-stream")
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
        if probe {
            return Ok(event
                .or_else(|| matching_reply(&bytes, &json!(super::PROBE_ID)))
                .unwrap_or(Value::Null));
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
            return Err(Fault::ServerError(self.quote(&bytes)));
        }
        if !(200..300).contains(&status) {
            return Err(Fault::Status(status));
        }
        let Some(request) = request else {
            return Ok(Value::Null);
        };
        let answer = if self.config.legacy {
            self.legacy_answer(deadline)?
        } else {
            match event {
                Some(reply) => reply,
                None => answer(media, &bytes, &request["id"])?,
            }
        };
        if request["method"] == "initialize" {
            if let Some(id) = header("mcp-session-id").filter(|_| !self.config.legacy) {
                HeaderValue::from_str(id).map_err(|_| Fault::Malformed)?;
                self.id = Some(id.to_owned());
            }
            self.version = answer["result"]["protocolVersion"]
                .as_str()
                .map(str::to_owned);
            self.list_changed = answer["result"]["capabilities"]["tools"]["listChanged"] == true;
            // The session's requests take the IDs after its initialize's.
            let id = request["id"].as_u64().unwrap_or_default();
            self.ids.store(id + 1, Ordering::SeqCst);
        }
        Ok(answer)
    }

    /// Reads the GET stream of a server that declared tools.listChanged true. After its
    /// notifications/tools/list_changed a second thread lists the tools again at once, on a
    /// connection of its own with the headers of the first tools/list and the session's next
    /// request ID, even while a call waits for its answer
    /// (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1].expect.peer
    /// and cases[2]; expected.rule). Notifications are coalesced in the [`Mark`]; several in a
    /// row are not recorded. A failed listing keeps the tools Ryuzi has (the comparator's code
    /// keeps them too, by static reading; not measured). A stream the server ends is not opened
    /// again, which is not recorded either.
    fn watch(&self, mut connection: Persistent, length: Option<u64>, chunked: bool) -> Stream {
        let lister = self.fork();
        let cancel = lister.cancel.clone();
        let mark = Arc::new(Mark {
            #[cfg(test)]
            first_change_pending: self.config.first_change_pending.clone(),
            ..Mark::default()
        });
        mark.update(|state| state.listed = self.listed);
        let relisted = self.relisted.clone();
        let listing = mark.clone();
        // Without the thread, nothing reacts.
        let _ = thread::Builder::new().spawn(move || {
            let mut protocol = Protocol {
                io: lister,
                next_id: 0,
                meta: None,
            };
            while listing.next() {
                if let Ok(tools) = protocol.list_tools(Instant::now() + START_LIMIT) {
                    relisted.store(tools);
                }
            }
        });
        let noted = mark.clone();
        connection.hold(PageClock::new(Instant::now() + HELD, HELD, cancel.clone()));
        // An event is bounded as an answer is ([`events`]).
        let reader = thread::Builder::new().spawn(move || {
            let _ = connection.read_stream(length, chunked, |reader| {
                events(reader, |data| {
                    if list_changed(data) {
                        noted.note();
                    }
                    None::<()>
                })
            });
        });
        Stream::Read(Watch {
            mark,
            cancel,
            reader: reader.ok(),
        })
    }

    /// Start-up has listed the tools: from now on a list change lists them again.
    fn listed(&mut self) {
        self.listed = true;
        if let Some(Stream::Read(watch)) = &self.stream {
            watch.mark.update(|state| state.listed = true);
        }
    }

    /// Whether the session still serves calls: not failed by a 401 or 403 or a reconnect, nor by
    /// the end of the stream on which the legacy transport's answers come.
    fn live(&self) -> bool {
        !self.failed && self.answers.ended().is_none()
    }

    fn close(&mut self) {
        self.stream = None;
        self.post = None;
        self.version = None;
        self.id = None;
        // A new session numbers its requests from its own initialize, and a list the ended one
        // stored, or stores late into the slot it was given, is never taken up.
        self.ids = Arc::default();
        self.relisted.end();
        self.relisted = Relisted::default();
    }
}

fn list_changed(data: &[u8]) -> bool {
    serde_json::from_slice::<Value>(data).is_ok_and(|message| {
        message["method"] == "notifications/tools/list_changed" && message.get("id").is_none()
    })
}

fn session_not_found(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Value>(bytes).is_ok_and(|body| {
        body == json!({"jsonrpc":"2.0","id":null,
            "error":{"code":-32001,"message":"Session not found"}})
    })
}

fn reply(bytes: &[u8]) -> Option<Value> {
    let reply = serde_json::from_slice::<Value>(bytes).ok()?;
    (reply["jsonrpc"] == "2.0" && (reply.get("result").is_some() || reply.get("error").is_some()))
        .then_some(reply)
}

fn matching_reply(bytes: &[u8], id: &Value) -> Option<Value> {
    reply(bytes).filter(|reply| reply["id"] == *id)
}

fn answer(media: &str, bytes: &[u8], id: &Value) -> Result<Value, Fault> {
    if media.eq_ignore_ascii_case("application/json") {
        return matching_reply(bytes, id).ok_or(Fault::Malformed);
    }
    Err(Fault::Malformed)
}

fn event_answer(reader: impl Read, id: &Value) -> Result<Value, Fault> {
    events(reader, |data| matching_reply(data, id))
}

/// Passes the data of each message event to `dispatch` until it returns a value.
fn events<T>(reader: impl Read, dispatch: impl FnMut(&[u8]) -> Option<T>) -> Result<T, Fault> {
    read_events(io::BufReader::new(reader), b"message", dispatch)
}

fn read_events<T>(
    reader: impl io::BufRead,
    kind: &[u8],
    mut dispatch: impl FnMut(&[u8]) -> Option<T>,
) -> Result<T, Fault> {
    let mut line = Vec::new();
    let mut data = Vec::new();
    let mut message = kind == b"message";
    let mut first = true;
    let mut cr = false;
    for byte in reader.bytes() {
        let byte = byte?;
        let skip = cr && byte == b'\n';
        cr = byte == b'\r';
        if skip {
            continue;
        }
        if !matches!(byte, b'\r' | b'\n') {
            // The bound of an answer's body, for a held stream's event too.
            if (line.len() + data.len()) as u64 >= BODY_LIMIT {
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
                if let Some(found) = dispatch(&data) {
                    return Ok(found);
                }
            }
            message = kind == b"message";
            data.clear();
        } else {
            let mut parts = field.splitn(2, |&b| b == b':');
            let name = parts.next().unwrap();
            let value = parts.next().unwrap_or_default();
            let value = value.strip_prefix(b" ").unwrap_or(value);
            match name {
                b"event" => message = value == kind || (value.is_empty() && kind == b"message"),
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
    fn probe(&mut self, probe: &Value, deadline: Option<Instant>) -> Result<Value, Error> {
        if !self.config.legacy {
            return self.exchange(probe, deadline);
        }
        self.open_legacy(deadline.unwrap_or_else(|| Instant::now() + START_LIMIT))
            .map_err(Error::Http)?;
        Ok(Value::Null)
    }

    // One counter for a session: the stream's listing takes IDs from it while a call waits
    // (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1]: tools/list
    // id 3 during tools/call id 2).
    fn allocate(&mut self, next: &mut u64) -> u64 {
        let id = self.ids.fetch_add(1, Ordering::SeqCst);
        *next = id + 1;
        id
    }

    fn answer_input(&self, method: &str) -> Option<Value> {
        cancelled_question(method).filter(|_| self.config.unattended)
    }

    /// A call given up between two requests sends nothing more.
    fn pause(&mut self, time: Duration) -> Result<(), Error> {
        match super::pause(time, &self.cancel) {
            true => Ok(()),
            false => Err(Error::Failed(CANCELLED.into())),
        }
    }

    /// Without a `deadline`, the server's own limit holds for the whole exchange. A server without
    /// one has a limit for the head of its response alone
    /// (fixtures/background/mcp-move-servers-120x40.json, http-default, http-events-default and
    /// sse-default).
    fn exchange(&mut self, message: &Value, deadline: Option<Instant>) -> Result<Value, Error> {
        let now = Instant::now();
        let limit = deadline.or(self.config.timeout.map(|timeout| now + timeout));
        let deadline = limit.unwrap_or(now + HEAD_LIMIT);
        let answered_by = limit.unwrap_or(now + HELD);
        let result = self.send_until(Some(message), deadline, answered_by);
        if result.is_err() {
            // Nothing waits for a late answer any more.
            self.answers.take(&message["id"]);
        }
        let result = result.map_err(Error::Http)?;
        if !self.config.legacy && message["method"] == "notifications/initialized" {
            self.send(None, deadline).map_err(Error::Http)?;
        }
        Ok(result)
    }
}

impl Protocol<Session> {
    pub(super) fn retry_initialize(&mut self, cancel: &Cancel) -> Option<String> {
        if let Some(retries) = &self.io.retries {
            retries.wait(cancel);
            return None;
        }
        if cancel.is_cancelled() {
            return None;
        }
        if let Some((until, reason)) = &self.io.retry_after {
            if Instant::now() < *until {
                return Some(reason.clone());
            }
        }
        let deadline = Instant::now() + START_LIMIT;
        self.io.retry = Some(PageClock::new(deadline, START_LIMIT, cancel.clone()));
        let mut result = self.initialize(Some(deadline));
        if matches!(result, Err(Error::Http(Fault::Forbidden(_))))
            && !cancel.is_cancelled()
            && Instant::now() < deadline
        {
            result = self.initialize(Some(deadline));
        }
        // A successful retry is unrecorded. This inventory cannot use it.
        // The print lifecycle closes the sockets (including GET) without DELETE.
        self.io.close();
        self.io.retry = None;
        self.meta = None;
        self.next_id = 0;
        if cancel.is_cancelled() {
            return None;
        }
        let server = &self.io.name;
        let reason = match result {
            Ok(_) | Err(Error::Http(Fault::Forbidden(_))) => format!(
                "Ryuzi connected to MCP server {server:?} again, and it asks for a sign-in. \
                 The user needs to sign in. Continue without this server, and tell them if the task depends on it."
            ),
            Err(_) => format!(
                "Ryuzi tried to connect to MCP server {server:?} again and could not. It can be tried again in 10 s."
            ),
        };
        // Only insufficient_scope names a wait (10 s). Use the same bound
        // for repeated sign-in failures, whose timing was not recorded.
        self.io.retry_after = Some((Instant::now() + Duration::from_secs(10), reason.clone()));
        Some(reason)
    }

    /// Another hold on the session, for a call of its own: it takes the kept connection, and the
    /// listing that waits for the next call.
    fn hold(&mut self, home: &Home) -> Self {
        let mut io = self.io.fork();
        io.post = self.io.post.take();
        io.relist = std::mem::take(&mut self.io.relist);
        io.home = home.clone();
        Self {
            io,
            next_id: self.next_id,
            meta: self.meta.clone(),
        }
    }

    /// Takes part in the session after the call's own, which ended. That one opens on a thread of
    /// its own: a server that does not answer holds up no other call, and each call that waits for
    /// the session is given up at its own cancel.
    fn rejoin(&mut self) -> Result<(), Error> {
        let (home, ended) = (self.io.home.clone(), self.io.ids.clone());
        thread::Builder::new().spawn(move || renew(&home, &ended))?;
        let next = take_part(&self.io.home, &self.io.cancel, Some(&self.io.ids));
        let mut next = next.ok_or_else(|| Error::Failed(CANCELLED.into()))?;
        next.io.apart = self.io.apart;
        *self = next;
        Ok(())
    }

    /// Starts a session in the place of the one that ended.
    fn reconnect(&mut self) {
        self.io.close();
        self.next_id = 0;
        self.io.first_request = true;
        let result = self.initialize(Some(Instant::now() + START_LIMIT));
        self.io.failed = result.is_err();
        if let Err(Error::Http(fault)) = result {
            startup_fault(&mut self.io, fault);
        }
    }

    /// Gives up the call whose last request is `id`, which its cancel ended. The server is told by
    /// a notification, or, in the modern revision, by the end of the request's own stream
    /// (fixtures/background/mcp-move-servers-120x40.json, http-stop, http-esc and
    /// http-modern-stop).
    fn give_up(&mut self, id: u64) -> Error {
        let reason = match self.io.apart && self.io.cancel.stopped() {
            true => ABORTED,
            false => USER_CANCEL,
        };
        self.io.cancel = Cancel::default();
        if self.meta.is_none() {
            let notice = super::cancellation(json!(id), reason);
            let _ = (self.io).exchange(&notice, Some(Instant::now() + TOLD_LIMIT));
        }
        Error::Failed(CANCELLED.into())
    }

    fn call_http(
        &mut self,
        name: &str,
        arguments: Value,
        tool_use_id: &str,
    ) -> Result<CallResult, Error> {
        let server = self.io.name.clone();
        if !self.io.live() {
            return Err(Error::Failed(format!("MCP server {server:?} failed")));
        }
        let mut result = self.call_tool(name, &arguments, tool_use_id, None);
        // The call's own ID: a listing after a list change can take the IDs before it.
        let mut id = self.next_id - 1;
        let relist = std::mem::take(&mut self.io.relist);
        let expired = matches!(result, Err(Error::Http(Fault::SessionExpired)));
        if expired {
            self.rejoin()?;
            if !self.io.failed && self.io.id.is_some() {
                // The server refused the request for lack of a session before running
                // the tool, so it is safe to repeat this call once.
                result = self.call_tool(name, &arguments, tool_use_id, None);
                id = self.next_id - 1;
            }
        }
        if self.io.cancel.is_cancelled() && matches!(result, Err(Error::Http(_) | Error::Failed(_)))
        {
            return Err(self.give_up(id));
        }
        let problem = match result {
            Ok(mut result) => {
                if expired {
                    result.reconnected_server = Some(server);
                } else if relist {
                    let _ = self.list_tools(Instant::now() + START_LIMIT);
                }
                return Ok(result);
            }
            Err(Error::Http(_)) if self.io.answers.ended().is_some() => {
                return Err(Error::Failed(format!("MCP server {server:?} stream failed")));
            }
            Err(Error::Http(Fault::Timeout)) => {
                // A timed-out send already dropped its SSE response socket, all that a server
                // without a limit of its own is told (mcp-move-servers-120x40.json, http-default).
                let limit = self.io.config.timeout;
                if self.meta.is_none() && limit.is_some() {
                    let notice = super::cancellation(json!(id), super::TIMEOUT_REASON);
                    let _ = self.io.exchange(&notice, None);
                }
                format!(
                    "MCP server {server:?} tool {name:?} timed out after {}s",
                    limit.unwrap_or(HEAD_LIMIT).as_secs_f64()
                )
            }
            Err(Error::Http(Fault::Dropped)) =>
                "ECONNRESET: The socket connection was closed unexpectedly. For more information, pass `verbose: true` in the second argument to fetch()".into(),
            Err(Error::Http(Fault::ServerError(body) | Fault::Forbidden(body))) => format!("Error POSTing to endpoint: {body}"),
            Err(Error::Http(Fault::NotAccepted(status, body))) => format!("Error POSTing to endpoint (HTTP {status}): {body}"),
            Err(Error::Http(Fault::InsufficientScope(message))) => message,
            Err(Error::Http(Fault::Status(status))) => {
                return Err(Error::Failed(format!("MCP server {server:?} failed with HTTP {status}")));
            }
            Err(Error::Http(Fault::SessionExpired)) => {
                return Err(Error::Failed(format!("MCP server {server:?} session expired (HTTP 404)")));
            }
            Err(Error::Rpc(_)) => return Err(Error::Failed(format!("MCP server {server:?} returned a JSON-RPC error"))),
            // The stream stays, for the calls beside this one.
            Err(error) if self.io.config.legacy => return Err(error),
            Err(_) => {
                self.rejoin()?;
                self.io.relist = true;
                format!("The connection to MCP server {server:?} was closed because a message from the server was too large or could not be parsed, so the result of tool {name:?} was not read. The tool may have run: check whether it did before running it again. If its result may have been too large, ask for less data when you run it again.")
            }
        };
        Ok(CallResult {
            content: vec![json!({"type":"text","text":problem})],
            is_error: true,
            // A fault of the connection, not the tool's own error: it has no blocks of the tool
            // (fixtures/protocols/mcp-http-faults-print.json, tool_use_result).
            plain_error: true,
            reconnected_server: (self.io.relist && !self.io.failed).then_some(server),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::mcp::{lock, Client, Config as EntryConfig, Entry, Scopes, Tool};
    use crate::application::tools::mcp::{Answer as Called, Tasks};

    fn session(response: String) -> Session {
        let url = "http://localhost/mcp";
        let EntryConfig::Http(config) =
            Config::parse("peer", &json!({"type":"http","url":url})).unwrap()
        else {
            unreachable!()
        };
        Session {
            proxy: None,
            retries: None,
            name: "peer".into(),
            config,
            endpoint: Endpoint::parse(url).unwrap(),
            target: "/mcp".into(),
            first_request: true,
            retry: None,
            retry_after: None,
            post: Some(Persistent::with_response(response.into_bytes())),
            stream: None,
            version: None,
            id: None,
            relist: false,
            failed: false,
            list_changed: false,
            listed: false,
            ids: Arc::default(),
            relisted: Relisted::default(),
            answers: Arc::default(),
            answer: None,
            cancel: Cancel::default(),
            apart: false,
            home: Home::new(),
        }
    }

    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    fn loopback() -> (TcpListener, Protocol<Session>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut config = session(String::new()).config;
        config.url = format!("http://{}/mcp", listener.local_addr().unwrap());
        let io = session_for("peer".into(), config).unwrap();
        (
            listener,
            Protocol {
                io,
                next_id: 0,
                meta: None,
            },
        )
    }

    fn accept(listener: &TcpListener) -> BufReader<TcpStream> {
        let end = Instant::now() + Duration::from_secs(8);
        loop {
            match listener.accept() {
                Ok((socket, _)) => {
                    socket.set_nonblocking(false).unwrap();
                    socket
                        .set_read_timeout(Some(Duration::from_secs(6)))
                        .unwrap();
                    return BufReader::new(socket);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < end => {
                    thread::sleep(Duration::from_millis(5))
                }
                Err(e) => panic!("{e}"),
            }
        }
    }

    fn read_post(socket: &mut BufReader<TcpStream>) -> (String, Value) {
        let (headers, bytes) = read_post_bytes(socket);
        (headers, serde_json::from_slice(&bytes).unwrap())
    }

    fn read_post_bytes(socket: &mut BufReader<TcpStream>) -> (String, Vec<u8>) {
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") {
            assert_ne!(socket.read_line(&mut headers).unwrap(), 0);
        }
        assert!(headers.starts_with("POST /mcp HTTP/1.1\r\n"));
        let len: usize = headers
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length: "))
            .unwrap()
            .parse()
            .unwrap();
        let mut bytes = vec![0; len];
        socket.read_exact(&mut bytes).unwrap();
        (headers, bytes)
    }

    #[test]
    fn retry_wait_expires_ten_seconds_after_failure() {
        let mut protocol = Protocol {
            io: session("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n\
                HTTP/1.1 403 Forbidden\r\nWWW-Authenticate: Bearer error=\"insufficient_scope\"\r\nContent-Length: 0\r\n\r\n".into()),
            next_id: 0,
            meta: None,
        };
        let cancel = Cancel::default();
        let before = Instant::now();
        let reason = protocol.retry_initialize(&cancel).unwrap();
        let (until, cached) = protocol.io.retry_after.as_mut().unwrap();
        let wait = Duration::from_secs(10);
        assert!((before + wait..=Instant::now() + wait).contains(until));
        assert_eq!(*cached, reason);
        *until = Instant::now();
        protocol.io.post = Some(Persistent::with_response(
            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n".to_vec(),
        ));
        assert_eq!(protocol.retry_initialize(&cancel), Some(reason));
        assert!(protocol.io.post.is_none());
    }

    #[test]
    fn interrupted_retry_closes_a_stalled_connection() {
        let (listener, mut protocol) = loopback();
        let cancel = Cancel::default();
        let turn = cancel.clone();
        let peer = thread::spawn(move || {
            let mut socket = accept(&listener);
            assert_eq!(read_post(&mut socket).1["method"], "server/discover");
            write!(
                socket.get_mut(),
                "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n"
            )
            .unwrap();
            assert_eq!(read_post(&mut socket).1["method"], "initialize");
            // Interrupt during a read on the reused socket, before the second attempt.
            turn.cancel();
            socket
                .get_mut()
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            assert_eq!(socket.read(&mut [0]).unwrap(), 0);
            listener
        });
        assert_eq!(protocol.retry_initialize(&cancel), None);
        assert!(protocol.io.retry_after.is_none());
        assert_eq!(protocol.retry_initialize(&cancel), None);
        assert_eq!(
            peer.join().unwrap().accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn successful_retry_closes_the_unused_session() {
        let (listener, mut protocol) = loopback();
        let peer = thread::spawn(move || {
            let mut socket = accept(&listener);
            assert_eq!(read_post(&mut socket).1["method"], "server/discover");
            write!(
                socket.get_mut(),
                "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n"
            )
            .unwrap();
            assert_eq!(read_post(&mut socket).1["method"], "initialize");
            let body = json!({"jsonrpc":"2.0","id":0,"result":{"protocolVersion":"2025-11-25",
                "serverInfo":{"name":"peer","version":"1"},"capabilities":{}}})
            .to_string();
            write!(socket.get_mut(), "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nMcp-Session-Id: new\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            let (headers, message) = read_post(&mut socket);
            assert_eq!(message["method"], "notifications/initialized");
            assert!(headers.contains("mcp-session-id: new"));
            write!(
                socket.get_mut(),
                "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\n\r\n"
            )
            .unwrap();
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert_ne!(socket.read_line(&mut headers).unwrap(), 0);
            }
            assert!(headers.starts_with("GET /mcp "));
            write!(
                socket.get_mut(),
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"
            )
            .unwrap();
            assert_eq!(socket.read(&mut [0]).unwrap(), 0);
        });
        let reason = protocol.retry_initialize(&Cancel::default()).unwrap();
        assert!(reason.contains("asks for a sign-in"));
        assert!(protocol.io.stream.is_none() && protocol.io.post.is_none());
        assert!(protocol.io.version.is_none() && protocol.io.id.is_none());
        assert!(protocol.meta.is_none());
        assert_eq!(protocol.next_id, 0);
        peer.join().unwrap();
    }

    #[test]
    fn slow_http_discovery_never_starts_initialize() {
        let (listener, mut protocol) = loopback();
        let peer = thread::spawn(move || {
            let mut probe = accept(&listener);
            let (_, request) = read_post(&mut probe);
            thread::sleep(Duration::from_millis(3300));
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            let body = json!({"jsonrpc":"2.0","id":request["id"],"result":{"supportedVersions":["2026-07-28"],"capabilities":{}}}).to_string();
            write!(probe.get_mut(),"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        });
        let (info, tools) = protocol
            .handshake(Instant::now() + Duration::from_secs(10))
            .unwrap();
        peer.join().unwrap();
        assert_eq!(info.protocol_version, "2026-07-28");
        assert_eq!(protocol.next_id, 0);
        assert!(tools.is_empty());
    }

    #[test]
    fn modern_timeout_only_closes_the_stream() {
        let (listener, mut protocol) = loopback();
        protocol.meta = Some(json!({"io.modelcontextprotocol/protocolVersion":"2026-07-28"}));
        protocol.io.config.timeout = Some(Duration::from_millis(300));
        let peer = thread::spawn(move || {
            let mut socket = accept(&listener);
            assert_eq!(read_post(&mut socket).1["method"], "tools/call");
            socket
                .get_mut()
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n: waiting\n\n",
                )
                .unwrap();
            assert_eq!(socket.read(&mut [0]).unwrap(), 0);
            listener
        });
        let result = protocol.call_http("echo", json!({}), "test").unwrap();
        assert!(
            result.is_error
                && result.content[0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("timed out")
        );
        assert_eq!(
            peer.join().unwrap().accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn modern_http_uses_metadata_without_a_session() {
        fn response(status: &str, reply: Value) -> String {
            let body = reply.to_string();
            format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len())
        }
        for (status, reply) in [
            (
                "200 OK",
                json!({"result":{"supportedVersions":["2026-07-28"],"capabilities":{"tools":{}}}}),
            ),
            (
                "400 Bad Request",
                json!({"error":{"code":-32022,"message":"Unsupported version",
                "data":{"supported":["2026-07-28"]}}}),
            ),
        ] {
            let mut probe = reply;
            probe["jsonrpc"] = json!("2.0");
            probe["id"] = json!("server-discover-probe-1");
            let (listener, mut protocol) = loopback();
            let peer = thread::spawn(move || {
                let mut socket = accept(&listener);
                let mut posts = Vec::new();
                for reply in [
                    response(status, probe),
                    response(
                        "200 OK",
                        json!({"jsonrpc":"2.0","id":0,"result":{"tools":[{"name":"résumé","inputSchema":{}}]}}),
                    ),
                    response(
                        "200 OK",
                        json!({"jsonrpc":"2.0","id":1,"result":{"content":[]}}),
                    ),
                ] {
                    posts.push(read_post(&mut socket));
                    socket.get_mut().write_all(reply.as_bytes()).unwrap();
                }
                posts
            });
            let (info, tools) = protocol.handshake(Instant::now() + START_LIMIT).unwrap();
            assert_eq!(info.protocol_version, "2026-07-28");
            assert_eq!(tools[0].name, "résumé");
            assert!(
                !protocol
                    .call_http(&tools[0].name, json!({}), "test")
                    .unwrap()
                    .is_error
            );
            let posts = peer.join().unwrap();
            for ((headers, body), method) in
                posts
                    .iter()
                    .zip(["server/discover", "tools/list", "tools/call"])
            {
                assert_eq!(body["method"], method);
                let meta = &body["params"]["_meta"];
                assert_eq!(
                    meta["io.modelcontextprotocol/protocolVersion"],
                    "2026-07-28"
                );
                assert!(meta["io.modelcontextprotocol/clientCapabilities"].is_object());
                assert_eq!(meta["io.modelcontextprotocol/clientInfo"]["name"], "ryuzi");
                assert!(headers.contains(&format!("\r\nmcp-method: {method}\r\n")));
                assert!(headers.contains("\r\nmcp-protocol-version: 2026-07-28\r\n"));
                assert!(!headers.contains("mcp-session-id"));
                if method == "tools/call" {
                    assert!(headers.contains("\r\nmcp-name: =?base64?csOpc3Vtw6k=?=\r\n"));
                    assert_eq!(body["params"]["name"], "résumé");
                    assert_eq!(meta["progressToken"], 1);
                    assert_eq!(meta["ryuzi/toolUseId"], "test");
                } else {
                    assert!(!headers.contains("mcp-name:"));
                }
            }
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
        let probe = json!({"method":"server/discover","id":super::super::PROBE_ID});
        for params in [
            "",
            "error=\"invalid_token\"",
            "resource_metadata=\"http://localhost/unclosed",
            "resource_metadata=\"http://localhost/a\", resource_metadata=\"http://localhost/b\"",
        ] {
            assert_eq!(bearer_param(params, "resource_metadata"), None);
            let reply = format!(
                "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: bearer {params}\r\nContent-Length: 0\r\n\r\n"
            );
            for first in [true, false] {
                let mut io = session(reply.clone());
                io.first_request = first;
                let reply = io.send(Some(&probe), Instant::now() + START_LIMIT);
                assert_eq!(
                    reply,
                    if first {
                        Err(Fault::NeedsAuth)
                    } else {
                        Err(Fault::Status(401))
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
                Scopes {
                    project: entries.as_object().unwrap().clone(),
                    ..Scopes::default()
                },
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

    /// A server skipped because another holds its tool names hides no refused server: a call
    /// to the refused server's tool still names it for a retry.
    #[test]
    fn a_skipped_server_does_not_hide_a_refused_one() {
        use crate::application::tools::mcp::Mcp;
        let refuse: fn(&mut super::super::Refused) -> Connection = |refused| {
            refused.insert("plugin_a_b".into(), Arc::new(Mutex::new(loopback().1)));
            Err(Error::Http(Fault::Forbidden(String::new())))
        };
        let entries = vec![
            ("plugin_a_b".to_owned(), "project", Some(refuse)),
            ("plugin:a:b".to_owned(), "plugin", None),
        ];
        let mut notices = Vec::new();
        let client = Client::assemble(entries.into_iter(), "cli", &mut notices);
        assert_eq!(client.servers.len(), 2);
        assert!(notices
            .iter()
            .any(|notice| notice.contains("\"plugin:a:b\" was not started")));
        assert_eq!(
            client.refused_server("mcp__plugin_a_b__echo").as_deref(),
            Some("plugin_a_b")
        );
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
    fn modern_forbidden_call_still_fails_the_peer() {
        let mut io = session("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n".into());
        let call = json!({"method":"tools/call", "id":1, "params":{"_meta":{
            "io.modelcontextprotocol/protocolVersion":super::super::MODERN
        }}});
        assert_eq!(
            io.send(Some(&call), Instant::now() + START_LIMIT),
            Err(Fault::Status(403))
        );
        assert!(io.failed);
    }

    #[test]
    fn status_body_is_bounded_and_does_not_echo_headers() {
        for (status, body) in [
            (500, "é".repeat(2001)),
            (500, "echo secret".into()),
            (403, "é".repeat(2001)),
            (403, "echo secret".into()),
        ] {
            let mut io = session(format!(
                "HTTP/1.1 {status} Error\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ));
            io.version = Some("2025-11-25".into());
            io.config.headers.insert("x-test".into(), "secret".into());
            let mut protocol = Protocol {
                io,
                next_id: 2,
                meta: None,
            };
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
    fn masks_http_rpc_failure_reason() {
        let mut io = session(String::new());
        io.config.headers.insert("x-test".into(), "private".into());
        let error = io.mask(Error::Rpc(
            json!({"message":"private https://u:pass@host/path?foo=bar"}),
        ));
        let reason = super::super::stdio::reason(&error);
        assert!(reason.contains("host/path"));
        for secret in ["private", "pass", "foo", "bar"] {
            assert!(!reason.contains(secret));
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
    #[test]
    fn probe_falls_back_for_any_non_discovery_response() {
        for (status, body) in [
            (202, ""),
            (204, ""),
            (400, "bad"),
            (404, "missing"),
            (405, ""),
            (500, "oops"),
            (501, "no"),
            (
                200,
                r#"{"jsonrpc":"2.0","id":null,"result":{"supportedVersions":["2026-07-28"]}}"#,
            ),
            (
                400,
                r#"{"jsonrpc":"2.0","id":"wrong","error":{"code":-32022}}"#,
            ),
        ] {
            let init = r#"{"jsonrpc":"2.0","id":0,"result":{"protocolVersion":"2025-11-25","capabilities":{},"serverInfo":{"name":"ok","version":"1"}}}"#;
            let media = if body.starts_with('{') {
                "application/json"
            } else {
                "text/plain"
            };
            let io = session(format!("HTTP/1.1 {status} Test\r\nContent-Type: {media}\r\nContent-Length: {}\r\n\r\n{body}HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{init}HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\n\r\nHTTP/1.1 405 No\r\nContent-Length: 0\r\n\r\n",body.len(),init.len()));
            let mut protocol = Protocol {
                io,
                next_id: 0,
                meta: None,
            };
            let (info, _) = protocol
                .handshake(Instant::now() + START_LIMIT)
                .unwrap_or_else(|e| panic!("{status}: {e:?}"));
            assert_eq!(info.name, "ok");
        }
    }

    #[test]
    fn denied_probe_ignores_even_a_discovery_body() {
        let body = r#"{"jsonrpc":"2.0","id":"server-discover-probe-1","result":{"supportedVersions":["2026-07-28"]}}"#;
        let mut io = session(format!(
            "HTTP/1.1 401 Denied\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ));
        let probe = json!({"method":"server/discover","id":super::super::PROBE_ID});
        assert_eq!(
            io.send(Some(&probe), Instant::now() + START_LIMIT),
            Err(Fault::Status(401))
        );
    }

    #[test]
    fn non_discovery_probe_preserves_legacy_bytes() {
        let body = r#"{"jsonrpc":"2.0","id":"server-discover-probe-1","result":{"other":true}}"#;
        for status in [400, 404, 405, 500, 200] {
            let (listener, mut protocol) = loopback();
            let peer = thread::spawn(move || {
                let mut socket = accept(&listener);
                let wire = super::super::tests::legacy_requests();
                let mut expected = wire.lines();
                for (status, body) in [
                    (status, body),
                    (
                        200,
                        r#"{"jsonrpc":"2.0","id":0,"result":{"protocolVersion":"2025-11-25","capabilities":{},"serverInfo":{"name":"ok","version":"1"}}}"#,
                    ),
                    (202, ""),
                ] {
                    let line = expected.next().unwrap();
                    assert_eq!(read_post_bytes(&mut socket).1, line.as_bytes());
                    write!(socket.get_mut(),"HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
                }
                assert!(socket
                    .by_ref()
                    .lines()
                    .next()
                    .unwrap()
                    .unwrap()
                    .starts_with("GET "));
                write!(
                    socket.get_mut(),
                    "HTTP/1.1 405 No\r\nContent-Length: 0\r\n\r\n"
                )
                .unwrap();
            });
            let result = protocol.handshake(Instant::now() + START_LIMIT);
            peer.join().unwrap();
            assert_eq!(result.unwrap().0.name, "ok");
        }
    }

    #[test]
    fn masks_header_tokens_and_encoded_values() {
        let mut io = session(String::new());
        for scheme in ["Basic", "Bearer", "Token", "Other"] {
            io.config
                .headers
                .insert("Authorization".into(), format!("{scheme} a/b+c"));
            io.config.headers.insert("X-Pin".into(), "123".into());
            assert_eq!(
                io.clean(&format!(
                    "{scheme} a/b+c a/b+c a%2Fb%2Bc {scheme}%20a%2Fb%2Bc 123"
                )),
                "<token> <token> <token> <token> 123"
            );
        }
    }

    #[test]
    fn reserved_headers_and_encoded_names() {
        for key in ["Mcp-Name", "MCP-Method", "mcp-protocol-version"] {
            assert!(Config::parse(
                "peer",
                &json!({"type":"http","url":"http://localhost","headers":{(key):"x"}})
            )
            .is_err());
        }
        let io = session(String::new());
        for name in ["a\nb", " x", "x ", "=?base64?abc?=", "résumé"] {
            let request = io
                .request(Some(&json!({"method":"tools/call","params":{"name":name,
                "_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}})))
                .unwrap();
            assert!(request.contains("\r\nmcp-name: =?base64?"));
        }
    }

    /// An event of unbounded length stops at the bound of an answer's body.
    #[test]
    fn an_endless_event_stops_at_the_answer_bound() {
        struct Endless(u64);
        impl Read for Endless {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                buf.fill(b'a');
                self.0 += buf.len() as u64;
                Ok(buf.len())
            }
        }
        let mut endless = Endless(0);
        assert_eq!(events(&mut endless, |_| Some(())), Err(Fault::Malformed));
        assert!(endless.0 <= BODY_LIMIT + 64 * 1024, "{}", endless.0);
    }

    const LIST_CHANGED: &str = r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#;

    /// What the scripted server answers to one POSTed message.
    enum Reply {
        /// The answer, with the session ID it gives.
        Json(Value, Option<String>),
        Accepted,
        /// The recorded "Session not found".
        NotFound,
        /// No answer while the client keeps the connection.
        Hold,
        /// This status with the body `refused`.
        Status(u16),
        /// Accepted, with the answer on every open stream: the legacy transport.
        Streamed(Value),
        /// These bytes, and nothing more while the client keeps the connection.
        Part(String),
        /// The answer, if any, and then the end of the connection, which the head does not tell.
        Last(Option<Value>),
    }

    type Answer = dyn Fn(&Value, Option<&str>) -> Reply + Send + Sync;

    /// A loopback MCP server with one thread per connection: `answer` answers each POST from its
    /// message and mcp-session-id, and each GET opens a stream that stays until the client ends
    /// it. Dropping it stops its accept thread and closes every socket it accepted, which ends
    /// each connection's thread.
    struct Streams {
        url: String,
        posts: Arc<std::sync::Mutex<Vec<Value>>>,
        streams: Arc<std::sync::Mutex<Vec<TcpStream>>>,
        sockets: Arc<std::sync::Mutex<Vec<TcpStream>>>,
        stop: Arc<std::sync::atomic::AtomicBool>,
        accept: Option<thread::JoinHandle<()>>,
    }

    impl Streams {
        /// With a list change at once on each stream that opens, when `greeting`.
        fn start(greeting: bool, answer: Box<Answer>) -> Self {
            let events = format!("data: {LIST_CHANGED}\n\n");
            Self::opening(events.repeat(greeting.into()), answer)
        }

        /// With `events` at once on each stream that opens.
        fn opening(events: String, answer: Box<Answer>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/mcp", listener.local_addr().unwrap());
            let mut server = Self {
                url,
                posts: Arc::default(),
                streams: Arc::default(),
                sockets: Arc::default(),
                stop: Arc::default(),
                accept: None,
            };
            let (posts, streams) = (server.posts.clone(), server.streams.clone());
            let (sockets, stop) = (server.sockets.clone(), server.stop.clone());
            let answer: Arc<Answer> = answer.into();
            server.accept = Some(thread::spawn(move || {
                for socket in listener.incoming().map_while(Result::ok) {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(socket) = socket.try_clone() {
                        lock(&sockets).push(socket);
                    }
                    let (posts, streams, answer) = (posts.clone(), streams.clone(), answer.clone());
                    let events = events.clone();
                    thread::spawn(move || serve(socket, &events, &posts, &streams, &*answer));
                }
            }));
            server
        }

        /// A configuration with a limit of a call that no test waits for, instead of the short
        /// one for the head of its response.
        fn config(&self) -> Config {
            self.config_of(json!({"type":"http","timeout":30_000}))
        }

        fn config_of(&self, mut entry: Value) -> Config {
            entry["url"] = json!(self.url);
            let EntryConfig::Http(config) = Config::parse("peer", &entry).unwrap() else {
                unreachable!()
            };
            config
        }

        fn peer(&self) -> (Peer, Vec<Tool>) {
            connect("peer".into(), self.config(), &mut BTreeMap::new()).unwrap()
        }

        /// Writes `count` notifications to every open stream at once.
        fn notify(&self, count: usize) {
            let events = format!("data: {LIST_CHANGED}\n\n").repeat(count);
            for stream in lock(&self.streams).iter_mut() {
                stream.write_all(events.as_bytes()).unwrap();
            }
        }

        /// The IDs of the tools/list requests.
        fn lists(&self) -> Vec<Value> {
            lock(&self.posts)
                .iter()
                .filter(|message| message["method"] == "tools/list")
                .map(|message| message["id"].clone())
                .collect()
        }
    }

    impl Drop for Streams {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            // Wake the accept thread, which then sees the stop.
            let _ = TcpStream::connect(self.url["http://".len()..].trim_end_matches("/mcp"));
            if let Some(accept) = self.accept.take() {
                let _ = accept.join();
            }
            for socket in lock(&self.sockets).drain(..) {
                let _ = socket.shutdown(std::net::Shutdown::Both);
            }
            lock(&self.streams).clear();
        }
    }

    /// Waits until `flag` is set, for at most 10 s, so that a test that failed before setting it
    /// leaves no thread spinning.
    fn until(flag: &std::sync::atomic::AtomicBool) {
        let limit = Instant::now() + Duration::from_secs(10);
        while !flag.load(Ordering::SeqCst) && Instant::now() < limit {
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Writes `message` to every open stream.
    fn tell(streams: &std::sync::Mutex<Vec<TcpStream>>, message: &Value) {
        for stream in lock(streams).iter_mut() {
            write!(stream, "event: message\ndata: {message}\n\n").unwrap();
        }
    }

    fn serve(
        socket: TcpStream,
        events: &str,
        posts: &std::sync::Mutex<Vec<Value>>,
        streams: &std::sync::Mutex<Vec<TcpStream>>,
        answer: &Answer,
    ) {
        socket
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let mut writer = socket.try_clone().unwrap();
        let mut reader = BufReader::new(socket);
        loop {
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                if reader.read_line(&mut head).unwrap_or(0) == 0 {
                    return;
                }
            }
            if head.starts_with("GET ") {
                // Listed before the client can read the head, and written whole before another
                // write to the stream.
                let mut streams = lock(streams);
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n";
                let open = format!("{head}{events}");
                if writer.write_all(open.as_bytes()).is_err() {
                    return;
                }
                streams.push(writer);
                drop(streams);
                let _ = reader.read(&mut [0]);
                return;
            }
            let header = |name: &str| {
                head.lines().find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    key.eq_ignore_ascii_case(name)
                        .then(|| value.trim().to_owned())
                })
            };
            let mut body = vec![0; header("content-length").unwrap().parse().unwrap()];
            if reader.read_exact(&mut body).is_err() {
                return;
            }
            let message: Value = serde_json::from_slice(&body).unwrap();
            lock(posts).push(message.clone());
            let (status, extra, body) = match answer(&message, header("mcp-session-id").as_deref())
            {
                Reply::Json(answer, session) => (
                    "200 OK".into(),
                    session.map_or(String::new(), |id| format!("Mcp-Session-Id: {id}\r\n")),
                    answer.to_string(),
                ),
                Reply::Accepted => ("202 Accepted".into(), String::new(), String::new()),
                Reply::NotFound => (
                    "404 Not Found".into(),
                    String::new(),
                    r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32001,"message":"Session not found"}}"#.into(),
                ),
                Reply::Hold => {
                    while reader.read(&mut [0]).is_ok_and(|read| read > 0) {}
                    return;
                }
                Reply::Status(code) => {
                    let body = "refused".to_owned();
                    (format!("{code} Refused"), String::new(), body)
                }
                Reply::Streamed(answer) => {
                    tell(streams, &answer);
                    ("202 Accepted".into(), String::new(), String::new())
                }
                Reply::Last(answer) => {
                    let body = answer.map(|answer| answer.to_string());
                    let reply = body.map_or(String::new(), |body| {
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                             Content-Length: {}\r\n\r\n{body}",
                            body.len()
                        )
                    });
                    let _ = writer.write_all(reply.as_bytes());
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                    return;
                }
                Reply::Part(part) => {
                    let _ = writer.write_all(part.as_bytes());
                    while reader.read(&mut [0]).is_ok_and(|read| read > 0) {}
                    return;
                }
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\n\r\n",
                body.len()
            );
            if writer
                .write_all(format!("{head}{body}").as_bytes())
                .is_err()
            {
                return;
            }
        }
    }

    /// The answers of a legacy server with a session `session` that declares listChanged true,
    /// lists `names` and answers a call; None for other methods.
    fn standard(message: &Value, session: &str, names: &[&str]) -> Option<Reply> {
        let id = &message["id"];
        let result = |result: Value| json!({"jsonrpc":"2.0","id":id,"result":result});
        Some(match message["method"].as_str().unwrap() {
            "server/discover" | "notifications/initialized" => Reply::Accepted,
            "initialize" => Reply::Json(
                result(json!({"protocolVersion":"2025-11-25",
                    "capabilities":{"tools":{"listChanged":true}},
                    "serverInfo":{"name":"peer","version":"1"}})),
                Some(session.into()),
            ),
            "tools/list" => {
                let tools: Vec<_> = names
                    .iter()
                    .map(|name| json!({"name":name,"inputSchema":{}}))
                    .collect();
                Reply::Json(result(json!({ "tools": tools })), None)
            }
            "tools/call" => Reply::Json(
                result(json!({"content":[{"type":"text","text":"ok"}]})),
                None,
            ),
            _ => return None,
        })
    }

    /// A call that starts once the log line of an attempt is there waits for the next attempt,
    /// also while that attempt has not been told yet.
    #[test]
    fn a_wait_begun_after_the_line_of_an_attempt_waits_for_the_next_one() {
        let (at, steps) = mpsc::channel();
        let (go_on, held) = mpsc::channel::<()>();
        let held = Mutex::new(held);
        let step: Step = Arc::new(move |step| {
            let _ = at.send(step);
            if step == "logged" {
                // Held here until the test lets go of `go_on`, for every attempt.
                let _ = lock(&held).recv_timeout(Duration::from_secs(20));
            }
        });
        STEP.set(Some(step));
        let attempts = Arc::new(AtomicU64::new(0));
        let made = attempts.clone();
        let retries = Retries::start("peer".into(), false, move |_| {
            made.fetch_add(1, Ordering::SeqCst);
            true
        });
        let next = || steps.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(next(), "logged");
        let after = attempts.clone();
        let waiter = thread::spawn(move || {
            retries.wait(&Cancel::default());
            after.load(Ordering::SeqCst)
        });
        // The wait is either held back until the attempt is told, or it has already passed
        // over all that was told and would take this attempt for the next one.
        next();
        drop(go_on);
        assert_eq!(waiter.join().unwrap(), 2);
    }

    fn wait(mut condition: impl FnMut() -> bool) {
        let limit = Instant::now() + Duration::from_secs(5);
        while !condition() {
            assert!(Instant::now() < limit, "the expected state was not reached");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// What `read` gives of the server's session.
    fn session_of<R>(peer: &Peer, read: impl FnOnce(&mut Session) -> R) -> R {
        let Transport::Http(session) = &peer.transport else {
            unreachable!()
        };
        read(&mut lock(session).as_mut().unwrap().io)
    }

    fn relisted_names(peer: &Peer) -> Option<Vec<String>> {
        session_of(peer, |session| session.relisted.names())
    }

    /// A notification right after the initialize answer, on the GET stream as soon as it opens,
    /// and a later one get one listing after the start-up list, which takes the session's next
    /// ID, never initialize's 0 again. The server never answers that listing, which delays
    /// neither the next call nor the end.
    #[test]
    fn a_listing_after_a_change_takes_the_session_s_next_id() {
        let greeting = Arc::new(std::sync::OnceLock::new());
        let seen = greeting.clone();
        let server = Streams::start(
            true,
            Box::new(move |message, _| {
                if message["method"] == "tools/list" {
                    if message["id"] != 1 {
                        return Reply::Hold;
                    }
                    // The start-up list covers the greeting only if the reader has processed
                    // it before the list returns.
                    wait(|| seen.get().is_some());
                }
                standard(message, "s1", &["echo"]).unwrap()
            }),
        );
        let mut config = server.config();
        config.first_change_pending = greeting.clone();
        let (mut peer, tools) = connect("peer".into(), config, &mut BTreeMap::new()).unwrap();
        assert_eq!(tools.len(), 1);
        assert_eq!(greeting.get(), Some(&false));
        assert_eq!(server.lists(), [json!(1)]);
        server.notify(1);
        wait(|| server.lists().len() == 2);
        let start = Instant::now();
        let answer = peer.call_tool("echo", json!({}), "t").unwrap();
        let call = start.elapsed();
        assert_eq!(answer.content, [json!({"type":"text","text":"ok"})]);
        let start = Instant::now();
        drop(peer);
        let end = start.elapsed();
        eprintln!("http: next call {call:?}, end {end:?}");
        assert_eq!(server.lists(), [json!(1), json!(2)]);
        let posts = lock(&server.posts);
        assert_eq!(posts.last().unwrap()["id"], 3);
        assert!(call < Duration::from_secs(2), "{call:?}");
        assert!(end < Duration::from_secs(2), "{end:?}");
    }

    /// 10,000 notifications while a listing after a change runs lead to one more listing, not
    /// one each. The server holds the first listing until Ryuzi has read them all and the stream
    /// ended.
    #[test]
    fn a_flood_of_list_changes_gets_at_most_one_more_listing() {
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let released = release.clone();
        let server = Streams::start(
            false,
            Box::new(move |message, _| {
                let names: &[&str] = match message["id"].as_u64() {
                    Some(1) => &["echo"],
                    Some(2) => {
                        until(&released);
                        &["echo", "late"]
                    }
                    _ => &["echo", "late", "later"],
                };
                standard(message, "s1", names).unwrap()
            }),
        );
        let (peer, _) = server.peer();
        server.notify(1);
        wait(|| server.lists().len() == 2);
        server.notify(10_000);
        for stream in lock(&server.streams).iter() {
            stream.shutdown(std::net::Shutdown::Write).unwrap();
        }
        wait(|| {
            session_of(&peer, |session| match &session.stream {
                Some(Stream::Read(watch)) => watch.reader.as_ref().unwrap().is_finished(),
                _ => panic!("no stream is read"),
            })
        });
        release.store(true, Ordering::SeqCst);
        wait(|| relisted_names(&peer).is_some_and(|names| names.len() == 3));
        assert_eq!(server.lists(), [json!(1), json!(2), json!(3)]);
    }

    /// A modern server that asks for input while print mode calls it gets the question
    /// cancelled, as nobody can answer it, and the call is made again with that answer and the
    /// server's state (F12 R36; bg-mcp-question-print.json, question, recorded over stdio). The
    /// shell's connection answers nothing and does not make the call again.
    #[test]
    fn a_question_inside_a_call_is_cancelled_in_print_mode_alone() {
        let asking = |message: &Value, _: Option<&str>| {
            let result = match message["method"].as_str().unwrap() {
                "server/discover" => json!({"resultType":"complete",
                    "supportedVersions":["2026-07-28"],"capabilities":{"tools":{}}}),
                "tools/list" => json!({"resultType":"complete",
                    "tools":[{"name":"ask","inputSchema":{}}]}),
                _ if message["params"].get("inputResponses").is_none() => json!({
                    "resultType":"input_required","requestState":"ask-1",
                    "inputRequests":{"color":{"method":"elicitation/create","params":{}}}}),
                _ => json!({"resultType":"complete",
                    "content":[{"type":"text","text":"done"}]}),
            };
            let answer = json!({"jsonrpc":"2.0","id":message["id"],"result":result});
            Reply::Json(answer, None)
        };
        let calls = |server: &Streams| -> Vec<Value> {
            let posts = lock(&server.posts);
            let calls = posts.iter().filter(|m| m["method"] == "tools/call");
            calls.map(|message| message["params"].clone()).collect()
        };

        let server = Streams::start(false, Box::new(asking));
        let entry = json!({"type":"http","url":server.url});
        let mut client = Client::start(
            Scopes {
                project: std::iter::once(("peer".to_owned(), entry)).collect(),
                ..Scopes::default()
            },
            vec![],
            vec![],
            std::path::Path::new("."),
            "sdk-cli",
            &mut Vec::new(),
        );
        let call = crate::domain::action::ToolUse {
            id: "toolu_1".into(),
            name: "mcp__peer__ask".into(),
            input: serde_json::Map::new(),
        };
        let answer = crate::application::tools::mcp::Mcp::call(&mut client, "peer", "ask", &call);
        assert_eq!(
            answer.unwrap().content,
            [json!({"type":"text","text":"done"})]
        );
        let sent = calls(&server);
        assert_eq!(sent.len(), 2);
        assert_eq!(
            sent[1]["inputResponses"],
            json!({"color":{"action":"cancel"}})
        );
        assert_eq!(sent[1]["requestState"], "ask-1");

        let server = Streams::start(false, Box::new(asking));
        let (mut peer, _) = server.peer();
        let answer = peer.call_tool("ask", json!({}), "t").unwrap();
        assert_ne!(answer.content, [json!({"type":"text","text":"done"})]);
        assert_eq!(calls(&server).len(), 1);
    }

    /// A server that asks again after every answer is told as such after ten rounds, and its
    /// connection stays: it is no message that could not be read (chunk-841v65wt.js `qu`; read
    /// from the source, not recorded).
    #[test]
    fn a_server_that_keeps_asking_is_named_as_the_reason() {
        let server = Streams::start(
            false,
            Box::new(|message, _| {
                let result = match message["method"].as_str().unwrap() {
                    "server/discover" => json!({"resultType":"complete",
                        "supportedVersions":["2026-07-28"],"capabilities":{"tools":{}}}),
                    "tools/list" => json!({"resultType":"complete",
                        "tools":[{"name":"ask","inputSchema":{}}]}),
                    _ => json!({"resultType":"input_required",
                        "inputRequests":{"color":{"method":"elicitation/create","params":{}}}}),
                };
                let answer = json!({"jsonrpc":"2.0","id":message["id"],"result":result});
                Reply::Json(answer, None)
            }),
        );
        let mut config = server.config();
        config.unattended = true;
        let (mut peer, _) = connect("peer".into(), config, &mut BTreeMap::new()).unwrap();
        let answer = peer.call_tool("ask", json!({}), "t").unwrap();
        assert!(answer.is_error);
        let text = answer.content[0]["text"].as_str().unwrap();
        assert!(text.contains("input after 10 rounds"), "{text}");
        assert!(answer.reconnected_server.is_none());
        let posts = lock(&server.posts);
        let count = |method: &str| posts.iter().filter(|m| m["method"] == method).count();
        assert_eq!(count("tools/call"), 11);
        assert_eq!(count("server/discover"), 1);
    }

    /// A list the stream of a session stored is dropped with the session: after the call's
    /// "Session not found" Ryuzi connects again, repeats the call and takes no list up.
    #[test]
    fn a_list_from_an_ended_session_is_dropped() {
        let sessions = std::sync::atomic::AtomicU64::new(0);
        let server = Streams::start(
            false,
            Box::new(move |message, session| match message["method"].as_str() {
                Some("initialize") => {
                    let n = sessions.fetch_add(1, Ordering::SeqCst) + 1;
                    standard(message, &format!("s{n}"), &[]).unwrap()
                }
                Some("tools/call") if session == Some("s1") => Reply::NotFound,
                Some("tools/list") if message["id"] == 1 => {
                    standard(message, "", &["echo"]).unwrap()
                }
                _ => standard(message, "", &["echo", "late"]).unwrap(),
            }),
        );
        let (mut peer, _) = server.peer();
        server.notify(1);
        wait(|| relisted_names(&peer).is_some());
        let answer = peer.call_tool("echo", json!({}), "t").unwrap();
        assert_eq!(answer.reconnected_server.as_deref(), Some("peer"));
        assert!(peer.relisted.is_none());
        assert!(relisted_names(&peer).is_none());
        let calls = lock(&server.posts)
            .iter()
            .filter(|message| message["method"] == "tools/call")
            .count();
        assert_eq!(calls, 2);
    }

    /// A call answered 401 fails the session: a list its stream stored before is not taken up,
    /// and neither is one that arrives after the 401, by that call or a later one.
    #[test]
    fn a_session_that_failed_gives_no_new_tools() {
        for late in [false, true] {
            let called = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let seen = called.clone();
            let server = Streams::start(
                false,
                Box::new(move |message, _| match message["method"].as_str() {
                    Some("tools/call") => {
                        seen.store(true, Ordering::SeqCst);
                        Reply::Status(401)
                    }
                    Some("tools/list") if message["id"] != 1 => {
                        if late {
                            until(&seen);
                        }
                        standard(message, "s1", &["echo", "late"]).unwrap()
                    }
                    _ => standard(message, "s1", &["echo"]).unwrap(),
                }),
            );
            let (mut peer, _) = server.peer();
            server.notify(1);
            if late {
                wait(|| server.lists().len() == 2);
            } else {
                wait(|| relisted_names(&peer).is_some());
            }
            assert!(peer.call_tool("echo", json!({}), "t1").is_err(), "{late}");
            assert!(peer.relisted.is_none(), "{late}");
            // The held listing is answered at the 401; give its list time to arrive.
            thread::sleep(Duration::from_millis(300));
            session_of(&peer, |session| session.relisted.store(Vec::new()));
            assert!(relisted_names(&peer).is_none(), "{late}");
            assert!(peer.call_tool("echo", json!({}), "t2").is_err(), "{late}");
            assert!(peer.relisted.is_none(), "{late}");
        }
    }

    /// Starts the call `id` of `echo` with `text` apart: where its answer comes.
    fn start(
        peer: &mut Peer,
        (id, text): (&str, &str),
        cancel: &Cancel,
    ) -> std::sync::mpsc::Receiver<Called> {
        let started = peer.start_call("peer", "echo", json!({"text":text}), id, cancel, Tasks::Off);
        started.expect("the call runs apart")
    }

    /// The text a call that ran apart was answered with, within five seconds.
    fn text(answer: &std::sync::mpsc::Receiver<Called>) -> Result<Value, String> {
        match answer.recv_timeout(Duration::from_secs(5)) {
            Ok(Called::Done(reply)) => reply.map(|reply| reply.content[0]["text"].clone()),
            other => panic!("{other:?}"),
        }
    }

    fn sent(server: &Streams, method: &str) -> Vec<Value> {
        let posts = lock(&server.posts);
        let sent = posts.iter().filter(|message| message["method"] == method);
        sent.cloned().collect()
    }

    /// The text of a call, and the server's answer that echoes it.
    fn echoed(message: &Value) -> (String, Value) {
        let text = message["params"]["arguments"]["text"].as_str().unwrap();
        let content = json!([{"type":"text","text":format!("ECHO:{text}")}]);
        let answer = json!({"jsonrpc":"2.0","id":message["id"],"result":{"content":content}});
        (text.to_owned(), answer)
    }

    /// mcp-move-servers-print.json, http, http-beside and http-reverse: a call over HTTP runs
    /// apart, the next one is sent beside it on another connection, and each gets its own answer
    /// also when the server answers the later one first.
    #[test]
    fn calls_over_http_run_beside_each_other() {
        let second = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let answered = second.clone();
        let server = Streams::start(
            false,
            Box::new(move |message, _| {
                if message["method"] != "tools/call" {
                    return standard(message, "s1", &["echo"]).unwrap();
                }
                let (text, answer) = echoed(message);
                match text.as_str() {
                    "hold" => return Reply::Hold,
                    "one" => until(&answered),
                    _ => {}
                }
                Reply::Json(answer, None)
            }),
        );
        let (mut peer, _) = server.peer();
        let cancel = Cancel::default();
        let first = start(&mut peer, ("t1", "one"), &cancel);
        let held = start(&mut peer, ("t2", "hold"), &cancel);
        wait(|| sent(&server, "tools/call").len() == 2);
        let quick = start(&mut peer, ("t3", "two"), &cancel);
        assert_eq!(text(&quick), Ok(json!("ECHO:two")));
        // A call its caller waits for goes beside them too.
        let waited = peer.call_tool("echo", json!({"text":"three"}), "t4");
        assert_eq!(waited.unwrap().content[0]["text"], "ECHO:three");
        assert!(first.try_recv().is_err(), "the first call waits");
        second.store(true, Ordering::SeqCst);
        assert_eq!(text(&first), Ok(json!("ECHO:one")));
        assert!(
            held.try_recv().is_err(),
            "no other call's answer reaches it"
        );
    }

    /// mcp-move-servers-120x40.json, http-stop, http-esc and http-modern-stop: a call over HTTP
    /// that is stopped is cancelled alone, by a notification that names its request, or in the
    /// modern revision by the end of its own response alone.
    #[test]
    fn the_stop_of_a_call_over_http_cancels_it_alone() {
        let aborted = "AbortError: The operation was aborted.";
        for (stop, modern, reason) in [
            (true, false, aborted),
            (false, false, "AbortError: user-cancel"),
            (true, true, ""),
        ] {
            let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let released = release.clone();
            let server = Streams::start(
                false,
                Box::new(move |message, _| match message["method"].as_str() {
                    Some("tools/call") => {
                        let (text, answer) = echoed(message);
                        if text == "hold" {
                            return Reply::Hold;
                        }
                        until(&released);
                        Reply::Json(answer, None)
                    }
                    Some("server/discover") if modern => Reply::Json(
                        json!({"jsonrpc":"2.0","id":message["id"],"result":{
                            "supportedVersions":["2026-07-28"],"capabilities":{"tools":{}}}}),
                        None,
                    ),
                    Some("notifications/cancelled") => Reply::Accepted,
                    _ => standard(message, "s1", &["echo"]).unwrap(),
                }),
            );
            let (mut peer, _) = server.peer();
            let (own, other) = (Cancel::default(), Cancel::default());
            let stopped = start(&mut peer, ("t1", "hold"), &own);
            wait(|| sent(&server, "tools/call").len() == 1);
            let id = sent(&server, "tools/call")[0]["id"].clone();
            let beside = start(&mut peer, ("t2", "one"), &other);
            wait(|| sent(&server, "tools/call").len() == 2);
            match stop {
                true => own.stop(),
                false => own.cancel(),
            }
            assert_eq!(text(&stopped), Err("MCP call cancelled".to_owned()));
            wait(|| modern || !sent(&server, "notifications/cancelled").is_empty());
            let told = sent(&server, "notifications/cancelled");
            let told: Vec<_> = told.iter().map(|told| &told["params"]).collect();
            match modern {
                true => assert!(told.is_empty(), "{told:?}"),
                false => assert_eq!(told, [&json!({"requestId":id,"reason":reason})]),
            }
            assert!(beside.try_recv().is_err(), "the other call goes on");
            release.store(true, Ordering::SeqCst);
            assert_eq!(text(&beside), Ok(json!("ECHO:one")));
        }
    }

    /// A call over HTTP that is stopped while it waits to be made again, as its server asked, ends
    /// there, and the server is not connected again.
    #[test]
    fn a_call_over_http_is_stopped_between_two_of_its_requests() {
        let server = Streams::start(
            false,
            Box::new(|message, _| {
                let result = match message["method"].as_str().unwrap() {
                    "server/discover" => json!({"resultType":"complete",
                        "supportedVersions":["2026-07-28"],"capabilities":{"tools":{}}}),
                    "tools/list" => json!({"resultType":"complete",
                        "tools":[{"name":"echo","inputSchema":{}}]}),
                    _ => json!({"resultType":"input_required","requestState":"wait"}),
                };
                Reply::Json(
                    json!({"jsonrpc":"2.0","id":message["id"],"result":result}),
                    None,
                )
            }),
        );
        let (mut peer, _) = server.peer();
        let own = Cancel::default();
        let stopped = start(&mut peer, ("t1", "one"), &own);
        // The second request has the first one's wait behind it.
        wait(|| sent(&server, "tools/call").len() > 1);
        own.stop();
        assert_eq!(text(&stopped), Err("MCP call cancelled".to_owned()));
        assert_eq!(sent(&server, "server/discover").len(), 1);
    }

    /// As over a stdio server's pipe: with calls beside each other, the tools listed again are
    /// taken up once, by the first call answered after the list, never by one answered before it.
    /// A listing that fails keeps them, and a later notification lists again.
    #[test]
    fn the_tools_listed_again_go_to_the_next_call_over_http_that_is_answered() {
        let flag = || Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (answer, list) = (flag(), flag());
        let (answered, listed) = (answer.clone(), list.clone());
        let lists = AtomicU64::new(0);
        let server = Streams::start(
            false,
            Box::new(move |message, _| match message["method"].as_str() {
                Some("tools/call") => {
                    let (text, answer) = echoed(message);
                    if text == "beside" {
                        until(&answered);
                    }
                    Reply::Json(answer, None)
                }
                Some("tools/list") => {
                    let names: &[&str] = match lists.fetch_add(1, Ordering::SeqCst) {
                        0 => &["echo"],
                        1 => &["echo", "one"],
                        2 => return Reply::Status(500),
                        _ => {
                            until(&listed);
                            &["echo", "one", "two"]
                        }
                    };
                    standard(message, "", names).unwrap()
                }
                _ => standard(message, "s1", &[]).unwrap(),
            }),
        );
        let (mut peer, _) = server.peer();
        let cancel = Cancel::default();
        let call = |peer: &mut Peer, id: &str| {
            let answer = start(peer, (id, id), &cancel);
            assert_eq!(text(&answer), Ok(json!(format!("ECHO:{id}"))));
        };
        let taken = |peer: &Peer| {
            let tools = lock(&peer.apart).relisted.take()?;
            Some(tools.into_iter().map(|tool| tool.name).collect::<Vec<_>>())
        };
        let beside = start_sent(&server, &mut peer, "beside", &Cancel::default()).0;
        call(&mut peer, "before");
        assert_eq!(taken(&peer), None);

        for count in [2, 3, 4] {
            server.notify(1);
            wait(|| server.lists().len() == count);
        }
        // The last listing began once the failed one had ended.
        let one = Some(vec!["echo".to_owned(), "one".to_owned()]);
        assert_eq!(relisted_names(&peer), one);
        answer.store(true, Ordering::SeqCst);
        assert_eq!(text(&beside), Ok(json!("ECHO:beside")));
        assert_eq!(taken(&peer), one);

        call(&mut peer, "between");
        assert_eq!(taken(&peer), None);
        list.store(true, Ordering::SeqCst);
        wait(|| relisted_names(&peer).is_some());
        call(&mut peer, "after");
        assert_eq!(taken(&peer).unwrap().len(), 3);
    }

    /// The connection of a response that was not read to its end serves no later call: that of a
    /// call that was stopped or timed out before its response, inside its head, its body or an
    /// event, and that of an event stream that goes on after the answer. The server reads on
    /// there and answers nothing more, so a call sent over it would wait for ever.
    #[test]
    fn a_connection_with_an_unread_answer_serves_no_later_call() {
        let object =
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 99\r\n\r\n";
        let events = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n";
        let answer = r#"{"jsonrpc":"2.0","#;
        for part in [
            String::new(),
            object[..30].to_owned(),
            object.to_owned(),
            format!("{object}{answer}"),
            events.to_owned(),
            format!("{events}data: {answer}"),
        ] {
            let cut = part.clone();
            let server = Streams::start(
                false,
                Box::new(move |message, _| {
                    if message["method"] != "tools/call" {
                        return standard(message, "s1", &["echo"]).unwrap_or(Reply::Accepted);
                    }
                    let (text, answer) = echoed(message);
                    match text.as_str() {
                        "cut" => Reply::Part(cut.clone()),
                        "open" => Reply::Part(format!("{events}data: {answer}\n\n")),
                        _ => Reply::Json(answer, None),
                    }
                }),
            );
            let (mut peer, _) = server.peer();
            let (own, other) = (Cancel::default(), Cancel::default());
            let limit = |peer: &Peer, ms| {
                let limit = Some(Duration::from_millis(ms));
                session_of(peer, |session| session.config.timeout = limit);
            };
            for stop in [true, false] {
                let (cut, end) = if stop {
                    let cut = start_sent(&server, &mut peer, "cut", &own).0;
                    own.stop();
                    (text(&cut), Err("MCP call cancelled".to_owned()))
                } else {
                    limit(&peer, 100);
                    let cut = text(&start(&mut peer, ("cut", "cut"), &other));
                    limit(&peer, 30_000);
                    let end = "MCP server \"peer\" tool \"echo\" timed out after 0.1s";
                    (cut, Ok(json!(end)))
                };
                assert_eq!(cut, end, "{part:?}");
                for id in ["open", "next"] {
                    let later = text(&start(&mut peer, (id, id), &other));
                    assert_eq!(later, Ok(json!(format!("ECHO:{id}"))), "{part:?}");
                }
            }
        }
    }

    /// A call is sent on a new connection when the server ended the kept one while nothing used
    /// it: no byte of the call went out on that one, so the server gets the call once.
    #[test]
    fn a_call_after_the_server_ended_the_idle_connection_goes_on_a_new_one() {
        let server = Streams::start(
            false,
            Box::new(|message, _| match message["method"].as_str() {
                Some("tools/call") => Reply::Last(Some(echoed(message).1)),
                _ => standard(message, "s1", &["echo"]).unwrap(),
            }),
        );
        let (mut peer, _) = server.peer();
        for (id, said) in [("t1", "one"), ("t2", "two"), ("t3", "three")] {
            let reply = peer.call_tool("echo", json!({"text":said}), id).unwrap();
            assert_eq!(reply.content[0]["text"], format!("ECHO:{said}"));
            assert!(!reply.is_error);
            wait(|| {
                session_of(&peer, |session| {
                    let kept = session.post.as_ref();
                    kept.is_none_or(|kept| !kept.is_open())
                })
            });
        }
        let calls = sent(&server, "tools/call");
        let said: Vec<_> = calls.iter().map(|call| echoed(call).0).collect();
        assert_eq!(said, ["one", "two", "three"]);
    }

    /// A call whose connection ends without an answer once it was sent fails and is not made
    /// again, on a kept connection and on a new one: the server may have run the tool.
    #[test]
    fn a_call_the_server_may_have_acted_on_is_never_sent_again() {
        let server = Streams::start(
            false,
            Box::new(|message, _| match message["method"].as_str() {
                Some("tools/call") => Reply::Last(None),
                _ => standard(message, "s1", &["echo"]).unwrap(),
            }),
        );
        let (mut peer, _) = server.peer();
        assert!(session_of(&peer, |session| session.post.is_some()));
        for (count, id) in [(1, "t1"), (2, "t2")] {
            let reply = peer.call_tool("echo", json!({"text":"one"}), id).unwrap();
            assert!(reply.is_error);
            let why = reply.content[0]["text"].as_str().unwrap();
            assert!(why.starts_with("ECONNRESET: "), "{why}");
            assert_eq!(sent(&server, "tools/call").len(), count);
            assert!(session_of(&peer, |session| session.post.is_none()));
        }
    }

    /// Two calls whose session expired connect again once, and each is made again in the new
    /// session, which the next call uses too. Not recorded for two calls at once.
    #[test]
    fn two_calls_of_an_expired_session_share_the_next_one() {
        let sessions = std::sync::atomic::AtomicU64::new(0);
        let expired = std::sync::Barrier::new(2);
        let server = Streams::start(
            false,
            Box::new(move |message, session| match message["method"].as_str() {
                Some("initialize") => {
                    let n = sessions.fetch_add(1, Ordering::SeqCst) + 1;
                    standard(message, &format!("s{n}"), &[]).unwrap()
                }
                Some("tools/call") if session == Some("s1") => {
                    expired.wait();
                    Reply::NotFound
                }
                Some("tools/call") => Reply::Json(echoed(message).1, None),
                _ => standard(message, "", &["echo"]).unwrap(),
            }),
        );
        let (mut peer, _) = server.peer();
        let cancel = Cancel::default();
        let first = start(&mut peer, ("t1", "one"), &cancel);
        let second = start(&mut peer, ("t2", "two"), &cancel);
        assert_eq!(text(&first), Ok(json!("ECHO:one")));
        assert_eq!(text(&second), Ok(json!("ECHO:two")));
        let third = start(&mut peer, ("t3", "three"), &cancel);
        assert_eq!(text(&third), Ok(json!("ECHO:three")));
        assert_eq!(sent(&server, "initialize").len(), 2);
        assert_eq!(sent(&server, "tools/call").len(), 5);
    }

    /// While a server leaves the opening of its next session unanswered, no other call is held up:
    /// one that waits in the session that ended is answered, and one that waits for the next
    /// session, or found that the last one ended, is stopped alone, without a word to the server.
    /// The next session serves the calls after them.
    #[test]
    fn no_call_is_held_up_while_the_next_session_opens() {
        let flag = || Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (answer, open) = (flag(), flag());
        let (answered, opened) = (answer.clone(), open.clone());
        let sessions = AtomicU64::new(0);
        let server = Streams::start(
            false,
            Box::new(move |message, session| match message["method"].as_str() {
                Some("initialize") => {
                    let n = sessions.fetch_add(1, Ordering::SeqCst) + 1;
                    if n == 2 {
                        until(&opened);
                    }
                    standard(message, &format!("s{n}"), &[]).unwrap()
                }
                Some("tools/call") => {
                    let (text, answer) = echoed(message);
                    if session == Some("s1") && text == "expired" {
                        return Reply::NotFound;
                    }
                    if session == Some("s1") {
                        until(&answered);
                    }
                    Reply::Json(answer, None)
                }
                _ => standard(message, "", &["echo"]).unwrap(),
            }),
        );
        let (mut peer, _) = server.peer();
        let (own, other) = (Cancel::default(), Cancel::default());
        let beside = start(&mut peer, ("t1", "beside"), &other);
        wait(|| sent(&server, "tools/call").len() == 1);
        let expired = start(&mut peer, ("t2", "expired"), &own);
        wait(|| sent(&server, "initialize").len() == 2);
        let waiting = start(&mut peer, ("t3", "waiting"), &own);
        answer.store(true, Ordering::SeqCst);
        assert_eq!(text(&beside), Ok(json!("ECHO:beside")));
        own.stop();
        for stopped in [&expired, &waiting] {
            assert_eq!(text(stopped), Err("MCP call cancelled".to_owned()));
        }
        let later = start(&mut peer, ("t4", "later"), &other);
        open.store(true, Ordering::SeqCst);
        assert_eq!(text(&later), Ok(json!("ECHO:later")));
        assert_eq!(sent(&server, "initialize").len(), 2);
        assert_eq!(sent(&server, "tools/call").len(), 3);
        assert!(sent(&server, "notifications/cancelled").is_empty());
    }

    /// A server that opens no session after one that expired has failed: the call that found it so
    /// says why, and no later call is sent.
    #[test]
    fn a_server_that_opens_no_next_session_has_failed() {
        let sessions = AtomicU64::new(0);
        let server = Streams::start(
            false,
            Box::new(move |message, _| match message["method"].as_str() {
                Some("initialize") if sessions.fetch_add(1, Ordering::SeqCst) > 0 => {
                    Reply::Status(500)
                }
                Some("tools/call") => Reply::NotFound,
                _ => standard(message, "s1", &["echo"]).unwrap(),
            }),
        );
        let (mut peer, _) = server.peer();
        let cancel = Cancel::default();
        for why in ["session expired (HTTP 404)", "failed"] {
            let started = start(&mut peer, ("t1", "one"), &cancel);
            assert_eq!(text(&started), Err(format!("MCP server \"peer\" {why}")));
        }
        assert_eq!(sent(&server, "initialize").len(), 2);
        assert_eq!(sent(&server, "tools/call").len(), 1);
    }

    /// mcp-move-servers-120x40.json, http-default and http-events-default: a call without a
    /// `timeout` of its server waits only so long for the head of its response, and then for its
    /// answer without a limit. Nothing is sent to the server about a call that found none.
    #[test]
    fn only_the_wait_for_a_responses_head_is_limited_by_itself() {
        let (listener, mut protocol) = loopback();
        let server = thread::spawn(move || {
            let mut socket = accept(&listener);
            let (_, call) = read_post(&mut socket);
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n";
            socket.get_mut().write_all(head.as_bytes()).unwrap();
            thread::sleep(HEAD_LIMIT + Duration::from_millis(500));
            let answer = echoed(&call).1;
            write!(socket.get_mut(), "data: {answer}\n\n").unwrap();
            drop(socket);
            let mut socket = accept(&listener);
            read_post(&mut socket);
            assert_eq!(socket.read(&mut [0]).unwrap(), 0);
            listener
        });
        let late = protocol.call_http("echo", json!({"text":"late"}), "t1");
        assert_eq!(late.unwrap().content[0]["text"], "ECHO:late");
        let silent = protocol.call_http("echo", json!({"text":"silent"}), "t2");
        let silent = silent.unwrap();
        assert!(silent.is_error);
        let why = silent.content[0]["text"].as_str().unwrap();
        assert!(why.contains("timed out"), "{why}");
        let next = server.join().unwrap().accept();
        assert_eq!(next.unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }

    /// A server of the legacy transport, whose answers come on its one stream, with the Peer
    /// connected to it. `answer` answers what follows the handshake.
    fn legacy(answer: impl Fn(&Value) -> Reply + Send + Sync + 'static) -> (Streams, Peer) {
        let server = Streams::opening(
            "event: endpoint\ndata: /mcp\n\n".into(),
            Box::new(move |message, _| match message["method"].as_str() {
                Some("tools/call" | "notifications/cancelled") => answer(message),
                _ => match standard(message, "", &["echo"]).unwrap() {
                    Reply::Json(answer, _) => Reply::Streamed(answer),
                    accepted => accepted,
                },
            }),
        );
        let config = server.config_of(json!({"type":"sse"}));
        let (peer, _) = connect("peer".into(), config, &mut BTreeMap::new()).unwrap();
        (server, peer)
    }

    /// Starts the call `id` with its ID as its text, and gives where its answer comes with the
    /// request the server got.
    fn start_sent(
        server: &Streams,
        peer: &mut Peer,
        id: &str,
        cancel: &Cancel,
    ) -> (std::sync::mpsc::Receiver<Called>, Value) {
        let before = sent(server, "tools/call").len();
        let started = start(peer, (id, id), cancel);
        wait(|| sent(server, "tools/call").len() > before);
        (started, sent(server, "tools/call").pop().unwrap())
    }

    /// mcp-move-servers-print.json, sse and sse-beside, and the shell's sse-stop: calls over the
    /// legacy transport wait beside each other for their answers on its one stream, one is
    /// stopped alone, and the end of the stream, closed or reset, fails every call that waits.
    /// No later call is sent, as its answer could not come.
    #[test]
    fn calls_over_a_legacy_stream_wait_beside_each_other() {
        for reset in [false, true] {
            let (server, mut peer) = legacy(|_| Reply::Accepted);
            let (own, other) = (Cancel::default(), Cancel::default());
            let first = start_sent(&server, &mut peer, "t1", &other);
            let second = start_sent(&server, &mut peer, "t2", &other);
            let stopped = start_sent(&server, &mut peer, "t3", &own);
            let last = start_sent(&server, &mut peer, "t4", &other);
            for (started, message) in [&second, &first] {
                let (text_of, answer) = echoed(message);
                tell(&server.streams, &answer);
                assert_eq!(text(started), Ok(json!(format!("ECHO:{text_of}"))));
            }
            own.stop();
            assert_eq!(text(&stopped.0), Err("MCP call cancelled".to_owned()));
            wait(|| sent(&server, "notifications/cancelled").len() == 1);
            let told = &sent(&server, "notifications/cancelled")[0]["params"];
            assert_eq!(told["requestId"], stopped.1["id"]);
            assert!(last.0.try_recv().is_err(), "the last call goes on");
            let beside = start_sent(&server, &mut peer, "t5", &other);
            if reset {
                session_of(&peer, |session| session.answers.end(Fault::Dropped));
            } else {
                let stream = lock(&server.streams).pop().unwrap();
                stream.shutdown(std::net::Shutdown::Both).unwrap();
            }
            for started in [&last.0, &beside.0] {
                let failed = text(started).unwrap_err();
                assert_eq!(failed, "MCP server \"peer\" stream failed");
            }
            let later = start(&mut peer, ("t6", "t6"), &other);
            assert_eq!(text(&later), Err("MCP server \"peer\" failed".to_owned()));
            assert_eq!(sent(&server, "tools/call").len(), 5);
        }
    }

    /// mcp-move-trouble-print.json, sse-refused, sse-refused-403, sse-refused-404 and
    /// sse-ack-200: a POST that a legacy server refuses fails its own call alone, whatever its
    /// status, and any 2xx takes one. The stream stays, so the call that waits beside them and
    /// the one after them are answered. A cancellation that is refused and an answer without
    /// content leave it alone too.
    #[test]
    fn a_call_over_a_legacy_stream_fails_alone() {
        let (server, mut peer) = legacy(|message| match message["method"].as_str() {
            Some("tools/call") => match echoed(message).0.parse() {
                Ok(status) => Reply::Status(status),
                Err(_) => Reply::Accepted,
            },
            _ => Reply::Status(500),
        });
        let cancel = Cancel::default();
        let waiting = start_sent(&server, &mut peer, "waiting", &cancel);
        for status in ["500", "404", "403", "401"] {
            let refused = start(&mut peer, (status, status), &cancel);
            let why = format!("Error POSTing to endpoint (HTTP {status}): refused");
            assert_eq!(text(&refused), Ok(json!(why)));
        }
        let own = Cancel::default();
        let stopped = start_sent(&server, &mut peer, "stopped", &own);
        own.stop();
        assert_eq!(text(&stopped.0), Err("MCP call cancelled".to_owned()));
        wait(|| sent(&server, "notifications/cancelled").len() == 1);
        let (empty, message) = start_sent(&server, &mut peer, "empty", &cancel);
        let answer = json!({"jsonrpc":"2.0","id":message["id"],"result":{}});
        tell(&server.streams, &answer);
        assert_eq!(text(&empty), Err("Missing tool result content".to_owned()));
        for (started, message) in [start_sent(&server, &mut peer, "200", &cancel), waiting] {
            let (text_of, answer) = echoed(&message);
            tell(&server.streams, &answer);
            assert_eq!(text(&started), Ok(json!(format!("ECHO:{text_of}"))));
        }
    }
}
