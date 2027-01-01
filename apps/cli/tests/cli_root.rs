//! Root help, its short aliases, version precedence and the build commit, parser errors and
//! early-closed readers, checked against the fixtures.

mod common;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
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

/// `install`, `update` and `upgrade` are replaced by hand in this build: one line on stderr,
/// nothing on stdout, exit 1, and the empty workspace and profile stay empty.
#[test]
fn install_update_and_upgrade_say_the_build_is_replaced_by_hand() {
    const INSTALL: &str =
        "ryuzi: this build has no installer. Fetch the executable by hand and put \
                           it where you run it from.\n";
    const UPDATE: &str = "ryuzi: this build has no updater. Fetch the new executable by hand and \
                          put it in place of this one.\n";
    let cases: [(&[&str], &str); 6] = [
        (&["install"], INSTALL),
        (&["install", "stable"], INSTALL),
        (&["update"], UPDATE),
        (&["update", "--foo"], UPDATE),
        (&["upgrade"], UPDATE),
        (&["upgrade", "--foo"], UPDATE),
    ];

    for (argv, stderr) in cases {
        let dirs = common::FreshDirs::new();
        let output = dirs
            .command(argv)
            .stdin(Stdio::piped())
            .output()
            .expect("launch the packaged binary with piped EOF");
        assert_eq!(output.status.code(), Some(1), "{argv:?}");
        assert_text(&output.stderr, stderr);
        assert_text(&output.stdout, "");
        assert_eq!(dirs.entries("workspace"), Vec::<String>::new(), "{argv:?}");
        assert_eq!(dirs.entries("config"), Vec::<String>::new(), "{argv:?}");
        dirs.assert_untouched();
    }
}

