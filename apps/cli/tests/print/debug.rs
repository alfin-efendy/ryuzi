//! The debug log in print mode (R45, R46): `-d2e` sends framed debug lines to stderr, `--debug`,
//! `--debug-file` and the debug variables write a log file, and `--debug=<filter>` keeps only the
//! lines of the categories it names; stdout and the exit status stay those of a run without the
//! option (fixtures/print/debug-to-stderr.json, debug-to-stderr-argument.json,
//! debug-filter-and-file.json). The lines' text is Ryuzi's own, as the fixtures' identity says.

use super::{feed, forward, run_queued, strings, FreshDirs, MockProvider, Run, DUMMY_KEY};
use crate::common;
use std::path::Path;

const MODEL: &str = "claude-opus-5-5";

/// A print run of `argv` with `stdin` in `dirs`, which the caller has prepared, against a mock
/// answering `Mock reply.`, with the variables of `env` set.
fn run_in(dirs: FreshDirs, argv: &[&str], stdin: &str, env: &[(&str, &str)]) -> Run {
    let mock = MockProvider::start(dirs.harness(), "Mock reply.");
    let port = mock.port();
    let mut command = dirs.command(argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("ANTHROPIC_MODEL", MODEL);
    for (name, value) in env {
        command.env(name, value);
    }
    let output = feed(&mut command, stdin);
    Run {
        output,
        requests: mock.finish(),
        port,
        dirs,
    }
}

/// Whether this machine lets a process make a symbolic link, tried in `dir`.
fn links_can_be_made(dir: &Path) -> bool {
    let target = dir.join("link-probe-target");
    let link = dir.join("link-probe");
    std::fs::write(&target, "").unwrap();
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(&target, &link).is_ok();
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(&target, &link).is_ok();
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_file(&target);
    made
}

/// The `latest` link beside `log`: a symbolic link to it, as the comparator makes one
/// (fixtures/print/debug-filter-and-file.json, entries); where no symbolic link can be made, none,
/// as the comparator then leaves none.
fn assert_latest(run: &Run, log: &Path) {
    let link = log.parent().unwrap().join("latest");
    match std::fs::symlink_metadata(&link) {
        Ok(meta) => {
            assert!(meta.file_type().is_symlink(), "{link:?} is not a link");
            assert_eq!(
                std::fs::canonicalize(&link).unwrap(),
                std::fs::canonicalize(log).unwrap(),
                "{link:?}"
            );
        }
        Err(_) => assert!(
            !links_can_be_made(run.dirs.harness()),
            "no latest link beside {log:?}"
        ),
    }
}

/// The debug lines of a text that may hold other lines too, each without its time and level.
fn debug_messages(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| framed(line))
        .map(|line| line[24..].split_once("] ").unwrap().1.to_owned())
        .collect()
}

/// `<ISO time with milliseconds>Z [<LEVEL>] <text>`, as the fixtures' stderrFraming records.
fn framed(line: &str) -> bool {
    let bytes = line.as_bytes();
    let time = line.get(..24).unwrap_or_default();
    let digits = [0..4, 5..7, 8..10, 11..13, 14..16, 17..19, 20..23];
    let level = line.get(24..).unwrap_or_default();
    bytes.len() > 24
        && digits
            .into_iter()
            .all(|range| time[range].bytes().all(|b| b.is_ascii_digit()))
        && [
            (4, b'-'),
            (7, b'-'),
            (10, b'T'),
            (13, b':'),
            (16, b':'),
            (19, b'.'),
            (23, b'Z'),
        ]
        .into_iter()
        .all(|(at, byte)| bytes[at] == byte)
        && ["DEBUG", "INFO", "WARN", "ERROR"]
            .iter()
            .any(|name| level.starts_with(&format!(" [{name}] ")))
}

