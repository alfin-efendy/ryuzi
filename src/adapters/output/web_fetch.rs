//! Fetches approved pages over TLS and caches successful responses for the Session.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use htmd::options::{HeadingStyle, Options};
use htmd::HtmlToMarkdown;
use native_tls::{Certificate, TlsConnector};
use url::{Position, Url};

use super::http::{self, Endpoint, Failure, PageClock, Response};
use crate::application::tools::web_fetch::{Fetch, Fetched, Page, Receipt, TRUNCATION_MARKER};
use crate::application::tools::Cancel;

const MAX_BODY: u64 = 10 * 1024 * 1024;
const MAX_HTML_UNITS: usize = 1024 * 1024;
const MAX_CACHE: usize = 50 * 1024 * 1024;
const HEADERS: &[(&str, &str)] = &[
    ("Accept", "text/markdown, text/html, */*"),
    ("User-Agent", concat!("ryuzi/", env!("CARGO_PKG_VERSION"))),
    ("Accept-Encoding", "gzip, compress, deflate, br"),
];

struct Cached {
    url: String,
    page: Page,
    expires: Instant,
}

impl Cached {
    fn size(&self) -> usize {
        self.url.len() + self.page.text.len() + self.page.saved.len()
    }
}

pub(super) struct Pages {
    cached: VecDeque<Cached>,
    results: Option<PathBuf>,
    ttl: Duration,
    deadline: Duration,
    silence: Duration,
    ca_file: Option<PathBuf>,
    tls: OnceLock<Result<TlsConnector, String>>,
}

impl Pages {
    pub(super) fn new(ca_file: Option<PathBuf>) -> Self {
        Self {
            cached: VecDeque::new(),
            results: None,
            ttl: Duration::from_secs(15 * 60),
            deadline: Duration::from_secs(5 * 60),
            silence: Duration::from_secs(30),
            ca_file,
            tls: OnceLock::new(),
        }
    }

    pub(super) fn fetch(
        &mut self,
        fetch: &Fetch<'_>,
        results: Option<&Path>,
        cancel: &Cancel,
    ) -> Fetched {
        self.fetch_with(fetch, results, cancel, |key| std::env::var(key).ok())
    }

    fn fetch_with(
        &mut self,
        fetch: &Fetch<'_>,
        results: Option<&Path>,
        cancel: &Cancel,
        var: impl Fn(&str) -> Option<String>,
    ) -> Fetched {
        if cancel.is_cancelled() {
            return Fetched::Cancelled;
        }
        // A cached page can name a file in the previous Session's results folder.
        if self.results.as_deref() != results {
            self.cached.clear();
            self.results = results.map(Path::to_owned);
        }
        let now = Instant::now();
        self.cached.retain(|page| page.expires > now);
        if let Some(index) = self
            .cached
            .iter()
            .position(|page| page.url == fetch.original)
        {
            let page = self.cached.remove(index).expect("cached page index");
            let content = page.page.clone();
            self.cached.push_back(page);
            return Fetched::Page(content);
        }
        let result = self.download(fetch, results, cancel, var);
        if let Fetched::Page(content) = &result {
            let page = Cached {
                url: fetch.original.to_owned(),
                page: content.clone(),
                expires: Instant::now() + self.ttl,
            };
            let mut size = self.cached.iter().map(Cached::size).sum::<usize>() + page.size();
            while size > MAX_CACHE {
                let Some(old) = self.cached.pop_front() else {
                    return result;
                };
                size -= old.size();
            }
            self.cached.push_back(page);
        }
        result
    }

