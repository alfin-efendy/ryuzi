//! The terminal the shell runs in, as its environment variables name it, and what
//! `/terminal-setup` does there: the menu's description of the command and the setup it runs
//! (fixtures/terminal/terminal-setup-120x40.json). The names and their order are the
//! comparator's: the first variable of the order that is set and not empty names the terminal.

/// The JetBrains IDEs a macOS bundle identifier names, in the order they are matched.
const JETBRAINS: &[&str] = &[
    "pycharm",
    "intellij",
    "webstorm",
    "phpstorm",
    "rubymine",
    "clion",
    "goland",
    "rider",
    "datagrip",
    "appcode",
    "dataspell",
    "aqua",
    "gateway",
    "fleet",
    "jetbrains",
    "androidstudio",
];

/// The terminals where Shift+Enter already works, and the name the setup message gives each.
const NATIVE: &[(&str, &str)] = &[
    ("ghostty", "Ghostty"),
    ("kitty", "Kitty"),
    ("iTerm.app", "iTerm2"),
    ("WezTerm", "WezTerm"),
    ("WarpTerminal", "Warp"),
    ("windows-terminal", "Windows Terminal"),
];

/// The terminals the menu's description says Shift+Enter already works in.
const DESCRIBED_NATIVE: &[(&str, &str)] = &[
    ("ghostty", "Ghostty"),
    ("kitty", "Kitty"),
    ("WarpTerminal", "Warp"),
    ("WezTerm", "WezTerm"),
    ("windows-terminal", "Windows Terminal 1.25 or later"),
];

/// The name of the terminal that the variables `var` give, or `None`. A value that is empty
/// counts as unset.
pub fn identity(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    let var = |name: &str| var(name).filter(|value| !value.is_empty());
    let set = |name: &str| var(name).is_some();
    if set("CURSOR_TRACE_ID") {
        return Some("cursor".into());
    }
    let askpass = var("VSCODE_GIT_ASKPASS_MAIN")
        .unwrap_or_default()
        .to_lowercase();
    if askpass.contains("cursor") {
        return Some("cursor".into());
    }
    if names_devin(&askpass) {
        return Some("windsurf".into());
    }
    if askpass.contains("antigravity") {
        return Some("antigravity".into());
    }
    if let Some(bundle) = var("__CFBundleIdentifier").map(|bundle| bundle.to_lowercase()) {
        if bundle.contains("vscodium") {
            return Some("codium".into());
        }
        if bundle.contains("windsurf") || bundle.contains("devin") {
            return Some("windsurf".into());
        }
        if bundle.contains("com.google.android.studio") {
            return Some("androidstudio".into());
        }
        if let Some(ide) = JETBRAINS.iter().find(|ide| bundle.contains(*ide)) {
            return Some((*ide).into());
        }
    }
    if set("VisualStudioVersion") {
        return Some("visualstudio".into());
    }
    if var("TERMINAL_EMULATOR").as_deref() == Some("JetBrains-JediTerm") {
        return Some("pycharm".into());
    }
    let term = var("TERM");
    if term.as_deref() == Some("xterm-ghostty") {
        return Some("ghostty".into());
    }
    if term.as_deref().is_some_and(|term| term.contains("kitty")) {
        return Some("kitty".into());
    }
    if let Some(program) = var("TERM_PROGRAM") {
        let devin = program.to_lowercase();
        if matches!(devin.as_str(), "devin" | "devin desktop" | "devin-desktop") {
            return Some("windsurf".into());
        }
        return Some(program);
    }
    for (name, terminal) in [
        ("TMUX", "tmux"),
        ("STY", "screen"),
        ("KONSOLE_VERSION", "konsole"),
        ("GNOME_TERMINAL_SERVICE", "gnome-terminal"),
        ("XTERM_VERSION", "xterm"),
        ("VTE_VERSION", "vte-based"),
        ("TERMINATOR_UUID", "terminator"),
        ("KITTY_WINDOW_ID", "kitty"),
        ("ALACRITTY_LOG", "alacritty"),
        ("TILIX_ID", "tilix"),
        ("WT_SESSION", "windows-terminal"),
    ] {
        if set(name) {
            return Some(terminal.into());
        }
    }
    if set("SESSIONNAME") && term.as_deref() == Some("cygwin") {
        return Some("cygwin".into());
    }
    if let Some(system) = var("MSYSTEM") {
        return Some(system.to_lowercase());
    }
    if set("ConEmuANSI") || set("ConEmuPID") || set("ConEmuTask") {
        return Some("conemu".into());
    }
    if let Some(distribution) = var("WSL_DISTRO_NAME") {
        return Some(format!("wsl-{distribution}"));
    }
    if set("SSH_CONNECTION") || set("SSH_CLIENT") || set("SSH_TTY") {
        return Some("ssh-session".into());
    }
    if let Some(term) = term {
        for known in ["alacritty", "rxvt", "termite"] {
            if term.contains(known) {
                return Some(known.into());
            }
        }
        return Some(term);
    }
    None
}