/// The messages of a log's text, each without its time and level, after checking that every
/// line is framed and ends with LF.
fn messages(text: &str) -> Vec<String> {
    assert!(text.is_empty() || text.ends_with('\n'), "{text:?}");
    text.lines()
        .map(|line| {
            assert!(framed(line), "not a debug line: {line:?}");
            line[24..].split_once("] ").unwrap().1.to_owned()
        })
        .collect()
}

/// The entries of the run's debug folder in the profile, by their names.
fn profile_logs(run: &Run) -> Vec<String> {
    run.dirs
        .entries("config")
        .into_iter()
        .filter_map(|entry| entry.strip_prefix("debug/").map(str::to_owned))
        .filter(|name| !name.is_empty())
        .collect()
}

/// The one log in the profile's debug folder, named for the run's Session, beside its `latest`
/// link.
fn profile_log(run: &Run) -> String {
    let logs: Vec<String> = profile_logs(run)
        .into_iter()
        .filter(|name| name != "latest")
        .collect();
    let [name] = logs.as_slice() else {
        panic!("debug folder: {logs:?}");
    };
    assert_latest(run, &run.dirs.dir("config").join("debug").join(name));
    let id = name.strip_suffix(".txt").expect("a .txt log");
    let journals: Vec<String> = ["config", "home"]
        .iter()
        .flat_map(|dir| run.dirs.entries(dir))
        .filter(|entry| entry.ends_with(&format!("{id}.jsonl")))
        .collect();
    assert_eq!(journals.len(), 1, "the Session {id} has one journal");
    std::fs::read_to_string(run.dirs.dir("config").join("debug").join(name)).unwrap()
}

/// The log at `path` in the run's workspace, beside its `latest` link.
fn workspace_log(run: &Run, path: &str) -> String {
    let path = run.dirs.dir("workspace").join(path);
    assert_latest(run, &path);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
}

/// A print run with the recorded stdin and `words` after `-p`, and `env`.
fn print(words: &[&str], env: &[(&str, Option<&str>)]) -> Run {
    let shape = common::fixture("print/debug-filter-and-file.json");
    let mut argv = strings(&["-p"]);
    argv.extend(strings(words));
    Run::with_env(&argv, shape["common"]["stdinUtf8"].str(), Some(MODEL), env)
}

/// Stdout and the exit status are those the fixture records for every case, and so those of a
/// run without the option.
fn assert_unchanged(run: &Run, context: &str) {
    let shape = common::fixture("print/debug-filter-and-file.json");
    assert_eq!(
        run.stdout(),
        shape["common"]["stdoutUtf8"].str(),
        "{context}"
    );
    assert_eq!(
        run.output.status.code().map(i64::from),
        Some(shape["common"]["exitCode"].integer()),
        "{context}"
    );
    assert_eq!(run.requests.len(), 1, "{context}");
}

/// AC1: `-p --debug-to-stderr` with the prompt on stdin, and the recorded root queries.
#[test]
fn print_debug_to_stderr_writes_framed_lines_and_leaves_stdout_alone() {
    let fixture = common::fixture("print/debug-to-stderr.json");
    let cases = fixture["cases"].array();
    let case = &cases[0];
    let without: Vec<String> = case["argv"]
        .strings()
        .into_iter()
        .filter(|word| word != "--debug-to-stderr")
        .collect();
    let plain = Run::with(&without, case["stdinUtf8"].str(), Some(MODEL));
    let run = Run::with(
        &case["argv"].strings(),
        case["stdinUtf8"].str(),
        Some(MODEL),
    );
    assert_eq!(run.stdout(), case["expect"]["stdoutUtf8"].str());
    assert_eq!(run.stdout(), plain.stdout());
    assert_eq!(run.output.status.code(), Some(0));
    assert_eq!(plain.output.status.code(), Some(0));
    assert_eq!(plain.stderr(), "");
    let lines = messages(&run.stderr());
    assert!(
        lines.iter().any(|m| m.starts_with("[engine] turn 1 start")),
        "{lines:?}"
    );
    assert!(profile_logs(&run).is_empty(), "no log file with -d2e");
    for query in &cases[1..] {
        let argv = query["argv"].strings();
        let alone: Vec<String> = argv
            .iter()
            .filter(|word| *word != "--debug-to-stderr")
            .cloned()
            .collect();
        let with = Run::with(&argv, "", None);
        let plain = Run::with(&alone, "", None);
        assert_eq!(
            with.stderr(),
            query["expect"]["stderrUtf8"].str(),
            "{argv:?}"
        );
        assert_eq!(with.stdout(), plain.stdout(), "{argv:?}");
        assert_eq!(with.output.status.code(), Some(0), "{argv:?}");
    }
}

