//! Synchronous editor invocation for plans, drafts and the keybindings file.
use super::{composer, history, temporary, Console};
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

pub(super) fn edit(console: &mut Console, path: &Path) -> Result<String, String> {
    edit_with(&composer::editor_command(), path, |shell| {
        console.with_editor(|| shell.status().map(|status| status.code().unwrap_or(-1)))
    })
}

/// The keybindings editor can delete its file. Only the exit status matters here.
pub(super) fn open(console: &mut Console, path: &Path) -> Result<(), String> {
    open_with(&composer::editor_command(), path, |shell| {
        console.with_editor(|| shell.status().map(|status| status.code().unwrap_or(-1)))
    })
}

fn edit_with(
    command: &str,
    path: &Path,
    run: impl FnOnce(&mut Command) -> io::Result<i32>,
) -> Result<String, String> {
    open_with(command, path, run)?;
    fs::read_to_string(path)
        .map_err(|error| format!("Couldn't open {}: {error}", composer::command_name(command)))
}

fn open_with(
    command: &str,
    path: &Path,
    run: impl FnOnce(&mut Command) -> io::Result<i32>,
) -> Result<(), String> {
    let name = composer::command_name(command);
    let failed = |error| format!("Couldn't open {name}: {error}");
    let code = run(&mut shell(command, path)?).map_err(failed)?;
    if code != 0 {
        return Err(format!("{name} quit unexpectedly (exit code {code})"));
    }
    Ok(())
}

fn waiting(command: &str) -> &str {
    match command {
        "code" => "code -w",
        "subl" => "subl --wait",
        _ => command,
    }
}

#[cfg(any(windows, test))]
fn windows_line(command: &str, path: &str) -> Result<String, String> {
    if let Some(c) = path.chars().find(|&c| "%!\"&|<>^\r\n\0".contains(c)) {
        let shown = match c {
            '\r' => "\\r".into(),
            '\n' => "\\n".into(),
            '\0' => "\\0".into(),
            _ => c.to_string(),
        };
        return Err(format!("Can't open this path on Windows — it contains '{shown}', which cmd.exe would interpret: {path}"));
    }
    Ok(format!("{} \"{path}\"", waiting(command)))
}

/// With /s, cmd.exe removes the first and the last quote of what follows /c. The line is quoted
/// whole, so an editor given as a quoted path keeps its own quotes.
#[cfg(any(windows, test))]
fn whole(line: &str) -> String {
    format!("\"{line}\"")
}

#[cfg(windows)]
fn shell(command: &str, path: &Path) -> Result<Command, String> {
    use std::os::windows::process::CommandExt;
    let line = windows_line(
        command,
        path.to_str().ok_or("Couldn't open editor: invalid path")?,
    )?;
    let mut shell = Command::new("cmd.exe");
    shell.args(["/d", "/s", "/c"]).raw_arg(whole(&line));
    Ok(shell)
}

#[cfg(not(windows))]
fn shell(command: &str, path: &Path) -> Result<Command, String> {
    let mut shell = Command::new("sh");
    shell
        .arg("-c")
        .arg(format!("{} \"$1\"", waiting(command)))
        .arg("sh")
        .arg(path);
    Ok(shell)
}

pub(super) fn edit_draft(console: &mut Console, text: &str) -> Result<String, String> {
    let dir = temporary::directory().ok_or("Couldn't open draft: no temporary directory")?;
    draft(&dir, text, |path| edit(console, path))
}

/// Opens a workflow script under review in the editor, in a file of its own.
pub(super) fn edit_script(console: &mut Console, text: &str) -> Result<String, String> {
    let dir = temporary::directory().ok_or("Couldn't open script: no temporary directory")?;
    scratch(&dir, ("ryuzi-workflow", "js"), text, |path| {
        edit(console, path)
    })
}

fn draft(
    dir: &Path,
    text: &str,
    edit: impl FnOnce(&Path) -> Result<String, String>,
) -> Result<String, String> {
    scratch(dir, ("ryuzi-prompt", "md"), text, edit)
}

/// Writes `text` to a new file of `dir` named for `stem` and `extension`, has `edit` change it,
/// and removes it.
fn scratch(
    dir: &Path,
    (stem, extension): (&str, &str),
    text: &str,
    edit: impl FnOnce(&Path) -> Result<String, String>,
) -> Result<String, String> {
    let path = dir.join(format!("{stem}-{}.{extension}", history::new_session_id()));
    let failed = |error| format!("Couldn't open draft: {error}");
    fs::create_dir_all(dir).map_err(failed)?;
    let mut options = fs::File::options();
    options.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path).map_err(failed)?;
    let written = file.write_all(text.as_bytes());
    drop(file);
    let result = written.map_err(failed).and_then(|_| edit(&path));
    let removed = fs::remove_file(&path);
    let content = result?;
    removed.map_err(failed)?;
    Ok(strip_line_end(&content).to_owned())
}

