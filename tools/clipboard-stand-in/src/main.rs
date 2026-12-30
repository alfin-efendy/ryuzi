//! A stand-in for `powershell.exe` that answers the clipboard commands of the image paste and
//! logs the text a clipboard write sends, without touching a clipboard or starting PowerShell.
//! See README.md.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::process::ExitCode;

/// The exit code of the reference's image command when the clipboard holds no image.
const NO_IMAGE: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args
        .iter()
        .position(|arg| arg.eq_ignore_ascii_case("-Command"))
        .and_then(|at| args.get(at + 1))
        .cloned()
        .unwrap_or_default();
    // As on a busy machine.
    if let Some(late) = env::var("CLIPBOARD_STAND_IN_LATE_MS")
        .ok()
        .and_then(|late| late.parse().ok())
    {
        std::thread::sleep(std::time::Duration::from_millis(late));
    }
    let setting = env::var("CLIPBOARD_STAND_IN").unwrap_or_default();
    let (code, answer) = answer(&setting, &command);
    // A clipboard write sends its text on stdin.
    let written = command.contains("Set-Clipboard").then(|| {
        let mut text = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    if let Ok(log) = env::var("CLIPBOARD_STAND_IN_LOG") {
        let written = written
            .as_deref()
            .map(|text| format!(",\"stdin\":{}", quote(text)))
            .unwrap_or_default();
        // When the call was made, in milliseconds since the Unix epoch, to place it among a
        // capture's steps.
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        let line = format!(
            "{{\"args\":[{}],\"exit\":{code},\"answer\":{}{written},\"unixMs\":{at}}}\n",
            args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(","),
            quote(&answer)
        );
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(line.as_bytes());
        }
    }
    ExitCode::from(code)
}

/// The exit code and what was done for `command` under `setting`.
fn answer(setting: &str, command: &str) -> (u8, String) {
    let (kind, value) = setting.split_once('=').unwrap_or((setting, ""));
    if command.contains("Clipboard]::GetImage()") {
        let file = match kind {
            "image" => value,
            "images" => {
                let log = env::var("CLIPBOARD_STAND_IN_LOG").unwrap_or_default();
                image_in_turn(
                    value,
                    saved_before(&fs::read_to_string(log).unwrap_or_default()),
                )
            }
            _ => return (NO_IMAGE, "no image".into()),
        };
        let Some(target) = save_target(command) else {
            return (1, "no save path".into());
        };
        return match fs::copy(file, &target) {
            Ok(_) => (0, "image saved".into()),
            Err(error) => (1, format!("copy failed: {error}")),
        };
    }
    if command.contains("Get-Clipboard") {
        if kind == "slow-empty" {
            // Simulate the time spent starting the shell and reading the clipboard.
            std::thread::sleep(std::time::Duration::from_millis(700));
        }
        if kind == "text" {
            let mut out = std::io::stdout();
            let _ = out.write_all(value.as_bytes());
            let _ = out.write_all(b"\r\n");
            return (0, "text".into());
        }
        return (0, "no text".into());
    }
    if command.contains("Set-Clipboard") {
        return (0, "set".into());
    }
    (1, "unknown command".into())
}

/// The image of `list` (files separated by `;`) for the read after `saved` earlier ones: each
/// in turn, then the last again.
fn image_in_turn(list: &str, saved: usize) -> &str {
    let files: Vec<&str> = list.split(';').collect();
    files[saved.min(files.len() - 1)]
}

/// How many images the call log `log` says were saved.
fn saved_before(log: &str) -> usize {
    log.lines()
        .filter(|line| line.contains("\"answer\":\"image saved\""))
        .count()
}

/// The path in `$img.Save('<path>', ...)`, a PowerShell single-quoted literal.
fn save_target(command: &str) -> Option<String> {
    let start = command.find(".Save('")? + ".Save('".len();
    let mut path = String::new();
    let mut chars = command[start..].chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.peek() == Some(&'\'') {
                chars.next();
                path.push('\'');
                continue;
            }
            return Some(path);
        }
        path.push(c);
    }
    None
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_images_answers_them_in_turn_and_then_repeats_the_last() {
        assert_eq!(image_in_turn("a.png;b.png", 0), "a.png");
        assert_eq!(image_in_turn("a.png;b.png", 1), "b.png");
        assert_eq!(image_in_turn("a.png;b.png", 5), "b.png");
        assert_eq!(saved_before("{\"answer\":\"image saved\"}\n{\"answer\":\"no text\"}\n{\"answer\":\"image saved\"}\n"), 2);
    }
}
