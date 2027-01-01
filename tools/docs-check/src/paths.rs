//! Check 4: every repository path cited in `docs/` exists.

use crate::check::{fail, Failure};
use crate::files::Tree;
use crate::{parse, repo};
use std::path::Path;

/// The spec whose folder cites the old layout on purpose (R19).
const SKIPPED_SPEC: &str = "docs-restructure-parity-audit";

pub fn run(root: &Path, tree: &Tree) -> Vec<Failure> {
    let mut out = Vec::new();
    for rel in tree.files.iter().filter(|f| f.starts_with("docs/")) {
        if !rel.ends_with(".md") || in_skipped_spec(rel) {
            continue;
        }
        let Some(text) = repo::read(&root.join(rel)) else {
            continue;
        };
        for (n, line) in parse::lines(&text) {
            for target in citations(line, tree) {
                if !root.join(&target.path).exists() {
                    out.push(fail(
                        rel,
                        n,
                        4,
                        format!("`{}` does not exist", target.shown),
                    ));
                }
            }
            for link in links(line) {
                if let Some(path) = resolve(rel, &link) {
                    if !root.join(&path).exists() {
                        out.push(fail(
                            rel,
                            n,
                            4,
                            format!("link target `{link}` does not exist"),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn in_skipped_spec(rel: &str) -> bool {
    let mut parts = rel.split('/');
    parts.next();
    parts.next() == Some("specs")
        && parts
            .next()
            .and_then(repo::spec_id)
            .is_some_and(|id| id == SKIPPED_SPEC)
}

struct Cited {
    shown: String,
    path: String,
}

fn is_pattern(s: &str) -> bool {
    s.contains('<') || s.contains('*') || s.contains("...")
}

/// The backtick spans of a line that are repository paths.
fn citations(line: &str, tree: &Tree) -> Vec<Cited> {
    let mut out = Vec::new();
    for span in spans(line) {
        for part in span.split("; ") {
            let part = part.trim();
            // A proof `<file>::<function>` cites its file.
            let file = part.split("::").next().unwrap_or(part);
            if file.is_empty()
                || is_pattern(file)
                || file.chars().any(char::is_whitespace)
                || file.starts_with('/')
            {
                continue;
            }
            let path = file.trim_end_matches('/');
            let first = path.split('/').next().unwrap_or(path);
            // All citations below `.github` are left out, because one can name a workflow file
            // that a ticket still creates, or a file in a user's project, and the text alone
            // does not tell those apart from a wrong path. So a citation of a file that exists
            // there goes unchecked too.
            if path.is_empty() || first == ".github" || !tree.top.iter().any(|t| t == first) {
                continue;
            }
            out.push(Cited {
                shown: file.to_string(),
                path: path.to_string(),
            });
        }
    }
    out
}

pub(crate) fn spans(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(a) = rest.find('`') {
        let after = &rest[a + 1..];
        let Some(b) = after.find('`') else { break };
        out.push(&after[..b]);
        rest = &after[b + 1..];
    }
    out
}

/// The text of a line outside its backtick spans.
pub(crate) fn outside(line: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in line.chars() {
        if c == '`' {
            inside = !inside;
        } else if !inside {
            out.push(c);
        }
    }
    out
}

/// The link targets of a line: `](target)` and `[label]: target`.
pub(crate) fn links(line: &str) -> Vec<String> {
    let text = outside(line);
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(p) = rest.find("](") {
        let after = &rest[p + 2..];
        let end = after.find(')').unwrap_or(after.len());
        out.push(after[..end].trim().to_string());
        rest = &after[end..];
    }
    let t = text.trim_start();
    if t.starts_with('[') {
        if let Some(p) = t.find("]:") {
            out.push(t[p + 2..].trim().to_string());
        }
    }
    out
}

/// The repository path a relative link points at, or `None` when it is not checked.
fn resolve(file: &str, link: &str) -> Option<String> {
    if link.starts_with('<') || link.starts_with('/') {
        return None;
    }
    let target = link.split_whitespace().next()?;
    let target = target.split('#').next().unwrap_or("");
    if target.is_empty() || is_pattern(target) || has_scheme(target) {
        return None;
    }
    let dir = file.rsplit_once('/').map_or("", |(d, _)| d);
    Some(format!("{dir}/{target}"))
}

fn has_scheme(t: &str) -> bool {
    t.split_once(':').is_some_and(|(s, _)| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '.')
            && s.len() > 1
    })
}
