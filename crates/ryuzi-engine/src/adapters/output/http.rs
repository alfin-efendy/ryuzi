//! A streaming HTTP/1.1 client for Provider endpoints, with platform-verified TLS.

use std::env;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv6Addr, TcpStream, ToSocketAddrs};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use crate::application::retry::Interrupt;
use crate::application::tools::Cancel;
use native_tls::{HandshakeError, TlsConnector};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scheme {
    Http,
    Https,
}

impl Scheme {
    fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }
}

/// Where an HTTP or HTTPS base URL points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    scheme: Scheme,
    /// The host as written in the URL, IPv6 brackets included.
    host: String,
    port: u16,
    /// The base path without a trailing slash, or empty for the root.
    path: String,
    /// Whether the TLS handshake matches the OpenCode CLI's BoringSSL ClientHello
    /// instead of using the platform stack. Only the free lane sets this.
    subscription_tls: bool,
}

impl Endpoint {
    /// Parses an HTTP or HTTPS base URL with an optional port and path.
    pub fn parse(url: &str) -> Option<Endpoint> {
        if url.contains(['?', '#', '\\'])
            || url.chars().any(|ch| ch.is_control() || ch.is_whitespace())
        {
            return None;
        }
        let (scheme, rest) = url.split_once("://")?;
        let scheme = if scheme.eq_ignore_ascii_case("https") {
            Scheme::Https
        } else if scheme.eq_ignore_ascii_case("http") {
            Scheme::Http
        } else {
            return None;
        };
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let (host, port) = host_port(authority)?;
        if !host.starts_with('[') && !crate::domain::permission::supported_host_name(host) {
            return None;
        }
        Some(Endpoint {
            scheme,
            host: host.to_owned(),
            port: port.unwrap_or_else(|| scheme.default_port()),
            path: path.trim_end_matches('/').to_owned(),
            subscription_tls: false,
        })
    }

    /// The same server without the base path.
    pub(super) fn origin(&self) -> Self {
        Self {
            path: String::new(),
            ..self.clone()
        }
    }

    /// The request target for a path below the base path.
    pub fn target(&self, path: &str) -> String {
        format!("{}{path}", self.path)
    }

    /// Switches the subscription TLS handshake on, in place.
    pub fn use_subscription_tls(&mut self) {
        #[cfg(feature = "testing")]
        if self.host == "opencode.ai" {
            if let Ok(port) = env::var("RYUZI_TEST_FREE_PORT") {
                self.host = "127.0.0.1".into();
                self.port = port.parse().expect("test loopback port");
                self.scheme = Scheme::Http;
                return;
            }
        }
        self.subscription_tls = true;
    }

    /// Whether the TLS handshake matches the OpenCode CLI's ClientHello shape.
    pub fn uses_subscription_tls(&self) -> bool {
        self.subscription_tls
    }

    /// The Host header value, omitting the default port for the scheme.
    pub fn host_header(&self) -> String {
        if self.port == self.scheme.default_port() {
            self.host.clone()
        } else {
            self.authority()
        }
    }

    pub(super) fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub(super) fn secure(&self) -> bool {
        self.scheme == Scheme::Https
    }

    fn hostname(&self) -> &str {
        self.host.trim_start_matches('[').trim_end_matches(']')
    }

    fn bypasses_proxy(&self, entries: &str) -> bool {
        let hostname = self.hostname().trim_end_matches('.').to_ascii_lowercase();
        let address = hostname.parse::<IpAddr>();
        entries.split(',').map(str::trim).any(|entry| {
            if entry == "*" {
                return true;
            }
            if let Ok(address) = address {
                // A bare IPv6 address may contain colons without specifying a port.
                if matches_ip(entry, address) {
                    return true;
                }
            }
            let Some((host, port)) = host_port(entry) else {
                return false;
            };
            if port.is_some_and(|port| port != self.port) {
                return false;
            }
            if let Ok(address) = address {
                return matches_ip(host.trim_start_matches('[').trim_end_matches(']'), address);
            }
            let domain = host
                .trim_start_matches("*.")
                .trim_start_matches('.')
                .trim_end_matches('.')
                .to_ascii_lowercase();
            !domain.is_empty()
                && (hostname == domain
                    || hostname
                        .strip_suffix(&domain)
                        .is_some_and(|prefix| prefix.ends_with('.')))
        })
    }
}

fn host_port(authority: &str) -> Option<(&str, Option<u16>)> {
    if let Some(rest) = authority.strip_prefix('[') {
        let (address, tail) = rest.split_once(']')?;
        address.parse::<Ipv6Addr>().ok()?;
        let host = &authority[..address.len() + 2];
        let port = if tail.is_empty() {
            None
        } else {
            Some(tail.strip_prefix(':')?.parse().ok()?)
        };
        Some((host, port))
    } else if let Some((host, port)) = authority.split_once(':') {
        Some((host, Some(port.parse().ok()?)))
    } else {
        Some((authority, None))
    }
}

/// Matches an IP literal or a CIDR range without resolving DNS names.
fn matches_ip(entry: &str, ip: IpAddr) -> bool {
    let Some((network, prefix)) = entry.split_once('/') else {
        return entry.parse() == Ok(ip);
    };
    let (Ok(network), Ok(prefix)) = (network.parse::<IpAddr>(), prefix.parse::<u32>()) else {
        return false;
    };
    match (network, ip) {
        (IpAddr::V4(network), IpAddr::V4(ip)) => {
            (u32::from(network) ^ u32::from(ip)).leading_zeros() >= prefix
        }
        (IpAddr::V6(network), IpAddr::V6(ip)) => {
            (u128::from(network) ^ u128::from(ip)).leading_zeros() >= prefix
        }
        _ => false,
    }
}

pub(super) fn proxy_for(
    endpoint: &Endpoint,
    var: impl Fn(&str) -> Option<String>,
) -> io::Result<Option<Endpoint>> {
    let setting = |upper, lower| var(lower).or_else(|| var(upper));
    if setting("NO_PROXY", "no_proxy").is_some_and(|entries| endpoint.bypasses_proxy(&entries)) {
        return Ok(None);
    }
    let (upper, lower) = match endpoint.scheme {
        Scheme::Http => ("HTTP_PROXY", "http_proxy"),
        Scheme::Https => ("HTTPS_PROXY", "https_proxy"),
    };
    let Some(value) = setting(upper, lower) else {
        return Ok(None);
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let proxy = if value.contains("://") {
        Endpoint::parse(value)
    } else {
        Endpoint::parse(&format!("http://{value}"))
    };
    proxy
        .filter(|proxy| proxy.path.is_empty())
        .map(Some)
        .ok_or_else(|| invalid(format!("invalid {upper} proxy URL")))
}

// A proxy can wrap the socket in TLS before the Provider's own TLS handshake.
trait Wire: Read + Write + Send + Sync {}
impl<T: Read + Write + Send + Sync> Wire for T {}

/// A direct HTTP/1.1 connection for sequential exchanges with one MCP endpoint.
/// Keep the deadline below TLS so it also bounds a handshake and partial reads.
struct TimedSocket {
    socket: ReceivingSocket,
    sending: SendingSocket,
    clock: Arc<std::sync::Mutex<PageClock>>,
}

impl Read for TimedSocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let clock = self.clock.lock().unwrap();
        let idle = Instant::now() + clock.silence;
        self.socket.read(buf, || clock.wait(idle))
    }
}

impl Write for TimedSocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let clock = self.clock.lock().unwrap();
        let idle = Instant::now() + clock.silence;
        self.sending
            .write(&self.socket.sending, buf, || clock.wait(idle))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) struct Persistent {
    reader: BufReader<Box<dyn Wire>>,
    clock: Arc<std::sync::Mutex<PageClock>>,
    /// Set once the peer ended the connection ([`ReceivingSocket::ended`]).
    ended: Arc<AtomicBool>,
}

/// A single response carrying multiple messages, each with its own deadline.
pub(super) struct MessageStream {
    body: BufReader<Box<dyn Read + Send>>,
    clock: Arc<std::sync::Mutex<PageClock>>,
}

impl MessageStream {
    pub(super) fn reader(&mut self, clock: PageClock) -> &mut impl BufRead {
        *self.clock.lock().unwrap() = clock;
        &mut self.body
    }
}

impl Persistent {
    pub(super) fn start_tls(mut self, endpoint: &Endpoint) -> io::Result<Self> {
        if !self.reader.buffer().is_empty() {
            return Err(invalid("unexpected data after proxy CONNECT response"));
        }
        self.reader = BufReader::new(tls(endpoint, self.reader.into_inner())?);
        Ok(self)
    }

    pub(super) fn into_stream(self, length: Option<u64>, chunked: bool) -> MessageStream {
        let reader: Box<dyn Read + Send> = if chunked {
            Box::new(Chunked {
                inner: self.reader,
                left: 0,
                done: false,
                page: true,
            })
        } else {
            Box::new(self.reader.take(length.unwrap_or(u64::MAX)))
        };
        MessageStream {
            body: BufReader::new(reader),
            clock: self.clock,
        }
    }

    /// Whether the peer had not ended the connection when this was asked. Between two exchanges
    /// an ended one has taken no byte of the next, which can go on a new connection.
    pub(super) fn is_open(&self) -> bool {
        !self.ended.load(Ordering::Acquire)
    }

    pub(super) fn has_more(&mut self) -> bool {
        self.reader.fill_buf().is_ok_and(|buf| !buf.is_empty())
    }

    /// Reads the rest of a held stream under `clock` instead of its request's.
    pub(super) fn hold(&mut self, clock: PageClock) {
        *self.clock.lock().unwrap() = clock;
    }

    /// A POST stream can stay open after the answer. Return whether the
    /// response framing is complete and another request can use this socket.
    pub(super) fn read_stream<T>(
        &mut self,
        length: Option<u64>,
        chunked: bool,
        read: impl FnOnce(&mut dyn Read) -> T,
    ) -> (T, bool) {
        if chunked {
            let mut body = Chunked {
                inner: &mut self.reader,
                left: 0,
                done: false,
                page: true,
            };
            let result = read(&mut body);
            if !body.done && body.left == 0 {
                // The peer often writes the terminating chunk separately.
                // Allow a short wait for it without holding up an open stream.
                let mut clock = self.clock.lock().unwrap();
                clock.deadline = clock
                    .deadline
                    .min(Instant::now() + Duration::from_millis(20));
                drop(clock);
                let _ = body.read(&mut [0]);
            }
            (result, body.done)
        } else {
            let mut body = self.reader.by_ref().take(length.unwrap_or(u64::MAX));
            let result = read(&mut body);
            (result, body.limit() == 0)
        }
    }

    #[cfg(test)]
    pub(super) fn with_response(response: Vec<u8>) -> Self {
        struct Reply(io::Cursor<Vec<u8>>);
        impl Read for Reply {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.0.read(buf)
            }
        }
        impl Write for Reply {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        Self {
            reader: BufReader::new(Box::new(Reply(io::Cursor::new(response)))),
            clock: Arc::new(std::sync::Mutex::new(PageClock::new(
                Instant::now(),
                Duration::ZERO,
                Cancel::default(),
            ))),
            ended: Arc::default(),
        }
    }

    pub(super) fn connect(endpoint: &Endpoint, clock: &PageClock) -> io::Result<Self> {
        let socket = clock.connect(endpoint)?;
        socket.set_nodelay(true)?;
        let clock = Arc::new(std::sync::Mutex::new(clock.clone()));
        let sending = SendingSocket::new(&socket)?;
        let socket = ReceivingSocket::new(socket)?;
        let ended = socket.ended.clone();
        let mut wire: Box<dyn Wire> = Box::new(TimedSocket {
            sending,
            socket,
            clock: clock.clone(),
        });
        if endpoint.scheme == Scheme::Https {
            wire = tls(endpoint, wire)?;
        }
        Ok(Self {
            reader: BufReader::new(wire),
            clock,
            ended,
        })
    }

    /// The caller owns the request head, including header order and framing.
    pub(super) fn request(&mut self, bytes: &[u8], clock: PageClock) -> io::Result<(u16, Headers)> {
        *self.clock.lock().unwrap() = clock;
        self.reader.get_mut().write_all(bytes)?;
        self.reader.get_mut().flush()?;
        response_head(&mut self.reader, true)
    }

    /// Consume a complete identity-encoded response before reusing the connection.
    pub(super) fn finish(
        &mut self,
        length: Option<u64>,
        chunked: bool,
        limit: u64,
    ) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        if chunked {
            Chunked {
                inner: &mut self.reader,
                left: 0,
                done: false,
                page: true,
            }
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        } else {
            let size = length.unwrap_or(limit + 1).min(limit + 1);
            self.reader.by_ref().take(size).read_to_end(&mut bytes)?;
            if length.is_some() && bytes.len() as u64 != size {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
        if bytes.len() as u64 > limit {
            return Err(invalid("response too large"));
        }
        Ok(bytes)
    }
}

/// A response whose head has been read; the body is read on demand.
pub struct Response {
    pub status: u16,
    headers: Vec<(String, String)>,
    reader: BufReader<Box<dyn Wire>>,
}

impl Response {
    #[cfg(test)]
    pub(super) fn scripted(status: u16, body: &str) -> Self {
        Self {
            status,
            headers: Vec::new(),
            reader: BufReader::new(Box::new(io::Cursor::new(body.as_bytes().to_vec()))),
        }
    }