/// `--help` and `-h` after `install`, `update` or `upgrade` keep the comparator's unsupported
/// answer.
#[test]
fn install_update_and_upgrade_help_stays_unsupported_in_a_fresh_pipe() {
    for argv in [
        &["install", "--help"][..],
        &["install", "-h"],
        &["update", "--help"],
        &["update", "-h"],
        &["upgrade", "--help"],
        &["upgrade", "-h"],
    ] {
        let output = common::run_in_fresh_pipe(argv);
        assert_eq!(output.status.code(), Some(1), "{argv:?}");
        assert_text(&output.stderr, "ryuzi: unsupported invocation\n");
        assert_text(&output.stdout, "");
    }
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

/// A build made without git metadata prints no commit line (ADR 0012). The workspace's root files
/// and sources, copied outside any repository and built there, answer `--version --verbose` with
/// the version line alone.
#[test]
fn version_verbose_without_git_metadata() {
    let fixture = fixture("version-verbose.json");
    let expected = &fixture["expected"];
    let build = common::FreshDirs::new();
    let package = build.harness().join("package");
    copy_package(workspace_root(), &package);
    let target = build.harness().join("target");
    let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command
        .args(["build", "--quiet", "--locked", "--offline"])
        .arg("--manifest-path")
        .arg(package.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target);
    if cfg!(windows) {
        // A fresh BoringSSL configure fails on Windows with CMake 4.x whether
        // nasm is present or not; see tools/cmake/no-asm-toolchain.cmake. The path holds no
        // `..`: with one, CMake 4.5 takes this variable for a changed toolchain and stops.
        let toolchain = workspace_root().join(r"tools\cmake\no-asm-toolchain.cmake");
        command.env("CMAKE_TOOLCHAIN_FILE", toolchain);
    }
    let status = command.status().expect("run cargo to build the copy");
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

/// A branch ref held in `packed-refs` and moved from another worktree reaches the next build.
#[test]
fn build_commit_follows_a_packed_ref_moved_from_another_worktree() {
    let probe = CommitProbe::new(&[]);
    let first = probe.commit(&probe.repo);
    probe.git(&probe.repo, &["pack-refs", "--all"]);
    assert!(
        !probe.repo.join(".git/refs/heads/main").exists(),
        "the branch ref is still loose"
    );
    let other = probe.dirs.harness().join("other");
    let mut add = vec!["worktree", "add", "--quiet", "--detach"];
    let other_arg = other.to_string_lossy().into_owned();
    add.push(&other_arg);
    probe.git(&probe.repo, &add);
    assert_eq!(probe.build(), first);

    let moved = probe.commit(&other);
    probe.git(&other, &["update-ref", "refs/heads/main", &moved]);
    assert_eq!(probe.head(), moved);
    assert_eq!(probe.build(), moved);
}

/// A new commit in a repository on the reftable backend reaches the next build.
#[test]
fn build_commit_follows_a_commit_on_the_reftable_backend() {
    let probe = CommitProbe::new(&["--ref-format=reftable"]);
    let first = probe.commit(&probe.repo);
    assert_eq!(probe.build(), first);

    let next = probe.commit(&probe.repo);
    assert_eq!(probe.head(), next);
    assert_eq!(probe.build(), next);
}

/// A new commit in a repository whose reflogs are disabled reaches the next build.
#[test]
fn build_commit_follows_a_commit_without_reflogs() {
    let probe = CommitProbe::new(&[]);
    probe.git(&probe.repo, &["config", "core.logAllRefUpdates", "false"]);
    let first = probe.commit(&probe.repo);
    assert_eq!(probe.build(), first);

    let next = probe.commit(&probe.repo);
    assert!(
        !probe.repo.join(".git/logs").exists(),
        "a reflog was written"
    );
    assert_eq!(probe.head(), next);
    assert_eq!(probe.build(), next);
}

/// The first commit on an unborn HEAD reaches the build after a build that recorded none.
#[test]
fn build_commit_follows_the_first_commit_on_an_unborn_head() {
    let probe = CommitProbe::new(&[]);
    assert_eq!(probe.build(), "");

    let first = probe.commit(&probe.repo);
    assert_eq!(probe.head(), first);
    assert_eq!(probe.build(), first);
}

/// A build where git cannot run records no commit.
#[test]
fn build_commit_is_empty_when_git_cannot_run() {
    let probe = CommitProbe::new(&[]);
    probe.commit(&probe.repo);
    // On Unix, git and the linker often share /usr/bin. Hide git only from the script.
    let package = probe.repo.join("apps/cli");
    let script = probe
        .dirs
        .harness()
        .join(format!("probe{}", env::consts::EXE_SUFFIX));
    let status = Command::new("rustc")
        .arg("--edition=2021")
        .arg(package.join("build.rs"))
        .arg("-o")
        .arg(&script)
        .current_dir(&package)
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(script)
        .current_dir(&package)
        .env("CARGO_MANIFEST_DIR", &package)
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout
        .lines()
        .any(|line| line == "cargo::rustc-env=RYUZI_BUILD_COMMIT="));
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

#[test]
fn root_version_does_not_override_ryuzi_commands() {
    for command in ["combo", "usage"] {
        let output = common::run_in_fresh_pipe(&[command, "--version"]);
        assert_eq!(output.status.code(), Some(1), "{command}");
        assert!(output.stdout.is_empty());
        assert!(output
            .stderr
            .starts_with(format!("Usage: ryuzi {command} ").as_bytes()));
    }
}

#[test]
fn combined_flags_stay_literal_in_combo_names() {
    let dirs = common::FreshDirs::new();
    let argv = [
        "combo",
        "set",
        "-pc",
        "priority",
        "opencode-free:public:sample",
    ];
    let output = dirs.command(&argv).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8(output.stdout).unwrap().contains("-pc"));
}

/// Operands around `--version`, and the short version and help flags with the other long flag:
/// the version line and nothing else, as the reference answered each.
#[test]
fn version_positions_and_short_precedence_match_their_fixtures() {
    for name in [
        "version-operand-positions.json",
        "short-version-help-precedence.json",
    ] {
        for case in fixture(name)["cases"].array() {
            let argv = case["argv"].strings();
            let expect = &case["expect"];
            let output = common::run_in_fresh_pipe(&argv);
            assert_eq!(
                output.status.code().map(i64::from),
                Some(expect["exitCode"].integer()),
                "{argv:?}"
            );
            assert_text(&output.stderr, expect["stderrUtf8"].str());
            assert_text(&output.stdout, &version_line(expect));
        }
    }
}

/// `-pc`, `-cp`, two unknown options, `--verbose` before `-v` and `-V`, and `--verbose` alone,
/// each with stdin at EOF, stdout piped and no key, as the reference ended them. A case that
/// initialized leaves only print mode's temporary directory; any other leaves nothing.
#[test]
fn combined_short_and_verbose_forms_match_their_fixture() {
    let fixture = fixture("combined-short-and-verbose-forms.json");
    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let expect = &case["expect"];
        let dirs = common::FreshDirs::new();
        let output = dirs
            .command(&argv)
            .stdin(common::stdin_for(b""))
            .output()
            .expect("run the packaged binary");
        assert_eq!(
            output.status.code().map(i64::from),
            Some(expect["exitCode"].integer()),
            "{argv:?}"
        );
        assert_text(&output.stderr, expect["stderrUtf8"].str());
        let stdout = match expect.get("stdoutUtf8Template") {
            Some(_) => version_line(expect),
            None => expect["stdoutUtf8"].str().to_owned(),
        };
        assert_text(&output.stdout, &stdout);
        match expect["entries"].str() {
            "initialized" => {
                for name in ["workspace", "home", "config", "local", "roaming"] {
                    assert_eq!(dirs.entries(name), Vec::<String>::new(), "{name}: {argv:?}");
                }
                assert_eq!(dirs.entries("temp"), ["ryuzi/"], "{argv:?}");
            }
            _ => dirs.assert_untouched(),
        }
    }
}

/// An attached value on an option that takes none or one outside its choices, `-vx`, and an
/// unknown option of `mcp`. The reference's own version line for `-vx` carries its product
/// name, which ADR 0001 and ADR 0003 make Ryuzi's.
#[test]
fn attached_value_and_subcommand_option_shapes_match_their_fixture() {
    let fixture = fixture("attached-value-and-subcommand-option-shapes.json");
    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let expect = &case["expect"];
        let output = common::run_in_fresh_pipe(&argv);
        assert_eq!(
            output.status.code().map(i64::from),
            Some(expect["exitCode"].integer()),
            "{argv:?}"
        );
        assert_text(&output.stderr, expect["stderrUtf8"].str());
        let stdout = match expect.get("stdoutUtf8Template") {
            Some(_) => version_line(expect).replace("(Claude Code)", "(Ryuzi)"),
            None => expect["stdoutUtf8"].str().to_owned(),
        };
        assert_text(&output.stdout, &stdout);
    }
}