/// AC1: the prompt as an argument, with the model option and a queued reply.
#[test]
fn print_debug_to_stderr_with_a_prompt_argument() {
    let fixture = common::fixture("print/debug-to-stderr-argument.json");
    let case = &fixture["cases"].array()[0];
    let argv = case["argv"].strings();
    let without: Vec<String> = argv
        .iter()
        .filter(|word| *word != "--debug-to-stderr")
        .cloned()
        .collect();
    let reply = fixture["provider"]["reply"].str();
    let run = run_queued(
        &argv,
        case["stdinUtf8"].str(),
        reply,
        case["queuedReply"]["id"].str(),
    );
    assert_eq!(run.stdout(), case["expect"]["stdoutUtf8"].str());
    assert_eq!(
        run.output.status.code().map(i64::from),
        Some(case["expect"]["exitCode"].integer())
    );
    assert!(!messages(&run.stderr()).is_empty());
    // The recorded run without the option, which the debug run's stdout and status equal.
    let control = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == "c8-control")
        .expect("the c8-control case");
    assert_eq!(control["argv"].strings(), without);
    let plain = run_queued(
        &without,
        control["stdinUtf8"].str(),
        reply,
        control["queuedReply"]["id"].str(),
    );
    let expect = &control["expect"];
    assert_eq!(plain.stdout(), expect["stdoutUtf8"].str());
    assert_eq!(plain.stderr(), expect["stderrUtf8"].str());
    assert_eq!(
        plain.output.status.code().map(i64::from),
        Some(expect["exitCode"].integer())
    );
    assert_eq!(
        plain.requests.len() as i64,
        expect["providerRequests"].integer()
    );
    assert_eq!(run.stdout(), plain.stdout());
    assert_eq!(run.output.status.code(), plain.output.status.code());
}

/// AC3: where the log goes and what turns it on, as recorded.
#[test]
fn print_debug_log_destinations_and_variables_as_recorded() {
    // `--debug` alone, and with a word it consumes: the profile's log for the Session.
    let all = print(&["--debug"], &[]);
    assert_unchanged(&all, "--debug");
    assert_eq!(all.stderr(), "");
    let unfiltered = messages(&profile_log(&all));
    assert!(!unfiltered.is_empty());
    for words in [&["--debug", "STARTUP"][..], &["-d", "hooks"]] {
        let run = print(words, &[]);
        assert_unchanged(&run, &format!("{words:?}"));
        assert_eq!(
            messages(&profile_log(&run)),
            unfiltered,
            "{words:?} sets no filter"
        );
    }
    // `--debug-file` alone, and `RYUZI_DEBUG_LOGS_DIR` with `--debug`: that file, nothing in
    // the profile.
    let file = print(&["--debug-file", "dbg/file.log"], &[]);
    assert_unchanged(&file, "--debug-file");
    assert!(profile_logs(&file).is_empty());
    assert_eq!(messages(&workspace_log(&file, "dbg/file.log")), unfiltered);
    let named = print(&["--debug"], &[("RYUZI_DEBUG_LOGS_DIR", Some("dbglogs"))]);
    assert_unchanged(&named, "RYUZI_DEBUG_LOGS_DIR");
    assert!(profile_logs(&named).is_empty());
    assert_eq!(messages(&workspace_log(&named, "dbglogs")), unfiltered);
    // `DEBUG` and `DEBUG_SDK` turn it on; `CLAUDE_DEBUG` does not, and a level above every line
    // writes no file.
    for name in ["DEBUG", "DEBUG_SDK"] {
        let run = print(&[], &[(name, Some("1"))]);
        assert_unchanged(&run, name);
        assert_eq!(messages(&profile_log(&run)), unfiltered, "{name}");
    }
    for (words, env) in [
        (&[][..], ("CLAUDE_DEBUG", "1")),
        (&[][..], ("RYUZI_DEBUG_LOGS_DIR", "dbglogs")),
        (&["--debug"][..], ("RYUZI_DEBUG_LOG_LEVEL", "error")),
    ] {
        let run = print(words, &[(env.0, Some(env.1))]);
        assert_unchanged(&run, env.0);
        assert!(profile_logs(&run).is_empty(), "{}", env.0);
        assert!(
            !run.dirs
                .entries("workspace")
                .contains(&"dbglogs".to_owned()),
            "{}",
            env.0
        );
        assert_eq!(run.stderr(), "", "{}", env.0);
    }
}