    /// The value of the first header named `name`, in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The body, with any chunked transfer coding and content coding removed.
    pub fn body(self) -> Box<dyn BufRead> {
        let encoding = self
            .header("content-encoding")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let raw = self.read(false);
        match encoding.as_str() {
            "gzip" | "x-gzip" => Box::new(BufReader::new(flate2::read::MultiGzDecoder::new(raw))),
            "deflate" => Box::new(BufReader::new(flate2::read::ZlibDecoder::new(raw))),
            "br" => Box::new(BufReader::new(brotli_decompressor::Decompressor::new(
                raw, 8192,
            ))),
            _ => raw,
        }
    }

    /// The body of a response from [`page`]: its chunk lines keep the page head's limit.
    pub fn page_body(self) -> Box<dyn BufRead> {
        self.read(true)
    }

    fn read(self, page: bool) -> Box<dyn BufRead> {
        let chunked = self
            .header("transfer-encoding")
            .is_some_and(|coding| coding.eq_ignore_ascii_case("chunked"));
        let length = self
            .header("content-length")
            .and_then(|length| length.trim().parse::<u64>().ok());
        if chunked {
            Box::new(BufReader::new(Chunked {
                inner: self.reader,
                left: 0,
                done: false,
                page,
            }))
        } else if let Some(length) = length {
            Box::new(self.reader.take(length))
        } else {
            Box::new(self.reader)
        }
    }
}

/// Why a request got no response head.
#[derive(Debug)]
pub enum Failure {
    /// The connection could not be made.
    Connect(io::Error),
    /// The connection was made, but sending the request or reading the response head failed: the
    /// server closed or reset it, or answered with something other than HTTP.
    Exchange(io::Error),
}

/// Translate transport failures consistently before Provider-specific retry handling.
pub fn unreached(failure: Failure) -> crate::domain::turn::TurnError {
    use crate::domain::turn::{Connection, TurnError};
    match failure {
        Failure::Connect(error) if error.raw_os_error() == Some(10106) => TurnError::Failed(
            format!("cannot initialize Winsock: {error}. Check that SystemRoot is set"),
        ),
        Failure::Connect(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
            TurnError::Unreachable(Connection::Refused)
        }
        Failure::Connect(error) => TurnError::Unreachable(Connection::Other(error.to_string())),
        Failure::Exchange(error) if error.kind() == io::ErrorKind::InvalidData => {
            TurnError::Failed(format!("cannot reach the Provider: {error}"))
        }
        Failure::Exchange(_) => TurnError::Unreachable(Connection::Dropped),
    }
}

/// Sends a POST request with `headers`, in order, then `Host` and `Content-Length`, and reads the
/// response head. For platform TLS and plain HTTP the interrupt also covers the response body.
pub fn post(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    stop: &Interrupt,
) -> Result<Response, Failure> {
    if endpoint.uses_subscription_tls() {
        return wreq_post(endpoint, target, headers, body);
    }
    let proxy = proxy_for(endpoint, |name| env::var(name).ok()).map_err(Failure::Connect)?;
    request_via(endpoint, target, headers, Some(body), stop, proxy.as_ref())
}

/// The BoringSSL cipher list the OpenCode CLI (Bun) sends, in its order. The free
/// tier identifies the list by its JA4 cipher hash and refuses platform stacks
/// whose ClientHello carries a different one with 429 `FreeUsageLimitError`.
const OPENCODE_CIPHER_LIST: &str = "TLS_AES_128_GCM_SHA256:TLS_AES_256_GCM_SHA384:TLS_CHACHA20_POLY1305_SHA256:ECDHE-ECDSA-AES128-GCM-SHA256:ECDHE-RSA-AES128-GCM-SHA256:ECDHE-ECDSA-AES256-GCM-SHA384:ECDHE-RSA-AES256-GCM-SHA384:ECDHE-ECDSA-CHACHA20-POLY1305:ECDHE-RSA-CHACHA20-POLY1305:ECDHE-ECDSA-AES128-SHA:ECDHE-RSA-AES128-SHA:ECDHE-ECDSA-AES256-SHA:ECDHE-RSA-AES256-SHA:AES128-GCM-SHA256:AES256-GCM-SHA384:AES128-SHA:AES256-SHA";

/// How long a subscription-TLS exchange may take in all, head and body: the free
/// lane has no socket to shut down on interrupt, so this bounds a stalled stream
/// (Interrupt still ends it at the next chunk the adapters observe).
const WREQ_TIMEOUT: Duration = Duration::from_secs(600);

/// The order the subscription TLS lane tries a host's addresses in: every IPv4
/// address first, then every IPv6 one, each family shuffled by `seed` and
/// duplicates dropped. The lane's usage allowance is accounted per egress IP,
/// and the two families egress through different addresses with separate
/// allowances — measured live on 2026-12-13, forcing an IPv4 destination was
/// answered while the default IPv6-first resolution was refused, and a second
/// IPv4 destination answered as well. Rotating among IPv4 destinations does not
/// reset the allowance; it only spreads connections across the host's edges,
/// with the other family kept as fallback when a connect fails.
fn resolve_order(addrs: Vec<std::net::SocketAddr>, seed: u64) -> Vec<std::net::SocketAddr> {
    fn shuffled(list: &mut [std::net::SocketAddr], state: &mut u64) {
        for i in (1..list.len()).rev() {
            *state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            list.swap(i, (*state >> 33) as usize % (i + 1));
        }
    }
    let mut seen: Vec<std::net::SocketAddr> = Vec::new();
    for addr in addrs {
        if !seen.contains(&addr) {
            seen.push(addr);
        }
    }
    let mut ipv4: Vec<_> = seen.iter().filter(|addr| addr.is_ipv4()).copied().collect();
    let mut ipv6: Vec<_> = seen.iter().filter(|addr| addr.is_ipv6()).copied().collect();
    let mut state = seed;
    shuffled(&mut ipv4, &mut state);
    shuffled(&mut ipv6, &mut state);
    ipv4.extend(ipv6);
    ipv4
}

/// Resolves `endpoint`'s host through the system resolver and orders the
/// addresses by [`resolve_order`]; empty when resolution fails, so the caller
/// keeps the transport's own resolution.
fn ordered_addresses(endpoint: &Endpoint) -> Vec<std::net::SocketAddr> {
    use std::net::ToSocketAddrs;
    let resolved = (endpoint.hostname(), endpoint.port).to_socket_addrs();
    let Ok(addrs) = resolved else {
        return Vec::new();
    };
    resolve_order(addrs.collect(), seed_now())
}

/// A shuffle seed from the clock and process, for [`resolve_order`] and the
/// egress pool's own shuffling.
fn seed_now() -> u64 {
    use std::hash::BuildHasher;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(0);
    std::collections::hash_map::RandomState::new()
        .hash_one(nanos ^ ((std::process::id() as u64) << 32))
}

/// One way out of the subscription TLS lane: the direct connection, or one
/// configured proxy endpoint. `key` names it in the retirement map — the proxy
/// URL as written, or `direct`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Egress {
    key: String,
    proxy: Option<String>,
}

fn direct_egress() -> Egress {
    Egress {
        key: "direct".to_owned(),
        proxy: None,
    }
}

/// The lane's egress candidates in the order they are tried: the environment's
/// proxy when one is set, else direct, then the configured `zenProxies` in
/// random order (the environment's own repeated once is dropped). A `NO_PROXY`
/// bypass leaves direct as the only egress, as it does for every other lane.
fn egress_candidates(
    env_proxy: Option<String>,
    configured: Vec<String>,
    bypass: bool,
    seed: u64,
) -> Vec<Egress> {
    if bypass {
        return vec![direct_egress()];
    }
    let mut configured = configured;
    let mut state = seed;
    for i in (1..configured.len()).rev() {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        configured.swap(i, (state >> 33) as usize % (i + 1));
    }
    let mut candidates = match env_proxy {
        Some(url) => vec![Egress {
            key: url.clone(),
            proxy: Some(url),
        }],
        None => vec![direct_egress()],
    };
    for url in configured {
        if candidates
            .iter()
            .all(|egress| egress.proxy.as_deref() != Some(url.as_str()))
        {
            candidates.push(Egress {
                key: url.clone(),
                proxy: Some(url),
            });
        }
    }
    candidates
}

/// When each egress was last refused for its quota or gate, held for this
/// process only: an allowance resets daily at 00:00 UTC, well past any single
/// run, so nothing is written to disk.
static EGRESS_RETIRED: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, Instant>>,
> = std::sync::OnceLock::new();

fn retired_egress() -> &'static std::sync::Mutex<std::collections::HashMap<String, Instant>> {
    EGRESS_RETIRED.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn retire_egress(key: &str, until: Instant) {
    if let Ok(mut retired) = retired_egress().lock() {
        retired.insert(key.to_owned(), until);
    }
}

#[cfg(test)]
fn egress_retired_until(key: &str) -> Option<Instant> {
    let retired = retired_egress().lock().ok()?;
    retired
        .get(key)
        .copied()
        .filter(|until| *until > Instant::now())
}

#[cfg(test)]
fn clear_egress_retirement(key: &str) {
    if let Ok(mut retired) = retired_egress().lock() {
        retired.remove(key);
    }
}

/// The candidates still within their allowance at `now`; when every one is
/// retired the first is kept, tried anyway, so the refusal itself is what the
/// user sees rather than a synthesized one.
fn live_egress(
    candidates: &[Egress],
    retired: &std::collections::HashMap<String, Instant>,
    now: Instant,
) -> Vec<Egress> {
    let live: Vec<Egress> = candidates
        .iter()
        .filter(|egress| retired.get(&egress.key).is_none_or(|until| *until <= now))
        .cloned()
        .collect();
    if live.is_empty() {
        candidates.iter().take(1).cloned().collect()
    } else {
        live
    }
}

fn refusal_kind(body: &[u8]) -> Option<String> {
    let json: serde_json::Value = serde_json::from_slice(body).ok()?;
    super::catalog::zen_refusal(&json).map(str::to_owned)
}

/// Whether a refusal is the egress's own exhausted allowance (429 quota) or a
/// gate refusal (403) — the two shapes worth answering through another egress.
/// A generic rate limit keeps the retry engine's backoff instead.
fn rotatable_refusal(status: u16, body: &[u8]) -> bool {
    match status {
        429 => refusal_kind(body).as_deref() == Some("FreeUsageLimitError"),
        403 => refusal_kind(body).as_deref() == Some("FreeTierError"),
        _ => false,
    }
}

fn retry_after_secs(headers: &[(String, String)]) -> Option<u64> {
    headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("retry-after"))
        .and_then(|(_, value)| value.trim().parse().ok())
}

/// How long a refused egress stays retired: the wait the lane itself reports,
/// else an hour for quota and ten minutes for a gate refusal.
fn cooldown_until(status: u16, headers: &[(String, String)], now: Instant) -> Instant {
    let secs = retry_after_secs(headers)
        .unwrap_or(if status == 429 { 3600 } else { 600 })
        .min(7 * 24 * 3600);
    now + Duration::from_secs(secs)
}

/// A response body pulled from the subscription TLS transport's thread: each read
/// waits for the next chunk, and the stream ends when that thread finishes or
/// its sender is dropped with the response.
struct ChannelReader {
    // A receiver is not Sync; the mutex also keeps the blocking receive exclusive
    // to the one thread draining the response, as Wire requires Sync.
    chunks: std::sync::Mutex<std::sync::mpsc::Receiver<io::Result<Vec<u8>>>>,
    current: Vec<u8>,
    offset: usize,
}

impl Read for ChannelReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.offset >= self.current.len() {
            let next = {
                let receiver = self
                    .chunks
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                receiver.recv()
            };
            match next {
                Ok(Ok(chunk)) => {
                    self.current = chunk;
                    self.offset = 0;
                }
                Ok(Err(error)) => return Err(error),
                Err(_) => return Ok(0),
            }
        }
        let count = buf.len().min(self.current.len() - self.offset);
        buf[..count].copy_from_slice(&self.current[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
    }
}

