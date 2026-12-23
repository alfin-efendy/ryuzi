//! The key action table: the reference's default bindings of every context it gives keys
//! (chunk-z0vtgbmd.js `g8`), the lookup that gives a decoded key at most one action of the
//! focused contexts, and the chords that wait for their next key (chunk-xp3vtj82.js `Mse`,
//! chunk-b91r404j.js). A binding is written as the reference writes it: a key pattern such as
//! `ctrl+x ctrl+k` (a space between the keys of a chord) and an action `<context>:<action>`.

pub mod file;

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::keys::{Decoded, Name};

/// How long a chord waits for its next key (chunk-b91r404j.js, `Ue` is 3000).
pub const CHORD_TIMEOUT: Duration = Duration::from_secs(3);

/// A context of the action table. The reference names 32 (chunk-z0vtgbmd.js `R8t`); these are
/// the 29 that `g8` gives default keys, all but ProactivityMenu, MessageSelector and SessionTabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    Global,
    Chat,
    Autocomplete,
    HistorySearch,
    Attachments,
    Task,
    DiffPanel,
    FeedbackSurvey,
    Settings,
    Confirmation,
    HeldMessage,
    PermissionPrompt,
    Tabs,
    Transcript,
    ThemePicker,
    Scroll,
    Help,
    Footer,
    AbovePrompt,
    AbovePromptInput,
    AbovePromptSelect,
    Pane,
    PaneField,
    DiffDialog,
    ModelPicker,
    EffortSlider,
    Select,
    Plugin,
    Agents,
}

impl Context {
    /// The order in which the focused contexts are tried: a later one only when no earlier one
    /// binds the key. A screen's own context comes before the composer's contexts, Chat and
    /// Global, as in the reference a later block of `g8` wins over an earlier one; the screens
    /// keep that order among themselves, and the six contexts of the composer theirs.
    pub const ORDER: [Context; 29] = [
        Context::Agents,
        Context::Plugin,
        Context::Select,
        Context::EffortSlider,
        Context::ModelPicker,
        Context::DiffDialog,
        Context::PaneField,
        Context::Pane,
        Context::AbovePromptSelect,
        Context::AbovePromptInput,
        Context::AbovePrompt,
        Context::Footer,
        Context::Help,
        Context::Scroll,
        Context::ThemePicker,
        Context::Transcript,
        Context::Tabs,
        Context::PermissionPrompt,
        Context::HeldMessage,
        Context::Confirmation,
        Context::Settings,
        Context::FeedbackSurvey,
        Context::DiffPanel,
        Context::Autocomplete,
        Context::HistorySearch,
        Context::Attachments,
        Context::Task,
        Context::Chat,
        Context::Global,
    ];
}

/// The system the default keys are for: the image paste key differs (chunk-z0vtgbmd.js `b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Wsl,
    MacOs,
    Other,
}

impl Platform {
    pub fn current() -> Platform {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::MacOs
        } else if std::env::var_os("WSL_DISTRO_NAME").is_some() {
            Platform::Wsl
        } else {
            Platform::Other
        }
    }
}

/// An explicit unbinding has no action. It must also mask the key's own handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub context: Context,
    pub keys: String,
    pub action: Option<String>,
}

