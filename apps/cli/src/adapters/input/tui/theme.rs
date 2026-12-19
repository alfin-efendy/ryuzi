//! The built-in themes that /theme and the `theme` setting choose, their colours, the theme
//! picker, and the colours of the fullscreen frame's rows under a theme. Every colour is the
//! comparator's, as fixtures/terminal/theme-picker-120x40.json records it with `NO_COLOR` unset;
//! a row it records no colour for is drawn without one. Custom themes, `custom:<slug>`, are a
//! built-in theme with some of its colour tokens overridden, read from and written to the
//! profile's themes folder; Ctrl+T in the picker, the `syntaxHighlightingDisabled` setting and
//! `RYUZI_SYNTAX_HIGHLIGHT` turn syntax highlighting off
//! (fixtures/terminal/custom-themes-and-highlighting-120x40.json).
use std::env;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use super::keys::Key;
use crate::adapters::input::debug;
use crate::adapters::output::themes::{self, Skipped};
use crate::identity::{PRODUCT, VERSION};

pub(super) mod custom;
mod editor;

use custom::{Custom, TOKENS};
use editor::Editor;

/// The built-in themes as the `theme` setting names them and the picker labels them, in the
/// picker's order.
pub(super) const THEMES: [(&str, &str); 7] = [
    ("auto", "Auto (match terminal)"),
    ("dark", "Dark mode"),
    ("light", "Light mode"),
    ("dark-daltonized", "Dark mode (colorblind-friendly)"),
    ("light-daltonized", "Light mode (colorblind-friendly)"),
    ("dark-ansi", "Dark mode (ANSI colors only)"),
    ("light-ansi", "Light mode (ANSI colors only)"),
];

/// The theme of a launch whose settings name none: the check mark is on Dark mode and the dark
/// colours show, on a light terminal too (otherSettings, light-term-unset).
const DEFAULT: &str = "dark";

/// The theme setting of a launch, the terminal's `COLORFGBG`, whether colours are drawn at all
/// (not under `NO_COLOR`, as every earlier recording ran, which drew none), the custom themes of
/// the profile's themes folder, and whether syntax highlighting is off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Theme {
    setting: Option<String>,
    colorfgbg: Option<String>,
    coloured: bool,
    customs: Vec<Custom>,
    syntax: Syntax,
}

/// Whether syntax highlighting is off: by the `syntaxHighlightingDisabled` setting, or by
/// `RYUZI_SYNTAX_HIGHLIGHT` set to a false value, which Ctrl+T cannot change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Syntax {
    pub disabled: bool,
    /// The value of `RYUZI_SYNTAX_HIGHLIGHT` when it turns highlighting off.
    pub variable: Option<String>,
}

/// The variable that turns syntax highlighting off, the comparator's
/// `CLAUDE_CODE_SYNTAX_HIGHLIGHT` under Ryuzi's name (ADR 0004).
pub(super) const SYNTAX_VARIABLE: &str = "RYUZI_SYNTAX_HIGHLIGHT";

impl Syntax {
    /// Whether code is drawn without highlighting.
    pub fn off(&self) -> bool {
        self.disabled || self.variable.is_some()
    }
}

/// The value of `RYUZI_SYNTAX_HIGHLIGHT` when it is a false value: `0`, `false`, `no` or `off`,
/// in any case and around spaces, as the renderer variables read theirs.
fn syntax_variable(value: Option<String>) -> Option<String> {
    value.filter(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "no" | "off"
        )
    })
}

impl Theme {
    /// The theme `setting` names, in the launch's environment.
    pub fn from_environment(setting: Option<String>) -> Theme {
        Theme {
            setting,
            colorfgbg: env::var("COLORFGBG").ok(),
            coloured: env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()),
            customs: Vec::new(),
            syntax: Syntax {
                disabled: false,
                variable: syntax_variable(env::var(SYNTAX_VARIABLE).ok()),
            },
        }
    }

    /// With the `syntaxHighlightingDisabled` setting.
    pub fn with_syntax_setting(mut self, disabled: bool) -> Theme {
        self.syntax.disabled = disabled;
        self
    }

    /// With the custom themes `customs`.
    pub fn with_customs(mut self, customs: Vec<Custom>) -> Theme {
        self.customs = customs;
        self
    }

    /// The value the picker puts its check mark on.
    pub fn setting(&self) -> &str {
        self.setting.as_deref().unwrap_or(DEFAULT)
    }

    pub fn set(&mut self, value: &str) {
        self.setting = Some(value.to_owned());
    }

    pub fn syntax(&self) -> &Syntax {
        &self.syntax
    }

    /// Ctrl+T: turns the setting over and returns its new value; none while the variable holds
    /// highlighting off.
    pub fn toggle_syntax(&mut self) -> Option<bool> {
        if self.syntax.variable.is_some() {
            return None;
        }
        self.syntax.disabled = !self.syntax.disabled;
        Some(self.syntax.disabled)
    }

    pub fn customs(&self) -> &[Custom] {
        &self.customs
    }

    pub fn set_customs(&mut self, customs: Vec<Custom>) {
        self.customs = customs;
    }

    /// Keeps `theme` in place of the custom theme of its slug, or after the others.
    pub fn save_custom(&mut self, theme: &Custom) {
        match self
            .customs
            .iter_mut()
            .find(|known| known.slug == theme.slug)
        {
            Some(known) => *known = theme.clone(),
            None => self.customs.push(theme.clone()),
        }
    }

    /// The custom theme `value` chooses.
    pub fn custom(&self, value: &str) -> Option<&Custom> {
        let slug = value.strip_prefix("custom:")?;
        self.customs.iter().find(|theme| theme.slug == slug)
    }

    /// The built-in theme a new custom theme is based on: the current one, `auto` as the
    /// terminal shows it and a custom theme's base (editorPresets: 'based on <theme>').
    pub fn base(&self) -> &'static str {
        let setting = self.setting();
        if let Some(theme) = self.custom(setting) {
            return theme.base;
        }
        let shown = match setting {
            "auto" if light_terminal(self.colorfgbg.as_deref()) => "light",
            other => other,
        };
        custom::base(shown).unwrap_or(custom::BASES[0])
    }

    /// The colours of the saved theme, none without colours.
    pub fn palette(&self) -> Option<Palette> {
        self.preview(self.setting())
    }

    /// The colours of the theme `value`, as the picker previews it.
    pub fn preview(&self, value: &str) -> Option<Palette> {
        match self.custom(value) {
            Some(theme) => self.preview_custom(theme),
            None => self
                .coloured
                .then(|| *palette(value, self.colorfgbg.as_deref())),
        }
    }

    /// The colours of the custom theme `theme`: its base's, with its overrides.
    pub fn preview_custom(&self, theme: &Custom) -> Option<Palette> {
        self.coloured.then(|| custom_palette(theme))
    }
}