impl Write for ChannelReader {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Sends the request through the subscription TLS transport (wreq: the CLI's
/// ClientHello and HTTP/2 fingerprint) on a worker thread with its own runtime,
/// handing the response head back first and then the body chunks over a channel.
/// This transport exposes no socket to shut down on interrupt.
fn wreq_post(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<Response, Failure> {
    let bypass = env::var("no_proxy")
        .ok()
        .or_else(|| env::var("NO_PROXY").ok())
        .is_some_and(|entries| endpoint.bypasses_proxy(&entries));
    let env_proxy = proxy_for(endpoint, |name| env::var(name).ok())
        .map_err(Failure::Connect)?
        .map(|proxy| {
            let proxy_scheme = match proxy.scheme {
                Scheme::Http => "http",
                Scheme::Https => "https",
            };
            format!("{proxy_scheme}://{}", proxy.authority())
        });
    let configured = if bypass {
        Vec::new()
    } else {
        super::settings::zen_proxies()
    };
    let candidates = egress_candidates(env_proxy, configured, bypass, seed_now());
    // With a proxy the proxy resolves the name; only a direct first egress gets
    // the ordered destinations.
    let addresses = if candidates
        .first()
        .is_some_and(|egress| egress.proxy.is_none())
    {
        ordered_addresses(endpoint)
    } else {
        Vec::new()
    };
    wreq_post_with(endpoint, target, headers, body, candidates, addresses)
}

fn wreq_post_with(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    candidates: Vec<Egress>,
    addresses: Vec<std::net::SocketAddr>,
) -> Result<Response, Failure> {
    use futures_util::StreamExt;
    let scheme = match endpoint.scheme {
        Scheme::Http => "http",
        Scheme::Https => "https",
    };
    let url = format!("{scheme}://{}{target}", endpoint.host_header());
    let headers: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    let body: Vec<u8> = body.to_vec();
    let host = endpoint.hostname().to_owned();
    let now = Instant::now();
    let retired = retired_egress()
        .lock()
        .map(|retired| retired.clone())
        .unwrap_or_default();
    let candidates = live_egress(&candidates, &retired, now);
    let (head_tx, head_rx) = std::sync::mpsc::sync_channel(1);
    let (chunk_tx, chunk_rx) = std::sync::mpsc::sync_channel(8);
    std::thread::Builder::new()
        .name("ryuzi-zen-transport".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let runtime = match runtime {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = head_tx.send(Err(format!("TLS runtime failed: {error}")));
                    return;
                }
            };
            runtime.block_on(async move {
                let emulation = wreq::Emulation::builder()
                    .tls_options(
                        wreq::tls::TlsOptions::builder()
                            .cipher_list(OPENCODE_CIPHER_LIST)
                            .build(),
                    )
                    .build(wreq::Group::default());
                let mut failure: Option<String> = None;
                let last = candidates.len().saturating_sub(1);
                for (index, egress) in candidates.iter().enumerate() {
                    let mut builder = wreq::Client::builder()
                        .emulation(emulation.clone())
                        .timeout(WREQ_TIMEOUT);
                    match &egress.proxy {
                        Some(proxy_url) => match wreq::Proxy::all(proxy_url.as_str()) {
                            Ok(proxy) => builder = builder.proxy(proxy),
                            Err(error) => {
                                failure = Some(format!("invalid proxy: {error}"));
                                continue;
                            }
                        },
                        None => {
                            if !addresses.is_empty() {
                                builder = builder.resolve_to_addrs(host.clone(), addresses.clone());
                            }
                        }
                    }
                    let client = match builder.build() {
                        Ok(client) => client,
                        Err(error) => {
                            failure = Some(format!("TLS setup failed: {error}"));
                            continue;
                        }
                    };
                    let mut request = client.post(&url);
                    for (name, value) in &headers {
                        request = request.header(name.as_str(), value.as_str());
                    }
                    let response = match request.body(body.clone()).send().await {
                        Ok(response) => response,
                        Err(error) => {
                            failure = Some(format!("{error}"));
                            if index < last {
                                retire_egress(
                                    &egress.key,
                                    Instant::now() + Duration::from_secs(60),
                                );
                                continue;
                            }
                            break;
                        }
                    };
                    let status = response.status().as_u16();
                    let response_headers: Vec<(String, String)> = response
                        .headers()
                        .iter()
                        .map(|(name, value)| {
                            (
                                name.as_str().to_owned(),
                                value.to_str().unwrap_or_default().to_owned(),
                            )
                        })
                        .collect();
                    // A quota or gate refusal answers through the next egress
                    // while one remains; this egress is retired for the wait
                    // the lane itself reports.
                    if index < last && matches!(status, 403 | 429) {
                        match response.bytes().await {
                            Ok(bytes) => {
                                if rotatable_refusal(status, &bytes) {
                                    retire_egress(
                                        &egress.key,
                                        cooldown_until(status, &response_headers, Instant::now()),
                                    );
                                    continue;
                                }
                                if head_tx.send(Ok((status, response_headers))).is_err() {
                                    return;
                                }
                                if !bytes.is_empty() && chunk_tx.send(Ok(bytes.to_vec())).is_err() {
                                    return;
                                }
                                return;
                            }
                            Err(error) => {
                                failure = Some(format!("{error}"));
                                continue;
                            }
                        }
                    }
                    if head_tx.send(Ok((status, response_headers))).is_err() {
                        return;
                    }
                    let mut stream = response.bytes_stream();
                    while let Some(chunk) = stream.next().await {
                        let chunk = match chunk {
                            Ok(chunk) => chunk.to_vec(),
                            Err(error) => {
                                let _ = chunk_tx.send(Err(invalid(format!("{error}"))));
                                return;
                            }
                        };
                        if chunk_tx.send(Ok(chunk)).is_err() {
                            return;
                        }
                    }
                    return;
                }
                let _ = head_tx.send(Err(
                    failure.unwrap_or_else(|| "no egress available".to_owned())
                ));
            });
        })
        .map_err(|error| Failure::Connect(invalid(format!("TLS thread failed: {error}"))))?;
    let (status, headers) = head_rx
        .recv()
        .map_err(|_| Failure::Connect(invalid("TLS thread stopped")))?
        .map_err(|error| Failure::Connect(invalid(error)))?;
    Ok(Response {
        status,
        headers,
        reader: BufReader::new(Box::new(ChannelReader {
            chunks: std::sync::Mutex::new(chunk_rx),
            current: Vec::new(),
            offset: 0,
        })),
    })
}

const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(30);

/// The idle limit is set after the response head, so stream idleness never limits connect or TLS
/// setup. Until then reads and writes wait at most until the head's deadline, where there is one.
#[derive(Default)]
pub(super) struct ReadLimit {
    idle: std::sync::OnceLock<Duration>,
    head: Option<Instant>,
    expired: AtomicBool,
}

impl ReadLimit {
    /// A limit whose response head must arrive within `head` from now.
    pub(super) fn head_within(head: Duration) -> Self {
        Self {
            head: Instant::now().checked_add(head),
            ..Self::default()
        }
    }

    /// Whether a wait ran out: for the response head, or for stream data after it.
    pub(super) fn expired(&self) -> bool {
        self.expired.load(Ordering::Relaxed)
    }

    /// The time left until the head's deadline, if there is one.
    fn head_left(&self) -> Option<Duration> {
        self.head
            .map(|head| head.saturating_duration_since(Instant::now()))
    }
}

/// The longest a reader or writer waits for its bytes before it checks its
/// interrupt, idle limit or clock again.
const RECEIVE_STEP: Duration = Duration::from_millis(50);

/// How many received chunks wait for a reader that has not taken them yet.
const RECEIVED_AHEAD: usize = 4;

/// A connected socket whose receives run on a thread of their own, blocking with
/// no receive timeout. A Winsock receive that times out leaves the connection in
/// an indeterminate state, and a later receive on it failed with os error 997
/// (dogfood finding 2026-12-22). Readers wait for the received chunks in steps
/// instead.
struct ReceivingSocket {
    /// Sends, and shuts the connection down.
    sending: TcpStream,
    // A receiver is not Sync, as Wire requires.
    received: std::sync::Mutex<std::sync::mpsc::Receiver<io::Result<Vec<u8>>>>,
    current: Vec<u8>,
    offset: usize,
    /// Set once the peer sends nothing more: it closed the connection or reset it.
    ended: Arc<AtomicBool>,
}

impl ReceivingSocket {
    fn new(sending: TcpStream) -> io::Result<Self> {
        let mut receiving = sending.try_clone()?;
        #[cfg(test)]
        tests::note_receiving(&receiving);
        let (send, received) = std::sync::mpsc::sync_channel(RECEIVED_AHEAD);
        let (started, starting) = std::sync::mpsc::sync_channel(1);
        let ended = Arc::new(AtomicBool::new(false));
        let end = ended.clone();
        std::thread::Builder::new().spawn(move || {
            let mut buf = vec![0; 16 * 1024];
            let _ = started.send(());
            loop {
                match receiving.read(&mut buf) {
                    Ok(0) => {
                        end.store(true, Ordering::Release);
                        break;
                    }
                    Ok(read) => {
                        if send.send(Ok(buf[..read].to_vec())).is_err() {
                            break;
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) => {
                        end.store(true, Ordering::Release);
                        let _ = send.send(Err(error));
                        break;
                    }
                }
            }
        })?;
        // A reset discards the bytes no receive has taken yet. Return once the
        // thread is about to receive, so a reply head that a reset follows at
        // once is seldom lost before the first receive.
        let _ = starting.recv();
        Ok(Self {
            sending,
            received: std::sync::Mutex::new(received),
            current: Vec::new(),
            offset: 0,
            ended,
        })
    }

    /// Reads received bytes. Before each step of the wait `wait` says whether to
    /// go on waiting and for how long at most.
    fn read(
        &mut self,
        buf: &mut [u8],
        mut wait: impl FnMut() -> io::Result<Duration>,
    ) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            let step = wait()?;
            if self.offset < self.current.len() {
                let count = buf.len().min(self.current.len() - self.offset);
                buf[..count].copy_from_slice(&self.current[self.offset..self.offset + count]);
                self.offset += count;
                return Ok(count);
            }
            let received = self
                .received
                .get_mut()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match received.recv_timeout(step.min(RECEIVE_STEP)) {
                Ok(Ok(chunk)) => {
                    self.current = chunk;
                    self.offset = 0;
                }
                Ok(Err(error)) => return Err(error),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Ok(0),
            }
        }
    }
}

impl Drop for ReceivingSocket {
    fn drop(&mut self) {
        // The receiving thread holds its own handle: the peer closes the
        // connection after this, and that receive ends. Nothing waits for it.
        let _ = self.sending.shutdown(std::net::Shutdown::Both);
    }
}

/// The most a send hands to the system at once, which holds a whole TLS record.
/// The silence limit runs for each part.
const SEND_PART: usize = 32 * 1024;

/// The sends of a connected socket, on a thread of their own, blocking with no
/// send timeout. A Winsock send that times out leaves the connection in an
/// indeterminate state: its bytes may still go out, and sending them again
/// damages the request. Writers wait for each part in steps instead. The first
/// send that fails or is given up closes the connection.
struct SendingSocket {
    /// None once the connection is closed.
    parts: Option<std::sync::mpsc::SyncSender<Vec<u8>>>,
    // A receiver is not Sync, as Wire requires.
    sent: std::sync::Mutex<std::sync::mpsc::Receiver<io::Result<()>>>,
}

impl SendingSocket {
    fn new(socket: &TcpStream) -> io::Result<Self> {
        let mut sending = socket.try_clone()?;
        let (parts, queued) = std::sync::mpsc::sync_channel::<Vec<u8>>(1);
        let (report, sent) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new().spawn(move || {
            for part in queued {
                let result = sending.write_all(&part);
                let failed = result.is_err();
                if report.send(result).is_err() || failed {
                    break;
                }
            }
        })?;
        Ok(Self {
            parts: Some(parts),
            sent: std::sync::Mutex::new(sent),
        })
    }

    /// Sends the first part of `buf` and returns its length. Before each step of
    /// the wait `wait` says whether to go on waiting and for how long at most.
    /// A failure closes the connection through `socket`, which must be the one that
    /// connected and not a clone of it.
    fn write(
        &mut self,
        socket: &TcpStream,
        buf: &[u8],
        wait: impl FnMut() -> io::Result<Duration>,
    ) -> io::Result<usize> {
        let part = &buf[..buf.len().min(SEND_PART)];
        if part.is_empty() {
            return Ok(0);
        }
        let result = self.send(part, wait);
        if result.is_err() {
            self.close(socket);
        }
        result.map(|()| part.len())
    }

    fn send(
        &mut self,
        part: &[u8],
        mut wait: impl FnMut() -> io::Result<Duration>,
    ) -> io::Result<()> {
        let Some(parts) = &self.parts else {
            return Err(io::ErrorKind::BrokenPipe.into());
        };
        let mut step = wait()?;
        parts
            .send(part.to_vec())
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        let sent = self
            .sent
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        loop {
            match sent.recv_timeout(step.min(RECEIVE_STEP)) {
                Ok(result) => return result,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => step = wait()?,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
            }
        }
    }