/// The default bindings of every context, in the reference's order. `voice:pushToTalk` on
/// `space` (R68) and `app:openArtifact` on `ctrl+]` (R69) are left out: a Space types a space
/// and Ctrl+] does nothing. `chat:cycleMode` is `shift+tab`, as on a terminal with VT input.
pub fn defaults(platform: Platform) -> Vec<Binding> {
    use Context::*;
    let image_paste = match platform {
        Platform::Windows | Platform::Wsl => "alt+v",
        Platform::MacOs | Platform::Other => "ctrl+v",
    };
    // `chat:cycleMode` and `confirm:cycleMode` share one key (`d` in chunk-z0vtgbmd.js).
    let cycle_mode = "shift+tab";
    let mut chat = vec![
        ("escape", "chat:cancel"),
        ("ctrl+l", "chat:clearInput"),
        ("cmd+k", "chat:clearScreen"),
        ("ctrl+x ctrl+k", "chat:killAgents"),
        (cycle_mode, "chat:cycleMode"),
        ("meta+p", "chat:modelPicker"),
        ("ctrl+x ctrl+=", "chat:increaseEffort"),
        ("ctrl+x ctrl+-", "chat:decreaseEffort"),
        ("ctrl+x ctrl+_", "chat:decreaseEffort"),
        ("ctrl+x =", "chat:increaseEffort"),
        ("ctrl+x -", "chat:decreaseEffort"),
        ("shift+up", "chat:increaseEffort"),
        ("shift+down", "chat:decreaseEffort"),
        ("meta+o", "chat:fastMode"),
        ("ctrl+y", "chat:defaultToNewerModel"),
        ("meta+t", "chat:thinkingToggle"),
        ("meta+w", "chat:workflowKeywordToggle"),
        ("enter", "chat:submit"),
        ("ctrl+x enter", "chat:queueSubmit"),
        ("ctrl+x ctrl+s", "chat:sendNow"),
        ("ctrl+enter", "chat:sendNow"),
        ("ctrl+j", "chat:newline"),
        ("up", "history:previous"),
        ("down", "history:next"),
        ("ctrl+_", "chat:undo"),
        ("ctrl+-", "chat:undo"),
        ("ctrl+shift+-", "chat:undo"),
        ("ctrl+shift+_", "chat:undo"),
        ("ctrl+x ctrl+e", "chat:externalEditor"),
        ("ctrl+x ctrl+a", "abovePrompt:toggle"),
        ("ctrl+x tab", "abovePrompt:focus"),
        ("ctrl+g", "chat:externalEditor"),
        ("ctrl+s", "chat:stash"),
        (image_paste, "chat:imagePaste"),
    ];
    if platform == Platform::Wsl {
        chat.push(("ctrl+v", "chat:imagePaste"));
    }
    let scroll_keys = [
        ("ctrl+u", "scroll:halfPageUp"),
        ("ctrl+d", "scroll:halfPageDown"),
        ("ctrl+b", "scroll:fullPageUp"),
        ("ctrl+f", "scroll:fullPageDown"),
        ("ctrl+n", "scroll:lineDown"),
        ("ctrl+p", "scroll:lineUp"),
        ("g", "scroll:top"),
        ("shift+g", "scroll:bottom"),
        ("j", "scroll:lineDown"),
        ("k", "scroll:lineUp"),
        ("space", "scroll:fullPageDown"),
        ("b", "scroll:fullPageUp"),
        ("up", "scroll:lineUp"),
        ("down", "scroll:lineDown"),
        ("home", "scroll:top"),
        ("end", "scroll:bottom"),
    ];
    let mut transcript = vec![
        ("ctrl+e", "transcript:toggleShowAll"),
        ("ctrl+c", "transcript:exit"),
        ("escape", "transcript:exit"),
        ("q", "transcript:exit"),
    ];
    transcript.extend(scroll_keys);
    let pane_scroll = [
        ("up", "pane:scrollUp"),
        ("down", "pane:scrollDown"),
        ("pageup", "pane:pageUp"),
        ("pagedown", "pane:pageDown"),
        ("home", "pane:top"),
        ("end", "pane:bottom"),
    ];
    let mut above_prompt = vec![
        ("tab", "abovePrompt:next"),
        ("right", "abovePrompt:next"),
        ("shift+tab", "abovePrompt:previous"),
        ("left", "abovePrompt:previous"),
        ("enter", "abovePrompt:press"),
        ("space", "abovePrompt:press"),
        ("escape", "abovePrompt:leave"),
    ];
    above_prompt.extend(pane_scroll);
    let mut pane = vec![
        ("tab", "abovePrompt:next"),
        ("shift+tab", "abovePrompt:previous"),
        ("enter", "abovePrompt:press"),
        ("escape", "abovePrompt:leave"),
    ];
    pane.extend(pane_scroll);
    pane.extend([
        ("ctrl+x left", "pane:grow"),
        ("ctrl+x up", "pane:grow"),
        ("ctrl+x right", "pane:shrink"),
        ("ctrl+x down", "pane:shrink"),
        ("ctrl+x x", "pane:close"),
    ]);
    // The context blocks of `g8`, in its order.
    let blocks: Vec<(Context, Vec<(&'static str, &'static str)>)> = vec![
        (
            Global,
            vec![
                ("ctrl+c", "app:interrupt"),
                ("ctrl+d", "app:exit"),
                ("ctrl+t", "app:toggleTodos"),
                ("ctrl+o", "app:toggleTranscript"),
                ("ctrl+shift+b", "app:toggleBrief"),
                ("ctrl+r", "history:search"),
                ("ctrl+up", "app:diffFileListUp"),
                ("ctrl+down", "app:diffFileListDown"),
                ("meta+up", "app:diffFileListUp"),
                ("meta+down", "app:diffFileListDown"),
            ],
        ),
        (DiffPanel, vec![("ctrl+x b", "app:cycleDiffBase")]),
        (
            FeedbackSurvey,
            vec![
                ("ctrl+x 1", "feedbackSurvey:bad"),
                ("ctrl+x 2", "feedbackSurvey:fine"),
                ("ctrl+x 3", "feedbackSurvey:good"),
            ],
        ),
        (Chat, chat),
        (
            Autocomplete,
            vec![
                ("tab", "autocomplete:accept"),
                ("escape", "autocomplete:dismiss"),
                ("up", "autocomplete:previous"),
                ("down", "autocomplete:next"),
            ],
        ),
        (
            Settings,
            vec![
                ("escape", "confirm:no"),
                ("up", "select:previous"),
                ("down", "select:next"),
                ("k", "select:previous"),
                ("j", "select:next"),
                ("ctrl+p", "select:previous"),
                ("ctrl+n", "select:next"),
                ("home", "select:first"),
                ("end", "select:last"),
                ("pageup", "select:pageUp"),
                ("pagedown", "select:pageDown"),
                ("space", "select:accept"),
                ("enter", "select:accept"),
                ("/", "settings:search"),
                ("r", "settings:retry"),
                ("d", "settings:periodDay"),
                ("w", "settings:periodWeek"),
                ("f", "settings:fixUsage"),
                ("t", "settings:sortByTokens"),
                ("ctrl+u", "scroll:halfPageUp"),
                ("ctrl+d", "scroll:halfPageDown"),
            ],
        ),
        (
            Confirmation,
            vec![
                ("enter", "confirm:yes"),
                ("escape", "confirm:no"),
                ("up", "confirm:previous"),
                ("down", "confirm:next"),
                ("tab", "confirm:nextField"),
                ("space", "confirm:toggle"),
                (cycle_mode, "confirm:cycleMode"),
            ],
        ),
        (HeldMessage, vec![("ctrl+x a", "heldMessage:alwaysDeliver")]),
        (
            PermissionPrompt,
            vec![
                ("ctrl+x ctrl+r", "permissionPrompt:reportUnwanted"),
                ("ctrl+x r", "permissionPrompt:reportUnwanted"),
            ],
        ),
        (
            Tabs,
            vec![
                ("tab", "tabs:next"),
                ("shift+tab", "tabs:previous"),
                ("right", "tabs:next"),
                ("left", "tabs:previous"),
            ],
        ),
        (Transcript, transcript),
        (
            HistorySearch,
            vec![
                ("ctrl+r", "historySearch:next"),
                ("escape", "historySearch:accept"),
                ("tab", "historySearch:accept"),
                ("ctrl+c", "historySearch:cancel"),
                ("enter", "historySearch:execute"),
                ("ctrl+s", "historySearch:cycleScope"),
            ],
        ),
        (
            Task,
            vec![
                ("ctrl+x ctrl+b", "task:background"),
                ("ctrl+b", "task:background"),
            ],
        ),
        (
            ThemePicker,
            vec![
                ("ctrl+t", "theme:toggleSyntaxHighlighting"),
                ("ctrl+e", "theme:editCustom"),
            ],
        ),
        (
            Scroll,
            vec![
                ("pageup", "scroll:pageUp"),
                ("pagedown", "scroll:pageDown"),
                ("wheelup", "scroll:lineUp"),
                ("wheeldown", "scroll:lineDown"),
                ("ctrl+home", "scroll:top"),
                ("ctrl+end", "scroll:bottom"),
                ("ctrl+shift+c", "selection:copy"),
                ("cmd+c", "selection:copy"),
                ("shift+left", "selection:extendLeft"),
                ("shift+right", "selection:extendRight"),
                ("shift+up", "selection:extendUp"),
                ("shift+down", "selection:extendDown"),
                ("shift+home", "selection:extendLineStart"),
                ("shift+end", "selection:extendLineEnd"),
            ],
        ),
        (Help, vec![("escape", "help:dismiss")]),
        (
            Attachments,
            vec![
                ("right", "attachments:next"),
                ("left", "attachments:previous"),
                ("backspace", "attachments:remove"),
                ("delete", "attachments:remove"),
                ("down", "attachments:exit"),
                ("escape", "attachments:exit"),
            ],
        ),
        (
            Footer,
            vec![
                ("up", "footer:up"),
                ("ctrl+p", "footer:up"),
                ("down", "footer:down"),
                ("ctrl+n", "footer:down"),
                ("right", "footer:next"),
                ("left", "footer:previous"),
                ("enter", "footer:openSelected"),
                ("escape", "footer:clearSelection"),
                ("x", "footer:close"),
            ],
        ),
        (AbovePrompt, above_prompt),
        (
            AbovePromptInput,
            vec![
                ("tab", "abovePrompt:next"),
                ("shift+tab", "abovePrompt:previous"),
                ("enter", "abovePrompt:press"),
                ("escape", "abovePrompt:leave"),
            ],
        ),
        (
            AbovePromptSelect,
            vec![
                ("tab", "abovePrompt:next"),
                ("shift+tab", "abovePrompt:previous"),
                ("down", "abovePrompt:highlightNext"),
                ("up", "abovePrompt:highlightPrevious"),
                ("enter", "abovePrompt:press"),
                ("escape", "abovePrompt:leave"),
            ],
        ),
        (Pane, pane),
        (
            PaneField,
            vec![
                ("pageup", "pane:pageUp"),
                ("pagedown", "pane:pageDown"),
                ("ctrl+x x", "pane:close"),
            ],
        ),
        (
            DiffDialog,
            vec![
                ("escape", "diff:dismiss"),
                ("left", "diff:previousSource"),
                ("right", "diff:nextSource"),
                ("up", "diff:previousFile"),
                ("down", "diff:nextFile"),
                ("j", "diff:nextFile"),
                ("k", "diff:previousFile"),
                ("pageup", "scroll:pageUp"),
                ("pagedown", "scroll:pageDown"),
                ("space", "scroll:fullPageDown"),
                ("shift+space", "scroll:fullPageUp"),
                ("b", "scroll:fullPageUp"),
                ("g", "scroll:top"),
                ("shift+g", "scroll:bottom"),
                ("home", "scroll:top"),
                ("end", "scroll:bottom"),
            ],
        ),
        (
            ModelPicker,
            vec![
                ("left", "modelPicker:decreaseEffort"),
                ("right", "modelPicker:increaseEffort"),
                ("s", "modelPicker:thisSessionOnly"),
            ],
        ),
        (
            EffortSlider,
            vec![
                ("left", "effortSlider:decreaseEffort"),
                ("right", "effortSlider:increaseEffort"),
                ("tab", "effortSlider:toggleUltracode"),
                ("s", "effortSlider:thisSessionOnly"),
            ],
        ),
        (
            Select,
            vec![
                ("up", "select:previous"),
                ("down", "select:next"),
                ("j", "select:next"),
                ("k", "select:previous"),
                ("ctrl+n", "select:next"),
                ("ctrl+p", "select:previous"),
                ("pageup", "select:pageUp"),
                ("pagedown", "select:pageDown"),
                ("home", "select:first"),
                ("end", "select:last"),
                ("enter", "select:accept"),
                ("escape", "select:cancel"),
            ],
        ),
        (
            Plugin,
            vec![
                ("space", "plugin:toggle"),
                ("i", "plugin:install"),
                ("f", "plugin:favorite"),
                ("ctrl+s", "plugin:cycleMarketplace"),
            ],
        ),
        (
            Agents,
            vec![
                ("ctrl+s", "agents:switchView"),
                ("ctrl+t", "agents:togglePin"),
                ("ctrl+f", "agents:find"),
                ("ctrl+r", "agents:rename"),
                ("ctrl+up", "agents:previousGroup"),
                ("meta+up", "agents:previousGroup"),
                ("ctrl+down", "agents:nextGroup"),
                ("meta+down", "agents:nextGroup"),
            ],
        ),
    ];
    blocks
        .into_iter()
        .flat_map(|(context, bindings)| {
            bindings.into_iter().map(move |(keys, action)| Binding {
                context,
                keys: keys.into(),
                action: Some(action.into()),
            })
        })
        .collect()
}

/// How the reference treats a binding of a reserved key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A key that produces a diagnostic, even when its binding takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reserved {
    pub key: &'static str,
    pub reason: &'static str,
    pub severity: Severity,
}

