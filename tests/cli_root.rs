//! Root help, its short aliases, version precedence and the build commit, parser errors and
//! early-closed readers, checked against the C01 fixtures.

mod common;

use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::json::Json;

/// Root help's width when stdout is not a terminal (`fixtures/cli/root-help.json` layout).
const PIPED_COLUMNS: usize = 80;

#[test]
fn root_help_in_a_fresh_pipe() {
    let fixture = fixture("root-help.json");
    let output = common::run_in_fresh_pipe(&fixture.find("argv").strings());

    assert_status_and_stderr(&output, &fixture);
    assert_text(&output.stdout, &ryuzi_help(&fixture));
}

#[test]
fn short_aliases_in_a_fresh_pipe() {
    let short_help = fixture("short-help.json");
    let output = common::run_in_fresh_pipe(&short_help.find("argv").strings());
    assert_status_and_stderr(&output, &short_help);
    let long_help = fixture(short_help.find("stdoutSameAsFixture").str());
    assert_text(&output.stdout, &ryuzi_help(&long_help));
    let long_output = common::run_in_fresh_pipe(&long_help.find("argv").strings());
    assert_eq!(output.stdout, long_output.stdout, "-h differs from --help");

    let short_version = fixture("short-version.json");
    let output = common::run_in_fresh_pipe(&short_version.find("argv").strings());
    assert_status_and_stderr(&output, &short_version);
    assert_text(&output.stdout, &version_line(&short_version));
}

#[test]
fn short_capital_version_in_a_fresh_pipe() {
    assert_version_query("short-capital-version.json");
}

/// `--version --verbose`: the version line, then the commit the build was made from (ADR 0012).
#[test]
fn version_verbose_in_a_fresh_pipe() {
    let fixture = fixture("version-verbose.json");
    let expected = &fixture["expected"];
    let output = common::run_in_fresh_pipe(&fixture["argv"].strings());

    assert_eq!(
        output.status.code().map(i64::from),
        Some(expected["exitCode"].integer())
    );
    assert_text(&output.stderr, expected["stderrUtf8"].str());
    assert_text(
        &output.stdout,
        &verbose_version(expected, source_commit().as_deref()),
    );
}

/// `-v --verbose` and `-V --verbose` answer like `--version --verbose`; `--verbose --version`
/// prints the version line only.
#[test]
fn version_verbose_forms_in_a_fresh_pipe() {
    let fixture = fixture("version-verbose.json");
    let verbose = common::run_in_fresh_pipe(&fixture["argv"].strings());
    let verbose_text = verbose_version(&fixture["expected"], source_commit().as_deref());

    for path in fixture["negativePaths"].array() {
        let argv = path["argv"].strings();
        let output = common::run_in_fresh_pipe(&argv);
        match &path["expect"] {
            Json::String(same) => {
                assert_eq!(same, "the same bytes, status and effects");
                assert_eq!(output.status.code(), Some(0), "{argv:?}");
                assert_text(&output.stdout, &verbose_text);
                assert_eq!(output.status.code(), verbose.status.code(), "{argv:?}");
                assert_eq!(output.stdout, verbose.stdout, "{argv:?}");
                assert_eq!(output.stderr, verbose.stderr, "{argv:?}");
            }
            expect => {
                let code = expect["exitCode"].integer();
                assert_eq!(output.status.code().map(i64::from), Some(code), "{argv:?}");
                assert_text(&output.stderr, expect["stderrUtf8"].str());
                assert_text(&output.stdout, &version_line(expect));
            }
        }
    }
}

/// A build made without git metadata prints no commit line (ADR 0012). This package's root files
/// and sources, copied outside any repository and built there, answer `--version --verbose` with
/// the version line alone.
#[test]
fn version_verbose_without_git_metadata() {
    let fixture = fixture("version-verbose.json");
    let expected = &fixture["expected"];
    let build = common::FreshDirs::new();
    let package = build.harness().join("package");
    copy_package(Path::new(env!("CARGO_MANIFEST_DIR")), &package);
    let target = build.harness().join("target");
    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--quiet", "--locked", "--offline"])
        .arg("--manifest-path")
        .arg(package.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .status()
        .expect("run cargo to build the copy");
    assert!(status.success(), "building the copy failed: {status}");
    let binary = target
        .join("debug")
        .join(format!("ryuzi{}", env::consts::EXE_SUFFIX));

    let dirs = common::FreshDirs::new();
    let output = dirs
        .command_of(&binary, &fixture["argv"].strings())
        .stdin(Stdio::piped())
        .output()
        .expect("launch the copy's binary with piped EOF");
    dirs.assert_untouched();

    assert_eq!(
        output.status.code().map(i64::from),
        Some(expected["exitCode"].integer())
    );
    assert_text(&output.stderr, expected["stderrUtf8"].str());
    assert_text(&output.stdout, &verbose_version(expected, None));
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
    use std::io::Read;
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
/// answer on stdout. None of them has a fixture.
#[test]
fn uncleared_boundaries_stay_non_successful_in_a_fresh_pipe() {
    let boundaries: [&[&str]; 4] = [
        &["--version", "a", "b"],
        &["a", "--version"],
        &["-v", "--help"],
        &["-h", "--version"],
    ];

    for argv in boundaries {
        let output = common::run_in_fresh_pipe(argv);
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

/// The stdout bytes Ryuzi prints for the help recorded as `stdoutUtf8Lines`: those lines with
/// ADR 0003's wording in the identity rows, every line ending with LF.
fn ryuzi_help(fixture: &Json) -> String {
    let lines = fixture.find("stdoutUtf8Lines").strings();
    common::help::with_ryuzi_identity(&lines, PIPED_COLUMNS)
        .into_iter()
        .map(|line| line + "\n")
        .collect()
}

/// A `stdoutUtf8Template` with this package's version and `commit`, which must be 40 lowercase
/// hexadecimal characters. Without a commit the template's commit line is left out, as a build
/// without git metadata leaves it out.
fn verbose_version(expect: &Json, commit: Option<&str>) -> String {
    let template = expect["stdoutUtf8Template"]
        .str()
        .replace("{packageVersion}", env!("CARGO_PKG_VERSION"));
    match commit {
        Some(commit) => {
            let hex = commit.len() == 40
                && commit
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
            assert!(
                hex,
                "not a 40-character lowercase hexadecimal commit: {commit:?}"
            );
            template.replace("{buildCommit}", commit)
        }
        None => template
            .split_inclusive('\n')
            .filter(|line| !line.contains("{buildCommit}"))
            .collect(),
    }
}

/// The commit HEAD names in the git metadata of this package's own directory, which a build from
/// here embeds. `None` without such metadata; directories above the package are not searched.
fn source_commit() -> Option<String> {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = Command::new("git")
        .args(["rev-parse", "--verify", "HEAD^{commit}"])
        .current_dir(package)
        .env("GIT_CEILING_DIRECTORIES", package.parent()?)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .ok()?;
    output.status.success().then(|| {
        String::from_utf8(output.stdout)
            .unwrap()
            .trim_end()
            .to_owned()
    })
}

/// Copies the files at the package's root, except dot files such as a worktree's `.git`, and its
/// `src/` tree: what Cargo builds this package from, without git metadata.
fn copy_package(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if entry.file_type().unwrap().is_file() && !hidden {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
    copy_tree(&from.join("src"), &to.join("src"));
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let destination = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &destination);
        } else {
            fs::copy(entry.path(), destination).unwrap();
        }
    }
}

fn fixture(name: &str) -> Json {
    common::fixture(&format!("cli/{name}"))
}