    /// A clone cannot be relied on here. On a busy computer Winsock can report a
    /// connect done before it marks the socket as connected, and a clone made in
    /// between keeps refusing the shutdown (os error 10057) while its sends work.
    fn close(&mut self, socket: &TcpStream) {
        self.parts = None;
        let _ = socket.shutdown(std::net::Shutdown::Both);
        // A Winsock send that is already blocked outlives the shutdown, and would
        // hold its thread for as long as the peer does not read.
        #[cfg(windows)]
        // SAFETY: `socket` keeps the handle open during the call, and a null
        // OVERLAPPED names every pending operation on it.
        unsafe {
            windows_sys::Win32::System::IO::CancelIoEx(
                std::os::windows::io::AsRawSocket::as_raw_socket(socket) as _,
                std::ptr::null(),
            );
        }
    }
}

/// Keep cancellation active through the proxy, TLS, response head and body.
struct InterruptibleSocket {
    socket: ReceivingSocket,
    stop: Interrupt,
    limit: Arc<ReadLimit>,
}

impl Read for InterruptibleSocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // A pending Winsock receive can outlive shutdown on a cloned socket, so
        // the interrupt is checked between steps of the wait. Each read starts
        // the idle wait again.
        let start = Instant::now();
        let (stop, limit) = (&self.stop, &self.limit);
        self.socket.read(buf, || {
            if stop.is_set() {
                return Err(io::ErrorKind::ConnectionAborted.into());
            }
            let Some(&idle) = limit.idle.get() else {
                return match limit.head_left() {
                    None => Ok(Duration::MAX),
                    Some(left) if left.is_zero() => {
                        limit.expired.store(true, Ordering::Relaxed);
                        Err(io::ErrorKind::TimedOut.into())
                    }
                    Some(left) => Ok(left),
                };
            };
            let waited = start.elapsed();
            if waited >= idle {
                limit.expired.store(true, Ordering::Relaxed);
                return Err(io::ErrorKind::TimedOut.into());
            }
            Ok(idle - waited)
        })
    }
}

impl Write for InterruptibleSocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.stop.is_set() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        // Under the head's deadline a send times out, which ends the wait for the head.
        let written = self.socket.sending.write(buf);
        if let Err(error) = &written {
            let timed_out = matches!(
                error.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            );
            if timed_out && self.limit.head.is_some() {
                self.limit.expired.store(true, Ordering::Relaxed);
            }
        }
        written
    }
    fn flush(&mut self) -> io::Result<()> {
        self.socket.sending.flush()
    }
}

impl Drop for InterruptibleSocket {
    fn drop(&mut self) {
        self.stop.clear_close();
    }
}

fn connect_discovery(peer: &Endpoint, stop: &Interrupt) -> io::Result<Box<dyn Wire>> {
    if stop.is_set() {
        return Err(io::ErrorKind::Interrupted.into());
    }
    // The system resolver and TCP connect can block before a socket exists.
    // Only the host and port go to this worker. A late socket is dropped.
    let host = peer.hostname().to_owned();
    let port = peer.port;
    let (send, receive) = std::sync::mpsc::channel();
    let cancel = send.clone();
    stop.on_set(Box::new(move || {
        let _ = cancel.send(Err(io::ErrorKind::Interrupted.into()));
    }));
    std::thread::Builder::new().spawn(move || {
        let _ = send.send(TcpStream::connect((host.as_str(), port)));
    })?;
    let socket = receive
        .recv_timeout(DISCOVERY_TIMEOUT)
        .map_err(|_| io::ErrorKind::TimedOut)??;
    socket.set_write_timeout(Some(DISCOVERY_TIMEOUT))?;
    let limit = ReadLimit {
        idle: DISCOVERY_TIMEOUT.into(),
        ..ReadLimit::default()
    };
    interruptible(socket, stop, Arc::new(limit))
}

fn interruptible(
    socket: TcpStream,
    stop: &Interrupt,
    limit: Arc<ReadLimit>,
) -> io::Result<Box<dyn Wire>> {
    let close = socket.try_clone()?;
    let socket = ReceivingSocket::new(socket)?;
    stop.on_set(Box::new(move || {
        let _ = close.shutdown(std::net::Shutdown::Both);
    }));
    Ok(Box::new(InterruptibleSocket {
        socket,
        stop: stop.clone(),
        limit,
    }))
}

/// Wait below TLS and HTTP framing so every chunk received restarts the idle
/// wait, even within an event. A `limit` made with [`ReadLimit::head_within`]
/// also bounds the request and the wait for the response head.
pub(super) fn post_stream(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    stop: &Interrupt,
    idle: Duration,
    limit: &Arc<ReadLimit>,
) -> Result<Response, Failure> {
    let proxy = proxy_for(endpoint, |name| env::var(name).ok()).map_err(Failure::Connect)?;
    let response = request_with(
        endpoint,
        target,
        headers,
        Some(body),
        proxy.as_ref(),
        None,
        |peer| {
            let socket = TcpStream::connect((peer.hostname(), peer.port))?;
            if let Some(left) = limit.head_left() {
                socket.set_write_timeout(Some(left.max(Duration::from_millis(1))))?;
            }
            interruptible(socket, stop, limit.clone())
        },
    )?;
    let _ = limit.idle.set(idle);
    Ok(response)
}

/// One deadline across connection, proxy, TLS, request and response body.
pub(super) fn post_with_timeout(
    endpoint: &Endpoint,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    timeout: Duration,
    stop: Option<&Interrupt>,
) -> Result<Response, Failure> {
    request_with_timeout(endpoint, path, headers, Some(body), timeout, stop)
}

pub(super) fn request_with_timeout(
    endpoint: &Endpoint,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout: Duration,
    stop: Option<&Interrupt>,
) -> Result<Response, Failure> {
    unredirected(request_once(endpoint, path, headers, body, timeout, stop)?)
}

/// [`request_with_timeout`] for a caller that follows a redirect itself: it gets that answer too.
pub(super) fn request_once(
    endpoint: &Endpoint,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout: Duration,
    stop: Option<&Interrupt>,
) -> Result<Response, Failure> {
    let cancel = Cancel::with_interrupt(stop.cloned().unwrap_or_default());
    let clock = PageClock::new(Instant::now() + timeout, timeout, cancel);
    let proxy = proxy_for(endpoint, |name| env::var(name).ok()).map_err(Failure::Connect)?;
    respond_with(
        endpoint,
        &endpoint.target(path),
        headers,
        body,
        proxy.as_ref(),
        None,
        |peer| {
            let socket = clock.connect(peer)?;
            Ok(Box::new(TimedSocket {
                sending: SendingSocket::new(&socket)?,
                socket: ReceivingSocket::new(socket)?,
                clock: Arc::new(std::sync::Mutex::new(clock)),
            }))
        },
    )
}

/// A bounded GET or POST to a path below the endpoint's base URL.
pub fn discovery(
    endpoint: &Endpoint,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    interrupt: Option<&Interrupt>,
) -> Result<Response, Failure> {
    let stop = interrupt.cloned().unwrap_or_default();
    let proxy = proxy_for(endpoint, |name| env::var(name).ok()).map_err(Failure::Connect)?;
    let result = request_with(
        endpoint,
        &endpoint.target(path),
        headers,
        body,
        proxy.as_ref(),
        None,
        |peer| connect_discovery(peer, &stop),
    );
    if result.is_err() {
        stop.clear_close();
    }
    result
}

fn request_via(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    stop: &Interrupt,
    proxy: Option<&Endpoint>,
) -> Result<Response, Failure> {
    request_with(endpoint, target, headers, body, proxy, None, |peer| {
        let socket = TcpStream::connect((peer.hostname(), peer.port))?;
        interruptible(socket, stop, Arc::new(ReadLimit::default()))
    })
}

fn request_with(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    proxy: Option<&Endpoint>,
    page_tls: Option<&TlsConnector>,
    connect: impl FnOnce(&Endpoint) -> io::Result<Box<dyn Wire>>,
) -> Result<Response, Failure> {
    let response = respond_with(endpoint, target, headers, body, proxy, page_tls, connect)?;
    match page_tls {
        None => unredirected(response),
        Some(_) => Ok(response),
    }
}

/// `response`, unless it sends the caller to another address.
fn unredirected(response: Response) -> Result<Response, Failure> {
    if (300..400).contains(&response.status) && response.status != 304 {
        return Err(Failure::Exchange(invalid(format!(
            "HTTP redirects are not supported (HTTP {})",
            response.status
        ))));
    }
    Ok(response)
}

fn respond_with(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    proxy: Option<&Endpoint>,
    page_tls: Option<&TlsConnector>,
    connect: impl FnOnce(&Endpoint) -> io::Result<Box<dyn Wire>>,
) -> Result<Response, Failure> {
    if !target.starts_with('/')
        || target.contains(['#', '\\'])
        || target
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(Failure::Exchange(invalid("invalid HTTP request target")));
    }

    let peer = proxy.unwrap_or(endpoint);
    let mut stream = connect(peer).map_err(Failure::Connect)?;
    if proxy.is_some_and(|proxy| proxy.scheme == Scheme::Https) {
        stream = tls(peer, stream).map_err(Failure::Exchange)?;
    }
    if endpoint.scheme == Scheme::Https {
        if proxy.is_some() {
            tunnel(&mut stream, endpoint, page_tls.is_some()).map_err(Failure::Exchange)?;
        }
        stream = if let Some(connector) = page_tls {
            tls_with(endpoint, stream, connector)
        } else {
            tls(endpoint, stream)
        }
        .map_err(Failure::Exchange)?;
    }

    let absolute;
    let target = if proxy.is_some() && endpoint.scheme == Scheme::Http {
        absolute = format!("http://{}{target}", endpoint.host_header());
        &absolute
    } else {
        target
    };
    exchange(stream, endpoint, target, headers, body, page_tls.is_some()).map_err(Failure::Exchange)
}

fn tls(endpoint: &Endpoint, stream: Box<dyn Wire>) -> io::Result<Box<dyn Wire>> {
    let connector =
        TlsConnector::new().map_err(|error| invalid(format!("TLS setup failed: {error}")))?;
    tls_with(endpoint, stream, &connector)
}

fn tls_with(
    endpoint: &Endpoint,
    stream: Box<dyn Wire>,
    connector: &TlsConnector,
) -> io::Result<Box<dyn Wire>> {
    let stream = connector
        .connect(endpoint.hostname(), stream)
        .map_err(|error| match error {
            HandshakeError::Failure(error) => invalid(format!("TLS handshake failed: {error}")),
            HandshakeError::WouldBlock(_) => io::ErrorKind::WouldBlock.into(),
        })?;
    Ok(Box::new(stream))
}

fn tunnel(stream: &mut dyn Wire, endpoint: &Endpoint, page: bool) -> io::Result<()> {
    let authority = endpoint.authority();
    write!(
        stream,
        "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n\r\n"
    )?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let (status, _) = response_head(&mut reader, page)?;
    if !(200..300).contains(&status) {
        return Err(invalid(format!("proxy refused CONNECT with HTTP {status}")));
    }
    // The origin's TLS handshake starts with our ClientHello.
    if !reader.buffer().is_empty() {
        return Err(invalid("unexpected data after proxy CONNECT response"));
    }
    Ok(())
}

/// Sends the request over the stream and reads the response head.
fn exchange(
    mut stream: Box<dyn Wire>,
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    page: bool,
) -> io::Result<Response> {
    let method = if body.is_some() { "POST" } else { "GET" };
    let mut head = format!("{method} {target} HTTP/1.1\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Host: {}\r\n", endpoint.host_header()));
    if let Some(body) = body {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    } else if page {
        head.push_str("Connection: keep-alive\r\n");
    } else {
        head.push_str("Connection: close\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    if let Some(body) = body {
        stream.write_all(body)?;
    }
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let (status, headers) = response_head(&mut reader, page)?;
    Ok(Response {
        status,
        headers,
        reader,
    })
}

const PAGE_POLL: Duration = Duration::from_millis(100);

/// Reuses the HTTP framing and proxy policy without allowing the transport to follow redirects.
pub fn page(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    tls: &TlsConnector,
    clock: &PageClock,
    var: impl Fn(&str) -> Option<String>,
) -> Result<Response, Failure> {
    let proxy = proxy_for(endpoint, var).map_err(Failure::Connect)?;
    request_with(
        endpoint,
        target,
        headers,
        None,
        proxy.as_ref(),
        Some(tls),
        |peer| page_wire(peer, clock),
    )
}

fn page_wire(peer: &Endpoint, clock: &PageClock) -> io::Result<Box<dyn Wire>> {
    let socket = clock.connect(peer)?;
    Ok(Box::new(PageSocket {
        sending: SendingSocket::new(&socket)?,
        socket: ReceivingSocket::new(socket)?,
        clock: clock.clone(),
    }))
}