/// Reserved keys (chunk-z0vtgbmd.js `yit` and `qml`, and `Yml` on macOS).
pub fn reserved(platform: Platform) -> Vec<Reserved> {
    use Severity::*;
    let mut keys = vec![
        (
            "ctrl+c",
            "Cannot be rebound - used for interrupt/exit (hardcoded)",
            Error,
        ),
        (
            "ctrl+d",
            "Cannot be rebound - used for exit (hardcoded)",
            Error,
        ),
        (
            "ctrl+m",
            "Cannot be rebound - identical to Enter in terminals (both send CR)",
            Error,
        ),
        (
            "ctrl+[",
            "Cannot be rebound - identical to Escape in terminals",
            Error,
        ),
        (
            "ctrl+i",
            "Cannot be rebound - identical to Tab in terminals",
            Error,
        ),
        (
            "ctrl+h",
            "Cannot be rebound - identical to Backspace in terminals",
            Error,
        ),
        (
            "capslock",
            "Caps Lock is not delivered to terminal applications",
            Error,
        ),
        ("ctrl+z", "Unix process suspend (SIGTSTP)", Warning),
        ("ctrl+\\", "Terminal quit signal (SIGQUIT)", Error),
    ];
    if platform == Platform::MacOs {
        keys.extend([
            ("cmd+v", "macOS system paste", Error),
            ("cmd+x", "macOS system cut", Error),
            ("cmd+q", "macOS quit application", Error),
            ("cmd+w", "macOS close window/tab", Error),
            ("cmd+tab", "macOS app switcher", Error),
            ("cmd+space", "macOS Spotlight", Error),
        ]);
    }
    keys.into_iter()
        .map(|(key, reason, severity)| Reserved {
            key,
            reason,
            severity,
        })
        .collect()
}

/// The default bindings for the system the shell runs on.
pub fn table() -> &'static [Binding] {
    static TABLE: OnceLock<Vec<Binding>> = OnceLock::new();
    TABLE.get_or_init(|| defaults(Platform::current()))
}

/// The keys of every binding of `action` in `context`, in the table's order, as a hint writes them
/// (chunk-xp3vtj82.js `Hte`, `NO`). A binding the profile replaced or unbound is gone from the
/// table, as `Hte` skips a shadowed one.
pub fn names(table: &[Binding], action: &str, context: Context) -> Vec<String> {
    table
        .iter()
        .filter(|binding| binding.context == context && binding.action.as_deref() == Some(action))
        .map(|binding| written(&binding.keys, context))
        .collect()
}

/// The keys a hint or a notice names for `action` in `context`: those of its last binding
/// (chunk-xp3vtj82.js `yan`), the empty string when the profile unbound every binding of it
/// (chunk-qzyq0dqz.js `_w`, chunk-4xa5jtnk.js `il`), and `None` when no binding names it, where
/// the caller names its own fallback.
pub fn named(table: &[Binding], action: &str, context: Context) -> Option<String> {
    if let Some(last) = names(table, action, context).pop() {
        return Some(last);
    }
    let bound =
        |binding: &Binding| binding.context == context && binding.action.as_deref() == Some(action);
    self::table().iter().any(bound).then(String::new)
}

