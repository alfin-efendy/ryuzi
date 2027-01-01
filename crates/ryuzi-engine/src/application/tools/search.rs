//! The Grep and Glob tools (ADR 0025): the searches they ask the machine for, as the comparator's
//! embedded ripgrep runs them, and the result texts they make of what was found
//! (fixtures/context/grep-tool-results-print.json, glob-tool-results-print.json). The texts follow
//! the comparator's, read from its bundle where no fixture measures them.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};

/// What Grep reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The files with a match, most recently modified first (the default).
    Files,
    /// The matching lines and their context.
    Content,
    /// The number of matching lines in each file.
    Count,
}

/// A search of file contents, as the comparator's ripgrep runs it: `target`, a file or a folder,
/// with `--glob` patterns relative to `base`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineQuery {
    pub target: PathBuf,
    pub base: PathBuf,
    pub pattern: String,
    pub globs: Vec<String>,
    pub file_type: Option<String>,
    pub case_insensitive: bool,
    pub multiline: bool,
    pub only_matching: bool,
    pub before: usize,
    pub after: usize,
    pub mode: Mode,
}

/// A line content mode prints for a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A matching line, or with -o one match, with its line number.
    Match(usize, String),
    /// A line of context around a match.
    Context(usize, String),
    /// The break between two groups of lines that are not next to each other.
    Break,
}

/// What a search found in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHits {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
    /// The number of matching lines.
    pub count: usize,
    /// In content mode, the lines to print.
    pub lines: Vec<Line>,
}

/// A listing of files, as the comparator's `rg --files --glob {pattern}`
/// runs it: the files under `target` that `pattern` matches, relative to `base`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileQuery {
    pub target: PathBuf,
    pub base: PathBuf,
    pub pattern: String,
}

/// A file a listing found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
}

/// The items read before the search ended. A deadline may leave an incomplete result.
#[derive(Debug)]
pub struct SearchResult<T> {
    pub items: Vec<T>,
    pub timed_out: Option<Duration>,
    /// Whether the walk finished, so that every match is counted. A walk can finish and a later
    /// stage, Glob's modification times, still reach the limit.
    pub walked_all: bool,
}

impl<T> SearchResult<T> {
    pub fn complete(items: Vec<T>) -> Self {
        Self {
            items,
            timed_out: None,
            walked_all: true,
        }
    }
}

/// The comparator's walk order of a path (chunk-19h2agpx.js `TK`): in upper case, a separator
/// before every other character, compared in UTF-16 units as its strings are.
pub fn walk_key(path: &Path) -> Vec<u16> {
    path.to_string_lossy()
        .to_uppercase()
        .encode_utf16()
        .map(
            |unit| match unit == u16::from(b'\\') || unit == u16::from(b'/') {
                true => 0,
                false => unit,
            },
        )
        .collect()
}

const INCOMPLETE: &str = "The search stopped before it finished, most likely at its time limit, so these results are incomplete: more matches may exist. Search a more specific path or pattern.";

/// A search that reached its limit before returning any results is an error.
pub(super) fn timeout_error(limit: Duration) -> String {
    let seconds = limit.as_secs_f64();
    let unit = if seconds == 1.0 { "second" } else { "seconds" };
    format!("Ripgrep search timed out after {seconds} {unit}. The search may have matched files but did not complete in time. Try searching a more specific path or pattern.")
}

/// A timed-out search with results includes a notice before the normal result text.
pub(super) fn with_timeout_notice(text: String, timed_out: bool) -> String {
    if timed_out {
        format!("{INCOMPLETE}\n\n{text}")
    } else {
        text
    }
}
/// The head of a search that the search program refused before it searched: its own message
/// follows on the next line (static reading of the comparator's bundle, chunk-2xs677f6.js; the
/// invalid-pattern case of grep-tool-results-print.json).
pub const REJECTED: &str =
    "Search failed \u{2014} ripgrep rejected the pattern, glob, or file type without searching:";