/// A single deadline for a fetch and its redirects, and an idle timeout at each I/O operation.
#[derive(Clone)]
pub struct PageClock {
    pub silence: Duration,
    deadline: Instant,
    cancel: Cancel,
    timed_out: Arc<AtomicBool>,
}

impl PageClock {
    pub fn new(deadline: Instant, silence: Duration, cancel: Cancel) -> Self {
        Self {
            silence,
            deadline,
            cancel,
            timed_out: Arc::default(),
        }
    }

    pub fn idle_timeout(&self) -> bool {
        self.timed_out.load(Ordering::Relaxed)
    }

    fn check(&self, idle: Instant) -> io::Result<()> {
        if self.cancel.is_cancelled() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        let now = Instant::now();
        if now >= idle || now >= self.deadline {
            self.timed_out.store(true, Ordering::Relaxed);
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(())
    }

    fn connect(&self, endpoint: &Endpoint) -> io::Result<TcpStream> {
        let until = self.deadline.min(Instant::now() + self.silence);
        self.check(until)?;
        let hostname = endpoint.hostname().to_owned();
        let port = endpoint.port;
        let cancel = self.cancel.clone();
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new().spawn(move || {
            let connect = || {
                let mut error = io::Error::new(io::ErrorKind::NotFound, "no addresses found");
                for address in (hostname.as_str(), port).to_socket_addrs()? {
                    let remaining = until.saturating_duration_since(Instant::now());
                    if remaining.is_zero() || cancel.is_cancelled() {
                        break;
                    }
                    match TcpStream::connect_timeout(&address, remaining) {
                        Ok(socket) => return Ok(socket),
                        Err(why) => error = why,
                    }
                }
                Err(error)
            };
            let _ = send.send(connect());
        })?;
        loop {
            self.check(until)?;
            match receive.recv_timeout(PAGE_POLL) {
                Ok(result) => return result,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(io::ErrorKind::ConnectionAborted.into());
                }
            }
        }
    }

    /// Checks the clock before a step of a wait for received or sent bytes, and
    /// returns how long that step may last.
    pub(super) fn wait(&self, idle: Instant) -> io::Result<Duration> {
        self.check(idle)?;
        Ok(idle
            .min(self.deadline)
            .saturating_duration_since(Instant::now()))
    }
}

struct PageSocket {
    socket: ReceivingSocket,
    sending: SendingSocket,
    clock: PageClock,
}

impl Read for PageSocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let idle = Instant::now() + self.clock.silence;
        let clock = &self.clock;
        self.socket.read(buf, || clock.wait(idle))
    }
}

impl Write for PageSocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let idle = Instant::now() + self.clock.silence;
        let clock = &self.clock;
        self.sending
            .write(&self.socket.sending, buf, || clock.wait(idle))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.clock.check(Instant::now() + self.clock.silence)
    }
}

type Headers = Vec<(String, String)>;

const MAX_PAGE_HEAD: u64 = 64 * 1024;

fn response_head(reader: &mut impl BufRead, page: bool) -> io::Result<(u16, Headers)> {
    if page {
        read_head(&mut reader.take(MAX_PAGE_HEAD), true)
    } else {
        read_head(reader, false)
    }
}

