//! What becomes of an output too long to send whole, of a Bash call and of a command typed in the
//! composer's shell mode, whether the shell held all of it or only its start.

use super::*;
use crate::application::tools::Long;

const RESULTS: &str = r"D:\r";
const SPILLED: &str = r"D:\t\b1.output";

/// A run that ended with `code` after it printed 40,000 `x`, which the shell held whole or, when
/// `spilled`, left in a file with more after them.
fn ended(code: i32, spilled: bool) -> ShellRun {
    ShellRun {
        output: "x".repeat(40_000),
        long: spilled.then(|| {
            Box::new(Long {
                file: Some(PathBuf::from(SPILLED)),
                bytes: 200_000,
                end: "end\n".to_owned(),
            })
        }),
        code: Some(code),
        ..ShellRun::default()
    }
}

/// Effects whose shell gives `run`, with the file of its long output.
fn shell(run: ShellRun) -> Memory {
    let mut memory = Memory {
        shell_result: Some(run),
        ..Memory::default()
    };
    let spilled = (PathBuf::from(SPILLED), b"everything".to_vec());
    memory.files.insert(spilled.0, spilled.1);
    memory
}

fn run_call(memory: &mut Memory, session: bool) -> (ToolResult, ShellRun) {
    let mut actions = Actions::new(Policy::default(), places(), memory);
    if session {
        actions.set_session("s1", PathBuf::from(RESULTS));
    }
    let bash = call("t1", "Bash", r#"{"command": "print"}"#);
    let (result, report) = actions.run(&bash, Grant::Mode, &Cancel::default());
    let Report::Ran {
        shell: Some(run), ..
    } = report
    else {
        panic!("{report:?}")
    };
    (result, run)
}

fn run_typed(memory: &mut Memory, session: bool) -> bash::UserCommand {
    let mut actions = Actions::new(Policy::default(), places(), memory);
    if session {
        actions.set_session("s1", PathBuf::from(RESULTS));
    }
    actions.run_user_command("shell-1", "print", &Cancel::default())
}

/// The whole output is saved from where it is, and its size is the whole output's. The file it was
/// left in goes once it is copied.
#[test]
fn a_long_success_is_saved_whole_from_where_it_is() {
    for (spilled, bytes, size) in [(false, 40_000, "39.1KB"), (true, 200_000, "195.3KB")] {
        let gone: &[PathBuf] = &[PathBuf::from(SPILLED)];
        let gone = if spilled { gone } else { &[] };
        let saved = PathBuf::from(RESULTS).join("output.txt");
        let whole = match spilled {
            true => b"everything".to_vec(),
            false => vec![b'x'; 40_000],
        };
        let mut memory = shell(ended(0, spilled));
        let (result, run) = run_call(&mut memory, true);
        let named = format!("Output too large ({size}). Full output saved to: ");
        assert!(result.content.contains(&named), "{:.200}", result.content);
        assert_eq!(run.saved, Some((saved.clone(), bytes)));
        assert_eq!(run.long.and_then(|long| long.file), None);
        assert_eq!(memory.files[&saved], whole);
        assert_eq!(memory.discarded, gone);

        let mut memory = shell(ended(0, spilled));
        let bash::UserCommand::Saved(preview) = run_typed(&mut memory, true) else {
            panic!("{spilled}")
        };
        assert!(preview.contains(&named), "{preview:.200}");
        assert_eq!(memory.files[&saved], whole);
        assert_eq!(memory.discarded, gone);
    }
}

/// Without a Session's folder, or when the file cannot be written, the text stops at the limit and
/// says so: it is never sent whole.
#[test]
fn a_long_success_that_cannot_be_saved_stops_at_the_limit() {
    let x = "x".repeat(bash::OUTPUT_LIMIT);
    for (spilled, session) in [(false, false), (true, false), (false, true), (true, true)] {
        let refusing = || {
            let mut memory = shell(ended(0, spilled));
            memory.unsaved = session;
            memory
        };
        let mut memory = refusing();
        let (result, run) = run_call(&mut memory, session);
        let rest = result.content.strip_prefix(&x).unwrap();
        assert!(rest.starts_with("\n\n[The output is cut here."), "{rest}");
        assert_eq!(rest.lines().count(), 3);
        assert_eq!(result.outcome, Outcome::Ran(Some(false)));
        assert_eq!(run.saved, None);
        assert_eq!(memory.discarded.len(), usize::from(spilled));

        let mut memory = refusing();
        let output = result.content;
        let typed = run_typed(&mut memory, session);
        assert_eq!(typed, bash::UserCommand::Ran { output, code: 0 });
        assert_eq!(memory.discarded.len(), usize::from(spilled));
    }
}

/// Nothing of a failed or stopped command is saved, and the file its output was left in goes.
#[test]
fn a_failed_commands_long_output_leaves_no_file() {
    for timed_out in [false, true] {
        let run = || ShellRun {
            timed_out,
            ..ended(3, true)
        };
        let mut memory = shell(run());
        let (result, run_then) = run_call(&mut memory, true);
        assert_eq!(result.outcome, Outcome::Ran(Some(true)));
        assert_eq!(run_then.saved, None);
        assert_eq!(memory.discarded, [PathBuf::from(SPILLED)]);
        assert_eq!(memory.files.len(), 1);

        let mut memory = shell(run());
        let bash::UserCommand::Ran { output, code } = run_typed(&mut memory, true) else {
            panic!("{timed_out}")
        };
        assert_eq!(code, if timed_out { 143 } else { 3 });
        assert!(output.ends_with(&"x".repeat(bash::OUTPUT_LIMIT)));
        assert!(output.len() < bash::OUTPUT_LIMIT + 60);
        assert_eq!(memory.discarded, [PathBuf::from(SPILLED)]);
        assert_eq!(memory.files.len(), 1);
    }
}