/// AC3: `--debug=<filter>` writes only the lines whose categories it keeps.
#[test]
fn print_debug_filter_keeps_only_its_categories() {
    let all = print(&["--debug"], &[]);
    let unfiltered = messages(&profile_log(&all));
    let only = |keep: &dyn Fn(&str) -> bool| -> Vec<String> {
        unfiltered.iter().filter(|m| keep(m)).cloned().collect()
    };
    let startup = only(&|m| m.starts_with("[STARTUP]"));
    let engine = only(&|m| m.starts_with("[engine]"));
    assert!(!startup.is_empty() && !engine.is_empty(), "{unfiltered:?}");
    // A message without a category, which any filter drops.
    let plain = "Print mode finished";
    assert!(unfiltered.iter().any(|m| m == plain), "{unfiltered:?}");

    let one = print(&["--debug=STARTUP"], &[]);
    assert_unchanged(&one, "STARTUP");
    assert_eq!(messages(&profile_log(&one)), startup);

    let two = print(&["--debug=startup,engine"], &[]);
    assert_unchanged(&two, "startup,engine");
    assert_eq!(
        messages(&profile_log(&two)),
        only(&|m| m.starts_with("[STARTUP]") || m.starts_with("[engine]"))
    );

    let not = print(&["--debug=!STARTUP"], &[]);
    assert_unchanged(&not, "!STARTUP");
    assert_eq!(
        messages(&profile_log(&not)),
        only(&|m| !m.starts_with("[STARTUP]") && m != plain)
    );

    let mixed = print(&["--debug=STARTUP,!mcp"], &[]);
    assert_unchanged(&mixed, "mixed");
    assert_eq!(messages(&profile_log(&mixed)), unfiltered);

    let none = print(&["--debug=api"], &[]);
    assert_unchanged(&none, "api");
    assert!(
        profile_logs(&none).is_empty(),
        "a filter that keeps nothing writes no file"
    );

    let file = print(&["--debug=STARTUP", "--debug-file", "dbg/eq.log"], &[]);
    assert_unchanged(&file, "file");
    assert_eq!(messages(&workspace_log(&file, "dbg/eq.log")), startup);

    let stderr = print(&["--debug-to-stderr", "--debug=STARTUP"], &[]);
    assert_unchanged(&stderr, "-d2e");
    assert_eq!(messages(&stderr.stderr()), startup);
}