/// `-pd` and `-p -d` with a filter and a prompt: one request whose prompt block is the prompt
/// and whose messages leave the filter out, and the reply on stdout. Three unknown options in
/// either order: only the first is reported, and nothing is sent. The debug files of the split
/// form are ticket 24's and are not compared.
#[test]
fn parser_short_and_unknown_shapes_match_their_fixture() {
    let fixture = fixture("parser-short-and-unknown.json");
    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let expect = &case["expect"];
        let reply = case["provider"]["queuedReplies"][0]["text"].str();
        let dirs = common::FreshDirs::new();
        let launch = launch_against_mock(&dirs, &argv, &[reply]);
        let output = &launch.output;
        assert_eq!(
            output.status.code().map(i64::from),
            Some(expect["exitCode"].integer()),
            "{argv:?}"
        );
        assert_text(&output.stderr, expect["stderrUtf8"].str());
        assert_text(&output.stdout, expect["stdoutUtf8"].str());
        assert_eq!(
            launch.requests.len() as i64,
            expect["providerRequests"].integer(),
            "{argv:?}"
        );
        if let Some(prompt) = expect.get("promptBlockUtf8") {
            let body = Json::parse(launch.requests[0]["bodyUtf8"].str());
            assert_eq!(
                body["messages"][0]["content"][1]["text"].str(),
                prompt.str(),
                "{argv:?}: the prompt block"
            );
            let filter = &argv[argv.iter().position(|arg| arg.ends_with('d')).unwrap() + 1];
            assert!(
                !body["messages"].to_text().contains(filter.as_str()),
                "{argv:?}: the messages hold the filter"
            );
        }
    }
}

/// `help` at the root, alone or with a second word (`help`, an unknown name or the command
/// `mcp`), is the prompt `help` when stdout is piped: one request whose prompt block is `help`
/// alone, the reply on stdout, empty stderr and exit 0. The recording shows no other route.
#[test]
fn help_operand_is_a_prompt_as_its_fixture_records() {
    let fixture = fixture("help-command.json");
    let cases = fixture["cases"].array();
    assert_eq!(cases.len(), 4, "the four recorded cases");
    for case in cases {
        let argv = case["argv"].strings();
        assert_eq!(
            case["route"].str(),
            "prompt",
            "{argv:?}: only the prompt route is built"
        );
        let expect = &case["expect"];
        let reply = case["provider"]["queuedReplies"][0]["text"].str();
        let dirs = common::FreshDirs::new();
        // Ryuzi has no default Model; the comparator's default is the recorded one.
        let model = [("ANTHROPIC_MODEL", RECORDED_MODEL)];
        let launch = launch_in_turn_with(&dirs, std::slice::from_ref(&argv), &[reply], &model)
            .pop()
            .unwrap();
        let output = &launch.output;
        assert_eq!(
            output.status.code().map(i64::from),
            Some(expect["exitCode"].integer()),
            "{argv:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_text(&output.stderr, expect["stderrUtf8"].str());
        assert_text(&output.stdout, expect["stdoutUtf8"].str());
        assert_eq!(
            launch.requests.len() as i64,
            expect["providerRequests"].integer(),
            "{argv:?}"
        );
        let body = Json::parse(launch.requests[0]["bodyUtf8"].str());
        assert_eq!(
            body["messages"][0]["content"][1]["text"].str(),
            expect["promptBlockUtf8"].str(),
            "{argv:?}: the prompt block"
        );
        // `help help` is told apart by the prompt block, which holds one word.
        for second in argv.iter().skip(1).filter(|word| *word != "help") {
            assert!(
                !body["messages"]
                    .to_text()
                    .contains(&format!("\"{second}\"")),
                "{argv:?}: the second word reaches the request"
            );
        }
    }
}

#[test]
fn only_the_root_help_prompt_accepts_one_extra_operand() {
    for argv in [
        &["hello", "world"][..],
        &["hello", "help"],
        &["help", "mcp", "extra"],
        &["-p", "hello", "world"],
        &["-p", "help", "mcp"],
    ] {
        let output = common::run_in_fresh_pipe(argv);
        assert_eq!(output.status.code(), Some(1), "{argv:?}");
        assert_text(&output.stderr, "ryuzi: unsupported invocation\n");
        assert_text(&output.stdout, "");
    }
}

/// `-pc` and `-cp` with a prompt after a first run in the same working directory continue that
/// Session: its request carries the first exchange before the new prompt, and the result names
/// the first run's Session. With no earlier Session the same argument list starts a fresh one.
/// The result is compared by the members the fixture lists.
#[test]
fn combined_continue_prompt_matches_its_fixture() {
    let fixture = fixture("combined-continue-prompt.json");
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let replies: Vec<&str> = case["provider"]["queuedReplies"]
            .array()
            .iter()
            .map(|reply| reply["text"].str())
            .collect();
        let dirs = common::FreshDirs::new();
        let mut launches = vec![];
        if let Some(seed) = case.get("seed") {
            launches.push((seed["argv"].strings(), &seed["expect"]));
        }
        launches.push((case["argv"].strings(), &case["expect"]));
        let argvs: Vec<Vec<String>> = launches.iter().map(|(argv, _)| argv.clone()).collect();
        let runs = launch_in_turn(&dirs, &argvs, &replies);

        let mut first_session = None;
        for ((argv, expect), launch) in launches.iter().zip(&runs) {
            let output = &launch.output;
            assert_eq!(
                output.status.code().map(i64::from),
                Some(expect["exitCode"].integer()),
                "{name} {argv:?}"
            );
            assert_text(&output.stderr, expect["stderrUtf8"].str());
            let stdout = String::from_utf8(output.stdout.clone()).unwrap();
            let result = Json::parse(stdout.strip_suffix('\n').expect("one line and LF"));
            for (member, value) in match &expect["stdoutJson"] {
                Json::Object(members) => members,
                _ => panic!("stdoutJson is an object"),
            } {
                match member.as_str() {
                    "session_id" => {
                        let id = result["session_id"].str().to_owned();
                        assert!(!id.is_empty(), "{name}: a session_id");
                        let first = first_session.get_or_insert(id.clone());
                        assert_eq!(&id, first, "{name}: the first run's Session");
                    }
                    _ => assert_eq!(&result[member.as_str()], value, "{name}: {member}"),
                }
            }
            assert_eq!(
                launch.requests.len() as i64,
                expect["providerRequests"].integer(),
                "{name} {argv:?}"
            );
            let request = &expect["request"];
            let body = Json::parse(launch.requests[0]["bodyUtf8"].str());
            let messages = body["messages"].to_text();
            let markers: Vec<&str> = match &request["markers"] {
                Json::Object(markers) => markers.iter().map(|(_, text)| text.str()).collect(),
                _ => panic!("markers is an object"),
            };
            let mut from = 0;
            for marker in &markers {
                let quoted = format!("\"{marker}\"");
                let at = messages[from..]
                    .find(&quoted)
                    .unwrap_or_else(|| panic!("{name}: {marker} after the markers before it"));
                from += at + quoted.len();
            }
            for text in ["CONTINUE_FIRST", "CONTINUE_FIRST_DONE", "CONTINUE_SECOND"] {
                let held = messages.contains(&format!("\"{text}\""));
                assert_eq!(
                    held,
                    markers.contains(&text),
                    "{name}: {text} in the request"
                );
            }
            let roles: Vec<&str> = (body["messages"].array().iter())
                .map(|message| message["role"].str())
                .collect();
            assert_eq!(
                roles,
                request["messageRoles"].strings(),
                "{name}: the roles"
            );
        }
    }
}

