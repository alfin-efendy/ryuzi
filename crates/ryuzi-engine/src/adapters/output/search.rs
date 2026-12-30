//! The local searches of the Grep and Glob tools, run as the comparator's embedded ripgrep runs
//! them, in Ryuzi's own process with ripgrep's own libraries (ADR 0025;
//! fixtures/context/grep-tool-results-print.json, glob-tool-results-print.json): `ignore` walks
//! the folder with ripgrep's ignore files, hidden-file rule, file types and `--glob` overrides,
//! and `regex` matches with ripgrep's syntax. A search ripgrep would refuse fails with ripgrep's
//! own message.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ignore::overrides::{Override, OverrideBuilder};
use ignore::types::TypesBuilder;
use ignore::{DirEntry, WalkBuilder, WalkState};
use regex::bytes::{Regex, RegexBuilder};

use crate::application::tools::search::{
    walk_key, FileHits, FileQuery, Found, Line, LineQuery, Mode, SearchResult, VCS_FOLDERS,
};

/// The traversal flags and deadline configured for the local search tools. The defaults include
/// hidden and ignored files; a nonempty false value enables the corresponding filter.
#[derive(Clone, Copy)]
pub(super) struct Options {
    hidden: bool,
    no_ignore: bool,
    timeout: Duration,
}

impl Options {
    pub(super) fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        let enabled = |name| {
            var(name)
                .filter(|value| !value.is_empty())
                .is_none_or(|value| {
                    matches!(
                        value.trim().to_lowercase().as_str(),
                        "1" | "true" | "yes" | "on"
                    )
                })
        };
        // Both tools use the same deadline. The maximum is the comparator's
        // millisecond timer limit (chunk-xgbgzcqq.js).
        let timeout = var("RYUZI_GLOB_TIMEOUT_SECONDS")
            .and_then(|value| integer(&value))
            .filter(|seconds| *seconds >= 1)
            .map(|seconds| {
                Duration::from_millis((seconds as u64).saturating_mul(1000).min(i32::MAX as u64))
            })
            .unwrap_or_else(|| {
                let wsl = cfg!(target_os = "linux")
                    && (var("WSL_DISTRO_NAME").is_some() || var("WSL_INTEROP").is_some());
                Duration::from_secs(if wsl { 60 } else { 20 })
            });
        Self {
            timeout,
            hidden: enabled("RYUZI_GLOB_HIDDEN"),
            no_ignore: enabled("RYUZI_GLOB_NO_IGNORE"),
        }
    }
}

/// The separators the comparator allows between groups of three digits.
const GROUP_SEPARATORS: [char; 5] = ['_', ',', '\u{a0}', '\u{202f}', ' '];

/// An integer variable's value as the comparator reads it (chunk-71qygjwr.js `k_`): trimmed, an
/// exponent form that names a whole number, digits in groups of three joined by one repeated
/// separator, or else the integer at the start as parseInt reads it.
fn integer(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.chars().count() <= 32 {
        let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
        if let Some((mantissa, power)) = unsigned.split_once(['e', 'E']) {
            let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
            let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
            let power = power.strip_prefix(['+', '-']).unwrap_or(power);
            if digits(whole)
                && digits(fraction)
                && !(whole.is_empty() && fraction.is_empty())
                && !power.is_empty()
                && digits(power)
            {
                const SAFE: f64 = 9_007_199_254_740_991.0;
                return text
                    .parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite() && value.fract() == 0.0)
                    .map(|value| value.clamp(-SAFE, SAFE) as i64);
            }
        }
        if let Some(separator) = unsigned.chars().find(|c| !c.is_ascii_digit()) {
            let mut groups = unsigned.split(separator);
            let first = groups.next().unwrap_or_default();
            let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
            let rest: Vec<&str> = groups.collect();
            if GROUP_SEPARATORS.contains(&separator)
                && (1..=3).contains(&first.len())
                && digits(first)
                && !rest.is_empty()
                && rest.iter().all(|group| group.len() == 3 && digits(group))
            {
                return crate::domain::retry::parse_int(&text.replace(separator, ""));
            }
        }
    }
    crate::domain::retry::parse_int(text)
}
/// The size of the buffers ripgrep reads a file in: a NUL byte stops the search of a file it
/// walked to at the start of the buffer that holds it.
const BUFFER: usize = 64 * 1024;

