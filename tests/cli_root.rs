//! Root help, its short aliases, version precedence and parser errors, checked against the C01
//! fixtures.

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

#[test]
fn root_help_in_a_fresh_pipe() {
    let fixture = fixture("root-help.json");
    let output = common::run_in_fresh_pipe(&strings(&fixture, "argv"));

    assert_status_and_stderr(&output, &fixture);
    assert_text(&output.stdout, &fixture_lines(&fixture));
}

#[test]
fn short_aliases_in_a_fresh_pipe() {
    let short_help = fixture("short-help.json");
    let output = common::run_in_fresh_pipe(&strings(&short_help, "argv"));
    assert_status_and_stderr(&output, &short_help);
    let long_help = fixture(&string(&short_help, "stdoutSameAsFixture"));
    assert_text(&output.stdout, &fixture_lines(&long_help));

    let short_version = fixture("short-version.json");
    let output = common::run_in_fresh_pipe(&strings(&short_version, "argv"));
    assert_status_and_stderr(&output, &short_version);
    let expected = string(&short_version, "stdoutUtf8Template")
        .replace("{packageVersion}", env!("CARGO_PKG_VERSION"));
    assert_text(&output.stdout, &expected);
}

#[test]
fn missing_model_value_in_a_fresh_pipe() {
    let fixture = fixture("missing-model-value.json");
    let output = common::run_in_fresh_pipe(&strings(&fixture, "argv"));

    assert_status_and_stderr(&output, &fixture);
    assert_text(&output.stdout, &string(&fixture, "stdoutUtf8"));
}

#[test]
fn version_then_help_in_a_fresh_pipe() {
    assert_version_query("version-then-help.json");
}

#[test]
fn help_then_version_in_a_fresh_pipe() {
    assert_version_query("help-then-version.json");
}

#[test]
fn version_extra_operand_in_a_fresh_pipe() {
    assert_version_query("version-extra-operand.json");
}

#[test]
fn unknown_option_in_a_fresh_pipe() {
    assert_parser_error("unknown-option.json");
}

#[test]
fn missing_output_format_value_in_a_fresh_pipe() {
    assert_parser_error("missing-output-format-value.json");
}

/// Runs a fixture's argv and expects the version line its template records, and nothing else.
fn assert_version_query(name: &str) {
    let fixture = fixture(name);
    let output = common::run_in_fresh_pipe(&strings(&fixture, "argv"));

    assert_status_and_stderr(&output, &fixture);
    let expected = string(&fixture, "stdoutUtf8Template")
        .replace("{packageVersion}", env!("CARGO_PKG_VERSION"));
    assert_text(&output.stdout, &expected);
}

/// Runs a fixture's argv and expects its diagnostic on stderr and its recorded stdout.
fn assert_parser_error(name: &str) {
    let fixture = fixture(name);
    let output = common::run_in_fresh_pipe(&strings(&fixture, "argv"));

    assert_status_and_stderr(&output, &fixture);
    assert_text(&output.stdout, &string(&fixture, "stdoutUtf8"));
}

fn assert_status_and_stderr(output: &Output, fixture: &str) {
    assert_eq!(output.status.code(), Some(integer(fixture, "exitCode")));
    assert_text(&output.stderr, &string(fixture, "stderrUtf8"));
}

/// Compares a captured stream with the expected text, naming the first line that differs.
fn assert_text(actual: &[u8], expected: &str) {
    let actual = String::from_utf8(actual.to_vec()).expect("UTF-8 output");
    for (number, (actual, expected)) in actual.split('\n').zip(expected.split('\n')).enumerate() {
        assert_eq!(actual, expected, "line {}", number + 1);
    }
    assert_eq!(actual, expected);
}

/// The stdout bytes recorded as `stdoutUtf8Lines`: every line ends with LF.
fn fixture_lines(fixture: &str) -> String {
    strings(fixture, "stdoutUtf8Lines")
        .into_iter()
        .map(|line| line + "\n")
        .collect()
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/cli")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"))
}

// The fixtures keep each field named here once per file, so a field is found by its key alone.

fn value<'a>(fixture: &'a str, key: &str) -> &'a str {
    let pattern = format!("\"{key}\":");
    let mut found = fixture.match_indices(&pattern);
    let (start, _) = found
        .next()
        .unwrap_or_else(|| panic!("fixture has no {key}"));
    assert!(found.next().is_none(), "fixture repeats {key}");
    fixture[start + pattern.len()..].trim_start()
}

fn string(fixture: &str, key: &str) -> String {
    string_literal(value(fixture, key)).0
}

fn strings(fixture: &str, key: &str) -> Vec<String> {
    let mut rest = value(fixture, key)
        .strip_prefix('[')
        .unwrap_or_else(|| panic!("{key} is not an array"));
    let mut items = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.starts_with(']') {
            return items;
        }
        let (item, after) = string_literal(rest);
        items.push(item);
        rest = after.trim_start();
        rest = rest.strip_prefix(',').unwrap_or(rest);
    }
}

fn integer(fixture: &str, key: &str) -> i32 {
    let text = value(fixture, key);
    let end = text
        .find(|c: char| c != '-' && !c.is_ascii_digit())
        .unwrap_or(text.len());
    text[..end]
        .parse()
        .unwrap_or_else(|error| panic!("{key}: {error}"))
}

/// Decodes the JSON string literal that starts `text`; returns it and the text after it.
fn string_literal(text: &str) -> (String, &str) {
    let mut chars = text
        .strip_prefix('"')
        .expect("a JSON string")
        .char_indices();
    let mut decoded = String::new();
    while let Some((index, c)) = chars.next() {
        match c {
            '"' => return (decoded, &text[1 + index + 1..]),
            '\\' => match chars.next() {
                Some((_, 'n')) => decoded.push('\n'),
                Some((_, 'r')) => decoded.push('\r'),
                Some((_, 't')) => decoded.push('\t'),
                Some((_, c @ ('"' | '\\' | '/'))) => decoded.push(c),
                other => panic!("unsupported JSON escape {other:?}"),
            },
            c => decoded.push(c),
        }
    }
    panic!("unterminated JSON string");
}