/// What one launch against the mock Provider returned: its output and the requests the mock
/// received during it.
struct MockLaunch {
    output: Output,
    requests: Vec<Json>,
}

/// The model the recordings of the mock Provider name.
const RECORDED_MODEL: &str = "claude-opus-5-5";
/// The key the mock Provider is given: a dummy, never a real credential.
const DUMMY_KEY: &str = "sk-ant-dummy-key-for-tests";

/// Runs `argv` once in `dirs` with stdin at EOF against a mock Provider answering its targeted
/// requests with `replies`, in order.
fn launch_against_mock(dirs: &common::FreshDirs, argv: &[String], replies: &[&str]) -> MockLaunch {
    launch_in_turn(dirs, &[argv.to_vec()], replies)
        .pop()
        .unwrap()
}

/// Runs each argument list of `argvs` in turn in `dirs`, with stdin at EOF and the profile in
/// its config directory, against one mock Provider that answers its targeted requests with
/// `replies`, in order; returns each launch with the requests it sent.
fn launch_in_turn(
    dirs: &common::FreshDirs,
    argvs: &[Vec<String>],
    replies: &[&str],
) -> Vec<MockLaunch> {
    launch_in_turn_with(dirs, argvs, replies, &[])
}

/// [`launch_in_turn`] with the variables `env` added to each launch's environment.
fn launch_in_turn_with(
    dirs: &common::FreshDirs,
    argvs: &[Vec<String>],
    replies: &[&str],
    env: &[(&str, &str)],
) -> Vec<MockLaunch> {
    let plans: Vec<String> = replies.iter().map(|text| format!("reply:{text}")).collect();
    let mut args = vec!["--target-model", RECORDED_MODEL];
    for plan in &plans {
        args.extend(["--respond", plan.as_str()]);
    }
    let mock = common::mock::MockProvider::start_with(dirs.harness(), &args);
    let mut seen = 0;
    let mut launches = vec![];
    for argv in argvs {
        let output = dirs
            .command(argv)
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(env.iter().copied())
            .stdin(common::stdin_for(b""))
            .output()
            .expect("run the packaged binary");
        let requests: Vec<Json> = mock
            .log()
            .into_iter()
            .filter(|record| record["type"].str() == "request")
            .collect();
        launches.push(MockLaunch {
            output,
            requests: requests[seen..].to_vec(),
        });
        seen = requests.len();
    }
    mock.finish();
    launches
}

/// The five parser errors with stderr's reader closed before the start, after one read of at
/// most 64 bytes, and read to its end: exit 1, empty stdout, the bytes the fixture lists as
/// delivered, no panic and no entries.
#[test]
fn parser_errors_with_stderr_closed_in_a_fresh_pipe() {
    let fixture = fixture("parser-error-stderr-closed.json");
    let expected = &fixture["expected"];
    assert_eq!(expected["closedBefore"]["stderrDeliveredUtf8"].str(), "");

    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let message = case["stderrUtf8"].str();
        let first_read = case["firstRead"]["stderrDeliveredUtf8"].str();
        let prefix = &message.as_bytes()[..message.len().min(FIRST_READ)];
        assert_eq!(first_read.as_bytes(), prefix, "the fixture's first read");
        let readers = [
            (StderrReader::ClosedBefore, "", &expected["closedBefore"]),
            (
                StderrReader::FirstRead(FIRST_READ),
                first_read,
                &expected["firstRead"],
            ),
            (StderrReader::ToEnd, message, &expected["readToEnd"]),
        ];
        for (reader, delivered, expect) in readers {
            for _ in 0..RUNS {
                let run = run_with_stderr(&argv, reader);
                let context = format!("{argv:?} {reader:?}");
                assert_eq!(run.status, Some(expect["exitCode"].integer()), "{context}");
                assert_text(&run.stdout, expect["stdoutUtf8"].str());
                assert_text(&run.stderr, delivered);
            }
        }
    }
}

