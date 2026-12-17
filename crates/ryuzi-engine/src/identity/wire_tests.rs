use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

const HOMES: [&str; 6] = [
    "identity.rs",
    "comparator.rs",
    "adapters/output/anthropic/identity.rs",
    "adapters/output/openai/identity.rs",
    "adapters/output/antigravity/identity.rs",
    "adapters/output/opencode/identity.rs",
];

static WIRE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"CARGO_PKG_VERSION|claude-cli/|codex_cli_rs|opencode/latest|antigravity/cli"#,
        r#"|https://opencode\.ai/|Bearer public"#,
        r#"|(?i:"(?:anthropic-version"|originator"|x-stainless-|x-codex-|x-opencode-"#,
        r#"|x-session-affinity"|x-session-id"))"#
    ))
    .unwrap()
});

#[test]
fn wire_identity_stays_home() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let cli = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/cli/src");
    let mut hits = Vec::new();
    for entry in ignore::WalkBuilder::new(&root)
        .add(&cli)
        .standard_filters(false)
        .build()
    {
        let entry = entry.unwrap();
        let path = entry
            .path()
            .strip_prefix(&root)
            .or_else(|_| entry.path().strip_prefix(&cli))
            .unwrap();
        if path.extension().is_none_or(|ext| ext != "rs")
            || HOMES.iter().any(|home| path == Path::new(home))
            || path.iter().any(|part| part == "tests")
            || path
                .file_stem()
                .is_some_and(|stem| stem == "tests" || stem.to_string_lossy().ends_with("_tests"))
        {
            continue;
        }
        let source = fs::read_to_string(entry.path()).unwrap();
        if WIRE.is_match(&source) {
            for line in production_hits(&source) {
                hits.push(format!("{}:{line}", path.display()));
            }
        }
    }
    hits.sort();
    assert!(hits.is_empty(), "Misplaced wire identity in {hits:?}");
}

// Read strings as whole tokens so that URLs, braces and comment markers inside
// them cannot hide the next production item.
fn production_hits(source: &str) -> Vec<usize> {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"(?s)//[^\n]*|/\*|r#*"|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'"#,
            r"|#!?\s*\[\s*(?:test|cfg\s*\(\s*(?:test|all\s*\(\s*test\s*,[^)]*\))\s*\))\s*\]",
            r"|[{};]|CARGO_PKG_VERSION|codex_cli_rs"
        ))
        .unwrap()
    });
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/\*|\*/").unwrap());

    let mut hits = Vec::new();
    let mut test_depth = None;
    let mut offset = 0;
    while let Some(token) = TOKEN.find_at(source, offset) {
        offset = token.end();
        let text = token.as_str();
        if text == "/*" {
            let mut depth = 1;
            for marker in COMMENT.find_iter(&source[offset..]) {
                if marker.as_str() == "/*" {
                    depth += 1;
                } else {
                    depth -= 1;
                    if depth == 0 {
                        offset += marker.end();
                        break;
                    }
                }
            }
            continue;
        }
        if text.starts_with("//") {
            continue;
        }
        if text.starts_with('r') {
            let end = format!("\"{}", &text[1..text.len() - 1]);
            offset += source[offset..].find(&end).unwrap() + end.len();
        }
        if let Some(depth) = test_depth {
            test_depth = match text {
                "{" => Some(depth + 1),
                "}" if depth <= 1 => None,
                "}" => Some(depth - 1),
                ";" if depth == 0 => None,
                _ => Some(depth),
            };
        } else if text.starts_with("#!") {
            break;
        } else if text.starts_with('#') {
            test_depth = Some(0);
        } else if WIRE.is_match(&source[token.start()..offset]) {
            let before = &source[..token.start()];
            hits.push(before.bytes().filter(|&b| b == b'\n').count() + 1);
        }
    }
    hits
}

#[test]
fn guard_resumes_after_test_items() {
    let source = r##"// CARGO_PKG_VERSION
/* /* nested */ CARGO_PKG_VERSION */
#[cfg(test)] mod checks { fn check() { let _ = r#"}"#; env!("CARGO_PKG_VERSION"); } }
#[test] fn check() { env!("CARGO_PKG_VERSION"); }
#[cfg(test)] mod helpers;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const HEADER: &str = r#"x-opencode-sample"#;"##;
    assert_eq!(production_hits(source), [6, 7]);
    assert_eq!(production_hits(&source.replace('\n', "\r\n")), [6, 7]);
}