fn strip_line_end(text: &str) -> &str {
    text.strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .filter(|rest| !rest.ends_with('\n'))
        .unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    #[test]
    fn quotes_one_argument_and_preserves_the_command() {
        assert_eq!(
            windows_line("edstub.cmd", "x.md").unwrap(),
            r#"edstub.cmd "x.md""#
        );
        assert_eq!(
            windows_line("edstub.cmd", r"C:\a b\x.md").unwrap(),
            r#"edstub.cmd "C:\a b\x.md""#
        );
        assert_eq!(
            windows_line("edstub.cmd -a", "x").unwrap(),
            r#"edstub.cmd -a "x""#
        );
    }

    #[test]
    fn quotes_the_whole_line_for_cmd() {
        let line = windows_line(r#""C:\Program Files\E\e.exe" -w"#, r"C:\a b\x.md").unwrap();
        assert_eq!(
            whole(&line),
            r#"""C:\Program Files\E\e.exe" -w "C:\a b\x.md"""#
        );
    }

    #[test]
    fn waits_only_for_exact_commands() {
        for (command, expected) in [
            ("code", "code -w"),
            ("subl", "subl --wait"),
            ("code -n", "code -n"),
            ("Code", "Code"),
        ] {
            assert_eq!(
                windows_line(command, "x").unwrap(),
                format!("{expected} \"x\"")
            );
        }
    }

    #[test]
    fn refuses_cmd_metacharacters_before_launch() {
        for c in "%!\"&|<>^\r\n\0".chars() {
            let path = format!("a{c}b.md");
            let shown = match c {
                '\r' => "\\r".into(),
                '\n' => "\\n".into(),
                '\0' => "\\0".into(),
                _ => c.to_string(),
            };
            assert_eq!(windows_line("edstub.cmd", &path).unwrap_err(), format!("Can't open this path on Windows — it contains '{shown}', which cmd.exe would interpret: {path}"));
        }
    }

    #[test]
    fn start_failure() {
        let result = edit_with("edstub.cmd", Path::new("x"), |_| {
            Err(io::Error::other("blocked"))
        });
        assert_eq!(result.unwrap_err(), "Couldn't open Edstub.cmd: blocked");
    }

    #[test]
    fn unsuccessful_exit() {
        let result = edit_with("edfail.cmd", Path::new("x"), |_| Ok(3));
        assert_eq!(
            result.unwrap_err(),
            "Edfail.cmd quit unexpectedly (exit code 3)"
        );
    }

    #[test]
    fn successful_exit_reads_utf8() {
        let dir = Scratch::new("edited-file");
        let path = dir.0.join("a b.md");
        let result = edit_with("edstub.cmd", &path, |_| {
            fs::write(&path, "漢\r\n")?;
            Ok(0)
        });
        assert_eq!(result.unwrap(), "漢\r\n");
        fs::write(&path, [0xff]).unwrap();
        assert!(edit_with("edstub.cmd", &path, |_| Ok(0)).is_err());
    }

    #[test]
    fn removes_a_single_final_line_end_only() {
        for (input, expected) in [
            ("a", "a"),
            ("a\n", "a"),
            ("a\n\n", "a\n\n"),
            ("a\r\n", "a"),
            ("a\r\n\r\n", "a\r\n\r\n"),
            ("a\n\r\n", "a\n\r\n"),
            ("a\nb\n", "a\nb"),
        ] {
            assert_eq!(strip_line_end(input), expected);
        }
    }

    #[test]
    fn draft_removed_on_success() {
        let dir = Scratch::new("edited-draft");
        let result = draft(&dir.0, "to edit", |path| {
            assert_eq!(fs::read_to_string(path).unwrap(), "to edit");
            Ok("to edit EDITED_PI\r\n".into())
        });
        assert_eq!(result.unwrap(), "to edit EDITED_PI");
        assert_eq!(fs::read_dir(dir.0.as_path()).unwrap().count(), 0);
    }

    #[test]
    fn draft_removed_on_failure() {
        let dir = Scratch::new("failed-draft");
        let result = draft(&dir.0, "draft", |path| {
            assert!(path.is_file());
            Err("failed".into())
        });
        assert_eq!(result.unwrap_err(), "failed");
        assert_eq!(fs::read_dir(dir.0.as_path()).unwrap().count(), 0);
    }
}