/// Root queries with stderr's read end closed before the start: the stdout bytes they print with
/// stderr read, exit 0 and no entries.
#[test]
fn root_queries_with_stderr_closed_in_a_fresh_pipe() {
    let fixture = fixture("root-query-stderr-closed.json");
    let expected = &fixture["expected"];
    let help = ryuzi_help(&self::fixture("root-help.json"));

    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let stdout = match case.get("stdoutUtf8Template") {
            None => help.clone(),
            Some(_) => verbose_version(case, source_commit().as_deref()),
        };
        for _ in 0..RUNS {
            let run = run_with_stderr(&argv, StderrReader::ClosedBefore);
            assert_eq!(run.status, Some(expected["exitCode"].integer()), "{argv:?}");
            assert_text(&run.stdout, &stdout);
            assert_text(&run.stderr, expected["stderrDeliveredUtf8"].str());
        }
    }
}

/// Unknown options before help or version, before or after operands, spelled `--name=value`, and
/// as short words; `--model=x` stays non-successful (a pinned boundary, not parity).
#[test]
fn unknown_option_shapes_in_a_fresh_pipe() {
    let fixture = fixture("unknown-option-shapes.json");
    let help = ryuzi_help(&self::fixture("root-help.json"));

    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let expect = &case["expect"];
        for _ in 0..RUNS {
            let output = common::run_in_fresh_pipe(&argv);
            if expect.get("stderrUtf8Template").is_some() {
                assert!(!output.status.success(), "{argv:?} succeeded");
                assert_text(&output.stdout, "");
                continue;
            }
            let stdout = match (expect.get("stdout"), expect.get("stdoutUtf8Template")) {
                (Some(_), _) => help.clone(),
                (None, Some(_)) => version_line(expect),
                (None, None) => expect["stdoutUtf8"].str().to_owned(),
            };
            assert_eq!(
                output.status.code().map(i64::from),
                Some(expect["exitCode"].integer()),
                "{argv:?}"
            );
            assert_text(&output.stderr, expect["stderrUtf8"].str());
            assert_text(&output.stdout, &stdout);
        }
    }
}

/// Near misses of an option with two long names suggest its second long name.
#[test]
fn near_miss_two_long_names_in_a_fresh_pipe() {
    let fixture = fixture("near-miss-two-long-names.json");
    let expected = &fixture["expected"];

    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        for _ in 0..RUNS {
            let output = common::run_in_fresh_pipe(&argv);
            assert_eq!(
                output.status.code().map(i64::from),
                Some(expected["exitCode"].integer()),
                "{argv:?}"
            );
            assert_text(&output.stderr, case["stderrUtf8"].str());
            assert_text(&output.stdout, expected["stdoutUtf8"].str());
        }
    }
}

/// The options hidden from help: none is unknown, each that takes a value reports it missing,
/// the 11 that name a hosted service give their check messages with ADR 0022's substitutions, and
/// every other result stays non-successful (a pinned boundary). Hidden options are not
/// suggestion candidates.
#[test]
fn hidden_options_in_a_fresh_pipe() {
    let fixture = fixture("hidden-options.json");
    let options = fixture["options"].array();
    assert_eq!(options.len(), 76);
    let (mut missing, mut hosted) = (0, 0);

    for option in options {
        let signature = option["signature"].str();
        let name = signature
            .split([' ', ','])
            .find(|name| name.starts_with("--"))
            .unwrap();
        let cases = [&option["alone"]]
            .into_iter()
            .chain(option.get("withValue"));
        for case in cases {
            let argv: Vec<String> = case["argv"]
                .strings()
                .iter()
                .map(|arg| arg.replace("{loggerPort}", "9"))
                .collect();
            let (output, temp) = run_with_temp_entries(&argv, b"");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(!stderr.starts_with("error: unknown option"), "{argv:?}");
            assert_text(&output.stdout, "");
            match case.get("stderrUtf8").map(Json::str) {
                Some(expected) if expected.ends_with("' argument missing\n") => {
                    assert_eq!(
                        expected,
                        format!("error: option '{signature}' argument missing\n")
                    );
                    assert_eq!(output.status.code(), Some(1), "{argv:?}");
                    assert_text(&output.stderr, expected);
                    assert_eq!(temp, Vec::<String>::new(), "{argv:?}");
                    missing += 1;
                }
                Some(expected) if HOSTED.contains(&name) => {
                    assert_eq!(
                        output.status.code().map(i64::from),
                        Some(case["exitCode"].integer()),
                        "{argv:?}"
                    );
                    assert_text(&output.stderr, &with_hosted_wording(expected));
                    let initialized = case["entries"].str() == "initialized";
                    let expected_temp = if initialized { vec!["ryuzi/"] } else { vec![] };
                    assert_eq!(temp, expected_temp, "{argv:?}");
                    hosted += 1;
                }
                _ => {
                    assert!(!output.status.success(), "{argv:?} succeeded");
                    assert_text(&output.stderr, "ryuzi: unsupported invocation\n");
                    assert_eq!(temp, Vec::<String>::new(), "{argv:?}");
                }
            }
        }
    }
    assert_eq!((missing, hosted), (55, 11));

    for case in fixture["negativePaths"].array() {
        let output = common::run_in_fresh_pipe(&case["argv"].strings());
        let expect = &case["expect"];
        assert_eq!(
            output.status.code().map(i64::from),
            Some(expect["exitCode"].integer())
        );
        assert_text(&output.stderr, expect["stderrUtf8"].str());
        assert_text(&output.stdout, expect["stdoutUtf8"].str());
    }
}