/// Dialog hints keep the spelling of Meta (`vNa`). The Chat notice uses platform names
/// (`Kn`). Both use `en` for the key itself (chunk-xp3vtj82.js).
fn written(keys: &str, context: Context) -> String {
    keys.split(' ')
        .map(|key| {
            let Some(stroke) = Stroke::parse(key) else {
                return key.to_owned();
            };
            let mut parts = Vec::new();
            let notice = context == Context::Chat;
            let mac = cfg!(target_os = "macos");
            let meta = !notice && key.split('+').any(|part| part == "meta");
            let alt = if notice && mac { "opt" } else { "alt" };
            let command = if notice && !mac { "super" } else { "cmd" };
            for (on, name) in [
                (stroke.ctrl, "ctrl"),
                (stroke.meta && !meta, alt),
                (stroke.shift, "shift"),
                (meta, "meta"),
                (stroke.super_key, command),
            ] {
                if on {
                    parts.push(name.to_owned());
                }
            }
            parts.push(match stroke.name {
                Name::Escape => "Esc".into(),
                Name::Space => "space".into(),
                Name::Tab => "tab".into(),
                Name::Return | Name::Enter => "Enter".into(),
                Name::Backspace => "Backspace".into(),
                Name::Delete => "Delete".into(),
                Name::Up => "↑".into(),
                Name::Down => "↓".into(),
                Name::Left => "←".into(),
                Name::Right => "→".into(),
                Name::PageUp => "PageUp".into(),
                Name::PageDown => "PageDown".into(),
                Name::Home => "Home".into(),
                Name::End => "End".into(),
                Name::WheelUp => "wheelup".into(),
                Name::WheelDown => "wheeldown".into(),
                Name::Insert => "insert".into(),
                Name::F(n) => format!("f{n}"),
                Name::Char(c) => c.to_string(),
            });
            parts.join("+")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The keys a list's hint names for `action` in `context` (chunk-xp3vtj82.js `DXo`): of the
/// chords `table` binds to it, one the profile added before a default one, then a bare arrow,
/// another bare named key, a bare character; the first of equals. Written in the reference's
/// default style (chunk-nxhd1es2.js `TUs`): `ctrl+k ctrl+e`, `Enter`, `Esc`, `↑`.
pub fn hint_keys(table: &[Binding], action: &str, context: Context) -> Option<String> {
    hint_chord(table, action, context).map(|chord| chord_written(&chord))
}

/// The keys a hint names for a pair of moves, such as `select:previous` and `select:next`
/// (chunk-cnmh8ywp.js `On`): both one key with the same modifiers share them (`↑/↓`,
/// `ctrl+n/p`), other pairs are joined by a slash, and a move with no key leaves the other.
pub fn hint_pair(table: &[Binding], pair: [&str; 2], context: Context) -> Option<String> {
    let chords: Vec<Vec<Stroke>> = pair
        .iter()
        .filter_map(|action| hint_chord(table, action, context))
        .collect();
    match chords.as_slice() {
        [chord] => Some(chord_written(chord)),
        [first, second] => match (first.as_slice(), second.as_slice()) {
            ([one], [two]) if one.modifiers() == two.modifiers() => Some(format!(
                "{}{}/{}",
                one.modifiers()
                    .iter()
                    .map(|m| format!("{m}+"))
                    .collect::<String>(),
                one.name_written(),
                two.name_written()
            )),
            _ => Some(format!(
                "{}/{}",
                chord_written(first),
                chord_written(second)
            )),
        },
        _ => None,
    }
}

fn hint_chord(table: &[Binding], action: &str, context: Context) -> Option<Vec<Stroke>> {
    let defaults = self::table();
    let mut best: Option<(usize, Vec<Stroke>)> = None;
    for binding in table
        .iter()
        .filter(|b| b.context == context && b.action.as_deref() == Some(action))
    {
        let chord = binding.chord();
        let added = !defaults.iter().any(|d| {
            d.context == context && d.action.as_deref() == Some(action) && d.chord() == chord
        });
        let bare = match chord.as_slice() {
            [only] if only.modifiers().is_empty() => match only.name {
                Name::Up | Name::Down | Name::Left | Name::Right => 3,
                Name::Char(_) => 1,
                _ => 2,
            },
            _ => 0,
        };
        let score = usize::from(added) * 4 + bare;
        if best.as_ref().is_none_or(|(top, _)| score > *top) {
            best = Some((score, chord));
        }
    }
    best.map(|(_, chord)| chord)
}

/// A chord as a list or lesson hint writes it; [`written`] writes a pattern for a dialog hint
/// or the Chat notice.
fn chord_written(chord: &[Stroke]) -> String {
    chord
        .iter()
        .map(|stroke| {
            let mut parts: Vec<String> = stroke.modifiers().iter().map(|m| m.to_string()).collect();
            parts.push(stroke.name_written());
            parts.join("+")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// One key of a pattern, or a decoded key as the table reads it: Alt and Meta are one modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stroke {
    name: Name,
    ctrl: bool,
    meta: bool,
    shift: bool,
    super_key: bool,
}

impl Stroke {
    /// The modifiers as a hint writes them, in the reference's order (chunk-nxhd1es2.js `C`).
    fn modifiers(&self) -> Vec<&'static str> {
        [
            (self.ctrl, "ctrl"),
            (self.shift, "shift"),
            (self.meta, "alt"),
            (self.super_key, "super"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect()
    }

    /// The key without its modifiers as a hint writes it (chunk-nxhd1es2.js `_`, title case).
    fn name_written(&self) -> String {
        match self.name {
            Name::Char(c) => c.to_string(),
            Name::Return | Name::Enter => "Enter".into(),
            Name::Escape => "Esc".into(),
            Name::Tab => "Tab".into(),
            Name::Space => "Space".into(),
            Name::Backspace => "Backspace".into(),
            Name::Delete => "Delete".into(),
            Name::Up => "↑".into(),
            Name::Down => "↓".into(),
            Name::Left => "←".into(),
            Name::Right => "→".into(),
            Name::PageUp => "PageUp".into(),
            Name::PageDown => "PageDown".into(),
            Name::Home => "Home".into(),
            Name::End => "End".into(),
            Name::Insert => "insert".into(),
            Name::WheelUp => "wheelup".into(),
            Name::WheelDown => "wheeldown".into(),
            Name::F(n) => format!("f{n}"),
        }
    }

    fn of(key: Decoded) -> Stroke {
        // A newline is Ctrl+J, as the console host sends it.
        let (name, ctrl) = match key.name {
            Name::Enter => (Name::Char('j'), true),
            name => (name, key.ctrl),
        };
        Stroke {
            name,
            ctrl,
            meta: key.meta,
            shift: key.shift,
            super_key: key.super_key,
        }
    }

    /// One key of a pattern, such as `ctrl+shift+-`, `meta+p`, `shift+tab` or `=`.
    fn parse(text: &str) -> Option<Stroke> {
        let mut stroke = Stroke {
            name: Name::Space,
            ctrl: false,
            meta: false,
            shift: false,
            super_key: false,
        };
        let (modifiers, key) = match text.rsplit_once('+') {
            Some((modifiers, "")) => (modifiers.strip_suffix('+')?, "+"),
            Some((modifiers, key)) => (modifiers, key),
            None => ("", text),
        };
        for modifier in modifiers.split('+').filter(|m| !m.is_empty()) {
            match modifier {
                "ctrl" | "control" => stroke.ctrl = true,
                "shift" => stroke.shift = true,
                "meta" | "alt" | "opt" | "option" => stroke.meta = true,
                "cmd" | "command" | "super" | "win" => stroke.super_key = true,
                _ => return None,
            }
        }
        stroke.name = match key {
            "escape" | "esc" => Name::Escape,
            "enter" | "return" => Name::Return,
            "tab" => Name::Tab,
            "space" => Name::Space,
            "backspace" => Name::Backspace,
            "delete" => Name::Delete,
            "up" => Name::Up,
            "down" => Name::Down,
            "left" => Name::Left,
            "right" => Name::Right,
            "home" => Name::Home,
            "end" => Name::End,
            "pageup" => Name::PageUp,
            "pagedown" => Name::PageDown,
            "wheelup" => Name::WheelUp,
            "wheeldown" => Name::WheelDown,
            _ => {
                let mut chars = key.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => Name::Char(c.to_ascii_lowercase()),
                    _ => return None,
                }
            }
        };
        Some(stroke)
    }
}

impl Binding {
    fn chord(&self) -> Vec<Stroke> {
        self.keys.split(' ').filter_map(Stroke::parse).collect()
    }
}

/// The action the focused contexts bind `key` to, from the first context in [`Context::ORDER`]
/// that binds it. Chords are left to [`Chords`].
pub fn lookup<'a>(table: &'a [Binding], focused: &[Context], key: Decoded) -> Option<&'a str> {
    exact(table, focused, &[Stroke::of(key)], &|_| true)?
        .action
        .as_deref()
}

fn exact<'a>(
    table: &'a [Binding],
    focused: &[Context],
    typed: &[Stroke],
    kept: &dyn Fn(&Binding) -> bool,
) -> Option<&'a Binding> {
    Context::ORDER
        .into_iter()
        .filter(|context| focused.contains(context))
        .find_map(|context| {
            table.iter().find(|binding| {
                binding.context == context && binding.chord() == typed && kept(binding)
            })
        })
}

/// What a key does once the table has read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved<'a> {
    /// No binding of the focused contexts: the key goes to its own handler.
    Unbound,
    /// The key starts a chord, which now waits for its next key.
    Started,
    /// The key ended a waiting chord without completing it, and does nothing else.
    Cancelled,
    /// The key is bound to `action`; `chord` when it completed a chord.
    Action { action: &'a str, chord: bool },
}

/// The keys of a chord typed so far and when its first key was read.
#[derive(Debug, Default)]
pub struct Chords {
    pending: Option<(Vec<Stroke>, Instant)>,
    /// A wake may post the timeout before the next read reaches us.
    timeout: Option<String>,
}

impl Chords {
    pub fn waiting_at(&self, read: Instant) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(_, first)| read < *first + CHORD_TIMEOUT)
    }

    /// Reads `key`, read at `at`, against the bindings of the focused contexts. A chord that
    /// waited [`CHORD_TIMEOUT`] or longer is over before `key` is read ([`Chords::expire`]).
    pub fn press<'a>(
        &mut self,
        table: &'a [Binding],
        focused: &[Context],
        key: Decoded,
        at: Instant,
    ) -> Resolved<'a> {
        self.press_kept(table, focused, key, at, &|_| true)
    }

    /// As [`Chords::press`], reading only the bindings `kept` accepts: a screen passes over a
    /// binding to an action it does not run, and the key goes on to the next context.
    pub fn press_kept<'a>(
        &mut self,
        table: &'a [Binding],
        focused: &[Context],
        key: Decoded,
        at: Instant,
        kept: &dyn Fn(&Binding) -> bool,
    ) -> Resolved<'a> {
        self.timeout = None;
        let pending = if self.waiting_at(at) {
            self.pending.take()
        } else {
            self.pending = None;
            None
        };
        // Escape ends a waiting chord (Mse).
        if key.name == Name::Escape && pending.is_some() {
            return Resolved::Cancelled;
        }
        let mut typed = pending
            .as_ref()
            .map_or_else(Vec::new, |(typed, ..)| typed.clone());
        typed.push(Stroke::of(key));
        let longer = table.iter().find(|binding| {
            let chord = binding.chord();
            binding.action.is_some()
                && kept(binding)
                && focused.contains(&binding.context)
                && chord.len() > typed.len()
                && chord.starts_with(&typed)
        });
        if let Some(binding) = longer {
            let shown: Vec<&str> = binding.keys.split(' ').take(typed.len()).collect();
            self.pending = Some((typed, at));
            self.timeout = Some(shown.join(" "));
            return Resolved::Started;
        }
        match exact(table, focused, &typed, kept) {
            Some(binding) => match binding.action.as_deref() {
                Some(action) => Resolved::Action {
                    action,
                    chord: pending.is_some(),
                },
                None => Resolved::Cancelled,
            },
            None if pending.is_some() => Resolved::Cancelled,
            None => Resolved::Unbound,
        }
    }

    /// When the waiting chord is over.
    pub fn deadline(&self) -> Option<Instant> {
        self.timeout.as_ref()?;
        self.pending.as_ref().map(|(_, at)| *at + CHORD_TIMEOUT)
    }

    /// Return the timeout notice's keys once. Only the next read can settle the chord.
    pub fn expire(&mut self, now: Instant) -> Option<String> {
        if self.deadline().is_some_and(|end| now >= end) {
            return self.timeout.take();
        }
        None
    }

    /// Ends a waiting chord without a notice, as a paste does.
    pub fn cancel(&mut self) {
        self.pending = None;
        self.timeout = None;
    }
}

