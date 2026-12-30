//! Check 5: the ADR numbers, lines and sections, `Superseded by` and ADR 0020.

use crate::check::{fail, Failure};
use crate::files::Tree;
use crate::{parse, repo};
use std::path::Path;

const LINES: [&str; 9] = [
    "Status",
    "Date",
    "Decided by",
    "Kind",
    "Deviates from reference",
    "Spec",
    "Amends",
    "Amended by",
    "Superseded by",
];

const SECTIONS: [&str; 5] = [
    "Context",
    "Decision",
    "Options not chosen",
    "Consequences",
    "Evidence",
];

/// R13: `apps/cli/tests/print.rs` reads the line that follows this start.
const ADR_0020_SENTENCE: &str = "The line is `";

/// `(number, repository path)` of each `docs/adr/NNNN-*.md`, in number order.
fn adrs(tree: &Tree) -> Vec<(usize, String)> {
    let mut v: Vec<(usize, String)> = tree
        .files
        .iter()
        .filter_map(|f| {
            let name = f.strip_prefix("docs/adr/")?;
            let b = name.as_bytes();
            if name.contains('/')
                || !name.ends_with(".md")
                || b.len() < 6
                || b[4] != b'-'
                || !b[..4].iter().all(u8::is_ascii_digit)
            {
                return None;
            }
            Some((name[..4].parse().ok()?, f.clone()))
        })
        .collect();
    v.sort();
    v
}

pub fn run(root: &Path, tree: &Tree) -> Vec<Failure> {
    let mut out = Vec::new();
    let mut expected = 1;
    for (n, rel) in adrs(tree) {
        if n < expected {
            out.push(fail(&rel, 1, 5, format!("ADR {n:04} is numbered twice")));
        }
        for missing in expected..n {
            out.push(fail(
                &rel,
                1,
                5,
                format!("ADR {missing:04} is missing: the numbers are consecutive"),
            ));
        }
        expected = expected.max(n + 1);
        out.extend(one(root, n, &rel));
    }
    out
}

fn one(root: &Path, n: usize, rel: &str) -> Vec<Failure> {
    let Some(text) = repo::read(&root.join(rel)) else {
        return vec![fail(rel, 1, 5, "the ADR is unreadable".into())];
    };
    let mut out = Vec::new();
    let body = parse::lines(&text);
    for key in LINES {
        let prefix = format!("- {key}:");
        let found = body.iter().find(|(_, l)| l.starts_with(&prefix));
        let Some((line, l)) = found else {
            out.push(fail(rel, 1, 5, format!("no `{key}` line")));
            continue;
        };
        if key == "Superseded by" {
            out.extend(superseded(root, rel, *line, &l[prefix.len()..]));
        }
    }
    for s in SECTIONS {
        let heading = format!("## {s}");
        if !body.iter().any(|(_, l)| l.trim_end() == heading) {
            out.push(fail(rel, 1, 5, format!("no `## {s}` section")));
        }
    }
    if n == 20 && !text.contains(ADR_0020_SENTENCE) {
        out.push(fail(
            rel,
            1,
            5,
            format!("no sentence that starts with \"{ADR_0020_SENTENCE}\" (R13)"),
        ));
    }
    out
}

fn superseded(root: &Path, rel: &str, line: usize, value: &str) -> Vec<Failure> {
    let value = value.trim();
    if value.starts_with("none") {
        return Vec::new();
    }
    let numbers: Vec<&str> = value
        .split(|c: char| !c.is_ascii_digit())
        .filter(|d| d.len() == 4)
        .collect();
    if numbers.is_empty() {
        return vec![fail(
            rel,
            line,
            5,
            format!("`Superseded by: {value}` names no ADR"),
        )];
    }
    numbers
        .iter()
        .filter(|d| !repo::adr_exists(root, d))
        .map(|d| {
            fail(
                rel,
                line,
                5,
                format!("superseded by ADR {d}, which does not exist"),
            )
        })
        .collect()
}