    fn download(
        &self,
        fetch: &Fetch<'_>,
        results: Option<&Path>,
        cancel: &Cancel,
        var: impl Fn(&str) -> Option<String>,
    ) -> Fetched {
        if fetch.url.scheme() != "https" {
            return Fetched::Error(format!("Unsupported protocol {}:", fetch.url.scheme()));
        }
        if !fetch
            .url
            .host_str()
            .unwrap_or_default()
            .trim_end_matches('.')
            .contains('.')
        {
            return Fetched::Error(
                "WebFetch cannot fetch localhost or other hostnames without a dot. To reach a \
                 local server, use Bash with curl instead."
                    .into(),
            );
        }
        let tls = match self.tls.get_or_init(|| page_tls(self.ca_file.as_deref())) {
            Ok(tls) => tls,
            Err(error) => return Fetched::Error(error.clone()),
        };
        let end = Instant::now() + self.deadline;
        let clock = PageClock::new(end, self.silence, cancel.clone());
        let mut url = fetch.url.clone();
        for redirects in 0..=10 {
            let Some(endpoint) = Endpoint::parse(&url[..Position::BeforePath]) else {
                return Fetched::Error("Invalid HTTPS origin.".into());
            };
            let response = match http::page(
                &endpoint,
                &url[Position::BeforePath..],
                HEADERS,
                tls,
                &clock,
                &var,
            ) {
                Ok(response) => response,
                Err(failure) => {
                    let error = match failure {
                        Failure::Connect(error)
                            if error.kind() == io::ErrorKind::ConnectionRefused =>
                        {
                            format!("connect ECONNREFUSED {}", endpoint.host_header())
                        }
                        Failure::Connect(error) | Failure::Exchange(error) => error.to_string(),
                    };
                    return failed(error, cancel, &clock, end, self.deadline);
                }
            };
            if cancel.is_cancelled() || Instant::now() >= end {
                return failed(String::new(), cancel, &clock, end, self.deadline);
            }
            if matches!(response.status, 301 | 302 | 303 | 307 | 308) {
                if let Some(location) = response
                    .header("location")
                    .filter(|value| !value.is_empty())
                {
                    let Ok(mut next) = url.join(location) else {
                        return Fetched::Error("Invalid redirect URL.".into());
                    };
                    if next.origin() != fetch.url.origin()
                        || !next.username().is_empty()
                        || next.password().is_some()
                    {
                        return Fetched::Notice(redirect(
                            &url,
                            &next,
                            response.status,
                            fetch.prompt,
                        ));
                    }
                    if redirects == 10 {
                        return Fetched::Error("Too many redirects (exceeded 10)".into());
                    }
                    next.set_fragment(None);
                    url = next;
                    continue;
                }
            }
            if !(200..300).contains(&response.status) {
                return Fetched::Notice(format!(
                    "The server returned HTTP {}.\n\nThe response body was not retrieved. If this \
                     URL requires authentication, use an authenticated tool (e.g. `gh` for GitHub, \
                     or an MCP-provided fetch tool) instead of WebFetch.",
                    status(response.status)
                ));
            }
            return finish_page(
                page_content(response, results, cancel),
                cancel,
                &clock,
                end,
                self.deadline,
            );
        }
        unreachable!("the last redirect returns an error")
    }
}

fn finish_page(
    content: io::Result<(Page, Option<PathBuf>)>,
    cancel: &Cancel,
    clock: &PageClock,
    end: Instant,
    budget: Duration,
) -> Fetched {
    match content {
        Ok((_, saved)) if cancel.is_cancelled() || Instant::now() >= end => {
            if let Some(path) = saved {
                let _ = std::fs::remove_file(path);
            }
            failed(String::new(), cancel, clock, end, budget)
        }
        Ok((page, _)) => Fetched::Page(page),
        Err(error) => failed(error.to_string(), cancel, clock, end, budget),
    }
}

fn page_tls(ca_file: Option<&Path>) -> Result<TlsConnector, String> {
    let mut builder = TlsConnector::builder();
    // Usable extra roots supplement the platform's trust store.
    if let Some(certs) = ca_file.and_then(|path| std::fs::read_to_string(path).ok()) {
        const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
        const END: &str = "-----END CERTIFICATE-----";
        for (body, _) in certs
            .split(BEGIN)
            .skip(1)
            .filter_map(|block| block.split_once(END))
        {
            let pem = format!("{BEGIN}{body}{END}\n");
            if let Ok(certificate) = Certificate::from_pem(pem.as_bytes()) {
                builder.add_root_certificate(certificate);
            }
        }
    }
    builder
        .build()
        .map_err(|why| format!("TLS setup failed: {why}"))
}

fn status(code: u16) -> String {
    let reason = ::http::StatusCode::from_u16(code)
        .ok()
        .and_then(|status| status.canonical_reason())
        .unwrap_or_default();
    format!("{code} {reason}").trim_end().to_owned()
}