/// The custom themes of the profile's themes folder. A file larger than 256 KB, or whose JSON
/// is invalid, is skipped with a warning in the debug log.
pub(super) fn read_customs() -> Vec<Custom> {
    let (files, skipped) = themes::read();
    for skipped in skipped {
        let message = match skipped {
            Skipped::TooLarge { file, bytes } => format!(
                "Skipping theme file {}: {bytes} bytes, more than {}",
                file.display(),
                themes::MAX_BYTES
            ),
            Skipped::Invalid { file, error } => {
                format!("Skipping theme file {}: {error}", file.display())
            }
        };
        debug::log(debug::Level::Warn, &message);
    }
    files.into_iter().map(Custom::read).collect()
}

/// The colours of the theme `value`. `auto` is the light theme when COLORFGBG's last field is 7
/// or 9 to 15, and the dark one otherwise, as when it is unset or not such a number
/// (colorfgbg: 15;0, 0;15, 0;7, 0;8, unset and 'x'). A custom theme that cannot be read draws
/// the dark colours (light-term-custom).
fn palette(value: &str, colorfgbg: Option<&str>) -> &'static Palette {
    match value {
        "auto" if light_terminal(colorfgbg) => &LIGHT,
        "light" => &LIGHT,
        "dark-daltonized" => &DARK_DALTONIZED,
        "light-daltonized" => &LIGHT_DALTONIZED,
        "dark-ansi" => &DARK_ANSI,
        "light-ansi" => &LIGHT_ANSI,
        _ => &DARK,
    }
}

/// The colours of a custom theme: its base's, each overridden token taking the place of the
/// colour the frame draws it with (customOverrides: the header's mark is clawd_body; its notes,
/// the footer, the picker's notes and the '❯' of a submitted line inactive; a submitted line
/// text on userMessageBackground; the check mark success; the highlight suggestion; the rules
/// promptBorder; the preview's rules subtle, and the diff tokens behind its changed lines).
fn custom_palette(theme: &Custom) -> Palette {
    let mut palette = *palette(theme.base, None);
    for (token, value) in &theme.overrides {
        let Some(colour) = custom::colour(value) else {
            continue;
        };
        let preview = &mut palette.preview;
        match TOKENS[*token] {
            "clawd_body" => palette.mark = palette.mark.fg(colour),
            "inactive" => {
                palette.secondary = palette.secondary.fg(colour);
                palette.subtle = palette.subtle.fg(colour);
            }
            "text" => palette.text = colour,
            "userMessageBackground" => palette.submitted = colour,
            "success" => palette.success = colour,
            "suggestion" => palette.suggestion = colour,
            "promptBorder" => palette.border = colour,
            "subtle" => preview.rule = preview.rule.fg(colour),
            "diffRemoved" => {
                palette.diff.removed = colour;
                for style in [&mut preview.removed_marker, &mut preview.removed] {
                    behind(style, colour);
                }
            }
            "diffRemovedWord" => {
                palette.diff.removed_word = colour;
                behind(&mut preview.removed_word, colour);
            }
            "diffAdded" => {
                palette.diff.added = colour;
                for style in [
                    &mut preview.added_marker,
                    &mut preview.added,
                    &mut preview.support,
                    &mut preview.added_function,
                    &mut preview.string,
                ] {
                    behind(style, colour);
                }
            }
            "diffAddedWord" => {
                palette.diff.added_word = colour;
                behind(&mut preview.added_word, colour);
            }
            _ => {}
        }
    }
    palette
}

/// Puts `colour` behind a preview style that has a background.
fn behind(style: &mut Style, colour: Color) {
    if style.bg.is_some() {
        *style = style.bg(colour);
    }
}

fn light_terminal(colorfgbg: Option<&str>) -> bool {
    // The comparator converts the field with Number before checking for an integer
    // (chunk-mh0vbgqm.js). A decimal fraction with a zero fractional part also qualifies.
    let background = colorfgbg.and_then(|value| {
        let field = value
            .rsplit(';')
            .next()?
            .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        let radix = match field.as_bytes() {
            [b'0', b'x' | b'X', ..] => 16,
            [b'0', b'b' | b'B', ..] => 2,
            [b'0', b'o' | b'O', ..] => 8,
            _ => {
                let number = field.parse::<f64>().ok()?;
                return (number.fract() == 0.0 && (0.0..=15.0).contains(&number))
                    .then_some(number as u8);
            }
        };
        let digits = &field[2..];
        if digits.starts_with('+') {
            return None;
        }
        u8::from_str_radix(digits, radix).ok()
    });
    matches!(background, Some(7 | 9..=15))
}

/// One theme's colours: the frame's roles and the picker's diff preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The header's mark.
    mark: Style,
    /// The header's version, model label and path, a result's '⎿', the completion row, the
    /// effort notice, the footer's hints and the picker's notes.
    secondary: Style,
    /// The footer's mode label and the '❯' of a submitted line.
    subtle: Style,
    /// A submitted line's text and a reply's '●'.
    text: Color,
    /// The background of a submitted line's row.
    submitted: Color,
    /// A successful tool call's '●' and the picker's check mark.
    success: Color,
    /// The picker's highlighted row.
    suggestion: Color,
    /// The composer's rules.
    border: Color,
    /// The line numbers of a written file's rows.
    gutter: Style,
    /// The lines of a written file's rows.
    content: Style,
    preview: Preview,
    /// The theme's diff colours, which the preview draws with highlighting off.
    diff: Diff,
}

/// The backgrounds of a diff's changed lines and changed words: the theme's diffRemoved,
/// diffRemovedWord, diffAdded and diffAddedWord tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Diff {
    removed: Color,
    removed_word: Color,
    added: Color,
    added_word: Color,
}

/// The picker's diff preview: its syntax theme's name and the styles of its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Preview {
    syntax: &'static str,
    rule: Style,
    gutter: Style,
    plain: Style,
    keyword: Style,
    function: Style,
    removed_marker: Style,
    removed: Style,
    removed_word: Style,
    added_marker: Style,
    added: Style,
    support: Style,
    added_function: Style,
    string: Style,
    added_word: Style,
}

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn fg(color: Color) -> Style {
    Style::new().fg(color)
}

