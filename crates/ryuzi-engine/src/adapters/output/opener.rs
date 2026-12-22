//! Dispatch a clicked reply link without a command shell.

use super::loopback;
use std::process::{Command, Stdio};
use url::Url;

// chunk-hzjkm5a6.js, xdr and yJa. A drive letter is not a URI scheme we open.
fn command(target: &str) -> Option<Command> {
    let url = Url::parse(target).ok()?;
    let file = match url.scheme() {
        "file" => {
            let encoded = url.path().to_ascii_lowercase();
            if url.host().is_some() || encoded.contains("%2f") || encoded.contains("%5c") {
                return None;
            }
            let path = url.to_file_path().ok()?;
            let name = path.to_str()?;
            if name.starts_with(r"\\")
                || name.contains(char::is_control)
                || name.contains([',', '=', '"'])
            {
                return None;
            }
            Some(path)
        }
        "https" | "http" | "vscode" | "vscode-insiders" | "cursor" | "windsurf" | "zed"
        | "jetbrains" | "idea" | "slack" | "linear" | "notion" | "figma" => None,
        _ => return None,
    };
    #[cfg(windows)]
    {
        if let Some(path) = file {
            let mut cmd = Command::new("explorer");
            cmd.arg(format!("/select,{}", path.display()));
            return Some(cmd);
        }
        let mut cmd = Command::new("rundll32");
        cmd.args(["url,OpenURL", url.as_str()]);
        Some(cmd)
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new(if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        });
        if let Some(path) = file {
            if cfg!(target_os = "macos") {
                cmd.args(["-R", "--"]);
            }
            cmd.arg(path);
        } else {
            cmd.arg(url.as_str());
        }
        Some(cmd)
    }
}

/// Starts the program for an allowed `target`. A refused one starts nothing and is no error; the
/// error names a program that could not be started, for the caller's log.
pub fn open(target: &str) -> Result<(), String> {
    match command(target) {
        Some(cmd) => start(cmd),
        None => Ok(()),
    }
}

/// Starts `cmd` with no terminal of its own, so that nothing it writes lands on the screen.
/// Under `RYUZI_NO_BROWSER` nothing starts, and no line stands in for it: a printed URL would
/// draw over the shell's screen.
fn start(mut cmd: Command) -> Result<(), String> {
    if loopback::no_browser() {
        return Ok(());
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            let program = cmd.get_program().to_string_lossy();
            format!("Could not start {program} to open a link: {error}")
        })?;
    // Only a program that did not start is a failure: the exit status is not read.
    let _ = std::thread::Builder::new().spawn(move || child.wait());
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::process::Output;

    const CHILD: &str = "RYUZI_TEST_OPENER_CHILD";
    const MISSING: &str = "ryuzi-no-such-program";

    /// Runs the test `name` again in a process of its own, with `RYUZI_NO_BROWSER` set or removed:
    /// a variable set in this process would reach the tests beside it.
    fn in_own_process(name: &str, no_browser: bool) -> Output {
        let name = format!("adapters::output::opener::tests::{name}");
        let mut child = Command::new(std::env::current_exe().unwrap());
        child
            .args(["--exact", &name, "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .env_remove("RYUZI_NO_BROWSER");
        if no_browser {
            child.env("RYUZI_NO_BROWSER", "1");
        }
        let output = child.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    // The next two tests start a program that does not exist, so no run of them opens a window.

    #[test]
    fn no_browser_starts_no_program_and_prints_nothing() {
        if std::env::var_os(CHILD).is_some() {
            let mut cmd = Command::new(MISSING);
            cmd.arg("https://example.invalid/page");
            assert_eq!(start(cmd), Ok(()));
            return;
        }
        let output = in_own_process("no_browser_starts_no_program_and_prints_nothing", true);
        // One thread writes the test's name before it runs and `ok` after it: a line printed by the
        // opener would stand between the two.
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("::no_browser_starts_no_program_and_prints_nothing ... ok\n"),
            "{stdout}"
        );
        assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    }

    #[test]
    fn a_program_that_does_not_start_is_named_with_its_error() {
        if std::env::var_os(CHILD).is_some() {
            let error = Command::new(MISSING).spawn().unwrap_err();
            assert_eq!(
                start(Command::new(MISSING)),
                Err(format!("Could not start {MISSING} to open a link: {error}"))
            );
            return;
        }
        in_own_process(
            "a_program_that_does_not_start_is_named_with_its_error",
            false,
        );
    }

    #[test]
    fn a_refused_target_starts_nothing_and_is_no_failed_start() {
        assert_eq!(open("javascript:alert(1)"), Ok(()));
    }

    #[test]
    fn reply_links_reveal_local_paths_and_dispatch_allowed_urls_only() {
        for target in [
            "file://remote/share/guide.md",
            "file:///D:/a%2Cb",
            "file:///D:/a=b",
            "file:///D:/a%22b",
            "file:///D:/a%0Ab",
            "file:///D:/a%2fb",
            "file:///D:/a%5cb",
            "javascript:alert(1)",
            "D:/sample/docs/guide.md",
            "docs/guide.md",
        ] {
            assert!(command(target).is_none(), "{target}");
        }
        let reveal = command("file:///D:/sample/my%20guide.md#L12").unwrap();
        assert_eq!(reveal.get_program(), "explorer");
        assert_eq!(
            reveal.get_args().collect::<Vec<_>>(),
            [r"/select,D:\sample\my guide.md"]
        );
        let web = command("https://example.invalid/path").unwrap();
        assert_eq!(web.get_program(), "rundll32");
        assert_eq!(
            web.get_args().collect::<Vec<_>>(),
            ["url,OpenURL", "https://example.invalid/path"]
        );
    }
}