/// ripgrep's message for an error, as it prints it.
fn rg(error: impl std::fmt::Display) -> String {
    format!("rg: {error}")
}

/// Each print fixture runs in its own CLI process. Only a fixture with this marker
/// drives the search clock, shared by the walker, the search worker and the receiver.
#[cfg(feature = "testing")]
struct TestClock {
    start: Instant,
    seconds: AtomicUsize,
    grep_files: usize,
}

#[cfg(feature = "testing")]
fn test_clock() -> Option<&'static TestClock> {
    static CLOCK: std::sync::OnceLock<Option<TestClock>> = std::sync::OnceLock::new();
    CLOCK
        .get_or_init(|| {
            let dir = std::env::var_os("RYUZI_CONFIG_DIR")?;
            let files = fs::read_to_string(Path::new(&dir).join("test-search-clock")).ok()?;
            Some(TestClock {
                start: Instant::now(),
                seconds: AtomicUsize::new(0),
                grep_files: files.parse().unwrap_or(0),
            })
        })
        .as_ref()
}

fn now() -> Instant {
    #[cfg(feature = "testing")]
    if let Some(clock) = test_clock() {
        return clock.start + Duration::from_secs(clock.seconds.load(Ordering::Relaxed) as u64);
    }
    Instant::now()
}

fn receive_before<T>(
    receive: &mpsc::Receiver<T>,
    deadline: Instant,
) -> Result<T, RecvTimeoutError> {
    // A manual tick makes the worker drop its sender. A wall-clock wait here
    // would still time out during a slow filesystem operation.
    #[cfg(feature = "testing")]
    if test_clock().is_some() {
        return receive.recv().map_err(|_| RecvTimeoutError::Disconnected);
    }
    receive.recv_timeout(deadline.saturating_duration_since(now()))
}

/// A worker sends each completed item independently. The receiver can return the
/// completed items at the deadline even when the filesystem is slow to answer.
enum SearchEvent<T> {
    Item(T),
    Finished,
    Rejected(String),
}

fn collect_before<T, I, F>(timeout: Duration, make: F) -> Result<(Vec<T>, bool), String>
where
    T: Send + 'static,
    I: Iterator<Item = T>,
    F: FnOnce(Instant) -> Result<I, String> + Send + 'static,
{
    let deadline = now() + timeout;
    let (send, receive) = mpsc::sync_channel(64);
    std::thread::Builder::new()
        .name("file-search".into())
        .spawn(move || {
            if now() >= deadline {
                return;
            }
            let mut items = match make(deadline) {
                Ok(items) => items,
                Err(message) => {
                    let _ = send.send(SearchEvent::Rejected(message));
                    return;
                }
            };
            while now() < deadline {
                let Some(item) = items.next() else {
                    if now() < deadline {
                        let _ = send.send(SearchEvent::Finished);
                    }
                    return;
                };
                if now() >= deadline || send.send(SearchEvent::Item(item)).is_err() {
                    return;
                }
            }
        })
        .map_err(rg)?;
    let mut items = Vec::new();
    loop {
        match receive_before(&receive, deadline) {
            Ok(SearchEvent::Item(item)) => items.push(item),
            Ok(SearchEvent::Finished) => return Ok((items, false)),
            Ok(SearchEvent::Rejected(message)) => return Err(message),
            Err(RecvTimeoutError::Timeout) => return Ok((items, true)),
            Err(RecvTimeoutError::Disconnected) if now() >= deadline => {
                return Ok((items, true));
            }
            Err(RecvTimeoutError::Disconnected) => return Err("rg: search worker stopped".into()),
        }
    }
}

