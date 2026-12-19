//! `/terminal-setup`: the rows it prints under its line, in the terminal's own wording, and the
//! files it writes there: the Shift+Enter key binding of an editor of the VS Code family with its
//! scrolling and GPU settings, Alacritty's or Zed's (fixtures/terminal/terminal-setup-120x40.json).
//! A file the setup changes is copied first to `<file>.<8 hex digits>.bak`. Once a binding is
//! installed or found, the global state file records `shiftEnterKeyBindingInstalled`.

mod jsonc;

use std::env;
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::Value;

use self::jsonc::Step;
use crate::adapters::output::profile;
use crate::domain::terminal::{self, Editor, Setup};

const SCROLLING: &str = "terminal.integrated.mouseWheelScrollSensitivity";
const GPU: &str = "terminal.integrated.gpuAcceleration";
/// The sequence the bindings send for Shift+Enter: Esc and a carriage return.
const NEWLINE: &str = "\u{1b}\r";

const NO_CONFIGURATION: &str = "No configuration needed. Just use Shift+Enter to add newlines.";
const TMUX: &str = "Inside tmux, Shift+Enter also needs these lines in ~/.tmux.conf:
  set -s extended-keys on
  set -as terminal-features 'xterm*:extkeys'
Then run tmux source-file ~/.tmux.conf, detach and reattach, and restart Ryuzi.";

/// Where the setup reads and writes: the home folder, and the values of `APPDATA` and
/// `XDG_CONFIG_HOME`.
struct Places {
    home: PathBuf,
    app_data: Option<PathBuf>,
    config_home: Option<PathBuf>,
}

/// A variable of this process's environment; an empty one counts as unset.
fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

/// The menu's description of `/terminal-setup` for the terminal this process runs in.
pub fn description_here() -> String {
    let identity = terminal::identity(var);
    if matches!(
        identity.as_deref(),
        Some("iTerm.app" | "tmux" | "screen") | None
    ) && var("__CFBundleIdentifier").as_deref() == Some("com.googlecode.iterm2")
    {
        return "Turn on iTerm2 clipboard access for /copy".into();
    }
    terminal::setup_description(identity.as_deref())
}

/// Runs the setup for the terminal this process runs in and returns the rows it prints. The
/// answer to the kitty keyboard query is not read: Windows Terminal counts as older than 1.25.
pub fn run_here() -> Vec<String> {
    let identity = terminal::identity(var);
    let setup = terminal::setup(identity.as_deref(), false);
    let places = Places {
        home: profile::home_dir().unwrap_or_default(),
        app_data: var("APPDATA").map(PathBuf::from),
        config_home: var("XDG_CONFIG_HOME").map(PathBuf::from),
    };
    run(
        &setup,
        var("TERM_PROGRAM").as_deref() == Some("tmux"),
        &places,
    )
}