/// How much of the search program's message the result keeps.
const MESSAGE_LIMIT: usize = 2000;
/// The paths a listing returns at most (glob-tool-results-print.json, the cap case).
pub const GLOB_LIMIT: usize = 100;
/// The entries Grep returns when head_limit is absent (static reading, chunk-apeq4vjx.js).
const HEAD_LIMIT: usize = 250;
/// The longest line content mode prints whole, in UTF-16 units as the comparator counts them.
const LONGEST_LINE: usize = 500;
/// The folders of version control systems Grep leaves out.
pub const VCS_FOLDERS: [&str; 6] = [".git", ".svn", ".hg", ".bzr", ".jj", ".sl"];

/// The result text of a search the search program refused, with its message trimmed.
pub fn rejected(message: &str) -> String {
    let message: String = message.trim().chars().take(MESSAGE_LIMIT).collect();
    format!("{REJECTED}\n{message}")
}

/// `path` as the results show it: relative to `cwd` when it lies in it, else in full.
pub fn shown(path: &Path, cwd: &Path) -> String {
    match path.strip_prefix(cwd) {
        Ok(relative) if relative.as_os_str().is_empty() => path.display().to_string(),
        Ok(relative) => relative.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// The patterns of Grep's `glob` input: split at whitespace, and each word at commas outside
/// braces, as the comparator splits it before it hands each to ripgrep's `--glob`.
pub fn glob_patterns(glob: &str) -> Vec<String> {
    let mut patterns = Vec::new();
    for word in glob.split_whitespace() {
        if !(word.contains('{') && word.contains('}')) {
            patterns.extend(
                word.split(',')
                    .filter(|part| !part.is_empty())
                    .map(str::to_owned),
            );
            continue;
        }
        let chars: Vec<char> = word.chars().collect();
        let (mut depth, mut start, mut at) = (0usize, 0, 0);
        while at < chars.len() {
            match chars[at] {
                // An escaped character, or on Windows only an escaped comma, is taken as it is.
                '\\' if at + 1 < chars.len() && (!cfg!(windows) || chars[at + 1] == ',') => {
                    at += 1;
                }
                // A character class is taken as it is, a ']' first in it included.
                '[' => {
                    let mut end = at + 1;
                    if matches!(chars.get(end), Some('!' | '^')) {
                        end += 1;
                    }
                    if chars.get(end) == Some(&']') {
                        end += 1;
                    }
                    while end < chars.len() && chars[end] != ']' {
                        end += 1;
                    }
                    if end < chars.len() {
                        at = end;
                    }
                }
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    patterns.push(chars[start..at].iter().collect());
                    start = at + 1;
                }
                _ => {}
            }
            at += 1;
        }
        patterns.push(chars[start..].iter().collect());
    }
    patterns.retain(|pattern| !pattern.is_empty());
    patterns
}

/// A glob that names files from the searched folder with a leading `./`, as `/` that anchors it
/// there: the comparator rewrites it so before ripgrep sees it (static reading, chunk-2xs677f6.js).
pub fn anchored(pattern: &str) -> String {
    let (negated, rest) = match pattern.strip_prefix('!') {
        Some(rest) => ("!", rest),
        None => ("", pattern),
    };
    let mut stripped = rest;
    while let Some(after) = stripped.strip_prefix("./") {
        stripped = after.trim_start_matches('/');
    }
    match stripped.len() < rest.len() && !stripped.is_empty() {
        true => format!("{negated}/{stripped}"),
        false => pattern.to_owned(),
    }
}

/// Grep's paging inputs: how many entries to return (0 for all) and how many to skip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Paging {
    pub head_limit: Option<usize>,
    pub offset: usize,
}

impl Paging {
    /// `items` from the offset, at most the limit, and the limit when it cut the list.
    fn page<T: Clone>(&self, items: &[T]) -> (Vec<T>, Option<usize>) {
        let rest = items.get(self.offset..).unwrap_or_default();
        match self.head_limit {
            Some(0) => (rest.to_vec(), None),
            limit => {
                let limit = limit.unwrap_or(HEAD_LIMIT);
                let cut = rest.len() > limit;
                (rest[..rest.len().min(limit)].to_vec(), cut.then_some(limit))
            }
        }
    }