/// Whether the variables `var` give mark a terminal that shows Unicode glyphs, as the reference
/// tests them before it chooses its glyph table (chunk-hek8j1zg.js;
/// fixtures/terminal/terminal-glyphs.json). A value that is empty counts as unset; the others are
/// compared whole and by case.
pub fn unicode(var: impl Fn(&str) -> Option<String>) -> bool {
    let var = |name: &str| var(name).filter(|value| !value.is_empty());
    let is = |name: &str, values: &[&str]| var(name).is_some_and(|value| values.contains(&&*value));
    is(
        "TERM",
        &[
            "alacritty",
            "rxvt-unicode",
            "rxvt-unicode-256color",
            "xterm-256color",
        ],
    ) || is("TERM_PROGRAM", &["Terminus-Sublime", "vscode"])
        || is("TERMINAL_EMULATOR", &["JetBrains-JediTerm"])
        || is("ConEmuTask", &["{cmd::Cmder}"])
        || var("TERMINUS_SUBLIME").is_some()
        || var("WT_SESSION").is_some()
}

/// Whether the askpass helper's path is Devin Desktop's, or Windsurf's before it.
fn names_devin(askpass: &str) -> bool {
    if ["windsurf", "devin.app", "devin desktop", "devin-desktop"]
        .iter()
        .any(|name| askpass.contains(name))
    {
        return true;
    }
    let path = askpass.replace('\\', "/");
    ["appdata/local/devin/", "appdata/local/programs/devin/"]
        .iter()
        .any(|folder| path.contains(folder))
}

/// An editor of the VS Code family whose keys, scrolling and GPU setting the setup changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editor {
    VsCode,
    Cursor,
    Devin,
}

impl Editor {
    /// The editor's name in the setup's messages.
    pub fn name(self) -> &'static str {
        match self {
            Editor::VsCode => "VSCode",
            Editor::Cursor => "Cursor",
            Editor::Devin => "Devin Desktop",
        }
    }

    /// The folders under the roaming application data that may hold the editor's `User`
    /// settings folder, the first one that exists being used, else the last.
    pub fn folders(self) -> &'static [&'static str] {
        match self {
            Editor::VsCode => &["Code"],
            Editor::Cursor => &["Cursor"],
            Editor::Devin => &["Devin", "Windsurf"],
        }
    }
}

/// What `/terminal-setup` does in a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Setup {
    /// Shift+Enter already works there: the terminal's name in the message.
    Native(&'static str),
    /// Windows Terminal that did not answer the kitty keyboard query: older than 1.25.
    OlderWindowsTerminal,
    /// Not a terminal the setup changes, which the message names.
    Elsewhere { terminal: Option<String> },
    /// The editor's keys, scrolling and GPU settings.
    Editor(Editor),
    /// Alacritty's configuration file.
    Alacritty,
    /// Zed's keymap.
    Zed,
}

