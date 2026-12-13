//! Fetches approved pages over TLS and caches successful responses for the Session.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use htmd::options::{HeadingStyle, Options};
use htmd::HtmlToMarkdown;
use native_tls::{Certificate, TlsConnector};
use url::{Position, Url};

use super::http::{self, Endpoint, Failure, PageClock, Response};
use crate::application::tools::web_fetch::{Fetch, Fetched, Page, Receipt, TRUNCATION_MARKER};
use crate::application::tools::Cancel;

const MAX_BODY: u64 = 10 * 1024 * 1024;
const MAX_HTML: usize = 1024 * 1024;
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
}

impl Pages {
    pub(super) fn new(var: &impl Fn(&str) -> Option<String>) -> Self {
        let duration = |key, default| {
            Duration::from_millis(
                var(key)
                    .and_then(|value| value.parse::<u32>().ok())
                    .filter(|&value| value != 0)
                    .map_or(default, u64::from),
            )
        };
        Self {
            cached: VecDeque::new(),
            results: None,
            ttl: duration("RYUZI_WEBFETCH_CACHE_TTL_MS", 900_000),
            deadline: duration("RYUZI_WEBFETCH_DEADLINE_MS", 300_000),
            silence: duration("RYUZI_WEBFETCH_SILENCE_MS", 30_000),
        }
    }

    pub(super) fn fetch(
        &mut self,
        fetch: &Fetch<'_>,
        results: Option<&Path>,
        cancel: &Cancel,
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
        let result = self.download(fetch, results, cancel);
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

    fn download(&self, fetch: &Fetch<'_>, results: Option<&Path>, cancel: &Cancel) -> Fetched {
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
        let tls = match page_tls() {
            Ok(tls) => tls,
            Err(error) => return Fetched::Error(error),
        };
        let end = Instant::now() + self.deadline;
        let clock = PageClock::new(end, self.silence, cancel.clone());
        let mut url = fetch.url.clone();
        for redirects in 0..=10 {
            let endpoint =
                Endpoint::parse(&url[..Position::BeforePath]).expect("the validated HTTPS origin");
            let response = match http::page(
                &endpoint,
                &url[Position::BeforePath..],
                HEADERS,
                &tls,
                &clock,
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
            return match page_content(response, results, cancel) {
                Ok(_) if cancel.is_cancelled() || Instant::now() >= end => {
                    failed(String::new(), cancel, &clock, end, self.deadline)
                }
                Ok(page) => Fetched::Page(page),
                Err(error) => failed(error.to_string(), cancel, &clock, end, self.deadline),
            };
        }
        unreachable!("the last redirect returns an error")
    }
}

fn page_tls() -> Result<TlsConnector, String> {
    let mut builder = TlsConnector::builder();
    // Honor an explicitly configured CA bundle with platform verification still enabled.
    if let Some(path) = std::env::var_os("SSL_CERT_FILE") {
        let certs = std::fs::read_to_string(path)
            .map_err(|why| format!("Could not read SSL_CERT_FILE: {why}"))?;
        const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
        const END: &str = "-----END CERTIFICATE-----";
        let mut blocks = certs.split(BEGIN).skip(1).peekable();
        if blocks.peek().is_none() {
            return Err("SSL_CERT_FILE does not contain a PEM certificate.".into());
        }
        for block in blocks {
            let (body, _) = block
                .split_once(END)
                .ok_or("SSL_CERT_FILE contains an incomplete PEM certificate.")?;
            let pem = format!("{BEGIN}{body}{END}\n");
            builder.add_root_certificate(
                Certificate::from_pem(pem.as_bytes())
                    .map_err(|why| format!("Invalid SSL_CERT_FILE: {why}"))?,
            );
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

fn page_content(response: Response, results: Option<&Path>, cancel: &Cancel) -> io::Result<Page> {
    if matches!(response.status, 204 | 205) {
        return Ok(Page {
            text: String::new(),
            saved: String::new(),
            receipt: Receipt {
                bytes: 0,
                status: response.status,
            },
        });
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
    let status = response.status;
    let wire = bounded(response.body())?;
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
        "br" => bounded(brotli::Decompressor::new(wire.as_slice(), 8192))?,
        // Treat other encodings as raw bytes, like an unencoded response.
        _ => wire,
    };
    let mut saved = String::new();
    let text = if media_type == "text/html" {
        let text = String::from_utf8_lossy(&bytes);
        if text.len() <= MAX_HTML {
            html_markdown(&text)?
        } else {
            let mut units = text.encode_utf16();
            let excerpt: Vec<_> = units.by_ref().take(MAX_HTML).collect();
            let mut markdown = html_markdown(&String::from_utf16_lossy(&excerpt))?;
            if units.next().is_some() {
                markdown.push_str(TRUNCATION_MARKER);
            }
            markdown
        }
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
                saved = save_binary(folder, &media_type, extension, &bytes)?;
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Ok(Page {
        text,
        saved,
        receipt: Receipt {
            bytes: bytes.len(),
            status,
        },
    })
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
) -> io::Result<String> {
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
    Ok(format!(
        "\n\n[Binary content ({media_type}, {size}) also saved to {}]",
        path.display()
    ))
}