    /// The pagination the result names: 'limit: {n}' when the limit cut the list, and
    /// 'offset: {n}' when there was one.
    fn named(&self, applied: Option<usize>) -> String {
        let mut parts = Vec::new();
        if let Some(limit) = applied {
            parts.push(format!("limit: {limit}"));
        }
        if self.offset > 0 {
            parts.push(format!("offset: {}", self.offset));
        }
        parts.join(", ")
    }
}

/// How Grep's content mode prints: whether line numbers show, and whether `target` is one file,
/// whose lines show without its path.
#[derive(Debug, Clone, Copy)]
pub struct Printing<'a> {
    pub numbers: bool,
    pub single_file: bool,
    pub context: bool,
    pub cwd: &'a Path,
}

/// Grep's result text for `hits` in `mode`, paged by `paging` (static reading of the
/// comparator's bundle, chunk-apeq4vjx.js, for what grep-tool-results-print.json does not
/// measure: paging, -o and the empty content and count results).
pub fn grep_text(mode: Mode, hits: &[FileHits], paging: Paging, printing: Printing<'_>) -> String {
    match mode {
        Mode::Files => files_text(hits, paging, printing.cwd, None),
        Mode::Content => content_text(hits, paging, printing),
        Mode::Count => count_text(hits, paging, printing.cwd),
    }
}

/// The files with a match, most recently modified first, then by name.
pub(super) fn files_text(
    hits: &[FileHits],
    paging: Paging,
    cwd: &Path,
    names: Option<&mut Vec<String>>,
) -> String {
    let mut files: Vec<&FileHits> = hits.iter().collect();
    files.sort_by(|one, other| {
        other
            .modified
            .cmp(&one.modified)
            .then_with(|| natural(&one.path, &other.path))
    });
    let (page, applied) = paging.page(&files);
    let named = paging.named(applied);
    if page.is_empty() {
        return match paging.offset > 0 && !files.is_empty() {
            true => {
                format!("No entries at this offset. [Showing results with pagination = {named}]")
            }
            false => "No files found".to_owned(),
        };
    }
    let noun = if page.len() == 1 { "file" } else { "files" };
    let named = match named.is_empty() {
        true => String::new(),
        false => format!(" {named}"),
    };
    let mut text = format!("Found {} {noun}{named}", page.len());
    let mut names = names;
    for file in page {
        text.push('\n');
        let name = shown(&file.path, cwd);
        text.push_str(&name);
        if let Some(names) = &mut names {
            names.push(name);
        }
    }
    text
}

/// The comparator's tie order for files modified at the same moment: by name, ignoring case
/// first, as its locale comparison does, then exactly.
fn natural(one: &Path, other: &Path) -> Ordering {
    let (one, other) = (one.to_string_lossy(), other.to_string_lossy());
    one.to_lowercase()
        .cmp(&other.to_lowercase())
        .then_with(|| one.cmp(&other))
}

/// The comparator's path order: its paths compared as text, so that a separator sorts as the
/// character it is.
fn by_path(one: &Path, other: &Path) -> Ordering {
    one.to_string_lossy().cmp(&other.to_string_lossy())
}