/// An input error leaves no debug log behind, in the profile or at `--debug-file` (ADR 0045).
#[test]
fn print_debug_input_errors_leave_no_log() {
    for (words, stdin) in [
        (&["-p"][..], ""),
        (&["-p"][..], " \n\t\n"),
        (
            &["-p", "--output-format", "stream-json"][..],
            "Reply with one line.\n",
        ),
    ] {
        for debug in [&["--debug"][..], &["--debug-file", "dbg/file.log"]] {
            let mut argv = strings(words);
            argv.extend(strings(debug));
            let run = Run::with(&argv, stdin, Some(MODEL));
            let context = format!("{argv:?} {stdin:?}");
            assert_eq!(run.output.status.code(), Some(1), "{context}");
            assert!(run.requests.is_empty(), "{context}");
            assert!(profile_logs(&run).is_empty(), "{context}");
            assert!(
                !run.dirs
                    .entries("workspace")
                    .iter()
                    .any(|entry| entry.starts_with("dbg")),
                "{context}"
            );
        }
    }
}

/// The turn and request lines come with the Turns and requests that happen: none for a prompt a
/// UserPromptSubmit hook blocks, and one start, request and end for each Turn of a record run.
#[test]
fn print_debug_turn_and_request_lines_follow_what_happened() {
    let turns = |run: &Run| -> Vec<String> {
        debug_messages(&run.stderr())
            .into_iter()
            .filter_map(|message| match message {
                m if m.starts_with("[API REQUEST]") => Some("[API REQUEST]".to_owned()),
                m if m.starts_with("[engine]") => Some(m),
                _ => None,
            })
            .collect()
    };

    let dirs = FreshDirs::new();
    let script = dirs.harness().join("block.sh");
    std::fs::write(&script, "printf 'NOT_THIS\\n' >&2\nexit 2\n").unwrap();
    let command = format!("bash '{}'", forward(&script));
    let settings = serde_json::json!({"hooks":{"UserPromptSubmit":[{"hooks":[
        {"type":"command","command":command}
    ]}]}});
    std::fs::write(
        dirs.dir("config").join("settings.json"),
        settings.to_string(),
    )
    .unwrap();
    let blocked = run_in(
        dirs,
        &["-p", "--debug-to-stderr", "--output-format", "json"],
        "Reply with one line.\n",
        &[],
    );
    assert!(
        blocked.stdout().contains("blocked by hook"),
        "{}",
        blocked.stdout()
    );
    assert!(blocked.requests.is_empty());
    assert_eq!(turns(&blocked), Vec::<String>::new());

    let records = r#"{"type":"user","message":{"role":"user","content":"first"}}
{"type":"user","message":{"role":"user","content":"second"}}
"#;
    let run = run_in(
        FreshDirs::new(),
        &[
            "-p",
            "--debug-to-stderr",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ],
        records,
        &[],
    );
    assert_eq!(run.output.status.code(), Some(0), "{}", run.stderr());
    assert_eq!(run.requests.len(), 2);
    assert_eq!(
        turns(&run),
        [
            "[engine] turn 1 start",
            "[API REQUEST]",
            "[engine] turn 1 end",
            "[engine] turn 2 start",
            "[API REQUEST]",
            "[engine] turn 2 end",
        ]
    );
}

/// A `--debug-file` that cannot be written is reported once on stderr, with its path and cause;
/// the reply and the exit status stay those of the run without it.
#[test]
fn print_debug_file_that_cannot_be_written_is_reported_once() {
    let dirs = FreshDirs::new();
    std::fs::write(
        dirs.dir("workspace").join("blocker"),
        "a file, not a folder",
    )
    .unwrap();
    let run = run_in(
        dirs,
        &["-p", "--debug-file", "blocker/dbg.log"],
        "Reply with one line.\n",
        &[],
    );
    assert_unchanged(&run, "unwritable --debug-file");
    let stderr = run.stderr();
    let lines: Vec<&str> = stderr.lines().collect();
    let [line] = lines.as_slice() else {
        panic!("one report on stderr: {stderr:?}");
    };
    assert!(
        line.starts_with("Debug log not written to blocker/dbg.log: ") && line.len() > 42,
        "{line:?}"
    );
    assert_eq!(run.dirs.entries("workspace"), ["blocker"]);
}
