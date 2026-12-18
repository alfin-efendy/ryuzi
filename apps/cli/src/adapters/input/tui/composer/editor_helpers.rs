//! The editor helpers: pasted text made fit for the draft, and the editor Ctrl+G opens and the
//! name its hint shows.

use std::env;
use std::path::Path;

/// Normalizes pasted text before insertion: strips ANSI/C1 escape sequences and control
/// characters (chunk-jejvrp4j.js `eW`, chunk-v9kwstek.js `hr`/`Zl`), expands tabs to four spaces
/// (chunk-7efwbsvy.js `NC`), and either normalizes CR/CRLF line breaks to LF (`multiline`) or
/// removes them.
pub(in super::super) fn normalize_paste(text: &str, multiline: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    chars.next();
                    while let Some(next) = chars.next() {
                        if next == '\x07' {
                            break;
                        }
                        if next == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\u{9b}' => {
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            '\u{90}' | '\u{98}' | '\u{9d}'..='\u{9f}' => {
                while let Some(next) = chars.next() {
                    if matches!(next, '\x07' | '\u{9c}') {
                        break;
                    }
                    if next == '\x1b' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                if multiline {
                    out.push('\n');
                }
            }
            '\n' => {
                if multiline {
                    out.push('\n');
                }
            }
            '\t' => out.push_str("    "),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// The name of the editor ctrl+g would open.
pub(in super::super) fn editor_name() -> String {
    command_name(&editor_command())
}

pub(in super::super) fn editor_command() -> String {
    selected_editor(
        env::var("VISUAL").ok(),
        env::var("EDITOR").ok(),
        if cfg!(windows) {
            "start /wait notepad"
        } else {
            "vi"
        },
    )
}

fn selected_editor(visual: Option<String>, editor: Option<String>, fallback: &str) -> String {
    let values = [visual, editor];
    values
        .iter()
        .flatten()
        .map(String::as_str)
        .map(trimmed)
        .find(|value| !value.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

#[cfg(test)]
pub(super) fn named_editor(visual: Option<String>, editor: Option<String>) -> String {
    // The name fixtures exercise the Windows fallback on every test host.
    command_name(&selected_editor(visual, editor, "start /wait notepad"))
}

/// The editor command is VISUAL, trimmed, if that is not empty, else EDITOR so, else
/// 'start /wait notepad', as the comparator reads both variables
/// (fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json). Its name comes from the IDE
/// table by the whole command (fixtures/terminal/editor-ide-name-hint-120x40.json); else from
/// a table by the whole command, lowercased; else by the base name of its first space-separated
/// word, lowercased; else it is that lowercased base name with its first letter capitalized, or
/// the whole command so when it has no base name (fixtures/terminal/editor-name-hint-120x40.json).
pub(in super::super) fn command_name(command: &str) -> String {
    const IDES: [(&str, &str); 18] = [
        ("cursor", "Cursor"),
        ("windsurf", "Devin Desktop"),
        ("vscode", "VS Code"),
        ("intellij", "IntelliJ IDEA"),
        ("pycharm", "PyCharm"),
        ("webstorm", "WebStorm"),
        ("phpstorm", "PhpStorm"),
        ("rubymine", "RubyMine"),
        ("clion", "CLion"),
        ("goland", "GoLand"),
        ("rider", "Rider"),
        ("datagrip", "DataGrip"),
        ("appcode", "AppCode"),
        ("dataspell", "DataSpell"),
        ("aqua", "Aqua"),
        ("gateway", "Gateway"),
        ("fleet", "Fleet"),
        ("androidstudio", "Android Studio"),
    ];
    const NAMES: [(&str, &str); 12] = [
        ("code", "VS Code"),
        ("cursor", "Cursor"),
        ("windsurf", "Devin Desktop"),
        ("antigravity", "Antigravity"),
        ("vi", "Vim"),
        ("vim", "Vim"),
        ("nano", "nano"),
        ("notepad", "Notepad"),
        ("start /wait notepad", "Notepad"),
        ("emacs", "Emacs"),
        ("subl", "Sublime Text"),
        ("atom", "Atom"),
    ];
    let look_up = |key: &str| {
        NAMES
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, shown)| shown)
    };
    if let Some((_, shown)) = IDES.iter().find(|(key, _)| *key == command) {
        return (*shown).to_owned();
    }
    if let Some(shown) = look_up(&command.to_lowercase()) {
        return (*shown).to_owned();
    }
    let first = command.split(' ').next().unwrap_or_default();
    let base = Path::new(first)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .filter(|name| !name.is_empty());
    let capitalized = |text: &str| {
        let mut chars = text.chars();
        chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    };
    match base {
        Some(base) => look_up(&base).map_or_else(|| capitalized(&base), |shown| (*shown).into()),
        None => capitalized(&command.to_lowercase()),
    }
}

/// `value` without the whitespace at either end that JavaScript's trim removes, as the comparator
/// trims what it reads from the environment: Unicode's white space but U+0085, and U+FEFF
/// (fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json measured U+FEFF and U+00A0
/// trimmed and U+0085 kept).
fn trimmed(value: &str) -> &str {
    value.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}