/// The matching lines in path order, with context, breaks and the pagination note.
fn content_text(hits: &[FileHits], paging: Paging, printing: Printing<'_>) -> String {
    let mut files: Vec<&FileHits> = hits.iter().filter(|file| !file.lines.is_empty()).collect();
    files.sort_by(|one, other| by_path(&one.path, &other.path));
    let mut lines: Vec<String> = Vec::new();
    for file in files {
        if printing.context && !lines.is_empty() {
            lines.push("--".to_owned());
        }
        let path = shown(&file.path, printing.cwd);
        for line in &file.lines {
            let (number, separator, text, kind) = match line {
                Line::Match(number, text) => (*number, ':', text, "matching"),
                Line::Context(number, text) => (*number, '-', text, "context"),
                Line::Break => {
                    lines.push("--".to_owned());
                    continue;
                }
            };
            let text = match text.encode_utf16().count() > LONGEST_LINE {
                true => format!("[Omitted long {kind} line]"),
                false => text.clone(),
            };
            let numbered = match printing.numbers {
                true => format!("{number}{separator}{text}"),
                false => text,
            };
            lines.push(match printing.single_file {
                true => numbered,
                false => format!("{path}{separator}{numbered}"),
            });
        }
    }
    let total = lines.len();
    let (page, applied) = paging.page(&lines);
    let text = match page.is_empty() {
        true if paging.offset > 0 && total > 0 => "No entries at this offset".to_owned(),
        true => "No matches found".to_owned(),
        false => page.join("\n"),
    };
    let named = paging.named(applied);
    match named.is_empty() {
        true => text,
        false => format!("{text}\n\n[Showing results with pagination = {named}]"),
    }
}

/// The files that content or count mode lists, in its path order, before paging.
pub(super) fn matched_names(mode: Mode, hits: &[FileHits], cwd: &Path) -> Vec<String> {
    let mut files: Vec<&FileHits> = hits
        .iter()
        .filter(|file| match mode {
            Mode::Count => file.count > 0,
            _ => !file.lines.is_empty(),
        })
        .collect();
    files.sort_by(|one, other| by_path(&one.path, &other.path));
    files.iter().map(|file| shown(&file.path, cwd)).collect()
}

/// The per-file counts in path order, a blank line and the summary over every file.
fn count_text(hits: &[FileHits], paging: Paging, cwd: &Path) -> String {
    let mut files: Vec<&FileHits> = hits.iter().filter(|file| file.count > 0).collect();
    files.sort_by(|one, other| by_path(&one.path, &other.path));
    let lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}:{}", shown(&file.path, cwd), file.count))
        .collect();
    let (page, applied) = paging.page(&lines);
    let matches: usize = files.iter().map(|file| file.count).sum();
    let text = match page.is_empty() {
        true if matches > 0 => "No entries at this offset".to_owned(),
        true => "No matches found".to_owned(),
        false => page.join("\n"),
    };
    let occurrences = if matches == 1 {
        "occurrence"
    } else {
        "occurrences"
    };
    let noun = if files.len() == 1 { "file" } else { "files" };
    let named = paging.named(applied);
    let named = match named.is_empty() {
        true => String::new(),
        false => format!(" with pagination = {named}"),
    };
    format!(
        "{text}\n\nFound {matches} total {occurrences} across {} {noun}.{named}",
        files.len()
    )
}

/// Glob's result text: the files found, least recently modified first in the order found, at
/// most [`GLOB_LIMIT`] of them, then the notice that counts the rest.
#[cfg(test)]
fn glob_text(found: Vec<Found>, cwd: &Path) -> String {
    glob_listing(found, cwd, None, true)
}

/// Glob's result text. `walked_all` says whether the count is complete: a walk that stopped at
/// the limit says only that there are more matches than it found.
pub(super) fn glob_listing(
    mut found: Vec<Found>,
    cwd: &Path,
    names: Option<&mut Vec<String>>,
    walked_all: bool,
) -> String {
    if found.is_empty() {
        return "No files found".to_owned();
    }
    // Files modified at the same time are in walk order
    // (fixtures/context/glob-tool-results-more-print.json, equal modification times), and files
    // the modification-time stage did not reach come last.
    found.sort_by_cached_key(|file| (file.modified.is_none(), file.modified, walk_key(&file.path)));
    let total = found.len();
    let mut lines: Vec<String> = found
        .iter()
        .take(GLOB_LIMIT)
        .map(|file| shown(&file.path, cwd))
        .collect();
    if let Some(names) = names {
        names.clone_from(&lines);
    }
    if total > GLOB_LIMIT {
        let notice = if !walked_all {
            format!("(Showing the first {GLOB_LIMIT} files; there are more than {total} matches. Narrow the pattern or path to see the rest.)")
        } else {
            format!(
                "(Showing {GLOB_LIMIT} of {total} matching files; {} more are not listed. Narrow \
                 the pattern or path to see the rest.)",
                total - GLOB_LIMIT
            )
        };
        lines.push(notice);
    }
    lines.join("\n")
}

