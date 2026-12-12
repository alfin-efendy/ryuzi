//! A minimal HTTP/1.1 client over plain TCP, for `http://` endpoints such as a loopback server.
//! TLS, proxies and redirects are not supported yet.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;

/// Where an `http://` base URL points.
#[derive(Debug, PartialEq, Eq)]
pub struct Endpoint {
    /// The host as written in the URL, IPv6 brackets included.
    host: String,
    port: u16,
    /// The base path without a trailing `/`; empty for the root.
    path: String,
}

impl Endpoint {
    /// Parses `http://host[:port][/path]`. `None` for any other scheme, a user name or an
    /// unreadable port.
    pub fn parse(url: &str) -> Option<Endpoint> {
        let rest = url.strip_prefix("http://")?;
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if authority.is_empty() || authority.contains('@') {
            return None;
        }
        // A bracketed IPv6 host may itself hold colons.
        let port_at = authority
            .rfind(':')
            .filter(|&colon| !authority[colon..].contains(']'));
        let (host, port) = match port_at {
            Some(colon) => (&authority[..colon], authority[colon + 1..].parse().ok()?),
            None => (authority, 80),
        };
        if host.is_empty() {
            return None;
        }
        Some(Endpoint {
            host: host.to_owned(),
            port,
            path: path.trim_end_matches('/').to_owned(),
        })
    }

    /// The request target for `path` below the base path.
    pub fn target(&self, path: &str) -> String {
        format!("{}{path}", self.path)
    }

    /// The `Host` header value: the host, and the port unless it is HTTP's default.
    pub fn host_header(&self) -> String {
        match self.port {
            80 => self.host.clone(),
            port => format!("{}:{port}", self.host),
        }
    }
}

/// A response whose head has been read; the body is read on demand.
pub struct Response {
    pub status: u16,
    headers: Vec<(String, String)>,
    reader: BufReader<TcpStream>,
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
    let host = endpoint.host.trim_start_matches('[').trim_end_matches(']');
    let stream = TcpStream::connect((host, endpoint.port)).map_err(Failure::Connect)?;
    connected(&stream);
    exchange(stream, endpoint, target, headers, body).map_err(Failure::Exchange)
}

/// Sends the request over `stream` and reads the response head.
fn exchange(
    mut stream: TcpStream,
    endpoint: &Endpoint,
    target: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> io::Result<Response> {
    let mut head = format!("POST {target} HTTP/1.1\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!(
        "Host: {}\r\nContent-Length: {}\r\n\r\n",
        endpoint.host_header(),
        body.len()
    ));
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let status_line = read_line(&mut reader)?;
    let status = status_line
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| invalid(format!("not an HTTP status line: {status_line:?}")))?;
    let mut headers = Vec::new();
    loop {
        let line = read_line(&mut reader)?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    Ok(Response {
        status,
        headers,
        reader,
    })
}

/// One line without its CRLF or LF; an error at the end of the stream.
fn read_line(reader: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let end = line.trim_end_matches(['\r', '\n']).len();
    line.truncate(end);
    Ok(line)
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// A body sent with the chunked transfer coding, read as the bytes it carries.
struct Chunked<R> {
    inner: R,
    /// Bytes left in the current chunk.
    left: u64,
    done: bool,
}

impl<R: BufRead> Read for Chunked<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let line = read_line(&mut self.inner)?;
            let size = line.split(';').next().unwrap_or("").trim();
            self.left = u64::from_str_radix(size, 16)
                .map_err(|_| invalid(format!("not a chunk size: {line:?}")))?;
            if self.left == 0 {
                // The last chunk; trailers, if any, end with an empty line.
                while !read_line(&mut self.inner)?.is_empty() {}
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
            read_line(&mut self.inner)?;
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

        for url in [
            "https://api.anthropic.com",
            "http://",
            "http://user@host",
            "http://host:port",
            "ftp://host",
        ] {
            assert_eq!(Endpoint::parse(url), None, "{url}");
        }
    }

    #[test]
    fn chunked_bodies_read_as_their_data() {
        let wire = b"5\r\nhello\r\n7;ext=1\r\n, world\r\n0\r\nTrailer: x\r\n\r\nrest";
        let mut body = BufReader::new(Chunked {
            inner: &wire[..],
            left: 0,
            done: false,
        });
        let mut text = String::new();
        body.read_to_string(&mut text).unwrap();
        assert_eq!(text, "hello, world");
    }

    #[test]
    fn a_truncated_chunk_is_an_error() {
        let wire = b"a\r\nhello";
        let mut body = Chunked {
            inner: &wire[..],
            left: 0,
            done: false,
        };
        let mut text = Vec::new();
        assert!(body.read_to_end(&mut text).is_err());
    }
}
