use super::{Kind, Places, Rule};
use std::path::{Component, Path, PathBuf};

/// Whether a Bash rule's content has a wildcard, so that it may match text it does not spell out.
pub(super) fn has_wildcard(pattern: &str) -> bool {
    pattern.contains('*')
}

/// Whether a Bash rule's content matches one part of a command. `*` matches any text; a trailing
/// ` *` also matches the words before it alone, so `mk *` does not match `mkdir x`; a trailing
/// `:*` is the legacy prefix form.
pub(super) fn bash_matches(pattern: &str, part: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix(":*") {
        return part.starts_with(prefix);
    }
    if let Some(words) = pattern.strip_suffix(" *") {
        if wildcard(words, part) {
            return true;
        }
    }
    wildcard(pattern, part)
}

/// Whether `text` matches `pattern`, where `*` matches any run of characters.
pub(super) fn wildcard(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, t));
            p += 1;
        } else if p < pattern.len() && pattern[p] == text[t] {
            p += 1;
            t += 1;
        } else if let Some((at, matched)) = star {
            p = at + 1;
            t = matched + 1;
            star = Some((at, matched + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

/// `path` in the POSIX form a rule writes an absolute path in, `/d/…` for `D:\…`, as the Read
/// prompt's session choice names a folder (fixtures/authorization/read-outside-prompt-120x40.json:
/// '{rootPosix}/outside', the drive 'D:' as '/d').
pub fn posix_path(path: &Path) -> String {
    if cfg!(unix) && path.is_absolute() {
        return path.to_string_lossy().into_owned();
    }
    let text = path.to_string_lossy().replace('\\', "/");
    let bytes = text.as_bytes();
    match bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        true => format!(
            "/{}{}",
            char::from(bytes[0]).to_ascii_lowercase(),
            text[2..].trim_end_matches('/')
        ),
        false => text,
    }
}

/// The session rule the Read prompt's second choice adds for `folder`: a Read rule for anything
/// in it, written with its POSIX form after `/`, as the comparator writes it (static reading of
/// its bundle, chunk-7efwbsvy.js, which renders the rule as 'allow reading from {folder}').
pub fn read_folder_rule(folder: &Path) -> Rule {
    Rule {
        tool: "Read".to_owned(),
        content: Some(format!("/{}/**", posix_path(folder))),
    }
}

/// Whether a path rule's gitignore-style pattern matches `path`: `//d/…` is an absolute POSIX
/// path (a drive letter after `//` on Windows, native absolute path on Unix), `~/` the home directory, `D:/…` an
/// absolute drive path, `/` and `./` the project root, and any other pattern is relative to the
/// project root, matching at any depth when it holds no `/`. `**` matches any number of folders
/// and `*` any text within one. Absolute Unix grants preserve case and literal backslashes.
/// Deny and ask rules keep matching aliases even on case-insensitive volumes.
pub(super) fn path_matches(pattern: &str, path: &Path, places: &Places, kind: Kind) -> bool {
    if cfg!(unix) && kind == Kind::Allow && pattern.starts_with("//") {
        let target = normalize(path);
        return target.is_absolute()
            && target
                .to_str()
                .is_some_and(|s| matches_segments(pattern, s));
    }
    let forward = |path: &Path| path.to_string_lossy().replace('\\', "/");
    let pattern = pattern.replace('\\', "/");
    let root = places.working.first().map(|root| forward(root));
    let anchored = if let Some(rest) = pattern.strip_prefix("//") {
        if cfg!(unix) {
            // A pair of backslashes cannot introduce an absolute grant on Unix.
            if kind == Kind::Allow {
                return false;
            }
            format!("/{rest}")
        } else {
            let (drive, rest) = rest.split_once('/').unwrap_or((rest, ""));
            let mut letters = drive.chars();
            match (letters.next(), letters.next()) {
                (Some(letter), None) if letter.is_ascii_alphabetic() => format!("{letter}:/{rest}"),
                _ => return false,
            }
        }
    } else if let Some(rest) = pattern.strip_prefix("~/") {
        let Some(home) = &places.home else {
            return false;
        };
        format!("{}/{rest}", forward(home))
    } else if is_drive_path(&pattern) {
        pattern
    } else {
        let Some(root) = root else {
            return false;
        };
        let rest = pattern
            .strip_prefix('/')
            .or_else(|| pattern.strip_prefix("./"));
        match rest {
            Some(rest) => format!("{root}/{rest}"),
            None if pattern.trim_end_matches('/').contains('/') => format!("{root}/{pattern}"),
            None => format!("{root}/**/{pattern}"),
        }
    };
    let lower = |text: &str| text.to_lowercase();
    let pattern = lower(&anchored);
    let target = lower(&forward(&normalize(path)));
    matches_segments(&pattern, &target)
}

fn matches_segments(pattern: &str, target: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let target: Vec<&str> = target.split('/').filter(|s| !s.is_empty()).collect();
    segments_match(&pattern, &target)
}

fn is_drive_path(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/'
}

/// Whether path segments match pattern segments, `**` standing for any number of segments.
fn segments_match(pattern: &[&str], target: &[&str]) -> bool {
    match pattern.split_first() {
        None => target.is_empty(),
        Some((&"**", rest)) => (0..=target.len()).any(|at| segments_match(rest, &target[at..])),
        Some((segment, rest)) => target.split_first().is_some_and(|(first, others)| {
            segment_matches(segment, first) && segments_match(rest, others)
        }),
    }
}

/// Whether one path segment matches a pattern segment, where `*` matches any text and `?` one
/// character.
fn segment_matches(pattern: &str, segment: &str) -> bool {
    if !pattern.contains('?') {
        return wildcard(pattern, segment);
    }
    let pattern: Vec<char> = pattern.chars().collect();
    let segment: Vec<char> = segment.chars().collect();
    fn walk(p: &[char], s: &[char]) -> bool {
        match p.split_first() {
            None => s.is_empty(),
            Some(('*', rest)) => (0..=s.len()).any(|at| walk(rest, &s[at..])),
            Some(('?', rest)) => !s.is_empty() && walk(rest, &s[1..]),
            Some((c, rest)) => s.first() == Some(c) && walk(rest, &s[1..]),
        }
    }
    walk(&pattern, &segment)
}

/// Whether `path` lies in `dir`, ignoring case. An empty `dir` holds nothing.
pub(super) fn inside(path: &Path, dir: &Path) -> bool {
    let parts = |path: &Path| -> Vec<String> {
        normalize(path)
            .components()
            .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    let (path, dir) = (parts(path), parts(dir));
    !dir.is_empty() && path.len() >= dir.len() && path[..dir.len()] == dir[..]
}

/// Whether two paths name the same file, ignoring case as Windows does.
pub fn same_path(one: &Path, other: &Path) -> bool {
    let key = |path: &Path| normalize(path).to_string_lossy().to_lowercase();
    key(one) == key(other)
}

/// Whether two paths are written in the same letters, `.` and `..` taken away. Two names that
/// [`same_path`] takes for one file may be two folders, where the file system tells case apart.
pub fn same_spelling(one: &Path, other: &Path) -> bool {
    normalize(one) == normalize(other)
}

/// `path` with `.` removed and `..` taken back, without touching the filesystem.
pub(super) fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other.as_os_str()),
        }
    }
    normal
}