/// A Glob pattern whose leading folders repeat the last folders of `path`, as the comparator
/// rewrites it: the folders it drops, and the rest anchored at `path` ('/' first). The longest
/// repeat wins, matched exactly; none when the pattern starts with no such folders (static
/// reading of the comparator's Glob tool, chunk-apeq4vjx.js;
/// fixtures/context/glob-tool-results-more-print.json).
pub fn repeated_folders(pattern: &str, path: &Path) -> Option<(Vec<String>, String)> {
    let parts: Vec<&str> = pattern.split('/').collect();
    let literal = parts[..parts.len() - 1]
        .iter()
        .take_while(|part| !part.is_empty() && !part.contains(['*', '?', '[', ']', '{', '}', '!']))
        .count();
    let path = path.to_string_lossy();
    let folders: Vec<&str> = path
        .split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    (1..=literal).rev().find_map(|count| {
        let tail = &folders[folders.len().checked_sub(count)?..];
        (parts[..count] == *tail).then(|| {
            let dropped = parts[..count].iter().map(|part| part.to_string()).collect();
            (dropped, format!("/{}", parts[count..].join("/")))
        })
    })
}

/// Grep's alias inputs, read as the comparator reads them before it checks a call: `file_path`
/// as `path`, `-l` and `-c` as their output modes, and `-r` dropped, each where it does not
/// contradict the input; with the note the result then ends with. None when the input has no
/// alias to read (static reading, chunk-apeq4vjx.js; fixtures/context/
/// grep-tool-results-more-print.json, the alias cases).
pub fn grep_aliases(input: &Map<String, Value>) -> Option<(Map<String, Value>, String)> {
    let mut input = input.clone();
    let mut notes = Vec::new();
    if let Some(Value::String(given)) = input.get("file_path").cloned() {
        let absent = !input.contains_key("path");
        if !given.is_empty() && (absent || input.get("path") == Some(&Value::String(given.clone())))
        {
            input.shift_remove("file_path");
            input.insert("path".into(), Value::String(given));
            let read = match absent {
                true => "`file_path` was read as `path`.",
                false => "`file_path` repeated `path` and was ignored.",
            };
            notes.push(format!(
                "Grep's parameter for where to search is named `path`. {read}"
            ));
        }
    }
    for (flag, mode) in [("-l", "files_with_matches"), ("-c", "count")] {
        if switch(&input, flag) != Some(true) {
            continue;
        }
        let absent = !input.contains_key("output_mode");
        if absent || input.get("output_mode").and_then(Value::as_str) == Some(mode) {
            input.shift_remove(flag);
            input.insert("output_mode".into(), Value::String(mode.into()));
            notes.push(match absent {
                true => format!(
                    "`{flag}` is not a Grep parameter and was read as `output_mode: \"{mode}\"`."
                ),
                false => format!("`{flag}` repeated `output_mode` and was ignored."),
            });
        }
    }
    if switch(&input, "-r") == Some(true) {
        input.shift_remove("-r");
        notes.push("`-r` was ignored: Grep always searches a directory recursively.".into());
    }
    (!notes.is_empty()).then(|| (input, format!("Note: {}", notes.join(" "))))
}

/// A Grep input number: an integer, or a string that spells one, as the comparator's schema
/// takes them.
pub fn number(input: &Map<String, Value>, key: &str) -> Option<Result<u64, String>> {
    let value = input.get(key)?;
    let parsed = match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    };
    Some(parsed.ok_or_else(|| value.to_string()))
}