/// The `--attach-serve`, `--sdk-url` and `--forward-home-settings` checks as wave 6 recorded
/// them, each case and each negative path with a measured result, with ADR 0022's wording. The
/// comparator's profile writes are recorded, not prescribed: Ryuzi leaves every observed
/// directory empty. The uses hidden-options.json keeps pinned stay non-successful.
#[test]
fn hidden_option_checks_match_their_fixtures_in_a_fresh_pipe() {
    let mut checked = 0;
    for name in [
        "attach-serve-session-id.json",
        "sdk-url-refusals.json",
        "forward-home-settings-choice.json",
    ] {
        let fixture = fixture(name);
        let expected = &fixture["expected"];
        let cases = fixture["cases"].array().iter().map(|case| {
            let stderr = case.get("stderrUtf8").unwrap_or(&expected["stderrUtf8"]);
            (vec![case["argv"].strings()], expected, stderr)
        });
        // A negative path whose `expect` is text names another fixture's result or none.
        let negative_paths = fixture["negativePaths"]
            .array()
            .iter()
            .filter(|path| matches!(path["expect"], Json::Object(_)))
            .map(|path| {
                let argvs = match path.get("argvs") {
                    Some(argvs) => argvs.array().iter().map(Json::strings).collect(),
                    None => vec![path["argv"].strings()],
                };
                (argvs, &path["expect"], &path["expect"]["stderrUtf8"])
            });
        for (argvs, expect, stderr) in cases.chain(negative_paths) {
            for argv in argvs {
                let argv: Vec<String> = argv
                    .iter()
                    .map(|arg| arg.replace("{loggerPort}", "9"))
                    .collect();
                for _ in 0..RUNS {
                    let (output, temp) = run_with_temp_entries(&argv, b"");
                    assert_text(&output.stdout, "");
                    assert_eq!(temp, Vec::<String>::new(), "{argv:?}");
                    if PINNED_CHECK_USES.iter().any(|pinned| argv == *pinned) {
                        assert!(!output.status.success(), "{argv:?} succeeded");
                        assert_text(&output.stderr, "ryuzi: unsupported invocation\n");
                        continue;
                    }
                    assert_eq!(
                        output.status.code().map(i64::from),
                        Some(expect["exitCode"].integer()),
                        "{argv:?}"
                    );
                    assert_text(&output.stderr, &with_hosted_wording(stderr.str()));
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 19);
}

/// The uses wave 6 recorded that hidden-options.json keeps pinned (a boundary, not
/// parity): a URL whose segment is a session ID, and an empty value.
const PINNED_CHECK_USES: [&[&str]; 2] = [
    &["--attach-serve", "https://127.0.0.1:9/code/session_x"],
    &["--forward-home-settings", ""],
];

/// `-p` with `--sdk-url` twice and a Model: the identical pair is checked as one value, and two
/// different values are refused as conflicting, each with the line of sdk-url-refusals.json the
/// recording names and ADR 0022's wording. Nothing on stdout, status 1 and no request.
#[test]
fn sdk_url_duplicates_match_their_fixture() {
    let fixture = fixture("sdk-url-duplicates.json");
    let refusals = self::fixture("sdk-url-refusals.json");
    let expected = &fixture["expected"];
    assert_eq!(
        expected["stdoutUtf8"].str(),
        "fixtures/cli/sdk-url-refusals.json $.expected.stdoutUtf8"
    );
    assert_eq!(
        expected["exitCode"].str(),
        "fixtures/cli/sdk-url-refusals.json $.expected.exitCode"
    );
    for case in fixture["cases"].array() {
        let argv = case["argv"].strings();
        let expect = &case["expect"];
        let index = match expect["stderrUtf8"].str() {
            "fixtures/cli/sdk-url-refusals.json $.cases[0].stderrUtf8" => 0,
            "fixtures/cli/sdk-url-refusals.json $.cases[4].stderrUtf8" => 4,
            other => panic!("an unexpected reference: {other}"),
        };
        let stderr = with_hosted_wording(refusals["cases"][index]["stderrUtf8"].str());
        assert_eq!(
            stderr.lines().count() as i64,
            expect["stderrLineCount"].integer()
        );
        let dirs = common::FreshDirs::new();
        let launch = launch_against_mock(&dirs, &argv, &["DEBUG_DONE"]);
        let output = &launch.output;
        assert_eq!(
            output.status.code().map(i64::from),
            Some(refusals["expected"]["exitCode"].integer()),
            "{argv:?}"
        );
        assert_text(&output.stderr, &stderr);
        assert_text(&output.stdout, refusals["expected"]["stdoutUtf8"].str());
        assert_eq!(
            launch.requests.len() as i64,
            expected["providerRequests"].integer(),
            "{argv:?}"
        );
    }
}

/// `--pool`'s checks, which only differentials measured on the comparator
/// (`ae768f8b-7487-4d71-a6e5-aa35ecf3bdf6`, `2d659b16-906a-4b36-8d60-5c1cc111b34c`), and
/// `--client-data-url`'s, with ADR 0022's wording; and the hosted uses Ryuzi reports unavailable:
/// `--pool` with a self-hosted environment ID and a prompt. The prompt is read as print mode
/// reads its input: the prompt argument and stdin joined, stdin decoded with replacement
/// characters, and blank by the comparator's whitespace set. Stdout stays empty in every case.
#[test]
fn hosted_uses_are_unavailable_in_a_fresh_pipe() {
    let needs_prompt = "Error: non-interactive --environment requires a prompt (positional or \
                        stdin). Run from a TTY for an interactive cloud session.\n";
    let unavailable = "Error: --environment is not available in Ryuzi.\n";
    let client_data_url = with_hosted_wording(
        fixture("hidden-options.json")["options"]
            .array()
            .iter()
            .find(|option| option["signature"].str() == "--client-data-url <url>")
            .unwrap()["withValue"]["stderrUtf8"]
            .str(),
    );
    let cases: [HostedCase; 8] = [
        (&["--pool", "ccpool_x"], b"", needs_prompt, &["ryuzi/"]),
        (&["--pool", "ccpool_x"], b" \n", needs_prompt, &["ryuzi/"]),
        (
            &["--pool", "ccpool_x"],
            "\u{FEFF}\n".as_bytes(),
            needs_prompt,
            &["ryuzi/"],
        ),
        (
            &["--pool", "ccpool_x", "Reply with one line."],
            b"",
            unavailable,
            &["ryuzi/"],
        ),
        (
            &["--pool", "ccpool_x"],
            b"Reply with one line.\n",
            unavailable,
            &["ryuzi/"],
        ),
        (
            &["--pool", "ccpool_x"],
            b"\xFFhi\n",
            unavailable,
            &["ryuzi/"],
        ),
        (
            &["--pool", "ccpool_x", " "],
            b"Reply with one line.\n",
            unavailable,
            &["ryuzi/"],
        ),
        (
            &["--client-data-url", "ftp://h/p"],
            b"",
            &client_data_url,
            &["ryuzi/"],
        ),
    ];

    for (argv, stdin, stderr, temp) in cases {
        let argv: Vec<String> = argv.iter().map(|arg| arg.to_string()).collect();
        let (output, entries) = run_with_temp_entries(&argv, stdin);
        assert_eq!(output.status.code(), Some(1), "{argv:?}");
        assert_text(&output.stderr, stderr);
        assert_text(&output.stdout, "");
        assert_eq!(entries, temp, "{argv:?}");
    }
}

/// An argument list, its stdin, the expected stderr, and the temporary directory's entries after
/// it.
type HostedCase<'a> = (&'a [&'a str], &'a [u8], &'a str, &'a [&'a str]);

/// The 11 options hidden from help whose check messages name a hosted service (ADR 0022).
const HOSTED: [&str; 11] = [
    "--client-data-url",
    "--sdk-url",
    "--attach-serve",
    "--pool",
    "--rc",
    "--remote",
    "--forward-home-settings",
    "--correlation-id",
    "--metadata",
    "--ref",
    "--on-branch",
];

/// A check message as the comparator wrote it, with ADR 0022's span table applied.
fn with_hosted_wording(message: &str) -> String {
    const SPANS: [(&str, &str); 8] = [
        (
            "the https://downloads.claude.ai/ address Anthropic gave you",
            "the hosted configuration address you were given",
        ),
        ("Claude Code", "Ryuzi"),
        ("CLAUDE_CODE_CLIENT_DATA_URL", "RYUZI_CLIENT_DATA_URL"),
        (
            "an approved Anthropic endpoint",
            "an approved hosted endpoint",
        ),
        ("Anthropic's backend", "the hosted backend"),
        ("(cse_...)", "(hosted session ID)"),
        ("(ccpool_...)", "(hosted environment ID)"),
        ("`claude remote-control`", "`ryuzi remote-control`"),
    ];
    SPANS
        .iter()
        .fold(message.to_owned(), |text, (span, wording)| {
            text.replace(span, wording)
        })
}

/// Runs `argv` in fresh directories with [`common::stdin_for`] `stdin`, written and closed. Fails
/// if the workspace, home, profile or app data directories gained an entry; returns the output
/// and the entries of the temporary directory.
fn run_with_temp_entries(argv: &[String], stdin: &[u8]) -> (Output, Vec<String>) {
    use std::io::Write;

    let dirs = common::FreshDirs::new();
    let mut child = dirs
        .command(argv)
        .stdin(common::stdin_for(stdin))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    if let Some(mut pipe) = child.stdin.take() {
        if let Err(error) = pipe.write_all(stdin) {
            assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe, "write stdin");
        }
    }
    let output = child.wait_with_output().unwrap();
    for name in ["workspace", "home", "config", "local", "roaming"] {
        assert_eq!(dirs.entries(name), Vec::<String>::new(), "{name}: {argv:?}");
    }
    (output, dirs.entries("temp"))
}

/// Every stderr case runs this many times, each in fresh directories, as the fixtures did.
const RUNS: usize = 2;
/// The fixture reader's single read, in bytes (`fixtures/cli/parser-error-stderr-closed.json`).
const FIRST_READ: usize = 64;

/// How a test reads the stderr of the process it starts.
#[derive(Clone, Copy, Debug)]
enum StderrReader {
    /// The read end is closed before the process is created.
    ClosedBefore,
    /// One read of at most this many bytes, then the read end is closed.
    FirstRead(usize),
    /// Read to its end.
    ToEnd,
}

/// What a run with a given stderr reader returned: its status, stdout, and the bytes stderr
/// delivered to the reader.
struct StderrRun {
    status: Option<i64>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs `argv` in fresh directories with stdin at EOF, stdout read to its end and stderr read as
/// `reader` says. Fails if any observed directory gained an entry.
fn run_with_stderr(argv: &[String], reader: StderrReader) -> StderrRun {
    use std::io::Read;
    use std::thread;

    let dirs = common::FreshDirs::new();
    let (read_end, write_end) = std::io::pipe().unwrap();
    let mut read_end = match reader {
        StderrReader::ClosedBefore => {
            drop(read_end);
            None
        }
        _ => Some(read_end),
    };
    let mut command = dirs.command(argv);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(write_end);
    let mut child = command.spawn().expect("launch the packaged binary");
    drop(command);
    drop(child.stdin.take());

    let mut delivered = Vec::new();
    let mut to_end = None;
    match (reader, read_end.take()) {
        (StderrReader::FirstRead(limit), Some(mut pipe)) => {
            delivered.resize(limit, 0);
            let read = pipe.read(&mut delivered).expect("read stderr once");
            delivered.truncate(read);
        }
        (StderrReader::ToEnd, Some(mut pipe)) => {
            to_end = Some(thread::spawn(move || {
                let mut all = Vec::new();
                pipe.read_to_end(&mut all).map(|_| all)
            }));
        }
        _ => {}
    }
    let output = child
        .wait_with_output()
        .expect("wait for the packaged binary");
    if let Some(reading) = to_end {
        delivered = reading.join().unwrap().expect("read stderr to its end");
    }
    dirs.assert_untouched();
    StderrRun {
        status: output.status.code().map(i64::from),
        stdout: output.stdout,
        stderr: delivered,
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

/// Piped root help with Ryuzi's wording and commands, every line ending with LF.
fn ryuzi_help(fixture: &Json) -> String {
    let lines = fixture.find("stdoutUtf8Lines").strings();
    common::help::expected_help(&lines, PIPED_COLUMNS)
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

/// The commit HEAD names in the git metadata of the workspace root, which a build from
/// here embeds. `None` without such metadata; directories above the workspace are not searched.
fn source_commit() -> Option<String> {
    let package = workspace_root();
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

/// A temporary repository whose `apps/cli` holds a package built by a copy of this package's
/// build script, which prints the `RYUZI_BUILD_COMMIT` it embedded. Every build of one probe goes
/// into the same target folder, so cargo decides whether the script runs again.
struct CommitProbe {
    dirs: common::FreshDirs,
    repo: PathBuf,
    git_config: PathBuf,
}

impl CommitProbe {
    fn new(init: &[&str]) -> CommitProbe {
        let dirs = common::FreshDirs::new();
        let git_config = dirs.harness().join("gitconfig");
        fs::write(
            &git_config,
            "[user]\n\tname = Probe\n\temail = probe@example.invalid\n\
             [init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n",
        )
        .unwrap();
        let repo = dirs.harness().join("repo");
        let package = repo.join("apps").join("cli");
        fs::create_dir_all(package.join("src")).unwrap();
        let probe = CommitProbe {
            dirs,
            repo,
            git_config,
        };
        let mut args = vec!["init", "--quiet"];
        args.extend_from_slice(init);
        probe.git(&probe.repo, &args);
        fs::write(
            package.join("Cargo.toml"),
            "[package]\nname = \"commit-probe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [workspace]\n",
        )
        .unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("build.rs"),
            package.join("build.rs"),
        )
        .unwrap();
        fs::write(
            package.join("src").join("main.rs"),
            "fn main() {\n    print!(\"{}\", env!(\"RYUZI_BUILD_COMMIT\"));\n}\n",
        )
        .unwrap();
        probe
    }

    /// Runs git in `dir` with this probe's configuration only, and returns its trimmed stdout.
    fn git(&self, dir: &Path, args: &[&str]) -> String {
        let mut command = Command::new("git");
        self.isolate_git(&mut command);
        let output = command.args(args).current_dir(dir).output().unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .unwrap()
            .trim_end()
            .to_owned()
    }

    fn isolate_git(&self, command: &mut Command) {
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", &self.git_config)
            .env("GIT_CEILING_DIRECTORIES", self.dirs.harness())
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_INDEX_FILE");
    }

    /// Makes an empty commit in the worktree at `dir` and returns its id.
    fn commit(&self, dir: &Path) -> String {
        self.git(dir, &["commit", "--quiet", "--allow-empty", "-m", "probe"]);
        self.git(dir, &["rev-parse", "HEAD"])
    }

    /// The commit `HEAD` of the main worktree names.
    fn head(&self) -> String {
        self.git(&self.repo, &["rev-parse", "--verify", "HEAD^{commit}"])
    }

    /// Builds the package and returns the commit the build embedded.
    fn build(&self) -> String {
        let target = self.dirs.harness().join("target");
        let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        self.isolate_git(&mut command);
        command
            .args(["build", "--quiet", "--offline", "--manifest-path"])
            .arg(self.repo.join("apps").join("cli").join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target);
        let status = command.status().expect("run cargo to build the probe");
        assert!(status.success(), "building the probe failed: {status}");
        let binary = target
            .join("debug")
            .join(format!("commit-probe{}", env::consts::EXE_SUFFIX));
        let output = Command::new(binary).output().expect("run the probe");
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    }
}

fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

/// Copies the workspace root files and both crates without git metadata.
fn copy_package(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if entry.file_type().unwrap().is_file() && !hidden {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
    for member in ["apps/cli", "crates/ryuzi-engine"] {
        copy_tree(&from.join(member), &to.join(member));
    }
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