const fn on(color: Color, background: Color) -> Style {
    Style::new().fg(color).bg(background)
}

const NONE: Style = Style::new();
const DIM: Style = Style::new().add_modifier(Modifier::DIM);
const fn dim(color: Color) -> Style {
    Style::new().fg(color).add_modifier(Modifier::DIM)
}

/// The mark's colour in every theme with true colours.
const CLAWD: Style = fg(rgb(0xd77757));

const MONOKAI: Preview = Preview {
    syntax: "Monokai Extended",
    rule: fg(rgb(0x505050)),
    gutter: DIM,
    plain: NONE,
    keyword: fg(rgb(0x66d9ef)),
    function: fg(rgb(0xa6e22e)),
    removed_marker: on(rgb(0xdc5a5a), rgb(0x3d0100)),
    removed: on(rgb(0xf8f8f2), rgb(0x3d0100)),
    removed_word: on(rgb(0xf8f8f2), rgb(0x5c0200)),
    added_marker: on(rgb(0x50c850), rgb(0x022800)),
    added: on(rgb(0xf8f8f2), rgb(0x022800)),
    support: on(rgb(0xf8f8f2), rgb(0x022800)),
    added_function: on(rgb(0xa6e22e), rgb(0x022800)),
    string: on(rgb(0xe6db74), rgb(0x022800)),
    added_word: on(rgb(0xe6db74), rgb(0x044700)),
};

const GITHUB: Preview = Preview {
    syntax: "GitHub",
    rule: fg(rgb(0xafafaf)),
    gutter: DIM,
    plain: NONE,
    keyword: fg(rgb(0xa71d5d)),
    function: fg(rgb(0x795da3)),
    removed_marker: on(rgb(0xcf222e), rgb(0xffdcdc)),
    removed: on(rgb(0x333333), rgb(0xffdcdc)),
    removed_word: on(rgb(0x333333), rgb(0xffc7c7)),
    added_marker: on(rgb(0x248a3d), rgb(0xdcffdc)),
    added: on(rgb(0x333333), rgb(0xdcffdc)),
    support: on(rgb(0x0086b3), rgb(0xdcffdc)),
    added_function: on(rgb(0x795da3), rgb(0xdcffdc)),
    string: on(rgb(0x183691), rgb(0xdcffdc)),
    added_word: on(rgb(0x183691), rgb(0xb2ffb2)),
};

const fn ansi(text: u8, rule: Style) -> Preview {
    Preview {
        syntax: "ansi",
        rule,
        gutter: dim(Color::Indexed(text)),
        plain: fg(Color::Indexed(text)),
        keyword: fg(Color::Indexed(14)),
        function: fg(Color::Indexed(11)),
        removed_marker: fg(Color::Indexed(9)),
        removed: dim(Color::Indexed(text)),
        removed_word: dim(Color::Indexed(text)),
        added_marker: fg(Color::Indexed(10)),
        added: fg(Color::Indexed(text)),
        support: fg(Color::Indexed(text)),
        added_function: fg(Color::Indexed(11)),
        string: fg(Color::Indexed(10)),
        added_word: fg(Color::Indexed(10)),
    }
}

const DARK: Palette = Palette {
    mark: CLAWD,
    secondary: fg(rgb(0x999999)),
    subtle: fg(rgb(0x999999)),
    text: rgb(0xffffff),
    submitted: rgb(0x373737),
    success: rgb(0x4eba65),
    suggestion: rgb(0xb1b9f9),
    border: rgb(0x888888),
    gutter: DIM,
    content: NONE,
    preview: MONOKAI,
    diff: Diff {
        removed: rgb(0x7a2936),
        removed_word: rgb(0xb3596b),
        added: rgb(0x225c2b),
        added_word: rgb(0x38a660),
    },
};

const LIGHT: Palette = Palette {
    mark: CLAWD,
    secondary: fg(rgb(0x666666)),
    subtle: fg(rgb(0x666666)),
    text: rgb(0x000000),
    submitted: rgb(0xf0f0f0),
    success: rgb(0x2c7a39),
    suggestion: rgb(0x5769f7),
    border: rgb(0x8a8a8a),
    gutter: DIM,
    content: NONE,
    preview: GITHUB,
    diff: Diff {
        removed: rgb(0xffa8b4),
        removed_word: rgb(0xd1454b),
        added: rgb(0x69db7c),
        added_word: rgb(0x2f9d44),
    },
};

const DARK_DALTONIZED: Palette = Palette {
    success: rgb(0x3399ff),
    suggestion: rgb(0x99ccff),
    preview: Preview {
        added_marker: on(rgb(0x51a0c8), rgb(0x001b29)),
        added: on(rgb(0xf8f8f2), rgb(0x001b29)),
        support: on(rgb(0xf8f8f2), rgb(0x001b29)),
        added_function: on(rgb(0xa6e22e), rgb(0x001b29)),
        string: on(rgb(0xe6db74), rgb(0x001b29)),
        added_word: on(rgb(0xe6db74), rgb(0x003047)),
        ..MONOKAI
    },
    diff: Diff {
        removed: rgb(0x660000),
        removed_word: rgb(0xb30000),
        added: rgb(0x004466),
        added_word: rgb(0x0077b3),
    },
    ..DARK
};

const LIGHT_DALTONIZED: Palette = Palette {
    submitted: rgb(0xdcdcdc),
    success: rgb(0x006699),
    suggestion: rgb(0x3366ff),
    preview: Preview {
        added_marker: on(rgb(0x24578a), rgb(0xdbedff)),
        added: on(rgb(0x333333), rgb(0xdbedff)),
        support: on(rgb(0x0086b3), rgb(0xdbedff)),
        added_function: on(rgb(0x795da3), rgb(0xdbedff)),
        string: on(rgb(0x183691), rgb(0xdbedff)),
        added_word: on(rgb(0x183691), rgb(0xb3d9ff)),
        ..GITHUB
    },
    diff: Diff {
        removed: rgb(0xffcccc),
        removed_word: rgb(0x993333),
        added: rgb(0x99ccff),
        added_word: rgb(0x3366cc),
    },
    ..LIGHT
};

const DARK_ANSI: Palette = Palette {
    mark: fg(Color::Indexed(9)),
    secondary: dim(Color::Indexed(7)),
    subtle: fg(Color::Indexed(7)),
    text: Color::Indexed(15),
    submitted: Color::Indexed(8),
    success: Color::Indexed(10),
    suggestion: Color::Indexed(12),
    border: Color::Indexed(7),
    gutter: dim(Color::Indexed(7)),
    content: fg(Color::Indexed(7)),
    preview: ansi(7, fg(Color::Indexed(7))),
    diff: ANSI_DIFF,
};