/// A Grep input switch: a boolean, or the strings 'true' and 'false'.
pub fn switch(input: &Map<String, Value>, key: &str) -> Option<bool> {
    match input.get(key)? {
        Value::Bool(on) => Some(*on),
        Value::String(text) if text == "true" => Some(true),
        Value::String(text) if text == "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[cfg(windows)]
    fn hits(path: &str, seconds: u64, lines: Vec<Line>) -> FileHits {
        let count = lines
            .iter()
            .filter(|line| matches!(line, Line::Match(..)))
            .count();
        FileHits {
            path: PathBuf::from(path),
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)),
            count,
            lines,
        }
    }

    fn cwd() -> PathBuf {
        PathBuf::from(r"D:\p\ws")
    }

    #[cfg(windows)]
    fn printing(cwd: &Path) -> Printing<'_> {
        Printing {
            numbers: true,
            single_file: false,
            context: false,
            cwd,
        }
    }

    /// grep-tool-results-print.json, the order cases: files most recently modified first;
    /// content and count in path order.
    #[test]
    #[cfg(windows)]
    fn files_go_newest_first_and_lines_in_path_order() {
        let found = [
            hits(
                r"D:\p\ws\src\alpha.rs",
                300,
                vec![Line::Match(2, "a".into())],
            ),
            hits(
                r"D:\p\ws\src\beta.py",
                100,
                vec![Line::Match(3, "b".into()), Line::Match(6, "c".into())],
            ),
            hits(
                r"D:\p\ws\docs\gamma.md",
                200,
                vec![Line::Match(3, "g".into())],
            ),
        ];
        let cwd = cwd();
        assert_eq!(
            grep_text(Mode::Files, &found, Paging::default(), printing(&cwd)),
            "Found 3 files\nsrc\\alpha.rs\ndocs\\gamma.md\nsrc\\beta.py"
        );
        assert_eq!(
            grep_text(Mode::Content, &found, Paging::default(), printing(&cwd)),
            "docs\\gamma.md:3:g\nsrc\\alpha.rs:2:a\nsrc\\beta.py:3:b\nsrc\\beta.py:6:c"
        );
        assert_eq!(
            grep_text(Mode::Count, &found, Paging::default(), printing(&cwd)),
            "docs\\gamma.md:1\nsrc\\alpha.rs:1\nsrc\\beta.py:2\n\nFound 4 total occurrences \
             across 3 files."
        );
        assert_eq!(
            grep_text(Mode::Files, &[], Paging::default(), printing(&cwd)),
            "No files found"
        );
        assert_eq!(
            grep_text(Mode::Content, &[], Paging::default(), printing(&cwd)),
            "No matches found"
        );
        assert_eq!(
            grep_text(Mode::Count, &[], Paging::default(), printing(&cwd)),
            "No matches found\n\nFound 0 total occurrences across 0 files."
        );
    }

    /// Paging cuts the list and names the limit it applied and the offset; a long line is left
    /// out with the comparator's note; one file's lines show without its path.
    #[test]
    #[cfg(windows)]
    fn paging_long_lines_and_one_file() {
        let cwd = cwd();
        let many: Vec<FileHits> = (0..5)
            .map(|n| {
                hits(
                    &format!(r"D:\p\ws\f{n}.txt"),
                    n,
                    vec![Line::Match(1, "x".into())],
                )
            })
            .collect();
        let paging = Paging {
            head_limit: Some(2),
            offset: 1,
        };
        assert_eq!(
            grep_text(Mode::Files, &many, paging, printing(&cwd)),
            "Found 2 files limit: 2, offset: 1\nf3.txt\nf2.txt"
        );
        assert_eq!(
            grep_text(Mode::Content, &many, paging, printing(&cwd)),
            "f1.txt:1:x\nf2.txt:1:x\n\n[Showing results with pagination = limit: 2, offset: 1]"
        );
        let all = Paging {
            head_limit: Some(0),
            offset: 0,
        };
        assert_eq!(
            grep_text(Mode::Files, &many, all, printing(&cwd))
                .lines()
                .count(),
            6
        );
        let long = hits(
            r"D:\p\ws\long.txt",
            1,
            vec![
                Line::Context(1, "c".repeat(501)),
                Line::Match(2, "m".repeat(501)),
                Line::Break,
                Line::Match(9, "short".into()),
            ],
        );
        let one = Printing {
            single_file: true,
            context: true,
            ..printing(&cwd)
        };
        assert_eq!(
            grep_text(Mode::Content, &[long], Paging::default(), one),
            "1-[Omitted long context line]\n2:[Omitted long matching line]\n--\n9:short"
        );
    }

    #[test]
    fn globs_split_at_whitespace_and_commas_outside_braces() {
        assert_eq!(glob_patterns("*.py"), ["*.py"]);
        assert_eq!(glob_patterns("*.js,*.ts  *.md"), ["*.js", "*.ts", "*.md"]);
        assert_eq!(glob_patterns("*.{ts,tsx},*.md"), ["*.{ts,tsx}", "*.md"]);
        assert_eq!(glob_patterns(""), Vec::<String>::new());
        assert_eq!(anchored("./src/*.rs"), "/src/*.rs");
        assert_eq!(anchored("!./target"), "!/target");
        assert_eq!(anchored("src/*.rs"), "src/*.rs");
    }

    /// glob-tool-results-print.json: least recently modified first; past 100 the notice.
    #[test]
    fn glob_lists_oldest_first_and_counts_what_it_leaves_out() {
        let cwd = cwd();
        let found = |name: &str, seconds: u64| Found {
            path: cwd.join(name),
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)),
        };
        assert_eq!(
            glob_text(vec![found(r"g\one.txt", 3), found(r"g\two.txt", 1)], &cwd),
            "g\\two.txt\ng\\one.txt"
        );
        assert_eq!(glob_text(vec![], &cwd), "No files found");
        let many: Vec<Found> = (1..=150).map(|n| found(&format!("f{n:03}"), n)).collect();
        let text = glob_text(many, &cwd);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 101);
        assert_eq!(lines[99], "f100");
        assert_eq!(
            lines[100],
            "(Showing 100 of 150 matching files; 50 more are not listed. Narrow the pattern or \
             path to see the rest.)"
        );
    }

    /// The order of the comparator's modification-time stage (chunk-19h2agpx.js `TK`, `Jvd`):
    /// files without a time last, files of one time in its walk order (upper case, a separator
    /// first). A walk that finished counts every match even when the stage ran out of time
    /// (search-timeout-print.json, the matching Glob).
    #[test]
    fn glob_orders_as_the_modification_time_stage_does() {
        let cwd = cwd();
        let found = |name: &str, seconds: Option<u64>| Found {
            path: cwd.join(name),
            modified: seconds.map(|seconds| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)),
        };
        let listed = vec![
            found("late.txt", None),
            found("_x.txt", Some(1)),
            found("B.txt", Some(1)),
            found("a.txt", Some(1)),
            found("old.txt", Some(0)),
            found("early.txt", None),
        ];
        assert_eq!(
            glob_text(listed, &cwd),
            "old.txt\na.txt\nB.txt\n_x.txt\nearly.txt\nlate.txt"
        );
        let many: Vec<Found> = (1..=150)
            .map(|n| found(&format!("f{n:03}"), None))
            .collect();
        let text = glob_listing(many, &cwd, None, true);
        assert_eq!(
            text.lines().last().unwrap(),
            "(Showing 100 of 150 matching files; 50 more are not listed. Narrow the pattern or \
             path to see the rest.)"
        );
    }

    #[test]
    fn a_refused_search_quotes_the_programs_message() {
        assert_eq!(
            rejected("rg: regex parse error:\n    (?:a(b)\n    ^\nerror: unclosed group\n"),
            "Search failed \u{2014} ripgrep rejected the pattern, glob, or file type without \
             searching:\nrg: regex parse error:\n    (?:a(b)\n    ^\nerror: unclosed group"
        );
    }
}
