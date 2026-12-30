//! `compare-adrs`: the one-time comparison of R12. Every value of an ADR's text at
//! the base commit must appear in its current text, wherever it stands.

use crate::{oldids, paths};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// A value: its kind and its text.
type Value = (&'static str, String);

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let o = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"))
}

/// The numbers, texts in backticks, link targets and evidence ids of a text, and
/// the old ticket ids it names.
fn values(text: &str) -> BTreeSet<Value> {
    let mut out = BTreeSet::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            let t = line.trim();
            if !t.is_empty() {
                out.insert(("fenced", t.to_string()));
            }
            continue;
        }
        for s in paths::spans(line) {
            out.insert(("backtick", s.trim().to_string()));
        }
        for l in paths::links(line) {
            out.insert(("link", l));
        }
        let mut prose = paths::outside(line);
        while let Some(p) = prose.find("](") {
            let end = prose[p..].find(')').map_or(prose.len(), |e| p + e);
            prose.replace_range(p..(end + 1).min(prose.len()), " ");
        }
        for (a, b, d) in oldids::matches(&prose) {
            if d.starts_with("old ticket id") {
                out.insert(("old id", prose[a..b].to_string()));
            }
        }
        let body = prose.trim_start();
        let body = match body.split_once(". ") {
            Some((n, rest)) if !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) => rest,
            _ => body,
        };
        numbers(body, &mut out);
        evidence(body, &mut out);
    }
    out
}

fn numbers(s: &str, out: &mut BTreeSet<Value>) {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len()
            && (b[i].is_ascii_digit()
                || (b[i] == b'.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()))
        {
            i += 1;
        }
        let glued = s[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphabetic() || c == '_');
        if !glued {
            out.insert(("number", s[start..i].to_string()));
        }
    }
}

fn evidence(s: &str, out: &mut BTreeSet<Value>) {
    let lower = s.to_ascii_lowercase();
    for (a, m) in lower.match_indices("evidence") {
        let rest = s[a + m.len()..].trim_start();
        let id: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            .collect();
        let id = id.trim_end_matches(['.', '-']).to_string();
        if id.chars().any(|c| c.is_ascii_digit()) {
            out.insert(("evidence", id));
        }
    }
}

fn is_replacement(v: &Value) -> bool {
    v.0 == "old id" || !oldids::matches(&v.1).is_empty()
}

fn show(v: &Value) -> String {
    format!("{}: {}", v.0, v.1)
}

/// Prints the report; returns the exit code (0, 1) or `None` when the base cannot be read.
pub fn run(root: &Path, base: &str) -> Option<i32> {
    let listing = git(root, &["ls-tree", "--name-only", base, "docs/adr/"])?;
    if !listing.lines().any(|n| n.ends_with(".md")) {
        return None;
    }
    let (mut missing, mut replaced) = (String::new(), String::new());
    for name in listing.lines().filter(|n| n.ends_with(".md")) {
        let old = git(root, &["show", &format!("{base}:{name}")])?;
        let new = crate::repo::read(&root.join(name));
        let Some(new) = new else {
            missing.push_str(&format!("{name}\n  file missing\n"));
            continue;
        };
        let have = values(&new);
        let lacking: Vec<Value> = values(&old)
            .into_iter()
            .filter(|v| !have.contains(v))
            .collect();
        let (rep, miss): (Vec<_>, Vec<_>) = lacking.iter().partition(|v| is_replacement(v));
        if !miss.is_empty() {
            missing.push_str(&format!("{name}\n"));
            miss.iter()
                .for_each(|v| missing.push_str(&format!("  {}\n", show(v))));
        }
        if !rep.is_empty() {
            replaced.push_str(&format!("{name}\n"));
            rep.iter()
                .for_each(|v| replaced.push_str(&format!("  {}\n", show(v))));
        }
    }
    if !missing.is_empty() {
        println!("values missing from the current text:\n{missing}");
    }
    if !replaced.is_empty() {
        println!("expected replacements (old ticket ids and old paths):\n{replaced}");
    }
    Some(i32::from(!missing.is_empty()))
}