const LIGHT_ANSI: Palette = Palette {
    mark: fg(Color::Indexed(9)),
    secondary: fg(Color::Indexed(8)),
    subtle: fg(Color::Indexed(8)),
    text: Color::Indexed(0),
    submitted: Color::Indexed(7),
    success: Color::Indexed(2),
    suggestion: Color::Indexed(4),
    border: Color::Indexed(7),
    gutter: dim(Color::Indexed(0)),
    content: fg(Color::Indexed(0)),
    preview: ansi(0, fg(Color::Indexed(8))),
    diff: ANSI_DIFF,
};

/// The diff colours of both ANSI themes (editorPresets: ansi:red, ansi:redBright, ansi:green
/// and ansi:greenBright).
const ANSI_DIFF: Diff = Diff {
    removed: Color::Indexed(1),
    removed_word: Color::Indexed(9),
    added: Color::Indexed(2),
    added_word: Color::Indexed(10),
};

/// Cells of a panel's row drawn in a style: its row from the panel's first, its first column,
/// its end column (exclusive) and the style.
pub(super) type Span = (usize, usize, usize, Style);

pub(super) enum Decision {
    Cancel,
    /// Choose the theme of this `theme` setting: a built-in theme's name or `custom:<slug>`.
    Choose(String),
    /// Ctrl+T: turn syntax highlighting over.
    ToggleSyntax,
    /// Write the custom theme's file: a new theme, or one the editor changed.
    Save(Custom),
}

/// What the picker shows: its list, the name of a new custom theme, or the colour editor.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Screen {
    List,
    Name(String),
    Editor(Editor),
}

/// The theme the screen previews while the picker is open.
pub(super) enum Previewed<'a> {
    Theme(&'a str),
    Custom(&'a Custom),
}

/// The picker of /theme: the built-in themes, the custom themes and 'New custom theme…'; the
/// highlight on the current theme, or on the first row for a theme it does not list, the check
/// mark on the current one. Once the highlight moves, the screen previews the theme it is on;
/// before, the current theme's colours stay, as for a custom theme it cannot read with the
/// highlight on Auto (light-term-custom). Ctrl+E on a custom theme's row opens the colour editor
/// on it and does nothing on another row; Ctrl+T turns syntax highlighting over.
pub(super) struct Picker {
    customs: Vec<Custom>,
    current: Option<usize>,
    highlight: usize,
    moved: bool,
    /// The base of a new custom theme.
    base: &'static str,
    /// The themes folder, as the name step shows it.
    folder: String,
    screen: Screen,
}

impl Picker {
    pub fn new(theme: &Theme, folder: String) -> Picker {
        let customs = theme.customs().to_vec();
        let setting = theme.setting();
        let current = THEMES
            .iter()
            .position(|(value, _)| *value == setting)
            .or_else(|| {
                let custom = customs
                    .iter()
                    .position(|custom| custom.value() == setting)?;
                Some(THEMES.len() + custom)
            });
        Picker {
            customs,
            current,
            highlight: current.unwrap_or(0),
            moved: false,
            base: theme.base(),
            folder,
            screen: Screen::List,
        }
    }

    /// The rows of the list: the built-in themes, the custom themes and 'New custom theme…'.
    fn count(&self) -> usize {
        THEMES.len() + self.customs.len() + 1
    }

    /// The custom theme of the list's row `index`.
    fn custom(&self, index: usize) -> Option<&Custom> {
        self.customs.get(index.checked_sub(THEMES.len())?)
    }

    /// The `theme` setting of the list's row `index`; none for 'New custom theme…'.
    fn value(&self, index: usize) -> Option<String> {
        match THEMES.get(index) {
            Some((value, _)) => Some((*value).to_owned()),
            None => self.custom(index).map(Custom::value),
        }
    }

    /// The theme the screen previews: in the list once the highlight moved, the theme it is on;
    /// in the editor, the theme edited.
    pub fn previewed(&self) -> Option<Previewed<'_>> {
        match &self.screen {
            Screen::List if self.moved => match THEMES.get(self.highlight) {
                Some((value, _)) => Some(Previewed::Theme(value)),
                None => self.custom(self.highlight).map(Previewed::Custom),
            },
            Screen::Editor(editor) => Some(Previewed::Custom(&editor.theme)),
            _ => None,
        }
    }

    pub fn key(&mut self, key: Key) -> Option<Decision> {
        match &mut self.screen {
            Screen::List => self.list_key(key),
            Screen::Name(text) => {
                match key {
                    Key::Char(c) => text.push(c),
                    Key::Backspace => {
                        text.pop();
                    }
                    Key::Enter if !text.trim().is_empty() => {
                        let theme = Custom::new(text.trim(), self.base, &self.customs);
                        self.customs.push(theme.clone());
                        self.screen = Screen::Editor(Editor::new(theme.clone()));
                        return Some(Decision::Save(theme));
                    }
                    Key::Esc => self.screen = Screen::List,
                    Key::CtrlC => return Some(Decision::Cancel),
                    _ => {}
                }
                None
            }
            Screen::Editor(editor) => match editor.key(key)? {
                editor::Step::Save => {
                    let theme = editor.theme.clone();
                    if let Some(known) = self
                        .customs
                        .iter_mut()
                        .find(|known| known.slug == theme.slug)
                    {
                        *known = theme.clone();
                    }
                    Some(Decision::Save(theme))
                }
                editor::Step::Close => Some(Decision::Choose(editor.theme.value())),
            },
        }
    }

    fn list_key(&mut self, key: Key) -> Option<Decision> {
        match key {
            Key::Up if self.highlight > 0 => {
                self.highlight -= 1;
                self.moved = true;
            }
            Key::Down if self.highlight + 1 < self.count() => {
                self.highlight += 1;
                self.moved = true;
            }
            Key::Enter => match self.value(self.highlight) {
                Some(value) => return Some(Decision::Choose(value)),
                None => self.screen = Screen::Name(String::new()),
            },
            Key::CtrlE => {
                if let Some(theme) = self.custom(self.highlight) {
                    self.screen = Screen::Editor(Editor::new(theme.clone()));
                }
            }
            Key::CtrlT => return Some(Decision::ToggleSyntax),
            Key::Esc | Key::CtrlC => return Some(Decision::Cancel),
            _ => {}
        }
        None
    }

    /// The cell of the drawn cursor of the name step's or the editor's field, from the panel's
    /// first row.
    pub fn cursor(&self, width: usize) -> Option<(usize, usize)> {
        match &self.screen {
            Screen::List => None,
            _ => self.drawn(width, None, &Syntax::default()).2,
        }
    }

    /// The picker's rows on a screen `width` columns wide, and their styles under `palette`, the
    /// previewed theme's (rows 18 to 39 of each highlight's recording at 120x40).
    pub fn rows(
        &self,
        width: usize,
        palette: Option<&Palette>,
        syntax: &Syntax,
    ) -> (Vec<String>, Vec<Span>) {
        let (rows, spans, _) = self.drawn(width, palette, syntax);
        (rows, spans)
    }

    fn drawn(&self, width: usize, palette: Option<&Palette>, syntax: &Syntax) -> editor::Drawn {
        match &self.screen {
            Screen::List => {
                let (rows, spans) = self.list_rows(width, palette, syntax);
                (rows, spans, None)
            }
            Screen::Name(text) => {
                editor::name_rows(width, text, self.base, &self.folder, &self.customs, palette)
            }
            Screen::Editor(editor) => editor.rows(width, palette),
        }
    }

    fn list_rows(
        &self,
        width: usize,
        palette: Option<&Palette>,
        syntax: &Syntax,
    ) -> (Vec<String>, Vec<Span>) {
        let mut rows = vec![
            "▔".repeat(width),
            "  Theme".to_owned(),
            "  Choose the text style that looks best with your terminal".to_owned(),
            String::new(),
        ];
        let mut spans = Vec::new();
        let text = |rows: &[String], row: usize, from: usize, style: Style| -> Span {
            (row, from, rows[row].chars().count(), style)
        };
        let labels = THEMES
            .iter()
            .map(|(_, label)| (*label, false))
            .chain(
                self.customs
                    .iter()
                    .map(|custom| (custom.name.as_str(), true)),
            )
            .chain(std::iter::once(("New custom theme…", false)));
        for (index, (label, custom)) in labels.enumerate() {
            let highlighted = index == self.highlight;
            let checked = self.current == Some(index);
            let note = if custom { "   custom" } else { "" };
            rows.push(format!(
                "  {} {} {label}{note}",
                if highlighted { '❯' } else { ' ' },
                if checked { '✔' } else { ' ' }
            ));
            if let Some(palette) = palette {
                let row = rows.len() - 1;
                let end = 6 + label.chars().count();
                if highlighted {
                    spans.push((row, 2, 3, fg(palette.suggestion)));
                    spans.push((row, 6, end, fg(palette.suggestion)));
                }
                if checked {
                    spans.push((row, 4, 5, fg(palette.success)));
                }
                if custom {
                    spans.push(text(&rows, row, end + 3, palette.secondary));
                }
            }
        }
        let syntax_line = match (&syntax.variable, syntax.disabled) {
            (Some(value), _) => {
                format!("   Syntax highlighting disabled (via {SYNTAX_VARIABLE}={value})")
            }
            (None, true) => "   Syntax highlighting disabled (ctrl+t to enable)".to_owned(),
            (None, false) => {
                let name = palette.map_or(MONOKAI.syntax, |palette| palette.preview.syntax);
                format!("   Syntax theme: {name} (ctrl+t to disable)")
            }
        };
        let hints = if self.custom(self.highlight).is_some() {
            "  ↑/↓ to navigate · Enter to select · ctrl+e to edit · Esc to cancel"
        } else {
            "  ↑/↓ to navigate · Enter to select · Esc to cancel"
        };
        let rule = format!("  {}", "╌".repeat(width.saturating_sub(4)));
        let preview = preview_rows(width, !syntax.off());
        rows.extend([String::new(), rule.clone()]);
        let first = rows.len();
        rows.extend(preview.iter().map(|segments| line(segments)));
        rows.extend([rule, syntax_line, String::new(), hints.to_owned()]);
        let Some(palette) = palette else {
            return (rows, Vec::new());
        };
        let last = rows.len() - 1;
        let notes = palette.secondary;
        spans.extend([
            text(&rows, 1, 2, Style::new().add_modifier(Modifier::BOLD)),
            text(&rows, 2, 2, notes),
            text(&rows, first - 1, 2, palette.preview.rule),
            text(&rows, first + 4, 2, palette.preview.rule),
            text(&rows, first + 5, 3, notes),
            text(&rows, last, 2, notes),
        ]);
        for (offset, segments) in preview.iter().enumerate() {
            let mut column = 0;
            for (part, role) in segments {
                let cells = part.chars().count();
                if let Some(style) = role.style(palette) {
                    spans.push((first + offset, column, column + cells, style));
                }
                column += cells;
            }
        }
        (rows, spans)
    }
}

