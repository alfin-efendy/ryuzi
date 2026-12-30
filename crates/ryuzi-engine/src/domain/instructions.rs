//! The rules for reading an instruction file's text (ADR 0026, ADR 0043): which `@path` imports it
//! makes, what of it is sent, which paths a scoped rule covers, and how an import's path resolves
//! (fixtures/context/imports-and-rules-print.json and import-paths-and-cycles-print.json).

use std::path::{Path, PathBuf};

/// How deep imports are followed: the file a source names is at depth 0, and a file at depth 4
/// is loaded but its imports are not (imports-and-rules-print.json, the chain).
pub const IMPORT_DEPTH: usize = 4;

/// The import paths of `text` in order of appearance: an '@' at the start of a line or after
/// whitespace, then the characters up to whitespace or a backslash that does not escape a space,
/// with a '#' fragment dropped. Imports in fenced or indented code, in a code span and in a
/// block-level HTML comment are not followed.
pub fn imports(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in prose_lines(text) {
        for span in outside_code_spans(line) {
            found.extend(at_paths(&span));
        }
    }
    found
}

/// `text` as it is sent: without its block-level HTML comments and the blank lines after each.
pub fn without_comments(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut lines = text.split_inclusive('\n').peekable();
    let mut fence: Option<String> = None;
    while let Some(line) = lines.next() {
        if let Some(open) = &fence {
            if is_fence_close(line, open) {
                fence = None;
            }
            kept.push_str(line);
            continue;
        }
        if let Some(open) = fence_open(line) {
            fence = Some(open);
            kept.push_str(line);
            continue;
        }
        if starts_comment(line) {
            let mut current = line;
            while !current.contains("-->") {
                match lines.next() {
                    Some(next) => current = next,
                    None => break,
                }
            }
            while lines.peek().is_some_and(|next| next.trim().is_empty()) {
                lines.next();
            }
            continue;
        }
        kept.push_str(line);
    }
    kept
}

/// Where an import's `path` points from the folder `base` of the file that makes it: a '~' path
/// from `home`, an absolute path as it is, and any other path from `base`.
pub fn resolve(path: &str, base: &Path, home: Option<&Path>) -> Option<PathBuf> {
    if path == "~" || path.starts_with("~/") || path.starts_with("~\\") {
        let home = home?;
        return Some(match path.get(2..) {
            Some(rest) if !rest.is_empty() => home.join(rest),
            _ => home.to_path_buf(),
        });
    }
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let rooted = |at: usize| matches!(bytes.get(at), Some(b'/' | b'\\'));
    if rooted(0) || (drive && rooted(2)) {
        return Some(PathBuf::from(path));
    }
    Some(base.join(path))
}

/// The `paths` globs of a rule's front matter, as a list of '- item' lines or one comma-separated
/// value, and the text after the front matter; `None` when the rule has no `paths`, so that it
/// loads at start.
pub fn scoped(text: &str) -> Option<(Vec<String>, String)> {
    let text = text.replace("\r\n", "\n");
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---")?;
    let head = &rest[..end];
    let after = &rest[end + 4..];
    let body = after.split_once('\n').map_or("", |(_, body)| body);
    let mut globs = Vec::new();
    let mut in_paths = false;
    for line in head.lines() {
        let trimmed = line.trim();
        if let Some(value) = trimmed.strip_prefix("paths:") {
            in_paths = true;
            globs.extend(
                value
                    .split(',')
                    .map(unquote)
                    .filter(|glob| !glob.is_empty()),
            );
        } else if in_paths && trimmed.starts_with("- ") {
            globs.push(unquote(&trimmed[2..]));
        } else if !line.starts_with(' ') {
            in_paths = false;
        }
    }
    (!globs.is_empty()).then(|| (globs, body.to_owned()))
}

