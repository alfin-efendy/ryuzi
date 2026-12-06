//! Root help, its short aliases, version precedence, parser errors and early-closed readers,
//! checked against the C01 fixtures.

mod common;

use std::io::Read;
use std::process::{Output, Stdio};

use common::json::Json;

#[test]
fn root_help_in_a_fresh_pipe() {
    let fixture = fixture("root-help.json");
    let output = common::run_in_fresh_pipe(&fixture.find("argv").strings());

    assert_status_and_stderr(&output, &fixture);
    assert_text(&output.stdout, &fixture_lines(&fixture));
}

#[test]
fn short_aliases_in_a_fresh_pipe() {
    let short_help = fixture("short-help.json");
    let output = common::run_in_fresh_pipe(&short_help.find("argv").strings());
    assert_status_and_stderr(&output, &short_help);
    let long_help = fixture(short_help.find("stdoutSameAsFixture").str());
    assert_text(&output.stdout, &fixture_lines(&long_help));

    let short_version = fixture("short-version.json");
    let output = common::run_in_fresh_pipe(&short_version.find("argv").strings());
    assert_status_and_stderr(&output, &short_version);
    assert_text(&output.stdout, &version_line(&short_version));
}

#[test]
fn short_capital_version_in_a_fresh_pipe() {
    assert_version_query("short-capital-version.json");
}

#[test]
fn missing_model_value_in_a_fresh_pipe() {
    let fixture = fixture("missing-model-value.json");
    let output = common::run_in_fresh_pipe(&fixture.find("argv").strings());

    assert_status_and_stderr(&output, &fixture);
    assert_text(&output.stdout, fixture.find("stdoutUtf8").str());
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

#[test]
fn near_miss_options_in_a_fresh_pipe() {
    let fixture = fixture("near-miss-option.json");
    let expected = &fixture["expected"];
    let short_option = &fixture["negativePaths"][0];
    let cases = fixture["cases"]
        .array()
        .iter()
        .map(|case| (case, &case["stderrUtf8"], expected))
        .chain([(
            short_option,
            &short_option["expect"]["stderrUtf8"],
            &short_option["expect"],
        )]);

    for (case, stderr, expected) in cases {
        let argv = case["argv"].strings();
        let output = common::run_in_fresh_pipe(&argv);
        let code = expected["exitCode"].integer();
        assert_eq!(output.status.code().map(i64::from), Some(code), "{argv:?}");
        assert_text(&output.stderr, stderr.str());
        assert_text(&output.stdout, expected["stdoutUtf8"].str());
    }
}

#[cfg(windows)]
#[test]
fn help_reader_closes_early_in_a_fresh_pipe() {
    use std::thread;
    use std::time::{Duration, Instant};

    let fixture = fixture("help-reader-closes-early.json");
    let expected = &fixture["expected"];
    let dirs = common::FreshDirs::new();
    let (mut stdout, write_end) = common::default_buffer_pipe();
    let mut command = dirs.command(&fixture["argv"].strings());
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(write_end)
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    drop(command);
    drop(child.stdin.take());

    // One read of at most the reader's limit, then the reader closes its end.
    let mut delivered = vec![0; fixture["reader"]["readLimitBytes"].integer() as usize];
    let read = stdout.read(&mut delivered).expect("read stdout once");
    delivered.truncate(read);
    let running_at_close = child.try_wait().unwrap().is_none();
    drop(stdout);

    // It exits within 1 s of the close.
    let deadline = Instant::now() + Duration::from_secs(1);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            panic!("still running 1 s after the reader closed");
        }
        thread::sleep(Duration::from_millis(5));
    };
    let mut stderr = Vec::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_end(&mut stderr)
        .unwrap();
    assert_text(&delivered, expected["stdoutDeliveredUtf8"].str());
    assert!(running_at_close, "exited before the reader closed");
    assert_eq!(
        status.code().map(i64::from),
        Some(expected["exitCode"].integer())
    );
    assert_text(&stderr, expected["stderrUtf8"].str());
    dirs.assert_untouched();
}