/// The files matching the query's pattern, using the configured hidden and ignore rules, in the
/// comparator's two stages on Windows (chunk-apeq4vjx.js `lfs`): a walk that lists the files,
/// as ripgrep's `--files` walks in parallel, then the modification-time stage. The walker checks
/// its deadline between entries, including nonmatching entries. The comparator sorts inside
/// ripgrep on other systems; Ryuzi runs the same two stages everywhere.
pub(super) fn find_files(
    query: &FileQuery,
    options: Options,
) -> Result<SearchResult<Found>, String> {
    let start = now();
    let target = query.target.clone();
    let query = query.clone();
    let (paths, stopped) = collect_before(options.timeout, move |deadline| {
        let overrides = overrides(&query.base, &[], std::slice::from_ref(&query.pattern))?;
        let walk = WalkBuilder::new(&query.target)
            .standard_filters(!options.no_ignore)
            .hidden(!options.hidden)
            .follow_links(false)
            .overrides(overrides)
            .build_parallel();
        let (send, receive) = mpsc::sync_channel(64);
        std::thread::Builder::new()
            .name("file-walk".into())
            .spawn(move || {
                walk.run(|| {
                    let send = send.clone();
                    Box::new(move |entry| {
                        if now() >= deadline {
                            return WalkState::Quit;
                        }
                        match entry {
                            Ok(entry) if is_file(&entry) => match send.send(entry.into_path()) {
                                Ok(()) => WalkState::Continue,
                                Err(_) => WalkState::Quit,
                            },
                            _ => WalkState::Continue,
                        }
                    })
                });
            })
            .map_err(rg)?;
        Ok(receive.into_iter())
    })?;
    // The stage has what is left of the limit, and at least a quarter of it.
    let deadline = (start + options.timeout).max(now() + options.timeout / 4);
    let (items, ran_out) = modification_times(paths, &target, deadline);
    Ok(SearchResult {
        items,
        timed_out: (stopped || ran_out).then_some(options.timeout),
        walked_all: !stopped,
    })
}

/// The files a stage of the modification-time sort takes at once (chunk-19h2agpx.js `RK`).
const SORT_CHUNK: usize = 1024;

/// The comparator's modification-time stage on Windows (chunk-19h2agpx.js `Jvd`, `PK`, `CK`):
/// the files in walk order, a chunk at a time, each read by one of several workers. A file gets
/// its time when every folder between `target` and it is a folder and not a link. True when the
/// deadline came before every file was read; the files read keep their times.
fn modification_times(paths: Vec<PathBuf>, target: &Path, deadline: Instant) -> (Vec<Found>, bool) {
    let mut found: Vec<Found> = paths
        .into_iter()
        .map(|path| Found {
            path,
            modified: None,
        })
        .collect();
    if found.len() < 2 {
        return (found, false);
    }
    found.sort_by_cached_key(|file| walk_key(&file.path));
    // The comparator's worker count (chunk-19h2agpx.js `TZr`): a quarter of the processors left
    // free, at least one.
    let processors = std::thread::available_parallelism().map_or(1, usize::from);
    let workers = (processors - processors.div_ceil(4)).max(1);
    #[cfg(feature = "testing")]
    if let Some(clock) = test_clock() {
        clock.seconds.fetch_add(1, Ordering::Relaxed);
    }
    for chunk in found.chunks_mut(SORT_CHUNK) {
        if now() >= deadline {
            return (found, true);
        }
        let (next, read) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let folders = Mutex::new(HashMap::new());
        let times = Mutex::new(Vec::new());
        let paths: Vec<&Path> = chunk.iter().map(|file| file.path.as_path()).collect();
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = paths.get(index) else {
                        return;
                    };
                    if now() >= deadline {
                        return;
                    }
                    let within = path
                        .parent()
                        .is_some_and(|folder| real_folder(folder, target, &folders));
                    if now() >= deadline {
                        return;
                    }
                    if let Some(modified) = within
                        .then(|| fs::symlink_metadata(path).and_then(|data| data.modified()))
                        .and_then(Result::ok)
                    {
                        times.lock().unwrap().push((index, modified));
                    }
                    read.fetch_add(1, Ordering::Relaxed);
                });
            }
        });
        for (index, modified) in times.into_inner().unwrap() {
            chunk[index].modified = Some(modified);
        }
        if read.into_inner() < chunk.len() {
            return (found, true);
        }
    }
    (found, false)
}