/// Whether `glob` matches `path`, a path relative to the rule's base with '/' separators: '**'
/// matches any number of folders, '*' anything but '/', and '?' one character other than '/'.
/// Letters are compared without case, as Windows names files.
pub fn glob_matches(glob: &str, path: &str) -> bool {
    let glob: Vec<char> = glob.to_lowercase().chars().collect();
    let path: Vec<char> = path.to_lowercase().replace('\\', "/").chars().collect();
    matches(&glob, &path)
}

fn matches(glob: &[char], path: &[char]) -> bool {
    match glob {
        [] => path.is_empty(),
        ['*', '*', '/', rest @ ..] => {
            matches(rest, path)
                || (0..path.len())
                    .filter(|&at| path[at] == '/')
                    .any(|at| matches(rest, &path[at + 1..]))
        }
        ['*', '*', rest @ ..] => (0..=path.len()).any(|at| matches(rest, &path[at..])),
        ['*', rest @ ..] => (0..=path.len())
            .take_while(|&at| at == 0 || path[at - 1] != '/')
            .any(|at| matches(rest, &path[at..])),
        ['?', rest @ ..] => path.first().is_some_and(|c| *c != '/') && matches(rest, &path[1..]),
        [c, rest @ ..] => path.first() == Some(c) && matches(rest, &path[1..]),
    }
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|inner| inner.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    value.to_owned()
}

/// The lines of `text` that are prose: not in a fenced code block, not an indented code line
/// after a blank line or another code line, and not in a block-level HTML comment.
fn prose_lines(text: &str) -> Vec<&str> {
    let mut prose = Vec::new();
    let mut fence: Option<String> = None;
    let mut comment = false;
    // Whether the previous line was blank or code, so that an indented line is code.
    let mut after_break = true;
    for line in text.lines() {
        if let Some(open) = &fence {
            if is_fence_close(line, open) {
                fence = None;
            }
            continue;
        }
        if comment {
            comment = !line.contains("-->");
            continue;
        }
        if let Some(open) = fence_open(line) {
            fence = Some(open);
            after_break = true;
            continue;
        }
        if starts_comment(line) {
            comment = !line.contains("-->");
            continue;
        }
        if line.trim().is_empty() {
            after_break = true;
            continue;
        }
        let indented = line.starts_with("    ") || line.starts_with('\t');
        if indented && after_break {
            continue;
        }
        after_break = false;
        prose.push(line);
    }
    prose
}

/// The fence a line opens: three or more backquotes or tildes after at most three spaces.
fn fence_open(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    for mark in ['`', '~'] {
        let run = rest.chars().take_while(|c| *c == mark).count();
        if run >= 3 {
            return Some(mark.to_string().repeat(run));
        }
    }
    None
}

fn is_fence_close(line: &str, open: &str) -> bool {
    let trimmed = line.trim();
    let mark = open.chars().next().unwrap_or('`');
    trimmed.len() >= open.len() && trimmed.chars().all(|c| c == mark)
}

/// Whether a line starts a block-level HTML comment: '<!--' after at most three spaces.
fn starts_comment(line: &str) -> bool {
    let indent = line.len() - line.trim_start_matches(' ').len();
    indent <= 3 && line[indent..].starts_with("<!--")
}

/// The parts of `line` outside its code spans: a run of backquotes opens a span that the next
/// run of the same length closes.
fn outside_code_spans(line: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let chars: Vec<char> = line.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] != '`' {
            parts.last_mut().unwrap().push(chars[at]);
            at += 1;
            continue;
        }
        let run = chars[at..].iter().take_while(|c| **c == '`').count();
        let mut close = None;
        let mut look = at + run;
        while look < chars.len() {
            if chars[look] == '`' {
                let other = chars[look..].iter().take_while(|c| **c == '`').count();
                if other == run {
                    close = Some(look);
                    break;
                }
                look += other;
            } else {
                look += 1;
            }
        }
        match close {
            Some(close) => {
                at = close + run;
                parts.push(String::new());
            }
            None => {
                parts
                    .last_mut()
                    .unwrap()
                    .extend(std::iter::repeat_n('`', run));
                at += run;
            }
        }
    }
    parts
}