/// What a part of a preview row is, for its style. With highlighting off, the changed lines draw
/// the theme's text on its diff colours and the line numbers in its inactive colour
/// (syntaxToggle, ctrl-t).
#[derive(Clone, Copy)]
enum Part {
    Indent,
    Gutter,
    Plain,
    Keyword,
    Function,
    RemovedMarker,
    Removed,
    RemovedWord,
    AddedMarker,
    Added,
    Support,
    AddedFunction,
    String,
    AddedWord,
    PlainGutter,
    PlainRemoved,
    PlainRemovedWord,
    PlainAdded,
    PlainAddedWord,
}

impl Part {
    fn style(self, palette: &Palette) -> Option<Style> {
        let preview = &palette.preview;
        let diff = &palette.diff;
        let text = |background: Color| fg(palette.text).bg(background);
        Some(match self {
            Part::Indent => return None,
            Part::Gutter => preview.gutter,
            Part::Plain => preview.plain,
            Part::Keyword => preview.keyword,
            Part::Function => preview.function,
            Part::RemovedMarker => preview.removed_marker,
            Part::Removed => preview.removed,
            Part::RemovedWord => preview.removed_word,
            Part::AddedMarker => preview.added_marker,
            Part::Added => preview.added,
            Part::Support => preview.support,
            Part::AddedFunction => preview.added_function,
            Part::String => preview.string,
            Part::AddedWord => preview.added_word,
            Part::PlainGutter => palette.subtle,
            Part::PlainRemoved => text(diff.removed),
            Part::PlainRemovedWord => text(diff.removed_word),
            Part::PlainAdded => text(diff.added),
            Part::PlainAddedWord => text(diff.added_word),
        })
    }
}

fn line(segments: &[(String, Part)]) -> String {
    let text: String = segments.iter().map(|(part, _)| part.as_str()).collect();
    text.trim_end().to_owned()
}