/// The setup for `terminal`. `kitty_keyboard` says whether the terminal answered the kitty
/// keyboard query.
pub fn setup(terminal: Option<&str>, kitty_keyboard: bool) -> Setup {
    if terminal == Some("windows-terminal") && !kitty_keyboard {
        return Setup::OlderWindowsTerminal;
    }
    if let Some(name) = terminal.and_then(|terminal| lookup(NATIVE, terminal)) {
        return Setup::Native(name);
    }
    match terminal {
        Some("vscode") => Setup::Editor(Editor::VsCode),
        Some("cursor") => Setup::Editor(Editor::Cursor),
        Some("windsurf") => Setup::Editor(Editor::Devin),
        Some("alacritty") => Setup::Alacritty,
        Some("zed") => Setup::Zed,
        _ => Setup::Elsewhere {
            terminal: terminal.map(str::to_owned),
        },
    }
}

/// The description of `/terminal-setup` in the command menu, for `terminal`.
pub fn setup_description(terminal: Option<&str>) -> String {
    if terminal == Some("Apple_Terminal") {
        return "Turn on \"Use Option as Meta key\" for Option+Enter newlines and turn off the audible bell (stays on in screen-reader mode)".into();
    }
    if let Some(name) = terminal.and_then(|terminal| lookup(DESCRIBED_NATIVE, terminal)) {
        return format!("Check terminal setup (Shift+Enter already works in {name})");
    }
    match terminal {
        Some("vscode" | "cursor" | "windsurf") => "Set up Shift+Enter for newlines and faster scrolling, and turn off GPU acceleration to prevent garbled text".into(),
        _ => "Set up Shift+Enter for newlines".into(),
    }
}

fn lookup(table: &[(&str, &'static str)], terminal: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(key, _)| *key == terminal)
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    const FIXTURE: &str =
        include_str!("../../../../tests/fixtures/terminal/terminal-setup-120x40.json");

    /// The cases of the fixture's identity and pairs tables.
    fn recorded() -> Vec<Value> {
        let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
        fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|case| matches!(case["table"].as_str(), Some("identities" | "pairs")))
            .cloned()
            .collect()
    }

    fn identity_of(case: &Value) -> Option<String> {
        let variables = case["variables"].as_object().unwrap().clone();
        identity(|name| {
            variables
                .get(name)
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
    }

    #[test]
    fn each_recorded_set_of_variables_names_the_recorded_terminal() {
        let cases = recorded();
        assert_eq!(cases.len(), 63);
        for case in cases {
            assert_eq!(
                identity_of(&case).as_deref(),
                case["identity"].as_str(),
                "{}",
                case["name"]
            );
        }
    }

    fn unicode_of(variables: &Value) -> bool {
        let variables = variables.as_object().unwrap().clone();
        unicode(|name| {
            variables
                .get(name)
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
    }

    /// Every case of the recording, absent, empty and conflicting markers included: the menu's
    /// pointer and the echo row's are '❯' exactly where the variables mark a Unicode terminal.
    #[test]
    fn the_recorded_pointer_follows_the_unicode_markers() {
        let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 70);
        for case in cases {
            let pointer = case["menu"]["pointer"].as_str().unwrap();
            assert_eq!(
                case["result"]["rows"][0].as_str().unwrap(),
                format!("{pointer} /terminal-setup"),
                "{}",
                case["name"]
            );
            let expected = match pointer {
                "❯" => true,
                ">" => false,
                other => panic!("pointer {other}"),
            };
            assert_eq!(unicode_of(&case["variables"]), expected, "{}", case["name"]);
        }
    }

    /// The variable tests read from the source that no recording shows.
    #[test]
    fn the_source_only_markers_follow_the_reference() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/terminal/terminal-glyphs.json"
        ))
        .unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            assert_eq!(
                unicode_of(&case["variables"]),
                case["unicode"].as_bool().unwrap(),
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn the_menu_describes_the_setup_of_each_recorded_terminal() {
        for case in recorded() {
            assert_eq!(
                setup_description(case["identity"].as_str()),
                case["menu"]["description"].as_str().unwrap(),
                "{}",
                case["name"]
            );
        }
    }
}