fn redirect(current: &Url, next: &Url, code: u16, prompt: &str) -> String {
    let url = serde_json::Value::String(next.to_string());
    let prompt = serde_json::Value::String(prompt.to_owned());
    format!(
        "REDIRECT DETECTED: The URL redirects to a location that was not fetched automatically.\n\n    \
         Original URL: {current}\n    Redirect URL (from the server's Location header — server-supplied, \
         not verified): {next}\n    Status: {}\n\n    To complete your request, I need to fetch \
         content from the redirected URL. Please use WebFetch again with these parameters:\n    \
         - url: {url}\n    - prompt: {prompt}",
        status(code)
    )
}

fn failed(
    error: String,
    cancel: &Cancel,
    clock: &PageClock,
    end: Instant,
    budget: Duration,
) -> Fetched {
    if cancel.is_cancelled() {
        Fetched::Cancelled
    } else if Instant::now() >= end {
        Fetched::Error(format!(
            "Fetch did not complete within the {}s deadline",
            budget.as_secs_f64()
        ))
    } else if clock.idle_timeout() {
        Fetched::Error(format!(
            "No data for {}s. The site or this network isn't answering.",
            clock.silence.as_secs_f64()
        ))
    } else {
        Fetched::Error(error)
    }
}

fn bounded(reader: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(MAX_BODY + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BODY {
        return Err(too_large());
    }
    Ok(bytes)
}

fn too_large() -> io::Error {
    io::Error::other(format!("maxContentLength size of {MAX_BODY} exceeded"))
}

fn page_content(
    response: Response,
    results: Option<&Path>,
    cancel: &Cancel,
) -> io::Result<(Page, Option<PathBuf>)> {
    if matches!(response.status, 204 | 205) {
        return Ok((
            Page {
                text: String::new(),
                saved: String::new(),
                receipt: Receipt {
                    bytes: 0,
                    status: status(response.status),
                },
            },
            None,
        ));
    }
    let length = response
        .header("transfer-encoding")
        .is_none()
        .then(|| response.header("content-length")?.parse::<u64>().ok())
        .flatten();
    if length.is_some_and(|length| length > MAX_BODY) {
        return Err(too_large());
    }
    let media_type = response
        .header("content-type")
        .and_then(|value| value.split(';').next())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let encoding = response
        .header("content-encoding")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let status = status(response.status);
    let wire = bounded(response.page_body())?;
    if length.is_some_and(|length| length != wire.len() as u64) {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let bytes = match encoding.trim() {
        "gzip" | "x-gzip" => bounded(flate2::read::MultiGzDecoder::new(wire.as_slice()))?,
        "compress" | "x-compress" => oxiarc_lzw::z::decompress_with_limit(&wire, MAX_BODY as usize)
            .map_err(|e| match e {
                oxiarc_lzw::LzwError::OutputLimitExceeded { .. } => too_large(),
                other => io::Error::new(io::ErrorKind::InvalidData, other),
            })?,
        "deflate" => bounded(flate2::read::ZlibDecoder::new(wire.as_slice()))?,
        "br" => bounded(brotli_decompressor::Decompressor::new(
            wire.as_slice(),
            8192,
        ))?,
        // Treat other encodings as raw bytes, like an unencoded response.
        _ => wire,
    };
    let mut saved = String::new();
    let mut saved_path = None;
    let text = if media_type == "text/html" {
        converted_html(&bytes)?
    } else {
        if let Some(folder) = results.filter(|_| !cancel.is_cancelled()) {
            let extension = match media_type.as_str() {
                "image/png" => Some("png"),
                "image/jpeg" => Some("jpg"),
                "image/gif" => Some("gif"),
                "image/webp" => Some("webp"),
                "application/octet-stream" => Some("bin"),
                _ => None,
            };
            if let Some(extension) = extension {
                let (note, path) = save_binary(folder, &media_type, extension, &bytes)?;
                saved = note;
                saved_path = Some(path);
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Ok((
        Page {
            text,
            saved,
            receipt: Receipt {
                bytes: bytes.len(),
                status,
            },
        },
        saved_path,
    ))
}

/// The reference converts the decoded JavaScript string, capped before Markdown.
/// The ASCII payload in webfetch-limits-print has one byte per UTF-16 unit.
fn converted_html(bytes: &[u8]) -> io::Result<String> {
    let text = String::from_utf8_lossy(bytes);
    if text.len() <= MAX_HTML_UNITS {
        return html_markdown(&text);
    }
    let mut units = text.encode_utf16();
    let excerpt: Vec<_> = units.by_ref().take(MAX_HTML_UNITS).collect();
    let mut markdown = html_markdown(&String::from_utf16_lossy(&excerpt))?;
    if units.next().is_some() {
        markdown.push_str(TRUNCATION_MARKER);
    }
    Ok(markdown)
}

fn html_markdown(html: &str) -> io::Result<String> {
    let converter = HtmlToMarkdown::builder()
        .options(Options {
            heading_style: HeadingStyle::Setex,
            ..Options::default()
        })
        .skip_tags(vec!["style", "script", "noscript", "iframe"])
        .build();
    let tree = converter.html_to_tree(html)?;
    // The converter walks the DOM recursively. Bound its depth for content from the network.
    let mut nodes = vec![(tree.root(), 0)];
    while let Some((node, depth)) = nodes.pop() {
        if depth > 128 {
            return Err(io::Error::other("The page's HTML is nested too deeply."));
        }
        nodes.extend(node.next_sibling().map(|next| (next, depth)));
        nodes.extend(node.first_child().map(|child| (child, depth + 1)));
    }
    converter.convert(tree)
}

fn save_binary(
    folder: &Path,
    media_type: &str,
    extension: &str,
    bytes: &[u8],
) -> io::Result<(String, PathBuf)> {
    std::fs::create_dir_all(folder)?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let id = super::history::new_session_id();
    let path = folder.join(format!("webfetch-{time}-{}.{}", &id[..6], extension));
    let mut file = std::fs::File::create_new(&path)?;
    if let Err(error) = file.write_all(bytes) {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    let size = match bytes.len() {
        size @ 0..=1023 => format!("{size} bytes"),
        size => format!("{}KB", size.div_ceil(1024)),
    };
    let note = format!(
        "\n\n[Binary content ({media_type}, {size}) also saved to {}]",
        path.display()
    );
    Ok((note, path))
}

#[cfg(test)]
#[path = "../../../tests/common/fetch.rs"]
mod fetch_fixture;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action::ToolUse;
    use fetch_fixture::{FetchReceiver, FetchStream};

    fn action(url: String) -> ToolUse {
        ToolUse {
            id: "toolu_fetch".into(),
            name: "WebFetch".into(),
            input: serde_json::json!({"url": url, "prompt": "Read it."})
                .as_object()
                .unwrap()
                .clone(),
        }
    }

    fn pages(peer: &FetchReceiver) -> Pages {
        let pages = Pages::new(None);
        let connector = TlsConnector::builder()
            .add_root_certificate(Certificate::from_pem(&peer.cert).unwrap())
            .build()
            .unwrap();
        assert!(pages.tls.set(Ok(connector)).is_ok());
        pages
    }

    fn disconnected(stream: &mut FetchStream) {
        match stream.read(&mut [0]) {
            Ok(0) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::ConnectionAborted
                ) => {}
            result => panic!("expected the client to close the connection, got {result:?}"),
        }
    }

    #[test]
    fn the_html_limit_counts_decoded_utf16_units_before_conversion() {
        let full = "🌱".repeat(MAX_HTML_UNITS / 2);
        assert_eq!(converted_html(full.as_bytes()).unwrap(), full);
        let longer = format!("{full}end");
        let result = converted_html(longer.as_bytes()).unwrap();
        assert_eq!(result.strip_suffix(TRUNCATION_MARKER), Some(full.as_str()));
    }

    #[test]
    fn webfetch_times_out_incomplete_and_silent_responses() {
        for (partial, expected) in [
            (true, "Fetch did not complete within the 1s deadline"),
            (
                false,
                "No data for 1s. The site or this network isn't answering.",
            ),
        ] {
            let peer = FetchReceiver::new();
            let call = action(peer.url("https", "/silent"));
            let mut pages = pages(&peer);
            if partial {
                pages.deadline = Duration::from_secs(1);
            } else {
                pages.silence = Duration::from_secs(1);
            }
            let server = peer.receive(
                move |_, stream| {
                    if partial {
                        stream
                            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\none")
                            .unwrap();
                        stream.flush().unwrap();
                    }
                    disconnected(stream);
                },
                1,
            );
            let fetch = Fetch::parse(&call).unwrap();
            let result = pages.fetch_with(&fetch, None, &Cancel::default(), |_| None);
            assert!(matches!(result, Fetched::Error(error) if error == expected));
            assert!(server.join().unwrap()[0].starts_with("GET /silent "));
            assert!(pages.cached.is_empty());
        }
    }

    #[test]
    fn webfetch_cancellation_closes_the_active_page_connection() {
        let peer = FetchReceiver::new();
        let call = action(peer.url("https", "/active"));
        let fetch = Fetch::parse(&call).unwrap();
        let mut pages = pages(&peer);
        let cancel = Cancel::default();
        let (arrived, waiting) = std::sync::mpsc::channel();
        let server = peer.receive(
            move |_, stream| {
                arrived.send(()).unwrap();
                disconnected(stream);
            },
            1,
        );
        std::thread::scope(|scope| {
            let pending = scope.spawn(|| pages.fetch_with(&fetch, None, &cancel, |_| None));
            waiting.recv_timeout(Duration::from_secs(5)).unwrap();
            cancel.cancel();
            assert!(matches!(pending.join().unwrap(), Fetched::Cancelled));
        });
        assert!(server.join().unwrap()[0].starts_with("GET /active "));
        assert!(pages.cached.is_empty());
    }

    #[test]
    fn webfetch_refuses_an_invalid_origin_at_the_adapter_boundary() {
        let call = action("https://example.invalid/page".to_owned());
        let mut fetch = Fetch::parse(&call).unwrap();
        fetch.url = Url::parse("https://a%24b.invalid/page").unwrap();
        let mut pages = Pages::new(None);
        let result = pages.fetch_with(&fetch, None, &Cancel::default(), |_| {
            panic!("an invalid origin must be refused before proxy or network setup")
        });
        assert!(matches!(result, Fetched::Error(error) if error == "Invalid HTTPS origin."));
        assert!(pages.cached.is_empty());
    }

    #[test]
    fn webfetch_discards_binary_saved_before_cancellation_or_deadline() {
        let scratch = crate::adapters::output::profile::tests::Scratch::new("webfetch-cancel-save");
        let budget = Duration::from_secs(60);
        for cancelled in [true, false] {
            let (saved, path) =
                save_binary(&scratch.0, "application/octet-stream", "bin", b"sample").unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), b"sample");
            let page = Page {
                text: "sample".into(),
                saved,
                receipt: Receipt {
                    bytes: 6,
                    status: "200 OK".into(),
                },
            };
            let cancel = Cancel::default();
            let end = if cancelled {
                cancel.cancel();
                Instant::now() + budget
            } else {
                Instant::now()
            };
            let clock = PageClock::new(end, Duration::from_secs(30), cancel.clone());
            let result = finish_page(Ok((page, Some(path.clone()))), &cancel, &clock, end, budget);
            if cancelled {
                assert!(matches!(result, Fetched::Cancelled));
            } else {
                assert!(
                    matches!(result, Fetched::Error(error) if error == "Fetch did not complete within the 60s deadline")
                );
            }
            assert!(
                !path.exists(),
                "binary should be removed after the download fails"
            );
        }
    }

    #[test]
    fn webfetch_expires_cached_pages_and_invalidates_them_with_the_session() {
        let peer = FetchReceiver::new();
        let call = action(peer.url("https", "/cached"));
        let fetch = Fetch::parse(&call).unwrap();
        let mut pages = pages(&peer);
        assert_eq!(pages.ttl, Duration::from_secs(900));
        let server = peer.receive(|_, stream| {
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 6\r\n\r\ncached").unwrap();
        }, 3);
        let fetch_from = |pages: &mut Pages, folder: &str| {
            let result =
                pages.fetch_with(&fetch, Some(Path::new(folder)), &Cancel::default(), |_| {
                    None
                });
            assert!(matches!(result, Fetched::Page(page) if page.text == "cached"));
        };
        fetch_from(&mut pages, "first");
        fetch_from(&mut pages, "first");
        pages.cached[0].expires = Instant::now();
        fetch_from(&mut pages, "first");
        fetch_from(&mut pages, "second");
        fetch_from(&mut pages, "second");
        assert_eq!(server.join().unwrap().len(), 3);
    }
}