/// The notice of a chord that waited for its next key in vain (chunk-b91r404j.js).
pub fn timeout_notice(shown: &str) -> String {
    format!(
        "{shown} cancelled · no next key within {}s",
        CHORD_TIMEOUT.as_secs()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three spellings of one chord: a dialog hint, the Chat notice and a list or lesson
    /// hint. A list hint drops a key no pattern reads (`f5`); the others show it as written.
    #[test]
    fn a_chord_is_spelled_by_the_place_that_shows_it() {
        let mac = cfg!(target_os = "macos");
        for (keys, dialog, notice, list) in [
            (
                "meta+space",
                "meta+space",
                if mac { "opt+space" } else { "alt+space" },
                "alt+Space",
            ),
            (
                "alt+shift+ctrl+tab",
                "ctrl+alt+shift+tab",
                if mac {
                    "ctrl+opt+shift+tab"
                } else {
                    "ctrl+alt+shift+tab"
                },
                "ctrl+shift+alt+Tab",
            ),
            (
                "cmd+shift+meta+up",
                "shift+meta+cmd+↑",
                if mac {
                    "opt+shift+cmd+↑"
                } else {
                    "alt+shift+super+↑"
                },
                "shift+alt+super+↑",
            ),
            (
                "ctrl+x f5",
                "ctrl+x f5",
                "ctrl+x f5",
                "ctrl+x",
            ),
        ] {
            for (context, expected) in [(Context::Settings, dialog), (Context::Chat, notice)] {
                let table = [Binding {
                    context,
                    keys: keys.into(),
                    action: Some("a:b".into()),
                }];
                assert_eq!(names(&table, "a:b", context), [expected], "{keys}");
                assert_eq!(
                    hint_keys(&table, "a:b", context).as_deref(),
                    Some(list),
                    "{keys}"
                );
            }
        }
    }

    fn key(pattern: &str) -> Decoded {
        let stroke = Stroke::parse(pattern).unwrap();
        Decoded {
            name: stroke.name,
            ctrl: stroke.ctrl,
            meta: stroke.meta,
            shift: stroke.shift,
            super_key: stroke.super_key,
        }
    }

    /// The context's name in the reference's binding blocks (`R8t`), as its variant is named.
    fn name(context: Context) -> String {
        format!("{context:?}")
    }

    fn entries(platform: Platform) -> Vec<(String, String, String)> {
        defaults(platform)
            .into_iter()
            .map(|binding| (name(binding.context), binding.keys, binding.action.unwrap()))
            .collect()
    }

    /// Every context block of chunk-z0vtgbmd.js `g8`, in its order and each block's entries in
    /// theirs, on Windows, without `app:openArtifact` (R69) and `voice:pushToTalk` (R68).
    const WINDOWS: &[(&str, &str, &str)] = &[
        ("Global", "ctrl+c", "app:interrupt"),
        ("Global", "ctrl+d", "app:exit"),
        ("Global", "ctrl+t", "app:toggleTodos"),
        ("Global", "ctrl+o", "app:toggleTranscript"),
        ("Global", "ctrl+shift+b", "app:toggleBrief"),
        ("Global", "ctrl+r", "history:search"),
        ("Global", "ctrl+up", "app:diffFileListUp"),
        ("Global", "ctrl+down", "app:diffFileListDown"),
        ("Global", "meta+up", "app:diffFileListUp"),
        ("Global", "meta+down", "app:diffFileListDown"),
        ("DiffPanel", "ctrl+x b", "app:cycleDiffBase"),
        ("FeedbackSurvey", "ctrl+x 1", "feedbackSurvey:bad"),
        ("FeedbackSurvey", "ctrl+x 2", "feedbackSurvey:fine"),
        ("FeedbackSurvey", "ctrl+x 3", "feedbackSurvey:good"),
        ("Chat", "escape", "chat:cancel"),
        ("Chat", "ctrl+l", "chat:clearInput"),
        ("Chat", "cmd+k", "chat:clearScreen"),
        ("Chat", "ctrl+x ctrl+k", "chat:killAgents"),
        ("Chat", "shift+tab", "chat:cycleMode"),
        ("Chat", "meta+p", "chat:modelPicker"),
        ("Chat", "ctrl+x ctrl+=", "chat:increaseEffort"),
        ("Chat", "ctrl+x ctrl+-", "chat:decreaseEffort"),
        ("Chat", "ctrl+x ctrl+_", "chat:decreaseEffort"),
        ("Chat", "ctrl+x =", "chat:increaseEffort"),
        ("Chat", "ctrl+x -", "chat:decreaseEffort"),
        ("Chat", "shift+up", "chat:increaseEffort"),
        ("Chat", "shift+down", "chat:decreaseEffort"),
        ("Chat", "meta+o", "chat:fastMode"),
        ("Chat", "ctrl+y", "chat:defaultToNewerModel"),
        ("Chat", "meta+t", "chat:thinkingToggle"),
        ("Chat", "meta+w", "chat:workflowKeywordToggle"),
        ("Chat", "enter", "chat:submit"),
        ("Chat", "ctrl+x enter", "chat:queueSubmit"),
        ("Chat", "ctrl+x ctrl+s", "chat:sendNow"),
        ("Chat", "ctrl+enter", "chat:sendNow"),
        ("Chat", "ctrl+j", "chat:newline"),
        ("Chat", "up", "history:previous"),
        ("Chat", "down", "history:next"),
        ("Chat", "ctrl+_", "chat:undo"),
        ("Chat", "ctrl+-", "chat:undo"),
        ("Chat", "ctrl+shift+-", "chat:undo"),
        ("Chat", "ctrl+shift+_", "chat:undo"),
        ("Chat", "ctrl+x ctrl+e", "chat:externalEditor"),
        ("Chat", "ctrl+x ctrl+a", "abovePrompt:toggle"),
        ("Chat", "ctrl+x tab", "abovePrompt:focus"),
        ("Chat", "ctrl+g", "chat:externalEditor"),
        ("Chat", "ctrl+s", "chat:stash"),
        ("Chat", "alt+v", "chat:imagePaste"),
        ("Autocomplete", "tab", "autocomplete:accept"),
        ("Autocomplete", "escape", "autocomplete:dismiss"),
        ("Autocomplete", "up", "autocomplete:previous"),
        ("Autocomplete", "down", "autocomplete:next"),
        ("Settings", "escape", "confirm:no"),
        ("Settings", "up", "select:previous"),
        ("Settings", "down", "select:next"),
        ("Settings", "k", "select:previous"),
        ("Settings", "j", "select:next"),
        ("Settings", "ctrl+p", "select:previous"),
        ("Settings", "ctrl+n", "select:next"),
        ("Settings", "home", "select:first"),
        ("Settings", "end", "select:last"),
        ("Settings", "pageup", "select:pageUp"),
        ("Settings", "pagedown", "select:pageDown"),
        ("Settings", "space", "select:accept"),
        ("Settings", "enter", "select:accept"),
        ("Settings", "/", "settings:search"),
        ("Settings", "r", "settings:retry"),
        ("Settings", "d", "settings:periodDay"),
        ("Settings", "w", "settings:periodWeek"),
        ("Settings", "f", "settings:fixUsage"),
        ("Settings", "t", "settings:sortByTokens"),
        ("Settings", "ctrl+u", "scroll:halfPageUp"),
        ("Settings", "ctrl+d", "scroll:halfPageDown"),
        ("Confirmation", "enter", "confirm:yes"),
        ("Confirmation", "escape", "confirm:no"),
        ("Confirmation", "up", "confirm:previous"),
        ("Confirmation", "down", "confirm:next"),
        ("Confirmation", "tab", "confirm:nextField"),
        ("Confirmation", "space", "confirm:toggle"),
        ("Confirmation", "shift+tab", "confirm:cycleMode"),
        ("HeldMessage", "ctrl+x a", "heldMessage:alwaysDeliver"),
        (
            "PermissionPrompt",
            "ctrl+x ctrl+r",
            "permissionPrompt:reportUnwanted",
        ),
        (
            "PermissionPrompt",
            "ctrl+x r",
            "permissionPrompt:reportUnwanted",
        ),
        ("Tabs", "tab", "tabs:next"),
        ("Tabs", "shift+tab", "tabs:previous"),
        ("Tabs", "right", "tabs:next"),
        ("Tabs", "left", "tabs:previous"),
        ("Transcript", "ctrl+e", "transcript:toggleShowAll"),
        ("Transcript", "ctrl+c", "transcript:exit"),
        ("Transcript", "escape", "transcript:exit"),
        ("Transcript", "q", "transcript:exit"),
        ("Transcript", "ctrl+u", "scroll:halfPageUp"),
        ("Transcript", "ctrl+d", "scroll:halfPageDown"),
        ("Transcript", "ctrl+b", "scroll:fullPageUp"),
        ("Transcript", "ctrl+f", "scroll:fullPageDown"),
        ("Transcript", "ctrl+n", "scroll:lineDown"),
        ("Transcript", "ctrl+p", "scroll:lineUp"),
        ("Transcript", "g", "scroll:top"),
        ("Transcript", "shift+g", "scroll:bottom"),
        ("Transcript", "j", "scroll:lineDown"),
        ("Transcript", "k", "scroll:lineUp"),
        ("Transcript", "space", "scroll:fullPageDown"),
        ("Transcript", "b", "scroll:fullPageUp"),
        ("Transcript", "up", "scroll:lineUp"),
        ("Transcript", "down", "scroll:lineDown"),
        ("Transcript", "home", "scroll:top"),
        ("Transcript", "end", "scroll:bottom"),
        ("HistorySearch", "ctrl+r", "historySearch:next"),
        ("HistorySearch", "escape", "historySearch:accept"),
        ("HistorySearch", "tab", "historySearch:accept"),
        ("HistorySearch", "ctrl+c", "historySearch:cancel"),
        ("HistorySearch", "enter", "historySearch:execute"),
        ("HistorySearch", "ctrl+s", "historySearch:cycleScope"),
        ("Task", "ctrl+x ctrl+b", "task:background"),
        ("Task", "ctrl+b", "task:background"),
        ("ThemePicker", "ctrl+t", "theme:toggleSyntaxHighlighting"),
        ("ThemePicker", "ctrl+e", "theme:editCustom"),
        ("Scroll", "pageup", "scroll:pageUp"),
        ("Scroll", "pagedown", "scroll:pageDown"),
        ("Scroll", "wheelup", "scroll:lineUp"),
        ("Scroll", "wheeldown", "scroll:lineDown"),
        ("Scroll", "ctrl+home", "scroll:top"),
        ("Scroll", "ctrl+end", "scroll:bottom"),
        ("Scroll", "ctrl+shift+c", "selection:copy"),
        ("Scroll", "cmd+c", "selection:copy"),
        ("Scroll", "shift+left", "selection:extendLeft"),
        ("Scroll", "shift+right", "selection:extendRight"),
        ("Scroll", "shift+up", "selection:extendUp"),
        ("Scroll", "shift+down", "selection:extendDown"),
        ("Scroll", "shift+home", "selection:extendLineStart"),
        ("Scroll", "shift+end", "selection:extendLineEnd"),
        ("Help", "escape", "help:dismiss"),
        ("Attachments", "right", "attachments:next"),
        ("Attachments", "left", "attachments:previous"),
        ("Attachments", "backspace", "attachments:remove"),
        ("Attachments", "delete", "attachments:remove"),
        ("Attachments", "down", "attachments:exit"),
        ("Attachments", "escape", "attachments:exit"),
        ("Footer", "up", "footer:up"),
        ("Footer", "ctrl+p", "footer:up"),
        ("Footer", "down", "footer:down"),
        ("Footer", "ctrl+n", "footer:down"),
        ("Footer", "right", "footer:next"),
        ("Footer", "left", "footer:previous"),
        ("Footer", "enter", "footer:openSelected"),
        ("Footer", "escape", "footer:clearSelection"),
        ("Footer", "x", "footer:close"),
        ("AbovePrompt", "tab", "abovePrompt:next"),
        ("AbovePrompt", "right", "abovePrompt:next"),
        ("AbovePrompt", "shift+tab", "abovePrompt:previous"),
        ("AbovePrompt", "left", "abovePrompt:previous"),
        ("AbovePrompt", "enter", "abovePrompt:press"),
        ("AbovePrompt", "space", "abovePrompt:press"),
        ("AbovePrompt", "escape", "abovePrompt:leave"),
        ("AbovePrompt", "up", "pane:scrollUp"),
        ("AbovePrompt", "down", "pane:scrollDown"),
        ("AbovePrompt", "pageup", "pane:pageUp"),
        ("AbovePrompt", "pagedown", "pane:pageDown"),
        ("AbovePrompt", "home", "pane:top"),
        ("AbovePrompt", "end", "pane:bottom"),
        ("AbovePromptInput", "tab", "abovePrompt:next"),
        ("AbovePromptInput", "shift+tab", "abovePrompt:previous"),
        ("AbovePromptInput", "enter", "abovePrompt:press"),
        ("AbovePromptInput", "escape", "abovePrompt:leave"),
        ("AbovePromptSelect", "tab", "abovePrompt:next"),
        ("AbovePromptSelect", "shift+tab", "abovePrompt:previous"),
        ("AbovePromptSelect", "down", "abovePrompt:highlightNext"),
        ("AbovePromptSelect", "up", "abovePrompt:highlightPrevious"),
        ("AbovePromptSelect", "enter", "abovePrompt:press"),
        ("AbovePromptSelect", "escape", "abovePrompt:leave"),
        ("Pane", "tab", "abovePrompt:next"),
        ("Pane", "shift+tab", "abovePrompt:previous"),
        ("Pane", "enter", "abovePrompt:press"),
        ("Pane", "escape", "abovePrompt:leave"),
        ("Pane", "up", "pane:scrollUp"),
        ("Pane", "down", "pane:scrollDown"),
        ("Pane", "pageup", "pane:pageUp"),
        ("Pane", "pagedown", "pane:pageDown"),
        ("Pane", "home", "pane:top"),
        ("Pane", "end", "pane:bottom"),
        ("Pane", "ctrl+x left", "pane:grow"),
        ("Pane", "ctrl+x up", "pane:grow"),
        ("Pane", "ctrl+x right", "pane:shrink"),
        ("Pane", "ctrl+x down", "pane:shrink"),
        ("Pane", "ctrl+x x", "pane:close"),
        ("PaneField", "pageup", "pane:pageUp"),
        ("PaneField", "pagedown", "pane:pageDown"),
        ("PaneField", "ctrl+x x", "pane:close"),
        ("DiffDialog", "escape", "diff:dismiss"),
        ("DiffDialog", "left", "diff:previousSource"),
        ("DiffDialog", "right", "diff:nextSource"),
        ("DiffDialog", "up", "diff:previousFile"),
        ("DiffDialog", "down", "diff:nextFile"),
        ("DiffDialog", "j", "diff:nextFile"),
        ("DiffDialog", "k", "diff:previousFile"),
        ("DiffDialog", "pageup", "scroll:pageUp"),
        ("DiffDialog", "pagedown", "scroll:pageDown"),
        ("DiffDialog", "space", "scroll:fullPageDown"),
        ("DiffDialog", "shift+space", "scroll:fullPageUp"),
        ("DiffDialog", "b", "scroll:fullPageUp"),
        ("DiffDialog", "g", "scroll:top"),
        ("DiffDialog", "shift+g", "scroll:bottom"),
        ("DiffDialog", "home", "scroll:top"),
        ("DiffDialog", "end", "scroll:bottom"),
        ("ModelPicker", "left", "modelPicker:decreaseEffort"),
        ("ModelPicker", "right", "modelPicker:increaseEffort"),
        ("ModelPicker", "s", "modelPicker:thisSessionOnly"),
        ("EffortSlider", "left", "effortSlider:decreaseEffort"),
        ("EffortSlider", "right", "effortSlider:increaseEffort"),
        ("EffortSlider", "tab", "effortSlider:toggleUltracode"),
        ("EffortSlider", "s", "effortSlider:thisSessionOnly"),
        ("Select", "up", "select:previous"),
        ("Select", "down", "select:next"),
        ("Select", "j", "select:next"),
        ("Select", "k", "select:previous"),
        ("Select", "ctrl+n", "select:next"),
        ("Select", "ctrl+p", "select:previous"),
        ("Select", "pageup", "select:pageUp"),
        ("Select", "pagedown", "select:pageDown"),
        ("Select", "home", "select:first"),
        ("Select", "end", "select:last"),
        ("Select", "enter", "select:accept"),
        ("Select", "escape", "select:cancel"),
        ("Plugin", "space", "plugin:toggle"),
        ("Plugin", "i", "plugin:install"),
        ("Plugin", "f", "plugin:favorite"),
        ("Plugin", "ctrl+s", "plugin:cycleMarketplace"),
        ("Agents", "ctrl+s", "agents:switchView"),
        ("Agents", "ctrl+t", "agents:togglePin"),
        ("Agents", "ctrl+f", "agents:find"),
        ("Agents", "ctrl+r", "agents:rename"),
        ("Agents", "ctrl+up", "agents:previousGroup"),
        ("Agents", "meta+up", "agents:previousGroup"),
        ("Agents", "ctrl+down", "agents:nextGroup"),
        ("Agents", "meta+down", "agents:nextGroup"),
    ];

    #[test]
    fn every_context_holds_exactly_the_reference_bindings() {
        let windows = entries(Platform::Windows);
        let listed: Vec<(&str, &str, &str)> = windows
            .iter()
            .map(|(context, keys, action)| (context.as_str(), keys.as_str(), action.as_str()))
            .collect();
        assert_eq!(listed, WINDOWS);
        // Every context of `g8` has a block, and no other: the 29 of `R8t` but ProactivityMenu,
        // MessageSelector and SessionTabs, which `g8` gives no default keys.
        let mut contexts: Vec<String> = Vec::new();
        for (context, ..) in entries(Platform::Windows) {
            if !contexts.contains(&context) {
                contexts.push(context);
            }
        }
        assert_eq!(contexts.len(), 29);
        assert_eq!(Context::ORDER.len(), 29);
        for context in Context::ORDER {
            assert!(contexts.contains(&name(context)), "{context:?}");
        }
        // The image paste key: Alt+V on Windows and WSL, Ctrl+V elsewhere, and Ctrl+V too on WSL.
        let paste = |platform| -> Vec<String> {
            entries(platform)
                .into_iter()
                .filter(|(.., action)| *action == "chat:imagePaste")
                .map(|(_, keys, _)| keys)
                .collect()
        };
        assert_eq!(paste(Platform::Windows), ["alt+v"]);
        assert_eq!(paste(Platform::Wsl), ["alt+v", "ctrl+v"]);
        assert_eq!(paste(Platform::Other), ["ctrl+v"]);
        // Space is not push-to-talk and Ctrl+] is bound to nothing (R68, R69).
        for platform in [Platform::Windows, Platform::Wsl, Platform::Other] {
            assert!(entries(platform).iter().all(|(context, keys, action)| {
                *action != "voice:pushToTalk"
                    && *keys != "ctrl+]"
                    && !(context == "Chat" && *keys == "space")
            }));
        }
        // Every pattern reads as keys.
        for binding in defaults(Platform::Wsl) {
            assert_eq!(
                binding.chord().len(),
                binding.keys.split(' ').count(),
                "{}",
                binding.keys
            );
        }
    }

    #[test]
    fn the_first_focused_context_that_binds_a_key_wins() {
        let table = defaults(Platform::Windows);
        use Context::*;
        // The focused menu takes Esc from Chat.
        assert_eq!(
            lookup(&table, &[Chat, Autocomplete], key("escape")),
            Some("autocomplete:dismiss")
        );
        assert_eq!(lookup(&table, &[Chat], key("escape")), Some("chat:cancel"));
        // HistorySearch takes Ctrl+R from Global.
        assert_eq!(
            lookup(&table, &[Global, HistorySearch], key("ctrl+r")),
            Some("historySearch:next")
        );
        assert_eq!(
            lookup(&table, &[Global], key("ctrl+r")),
            Some("history:search")
        );
        // HistorySearch before Chat for Enter, Chat before Global for nothing they share.
        assert_eq!(
            lookup(&table, &[Global, Chat, HistorySearch], key("enter")),
            Some("historySearch:execute")
        );
        assert_eq!(
            lookup(&table, &[Global, Chat, HistorySearch], key("ctrl+c")),
            Some("historySearch:cancel")
        );
        assert_eq!(
            lookup(&table, &[Global, Chat], key("ctrl+c")),
            Some("app:interrupt")
        );
        // Attachments before Chat for Down; Autocomplete before Attachments.
        assert_eq!(
            lookup(&table, &[Chat, Attachments], key("down")),
            Some("attachments:exit")
        );
        assert_eq!(
            lookup(&table, &[Chat, Attachments, Autocomplete], key("down")),
            Some("autocomplete:next")
        );
        // A context that is not focused binds nothing.
        assert_eq!(lookup(&table, &[Global], key("escape")), None);
        assert_eq!(lookup(&table, &[Chat, Global], key("space")), None);
        assert_eq!(lookup(&table, &[Chat, Global], key("ctrl+]")), None);
        // A modifier is part of the key: Meta+Shift+P is not Meta+P, Alt is Meta.
        assert_eq!(
            lookup(&table, &[Chat], key("meta+p")),
            Some("chat:modelPicker")
        );
        assert_eq!(
            lookup(&table, &[Chat], key("alt+p")),
            Some("chat:modelPicker")
        );
        assert_eq!(lookup(&table, &[Chat], key("meta+shift+p")), None);
        // Cmd reaches the table.
        assert_eq!(
            lookup(&table, &[Chat], key("cmd+k")),
            Some("chat:clearScreen")
        );
        assert_eq!(lookup(&table, &[Chat], key("ctrl+k")), None);
    }

    #[test]
    fn a_focused_screen_takes_its_keys_from_chat_and_global() {
        let table = defaults(Platform::Windows);
        use Context::*;
        // The detailed transcript takes Ctrl+C from Global, and Esc from Chat.
        assert_eq!(
            lookup(&table, &[Global, Chat, Transcript], key("ctrl+c")),
            Some("transcript:exit")
        );
        assert_eq!(
            lookup(&table, &[Global, Transcript], key("escape")),
            Some("transcript:exit")
        );
        assert_eq!(
            lookup(&table, &[Global, Transcript], key("q")),
            Some("transcript:exit")
        );
        assert_eq!(
            lookup(&table, &[Global, Transcript], key("ctrl+e")),
            Some("transcript:toggleShowAll")
        );
        assert_eq!(
            lookup(&table, &[Global, Transcript], key("shift+g")),
            Some("scroll:bottom")
        );
        // Its Ctrl+O is still Global's.
        assert_eq!(
            lookup(&table, &[Global, Transcript], key("ctrl+o")),
            Some("app:toggleTranscript")
        );
        // A focused footer takes Up and Down from Chat's history.
        assert_eq!(
            lookup(&table, &[Global, Chat, Footer], key("up")),
            Some("footer:up")
        );
        assert_eq!(
            lookup(&table, &[Global, Chat, Footer], key("ctrl+n")),
            Some("footer:down")
        );
        assert_eq!(
            lookup(&table, &[Global, Chat], key("up")),
            Some("history:previous")
        );
        // Esc with every context that binds it focused: one action, the first context's.
        let every_escape = [
            Global,
            Chat,
            Autocomplete,
            Settings,
            Confirmation,
            Transcript,
            HistorySearch,
            Help,
            Attachments,
            Footer,
            AbovePrompt,
            Select,
            DiffDialog,
        ];
        assert_eq!(
            lookup(&table, &every_escape, key("escape")),
            Some("select:cancel")
        );
        // A context that is not focused does nothing: q and Ctrl+E are not the transcript's in
        // the composer, Ctrl+F is not the agents view's, Space is not the scroll's.
        assert_eq!(lookup(&table, &[Global, Chat], key("q")), None);
        assert_eq!(lookup(&table, &[Global, Chat], key("ctrl+e")), None);
        assert_eq!(lookup(&table, &[Global, Chat], key("ctrl+f")), None);
        assert_eq!(lookup(&table, &[Global, Chat], key("space")), None);
        assert_eq!(lookup(&table, &[Global], key("escape")), None);
        assert_eq!(
            lookup(&table, &[Global, Chat], key("ctrl+c")),
            Some("app:interrupt")
        );
        // The confirmation's mode key is the composer's.
        assert_eq!(
            lookup(&table, &[Confirmation], key("shift+tab")),
            Some("confirm:cycleMode")
        );
        // Wheel and Ctrl+Home are keys of the table.
        assert_eq!(
            lookup(&table, &[Scroll], key("wheelup")),
            Some("scroll:lineUp")
        );
        assert_eq!(
            lookup(&table, &[Scroll], key("ctrl+home")),
            Some("scroll:top")
        );
        assert_eq!(
            lookup(&table, &[DiffDialog], key("shift+space")),
            Some("scroll:fullPageUp")
        );
        // The screen contexts' chords wait only while they are focused.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("x", 100)], &[Pane, Global]),
            [
                Resolved::Started,
                Resolved::Action {
                    action: "pane:close",
                    chord: true
                }
            ]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0)], &[Transcript, Global]),
            [Resolved::Unbound]
        );
    }

    /// The keys the reference refuses to rebind (chunk-z0vtgbmd.js `yit` and `qml` everywhere,
    /// `Yml` on macOS), with its reasons.
    #[test]
    fn reserved_keys_hold_the_reference_reasons() {
        use Severity::*;
        let everywhere = [
            (
                "ctrl+c",
                "Cannot be rebound - used for interrupt/exit (hardcoded)",
                Error,
            ),
            (
                "ctrl+d",
                "Cannot be rebound - used for exit (hardcoded)",
                Error,
            ),
            (
                "ctrl+m",
                "Cannot be rebound - identical to Enter in terminals (both send CR)",
                Error,
            ),
            (
                "ctrl+[",
                "Cannot be rebound - identical to Escape in terminals",
                Error,
            ),
            (
                "ctrl+i",
                "Cannot be rebound - identical to Tab in terminals",
                Error,
            ),
            (
                "ctrl+h",
                "Cannot be rebound - identical to Backspace in terminals",
                Error,
            ),
            (
                "capslock",
                "Caps Lock is not delivered to terminal applications",
                Error,
            ),
            ("ctrl+z", "Unix process suspend (SIGTSTP)", Warning),
            ("ctrl+\\", "Terminal quit signal (SIGQUIT)", Error),
        ];
        let macos = [
            ("cmd+v", "macOS system paste", Error),
            ("cmd+x", "macOS system cut", Error),
            ("cmd+q", "macOS quit application", Error),
            ("cmd+w", "macOS close window/tab", Error),
            ("cmd+tab", "macOS app switcher", Error),
            ("cmd+space", "macOS Spotlight", Error),
        ];
        let listed = |platform| -> Vec<(&str, &str, Severity)> {
            reserved(platform)
                .into_iter()
                .map(|r| (r.key, r.reason, r.severity))
                .collect()
        };
        for platform in [Platform::Windows, Platform::Wsl, Platform::Other] {
            assert_eq!(listed(platform), everywhere, "{platform:?}");
        }
        let all: Vec<_> = everywhere.iter().chain(&macos).copied().collect();
        assert_eq!(listed(Platform::MacOs), all);
        // Every reserved key reads as a key, and no reason names a product.
        for platform in [Platform::Windows, Platform::MacOs] {
            for r in reserved(platform) {
                assert!(
                    Stroke::parse(r.key).is_some() || r.key == "capslock",
                    "{}",
                    r.key
                );
                assert!(!r.reason.contains("Claude") && !r.reason.contains("Ryuzi"));
            }
        }
    }

    #[test]
    fn a_key_bound_by_every_focused_context_gives_one_action() {
        let table = defaults(Platform::Windows);
        let all = Context::ORDER;
        for binding in &table {
            let Some(first) = binding.chord().first().copied() else {
                continue;
            };
            let decoded = Decoded {
                name: first.name,
                ctrl: first.ctrl,
                meta: first.meta,
                shift: first.shift,
                super_key: first.super_key,
            };
            let found = lookup(&table, &all, decoded);
            let candidates: Vec<_> = Context::ORDER
                .into_iter()
                .filter_map(|context| {
                    table
                        .iter()
                        .find(|b| b.context == context && b.chord() == [first])
                        .and_then(|b| b.action.as_deref())
                })
                .collect();
            assert_eq!(found, candidates.first().copied(), "{}", binding.keys);
        }
    }

    fn chords_at(keys: &[(&str, u64)], focused: &[Context]) -> Vec<Resolved<'static>> {
        let table = table();
        let start = Instant::now();
        let mut chords = Chords::default();
        keys.iter()
            .map(|(pattern, ms)| {
                let at = start + Duration::from_millis(*ms);
                chords.expire(at);
                chords.press(table, focused, key(pattern), at)
            })
            .collect()
    }

    #[test]
    fn a_chord_waits_for_its_next_key() {
        use Context::*;
        use Resolved::*;
        let chat = [Chat, Global];
        let action = |action| Action {
            action,
            chord: true,
        };
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+k", 300)], &chat),
            [Started, action("chat:killAgents")]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+s", 2999)], &chat),
            [Started, action("chat:sendNow")]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("=", 10)], &chat),
            [Started, action("chat:increaseEffort")]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("enter", 10)], &chat),
            [Started, action("chat:queueSubmit")]
        );
        // Task's chord only while Task is focused.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+b", 100)], &chat),
            [Started, Cancelled]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+b", 100)], &[Task, Chat, Global]),
            [Started, action("task:background")]
        );
        // Without Chat focused, Ctrl+X starts nothing.
        assert_eq!(chords_at(&[("ctrl+x", 0)], &[Global]), [Unbound]);
    }

    #[test]
    fn waiting_chord_clears_on_escape_or_timeout() {
        use Context::*;
        use Resolved::*;
        let chat = [Chat, Global];
        // A key no chord uses ends it and does nothing else (fixtures/terminal/key-chords-120x40.json).
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("z", 300), ("z", 600)], &chat),
            [Started, Cancelled, Unbound]
        );
        // Esc and Ctrl+C end a waiting chord at once, and do nothing else.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("escape", 300), ("escape", 400)], &chat),
            [
                Started,
                Cancelled,
                Action {
                    action: "chat:cancel",
                    chord: false
                }
            ]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+c", 300), ("ctrl+c", 400)], &chat),
            [
                Started,
                Cancelled,
                Action {
                    action: "app:interrupt",
                    chord: false
                }
            ]
        );
        // A second Ctrl+X cancels and starts no other chord.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+x", 300), ("ctrl+k", 600)], &chat),
            [Started, Cancelled, Unbound]
        );
        // A chord completed at 3 s or later does not run: its next key is a key of its own.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+k", 3000)], &chat),
            [Started, Unbound]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+s", 3500)], &chat),
            [
                Started,
                Action {
                    action: "chat:stash",
                    chord: false
                }
            ]
        );
    }

    #[test]
    fn a_chord_left_waiting_ends_after_three_seconds_with_its_keys() {
        let table = defaults(Platform::Windows);
        let start = Instant::now();
        let mut chords = Chords::default();
        let focused = [Context::Chat, Context::Global];
        assert_eq!(
            chords.press(&table, &focused, key("ctrl+x"), start),
            Resolved::Started
        );
        assert_eq!(chords.deadline(), Some(start + CHORD_TIMEOUT));
        assert_eq!(chords.expire(start + Duration::from_millis(2999)), None);
        assert_eq!(
            chords.expire(start + CHORD_TIMEOUT).as_deref(),
            Some("ctrl+x")
        );
        assert_eq!(chords.deadline(), None);
        assert_eq!(
            timeout_notice("ctrl+x"),
            "ctrl+x cancelled · no next key within 3s"
        );
        // A paste ends the chord without a notice.
        chords.press(&table, &focused, key("ctrl+x"), start);
        chords.cancel();
        assert_eq!(chords.expire(start + CHORD_TIMEOUT), None);
    }

    /// The default table with `entries` of `context` in place of the defaults on their keys, as
    /// a profile merges them.
    fn profiled(context: Context, entries: &[(&str, Option<&str>)]) -> Vec<Binding> {
        let mut table = super::table().to_vec();
        table.retain(|b| b.context != context || !entries.iter().any(|(keys, _)| b.keys == *keys));
        table.extend(entries.iter().map(|(keys, action)| Binding {
            context,
            keys: (*keys).into(),
            action: action.map(str::to_owned),
        }));
        table
    }

    // chunk-xp3vtj82.js DXo and chunk-nxhd1es2.js TUs, list-bindings-120x40.json: the defaults
    // are named as the lists always named them.
    #[test]
    fn hints_name_the_default_keys() {
        let table = super::table();
        let pair = ["select:previous", "select:next"];
        assert_eq!(
            hint_pair(table, pair, Context::Select).as_deref(),
            Some("↑/↓")
        );
        assert_eq!(
            hint_keys(table, "select:accept", Context::Select).as_deref(),
            Some("Enter")
        );
        assert_eq!(
            hint_keys(table, "select:cancel", Context::Select).as_deref(),
            Some("Esc")
        );
        assert_eq!(
            hint_keys(table, "confirm:no", Context::Settings).as_deref(),
            Some("Esc")
        );
    }

    // list-bindings-120x40.json, offer-select and powerup-confirm: a key the profile adds wins
    // over a default one, a pair of one-key moves shares its modifiers, and an unbound move
    // leaves its partner alone.
    #[test]
    fn hints_name_the_profile_keys_first() {
        let pair = ["select:previous", "select:next"];
        let select = profiled(
            Context::Select,
            &[
                ("down", None),
                ("ctrl+n", Some("select:previous")),
                ("ctrl+p", Some("select:next")),
                ("ctrl+k ctrl+e", Some("select:accept")),
            ],
        );
        assert_eq!(
            hint_pair(&select, pair, Context::Select).as_deref(),
            Some("ctrl+n/p")
        );
        assert_eq!(
            hint_keys(&select, "select:accept", Context::Select).as_deref(),
            Some("ctrl+k ctrl+e")
        );
        let confirm = profiled(
            Context::Confirmation,
            &[
                ("escape", None),
                ("ctrl+u", Some("confirm:no")),
                ("ctrl+k ctrl+e", Some("confirm:yes")),
            ],
        );
        assert_eq!(
            hint_keys(&confirm, "confirm:no", Context::Confirmation).as_deref(),
            Some("ctrl+u")
        );
        assert_eq!(
            hint_keys(&confirm, "confirm:yes", Context::Confirmation).as_deref(),
            Some("ctrl+k ctrl+e")
        );
        let mixed = profiled(Context::Select, &[("ctrl+n", Some("select:previous"))]);
        assert_eq!(
            hint_pair(&mixed, pair, Context::Select).as_deref(),
            Some("ctrl+n/↓")
        );
        let lone = profiled(
            Context::Select,
            &[("up", None), ("k", None), ("ctrl+p", None)],
        );
        assert_eq!(
            hint_pair(&lone, pair, Context::Select).as_deref(),
            Some("↓")
        );
    }
}
