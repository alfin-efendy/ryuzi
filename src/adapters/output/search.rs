//! The local searches of the Grep and Glob tools, run as the comparator's embedded ripgrep runs
//! them, in Ryuzi's own process with ripgrep's own libraries (ADR 0025;
//! fixtures/context/grep-tool-results-print.json, glob-tool-results-print.json): `ignore` walks
//! the folder with ripgrep's ignore files, hidden-file rule, file types and `--glob` overrides,
//! and `regex` matches with ripgrep's syntax. A search ripgrep would refuse fails with ripgrep's
//! own message.

use std::fs;
use std::path::Path;

use ignore::overrides::{Override, OverrideBuilder};
use ignore::types::TypesBuilder;
use ignore::{DirEntry, WalkBuilder};
use regex::bytes::{Regex, RegexBuilder};

use crate::application::tools::search::{
    FileHits, FileQuery, Found, Line, LineQuery, Mode, VCS_FOLDERS,
};

/// The size of the buffers ripgrep reads a file in: a NUL byte stops the search of a file it
/// walked to at the start of the buffer that holds it.
const BUFFER: usize = 64 * 1024;

/// ripgrep's message for an error, as it prints it.
fn rg(error: impl std::fmt::Display) -> String {
    format!("rg: {error}")
}

/// The files under the query's target that its pattern matches, in the order the walk finds them,
/// as `rg --files --glob {pattern} --no-ignore --hidden` lists them: no ignore file applies,
/// hidden files are listed, and links are not followed.
pub fn find_files(query: &FileQuery) -> Result<Vec<Found>, String> {
    let overrides = overrides(&query.base, &[], std::slice::from_ref(&query.pattern))?;
    let walk = WalkBuilder::new(&query.target)
        .standard_filters(false)
        .follow_links(false)
        .overrides(overrides)
        .build();
    Ok(walk
        .filter_map(Result::ok)
        .filter(is_file)
        .map(|entry| Found {
            modified: entry.metadata().ok().and_then(|data| data.modified().ok()),
            path: entry.into_path(),
        })
        .collect())
}

/// The files under (or at) the query's target whose lines match its pattern, with what its mode
/// needs, as ripgrep searches them: hidden files included, the ignore files and the version
/// control folders left out, links not followed, the type and glob filters applied.
pub fn search(query: &LineQuery) -> Result<Vec<FileHits>, String> {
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
    let regex = matcher(query)?;
    let walk = WalkBuilder::new(&query.target)
        .hidden(false)
        .follow_links(false)
        .overrides(overrides)
        .types(types)
        .build();
    Ok(walk
        .filter_map(Result::ok)
        .filter(is_file)
        .filter_map(|entry| {
            let walked = entry.depth() > 0;
            search_file(entry.path(), walked, &regex, query)
        })
        .collect())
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
fn search_file(path: &Path, walked: bool, regex: &Regex, query: &LineQuery) -> Option<FileHits> {
    let bytes = decoded(fs::read(path).ok()?);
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
    let lines = split_lines(searched);
    let matching = matching_lines(searched, &lines, regex, query.multiline);
    let count = matching.iter().filter(|matched| **matched).count();
    if count == 0 {
        return None;
    }
    let printed = match query.mode {
        Mode::Content => printed_lines(searched, &lines, &matching, regex, query),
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
fn split_lines(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (at, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            lines.push((start, at));
            start = at + 1;
        }
    }
    if start < bytes.len() {
        lines.push((start, bytes.len()));
    }
    lines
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
) -> Vec<bool> {
    if !multiline {
        return lines
            .iter()
            .map(|(start, end)| regex.is_match(&bytes[*start..*end]))
            .collect();
    }
    let mut matching = vec![false; lines.len()];
    for found in regex.find_iter(bytes) {
        let last = found.end().saturating_sub(1).max(found.start());
        for (index, (start, end)) in lines.iter().enumerate() {
            if *end >= found.start() && *start <= last {
                matching[index] = true;
            }
        }
    }
    matching
}

/// Content mode's lines for one file: each matching line, or with -o each non-empty match, with
/// the context asked for around them and a break between groups that are not next to each other.
fn printed_lines(
    bytes: &[u8],
    lines: &[(usize, usize)],
    matching: &[bool],
    regex: &Regex,
    query: &LineQuery,
) -> Vec<Line> {
    let mut shown = vec![false; lines.len()];
    for (index, _) in matching.iter().enumerate().filter(|(_, matched)| **matched) {
        let first = index.saturating_sub(query.before);
        let last = index.saturating_add(query.after).min(lines.len() - 1);
        shown[first..=last].iter_mut().for_each(|line| *line = true);
    }
    let context = query.before > 0 || query.after > 0;
    let mut printed = Vec::new();
    let mut previous: Option<usize> = None;
    for (index, line) in lines.iter().enumerate() {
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
                    .filter(|found| !found.as_bytes().is_empty())
                    .map(|found| {
                        Line::Match(number, String::from_utf8_lossy(found.as_bytes()).into())
                    }),
            ),
            (true, false) => printed.push(Line::Match(number, text_of(bytes, *line))),
            (false, _) => printed.push(Line::Context(number, text_of(bytes, *line))),
        }
    }
    printed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use std::path::PathBuf;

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

    /// Wave 9 report, finding 3 (Standards' review of P21): a context count near the limit of a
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
            let mut names: Vec<PathBuf> = find_files(&FileQuery {
                target: scratch.0.clone(),
                base: scratch.0.clone(),
                pattern: pattern.into(),
            })
            .unwrap()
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