#[cfg(test)]
mod tests {
    use super::super::tests::places;
    use super::*;

    /// fixtures/settings/permission-rule-forms-print.json, the Bash wildcard group.
    #[test]
    fn bash_rules_match_words_prefixes_and_the_legacy_form() {
        assert!(bash_matches("mkdir *", "mkdir c09-marker"));
        assert!(bash_matches("mkdir *", "mkdir"));
        assert!(!bash_matches("mk *", "mkdir c09-marker"));
        assert!(bash_matches("mkdir*", "mkdir c09-marker"));
        assert!(bash_matches("mkdir:*", "mkdir c09-marker"));
        assert!(bash_matches("git *", "git --version"));
        assert!(bash_matches("mkdir marker", "mkdir marker"));
        assert!(!bash_matches("mkdir marker", "mkdir marker2"));
        assert!(bash_matches("npm run *:test", "npm run unit:test"));
    }

    /// fixtures/settings/permission-rule-forms-print.json, the Edit and Read groups.
    #[test]
    fn path_rules_are_gitignore_globs_from_the_project_root() {
        let places = places();
        let file = PathBuf::from(fixture_path!("ws", "src", "a.txt"));
        let matches = |pattern: &str| path_matches(pattern, &file, &places, Kind::Allow);
        assert!(matches("src/**"));
        assert!(matches("/src/**"));
        assert!(matches("./src/**"));
        assert!(matches("src/*.txt"));
        assert!(matches("**/*.txt"));
        assert!(matches("*.txt"));
        assert!(!matches("*.md"));
        assert!(matches("~/ws/src/**"));
        assert_eq!(matches("D:/p/ws/src/**"), cfg!(windows));
        assert!(matches("//d/p/ws/src/**"));
        assert!(!matches("//D:/p/ws/src/**"));
        assert!(matches("SRC/A.TXT"));
        assert!(!matches("secret/**"));
    }
}