/// The '@' paths of a piece of prose.
fn at_paths(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    for (at, c) in chars.iter().enumerate() {
        if *c != '@' || (at > 0 && !chars[at - 1].is_whitespace()) {
            continue;
        }
        let mut path = String::new();
        let mut look = at + 1;
        while look < chars.len() {
            match chars[look] {
                '\\' if chars.get(look + 1) == Some(&' ') => {
                    path.push(' ');
                    look += 2;
                }
                '\\' => break,
                c if c.is_whitespace() => break,
                c => {
                    path.push(c);
                    look += 1;
                }
            }
        }
        let path = path.split('#').next().unwrap_or_default();
        if !path.is_empty() && !path.starts_with('@') {
            found.push(path.to_owned());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_skip_code_comments_and_fragments() {
        let text = "Relative import: @docs/extra.md\nMissing: @missing.md\nIn a code span: \
                    `@docs/incode.md`\n\n```\nFenced import: @docs/fenced.md\n```\n\n    \
                    Indented import: @docs/indented.md\n\n<!-- Comment import: @docs/comment.md \
                    -->\n\nFragment import: @docs/fragment.md#section\nMail a@b.c\n";
        assert_eq!(
            imports(text),
            ["docs/extra.md", "missing.md", "docs/fragment.md"]
        );
        assert_eq!(imports(r"Back: @D:\ws\docs\abs-back.md"), ["D:"]);
        assert_eq!(
            imports("@./docs/dot.md @~/t.md"),
            ["./docs/dot.md", "~/t.md"]
        );
    }

    #[test]
    fn a_block_comment_and_the_blank_lines_after_it_are_not_sent() {
        let text = "a\n\n```\n<!-- kept in code -->\n```\n\n<!-- gone -->\n\nb\n";
        assert_eq!(
            without_comments(text),
            "a\n\n```\n<!-- kept in code -->\n```\n\nb\n"
        );
        assert_eq!(without_comments("<!--\nmulti\n-->\nc\n"), "c\n");
    }

    #[test]
    #[cfg(windows)]
    fn import_paths_resolve_from_the_importing_folder_the_home_or_as_absolute() {
        let base = Path::new(r"D:\w");
        let home = Some(Path::new(r"D:\h"));
        assert_eq!(
            resolve("docs/x.md", base, home),
            Some(base.join("docs/x.md"))
        );
        assert_eq!(
            resolve("~/t.md", base, home),
            Some(PathBuf::from(r"D:\h\t.md"))
        );
        assert_eq!(
            resolve("D:/o/abs.md", base, home),
            Some(PathBuf::from("D:/o/abs.md"))
        );
        assert_eq!(resolve("D:", base, home), Some(base.join("D:")));
    }

    #[test]
    fn scoped_rules_name_their_globs_and_lose_their_front_matter() {
        let rule = "---\npaths:\n  - \"src/**/*.rs\"\n---\nbody\n";
        assert_eq!(
            scoped(rule),
            Some((vec!["src/**/*.rs".to_owned()], "body\n".to_owned()))
        );
        assert_eq!(
            scoped("---\npaths: a/*.md, b/**\n---\nx\n").map(|(globs, _)| globs),
            Some(vec!["a/*.md".to_owned(), "b/**".to_owned()])
        );
        assert_eq!(scoped("---\nname: x\n---\nbody\n"), None);
        assert_eq!(scoped("plain\n"), None);
    }

    #[test]
    fn globs_match_folders_names_and_characters() {
        assert!(glob_matches("src/**/*.rs", "src/lib.rs"));
        assert!(glob_matches("src/**/*.rs", "src/a/b/main.rs"));
        assert!(!glob_matches("src/**/*.rs", "lib.rs"));
        assert!(!glob_matches("*.rs", "src/lib.rs"));
        assert!(glob_matches("SRC/?ib.rs", "src/lib.rs"));
        assert!(glob_matches("docs/**", "docs/a/b.md"));
    }
}