/// Runs `setup` and returns the rows it prints. `tmux` says whether `TERM_PROGRAM` is `tmux`.
fn run(setup: &Setup, tmux: bool, places: &Places) -> Vec<String> {
    let closing = match tmux {
        true => TMUX,
        false => NO_CONFIGURATION,
    };
    let text = match setup {
        Setup::Native(name) => {
            format!("Shift+Enter is natively supported in {name}.\n\n{closing}")
        }
        Setup::OlderWindowsTerminal => "Shift+Enter needs Windows Terminal 1.25 or later, and this looks like an older version.

To add a newline here, press Ctrl+J, or type a backslash and press Enter. For Shift+Enter, update Windows Terminal, or install Windows Terminal Preview if no update reaches 1.25.".to_owned(),
        Setup::Elsewhere { terminal } => {
            let terminal = terminal.as_deref().unwrap_or("your current terminal");
            let tmux = match tmux {
                true => format!("\n\n{TMUX}"),
                false => String::new(),
            };
            let clipboard = if var("LC_TERMINAL").as_deref() == Some("iTerm2") {
                r#"

You seem to be connected from iTerm2 on another computer. For /copy to reach your clipboard there, on that computer open:
iTerm2 → Settings → General → Selection → check "Applications in terminal may access clipboard""#
            } else {
                ""
            };
            format!("Terminal setup can't run from {terminal}.

This command sets up Shift+Enter for multi-line prompts.
You can already use backslash (\\) + return to add newlines.

To set up the shortcut (optional):
1. Exit tmux/screen temporarily
2. Run /terminal-setup directly in one of these terminals:
   • IDE: VSCode, Cursor, Devin Desktop, Zed
   • Other: Alacritty
3. Return to tmux/screen - settings will persist

iTerm2, WezTerm, Ghostty, Kitty, Warp, and Windows Terminal support Shift+Enter natively.{tmux}{clipboard}")
        }
        Setup::Editor(editor) if remote_editor() => installed(Ok(remote_instructions(editor.name()))),
        Setup::Editor(editor) => installed(editor_setup(*editor, &places.home)),
        Setup::Alacritty => installed(alacritty(places)),
        Setup::Zed => installed(zed(places)),
    };
    let text = text.strip_suffix('\n').unwrap_or(&text);
    text.split('\n').map(str::to_owned).collect()
}

/// The message of a setup that installs a binding, which the global state then records; a
/// failure is its own message and records nothing.
fn installed(outcome: Result<String, String>) -> String {
    match outcome {
        Ok(message) => {
            let _ = profile::record_shift_enter_binding();
            message
        }
        Err(message) => message,
    }
}

fn remote_editor() -> bool {
    ["VSCODE_GIT_ASKPASS_MAIN", "PATH"]
        .into_iter()
        .filter_map(var)
        .any(|path| {
            [
                ".vscode-server",
                ".cursor-server",
                ".windsurf-server",
                ".devin-server",
            ]
            .iter()
            .any(|server| path.contains(server))
        })
}

fn remote_instructions(name: &str) -> String {
    format!(
        r#"Can't install keybindings from a remote {name} session.

{name} keybindings must be installed on your local machine, not the remote server.

To install the Shift+Enter keybinding:
1. Open {name} on your local machine (not connected to remote)
2. Open the Command Palette (Cmd/Ctrl+Shift+P) → "Preferences: Open Keyboard Shortcuts (JSON)"
3. Add this keybinding (the file must be a JSON array):

[
  {{
    "key": "shift+enter",
    "command": "workbench.action.terminal.sendSequence",
    "args": {{ "text": "\u001b\r" }},
    "when": "terminalFocus"
  }}
]
{}{}"#,
        advice(name, SCROLLING),
        advice(name, GPU)
    )
}

/// The editor's settings folder: the first of its folders under the home's roaming
/// application data that exists, else the last.
fn editor_folder(editor: Editor, home: &Path) -> PathBuf {
    let roaming = home.join("AppData").join("Roaming");
    let folders = editor.folders();
    folders
        .iter()
        .map(|folder| roaming.join(folder).join("User"))
        .find(|folder| folder.exists())
        .unwrap_or_else(|| roaming.join(folders[folders.len() - 1]).join("User"))
}

fn editor_setup(editor: Editor, home: &Path) -> Result<String, String> {
    let folder = editor_folder(editor, home);
    let name = editor.name();
    let mut message = keybinding(name, &folder).map_err(|_| {
        format!("Error: Couldn't install the {name} terminal Shift+Enter key binding")
    })?;
    let settings = folder.join("settings.json");
    message.push_str(&setting(name, &settings, SCROLLING, Value::from(3)));
    message.push_str(&setting(name, &settings, GPU, Value::from("off")));
    Ok(message)
}

fn keybinding(name: &str, folder: &Path) -> io::Result<String> {
    fs::create_dir_all(folder)?;
    let path = folder.join("keybindings.json");
    let see = format!("See {}\n", path.display());
    let (text, existed) = read(&path)?;
    if existed {
        let backup = backup_path(&path);
        if fs::copy(&path, &backup).is_err() {
            return Ok(format!(
                "Couldn't back up your {name} terminal keybindings, so they weren't changed.\n{see}Backup path: {}\n",
                backup.display()
            ));
        }
    }
    let text = text
        .as_deref()
        .filter(|text| !text.trim().is_empty())
        .unwrap_or("[]");
    let Some(Value::Array(bindings)) = jsonc::parse(text) else {
        return Err(io::ErrorKind::InvalidData.into());
    };
    let binding = serde_json::json!({
        "key": "shift+enter",
        "command": "workbench.action.terminal.sendSequence",
        "args": { "text": NEWLINE },
        "when": "terminalFocus"
    });
    let same = |found: &&Value| {
        ["key", "command", "when"]
            .iter()
            .all(|member| found.get(member) == binding.get(member))
    };
    if let Some(found) = bindings.iter().find(same) {
        return Ok(match found["args"]["text"] == binding["args"]["text"] {
            true => format!("{name} terminal Shift+Enter key binding already configured\n{see}"),
            false => format!(
                "{name} already has a Shift+Enter terminal binding with different args; leaving it as-is.\n{see}"
            ),
        });
    }
    let written = jsonc::insert(text, &[], None, &binding, 4).ok_or(io::ErrorKind::InvalidData)?;
    fs::write(&path, written)?;
    Ok(format!(
        "Installed {name} terminal Shift+Enter key binding\n{see}"
    ))
}

fn advice(name: &str, key: &str) -> String {
    match key {
        SCROLLING => format!("For smoother scrolling, set \"{SCROLLING}\": 3 in {name} settings.\n"),
        _ => format!(
            "To fix garbled text, set \"{GPU}\": \"off\" in {name} settings (undo: set it back to \"auto\").\n"
        ),
    }
}

/// Sets `key` in the editor's settings file at `path` unless it already holds it.
fn setting(name: &str, path: &Path, key: &str, value: Value) -> String {
    let see = format!("See {}\n", path.display());
    let advice = advice(name, key);
    let failed = format!("Couldn't update {name} settings.json.\n{advice}");
    let Ok((text, existed)) = read(path) else {
        return failed;
    };
    let text = text.unwrap_or_else(|| "{}".to_owned());
    let Some(Value::Object(settings)) = jsonc::parse(&text) else {
        return format!("{name} settings.json isn't a JSON object; not modifying it.\n{advice}");
    };
    match key {
        SCROLLING if settings.contains_key(key) => {
            return format!("{name} {SCROLLING} already set; leaving as-is\n{see}")
        }
        GPU if settings.get(key) == Some(&value) => {
            return format!("{name} GPU acceleration already off; leaving as-is\n{see}")
        }
        _ => {}
    }
    let Some(written) = jsonc::insert(&text, &[], Some(key), &value, 4) else {
        return failed;
    };
    if existed && fs::copy(path, backup_path(path)).is_err() {
        return format!("Couldn't back up {name} settings.json; not modifying it.\n{advice}");
    }
    if fs::write(path, written).is_err() {
        return failed;
    }
    match key {
        SCROLLING => format!("Set {name} terminal scroll sensitivity to 3\n{see}"),
        _ => format!(
            "Turned off {name} GPU acceleration to fix garbled text\nReload the {name} window to apply. Undo: set \"{GPU}\" back to \"auto\".\n{see}"
        ),
    }
}

/// Windows's ERROR_BAD_PATHNAME (ENOENT to the reference), ERROR_PRIVILEGE_NOT_HELD (EPERM) and
/// ERROR_CANT_RESOLVE_FILENAME (ELOOP), for which Rust has no stable kind of the same meaning.
const BAD_PATHNAME: i32 = 161;
const PRIVILEGE_NOT_HELD: i32 = 1314;
const CANT_RESOLVE_FILENAME: i32 = 1921;
/// What the command prints when an Alacritty candidate is a folder.
const IS_A_DIRECTORY: &str = "Error: EISDIR: illegal operation on a directory, read";

/// Whether a failed read of an Alacritty candidate means the next candidate is read, as `_n`
/// (chunk-qvmafw23.js) decides: ENOENT, EACCES, EPERM, ENOTDIR, ELOOP, ENAMETOOLONG and EROFS,
/// as Rust reports them on Windows.
fn skips_candidate(error: &io::Error) -> bool {
    use io::ErrorKind::*;
    matches!(
        error.kind(),
        NotFound | PermissionDenied | NotADirectory | InvalidFilename | ReadOnlyFilesystem
    ) || (cfg!(windows)
        && matches!(
            error.raw_os_error(),
            Some(BAD_PATHNAME | PRIVILEGE_NOT_HELD | CANT_RESOLVE_FILENAME)
        ))
}

fn alacritty(places: &Places) -> Result<String, String> {
    let mut candidates = vec![match &places.config_home {
        Some(config) => config.join("alacritty").join("alacritty.toml"),
        None => places
            .home
            .join(".config")
            .join("alacritty")
            .join("alacritty.toml"),
    }];
    if let Some(app_data) = &places.app_data {
        candidates.push(app_data.join("alacritty").join("alacritty.toml"));
    }
    let failed = || "Error: Couldn't install the Alacritty Shift+Enter key binding".to_owned();
    let mut found = None;
    for candidate in &candidates {
        match fs::read_to_string(candidate) {
            Ok(text) => {
                found = Some((candidate.clone(), text));
                break;
            }
            // Windows refuses to open a folder as a file; the reference opens it, and its
            // read fails with EISDIR, which it does not skip and does not catch.
            Err(_) if candidate.is_dir() => return Err(IS_A_DIRECTORY.to_owned()),
            Err(error) if skips_candidate(&error) => {}
            Err(_) => return Err(failed()),
        }
    }
    let (path, text) = match found {
        Some((path, text)) => {
            let see = format!("See {}\n", path.display());
            if text.contains("mods = \"Shift\"") && text.contains("key = \"Return\"") {
                return Ok(format!(
                    "Alacritty Shift+Enter key binding already configured\n{see}"
                ));
            }
            let backup = backup_path(&path);
            if fs::copy(&path, &backup).is_err() {
                return Ok(format!(
                    "Couldn't back up your Alacritty config, so nothing was changed.\n{see}Backup path: {}\n",
                    backup.display()
                ));
            }
            (path, text)
        }
        None => {
            let path = candidates.swap_remove(0);
            fs::create_dir_all(path.parent().unwrap()).map_err(|_| failed())?;
            (path, String::new())
        }
    };
    let mut written = text;
    if !written.is_empty() && !written.ends_with('\n') {
        written.push('\n');
    }
    written.push_str(
        "\n[[keyboard.bindings]]\nkey = \"Return\"\nmods = \"Shift\"\nchars = \"\\u001B\\r\"\n",
    );
    fs::write(&path, written).map_err(|_| failed())?;
    Ok(format!(
        "Installed Alacritty Shift+Enter key binding\nRestart Alacritty if Shift+Enter doesn't work yet\nSee {}\n",
        path.display()
    ))
}

fn zed(places: &Places) -> Result<String, String> {
    let folder = places.home.join(".config").join("zed");
    let path = folder.join("keymap.json");
    let see = format!("See {}\n", path.display());
    let failed = || "Error: Couldn't install the Zed Shift+Enter key binding".to_owned();
    let example = r#"{ "context": "Terminal", "bindings": { "shift-enter": ["terminal::SendText", "\u001b\r"] } }"#;
    let by_hand = format!(
        "To add the binding yourself, add this block to the keymap array in {}:\n{example}\n",
        path.display()
    );
    let unreadable =
        || format!("Couldn't read your Zed keymap, so it was left unchanged.\n{by_hand}");
    let installed = format!("Installed Zed Shift+Enter key binding\n{see}");
    fs::create_dir_all(&folder).map_err(|_| failed())?;
    let (text, link) = match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_dir() => return Err(failed()),
        Ok(metadata) => {
            let link = metadata.is_symlink();
            let (text, _) = read(&path).map_err(|_| unreadable())?;
            if metadata.is_file() && text.is_none() {
                return Err(unreadable());
            }
            (text, link)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => (None, false),
        Err(_) => return Err(unreadable()),
    };
    let link_warning = "Your Zed keymap is a symbolic link, so it was left unchanged.";
    let sequence = serde_json::json!(["terminal::SendText", NEWLINE]);
    let block = serde_json::json!({
        "context": "Terminal",
        "bindings": { "shift-enter": sequence }
    });
    let text = text.unwrap_or_default();
    if text.trim().is_empty() {
        if link {
            return Err(format!(
                "{link_warning}\nTo add the binding yourself, put this in {}:\n[{example}]\nThen run /terminal-setup.\n",
                path.display()
            ));
        }
        let mut written = serde_json::to_string_pretty(&Value::Array(vec![block])).unwrap();
        written.push('\n');
        publish_keymap(&path, &written).map_err(|_| failed())?;
        return Ok(installed);
    }
    let Some(Value::Array(blocks)) = jsonc::parse(&text) else {
        return Err(format!(
            "Your Zed keymap isn't a readable list of keybindings, so it was left unchanged.\n{by_hand}"
        ));
    };
    let terminal = |block: &Value| block["context"] == "Terminal" && block["bindings"].is_object();
    let bound = |block: &Value| terminal(block) && block["bindings"].get("shift-enter").is_some();
    if blocks.iter().any(bound) {
        return Ok(format!(
            "Zed Shift+Enter key binding already configured\n{see}"
        ));
    }
    if link {
        return Err(format!(
            "{link_warning}\n{by_hand}Then run /terminal-setup.\n"
        ));
    }
    if fs::copy(&path, backup_path(&path)).is_err() {
        return Err(format!(
            "Couldn't back up your Zed keymap; not modifying it.\n{by_hand}"
        ));
    }
    let edited = match blocks.iter().position(terminal) {
        Some(at) => jsonc::insert(
            &text,
            &[Step::Index(at), Step::Key("bindings")],
            Some("shift-enter"),
            &sequence,
            2,
        ),
        None => jsonc::insert(&text, &[], None, &block, 2),
    };
    match edited.filter(
        |text| matches!(jsonc::parse(text), Some(Value::Array(items)) if items.iter().any(bound)),
    ) {
        Some(written) => {
            publish_keymap(&path, &written).map_err(|_| failed())?;
            Ok(installed)
        }
        None => Err(format!(
            "Couldn't update your Zed keymap, so it was left unchanged.\n{by_hand}"
        )),
    }
}

/// The file's text, `None` when it is missing, and whether it existed.
fn read(path: &Path) -> io::Result<(Option<String>, bool)> {
    match fs::read_to_string(path) {
        Ok(text) => Ok((Some(text), true)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok((None, false)),
        Err(error) => Err(error),
    }
}

/// `<path>.<8 hex digits>.bak`.
fn backup_path(path: &Path) -> PathBuf {
    let random = RandomState::new().hash_one(Instant::now()) as u32;
    PathBuf::from(format!("{}.{random:08x}.bak", path.display()))
}

/// Replace the keymap as a whole so other links retain the original contents.
fn publish_keymap(path: &Path, text: &str) -> io::Result<()> {
    let stage = backup_path(path).with_extension("tmp");
    let mut file = fs::File::create_new(&stage)?;
    let written = file.write_all(text.as_bytes());
    drop(file);
    let result = written.and_then(|()| fs::rename(&stage, path));
    if result.is_err() {
        let _ = fs::remove_file(&stage);
    }
    result
}

#[cfg(test)]
mod tests;
