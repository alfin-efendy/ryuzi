//! Check 6: no old ticket id and no old documentation path outside the allowlist (R17).

use crate::check::{fail, Failure};
use crate::files::Tree;
use crate::{parse, repo};
use std::path::Path;

const OLD_PATHS: [&str; 3] = [
    concat!(".scratch", "/"),
    concat!("docs/", "plans/"),
    concat!("docs/", "agents/"),
];

struct Row {
    path: String,
    /// `None` allows the whole file or folder.
    text: Option<String>,
}

/// The allowlist rows of the root spec, and the lines they stand on.
fn allowlist(root: &Path) -> (Vec<Row>, String, Vec<usize>) {
    let Some(folder) = repo::root_folder(root) else {
        return (Vec::new(), String::new(), Vec::new());
    };
    let rel = format!("{}/spec.md", folder.rel);
    let Some(text) = repo::read(&root.join(&rel)) else {
        return (Vec::new(), rel, Vec::new());
    };
    let (mut rows, mut lines) = (Vec::new(), Vec::new());
    let mut inside = false;
    for (n, line) in parse::lines(&text) {
        if line.starts_with('#') {
            inside = line.trim_start_matches('#').trim() == "Allowlist";
            continue;
        }
        if !inside {
            continue;
        }
        let Some(c) = parse::cells(line) else {
            continue;
        };
        if c.len() < 3 {
            continue;
        }
        lines.push(n);
        if parse::is_separator(&c) || c[0] == "Path" {
            continue;
        }
        let strip = |s: &str| s.trim().trim_matches('`').to_string();
        rows.push(Row {
            path: strip(&c[0]),
            text: (c[1].trim() != "—").then(|| strip(&c[1])),
        });
    }
    (rows, rel, lines)
}

pub fn run(root: &Path, tree: &Tree) -> Vec<Failure> {
    let (rows, spec_rel, table_lines) = allowlist(root);
    let mut out = Vec::new();
    for rel in &tree.files {
        let own: Vec<&Row> = rows
            .iter()
            .filter(|r| rel == &r.path || (r.path.ends_with('/') && rel.starts_with(&r.path)))
            .collect();
        if own.iter().any(|r| r.text.is_none()) {
            continue;
        }
        let Some(text) = repo::read(&root.join(rel)) else {
            continue;
        };
        for (i, line) in text.lines().enumerate() {
            let n = i + 1;
            if rel == &spec_rel && table_lines.contains(&n) {
                continue;
            }
            let allowed: Vec<(usize, usize)> = own
                .iter()
                .filter_map(|r| r.text.as_deref())
                .flat_map(|t| line.match_indices(t).map(move |(a, m)| (a, a + m.len())))
                .collect();
            for (s, e, what) in matches(line) {
                if !allowed.iter().any(|&(a, b)| a <= s && e <= b) {
                    out.push(fail(rel, n, 6, format!("{what} is outside the allowlist")));
                }
            }
        }
    }
    out
}

/// The old ids and old paths of a line, as `(start, end, description)`.
pub(crate) fn matches(line: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let b = line.as_bytes();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    for (i, ch) in line.char_indices() {
        if ch != 'C' && ch != 'P' {
            continue;
        }
        if i + 3 > b.len() || !b[i + 1].is_ascii_digit() || !b[i + 2].is_ascii_digit() {
            continue;
        }
        if line[..i].chars().next_back().is_some_and(word)
            || line[i + 3..].chars().next().is_some_and(word)
        {
            continue;
        }
        let n = usize::from(b[i + 1] - b'0') * 10 + usize::from(b[i + 2] - b'0');
        let top = if ch == 'C' { 15 } else { 60 };
        if (1..=top).contains(&n) {
            out.push((i, i + 3, format!("old ticket id {}", &line[i..i + 3])));
        }
    }
    for p in OLD_PATHS {
        for (a, m) in line.match_indices(p) {
            out.push((a, a + m.len(), format!("old path {p}")));
        }
    }
    out
}
