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
#[derive(Debug, PartialEq, Eq)]
pub struct Endpoint {
    scheme: Scheme,
    /// The host as written in the URL, IPv6 brackets included.
    host: String,
    port: u16,
    /// The base path without a trailing slash, or empty for the root.
    path: String,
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
        if !host.starts_with('[')
            && (host.is_empty()
                || !host
                    .bytes()
                    .all(|ch| ch.is_ascii_alphanumeric() || b"-._".contains(&ch)))
        {
            return None;
        }
        Some(Endpoint {
            scheme,
            host: host.to_owned(),
            port: port.unwrap_or_else(|| scheme.default_port()),
            path: path.trim_end_matches('/').to_owned(),
        })
    }

    /// The request target for a path below the base path.
    pub fn target(&self, path: &str) -> String {
        format!("{}{path}", self.path)
    }

    /// The Host header value, omitting the default port for the scheme.
    pub fn host_header(&self) -> String {
        if self.port == self.scheme.default_port() {
            self.host.clone()
        } else {
            self.authority()
        }
    }

    fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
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

fn proxy_for(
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

/// A response whose head has been read; the body is read on demand.
pub struct Response {
    pub status: u16,
    headers: Vec<(String, String)>,
    reader: BufReader<Box<dyn Wire>>,
    page: bool,
}

impl Response {
    /// The value of the first header named `name`, in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The body, with any chunked transfer coding removed.
    pub fn body(self) -> Box<dyn BufRead> {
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
                page: self.page,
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
/// response head. `connected` is given the connection once it is made, so that another thread can
/// shut it down.
pub fn post(
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    connected: &mut dyn FnMut(&TcpStream),
) -> Result<Response, Failure> {
    let proxy = proxy_for(endpoint, |name| env::var(name).ok()).map_err(Failure::Connect)?;
    request_via(
        endpoint,
        target,
        headers,
        Some(body),
        connected,
        proxy.as_ref(),
    )
}

const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(30);

/// Keep cancellation active through the proxy, TLS, response head and body.
struct DiscoverySocket {
    socket: TcpStream,
    stop: Interrupt,
}

impl Read for DiscoverySocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // A pending Winsock receive can outlive shutdown on a cloned socket.
        // Poll for cancellation without shortening the idle timeout.
        let start = Instant::now();
        while !self.stop.is_set() {
            match self.socket.read(buf) {
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) && start.elapsed() < DISCOVERY_TIMEOUT =>
                {
                    continue
                }
                result => return result,
            }
        }
        Err(io::ErrorKind::ConnectionAborted.into())
    }
}

impl Write for DiscoverySocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.stop.is_set() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        self.socket.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

impl Drop for DiscoverySocket {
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
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;
    socket.set_write_timeout(Some(DISCOVERY_TIMEOUT))?;
    let close = socket.try_clone()?;
    stop.on_set(Box::new(move || {
        let _ = close.shutdown(std::net::Shutdown::Both);
    }));
    Ok(Box::new(DiscoverySocket {
        socket,
        stop: stop.clone(),
    }))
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
    connected: &mut dyn FnMut(&TcpStream),
    proxy: Option<&Endpoint>,
) -> Result<Response, Failure> {
    request_with(endpoint, target, headers, body, proxy, None, |peer| {
        let socket = TcpStream::connect((peer.hostname(), peer.port))?;
        connected(&socket);
        Ok(Box::new(socket))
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
    let response = exchange(stream, endpoint, target, headers, body, page_tls.is_some())
        .map_err(Failure::Exchange)?;
    if page_tls.is_none() && (300..400).contains(&response.status) && response.status != 304 {
        return Err(Failure::Exchange(invalid(format!(
            "HTTP redirects are not supported (HTTP {})",
            response.status
        ))));
    }
    Ok(response)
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
        page,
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
        |peer| {
            let socket = clock.connect(peer)?;
            socket.set_read_timeout(Some(PAGE_POLL))?;
            socket.set_write_timeout(Some(PAGE_POLL))?;
            Ok(Box::new(PageSocket {
                socket,
                clock: clock.clone(),
            }))
        },
    )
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

    fn io<T>(&self, mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
        let idle = Instant::now() + self.silence;
        loop {
            self.check(idle)?;
            match operation() {
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) => {}
                result => return result,
            }
        }
    }
}

struct PageSocket {
    socket: TcpStream,
    clock: PageClock,
}

impl Read for PageSocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.clock.io(|| self.socket.read(buf))
    }
}

impl Write for PageSocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.clock.io(|| self.socket.write(buf))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.clock.io(|| self.socket.flush())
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
            &mut |_| {},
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
            &mut |_| {},
            Some(&proxy),
        );
        assert!(matches!(response, Err(Failure::Exchange(error))
            if error.kind() == io::ErrorKind::InvalidData && error.to_string().contains("307")));
        peer.join().unwrap();
    }

    #[test]
    fn closing_the_socket_interrupts_tls_after_proxy_connect() {
        let (listener, proxy) = listener();
        let (connected, socket) = std::sync::mpsc::channel();
        let (finished, result) = std::sync::mpsc::channel();
        let client = std::thread::spawn(move || {
            let endpoint = Endpoint::parse("https://provider.test/api").unwrap();
            let response = request_via(
                &endpoint,
                &endpoint.target("/messages"),
                &[("Authorization", "Bearer example")],
                Some(b"{}"),
                &mut |stream| {
                    // Far beyond the assert bound below: returning promptly can
                    // only mean the shutdown interrupted the handshake, never
                    // that a read timeout expired first.
                    stream
                        .set_read_timeout(Some(std::time::Duration::from_secs(30)))
                        .unwrap();
                    connected.send(stream.try_clone().unwrap()).unwrap();
                },
                Some(&proxy),
            );
            finished
                .send(matches!(response, Err(Failure::Exchange(_))))
                .unwrap();
        });

        let mut proxy = BufReader::new(accept(&listener));
        proxy
            .get_mut()
            .set_read_timeout(Some(std::time::Duration::from_secs(30)))
            .unwrap();
        assert_eq!(
            request_head(&mut proxy),
            "CONNECT provider.test:443 HTTP/1.1\r\nHost: provider.test:443\r\n\r\n"
        );
        proxy
            .get_mut()
            .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .unwrap();
        let mut first_byte = [0; 1];
        proxy.read_exact(&mut first_byte).unwrap();
        assert_eq!(first_byte, [0x16]); // TLS handshake record
        socket
            .recv_timeout(TEST_TIMEOUT)
            .unwrap()
            .shutdown(std::net::Shutdown::Both)
            .unwrap();
        assert!(result
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap());
        client.join().unwrap();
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
        let response = request_via(
            &endpoint,
            "/models",
            &[],
            None,
            &mut |socket| socket.set_read_timeout(Some(TEST_TIMEOUT)).unwrap(),
            None,
        );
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
}
