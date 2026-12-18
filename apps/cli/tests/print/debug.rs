//! The debug log in print mode (R45, R46): `-d2e` sends framed debug lines to stderr, `--debug`,
//! `--debug-file` and the debug variables write a log file, and `--debug=<filter>` keeps only the
//! lines of the categories it names; stdout and the exit status stay those of a run without the
//! option (fixtures/print/debug-to-stderr.json, debug-to-stderr-argument.json,
//! debug-filter-and-file.json). The lines' text is Ryuzi's own, as the fixtures' identity says.

use super::{run_queued, strings, Run};
use crate::common;
use std::path::Path;

const MODEL: &str = "claude-opus-5-5";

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

/// The files of the run's debug folder in the profile, by their names.
fn profile_logs(run: &Run) -> Vec<String> {
    run.dirs
        .entries("config")
        .into_iter()
        .filter_map(|entry| entry.strip_prefix("debug/").map(str::to_owned))
        .filter(|name| !name.is_empty())
        .collect()
}

/// The one log in the profile's debug folder, named for the run's Session.
fn profile_log(run: &Run) -> String {
    let logs = profile_logs(run);
    let [name] = logs.as_slice() else {
        panic!("debug folder: {logs:?}");
    };
    let id = name.strip_suffix(".txt").expect("a .txt log");
    let journals: Vec<String> = ["config", "home"]
        .iter()
        .flat_map(|dir| run.dirs.entries(dir))
        .filter(|entry| entry.ends_with(&format!("{id}.jsonl")))
        .collect();
    assert_eq!(journals.len(), 1, "the Session {id} has one journal");
    std::fs::read_to_string(run.dirs.dir("config").join("debug").join(name)).unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path:?}: {error}"))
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
    let id = case["queuedReply"]["id"].str();
    let reply = fixture["provider"]["reply"].str();
    let run = run_queued(&argv, case["stdinUtf8"].str(), reply, id);
    let plain = run_queued(&without, case["stdinUtf8"].str(), reply, id);
    assert_eq!(run.stdout(), case["expect"]["stdoutUtf8"].str());
    assert_eq!(run.stdout(), plain.stdout());
    assert_eq!(
        run.output.status.code().map(i64::from),
        Some(case["expect"]["exitCode"].integer())
    );
    assert_eq!(plain.stderr(), "");
    assert!(!messages(&run.stderr()).is_empty());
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
    assert_eq!(
        messages(&read(&file.dirs.dir("workspace").join("dbg/file.log"))),
        unfiltered
    );
    let named = print(&["--debug"], &[("RYUZI_DEBUG_LOGS_DIR", Some("dbglogs"))]);
    assert_unchanged(&named, "RYUZI_DEBUG_LOGS_DIR");
    assert!(profile_logs(&named).is_empty());
    assert_eq!(
        messages(&read(&named.dirs.dir("workspace").join("dbglogs"))),
        unfiltered
    );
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
    assert_eq!(
        messages(&read(&file.dirs.dir("workspace").join("dbg/eq.log"))),
        startup
    );

    let stderr = print(&["--debug-to-stderr", "--debug=STARTUP"], &[]);
    assert_unchanged(&stderr, "-d2e");
    assert_eq!(messages(&stderr.stderr()), startup);
}