/// Whether `folder` is a folder and not a link, as is every folder between `target` and it
/// (chunk-19h2agpx.js `PA`); each folder is read once a chunk.
fn real_folder(folder: &Path, target: &Path, seen: &Mutex<HashMap<PathBuf, bool>>) -> bool {
    if folder.as_os_str().len() <= target.as_os_str().len() {
        return true;
    }
    if let Some(known) = seen.lock().unwrap().get(folder) {
        return *known;
    }
    let real = folder
        .parent()
        .is_some_and(|parent| real_folder(parent, target, seen))
        && fs::symlink_metadata(folder)
            .is_ok_and(|data| data.is_dir() && !data.file_type().is_symlink());
    seen.lock().unwrap().insert(folder.to_path_buf(), real);
    real
}

/// Search contents with the same deadline as Glob, including hidden files, applying
/// ignore files, version-control exclusions, file types and glob filters.
pub(super) fn search(
    query: &LineQuery,
    options: Options,
) -> Result<SearchResult<FileHits>, String> {
    let query = query.clone();
    let (items, stopped) = collect_before(options.timeout, move |deadline| {
        let vcs: Vec<String> = VCS_FOLDERS
            .iter()
            .map(|folder| format!("!{folder}"))
            .collect();
        let overrides = overrides(&query.base, &vcs, &query.globs)?;
        let mut types = TypesBuilder::new();
        types.add_defaults();
        if let Some(name) = &query.file_type {
            types.select(name);
        }
        let types = types.build().map_err(rg)?;
        let regex = matcher(&query)?;
        let walk = WalkBuilder::new(&query.target)
            .hidden(false)
            .follow_links(false)
            .overrides(overrides)
            .types(types)
            .build();
        #[cfg(feature = "testing")]
        let mut searched = 0;
        Ok(walk
            .take_while(move |_| now() < deadline)
            .filter_map(Result::ok)
            .filter(is_file)
            .filter_map(move |entry| {
                #[cfg(feature = "testing")]
                if let Some(clock) = test_clock() {
                    if searched == clock.grep_files {
                        clock.seconds.fetch_add(1, Ordering::Relaxed);
                    }
                    searched += 1;
                }
                let walked = entry.depth() > 0;
                search_file(entry.path(), walked, &regex, &query, deadline)
            }))
    })?;
    Ok(SearchResult {
        items,
        timed_out: stopped.then_some(options.timeout),
        walked_all: !stopped,
    })
}
fn is_file(entry: &DirEntry) -> bool {
    entry.file_type().is_some_and(|kind| kind.is_file())
}

/// The `--glob` overrides, relative to `base` as ripgrep's are to its working directory: `first`,
/// then `globs`, a later one winning.
fn overrides(base: &Path, first: &[String], globs: &[String]) -> Result<Override, String> {
    let mut builder = OverrideBuilder::new(base);
    for glob in first.iter().chain(globs) {
        builder.add(glob).map_err(rg)?;
    }
    builder.build().map_err(rg)
}

/// The query's pattern as ripgrep compiles it: wrapped in a non-capturing group, `^` and `$` at
/// line ends, case ignored with -i, and `.` matching a line end in multiline mode. Outside
/// multiline mode a pattern with a line end as a literal is refused, as ripgrep refuses it.
fn matcher(query: &LineQuery) -> Result<Regex, String> {
    let pattern = format!("(?:{})", query.pattern);
    let regex = RegexBuilder::new(&pattern)
        .case_insensitive(query.case_insensitive)
        .multi_line(true)
        .dot_matches_new_line(query.multiline)
        .build()
        .map_err(|error| match error {
            regex::Error::Syntax(message) => rg(message),
            regex::Error::CompiledTooBig(limit) => rg(format!(
                "compiled regex exceeds size limit of {limit} bytes"
            )),
            other => rg(other),
        })?;
    let parsed = regex_syntax::ParserBuilder::new()
        .multi_line(true)
        .build()
        .parse(&pattern);
    match parsed {
        Ok(hir) if !query.multiline && has_line_end(&hir) => Err(rg(
            "the literal \"\\n\" is not allowed in a regex\n\nConsider enabling multiline mode \
             with the --multiline flag (or -U for short).\nWhen multiline mode is enabled, new \
             line characters can be matched.",
        )),
        _ => Ok(regex),
    }
}