#[test]
fn version_reader_closed_in_a_fresh_pipe() {
    let fixture = fixture("version-reader-closed.json");
    let expected = &fixture["expected"];
    assert_eq!(expected["stdoutDeliveredUtf8"].str(), "");
    let dirs = common::FreshDirs::new();
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = dirs
        .command(&fixture["argv"].strings())
        .stdin(Stdio::piped())
        .stdout(writer)
        .stderr(Stdio::piped())
        .output()
        .expect("launch the packaged binary");

    assert_eq!(
        output.status.code().map(i64::from),
        Some(expected["exitCode"].integer())
    );
    assert_text(&output.stderr, expected["stderrUtf8"].str());
    dirs.assert_untouched();
}

/// Argument lists next to cleared entries that stay uncleared, so they must not succeed or
/// answer on stdout. `--version --verbose` waits for the ADR 0012 cycle (`fixtures/cli/version-verbose.json`);
/// the others have no fixture.
#[test]
fn uncleared_boundaries_stay_non_successful_in_a_fresh_pipe() {
    let version_verbose = fixture("version-verbose.json")["argv"].strings();
    let boundaries = [
        version_verbose,
        strings(&["--version", "a", "b"]),
        strings(&["a", "--version"]),
        strings(&["-v", "--help"]),
        strings(&["-h", "--version"]),
    ];

    for argv in boundaries {
        let output = common::run_in_fresh_pipe(&argv);
        assert!(!output.status.success(), "{argv:?} succeeded");
        assert!(
            output.stdout.is_empty(),
            "{argv:?} wrote {:?}",
            String::from_utf8_lossy(&output.stdout)
        );
    }
}

/// Runs a fixture's argv and expects the version line its template records, and nothing else.
fn assert_version_query(name: &str) {
    let fixture = fixture(name);
    let output = common::run_in_fresh_pipe(&fixture.find("argv").strings());

    assert_status_and_stderr(&output, &fixture);
    assert_text(&output.stdout, &version_line(&fixture));
}

/// Runs a fixture's argv and expects its diagnostic on stderr and its recorded stdout.
fn assert_parser_error(name: &str) {
    let fixture = fixture(name);
    let output = common::run_in_fresh_pipe(&fixture.find("argv").strings());

    assert_status_and_stderr(&output, &fixture);
    assert_text(&output.stdout, fixture.find("stdoutUtf8").str());
}

fn assert_status_and_stderr(output: &Output, fixture: &Json) {
    assert_eq!(
        output.status.code().map(i64::from),
        Some(fixture.find("exitCode").integer())
    );
    assert_text(&output.stderr, fixture.find("stderrUtf8").str());
}

/// Compares a captured stream with the expected text, naming the first line that differs.
fn assert_text(actual: &[u8], expected: &str) {
    let actual = String::from_utf8(actual.to_vec()).expect("UTF-8 output");
    for (number, (actual, expected)) in actual.split('\n').zip(expected.split('\n')).enumerate() {
        assert_eq!(actual, expected, "line {}", number + 1);
    }
    assert_eq!(actual, expected);
}

/// The version line of a fixture's `stdoutUtf8Template`, with this package's version.
fn version_line(fixture: &Json) -> String {
    fixture
        .find("stdoutUtf8Template")
        .str()
        .replace("{packageVersion}", env!("CARGO_PKG_VERSION"))
}

/// The stdout bytes recorded as `stdoutUtf8Lines`: every line ends with LF.
fn fixture_lines(fixture: &Json) -> String {
    fixture
        .find("stdoutUtf8Lines")
        .strings()
        .into_iter()
        .map(|line| line + "\n")
        .collect()
}

fn fixture(name: &str) -> Json {
    common::fixture(&format!("cli/{name}"))
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}