/// The preview's four rows: a context line, a removed and an added one whose changed word is
/// marked, and a context line, `highlighted` or not. The changed lines' background fills the
/// row to two cells before its end. The added line greets Ryuzi where the comparator's greets
/// itself (ADR 0001).
fn preview_rows(width: usize, highlighted: bool) -> [Vec<(String, Part)>; 4] {
    let part = |text: &str, part: Part| (text.to_owned(), part);
    let fill = |segments: &mut Vec<(String, Part)>, part: Part| {
        let used: usize = segments.iter().map(|(text, _)| text.chars().count()).sum();
        let room = width.saturating_sub(2).saturating_sub(used);
        segments.push((" ".repeat(room), part));
    };
    if !highlighted {
        let mut removed = vec![
            part("  ", Part::Indent),
            part(" 2 -  console.log(\"Hello, ", Part::PlainRemoved),
            part("World", Part::PlainRemovedWord),
            part("!\");", Part::PlainRemoved),
        ];
        fill(&mut removed, Part::PlainRemoved);
        let mut added = vec![
            part("  ", Part::Indent),
            part(" 2 +  console.log(\"Hello, ", Part::PlainAdded),
            part(PRODUCT, Part::PlainAddedWord),
            part("!\");", Part::PlainAdded),
        ];
        fill(&mut added, Part::PlainAdded);
        return [
            vec![
                part("  ", Part::Indent),
                part(" 1  ", Part::PlainGutter),
                part("function greet() {", Part::Indent),
            ],
            removed,
            added,
            vec![
                part("  ", Part::Indent),
                part(" 3  ", Part::PlainGutter),
                part("}", Part::Indent),
            ],
        ];
    }
    let mut removed = vec![
        part("  ", Part::Indent),
        part(" 2 -  ", Part::RemovedMarker),
        part("console.log(\"Hello, ", Part::Removed),
        part("World", Part::RemovedWord),
        part("!\");", Part::Removed),
    ];
    fill(&mut removed, Part::Removed);
    let mut added = vec![
        part("  ", Part::Indent),
        part(" 2 +  ", Part::AddedMarker),
        part("console", Part::Support),
        part(".", Part::Added),
        part("log", Part::AddedFunction),
        part("(", Part::Added),
        part("\"Hello, ", Part::String),
        part(PRODUCT, Part::AddedWord),
        part("!\"", Part::String),
        part(");", Part::Added),
    ];
    fill(&mut added, Part::Added);
    [
        vec![
            part("  ", Part::Indent),
            part(" 1 ", Part::Gutter),
            part(" ", Part::Plain),
            part("function", Part::Keyword),
            part(" ", Part::Plain),
            part("greet", Part::Function),
            part("() {", Part::Plain),
        ],
        removed,
        added,
        vec![
            part("  ", Part::Indent),
            part(" 3 ", Part::Gutter),
            part(" ", Part::Plain),
            part("}", Part::Plain),
        ],
    ]
}

/// What a row of the fullscreen frame shows, for its colours.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Role {
    /// A row drawn without colours.
    #[default]
    Plain,
    /// The header's rows, from its first.
    Header(usize),
    /// A submitted line's rows.
    Submitted,
    /// The rows of a submitted line's result.
    Result,
    /// A reply's first row.
    Reply,
    /// A code block's row that names its language with highlighting off; true when it is the
    /// reply's first row.
    Language(bool),
    /// The first row of a successful call.
    SuccessfulCall,
    /// Other tool call rows and their results, and the completion row.
    Calls,
    /// One of the composer's rules.
    Rule,
    /// The notice on the right above the composer.
    Notice,
    /// The footer's row.
    Footer,
}

/// The cells of the header's mark, with the space after it.
const MARK: usize = 11;

/// Paints the rows of `area` by their `roles` in `palette`'s colours.
pub(super) fn paint(buf: &mut Buffer, area: Rect, roles: &[Role], palette: &Palette) {
    let mut written = false;
    for (y, role) in roles.iter().enumerate() {
        let Ok(row) = u16::try_from(y) else { break };
        if row >= area.height {
            break;
        }
        let cells: Vec<String> = (0..area.width)
            .map(|x| buf[(area.x + x, area.y + row)].symbol().to_owned())
            .collect();
        let mut set = |from: usize, to: usize, style: Style| {
            for x in from..to.min(cells.len()) {
                if let Ok(x) = u16::try_from(x) {
                    buf[(area.x + x, area.y + row)].set_style(style);
                }
            }
        };
        let text: String = cells.concat();
        let end = cells
            .iter()
            .rposition(|cell| cell != " ")
            .map_or(0, |at| at + 1);
        if *role != Role::Calls {
            written = false;
        }
        match role {
            Role::Plain => {}
            Role::Header(index) => {
                for (x, cell) in cells.iter().enumerate().take(MARK) {
                    if cell != " " {
                        set(x, x + 1, palette.mark);
                    }
                }
                if end <= MARK {
                    continue;
                }
                let version = format!("v{VERSION}");
                let product = MARK + PRODUCT.chars().count();
                match *index {
                    0 if cells[MARK..].concat().starts_with(PRODUCT) => {
                        set(MARK, product, Style::new().add_modifier(Modifier::BOLD));
                        if end > product + 1 && cells[product + 1..end].concat() == version {
                            set(product + 1, end, palette.secondary);
                        }
                    }
                    _ => set(MARK, end, palette.secondary),
                }
            }
            Role::Submitted => {
                let width = cells.len();
                if text.starts_with("❯ ") {
                    set(0, 2, palette.subtle.bg(palette.submitted));
                    set(2, width, fg(palette.text).bg(palette.submitted));
                } else {
                    set(0, width, fg(palette.text).bg(palette.submitted));
                }
            }
            Role::Result => {
                if text.starts_with("  ⎿") {
                    set(0, 5, palette.secondary);
                }
            }
            Role::Reply => set(0, 1, fg(palette.text)),
            Role::Language(first) => {
                if *first {
                    set(0, 1, fg(palette.text));
                }
                set(2, end, DIM);
            }
            Role::SuccessfulCall | Role::Calls => {
                if let Some(name) = call_name(&text) {
                    set(2, 2 + name, Style::new().add_modifier(Modifier::BOLD));
                    if *role == Role::SuccessfulCall {
                        set(0, 1, fg(palette.success));
                    }
                } else if let Some(rest) = text.strip_prefix("  ⎿ \u{a0}") {
                    set(0, 5, palette.secondary);
                    written = false;
                    if let Some((count, file)) = wrote(rest.trim_end()) {
                        let bold = Style::new().add_modifier(Modifier::BOLD);
                        let count_at = 5 + "Wrote ".len();
                        set(count_at, count_at + count, bold);
                        set(end - file, end, bold);
                        written = true;
                    }
                } else if written {
                    if let Some(digits) = content_row(&text) {
                        set(digits.0 - 1, digits.1 + 1, palette.gutter);
                        set(digits.1 + 1, end, palette.content);
                    } else {
                        written = false;
                    }
                } else if text.starts_with("✻ ") && text.contains(" · done ") {
                    set(0, end, palette.secondary);
                }
            }
            Role::Rule => {
                for (x, cell) in cells.iter().enumerate() {
                    if cell == "─" {
                        set(x, x + 1, fg(palette.border));
                    }
                }
            }
            Role::Notice => {
                if let Some(start) = cells.iter().position(|cell| cell != " ") {
                    set(start, end, palette.secondary);
                }
            }
            Role::Footer => {
                if let Some(rest) = text.strip_prefix(super::view::MANUAL_MODE) {
                    let label = super::view::MANUAL_MODE.chars().count();
                    set(2, label, palette.subtle);
                    if !rest.trim_end().is_empty() {
                        set(label, end, palette.secondary);
                    }
                }
            }
        }
    }
}