/// Whether a pattern matches a line end as a literal, which ripgrep refuses outside multiline
/// mode; a class that holds one is not refused.
fn has_line_end(hir: &regex_syntax::hir::Hir) -> bool {
    use regex_syntax::hir::HirKind;
    match hir.kind() {
        HirKind::Literal(literal) => literal.0.contains(&b'\n'),
        HirKind::Repetition(repetition) => has_line_end(&repetition.sub),
        HirKind::Capture(capture) => has_line_end(&capture.sub),
        HirKind::Concat(parts) | HirKind::Alternation(parts) => parts.iter().any(has_line_end),
        HirKind::Empty | HirKind::Class(_) | HirKind::Look(_) => false,
    }
}

/// What the search finds in the file at `path`, if it matches. A file the walk found stops at
/// the buffer that holds its first NUL byte, as ripgrep stops at binary data; a file named as the
/// target is searched whole.
fn search_file(
    path: &Path,
    walked: bool,
    regex: &Regex,
    query: &LineQuery,
    deadline: Instant,
) -> Option<FileHits> {
    let bytes = fs::read(path).ok()?;
    if now() >= deadline {
        return None;
    }
    let bytes = decoded(bytes);
    let searched = match bytes.iter().position(|byte| *byte == 0) {
        Some(nul) if walked => {
            let start = nul / BUFFER * BUFFER;
            let end = bytes[..start]
                .iter()
                .rposition(|byte| *byte == b'\n')
                .map_or(0, |at| at + 1);
            &bytes[..end]
        }
        _ => &bytes[..],
    };
    if now() >= deadline {
        return None;
    }
    let lines = split_lines(searched, deadline)?;
    if now() >= deadline {
        return None;
    }
    let matching = matching_lines(searched, &lines, regex, query.multiline, deadline)?;
    if now() >= deadline {
        return None;
    }
    let count = matching.iter().filter(|matched| **matched).count();
    if count == 0 {
        return None;
    }
    let printed = match query.mode {
        Mode::Content => printed_lines(searched, &lines, &matching, regex, query, deadline)?,
        Mode::Files | Mode::Count => Vec::new(),
    };
    Some(FileHits {
        path: path.to_path_buf(),
        modified: fs::metadata(path)
            .ok()
            .and_then(|data| data.modified().ok()),
        count,
        lines: printed,
    })
}

/// A file's bytes as ripgrep searches them: a UTF-8 byte-order mark dropped, and UTF-16 with a
/// byte-order mark read as UTF-8.
fn decoded(bytes: Vec<u8>) -> Vec<u8> {
    let utf16 = |little: bool| {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| match little {
                true => u16::from_le_bytes(*pair),
                false => u16::from_be_bytes(*pair),
            })
            .collect();
        String::from_utf16_lossy(&units).into_bytes()
    };
    match bytes.as_slice() {
        [0xef, 0xbb, 0xbf, rest @ ..] => rest.to_vec(),
        [0xff, 0xfe, ..] => utf16(true),
        [0xfe, 0xff, ..] => utf16(false),
        _ => bytes,
    }
}

/// The byte ranges of `bytes`' lines, without their line ends; a final line end starts no line.
fn split_lines(bytes: &[u8], deadline: Instant) -> Option<Vec<(usize, usize)>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (at, byte) in bytes.iter().enumerate() {
        if at.is_multiple_of(BUFFER) && now() >= deadline {
            return None;
        }
        if *byte == b'\n' {
            lines.push((start, at));
            start = at + 1;
        }
    }
    if start < bytes.len() {
        lines.push((start, bytes.len()));
    }
    Some(lines)
}

/// The line's text as it is printed: without a CR before its LF, invalid UTF-8 replaced.
fn text_of(bytes: &[u8], (start, end): (usize, usize)) -> String {
    let line = &bytes[start..end];
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    String::from_utf8_lossy(line).into_owned()
}

