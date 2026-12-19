//! Print mode with a console as stdin, on the conhost pseudo console (seam AS2):
//! fixtures/print/unreadable-or-terminal-stdin.json's terminal cases. A console stdin is never
//! read: the prompt argument is the whole input. The console title of the frame belongs to F02
//! and is not compared.
#![cfg(windows)]

mod common;

use common::mock::MockProvider;
use common::shell::{assert_screen, wait_exit, Probe};
use std::fs;

/// The recorded pseudo console: 80 columns, 24 rows.
const SIZE: (usize, usize) = (80, 24);
const MODEL: &str = "claude-opus-5-5";

/// All three streams on the console: `-p` alone shows the no-input error and exits 1 with no
/// request; `-p "Reply with one line."` shows the reply and exits 0 after one request. The
/// screen rows and the cursor are the recorded ones.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn print_on_a_console_reads_no_stdin() {
    let fixture = common::fixture("print/unreadable-or-terminal-stdin.json");
    let terminal = &fixture["expected"]["terminal"];
    for (name, argv) in [
        ("console, -p", vec!["-p"]),
        (
            "console, -p \"Reply with one line.\"",
            vec!["-p", "Reply with one line."],
        ),
    ] {
        let expect = &terminal[name];
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        let mock = MockProvider::start(&probe.dir("mock"), "Mock reply.");
        let extra = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        let capture = probe.launch_with(&argv, &workspace, SIZE, &[wait_exit("exit")], &extra);

        assert_eq!(capture.exit_code(), expect["exitCode"].integer(), "{name}");
        let screen = capture.screen("exit");
        let rows: Vec<(usize, String)> = expect["screenRows"]
            .strings()
            .into_iter()
            .enumerate()
            .collect();
        assert_screen(screen, &rows, name);
        let cursor = &expect["cursor"];
        assert_eq!(
            screen["cursor"]["row"].integer(),
            cursor["row"].integer(),
            "{name}: cursor row"
        );
        assert_eq!(
            screen["cursor"]["col"].integer(),
            cursor["col"].integer(),
            "{name}: cursor column"
        );
        assert_eq!(
            screen["cursor"]["visible"].bool(),
            cursor["visible"].bool(),
            "{name}: cursor visible"
        );
        assert_eq!(
            mock.finish().len() as i64,
            expect["providerRequests"].integer(),
            "{name}: requests"
        );
    }
}

/// Only stdin on the console, stdout and stderr redirected to files by `cmd /d /c`: the files
/// hold the bytes of the handle cases, nothing is drawn, and the status is the recorded one.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn print_with_console_stdin_and_file_output_reads_no_stdin() {
    let fixture = common::fixture("print/unreadable-or-terminal-stdin.json");
    let terminal = &fixture["expected"]["terminal"];
    for (name, prompt) in [
        ("console stdin, file output, -p", ""),
        (
            "console stdin, file output, -p \"Reply with one line.\"",
            " \"Reply with one line.\"",
        ),
    ] {
        let expect = &terminal[name];
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        let harness = probe.dir("harness");
        let mock = MockProvider::start(&probe.dir("mock"), "Mock reply.");
        let extra = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        let (out, err) = (harness.join("stdout.txt"), harness.join("stderr.txt"));
        let script = harness.join("run.cmd");
        fs::write(
            &script,
            format!(
                "@\"{}\" -p{prompt} 1>\"{}\" 2>\"{}\"\r\n@exit /b %errorlevel%\r\n",
                env!("CARGO_BIN_EXE_ryuzi").replace('/', "\\"),
                out.display(),
                err.display()
            ),
        )
        .unwrap();
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let cmd = format!(r"{system_root}\System32\cmd.exe");
        let script = script.to_string_lossy().into_owned();
        let capture = probe.launch_program(
            &cmd,
            &["/d", "/c", &script],
            &workspace,
            SIZE,
            &[wait_exit("exit")],
            &extra,
        );

        assert_eq!(capture.exit_code(), expect["exitCode"].integer(), "{name}");
        assert_eq!(
            fs::read_to_string(&out).unwrap(),
            expect["stdoutFileUtf8"].str(),
            "{name}: stdout file"
        );
        assert_eq!(
            fs::read_to_string(&err).unwrap(),
            expect["stderrFileUtf8"].str(),
            "{name}: stderr file"
        );
        assert!(expect["screenRows"].array().is_empty());
        assert_screen(capture.screen("exit"), &[], name);
        assert_eq!(
            mock.finish().len() as i64,
            expect["providerRequests"].integer(),
            "{name}: requests"
        );
    }
}