fn read_head(reader: &mut impl BufRead, page: bool) -> io::Result<(u16, Headers)> {
    let status_line = read_line(reader, page)?;
    let mut parts = status_line.split_whitespace();
    let status = match (parts.next(), parts.next()) {
        (Some("HTTP/1.0" | "HTTP/1.1"), Some(code)) if code.len() == 3 => code.parse().ok(),
        _ => None,
    }
    .ok_or_else(|| invalid("invalid HTTP status line"))?;
    let mut headers = Vec::new();
    loop {
        let line = read_line(reader, page)?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    Ok((status, headers))
}

/// One line without its CRLF or LF; an error at the end of the stream.
fn read_line(reader: &mut impl BufRead, page: bool) -> io::Result<String> {
    let mut line = String::new();
    let read = if page {
        reader.take(MAX_PAGE_HEAD).read_line(&mut line)?
    } else {
        reader.read_line(&mut line)?
    };
    if read == 0 || (page && !line.ends_with('\n')) {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let end = line.trim_end_matches(['\r', '\n']).len();
    line.truncate(end);
    Ok(line)
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

/// A body sent with the chunked transfer coding, read as the bytes it carries.
struct Chunked<R> {
    inner: R,
    /// Bytes left in the current chunk.
    left: u64,
    done: bool,
    page: bool,
}

impl<R: BufRead> Read for Chunked<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let line = read_line(&mut self.inner, self.page)?;
            let size = line.split(';').next().unwrap_or("").trim();
            self.left = u64::from_str_radix(size, 16)
                .map_err(|_| invalid(format!("not a chunk size: {line:?}")))?;
            if self.left == 0 {
                // The last chunk; trailers, if any, end with an empty line.
                while !read_line(&mut self.inner, self.page)?.is_empty() {}
                self.done = true;
                return Ok(0);
            }
        }
        let wanted = buf
            .len()
            .min(usize::try_from(self.left).unwrap_or(usize::MAX));
        let read = self.inner.read(&mut buf[..wanted])?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= read as u64;
        if self.left == 0 {
            // Each chunk's data ends with CRLF.
            read_line(&mut self.inner, self.page)?;
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_urls_name_a_host_port_and_path() {
        let endpoint = Endpoint::parse("http://127.0.0.1:11434").unwrap();
        assert_eq!(endpoint.host_header(), "127.0.0.1:11434");
        assert_eq!(endpoint.target("/v1/messages"), "/v1/messages");

        let endpoint = Endpoint::parse("http://localhost/proxy/anthropic/").unwrap();
        assert_eq!(endpoint.host_header(), "localhost");
        assert_eq!(endpoint.port, 80);
        assert_eq!(
            endpoint.target("/v1/messages"),
            "/proxy/anthropic/v1/messages"
        );

        let endpoint = Endpoint::parse("http://[::1]:8080/").unwrap();
        assert_eq!(endpoint.host_header(), "[::1]:8080");
        let endpoint = Endpoint::parse("http://[::1]").unwrap();
        assert_eq!(endpoint.port, 80);

        let endpoint = Endpoint::parse("https://provider.example/api/").unwrap();
        assert_eq!(endpoint.port, 443);
        assert_eq!(endpoint.host_header(), "provider.example");
        assert_eq!(endpoint.target("/models"), "/api/models");

        for url in [
            "http://",
            "http://user@host",
            "http://host:port",
            "ftp://host",
        ] {
            assert_eq!(Endpoint::parse(url), None, "{url}");
        }
    }

    #[test]
    fn endpoints_carry_the_subscription_tls_choice_off_by_default() {
        let mut endpoint = Endpoint::parse("https://opencode.ai/inference/v1").unwrap();
        assert!(!endpoint.uses_subscription_tls());
        endpoint.use_subscription_tls();
        assert!(endpoint.uses_subscription_tls());
        assert_eq!(endpoint.host_header(), "opencode.ai");
        assert_eq!(
            endpoint.target("/chat/completions"),
            "/inference/v1/chat/completions"
        );
    }

    #[test]
    fn resolve_order_puts_ipv4_first_shuffled_within_each_family() {
        use std::net::SocketAddr;
        let v4a: SocketAddr = "104.18.10.66:443".parse().unwrap();
        let v4b: SocketAddr = "104.18.11.66:443".parse().unwrap();
        let v4c: SocketAddr = "104.18.12.66:443".parse().unwrap();
        let v6a: SocketAddr = "[2606:4700::6812:a42]:443".parse().unwrap();
        let v6b: SocketAddr = "[2606:4700::6812:b42]:443".parse().unwrap();
        let input = vec![v6a, v4a, v6b, v4b, v4a, v4c];
        for seed in [1u64, 42, 0xdead_beef, u64::MAX] {
            let ordered = resolve_order(input.clone(), seed);
            // Every IPv4 (deduplicated) before every IPv6, nothing lost or invented.
            assert_eq!(ordered.len(), 5, "{ordered:?}");
            assert!(
                ordered[..3].iter().all(|addr| addr.is_ipv4()),
                "{ordered:?}"
            );
            assert!(
                ordered[3..].iter().all(|addr| addr.is_ipv6()),
                "{ordered:?}"
            );
            let mut sorted = ordered.clone();
            sorted.sort();
            let mut expected = vec![v4a, v4b, v4c, v6a, v6b];
            expected.sort();
            assert_eq!(sorted, expected);
        }
        assert!(resolve_order(vec![], 7).is_empty());
        assert_eq!(resolve_order(vec![v6a], 7), vec![v6a]);
    }

    #[test]
    fn egress_candidates_put_direct_or_the_env_proxy_first() {
        let direct = egress_candidates(None, vec![], false, 7);
        assert_eq!(direct, vec![direct_egress()]);
        // NO_PROXY bypass ignores both the env proxy and the configured pool.
        assert_eq!(
            egress_candidates(
                Some("http://127.0.0.1:8080".into()),
                vec!["http://127.0.0.1:18090".into()],
                true,
                7,
            ),
            vec![direct_egress()]
        );
        let pooled = egress_candidates(
            None,
            vec![
                "http://127.0.0.1:18090".into(),
                "http://127.0.0.1:18091".into(),
            ],
            false,
            7,
        );
        assert_eq!(pooled[0], direct_egress());
        assert_eq!(pooled.len(), 3);
        let env_first = egress_candidates(
            Some("http://127.0.0.1:8080".into()),
            vec![
                "http://127.0.0.1:8080".into(),
                "http://127.0.0.1:18090".into(),
            ],
            false,
            7,
        );
        assert_eq!(
            env_first[0],
            Egress {
                key: "http://127.0.0.1:8080".into(),
                proxy: Some("http://127.0.0.1:8080".into()),
            }
        );
        assert_eq!(env_first.len(), 2);
    }

    #[test]
    fn live_egress_drops_retired_blocks_and_falls_back_to_the_first() {
        use std::collections::HashMap;
        use std::time::{Duration, Instant};
        let proxied = Egress {
            key: "http://127.0.0.1:18090".into(),
            proxy: Some("http://127.0.0.1:18090".into()),
        };
        let candidates = vec![direct_egress(), proxied.clone()];
        let now = Instant::now();
        let retired = HashMap::from([("direct".to_owned(), now + Duration::from_secs(3600))]);
        assert_eq!(live_egress(&candidates, &retired, now), vec![proxied]);
        let all_retired = HashMap::from([
            ("direct".to_owned(), now + Duration::from_secs(3600)),
            (
                "http://127.0.0.1:18090".to_owned(),
                now + Duration::from_secs(3600),
            ),
        ]);
        assert_eq!(
            live_egress(&candidates, &all_retired, now),
            vec![direct_egress()],
            "with every egress retired the first is tried anyway"
        );
        let expired = HashMap::from([("direct".to_owned(), now - Duration::from_secs(1))]);
        assert_eq!(live_egress(&candidates, &expired, now).len(), 2);
    }

    #[test]
    fn only_quota_and_gate_refusals_rotate_to_the_next_egress() {
        let quota =
            br#"{"error":{"type":"FreeUsageLimitError","message":"Free usage limit reached."}}"#;
        let gate = br#"{"error":{"type":"FreeTierError","message":"can only be used from within OpenCode"}}"#;
        let slow = br#"{"error":{"type":"rate_limit_error","message":"Slow down."}}"#;
        assert!(rotatable_refusal(429, quota));
        assert!(rotatable_refusal(403, gate));
        assert!(!rotatable_refusal(429, slow));
        assert!(!rotatable_refusal(403, quota));
        assert!(!rotatable_refusal(200, quota));
        assert!(!rotatable_refusal(429, b"not json"));
        let headers = vec![
            ("Retry-After".to_owned(), "3600".to_owned()),
            ("Content-Type".to_owned(), "application/json".to_owned()),
        ];
        assert_eq!(retry_after_secs(&headers), Some(3600));
        assert_eq!(
            retry_after_secs(&[("retry-after".into(), "soon".into())]),
            None
        );
        assert_eq!(retry_after_secs(&[]), None);
    }

    /// One direct refusal of the quota kind retires that egress and the same
    /// request is answered through the next egress (the configured proxy).
    #[test]
    fn wreq_rotation_retires_a_quota_refusal_and_answers_through_the_next_egress() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;
        use std::thread;
        fn read_body(reader: &mut BufReader<std::net::TcpStream>) -> usize {
            let mut length = None;
            let mut chunked = false;
            loop {
                let mut line = String::new();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                let line = line.trim_end();
                if line.is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':') {
                    if name.eq_ignore_ascii_case("Content-Length") {
                        length = value.trim().parse().ok();
                    } else if name.eq_ignore_ascii_case("Transfer-Encoding") {
                        chunked = value.to_ascii_lowercase().contains("chunked");
                    }
                }
            }
            if chunked {
                loop {
                    let mut size = String::new();
                    assert_ne!(reader.read_line(&mut size).unwrap(), 0);
                    let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
                    if size == 0 {
                        let mut trailer = String::new();
                        let _ = reader.read_line(&mut trailer);
                        return 1;
                    }
                    let mut buf = vec![0u8; size + 2];
                    reader.read_exact(&mut buf).unwrap();
                }
            }
            match length {
                Some(0) | None => 0,
                Some(count) => {
                    let mut buf = vec![0u8; count];
                    reader.read_exact(&mut buf).unwrap();
                    count
                }
            }
        }
        fn serve_once(response: String) -> (u16, thread::JoinHandle<usize>) {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let worker = thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                let mut reader = BufReader::new(socket);
                let count = read_body(&mut reader);
                reader.get_mut().write_all(response.as_bytes()).unwrap();
                count
            });
            (port, worker)
        }
        let quota =
            r#"{"error":{"type":"FreeUsageLimitError","message":"Free usage limit reached."}}"#;
        let (direct_port, direct_server) = serve_once(format!(
            "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nRetry-After: 3600\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{quota}",
            quota.len()
        ));
        let stream = "data: {\"ok\":true}\n\n";
        let (proxy_port, proxy_server) = serve_once(format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{stream}",
            stream.len()
        ));
        let mut endpoint = Endpoint::parse(&format!("http://127.0.0.1:{direct_port}")).unwrap();
        endpoint.use_subscription_tls();
        let proxy_url = format!("http://127.0.0.1:{proxy_port}");
        let candidates = vec![
            direct_egress(),
            Egress {
                key: proxy_url.clone(),
                proxy: Some(proxy_url),
            },
        ];
        let response = wreq_post_with(
            &endpoint,
            "/v1/chat/completions",
            &[
                ("Content-Type", "application/json"),
                ("Authorization", "Bearer public"),
            ],
            br#"{"model":"big-pickle","stream":true}"#,
            candidates,
            Vec::new(),
        )
        .unwrap();
        assert_eq!(response.status, 200);
        let mut body = String::new();
        response.body().read_to_string(&mut body).unwrap();
        assert!(body.contains("\"ok\":true"), "{body}");
        assert!(direct_server.join().unwrap() > 0);
        assert!(proxy_server.join().unwrap() > 0);
        // The refused direct egress stays retired for later requests, until the
        // test clears it so parallel tests in this process are unaffected.
        let retired_direct = egress_retired_until("direct").is_some();
        clear_egress_retirement("direct");
        assert!(retired_direct);
    }

    #[test]
    fn proxy_selection_uses_the_destination_scheme_and_no_proxy() {
        let http = Endpoint::parse("http://localhost:11434").unwrap();
        let https = Endpoint::parse("https://api.provider.example").unwrap();
        let var = |name: &str| match name {
            "HTTP_PROXY" => Some("127.0.0.1:8080".into()),
            "HTTPS_PROXY" => Some("https://127.0.0.1:8443/".into()),
            _ => None,
        };

        assert_eq!(
            proxy_for(&http, var).unwrap(),
            Endpoint::parse("http://127.0.0.1:8080")
        );
        assert_eq!(
            proxy_for(&https, var).unwrap(),
            Endpoint::parse("https://127.0.0.1:8443")
        );
        assert_eq!(
            proxy_for(&http, |name| {
                if name == "NO_PROXY" {
                    Some("other.example, localhost:11434".into())
                } else {
                    var(name)
                }
            })
            .unwrap(),
            None
        );
        let failure =
            proxy_for(&https, |_| Some("http://name:secret@localhost".into())).unwrap_err();
        assert_eq!(failure.to_string(), "invalid HTTPS_PROXY proxy URL");
    }

    #[test]
    fn no_proxy_entries_match_domains_addresses_and_optional_ports() {
        for (url, entries, bypass) in [
            ("https://api.example.com", ".EXAMPLE.COM", true),
            ("https://api.example.com", "*.example.com:443", true),
            ("https://api.example.com:8443", "example.com:443", false),
            ("https://notexample.com", "example.com", false),
            ("https://example.com.", "example.com", true),
            ("https://example.com", "*", true),
            ("http://127.0.0.1:9", "127.0.0.1:9", true),
            ("http://127.0.0.1:9", "127.0.0.0/8", true),
            ("http://127.0.0.1:9", "127.0.0.0/33", false),
            ("http://[::1]:9", "::1", true),
            ("http://[::1]:9", "[::1]:80", false),
            ("http://[::1]:9", "[::1]:9", true),
            ("http://[2001:db8::1]", "2001:db8::/32", true),
        ] {
            let endpoint = Endpoint::parse(url).unwrap();
            assert_eq!(endpoint.bypasses_proxy(entries), bypass, "{url}, {entries}");
        }
    }

    const TEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

    fn listener() -> (std::net::TcpListener, Endpoint) {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let endpoint =
            Endpoint::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        (listener, endpoint)
    }

    fn accept(listener: &std::net::TcpListener) -> TcpStream {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(TEST_TIMEOUT)).unwrap();
        stream.set_write_timeout(Some(TEST_TIMEOUT)).unwrap();
        stream
    }

    fn request_head(reader: &mut impl BufRead) -> String {
        let mut head = String::new();
        loop {
            assert_ne!(reader.read_line(&mut head).unwrap(), 0);
            if head.ends_with("\r\n\r\n") {
                return head;
            }
        }
    }

    #[test]
    fn discovery_waits_across_receive_polls_when_not_cancelled() {
        let (listener, endpoint) = listener();
        let peer = std::thread::spawn(move || {
            let mut reader = BufReader::new(accept(&listener));
            request_head(&mut reader);
            reader
                .get_mut()
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{")
                .unwrap();
            std::thread::sleep(Duration::from_millis(400));
            reader.get_mut().write_all(b"}").unwrap();
        });

        let response = discovery(&endpoint, "/models", &[], None, None).unwrap();
        let mut body = String::new();
        response.body().read_to_string(&mut body).unwrap();
        assert_eq!(body, "{}");
        peer.join().unwrap();
    }

    #[test]
    fn model_listing_uses_get_and_reads_the_loopback_reply() {
        let (listener, mut endpoint) = listener();
        endpoint.path = "/v1".into();
        let peer = std::thread::spawn(move || {
            let mut reader = BufReader::new(accept(&listener));
            let head = request_head(&mut reader);
            assert!(head.starts_with("GET /v1/models?free=true HTTP/1.1\r\n"));
            assert!(head.contains("\r\nAuthorization: Bearer example\r\n"));
            assert!(!head.contains("Content-Length"));
            reader
                .get_mut()
                .write_all(
                    b"HTTP/1.1 200 OK\r\nX-Request-Id: listing\r\nContent-Length: 2\r\n\r\n{}",
                )
                .unwrap();
        });

        let response = request_via(
            &endpoint,
            &endpoint.target("/models?free=true"),
            &[("Authorization", "Bearer example")],
            None,
            &Interrupt::default(),
            None,
        )
        .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.header("x-request-id"), Some("listing"));
        let mut body = String::new();
        response.body().read_to_string(&mut body).unwrap();
        assert_eq!(body, "{}");
        peer.join().unwrap();
    }

    #[test]
    fn http_proxy_receives_an_absolute_target_and_redirects_are_rejected() {
        let (listener, proxy) = listener();
        let endpoint = Endpoint::parse("http://provider.test:8081/api").unwrap();
        let peer = std::thread::spawn(move || {
            let mut reader = BufReader::new(accept(&listener));
            assert_eq!(
                request_head(&mut reader),
                "POST http://provider.test:8081/api/messages HTTP/1.1\r\nHost: provider.test:8081\r\nContent-Length: 2\r\n\r\n"
            );
            let mut body = [0; 2];
            reader.read_exact(&mut body).unwrap();
            assert_eq!(&body, b"{}");
            reader.get_mut().write_all(
                b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /again\r\nContent-Length: 0\r\n\r\n",
            ).unwrap();
        });

        let response = request_via(
            &endpoint,
            &endpoint.target("/messages"),
            &[],
            Some(b"{}"),
            &Interrupt::default(),
            Some(&proxy),
        );
        match response {
            Err(Failure::Exchange(error)) if error.kind() == io::ErrorKind::InvalidData => {
                assert!(error.to_string().contains("307"), "{error}");
            }
            Err(failure) => panic!("{failure:?}"),
            Ok(response) => panic!("HTTP {} {:?}", response.status, response.headers),
        }
        peer.join().unwrap();
    }

    const INTERRUPT_GUARD: Duration = Duration::from_secs(30);

    /// Long enough for a client to be waiting for a reply that does not come.
    const SILENCE: Duration = Duration::from_millis(300);

    fn interrupt_read(
        client: std::thread::JoinHandle<()>,
        stop: Interrupt,
        done: std::sync::mpsc::Receiver<()>,
    ) {
        // The peer stays silent after the ClientHello or the first body byte:
        // the client's only remaining I/O is waiting for the reply.
        std::thread::sleep(SILENCE);
        assert!(!client.is_finished());
        stop.set();
        done.recv_timeout(TEST_TIMEOUT)
            .expect("the interrupt did not end the waiting read");
        client.join().unwrap();
    }

    #[test]
    fn closing_the_socket_interrupts_tls_after_proxy_connect() {
        interrupt_tls(true);
    }

    #[test]
    fn closing_the_socket_interrupts_direct_tls() {
        interrupt_tls(false);
    }

    fn interrupt_tls(via_proxy: bool) {
        let (listener, mut address) = listener();
        let stop = Interrupt::default();
        let request = stop.clone();
        let (finished, done) = std::sync::mpsc::channel();
        let client = std::thread::spawn(move || {
            let (endpoint, proxy) = if via_proxy {
                (
                    Endpoint::parse("https://provider.test/api").unwrap(),
                    Some(address),
                )
            } else {
                address.scheme = Scheme::Https;
                (address, None)
            };
            let response = request_via(
                &endpoint,
                &endpoint.target("/messages"),
                &[("Authorization", "Bearer example")],
                Some(b"{}"),
                &request,
                proxy.as_ref(),
            );
            assert!(matches!(response, Err(Failure::Exchange(_))));
            assert!(request.is_set());
            finished.send(()).unwrap();
        });

        let mut peer = BufReader::new(accept(&listener));
        peer.get_mut()
            .set_read_timeout(Some(INTERRUPT_GUARD))
            .unwrap();
        if via_proxy {
            assert_eq!(
                request_head(&mut peer),
                "CONNECT provider.test:443 HTTP/1.1\r\nHost: provider.test:443\r\n\r\n"
            );
            peer.get_mut()
                .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                .unwrap();
        }
        let mut record = [0; 5];
        peer.read_exact(&mut record).unwrap();
        assert_eq!(record[0], 0x16); // Handshake
        let mut hello = vec![0; u16::from_be_bytes([record[3], record[4]]) as usize];
        peer.read_exact(&mut hello).unwrap();
        assert_eq!(hello[0], 1); // ClientHello
        interrupt_read(client, stop, done);
    }

    #[test]
    fn closing_the_socket_interrupts_a_streaming_reply() {
        let (listener, endpoint) = listener();
        let stop = Interrupt::default();
        let request = stop.clone();
        let (started, reading) = std::sync::mpsc::channel();
        let (finished, done) = std::sync::mpsc::channel();
        let client = std::thread::spawn(move || {
            let response = post(&endpoint, "/messages", &[], b"", &request).unwrap();
            let mut body = response.body();
            let mut byte = [0];
            body.read_exact(&mut byte).unwrap();
            assert_eq!(byte, [b'{']);
            started.send(()).unwrap();
            assert!(body.read_exact(&mut byte).is_err());
            assert!(request.is_set());
            finished.send(()).unwrap();
        });

        let mut peer = BufReader::new(accept(&listener));
        request_head(&mut peer);
        peer.get_mut()
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{")
            .unwrap();
        reading.recv_timeout(INTERRUPT_GUARD).unwrap();
        interrupt_read(client, stop, done);
    }

    /// Each connection's receiving socket descriptor, by its local address.
    static RECEIVING: std::sync::Mutex<Vec<(std::net::SocketAddr, u64)>> =
        std::sync::Mutex::new(Vec::new());

    pub(super) fn note_receiving(socket: &TcpStream) {
        #[cfg(windows)]
        let raw = std::os::windows::io::AsRawSocket::as_raw_socket(socket);
        #[cfg(unix)]
        let raw = std::os::fd::AsRawFd::as_raw_fd(socket) as u64;
        if let Ok(address) = socket.local_addr() {
            RECEIVING.lock().unwrap().push((address, raw));
        }
    }

    /// The receive timeout of the socket that receives for the client at `client`.
    fn receive_timeout(client: std::net::SocketAddr) -> Option<Duration> {
        let raw = RECEIVING
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(address, _)| *address == client)
            .expect("the connection's receiving socket")
            .1;
        // SAFETY: the client keeps the socket open while it waits for the reply,
        // and ManuallyDrop leaves it open.
        #[cfg(windows)]
        let socket = unsafe { std::os::windows::io::FromRawSocket::from_raw_socket(raw) };
        #[cfg(unix)]
        let socket = unsafe { std::os::fd::FromRawFd::from_raw_fd(raw as i32) };
        let socket: std::mem::ManuallyDrop<TcpStream> = std::mem::ManuallyDrop::new(socket);
        socket.read_timeout().unwrap()
    }

    /// Answers the client's one request after a silence, during which its socket
    /// must receive with no receive timeout. A Winsock receive that times out
    /// leaves the connection in an indeterminate state, and a later receive on it
    /// failed with os error 997 (dogfood finding 2026-12-22).
    fn answer_after_silence(listener: std::net::TcpListener, client: std::thread::JoinHandle<()>) {
        let mut peer = BufReader::new(accept(&listener));
        let address = peer.get_ref().peer_addr().unwrap();
        request_head(&mut peer);
        std::thread::sleep(SILENCE);
        assert!(!client.is_finished());
        assert_eq!(
            receive_timeout(address),
            None,
            "the reply was awaited under a receive timeout"
        );
        peer.get_mut()
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
            .unwrap();
        client.join().unwrap();
    }

    fn text(mut body: Box<dyn BufRead>) -> String {
        let mut text = String::new();
        body.read_to_string(&mut text).unwrap();
        text
    }

    #[test]
    fn a_provider_post_waits_for_a_silent_reply_without_a_receive_timeout() {
        let (listener, endpoint) = listener();
        let client = std::thread::spawn(move || {
            let response = post(&endpoint, "/messages", &[], b"", &Interrupt::default()).unwrap();
            assert_eq!(text(response.body()), "{}");
        });
        answer_after_silence(listener, client);
    }

    #[test]
    fn a_streamed_post_waits_for_a_silent_reply_without_a_receive_timeout() {
        let (listener, endpoint) = listener();
        let client = std::thread::spawn(move || {
            let limit = Arc::new(ReadLimit::default());
            let stop = Interrupt::default();
            let idle = Duration::from_secs(30);
            let response = post_stream(&endpoint, "/responses", &[], b"", &stop, idle, &limit);
            assert_eq!(text(response.unwrap().body()), "{}");
            assert!(!limit.expired());
        });
        answer_after_silence(listener, client);
    }

    /// A streamed post under a head deadline gives up when no response head arrives in time,
    /// and says the wait ran out (dogfood finding 26).
    #[test]
    fn a_streamed_post_gives_up_on_a_response_head_that_does_not_come() {
        let (listener, endpoint) = listener();
        let (done, finished) = std::sync::mpsc::channel();
        let client = std::thread::spawn(move || {
            let limit = Arc::new(ReadLimit::head_within(SILENCE));
            let stop = Interrupt::default();
            let idle = Duration::from_secs(30);
            let started = Instant::now();
            let response = post_stream(&endpoint, "/messages", &[], b"{}", &stop, idle, &limit);
            let waited = started.elapsed();
            assert!(matches!(response, Err(Failure::Exchange(_))));
            assert!(limit.expired());
            assert!(waited >= SILENCE, "gave up after {waited:?}");
            done.send(()).unwrap();
        });
        let mut peer = BufReader::new(accept(&listener));
        request_head(&mut peer);
        finished
            .recv_timeout(INTERRUPT_GUARD)
            .expect("the client gave up on the response head");
        client.join().unwrap();
    }

    #[test]
    fn discovery_waits_for_a_silent_reply_without_a_receive_timeout() {
        let (listener, endpoint) = listener();
        let client = std::thread::spawn(move || {
            let response = discovery(&endpoint, "/models", &[], None, None).unwrap();
            assert_eq!(text(response.body()), "{}");
        });
        answer_after_silence(listener, client);
    }

    #[test]
    fn a_page_waits_for_a_silent_reply_without_a_receive_timeout() {
        let (listener, endpoint) = listener();
        let client = std::thread::spawn(move || {
            let limit = Duration::from_secs(30);
            let clock = PageClock::new(Instant::now() + limit, limit, Cancel::default());
            let tls = TlsConnector::new().unwrap();
            let response = page(&endpoint, "/", &[], &tls, &clock, |_| None).unwrap();
            assert_eq!(text(response.page_body()), "{}");
        });
        answer_after_silence(listener, client);
    }

    #[test]
    fn a_timed_request_waits_for_a_silent_reply_without_a_receive_timeout() {
        let (listener, endpoint) = listener();
        let client = std::thread::spawn(move || {
            let limit = Duration::from_secs(30);
            let response = request_with_timeout(&endpoint, "/token", &[], None, limit, None);
            assert_eq!(text(response.unwrap().body()), "{}");
        });
        answer_after_silence(listener, client);
    }

    #[test]
    fn a_persistent_connection_waits_for_a_silent_reply_without_a_receive_timeout() {
        let (listener, endpoint) = listener();
        let client = std::thread::spawn(move || {
            let limit = Duration::from_secs(30);
            let clock = PageClock::new(Instant::now() + limit, limit, Cancel::default());
            let mut connection = Persistent::connect(&endpoint, &clock).unwrap();
            let head = format!(
                "GET /mcp HTTP/1.1\r\nHost: {}\r\n\r\n",
                endpoint.host_header()
            );
            let (status, _) = connection.request(head.as_bytes(), clock).unwrap();
            assert_eq!(status, 200);
            assert_eq!(connection.finish(Some(2), false, 2).unwrap(), b"{}");
        });
        answer_after_silence(listener, client);
    }

    /// Bigger than the socket buffers of both ends together.
    const LARGE: usize = 8 * 1024 * 1024;

    /// A deadline or an interruption ends a blocked send within this time.
    const ENDS_WITHIN: Duration = Duration::from_secs(1);

    type Open = fn(&Endpoint, &PageClock) -> Box<dyn Wire>;

    fn persistent_wire(endpoint: &Endpoint, clock: &PageClock) -> Box<dyn Wire> {
        let connection = Persistent::connect(endpoint, clock).unwrap();
        connection.reader.into_inner()
    }

    fn web_page_wire(endpoint: &Endpoint, clock: &PageClock) -> Box<dyn Wire> {
        page_wire(endpoint, clock).unwrap()
    }

    /// Bytes that repeat nowhere, so that a lost, repeated or moved part shows.
    fn numbered(len: usize) -> Vec<u8> {
        (0..len as u32 / 4).flat_map(u32::to_le_bytes).collect()
    }

    /// Sends in the pieces TLS makes: Winsock takes a single send of any size
    /// into an empty buffer. A failure comes with the time its piece began.
    fn send_in_records(wire: &mut dyn Wire, body: &[u8]) -> Result<(), (io::Error, Instant)> {
        for record in body.chunks(16 * 1024) {
            let began = Instant::now();
            wire.write_all(record).map_err(|error| (error, began))?;
        }
        wire.flush().map_err(|error| (error, Instant::now()))
    }

    /// A listener whose connections hold little that their peer has not read.
    fn narrow_listener() -> (std::net::TcpListener, Endpoint) {
        let (listener, endpoint) = listener();
        socket2::SockRef::from(&listener)
            .set_recv_buffer_size(64 * 1024)
            .unwrap();
        (listener, endpoint)
    }

    /// Reads to the end of the connection, with a pause after each 256 KiB.
    /// Returns the bytes, and an error where the connection did not end.
    fn read_slowly(mut stream: TcpStream, pause: Duration) -> (Vec<u8>, io::Result<()>) {
        let mut received = Vec::new();
        loop {
            let before = received.len();
            match Read::by_ref(&mut stream)
                .take(256 * 1024)
                .read_to_end(&mut received)
            {
                Ok(_) if received.len() - before < 256 * 1024 => return (received, Ok(())),
                Ok(_) => std::thread::sleep(pause),
                Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {
                    return (received, Ok(()));
                }
                Err(error) => return (received, Err(error)),
            }
        }
    }

    /// The peer waits for `first`, then reads with a `pause` between its steps.
    /// It must receive all that was sent, once and in order.
    fn a_large_send_arrives_whole(open: Open, silence: Duration, first: Duration, pause: Duration) {
        let (listener, endpoint) = narrow_listener();
        let peer = std::thread::spawn(move || {
            let stream = accept(&listener);
            std::thread::sleep(first);
            read_slowly(stream, pause)
        });
        let deadline = Instant::now() + Duration::from_secs(60);
        let clock = PageClock::new(deadline, silence, Cancel::default());
        let body = numbered(LARGE);
        let mut wire = open(&endpoint, &clock);
        let sent = send_in_records(&mut *wire, &body);
        drop(wire);
        let (received, ended) = peer.join().unwrap();
        assert!(sent.is_ok(), "{sent:?}");
        assert!(ended.is_ok(), "{ended:?}");
        assert_eq!(received.len(), body.len());
        assert!(received == body, "the body arrived damaged");
    }

    struct GivenUp {
        error: io::ErrorKind,
        /// When the piece that did not go out began.
        blocked: Instant,
        ended: Instant,
    }

    /// Sends to a peer that does not read until the send has failed. The peer
    /// then receives an undamaged first part of what was sent, and the end of
    /// the connection, which the client still holds. `opened` runs once there is
    /// a connection.
    fn a_blocked_send_fails(open: Open, clock: &PageClock, opened: impl FnOnce()) -> GivenUp {
        let (listener, endpoint) = narrow_listener();
        let (failed, reading) = std::sync::mpsc::channel();
        let peer = std::thread::spawn(move || {
            let stream = accept(&listener);
            reading.recv().unwrap();
            read_slowly(stream, Duration::ZERO)
        });
        let body = numbered(LARGE);
        let mut wire = open(&endpoint, clock);
        opened();
        let (error, blocked) = send_in_records(&mut *wire, &body).unwrap_err();
        let given_up = GivenUp {
            error: error.kind(),
            blocked,
            ended: Instant::now(),
        };
        let again = wire.write_all(b"again");
        failed.send(()).unwrap();
        let (received, ended) = peer.join().unwrap();
        assert!(
            again.is_err(),
            "the connection was used after a failed send"
        );
        assert!(
            body.starts_with(&received),
            "a part of the body was sent again"
        );
        assert!(received.len() < body.len());
        assert!(ended.is_ok(), "the connection stayed open: {ended:?}");
        given_up
    }

    fn a_slow_peer_receives_a_large_send_whole(open: Open) {
        // The whole send takes longer than the silence limit, no part of it does.
        let silence = Duration::from_secs(3);
        a_large_send_arrives_whole(open, silence, Duration::ZERO, Duration::from_millis(150));
    }

    fn a_pause_below_the_silence_limit_does_not_end_a_send(open: Open) {
        let silence = Duration::from_secs(4);
        a_large_send_arrives_whole(open, silence, Duration::from_secs(1), Duration::ZERO);
    }

    /// `run` returns how long after its limit a send ended. A busy computer can
    /// hold up one run, so only a send that ends late three times in a row fails.
    fn ends_in_time(run: impl Fn() -> Duration) {
        let mut late = Vec::new();
        while late.len() < 3 {
            let after = run();
            if after < ENDS_WITHIN {
                return;
            }
            late.push(after);
        }
        panic!("the send ended late each time: {late:?}");
    }

    fn a_deadline_ends_a_blocked_send(open: Open) {
        ends_in_time(|| {
            // The deadline holds for the connect too, which is slow on a busy computer.
            let deadline = Instant::now() + Duration::from_secs(3);
            let clock = PageClock::new(deadline, Duration::from_secs(30), Cancel::default());
            let given_up = a_blocked_send_fails(open, &clock, || {});
            assert_eq!(given_up.error, io::ErrorKind::TimedOut);
            assert!(clock.idle_timeout());
            assert!(given_up.ended >= deadline);
            given_up.ended.duration_since(deadline)
        });
    }

    fn the_silence_limit_ends_a_blocked_send(open: Open) {
        ends_in_time(|| {
            // The silence limit holds for the connect too, as the deadline does.
            let silence = Duration::from_secs(2);
            let deadline = Instant::now() + Duration::from_secs(60);
            let clock = PageClock::new(deadline, silence, Cancel::default());
            let given_up = a_blocked_send_fails(open, &clock, || {});
            let waited = given_up.ended.duration_since(given_up.blocked);
            assert_eq!(given_up.error, io::ErrorKind::TimedOut);
            assert!(clock.idle_timeout());
            assert!(waited >= silence, "{waited:?}");
            waited - silence
        });
    }

    fn an_interruption_ends_a_blocked_send(open: Open) {
        ends_in_time(|| {
            let cancel = Cancel::default();
            let limit = Duration::from_secs(30);
            let clock = PageClock::new(Instant::now() + limit, limit, cancel.clone());
            let mut stopper = None;
            let given_up = a_blocked_send_fails(open, &clock, || {
                stopper = Some(std::thread::spawn(move || {
                    std::thread::sleep(SILENCE);
                    let stopped = Instant::now();
                    cancel.cancel();
                    stopped
                }));
            });
            let stopped = stopper.unwrap().join().unwrap();
            assert_eq!(given_up.error, io::ErrorKind::ConnectionAborted);
            assert!(!clock.idle_timeout());
            given_up.ended.duration_since(stopped)
        });
    }

    /// The peer neither reads nor closes, so only the client can end the send.
    #[test]
    fn a_send_that_is_given_up_leaves_no_thread_blocked() {
        let (listener, _) = narrow_listener();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let _peer = accept(&listener);
        let mut sending = SendingSocket::new(&client).unwrap();
        let until = Instant::now() + SILENCE;
        let part = vec![0; SEND_PART];
        while sending
            .write(&client, &part, || {
                if Instant::now() >= until {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                Ok(Duration::MAX)
            })
            .is_ok()
        {}
        // The thread drops its side of the channel when it ends.
        let ended = Instant::now() + TEST_TIMEOUT;
        let sent = sending.sent.get_mut().unwrap();
        loop {
            match sent.recv_timeout(ended.saturating_duration_since(Instant::now())) {
                Ok(_) => {}
                Err(error) => {
                    assert_eq!(error, std::sync::mpsc::RecvTimeoutError::Disconnected);
                    break;
                }
            }
        }
    }

    /// The same sends on the connection to an MCP server and to a web page.
    macro_rules! sends {
        ($socket:ident, $open:expr, $($test:ident),+ $(,)?) => {
            mod $socket {
                $(
                    #[test]
                    fn $test() {
                        super::$test($open);
                    }
                )+
            }
        };
    }
    sends!(
        persistent_sends,
        super::persistent_wire,
        a_slow_peer_receives_a_large_send_whole,
        a_pause_below_the_silence_limit_does_not_end_a_send,
        a_deadline_ends_a_blocked_send,
        the_silence_limit_ends_a_blocked_send,
        an_interruption_ends_a_blocked_send,
    );
    sends!(
        page_sends,
        super::web_page_wire,
        a_slow_peer_receives_a_large_send_whole,
        a_pause_below_the_silence_limit_does_not_end_a_send,
        a_deadline_ends_a_blocked_send,
        the_silence_limit_ends_a_blocked_send,
        an_interruption_ends_a_blocked_send,
    );

    #[test]
    fn a_reset_right_after_the_reply_head_still_delivers_the_head() {
        let (listener, endpoint) = listener();
        let peer = std::thread::spawn(move || {
            let mut reader = BufReader::new(accept(&listener));
            request_head(&mut reader);
            std::thread::sleep(SILENCE);
            let mut socket = reader.into_inner();
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n")
                .unwrap();
            // Closing with a zero linger resets the connection.
            socket2::SockRef::from(&socket)
                .set_linger(Some(Duration::ZERO))
                .unwrap();
        });
        let response = post(&endpoint, "/messages", &[], b"", &Interrupt::default()).unwrap();
        assert_eq!(response.status, 200);
        assert!(response.body().read_to_end(&mut Vec::new()).is_err());
        peer.join().unwrap();
    }

    #[test]
    fn https_requires_a_trusted_server_certificate() {
        // An isolated localhost identity generated for this test.
        const CERT: &[u8] = b"-----BEGIN CERTIFICATE-----
MIIC1TCCAb2gAwIBAgIIJkUSU0NamEUwDQYJKoZIhvcNAQELBQAwFDESMBAGA1UE
AxMJbG9jYWxob3N0MCAXDTIwMDEwMTAwMDAwMFoYDzIxMjAwMTAxMDAwMDAwWjAU
MRIwEAYDVQQDEwlsb2NhbGhvc3QwggEiMA0GCSqGSIb3DQEBAQUAA4IBDwAwggEK
AoIBAQDPI9jCI2254GLib3GaLD+GhoDUBr1qLgjL421Rfgt49cVvyPceRv7X7WpU
0EZEGgo62lITfsCWvnxYCcRBCpsFPG5gYObN82cqgc93B6MB6LeDkGEKwY6CsFyU
/CMmD452sDOAIgXNt7pV48nKi3RbrbhDtOk7cqV8aQHGvPVORWd25ZSoT152NX4n
CMIRMQcpUNVrrK9Ms0sVLeAsdxRnxaauDBYKiWKhpo155BzSWyDw/Mia9H6DZf9o
l9SswLyhAb9sxjgZwESHFNMzIl82tkmIsJwwU5+iwk5Kul5e5zhip2ikp1IhaJhJ
OCs7r6TXPpevC5h5yrDkLMnHTvRZAgMBAAGjKTAnMBQGA1UdEQQNMAuCCWxvY2Fs
aG9zdDAPBgNVHRMBAf8EBTADAQH/MA0GCSqGSIb3DQEBCwUAA4IBAQDO7KBJBRoS
jTIHyjjiFIQ6/7ht++pbucDbH8Lk+oRvUq9Bwoxd2OA+jCFAGMYyCTSjslF82BAt
PEUzuhstzqTBi9ASOKFvwzSsgELJs95lNXx4rpKJjF3cxrnQRmBE+olLeZ/MwIQZ
jEUaan1nt5Q7vZ9yNPTCXLbFg++/fS899tR/QFmnSEcSSGA46fBs1XP++FMBttfW
QPitX19Y9RPkYFI9nSGP0amuyysjAVzAezACV7q+jyFuSYZJXJ68H5+O7bGZce0t
ylEixUj21Ucd3kOOQ88uB55wq0TBcen3cFEKh9mwvlll3tdAchT+AmsoKxebyeR3
StmP1//pAHLe
-----END CERTIFICATE-----";
        const KEY: &[u8] = b"-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQDPI9jCI2254GLi
b3GaLD+GhoDUBr1qLgjL421Rfgt49cVvyPceRv7X7WpU0EZEGgo62lITfsCWvnxY
CcRBCpsFPG5gYObN82cqgc93B6MB6LeDkGEKwY6CsFyU/CMmD452sDOAIgXNt7pV
48nKi3RbrbhDtOk7cqV8aQHGvPVORWd25ZSoT152NX4nCMIRMQcpUNVrrK9Ms0sV
LeAsdxRnxaauDBYKiWKhpo155BzSWyDw/Mia9H6DZf9ol9SswLyhAb9sxjgZwESH
FNMzIl82tkmIsJwwU5+iwk5Kul5e5zhip2ikp1IhaJhJOCs7r6TXPpevC5h5yrDk
LMnHTvRZAgMBAAECggEAZKxbcR+e+LQh20OmxvOyfENq4aHU9YIiLFYAj5bfJI7u
woG9+S0wNungwA/p1reBOVFaircUCy/RZ0h35dStu0G/s3/lLTubbIFiv8sqYock
igDl6UBhbwsgNBjHTHxLFUxV+3SNtYoSOiRXsuVMTDKGWAHZSVdTLsAqaNj1sHAT
GR/6pORSLMFa3yyRjOZn9d5Xa7OG5cmKGnbVKo5k5HCfG4vYLbXyveFRVbLAHbz5
0y/EkIrYnUdNyxT+G2ZGVPlaC2qzUGHWKI7htLcVqpxEdMpxji265HoTutI5u05D
MLkUqvyVh4/ayL1gl6Y5T29BPhGaONl4tp6UH6BZMQKBgQDjTGaicjQzjOlDl1oZ
W6UuRPVVG0yTVMyEIKTuef5wujZrKDGy++od1Va5/4Op+mRLo5Ko9vfkznv16oOD
S2WimEZ67k6L+HnQElsSSrd7jox9rpCHuu4//2ftEmfzc3PZr7vq03W/Pny44zht
O/7UV2+ORZHseFIlkSuvrJx3uwKBgQDpS88w7StIF/s/zBgZ1B66SMV8LrllvTHH
623o+UQlHjJDG82P0+bLwnlN4EFYo3TkSEpEKLOEZCAN6OtRmijW4axj/llVj5mq
3UwDCn0hbtvX3f3ziIe7X2pCck1uH055rgf2ysk3CVPzhMvPtFf6257v19nbwk0Z
SsepkO+w+wKBgG1Kly8U6rS+1IqDg/cdcddFoRFDBxbwd0YwzB0+23EomHH96ae+
KVwe8IyOp6hblU4pYKON3LRP9JrSIFpJLp13yqvhWjNDTo8VxGSPOJpYeIUWIrig
0V5EWJxNdV5B7TqGnTzUYJGMYjwkRUWAy48eW611Fi01zYnyu6bEwJdxAoGAbLVA
hGHfSyaxkpa9nDt1XgRO0YDMLxYrviZ7/pU4JbueXBr2fFCXONcTwy/+AxmXfFAb
GwuEKuqk7RZdoJae9RIPTEDWy8GwLygTJU+b4xpPIpV0oig6Zxsc3n14ixnXbWek
mmD/xb94+P4mIlC8tk3kD4qbH4W4e1KXGvJIXkUCgYEAt7mPtYAThLE1kqq3lWDr
HMnXpgp7OGjY190XUkpK2hMee4eiSfYamkzMTDI/gxd4jAUpwfbuG2nhBtGfDS0t
kLdILTrbBraKApYRvuavvLs/zqJb2XEN/WyS+eLMHKGyf8XoBcTddKdJ4FT/Mi0M
4eWzbgjai2in0tDnhPH6uOI=
-----END PRIVATE KEY-----";

        let (listener, address) = listener();
        let identity = native_tls::Identity::from_pkcs8(CERT, KEY).unwrap();
        let acceptor = native_tls::TlsAcceptor::new(identity).unwrap();
        let peer = std::thread::spawn(move || {
            let _ = acceptor.accept(accept(&listener));
            let mut reader = BufReader::new(acceptor.accept(accept(&listener)).unwrap());
            assert!(request_head(&mut reader).starts_with("GET /models HTTP/1.1\r\n"));
            reader
                .get_mut()
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
                .unwrap();
        });

        let endpoint = Endpoint::parse(&format!("https://localhost:{}", address.port)).unwrap();
        let response = request_via(&endpoint, "/models", &[], None, &Interrupt::default(), None);
        assert!(matches!(response, Err(Failure::Exchange(error))
            if error.to_string().starts_with("TLS handshake failed:")));

        // Trust this root in a test-only connector and confirm the same server can answer.
        let socket = TcpStream::connect(("127.0.0.1", address.port)).unwrap();
        socket.set_read_timeout(Some(TEST_TIMEOUT)).unwrap();
        let connector = TlsConnector::builder()
            .add_root_certificate(native_tls::Certificate::from_pem(CERT).unwrap())
            .build()
            .unwrap();
        let stream = connector.connect(endpoint.hostname(), socket).unwrap();
        let response = exchange(Box::new(stream), &endpoint, "/models", &[], None, false).unwrap();
        let mut body = String::new();
        response.body().read_to_string(&mut body).unwrap();
        assert_eq!(body, "{}");
        peer.join().unwrap();
    }

    #[test]
    fn chunked_bodies_read_as_their_data() {
        let wire = b"5\r\nhello\r\n7;ext=1\r\n, world\r\n0\r\nTrailer: x\r\n\r\nrest";
        let mut body = BufReader::new(Chunked {
            inner: &wire[..],
            left: 0,
            done: false,
            page: false,
        });
        let mut text = String::new();
        body.read_to_string(&mut text).unwrap();
        assert_eq!(text, "hello, world");
    }

    #[test]
    fn provider_responses_can_have_headers_larger_than_the_webfetch_head_limit() {
        let value = "x".repeat(65_537);
        let head = format!("HTTP/1.1 200 OK\r\nX-Example: {value}\r\n\r\n");
        let (status, headers) = response_head(&mut head.as_bytes(), false).unwrap();
        assert_eq!(status, 200);
        assert_eq!(headers, vec![("X-Example".into(), value)]);
        assert_eq!(
            response_head(&mut head.as_bytes(), true)
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof,
        );
    }

    #[test]
    fn a_truncated_chunk_is_an_error() {
        let wire = b"a\r\nhello";
        let mut body = Chunked {
            inner: &wire[..],
            left: 0,
            done: false,
            page: false,
        };
        let mut text = Vec::new();
        assert!(body.read_to_end(&mut text).is_err());
    }

    #[test]
    fn a_page_body_keeps_the_head_limit_on_its_chunk_lines() {
        let wire = format!("5;x={}\r\nhello\r\n0\r\n\r\n", "x".repeat(65_537));
        let response = || Response {
            status: 200,
            headers: vec![("Transfer-Encoding".into(), "chunked".into())],
            reader: BufReader::new(Box::new(io::Cursor::new(wire.clone().into_bytes()))),
        };
        let mut text = String::new();
        response().body().read_to_string(&mut text).unwrap();
        assert_eq!(text, "hello");
        assert_eq!(
            response()
                .page_body()
                .read_to_end(&mut Vec::new())
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof,
        );
    }
}