/// The cells of a tool call row's tool name: '● Name(…'.
fn call_name(text: &str) -> Option<usize> {
    let rest = text.strip_prefix("● ")?;
    let name = rest.split('(').next()?;
    (rest.len() > name.len() && !name.is_empty() && name.chars().all(char::is_alphanumeric))
        .then(|| name.chars().count())
}

/// The cells of the count and the file of 'Wrote <count> line(s) to <file>'.
fn wrote(rest: &str) -> Option<(usize, usize)> {
    let rest = rest.strip_prefix("Wrote ")?;
    let (count, rest) = rest.split_once(' ')?;
    let file = rest
        .strip_prefix("lines to ")
        .or_else(|| rest.strip_prefix("line to "))?;
    (count.chars().all(|c| c.is_ascii_digit()) && !file.is_empty())
        .then(|| (count.len(), file.chars().count()))
}

/// The first and end cells of a written file's row's line number: spaces, then digits, then a
/// space.
fn content_row(text: &str) -> Option<(usize, usize)> {
    let start = text.find(|c: char| c != ' ')?;
    let digits = text[start..].find(|c: char| !c.is_ascii_digit())?;
    (start >= 1 && digits > 0 && text[start + digits..].starts_with(' '))
        .then(|| (start, start + digits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_follows_the_last_field_of_colorfgbg() {
        for (value, light) in [
            (Some("15;0"), false),
            (Some("0;15"), true),
            (Some("0;7"), true),
            (Some("0;8"), false),
            (Some("0;6"), false),
            (Some("0;9"), true),
            (Some("0; 15 "), true),
            (Some("0;7.0"), true),
            (Some("0;0xf"), true),
            (Some("0;1e1"), true),
            (Some("0;7.5"), false),
            (Some("0;16"), false),
            (Some(""), false),
            (Some("x"), false),
            (None, false),
        ] {
            assert_eq!(light_terminal(value), light, "{value:?}");
            let expected: &Palette = if light { &LIGHT } else { &DARK };
            assert_eq!(palette("auto", value), expected, "{value:?}");
        }
        assert_eq!(palette("custom:mine", Some("0;15")), &DARK);
    }

    fn theme(setting: &str, customs: Vec<Custom>) -> Theme {
        Theme {
            setting: Some(setting.to_owned()),
            customs,
            ..Theme::default()
        }
    }

    fn open(setting: &str) -> Picker {
        Picker::new(&theme(setting, Vec::new()), String::new())
    }

    fn previewed(picker: &Picker) -> Option<String> {
        picker.previewed().map(|previewed| match previewed {
            Previewed::Theme(value) => value.to_owned(),
            Previewed::Custom(theme) => theme.value(),
        })
    }

    #[test]
    fn up_on_the_first_row_keeps_the_custom_theme_until_the_highlight_moves() {
        let mut picker = open("custom:mine");
        picker.key(Key::Up);
        assert_eq!(previewed(&picker), None);
        picker.key(Key::Down);
        picker.key(Key::Up);
        assert_eq!(previewed(&picker).as_deref(), Some("auto"));
    }

    #[test]
    fn the_highlight_moves_over_the_themes_and_keeps_the_check_mark() {
        let mut picker = open("auto");
        picker.key(Key::Up);
        assert_eq!(previewed(&picker), None);
        picker.key(Key::Down);
        let (rows, _) = picker.rows(120, None, &Syntax::default());
        assert_eq!(rows[4], "    ✔ Auto (match terminal)");
        assert_eq!(rows[5], "  ❯   Dark mode");
        for _ in 0..5 {
            picker.key(Key::Down);
        }
        assert!(matches!(
            picker.key(Key::Enter),
            Some(Decision::Choose(value)) if value == "light-ansi"
        ));
        let custom = open("custom:mine");
        let (rows, _) = custom.rows(120, None, &Syntax::default());
        assert_eq!(rows[4], "  ❯   Auto (match terminal)");
        assert!(rows.iter().all(|row| !row.contains('✔')));
    }

    /// A custom theme's row follows the built-in ones; with the highlight on it, the hints offer
    /// Ctrl+E, which opens the editor on it. Ctrl+E on another row does nothing, and the
    /// highlight stops on 'New custom theme…' (newCustomTheme, ctrlEBuiltIn).
    #[test]
    fn ctrl_e_edits_only_a_custom_theme() {
        let mine = Custom::new("my-theme", "dark", &[]);
        let mut picker = Picker::new(&theme("custom:my-theme", vec![mine.clone()]), String::new());
        let (rows, _) = picker.rows(120, None, &Syntax::default());
        assert_eq!(rows[11], "  ❯ ✔ my-theme   custom");
        assert_eq!(rows[12], "      New custom theme…");
        let hints = "  ↑/↓ to navigate · Enter to select · ctrl+e to edit · Esc to cancel";
        assert_eq!(rows[22], hints);
        assert!(picker.previewed().is_none());
        picker.key(Key::Down);
        picker.key(Key::Down);
        let (rows, _) = picker.rows(120, None, &Syntax::default());
        assert_eq!(rows[12], "  ❯   New custom theme…");
        assert_eq!(
            rows[22],
            "  ↑/↓ to navigate · Enter to select · Esc to cancel"
        );
        assert!(picker.key(Key::CtrlE).is_none());
        assert_eq!(picker.screen, Screen::List);
        picker.key(Key::Up);
        assert!(picker.key(Key::CtrlE).is_none());
        assert_eq!(picker.screen, Screen::Editor(Editor::new(mine)));
        assert!(matches!(
            picker.key(Key::Esc),
            Some(Decision::Choose(value)) if value == "custom:my-theme"
        ));
        let mut picker = open("dark");
        picker.key(Key::Up);
        assert!(picker.key(Key::CtrlE).is_none());
        assert_eq!(picker.screen, Screen::List);
        assert!(matches!(
            picker.key(Key::CtrlT),
            Some(Decision::ToggleSyntax)
        ));
    }

    /// 'New custom theme…': the name step takes a name and saves the theme on the current base;
    /// Enter does nothing with no name, and Esc goes back.
    #[test]
    fn a_new_theme_is_named_and_saved_on_the_current_base() {
        let taken = Custom::new("Taken", "dark", &[]);
        let mut picker = Picker::new(&theme("light", vec![taken]), "P".to_owned());
        for _ in 0..8 {
            picker.key(Key::Down);
        }
        assert!(picker.key(Key::Enter).is_none());
        let (rows, _, cursor) = picker.drawn(120, None, &Syntax::default());
        assert_eq!(rows[4], "  > my-theme");
        assert_eq!(rows[5], r"  based on light · saved to P\theme.json");
        assert_eq!(cursor, Some((4, 4)));
        assert!(picker.key(Key::Enter).is_none());
        for c in "taken".chars() {
            picker.key(Key::Char(c));
        }
        let (rows, _, _) = picker.drawn(120, None, &Syntax::default());
        assert_eq!(rows[5], r"  based on light · saved to P\taken-2.json");
        picker.key(Key::Esc);
        assert_eq!(picker.screen, Screen::List);
        picker.key(Key::Enter);
        for c in "Mine 2".chars() {
            picker.key(Key::Char(c));
        }
        let (rows, _, cursor) = picker.drawn(120, None, &Syntax::default());
        assert_eq!(rows[5], r"  based on light · saved to P\mine-2.json");
        assert_eq!(rows[7], "  Enter to continue · Esc to cancel");
        assert_eq!(cursor, Some((4, 10)));
        let Some(Decision::Save(saved)) = picker.key(Key::Enter) else {
            panic!("not saved")
        };
        assert_eq!(saved, Custom::new("Mine 2", "light", &[]));
        assert_eq!(saved.slug, "mine-2");
        assert_eq!(previewed(&picker).as_deref(), Some("custom:mine-2"));
    }

    #[test]
    fn a_taken_theme_name_saves_to_the_first_free_suffix() {
        let themes = vec![
            Custom::new("Taken", "dark", &[]),
            Custom::new("Taken 2", "dark", &[]),
        ];
        let mut picker = Picker::new(&theme("light", themes), "P".to_owned());
        for _ in 0..9 {
            picker.key(Key::Down);
        }
        picker.key(Key::Enter);
        for c in "Taken".chars() {
            picker.key(Key::Char(c));
        }
        let Some(Decision::Save(saved)) = picker.key(Key::Enter) else {
            panic!("not saved")
        };
        assert_eq!(saved.name, "Taken");
        assert_eq!(saved.slug, "taken-3");
        assert_eq!(previewed(&picker).as_deref(), Some("custom:taken-3"));
    }

    /// The syntax line names the syntax theme, says highlighting is off and how to turn it on,
    /// or names the variable that turned it off; Ctrl+T does nothing while the variable holds.
    #[test]
    fn the_syntax_line_follows_the_setting_and_the_variable() {
        let picker = open("dark");
        let line = |syntax: &Syntax| picker.rows(120, Some(&DARK), syntax).0[19].clone();
        assert_eq!(
            line(&Syntax::default()),
            "   Syntax theme: Monokai Extended (ctrl+t to disable)"
        );
        let off = Syntax {
            disabled: true,
            variable: None,
        };
        assert_eq!(
            line(&off),
            "   Syntax highlighting disabled (ctrl+t to enable)"
        );
        let variable = Syntax {
            disabled: false,
            variable: Some("FALSE".to_owned()),
        };
        assert_eq!(
            line(&variable),
            "   Syntax highlighting disabled (via RYUZI_SYNTAX_HIGHLIGHT=FALSE)"
        );
        for (value, off) in [
            ("false", true),
            (" Off ", true),
            ("0", true),
            ("no", true),
            ("1", false),
            ("true", false),
            ("", false),
        ] {
            assert_eq!(
                syntax_variable(Some(value.to_owned())).is_some(),
                off,
                "{value:?}"
            );
        }
        let mut theme = theme("dark", Vec::new());
        assert_eq!(theme.toggle_syntax(), Some(true));
        assert_eq!(theme.toggle_syntax(), Some(false));
        theme.syntax.variable = Some("false".to_owned());
        assert_eq!(theme.toggle_syntax(), None);
        assert!(theme.syntax().off());
    }

    /// Each override takes the place of the colour the frame draws its token with
    /// (customOverrides); an override of a token the frame does not draw changes nothing.
    #[test]
    fn a_custom_theme_overrides_its_base_colours() {
        let mut over = Custom::new("Over", "light", &[]);
        let red = Color::Rgb(255, 0, 0);
        assert_eq!(custom_palette(&over), LIGHT);
        over.set(custom::token("autoAccept").unwrap(), "#ff0000".to_owned());
        assert_eq!(custom_palette(&over), LIGHT);
        for token in ["inactive", "suggestion", "diffAdded"] {
            over.set(custom::token(token).unwrap(), "#ff0000".to_owned());
        }
        let palette = custom_palette(&over);
        assert_eq!(palette.secondary, fg(red));
        assert_eq!(palette.subtle, fg(red));
        assert_eq!(palette.suggestion, red);
        assert_eq!(palette.diff.added, red);
        assert_eq!(palette.preview.added, on(rgb(0x333333), red));
        assert_eq!(palette.preview.added_word, LIGHT.preview.added_word);
        let ansi = Custom::new("Ansi", "dark-ansi", &[]);
        let mut theme = ansi.clone();
        theme.set(custom::token("inactive").unwrap(), "ansi256(3)".to_owned());
        assert_eq!(custom_palette(&theme).secondary, dim(Color::Indexed(3)));
        assert_eq!(custom_palette(&ansi), DARK_ANSI);
    }
}