/// Which lines match: each line alone, or in multiline mode every line a match spans.
fn matching_lines(
    bytes: &[u8],
    lines: &[(usize, usize)],
    regex: &Regex,
    multiline: bool,
    deadline: Instant,
) -> Option<Vec<bool>> {
    if !multiline {
        let mut matching = Vec::with_capacity(lines.len());
        for (start, end) in lines {
            if now() >= deadline {
                return None;
            }
            matching.push(regex.is_match(&bytes[*start..*end]));
        }
        return Some(matching);
    }
    let mut matching = vec![false; lines.len()];
    for found in regex.find_iter(bytes) {
        let last = found.end().saturating_sub(1).max(found.start());
        for (index, (start, end)) in lines.iter().enumerate() {
            if index.is_multiple_of(1024) && now() >= deadline {
                return None;
            }
            if *end >= found.start() && *start <= last {
                matching[index] = true;
            }
        }
    }
    Some(matching)
}

/// Content mode's lines for one file: each matching line, or with -o each non-empty match, with
/// the context asked for around them and a break between groups that are not next to each other.
fn printed_lines(
    bytes: &[u8],
    lines: &[(usize, usize)],
    matching: &[bool],
    regex: &Regex,
    query: &LineQuery,
    deadline: Instant,
) -> Option<Vec<Line>> {
    let mut shown = vec![false; lines.len()];
    for (index, _) in matching.iter().enumerate().filter(|(_, matched)| **matched) {
        if now() >= deadline {
            return None;
        }
        let first = index.saturating_sub(query.before);
        let last = index.saturating_add(query.after).min(lines.len() - 1);
        shown[first..=last].iter_mut().for_each(|line| *line = true);
    }
    let context = query.before > 0 || query.after > 0;
    let mut printed = Vec::new();
    let mut previous: Option<usize> = None;
    for (index, line) in lines.iter().enumerate() {
        if now() >= deadline {
            return None;
        }
        if !shown[index] || (query.only_matching && !matching[index]) {
            continue;
        }
        if context && previous.is_some_and(|previous| previous + 1 < index) {
            printed.push(Line::Break);
        }
        previous = Some(index);
        let number = index + 1;
        match (matching[index], query.only_matching) {
            (true, true) => printed.extend(
                regex
                    .find_iter(&bytes[line.0..line.1])
                    .take_while(|_| now() < deadline)
                    .filter(|found| !found.as_bytes().is_empty())
                    .map(|found| {
                        Line::Match(number, String::from_utf8_lossy(found.as_bytes()).into())
                    }),
            ),
            (true, false) => printed.push(Line::Match(number, text_of(bytes, *line))),
            (false, _) => printed.push(Line::Context(number, text_of(bytes, *line))),
        }
    }
    Some(printed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use std::path::PathBuf;

    /// A slow item cannot keep either listing or content search waiting after its deadline.
    #[test]
    fn a_search_deadline_returns_the_completed_items_without_waiting_for_the_next() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let (items, timed_out) = collect_before(Duration::from_millis(100), |_| {
            Ok(std::iter::once(1).chain(std::iter::once_with(|| {
                std::thread::sleep(Duration::from_secs(1));
                2
            })))
        })
        .unwrap();
        assert!(timed_out);
        assert_eq!(items, [1]);
        assert!(start.elapsed() < Duration::from_millis(700));
    }

    /// The modification-time stage reads each file's time in walk order before its deadline;
    /// at the deadline it leaves the rest without one and says it ran out (chunk-19h2agpx.js
    /// `PK`). One file needs no sort.
    #[test]
    fn the_modification_time_stage_stops_at_its_deadline() {
        let scratch = Scratch::new("search-sort-stage");
        let paths: Vec<PathBuf> = ["b.txt", r"d\A.txt", "c.txt"]
            .iter()
            .map(|name| {
                let file = scratch.0.join(name);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(&file, "x").unwrap();
                file
            })
            .collect();
        let later = Instant::now() + Duration::from_secs(60);
        let (found, ran_out) = modification_times(paths.clone(), &scratch.0, later);
        assert!(!ran_out);
        let names: Vec<&Path> = found.iter().map(|file| file.path.as_path()).collect();
        assert_eq!(names, [&paths[0], &paths[2], &paths[1]]);
        assert!(found.iter().all(|file| file.modified.is_some()));
        let (found, ran_out) = modification_times(paths.clone(), &scratch.0, Instant::now());
        assert!(ran_out);
        assert!(found.iter().all(|file| file.modified.is_none()));
        let (found, ran_out) = modification_times(paths[..1].to_vec(), &scratch.0, later);
        assert!(!ran_out);
        assert_eq!(found[0].modified, None);
    }

    /// The variables read as the comparator reads them: a switch trimmed and in any case
    /// (chunk-az1p3t6g.js `Ie`), the time limit as its integer variables are read, at least one
    /// second (chunk-9684av70.js `U.int({min:1})`, chunk-71qygjwr.js `k_`).
    #[test]
    fn the_search_variables_are_read_as_the_comparator_reads_them() {
        let options = |pairs: &[(&str, &str)]| {
            Options::from_env(|name| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_owned())
            })
        };
        let switches = options(&[
            ("RYUZI_GLOB_HIDDEN", " TRUE "),
            ("RYUZI_GLOB_NO_IGNORE", " off"),
        ]);
        assert!(switches.hidden);
        assert!(!switches.no_ignore);
        let switches = options(&[("RYUZI_GLOB_HIDDEN", "no"), ("RYUZI_GLOB_NO_IGNORE", "")]);
        assert!(!switches.hidden);
        assert!(switches.no_ignore);
        for (value, seconds) in [
            ("1", 1),
            (" 7 ", 7),
            ("+2", 2),
            ("1.5", 1),
            ("30s", 30),
            ("1e1", 10),
            ("1,000", 1000),
            ("1_000_000", 1_000_000),
            ("1,00", 1),
            ("0", 20),
            ("-3", 20),
            ("x", 20),
            ("1.5e0", 20),
            ("1,000_000", 1),
        ] {
            let timeout = options(&[("RYUZI_GLOB_TIMEOUT_SECONDS", value)]).timeout;
            assert_eq!(timeout, Duration::from_secs(seconds), "{value:?}");
        }
        let longest = options(&[("RYUZI_GLOB_TIMEOUT_SECONDS", "1e20")]).timeout;
        assert_eq!(longest, Duration::from_millis(i32::MAX as u64));
    }

    fn search(query: &LineQuery) -> Result<Vec<FileHits>, String> {
        super::search(query, Options::from_env(|_| None)).map(|result| result.items)
    }

    fn query(target: &Path, pattern: &str, mode: Mode) -> LineQuery {
        LineQuery {
            target: target.to_path_buf(),
            base: target.to_path_buf(),
            pattern: pattern.into(),
            globs: vec![],
            file_type: None,
            case_insensitive: false,
            multiline: false,
            only_matching: false,
            before: 0,
            after: 0,
            mode,
        }
    }

    /// ripgrep's parse error, quoted as it prints it (grep-tool-results-print.json, the invalid
    /// pattern case), and its glob and type errors.
    #[test]
    fn a_search_ripgrep_refuses_fails_with_its_message() {
        let scratch = Scratch::new("search-errors");
        let refused = search(&query(&scratch.0, "probe(needle", Mode::Files)).unwrap_err();
        assert_eq!(
            refused,
            "rg: regex parse error:\n    (?:probe(needle)\n    ^\nerror: unclosed group"
        );
        let glob = LineQuery {
            globs: vec!["[".into()],
            ..query(&scratch.0, "x", Mode::Files)
        };
        assert_eq!(
            search(&glob).unwrap_err(),
            "rg: error parsing glob '[': unclosed character class; missing ']'"
        );
        let kind = LineQuery {
            file_type: Some("nosuchtype".into()),
            ..query(&scratch.0, "x", Mode::Files)
        };
        assert_eq!(
            search(&kind).unwrap_err(),
            "rg: unrecognized file type: nosuchtype"
        );
    }

    /// Hidden files are searched, version control folders are not, a .gitignore applies only in
    /// a repository, and content mode gives the context and breaks asked for.
    #[test]
    #[cfg(windows)]
    fn the_walk_and_the_lines_follow_ripgrep() {
        let scratch = Scratch::new("search-walk");
        let write = |name: &str, text: &str| {
            let file = scratch.0.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        write(".hidden.txt", "needle\n");
        write("ignored.txt", "needle\n");
        write(".gitignore", "ignored.txt\n");
        write(r"repo\.git\config", "needle\n");
        write(r"repo\.gitignore", "skipped.txt\n");
        write(r"repo\skipped.txt", "needle\n");
        write(r"repo\kept.txt", "needle\n");
        write("a.txt", "one\nneedle\nthree\nfour\nfive\nneedle six\n");
        let names = |hits: Vec<FileHits>| {
            let mut names: Vec<String> = hits
                .iter()
                .map(|hit| hit.path.file_name().unwrap().to_string_lossy().into())
                .collect();
            names.sort();
            names
        };
        let found = search(&query(&scratch.0, "needle", Mode::Files)).unwrap();
        // The probe folder is not a repository, so its .gitignore does not apply; repo's does.
        assert_eq!(
            names(found),
            [".hidden.txt", "a.txt", "ignored.txt", "kept.txt"]
        );
        let content = LineQuery {
            before: 1,
            after: 0,
            target: scratch.0.join("a.txt"),
            ..query(&scratch.0, "needle", Mode::Content)
        };
        let found = search(&content).unwrap();
        assert_eq!(
            found[0].lines,
            [
                Line::Context(1, "one".into()),
                Line::Match(2, "needle".into()),
                Line::Break,
                Line::Context(5, "five".into()),
                Line::Match(6, "needle six".into()),
            ]
        );
        assert_eq!(found[0].count, 2);
        let only = LineQuery {
            only_matching: true,
            target: scratch.0.join("a.txt"),
            ..query(&scratch.0, "ne+dle", Mode::Content)
        };
        assert_eq!(
            search(&only).unwrap()[0].lines,
            [
                Line::Match(2, "needle".into()),
                Line::Match(6, "needle".into())
            ]
        );
    }

    /// Wave 9 report, finding 3 (Standards' review): a context count near the limit of a
    /// number, which Grep takes as a whole number of 0 or more, shows the lines to the file's end
    /// rather than overflowing its sum.
    #[test]
    fn a_context_count_at_the_limit_shows_the_lines_to_the_end() {
        let scratch = Scratch::new("search-context-limit");
        let file = scratch.0.join("a.txt");
        fs::write(&file, "one\nneedle\nthree\nfour\n").unwrap();
        let content = LineQuery {
            before: usize::MAX,
            after: usize::MAX,
            target: file,
            ..query(&scratch.0, "needle", Mode::Content)
        };
        assert_eq!(
            search(&content).unwrap()[0].lines,
            [
                Line::Context(1, "one".into()),
                Line::Match(2, "needle".into()),
                Line::Context(3, "three".into()),
                Line::Context(4, "four".into()),
            ]
        );
    }

    /// Glob lists files only, hidden ones too and ignored ones too, the pattern relative to the
    /// base; a pattern that leaves the base matches nothing.
    #[test]
    #[cfg(windows)]
    fn a_listing_matches_its_pattern_from_the_base() {
        let scratch = Scratch::new("search-files");
        for name in [r"g\one.txt", r"g\sub\two.md", r"g\.hidden.txt", "top.txt"] {
            let file = scratch.0.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "x").unwrap();
        }
        fs::write(scratch.0.join(".gitignore"), "g/\n").unwrap();
        let listing = |pattern: &str| {
            let mut names: Vec<PathBuf> = find_files(
                &FileQuery {
                    target: scratch.0.clone(),
                    base: scratch.0.clone(),
                    pattern: pattern.into(),
                },
                Options::from_env(|_| None),
            )
            .unwrap()
            .items
            .into_iter()
            .map(|found| found.path.strip_prefix(&scratch.0).unwrap().to_path_buf())
            .collect();
            names.sort();
            names
        };
        assert_eq!(
            listing("g/**/*"),
            [
                PathBuf::from(r"g\.hidden.txt"),
                PathBuf::from(r"g\one.txt"),
                PathBuf::from(r"g\sub\two.md")
            ]
        );
        assert_eq!(listing("*.md"), [PathBuf::from(r"g\sub\two.md")]);
        assert!(listing("../*.txt").is_empty());
    }
}
