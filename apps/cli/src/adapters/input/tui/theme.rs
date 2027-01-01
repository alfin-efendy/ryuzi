//! The built-in themes that /theme and the `theme` setting choose, their colours, the theme
//! picker, and the colours of the fullscreen frame's rows under a theme. Every colour is the
//! comparator's, as fixtures/terminal/theme-picker-120x40.json records it with `NO_COLOR` unset;
//! a row it records no colour for is drawn without one. Custom themes, `custom:<slug>`, are a
//! built-in theme with some of its colour tokens overridden, read from and written to the
//! profile's themes folder; Ctrl+T in the picker, the `syntaxHighlightingDisabled` setting and
//! `RYUZI_SYNTAX_HIGHLIGHT` turn syntax highlighting off
//! (fixtures/terminal/custom-themes-and-highlighting-120x40.json).
//! The colour level and strikethrough follow fixtures/terminal/colour-levels-120x40.json.
use std::env;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;

use super::highlight::edit;
use super::javascript;
use super::keys::Key;
use super::markdown::{Mark, Marked};
use super::option_clicks::Options;
use super::wrap;
use crate::adapters::input::debug;
use crate::adapters::output::safe_mode::{self, By};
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

/// The launch's theme setting, custom themes, highlighting and terminal capabilities.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Theme {
    setting: Option<String>,
    colorfgbg: Option<String>,
    level: Level,
    struck: bool,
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

    fn hint(&self, palette: Option<&Palette>) -> String {
        match (&self.variable, self.disabled) {
            (Some(value), _) => {
                format!("Syntax highlighting disabled (via {SYNTAX_VARIABLE}={value})")
            }
            (None, true) => "Syntax highlighting disabled (ctrl+t to enable)".to_owned(),
            (None, false) => {
                let name = palette.map_or(MONOKAI.syntax, |palette| palette.preview.syntax);
                format!("Syntax theme: {name} (ctrl+t to disable)")
            }
        }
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

/// The colours a frame is drawn with: the resolved palette, the colour level and whether
/// `~~text~~` is struck through. The default draws no colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Colours {
    palette: Option<Palette>,
    pub level: Level,
    pub struck: bool,
}

impl Colours {
    /// Inline frames write strings directly, outside the fullscreen buffer.
    pub(super) fn classic_guide(&self, row: &mut String) {
        let Some(mut colour) = self
            .panel_palette()
            .and_then(|palette| palette.secondary.fg)
        else {
            return;
        };
        if self.level == Level::Palette256 {
            colour = palette_256(colour);
        }
        let code = match colour {
            Color::Rgb(r, g, b) => format!("2;{r};{g};{b}"),
            Color::Indexed(index) => format!("5;{index}"),
            _ => return,
        };
        if let Some(guide) = row.strip_prefix("  ") {
            *row = format!("  \x1b[38;{code}m{guide}\x1b[39m");
        }
    }

    pub fn panel_palette(&self) -> Option<&Palette> {
        self.palette.as_ref().filter(|_| self.level != Level::None)
    }

    /// The border of the changes beside the transcript, `focused` while they have the keys.
    pub fn border_beside(&self, focused: bool) -> Style {
        match self.panel_palette() {
            Some(palette) if focused => Style::new().fg(palette.suggestion),
            Some(palette) => palette.secondary,
            None => Style::new(),
        }
    }

    /// The name of the theme the colours are of, a custom theme's base and `auto` as the
    /// terminal shows it, as the reference's `currentTheme` gives it to its reply highlighter.
    pub fn theme_name(&self) -> &'static str {
        self.palette.map_or(DEFAULT, |palette| palette.name)
    }

    /// The theme's error colour, including any override (misspelled words take it by default:
    /// fixtures/terminal/draft-spelling-120x40.json, auto-all and theme-light); none without
    /// colours (nocolor).
    pub fn error(&self) -> Option<Color> {
        let palette = self.panel_palette()?;
        palette.error()
    }
}

/// The colour levels the comparator draws on the Windows pseudo console
/// (colour-levels-120x40.json): none, the 256-colour palette and true colours. No launch there
/// reaches its 16-colour level, which is not built.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    None,
    Palette256,
    TrueColour,
}

impl Level {
    /// The level of an environment whose variables `var` gives (colour-levels-120x40.json):
    /// none under a non-empty `NO_COLOR` unless `FORCE_COLOR` is set to any value, the empty one
    /// included, and none when `FORCE_COLOR` is `0` or `false`; else true colours, which every
    /// other `FORCE_COLOR`, `COLORTERM` and `TERM` value of the recording left alone, but the
    /// 256-colour palette under `TERM_PROGRAM=vscode`, and under tmux (`TMUX`) or screen (`STY`)
    /// unless `RYUZI_TMUX_TRUECOLOR` is set.
    pub fn of(var: impl Fn(&str) -> Option<String>) -> Level {
        let set = |name: &str| var(name).is_some_and(|value| !value.is_empty());
        match var("FORCE_COLOR").as_deref() {
            Some("0" | "false") => return Level::None,
            None if set("NO_COLOR") => return Level::None,
            _ => {}
        }
        let multiplexed = (set("TMUX") || set("STY"))
            && !crate::adapters::input::debug::truthy(var("RYUZI_TMUX_TRUECOLOR"));
        if multiplexed || var("TERM_PROGRAM").as_deref() == Some("vscode") {
            Level::Palette256
        } else {
            Level::TrueColour
        }
    }
}

/// Whether the launch's environment has colours drawn at all.
pub fn takes_colours() -> bool {
    Level::of(|name| env::var(name).ok()) != Level::None
}

/// Whether `~~text~~` is struck through at `level` (colour-levels-120x40.json): with colours, in
/// Windows Terminal (`WT_SESSION`) or under `RYUZI_FORCE_STRIKETHROUGH`; otherwise the text keeps
/// its tildes, as under `TERM=linux` and `TERM_PROGRAM=Apple_Terminal`.
fn struck(level: Level, var: impl Fn(&str) -> Option<String>) -> bool {
    level != Level::None
        && (var("WT_SESSION").is_some_and(|value| !value.is_empty())
            || crate::adapters::input::debug::truthy(var("RYUZI_FORCE_STRIKETHROUGH")))
}

impl Theme {
    #[cfg(test)]
    pub(super) fn true_colour() -> Self {
        Self::at(Level::TrueColour)
    }

    #[cfg(test)]
    pub(super) fn at(level: Level) -> Self {
        Self {
            level,
            ..Self::default()
        }
    }

    /// The theme `setting` names, in the launch's environment.
    pub fn from_environment(setting: Option<String>) -> Theme {
        let var = |name: &str| env::var(name).ok();
        let level = Level::of(var);
        Theme {
            setting,
            colorfgbg: var("COLORFGBG"),
            level,
            struck: struck(level, var),
            customs: Vec::new(),
            syntax: Syntax {
                disabled: false,
                variable: syntax_variable(env::var(SYNTAX_VARIABLE).ok()),
            },
        }
    }

    /// In a background Session's own shell: the colours of `FORCE_COLOR=3`, which the reference
    /// gives that process (chunk-dmyq58fg.js), so that its screen has true colours under
    /// `NO_COLOR` too (fixtures/background/logs-piped.json). The processes it starts keep the
    /// environment they were given.
    pub fn of_background_session(mut self) -> Theme {
        let var = |name: &str| match name {
            "FORCE_COLOR" => Some("3".to_owned()),
            name => env::var(name).ok(),
        };
        self.level = Level::of(var);
        self.struck = struck(self.level, var);
        self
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

    /// The frame follows the picker, including unsaved edits, or the saved theme.
    pub fn colours(&self, preview: Option<Previewed<'_>>) -> Colours {
        let palette = match preview.unwrap_or(Previewed::Theme(self.setting())) {
            Previewed::Custom(theme) => custom_palette(theme),
            Previewed::Theme(value) => match self.custom(value) {
                Some(theme) => custom_palette(theme),
                None => *palette(value, self.colorfgbg.as_deref()),
            },
        };
        Colours {
            palette: Some(palette),
            level: self.level,
            struck: self.struck,
        }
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
            "userMessageBackgroundHover" => palette.opened = colour,
            "success" => palette.success = colour,
            "error" => palette.custom_error = Some(colour),
            "bashBorder" => palette.shell_border = Some(colour),
            "bashMessageBackgroundColor" => palette.shell_background = Some(colour),
            "suggestion" => palette.suggestion = colour,
            "permission" if palette.code.is_some() => palette.code = Some(colour),
            "promptBorder" => palette.border = colour,
            "subtle" => preview.rule = preview.rule.fg(colour),
            "diffRemoved" => {
                palette.diff.removed = colour;
                palette.edit.removed = edit::token(value);
                for style in [&mut preview.removed_marker, &mut preview.removed] {
                    behind(style, colour);
                }
            }
            "diffRemovedWord" => {
                palette.diff.removed_word = colour;
                palette.edit.removed_word = edit::token(value);
                behind(&mut preview.removed_word, colour);
            }
            "diffRemovedDimmed" => {
                palette.diff.removed_dimmed = colour;
                palette.edit.removed_dimmed = edit::token(value);
            }
            "diffAdded" => {
                palette.diff.added = colour;
                palette.edit.added = edit::token(value);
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
                palette.edit.added_word = edit::token(value);
                behind(&mut preview.added_word, colour);
            }
            "diffAddedDimmed" => {
                palette.diff.added_dimmed = colour;
                palette.edit.added_dimmed = edit::token(value);
            }
            token => {
                if let Some(name) = token.strip_suffix("_FOR_SUBAGENTS_ONLY") {
                    if let Some(at) = SESSION_COLOURS.iter().position(|known| *known == name) {
                        palette.session[at] = colour;
                    }
                }
            }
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
        let field = javascript::trim(value.rsplit(';').next()?);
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
    pub(super) secondary: Style,
    /// The footer's mode label and the '❯' of a submitted line.
    subtle: Style,
    /// A submitted line's text and a reply's '●'.
    text: Color,
    /// The background of a submitted line's row and of the option under the pointer.
    pub(super) submitted: Color,
    /// userMessageBackgroundHover, behind a group opened by a click.
    opened: Color,
    /// A successful tool call's '●' and the picker's check mark.
    success: Color,
    /// The override of the base theme's error colour for misspelled words.
    custom_error: Option<Color>,
    shell_border: Option<Color>,
    shell_background: Option<Color>,
    /// The picker's highlighted row.
    suggestion: Color,
    /// The composer's rules.
    border: Color,
    /// The composer's rules under a Session colour, one for each name of [`SESSION_COLOURS`].
    session: [Color; 8],
    /// The line numbers of a written file's rows.
    gutter: Style,
    /// The lines of a written file's rows.
    content: Style,
    /// Inline code and a fenced code block without a language in a reply, where recorded.
    code: Option<Color>,
    /// The built-in theme whose Edit result colours apply: a custom theme's base.
    name: &'static str,
    /// A custom theme's diff tokens over the Edit result colours.
    edit: edit::Overrides,
    preview: Preview,
    /// The theme's diff colours, which the preview and Edit results draw with highlighting off.
    diff: Diff,
}

/// The backgrounds of a diff's changed lines and changed words: the theme's diffRemoved,
/// diffRemovedWord, diffAdded and diffAddedWord tokens, and diffRemovedDimmed and
/// diffAddedDimmed for a dimmed diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Diff {
    removed: Color,
    removed_word: Color,
    added: Color,
    added_word: Color,
    removed_dimmed: Color,
    added_dimmed: Color,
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

/// The names /color sets the composer's rules to, in its list's order; `default` draws them in
/// the theme's own colour (fixtures/terminal/prompt-bar-colour-120x40.json, barByTheme).
const SESSION_COLOURS: [&str; 8] = [
    "red", "blue", "green", "yellow", "purple", "orange", "pink", "cyan",
];

/// The session colours of the dark and light themes.
const SESSION_TRUE: [Color; 8] = [
    rgb(0xdc2626),
    rgb(0x6a9bcc),
    rgb(0x16a34a),
    rgb(0xca8a04),
    rgb(0x827dbd),
    rgb(0xd97757),
    rgb(0xc46686),
    rgb(0x0891b2),
];

const fn indexed(colours: [u8; 8]) -> [Color; 8] {
    let mut out = [Color::Reset; 8];
    let mut at = 0;
    while at < 8 {
        out[at] = Color::Indexed(colours[at]);
        at += 1;
    }
    out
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

/// The first launch keeps the diff's indexed syntax colours with NO_COLOR=1. The Auto
/// preview of the step relaunch (f02-19, c-step-skip, launch 2) gives these cell runs.
const FIRST_RUN_INDEXED: Preview = Preview {
    keyword: fg(Color::Indexed(81)),
    function: fg(Color::Indexed(148)),
    removed_marker: on(Color::Indexed(167), Color::Indexed(52)),
    removed: on(Color::Indexed(231), Color::Indexed(52)),
    removed_word: on(Color::Indexed(231), Color::Indexed(52)),
    added_marker: on(Color::Indexed(77), Color::Indexed(22)),
    added: on(Color::Indexed(231), Color::Indexed(22)),
    support: on(Color::Indexed(231), Color::Indexed(22)),
    added_function: on(Color::Indexed(148), Color::Indexed(22)),
    string: on(Color::Indexed(186), Color::Indexed(22)),
    added_word: on(Color::Indexed(186), Color::Indexed(28)),
    ..MONOKAI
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
    opened: rgb(0x464646),
    success: rgb(0x4eba65),
    custom_error: None,
    shell_border: None,
    shell_background: None,
    suggestion: rgb(0xb1b9f9),
    border: rgb(0x888888),
    session: SESSION_TRUE,
    gutter: DIM,
    content: NONE,
    code: Some(rgb(0xb1b9f9)),
    name: "dark",
    edit: edit::Overrides::NONE,
    preview: MONOKAI,
    diff: Diff {
        removed: rgb(0x7a2936),
        removed_word: rgb(0xb3596b),
        added: rgb(0x225c2b),
        added_word: rgb(0x38a660),
        removed_dimmed: rgb(0x69484d),
        added_dimmed: rgb(0x47584a),
    },
};

const LIGHT: Palette = Palette {
    mark: CLAWD,
    secondary: fg(rgb(0x666666)),
    subtle: fg(rgb(0x666666)),
    text: rgb(0x000000),
    submitted: rgb(0xf0f0f0),
    opened: rgb(0xfcfcfc),
    success: rgb(0x2c7a39),
    custom_error: None,
    shell_border: None,
    shell_background: None,
    suggestion: rgb(0x5769f7),
    border: rgb(0x8a8a8a),
    session: SESSION_TRUE,
    gutter: DIM,
    content: NONE,
    code: None,
    name: "light",
    edit: edit::Overrides::NONE,
    preview: GITHUB,
    diff: Diff {
        removed: rgb(0xffa8b4),
        removed_word: rgb(0xd1454b),
        added: rgb(0x69db7c),
        added_word: rgb(0x2f9d44),
        removed_dimmed: rgb(0xfdd2d8),
        added_dimmed: rgb(0xc7e1cb),
    },
};

const DARK_DALTONIZED: Palette = Palette {
    success: rgb(0x3399ff),
    suggestion: rgb(0x99ccff),
    session: [
        rgb(0xff6666),
        rgb(0x66b2ff),
        rgb(0x66ff66),
        rgb(0xffff66),
        rgb(0xb266ff),
        rgb(0xffb266),
        rgb(0xff99cc),
        rgb(0x66cccc),
    ],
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
        removed_dimmed: rgb(0x3e2c2c),
        added_dimmed: rgb(0x3e515b),
    },
    code: None,
    name: "dark-daltonized",
    ..DARK
};

const LIGHT_DALTONIZED: Palette = Palette {
    submitted: rgb(0xdcdcdc),
    opened: rgb(0xe8e8e8),
    success: rgb(0x006699),
    suggestion: rgb(0x3366ff),
    session: [
        rgb(0xcc0000),
        rgb(0x0066cc),
        rgb(0x00cc00),
        rgb(0xffcc00),
        rgb(0x800080),
        rgb(0xff8000),
        rgb(0xff66b2),
        rgb(0x00b2b2),
    ],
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
        removed_dimmed: rgb(0xffe9e9),
        added_dimmed: rgb(0xd1e7fd),
    },
    name: "light-daltonized",
    ..LIGHT
};

const DARK_ANSI: Palette = Palette {
    mark: fg(Color::Indexed(9)),
    secondary: dim(Color::Indexed(7)),
    subtle: fg(Color::Indexed(7)),
    text: Color::Indexed(15),
    submitted: Color::Indexed(8),
    opened: Color::Indexed(0),
    success: Color::Indexed(10),
    custom_error: None,
    shell_border: None,
    shell_background: None,
    suggestion: Color::Indexed(12),
    border: Color::Indexed(7),
    session: indexed([9, 12, 10, 11, 13, 9, 13, 14]),
    gutter: dim(Color::Indexed(7)),
    content: fg(Color::Indexed(7)),
    code: None,
    name: "dark-ansi",
    edit: edit::Overrides::NONE,
    preview: ansi(7, fg(Color::Indexed(7))),
    diff: ANSI_DIFF,
};

const LIGHT_ANSI: Palette = Palette {
    mark: fg(Color::Indexed(9)),
    secondary: fg(Color::Indexed(8)),
    subtle: fg(Color::Indexed(8)),
    text: Color::Indexed(0),
    submitted: Color::Indexed(7),
    opened: Color::Indexed(15),
    success: Color::Indexed(2),
    custom_error: None,
    shell_border: None,
    shell_background: None,
    suggestion: Color::Indexed(4),
    border: Color::Indexed(7),
    session: indexed([1, 4, 2, 3, 5, 9, 13, 6]),
    gutter: dim(Color::Indexed(0)),
    content: fg(Color::Indexed(0)),
    code: None,
    name: "light-ansi",
    edit: edit::Overrides::NONE,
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
    removed_dimmed: Color::Indexed(1),
    added_dimmed: Color::Indexed(2),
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
    /// What stands in the place of the custom themes in safe mode, which reads none and offers no
    /// new one (fixtures/settings/safe-mode-120x40.json, theme).
    safe: Option<String>,
}

/// Why the picker lists no custom theme in the safe mode `by` turned on, with the theme `setting`.
fn no_custom_themes(by: By, setting: &str) -> String {
    let mut text = format!(
        "Custom themes are disabled in safe mode — {} to create or edit them.",
        by.way_out()
    );
    if let Some(slug) = setting.strip_prefix("custom:") {
        text += &format!(
            " Your saved theme \"{slug}\" is a custom theme; selecting a preset here replaces it"
        );
    }
    text
}

impl Picker {
    pub(super) fn on_list(&self) -> bool {
        self.screen == Screen::List
    }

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
            safe: safe_mode::by().map(|by| no_custom_themes(by, setting)),
        }
    }

    /// The rows of the list: the built-in themes, the custom themes and 'New custom theme…'.
    fn count(&self) -> usize {
        THEMES.len() + self.customs.len() + usize::from(self.safe.is_none())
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

    pub fn focus_on(&mut self, option: usize) {
        self.highlight = option;
        self.moved = true;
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
        self.rows_in(width, palette, syntax, &mut Options::default())
    }

    /// [`Self::rows`], and in `options` the cells of the list's rows
    /// (fixtures/terminal/dialog-option-clicks-120x40.json, the theme cases).
    pub fn rows_in(
        &self,
        width: usize,
        palette: Option<&Palette>,
        syntax: &Syntax,
        options: &mut Options,
    ) -> (Vec<String>, Vec<Span>) {
        if self.on_list() {
            return self.list_rows(width, palette, syntax, options);
        }
        let (rows, spans, _) = self.drawn(width, palette, syntax);
        (rows, spans)
    }

    fn drawn(&self, width: usize, palette: Option<&Palette>, syntax: &Syntax) -> editor::Drawn {
        match &self.screen {
            Screen::List => {
                let options = &mut Options::default();
                let (rows, spans) = self.list_rows(width, palette, syntax, options);
                (rows, spans, None)
            }
            Screen::Name(text) => {
                editor::name_rows(width, text, self.base, &self.folder, &self.customs, palette)
            }
            Screen::Editor(editor) => editor.rows(width, palette),
        }
    }

    fn labels(&self) -> impl Iterator<Item = (&str, bool)> {
        THEMES.iter().map(|(_, label)| (*label, false)).chain(
            self.customs
                .iter()
                .map(|custom| (custom.name.as_str(), true)),
        )
    }

    fn list_rows(
        &self,
        width: usize,
        palette: Option<&Palette>,
        syntax: &Syntax,
        options: &mut Options,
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
        if let Some(safe) = &self.safe {
            for row in wrap::words(safe, width.saturating_sub(4).max(1)) {
                rows.push(format!("  {row}"));
                if let Some(palette) = palette {
                    spans.push(text(&rows, rows.len() - 1, 2, palette.secondary));
                }
            }
            rows.push(String::new());
        }
        let labels = self
            .labels()
            .chain(std::iter::once(("New custom theme…", false)))
            .take(self.count());
        for (index, (label, custom)) in labels.enumerate() {
            let highlighted = index == self.highlight;
            let checked = self.current == Some(index);
            let note = if custom { "   custom" } else { "" };
            let drawn = format!(
                "  {} {} {label}{note}",
                if highlighted { '❯' } else { ' ' },
                if checked { '✔' } else { ' ' }
            );
            options.draw(&mut rows, drawn, width, 2, index);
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
        let syntax_line = format!("   {}", syntax.hint(palette));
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
        let last = rows.len() - 1;
        #[cfg(test)]
        super::option_clicks::row_below(&mut rows);
        let Some(palette) = palette else {
            return (rows, Vec::new());
        };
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

    /// The intro has no editor callback (chunk-k4y2synw.js, bUt). Stop at the last
    /// saved theme and ignore edit and cancel. Onboarding handles Ctrl+C itself.
    pub fn first_run_key(&mut self, key: Key) -> Option<Decision> {
        match key {
            Key::Down if self.value(self.highlight + 1).is_none() => None,
            Key::Up | Key::Down | Key::Enter | Key::CtrlT => self.list_key(key),
            _ => None,
        }
    }

    /// The first launch lists saved themes one column further left than /theme,
    /// below the welcome rows (first-run-120x40.json and first-run-80x24.json).
    pub fn first_run_rows(&self, width: usize, theme: &Theme) -> Vec<Line<'static>> {
        let colours = theme.colours(self.previewed());
        let palette = colours.panel_palette();
        let mut rows = vec![
            " Let's get started.".to_owned(),
            String::new(),
            " Choose the text style that looks best with your terminal".to_owned(),
            " To change this later, run /theme".to_owned(),
            String::new(),
        ];
        for (index, (label, custom)) in self.labels().enumerate() {
            let note = if custom { "   custom" } else { "" };
            rows.push(format!(
                " {} {} {label}{note}",
                if index == self.highlight { '❯' } else { ' ' },
                if self.current == Some(index) {
                    '✔'
                } else {
                    ' '
                }
            ));
        }
        let indexed = Palette {
            preview: FIRST_RUN_INDEXED,
            ..DARK
        };
        let palette = palette.unwrap_or(&indexed);
        let rule = format!(" {}", "╌".repeat(width.saturating_sub(2)));
        rows.extend([String::new(), rule.clone()]);
        let mut rows: Vec<_> = rows.into_iter().map(Line::raw).collect();
        for mut segments in preview_rows(width, !theme.syntax.off()) {
            segments[0].0.pop(); // One column less indentation than /theme.
            let spans = segments.into_iter().map(|(part, role)| {
                let mut style = role.style(palette).unwrap_or_default();
                if colours.level == Level::Palette256
                    || (colours.level == Level::None && theme.syntax.off())
                {
                    style.fg = style.fg.map(palette_256);
                    style.bg = style.bg.map(palette_256);
                }
                ratatui::text::Span::styled(part, style)
            });
            rows.push(Line::from(spans.collect::<Vec<_>>()));
        }
        rows.extend([
            Line::raw(rule),
            Line::raw(format!("  {}", theme.syntax.hint(Some(palette)))),
        ]);
        rows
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
    /// The rows of a submitted command whose background ends at the cell given, exclusive.
    Command(usize),
    /// The rows of a submitted line's result.
    Result,
    /// A reply's first row, with the index of its cells' marks.
    Reply(usize),
    /// A reply's other rows, with the index of their cells' marks.
    Prose(usize),
    /// The first row of a successful call.
    SuccessfulCall,
    /// Other tool call rows and their results, and the completion row.
    Calls,
    /// A grouped entry, by transcript index, collapsed or opened by a click.
    Group(usize),
    HoveredGroup,
    LeftGroup,
    FoldedResult(usize),
    OpenedFile,
    ShellInput,
    ShellMore(usize),
    /// The rows of a compaction's summary under its label.
    Summary,
    /// A row of a message another Session sent.
    Received,
    /// Its sender's row in the detailed transcript.
    Sender,
    HoveredResult,
    /// Click target, if any, and whether the error is on an opened background.
    Failed(Option<usize>, bool),
    HoveredFailure,
    OpenedEdit(usize),
    Opened(usize),
    Jump(usize, usize, bool),
    /// A possible diff row, by transcript entry and offset, before clipping the frame.
    CallResult(usize, usize),
    /// A row of an Edit result's diff, with the index of its cells' marks.
    Edit(usize),
    /// One of the composer's rules.
    Rule,
    /// The notice on the right above the composer, and the way out of safe mode.
    Notice,
    /// What safe mode turned off (fixtures/settings/safe-mode-120x40.json, start).
    Warning,
    /// The footer's row.
    Footer,
}

/// The cells of the header's mark, with the space after it.
const MARK: usize = 11;

impl Palette {
    fn token(&self, name: &str) -> Option<Color> {
        custom::colour(custom::preset(self.name, custom::token(name)?))
    }
    fn error(&self) -> Option<Color> {
        self.custom_error.or_else(|| self.token("error"))
    }
    /// The colour of the composer's rules under the Session colour `name`, the theme's own for
    /// none or `default`.
    fn rule(&self, name: Option<&str>) -> Color {
        name.and_then(|name| SESSION_COLOURS.iter().position(|known| *known == name))
            .map_or(self.border, |at| self.session[at])
    }
}

/// Paints the rows of `area` by their `roles` and the reply cells' `marks` in `colours`: the
/// palette's colours with colours, in the 256-colour palette at that level, and the rows of Edit
/// results in the styles their marks give ([`edit_marks`]). The composer's rules take the Session
/// colour `bar`.
pub(super) fn paint(
    buf: &mut Buffer,
    area: Rect,
    roles: &[Role],
    marks: &[Vec<Marked>],
    colours: Colours,
    bar: Option<&str>,
) {
    paint_hidden(buf, area, roles, marks);
    let Some(palette) = colours.palette else {
        return;
    };
    if colours.level != Level::None {
        paint_roles(buf, area, roles, marks, &palette, bar);
    }
    paint_edits(buf, area, roles, marks);
    // Include panel swatches in the final conversion.
    if colours.level == Level::Palette256 {
        for cell in &mut buf.content {
            cell.fg = palette_256(cell.fg);
            cell.bg = palette_256(cell.bg);
        }
    }
}

/// `color` in the 256-colour palette, as the comparator's colour library converts a true colour
/// (chunk-gsedmfsp.js, `y`): a grey to black, white or one of the 24 greys, any other colour to
/// the 6x6x6 cube. Other colours stay.
pub(super) fn palette_256(color: Color) -> Color {
    let Color::Rgb(r, g, b) = color else {
        return color;
    };
    let index = if r == g && g == b {
        match r {
            0..8 => 16,
            249.. => 231,
            _ => 232 + ((f64::from(r) - 8.0) / 247.0 * 24.0).round() as u8,
        }
    } else {
        let step = |c: u8| (f64::from(c) / 255.0 * 5.0).round() as u8;
        16 + 36 * step(r) + 6 * step(g) + step(b)
    };
    Color::Indexed(index)
}

/// The marks of the Edit results among a transcript entry's `rows` on a screen `width` cells
/// wide, row by row: each cell of a diff row in the style its line, marker, gutter or changed word
/// takes in `colours`, with syntax highlighting on unless `plain` ([`edit::runs`]). Rows of no
/// Edit result have none.
pub(super) fn edit_marks(
    rows: &[String],
    colours: Colours,
    plain: bool,
    width: usize,
) -> Vec<Vec<Marked>> {
    let Some(palette) = colours.palette else {
        return vec![Vec::new(); rows.len()];
    };
    let diff = &palette.diff;
    let theme = edit::Theme {
        name: palette.name,
        overrides: palette.edit,
        plain: edit::Plain {
            text: palette.text,
            inactive: palette.subtle,
            added: diff.added,
            removed: diff.removed,
            added_word: diff.added_word,
            removed_word: diff.removed_word,
            added_dimmed: diff.added_dimmed,
            removed_dimmed: diff.removed_dimmed,
        },
    };
    edit::runs(rows, &theme, colours.level, !plain, width)
        .into_iter()
        .map(|runs| {
            runs.into_iter()
                .map(|(from, to, style)| (from, to, Mark::Edit(style)))
                .collect()
        })
        .collect()
}

/// Paints the rows of Edit results by their marks.
fn paint_edits(buf: &mut Buffer, area: Rect, roles: &[Role], marks: &[Vec<Marked>]) {
    for (y, role) in roles.iter().enumerate() {
        let (Role::Edit(index) | Role::OpenedEdit(index), Ok(row)) = (role, u16::try_from(y))
        else {
            continue;
        };
        if row >= area.height {
            break;
        }
        for &(from, to, ref mark) in marks.get(*index).into_iter().flatten() {
            let &Mark::Edit(style) = mark else { continue };
            for x in from..to.min(usize::from(area.width)) {
                if let Ok(x) = u16::try_from(x) {
                    buf[(area.x + x, area.y + row)].set_style(style);
                }
            }
        }
    }
}

/// Paints the rows of `area` by their `roles` and the reply cells' `marks` in `palette`'s
/// colours.
/// A reply's hidden-character markers in inverse video, with or without colours
/// (fixtures/terminal/hidden-characters-120x40.json, case 1).
fn paint_hidden(buf: &mut Buffer, area: Rect, roles: &[Role], marks: &[Vec<Marked>]) {
    for (y, role) in roles.iter().enumerate() {
        let (Role::Reply(index) | Role::Prose(index), Ok(row)) = (role, u16::try_from(y)) else {
            continue;
        };
        if row >= area.height {
            break;
        }
        for &(from, to, ref mark) in marks.get(*index).into_iter().flatten() {
            if *mark != Mark::Hidden {
                continue;
            }
            for x in from..to.min(usize::from(area.width)) {
                if let Ok(x) = u16::try_from(x) {
                    buf[(area.x + x, area.y + row)]
                        .set_style(Style::new().add_modifier(Modifier::REVERSED));
                }
            }
        }
    }
}

#[expect(
    clippy::cognitive_complexity,
    reason = "Colours the frame row by row, with an arm for each role a row can have."
)]
fn paint_roles(
    buf: &mut Buffer,
    area: Rect,
    roles: &[Role],
    marks: &[Vec<Marked>],
    palette: &Palette,
    bar: Option<&str>,
) {
    let error = palette.error();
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
        if !matches!(
            role,
            Role::Calls
                | Role::FoldedResult(_)
                | Role::HoveredResult
                | Role::Opened(_)
                | Role::OpenedFile
        ) {
            written = false;
        }
        match role {
            Role::Plain => {}
            Role::Jump(start, end, hovered) => {
                let bg = if *hovered {
                    palette.opened
                } else {
                    palette.submitted
                };
                set(*start, *end, fg(palette.text).bg(bg));
            }
            Role::Group(_) | Role::HoveredGroup | Role::LeftGroup => {
                // result-clicks-120x40.json, colour close: the counts are bold.
                if *role != Role::HoveredGroup {
                    let to = if *role == Role::LeftGroup {
                        end + 1
                    } else {
                        cells.len()
                    };
                    set(2, to, palette.secondary);
                }
                let failed = text
                    .trim_end()
                    .strip_suffix(" failed")
                    .and_then(|s| s.rsplit_once(" · "));
                let count_end = if let Some((before, _)) = failed {
                    let at = before.chars().count() + 3;
                    if let Some(colour) = error {
                        set(at, end, fg(colour));
                    }
                    at
                } else {
                    end
                };
                for (x, cell) in cells.iter().enumerate().take(count_end) {
                    if cell.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                        set(x, x + 1, Style::new().add_modifier(Modifier::BOLD));
                    }
                }
            }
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
            Role::ShellInput => {
                let bg = palette
                    .shell_background
                    .or_else(|| palette.token("bashMessageBackgroundColor"))
                    .unwrap_or(palette.submitted);
                set(0, cells.len(), fg(palette.text).bg(bg));
                if text.starts_with("! ") {
                    if let Some(border) =
                        palette.shell_border.or_else(|| palette.token("bashBorder"))
                    {
                        set(0, 2, fg(border));
                    }
                }
            }
            Role::ShellMore(_) => set(5, end, DIM),
            Role::Summary => {
                if text.starts_with("● ") {
                    set(0, 1, fg(palette.text));
                    set(2, end, Style::new().add_modifier(Modifier::BOLD));
                } else if text.starts_with("  ⎿") {
                    set(0, 5, palette.secondary);
                }
            }
            Role::Received => set(0, end, DIM),
            Role::Sender => set(0, end, fg(palette.rule(Some("cyan")))),
            Role::Submitted | Role::Command(_) => {
                let width = match role {
                    Role::Command(end) => (*end).min(cells.len()),
                    _ => cells.len(),
                };
                if text.starts_with(&format!("{} ", super::glyphs::glyphs().pointer)) {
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
            Role::Reply(index) | Role::Prose(index) => {
                if let Role::Reply(_) = role {
                    set(0, 1, fg(palette.text));
                }
                for &(from, to, ref mark) in marks.get(*index).into_iter().flatten() {
                    match (mark, palette.code) {
                        (Mark::Code, Some(code)) => set(from, to, fg(code)),
                        (Mark::Code, None) => {}
                        (Mark::Language, _) => set(from, to, DIM),
                        (Mark::Syntax(style), _) => set(from, to, *style),
                        (Mark::Bold, _) => {
                            set(from, to, Style::new().add_modifier(Modifier::BOLD));
                        }
                        (Mark::Link(_), _) => set(from, to, fg(Color::Indexed(12))),
                        (Mark::Struck, _) => {
                            set(from, to, Style::new().add_modifier(Modifier::CROSSED_OUT));
                        }
                        // Drawn in every colour level, by [`paint_hidden`].
                        (Mark::Hidden, _) => {}
                        (Mark::Edit(_), _) => {}
                    }
                }
            }
            Role::SuccessfulCall
            | Role::Calls
            | Role::CallResult(..)
            | Role::OpenedFile
            | Role::Opened(_)
            | Role::FoldedResult(_)
            | Role::HoveredResult => {
                if matches!(role, Role::Opened(_) | Role::OpenedFile) {
                    set(0, cells.len(), Style::new().bg(palette.opened));
                }
                if let Some(name) = call_name(&text) {
                    set(2, 2 + name, Style::new().add_modifier(Modifier::BOLD));
                    if matches!(role, Role::Opened(_) | Role::OpenedFile) {
                        set(0, 2, fg(palette.success));
                    } else if *role == Role::SuccessfulCall {
                        set(0, 1, fg(palette.success));
                    }
                } else if let Some(rest) = text.strip_prefix("  ⎿ \u{a0}") {
                    if *role != Role::HoveredResult {
                        set(0, 5, palette.secondary);
                    }
                    written = false;
                    if matches!(role, Role::Opened(_) | Role::OpenedFile) {
                        if let Some(count) = rest
                            .strip_prefix("Read ")
                            .and_then(|r| r.split_whitespace().next())
                            .filter(|n| n.bytes().all(|c| c.is_ascii_digit()))
                        {
                            set(
                                10,
                                10 + count.len(),
                                Style::new().add_modifier(Modifier::BOLD),
                            );
                        }
                    }
                    if let Some((count, file)) = wrote(rest.trim_end()) {
                        let bold = Style::new().add_modifier(Modifier::BOLD);
                        let count_at = 5 + "Wrote ".len();
                        set(count_at, count_at + count, bold);
                        set(end - file, end, bold);
                        written = true;
                    }
                } else if matches!(role, Role::FoldedResult(_) | Role::HoveredResult)
                    && text.starts_with("     … +")
                {
                    if *role != Role::HoveredResult {
                        set(5, end + 1, palette.secondary);
                    }
                } else if written || *role == Role::OpenedFile {
                    if let Some(digits) = content_row(&text) {
                        if matches!(
                            role,
                            Role::FoldedResult(_)
                                | Role::HoveredResult
                                | Role::Opened(_)
                                | Role::OpenedFile
                        ) {
                            if matches!(role, Role::Opened(_) | Role::OpenedFile) {
                                if let Some(colour) = palette.preview.added.fg {
                                    set(5, cells.len(), fg(colour));
                                }
                            }
                            set(5, digits.1 + 1, palette.gutter);
                        } else {
                            set(digits.0 - 1, digits.1 + 1, palette.gutter);
                        }
                        set(digits.1 + 1, end, palette.content);
                    } else {
                        written = false;
                    }
                } else if text.starts_with("✻ ") && text.contains(" · done ") {
                    set(0, end, palette.secondary);
                }
            }
            Role::OpenedEdit(_) => set(0, cells.len(), Style::new().bg(palette.opened)),
            Role::Failed(..) | Role::HoveredFailure => {
                let opened = matches!(role, Role::Failed(_, true));
                if opened {
                    set(0, cells.len(), Style::new().bg(palette.opened));
                }
                if let Some(name) = call_name(&text) {
                    set(2, 2 + name, Style::new().add_modifier(Modifier::BOLD));
                    if let Some(error) = error {
                        set(0, if opened { 2 } else { 1 }, fg(error));
                    }
                } else {
                    if *role != Role::HoveredFailure && text.starts_with("  ⎿ ") {
                        set(0, 5, palette.secondary);
                    }
                    if let Some(error) = error {
                        set(5, cells.len(), fg(error));
                    }
                }
            }
            Role::Edit(_) => {}
            Role::Rule => {
                for (x, cell) in cells.iter().enumerate() {
                    if cell == "─" {
                        set(x, x + 1, fg(palette.rule(bar)));
                    }
                }
            }
            Role::Warning => {
                if let Some(colour) = palette.token("warning") {
                    set(0, end, fg(colour));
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
            // JavaScript's Number removes U+FEFF at the ends and does not read U+0085.
            (Some("0;\u{feff}15"), true),
            (Some("0;15\u{85}"), false),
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

    /// fixtures/terminal/prompt-bar-colour-120x40.json, barByTheme: the rules' colour at the
    /// start and after each /color, under each built-in theme.
    #[test]
    fn session_colours_are_the_recorded_ones_in_every_theme() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/prompt-bar-colour-120x40.json"
        ))
        .unwrap();
        let attribute = |colour: Color| match colour {
            Color::Rgb(r, g, b) => format!("fg=#{r:02x}{g:02x}{b:02x}"),
            Color::Indexed(index) => format!("fg={index}"),
            other => panic!("{other:?}"),
        };
        let serde_json::Value::Object(themes) = &fixture["barByTheme"] else {
            panic!("barByTheme")
        };
        assert_eq!(themes.len(), 6);
        for (theme, recorded) in themes {
            let palette = palette(theme, None);
            assert_eq!(
                attribute(palette.rule(None)),
                recorded["start"],
                "{theme}: start"
            );
            for name in SESSION_COLOURS.iter().chain(&["default"]) {
                assert_eq!(
                    attribute(palette.rule(Some(name))),
                    recorded[*name],
                    "{theme}: {name}"
                );
            }
        }
    }

    fn theme(setting: &str, customs: Vec<Custom>) -> Theme {
        Theme {
            setting: Some(setting.to_owned()),
            customs,
            ..Theme::default()
        }
    }

    fn custom_at(level: Level) -> Theme {
        let mut mine = Custom::new("Mine", "dark", &[]);
        for token in [
            "promptBorder",
            "autoAccept",
            "permission",
            "diffAdded",
            "red_FOR_SUBAGENTS_ONLY",
        ] {
            mine.set(custom::token(token).unwrap(), "#ff0000".into());
        }
        mine.set(custom::token("diffRemoved").unwrap(), "#0000ff".into());
        Theme {
            level,
            ..theme("custom:mine", vec![mine])
        }
    }

    /// colour-levels-120x40.json launch g-none (WT_SESSION unset): the '>' of a submitted line
    /// takes the colours of '❯', fg #999999 on #373737 in its two cells.
    #[test]
    fn a_fallback_echo_row_takes_the_colours_of_the_unicode_one() {
        let theme = Theme {
            level: Level::TrueColour,
            ..theme("dark", Vec::new())
        };
        let echo = |line: &str| {
            let area = Rect::new(0, 0, 20, 1);
            let mut buf = Buffer::empty(area);
            buf.set_string(0, 0, line, Style::new());
            paint(
                &mut buf,
                area,
                &[Role::Submitted],
                &[],
                theme.colours(None),
                None,
            );
            (0..20).map(|x| buf[(x, 0)].style()).collect::<Vec<_>>()
        };
        let unicode = echo("❯ Show the styles.");
        let fallback = super::super::glyphs::with_fallback(|| echo("> Show the styles."));
        assert_eq!(fallback, unicode);
        assert_eq!(fallback[0].fg, Some(rgb(0x999999)));
        assert_eq!(fallback[0].bg, Some(rgb(0x373737)));
    }

    fn paint_custom(level: Level) -> Buffer {
        let theme = custom_at(level);
        let area = Rect::new(0, 0, 40, 5);
        let mut buf = Buffer::empty(area);
        let rows = [
            "─",
            "● code",
            "  ⎿ \u{a0}Added 1 line",
            "      1 -old",
            "      1 +new",
        ]
        .map(String::from);
        for (y, line) in rows.iter().enumerate() {
            buf.set_string(0, y as u16, line, Style::new());
        }
        // The call's rows marked as the frame marks an Edit result's.
        let colours = theme.colours(None);
        let mut marks = edit_marks(&rows, colours, false, 40);
        marks[1] = vec![(2, 6, Mark::Code)];
        let roles = [
            Role::Rule,
            Role::Reply(1),
            Role::Calls,
            Role::Edit(3),
            Role::Edit(4),
        ];
        paint(&mut buf, area, &roles, &marks, colours, None);
        buf
    }

    #[test]
    fn hidden_markers_are_inverse_without_colours() {
        let area = Rect::new(0, 0, 30, 2);
        let mut buf = Buffer::empty(area);
        buf.set_string(0, 0, "● Mint<U+200B>Bee", Style::new());
        buf.set_string(0, 1, "<U+200B>", Style::new());
        paint(
            &mut buf,
            area,
            &[Role::Reply(0), Role::Plain],
            &[vec![(6, 14, Mark::Hidden)]],
            Colours::default(),
            None,
        );
        let inverse: Vec<(u16, u16)> = (0..2)
            .flat_map(|y| (0..30).map(move |x| (x, y)))
            .filter(|&(x, y)| buf[(x, y)].modifier.contains(Modifier::REVERSED))
            .collect();
        assert_eq!(inverse, (6..14).map(|x| (x, 0)).collect::<Vec<_>>());
    }

    #[test]
    fn custom_frame_uses_the_terminal_colour_level() {
        for (level, expected) in [
            (Level::TrueColour, rgb(0xff0000)),
            (Level::Palette256, Color::Indexed(196)),
            (Level::None, Color::Reset),
        ] {
            assert_eq!(paint_custom(level)[(0, 0)].fg, expected, "{level:?}");
        }
    }

    #[test]
    fn custom_inline_code_uses_permission_at_each_level() {
        for (level, expected) in [
            (Level::TrueColour, rgb(0xff0000)),
            (Level::Palette256, Color::Indexed(196)),
            (Level::None, Color::Reset),
        ] {
            assert_eq!(paint_custom(level)[(2, 1)].fg, expected, "{level:?}");
        }
    }

    #[test]
    fn custom_diff_overrides_cover_markers_and_lines_at_each_level() {
        for (level, red, blue) in [
            (Level::TrueColour, rgb(0xff0000), rgb(0x0000ff)),
            (Level::Palette256, Color::Indexed(196), Color::Indexed(21)),
            (Level::None, Color::Indexed(196), Color::Indexed(21)),
        ] {
            let buf = paint_custom(level);
            for x in [8, 9, 32] {
                assert_eq!(buf[(x, 3)].bg, blue, "{level:?}");
                assert_eq!(buf[(x, 4)].bg, red, "{level:?}");
            }
        }
    }

    #[test]
    fn custom_no_colour_keeps_only_indexed_transcript_diffs() {
        let buf = paint_custom(Level::None);
        for y in 0..5 {
            for x in 0..40 {
                let expected = match (y, x) {
                    (3, 5..=8) => (Color::Indexed(167), Color::Indexed(21)),
                    (3, 9..=32) => (Color::Indexed(231), Color::Indexed(21)),
                    (4, 5..=8) => (Color::Indexed(77), Color::Indexed(196)),
                    (4, 9..=32) => (Color::Indexed(231), Color::Indexed(196)),
                    _ => (Color::Reset, Color::Reset),
                };
                let cell = &buf[(x, y)];
                assert_eq!((cell.fg, cell.bg), expected, "({x}, {y})");
            }
        }
    }

    /// fixtures/terminal/prompt-bar-colour-120x40.json, colors, red, row 6: the line's 12 cells
    /// and one more take the submitted background, the rest of the row none; a prompt's row
    /// is filled to the right edge.
    #[test]
    fn a_command_row_ends_its_background_at_its_cell() {
        let area = Rect::new(0, 0, 20, 2);
        let mut buf = Buffer::empty(area);
        buf.set_string(0, 0, "❯ /color red", Style::new());
        buf.set_string(0, 1, "❯ Say it.", Style::new());
        let colours = Theme {
            level: Level::TrueColour,
            ..theme("dark", Vec::new())
        }
        .colours(None);
        paint(
            &mut buf,
            area,
            &[Role::Command(13), Role::Submitted],
            &[],
            colours,
            None,
        );
        let grey = rgb(0x373737);
        for x in 0..20 {
            let command = if x < 13 { grey } else { Color::Reset };
            assert_eq!(buf[(x, 0)].bg, command, "command ({x})");
            assert_eq!(buf[(x, 1)].bg, grey, "prompt ({x})");
        }
    }

    #[test]
    fn custom_session_colour_uses_the_named_override() {
        let area = Rect::new(0, 0, 1, 1);
        let mut buf = Buffer::empty(area);
        buf.set_string(0, 0, "─", Style::new());
        paint(
            &mut buf,
            area,
            &[Role::Rule],
            &[],
            custom_at(Level::Palette256).colours(None),
            Some("red"),
        );
        assert_eq!(buf[(0, 0)].fg, Color::Indexed(196));
    }

    #[test]
    fn custom_picker_backgrounds_and_editor_swatches_follow_the_level() {
        for (level, expected) in [
            (Level::TrueColour, rgb(0xff0000)),
            (Level::Palette256, Color::Indexed(196)),
            (Level::None, Color::Reset),
        ] {
            let theme = custom_at(level);
            let mut picker = Picker::new(&theme, String::new());
            for editor in [false, true] {
                if editor {
                    picker.key(Key::CtrlE);
                }
                let colours = theme.colours(picker.previewed());
                let (rows, spans) = picker.rows(120, colours.panel_palette(), theme.syntax());
                let area = Rect::new(0, 0, 120, rows.len() as u16);
                let mut buf = Buffer::empty(area);
                for (y, from, to, style) in spans {
                    for x in from..to {
                        buf[(x as u16, y as u16)].set_style(style);
                    }
                }
                paint(&mut buf, area, &[], &[], colours, None);
                if editor {
                    let y = rows
                        .iter()
                        .position(|row| row.contains("autoAccept "))
                        .unwrap();
                    assert_eq!(buf[(4, y as u16)].fg, expected, "{level:?}");
                } else {
                    let y = rows
                        .iter()
                        .position(|row| row.contains("+  console"))
                        .unwrap();
                    assert_eq!(buf[(90, y as u16)].bg, expected, "{level:?}");
                }
                if level == Level::Palette256 {
                    assert!(buf.content.iter().all(|cell| [cell.fg, cell.bg]
                        .iter()
                        .all(|c| !matches!(c, Color::Rgb(..)))));
                }
            }
            assert_eq!(
                theme.customs()[0].current(custom::token("autoAccept").unwrap()),
                "#ff0000"
            );
        }
    }

    #[test]
    fn first_run_preview_converts_custom_backgrounds_at_the_terminal_level() {
        for (level, expected) in [
            (Level::TrueColour, rgb(0xff0000)),
            (Level::Palette256, Color::Indexed(196)),
            (Level::None, Color::Indexed(22)),
        ] {
            let theme = custom_at(level);
            let picker = Picker::new(&theme, String::new());
            let rows = picker.first_run_rows(120, &theme);
            let added = &rows[rows.len() - 4];
            assert!(
                added
                    .spans
                    .iter()
                    .any(|span| span.style.bg == Some(expected)),
                "{level:?}"
            );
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

    /// The level of each launch of fixtures/terminal/colour-levels-120x40.json, from its
    /// variables, the harness's `NO_COLOR=1` and `WT_SESSION` included unless removed.
    #[test]
    fn the_colour_level_follows_the_recorded_variables() {
        let base = [("NO_COLOR", "1"), ("WT_SESSION", "x")];
        for (set, unset, level, struck_through) in [
            (vec![], vec![], Level::None, false),
            (vec![], vec!["NO_COLOR"], Level::TrueColour, true),
            (vec![("FORCE_COLOR", "0")], vec![], Level::None, false),
            (vec![("FORCE_COLOR", "false")], vec![], Level::None, false),
            (vec![("FORCE_COLOR", "1")], vec![], Level::TrueColour, true),
            (vec![("FORCE_COLOR", "2")], vec![], Level::TrueColour, true),
            (vec![("FORCE_COLOR", "3")], vec![], Level::TrueColour, true),
            (
                vec![("FORCE_COLOR", "true")],
                vec![],
                Level::TrueColour,
                true,
            ),
            (vec![("FORCE_COLOR", "")], vec![], Level::TrueColour, true),
            (
                vec![("COLORTERM", "truecolor")],
                vec!["NO_COLOR"],
                Level::TrueColour,
                true,
            ),
            (
                vec![("TERM", "xterm-kitty")],
                vec!["NO_COLOR"],
                Level::TrueColour,
                true,
            ),
            (
                vec![("TERM_PROGRAM", "vscode")],
                vec!["NO_COLOR"],
                Level::Palette256,
                true,
            ),
            (
                vec![("FORCE_COLOR", "2"), ("TERM_PROGRAM", "vscode")],
                vec!["NO_COLOR"],
                Level::Palette256,
                true,
            ),
            (
                vec![("TMUX", "/tmp/t,1,0")],
                vec!["NO_COLOR"],
                Level::Palette256,
                true,
            ),
            (
                vec![("FORCE_COLOR", "3"), ("STY", "1.pts")],
                vec!["NO_COLOR"],
                Level::Palette256,
                true,
            ),
            (
                vec![("TMUX", "/tmp/t,1,0"), ("RYUZI_TMUX_TRUECOLOR", "1")],
                vec!["NO_COLOR"],
                Level::TrueColour,
                true,
            ),
            (
                vec![("TMUX", "/tmp/t,1,0"), ("CLAUDE_CODE_TMUX_TRUECOLOR", "1")],
                vec!["NO_COLOR"],
                Level::Palette256,
                true,
            ),
            (
                vec![],
                vec!["NO_COLOR", "WT_SESSION"],
                Level::TrueColour,
                false,
            ),
            (
                vec![("TERM", "linux")],
                vec!["NO_COLOR", "WT_SESSION"],
                Level::TrueColour,
                false,
            ),
            (
                vec![("RYUZI_FORCE_STRIKETHROUGH", "1")],
                vec!["NO_COLOR", "WT_SESSION"],
                Level::TrueColour,
                true,
            ),
            (
                vec![("CLAUDE_CODE_FORCE_STRIKETHROUGH", "1")],
                vec!["NO_COLOR", "WT_SESSION"],
                Level::TrueColour,
                false,
            ),
        ] {
            let var = |name: &str| {
                set.iter()
                    .chain(base.iter().filter(|(base, _)| !unset.contains(base)))
                    .find(|(set, _)| *set == name)
                    .map(|(_, value)| (*value).to_owned())
            };
            let context = format!("{set:?} without {unset:?}");
            assert_eq!(Level::of(var), level, "{context}");
            assert_eq!(struck(level, var), struck_through, "{context}");
        }
    }

    /// The 256-colour indices the recording shows for the dark theme's true colours.
    #[test]
    fn true_colours_take_the_recorded_palette_indices() {
        for (hex, index) in [
            (0xd77757, 174),
            (0x000000, 16),
            (0x999999, 246),
            (0x373737, 237),
            (0xffffff, 231),
            (0x4eba65, 114),
            (0xb1b9f9, 153),
            (0x888888, 244),
        ] {
            assert_eq!(palette_256(rgb(hex)), Color::Indexed(index), "{hex:06x}");
        }
        assert_eq!(palette_256(Color::Indexed(9)), Color::Indexed(9));
        assert_eq!(palette_256(Color::Reset), Color::Reset);
    }

    #[test]
    fn spelling_uses_the_custom_error_colour() {
        let mut mine = Custom::new("Mine", "dark", &[]);
        mine.set(custom::token("error").unwrap(), "#123456".into());
        let theme = Theme {
            level: Level::TrueColour,
            ..theme("custom:mine", vec![mine])
        };
        assert_eq!(theme.colours(None).error(), Some(rgb(0x123456)));
    }

    /// The error colour misspelled words take: the dark theme's under `auto` and the light
    /// theme's (fixtures/terminal/draft-spelling-120x40.json, auto-all and theme-light), none
    /// without colours (nocolor).
    #[test]
    fn the_error_colour_follows_the_theme() {
        let colours = |palette: Palette, level: Level| Colours {
            palette: Some(palette),
            level,
            struck: false,
        };
        assert_eq!(
            colours(DARK, Level::TrueColour).error(),
            Some(rgb(0xff6b80))
        );
        assert_eq!(
            colours(LIGHT, Level::TrueColour).error(),
            Some(rgb(0xab2b3f))
        );
        assert_eq!(
            colours(DARK_ANSI, Level::TrueColour).error(),
            Some(Color::Indexed(9))
        );
        assert_eq!(colours(DARK, Level::None).error(), None);
    }

    /// The attributes of a cell in `style`, as the recordings write them, sorted.
    fn attributes(style: Style) -> Vec<String> {
        let colour = |side: &str, colour: Option<Color>| match colour {
            Some(Color::Rgb(r, g, b)) => Some(format!("{side}=#{r:02x}{g:02x}{b:02x}")),
            Some(Color::Indexed(index)) => Some(format!("{side}={index}")),
            _ => None,
        };
        let mut out: Vec<String> = [colour("fg", style.fg), colour("bg", style.bg)]
            .into_iter()
            .flatten()
            .collect();
        if style.add_modifier.contains(Modifier::DIM) {
            out.push("dim".into());
        }
        if style.add_modifier.contains(Modifier::BOLD) {
            out.push("bold".into());
        }
        out.sort();
        out
    }

    /// Case (f) of custom-themes-and-highlighting-120x40.json: the rows of each Update under
    /// `dark`, `light`, `dark-ansi`, `custom` and `off`, cell by cell, a blank cell by its
    /// background: with highlighting on, context and added code in its syntax colours, removed
    /// lines whole.
    #[test]
    fn edit_results_take_the_styles_case_f_records() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json"
        ))
        .unwrap();
        let code = &fixture["codeHighlighting"];
        let file = &code["customThemeFile"];
        let custom = Custom::read(crate::adapters::output::themes::ThemeFile {
            slug: "my-theme".into(),
            name: file["name"].as_str().map(String::from),
            base: file["base"].as_str().map(String::from),
            overrides: file["overrides"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(token, value)| (token.clone(), value.as_str().unwrap().to_owned()))
                .collect(),
        });
        for variant in code["variants"].as_array().unwrap() {
            let name = variant["variant"].as_str().unwrap();
            let settings = &variant["userSettings"];
            let plain = settings["syntaxHighlightingDisabled"] == true;
            let theme = Theme {
                level: Level::TrueColour,
                ..theme(settings["theme"].as_str().unwrap(), vec![custom.clone()])
            };
            let colours = theme.colours(None);
            let steps = variant["steps"].as_array().unwrap();
            for (edit, step) in code["edits"].as_array().unwrap().iter().zip(&steps[12..]) {
                let context = format!("{name} {}", step["step"].as_str().unwrap());
                let before = edit["before"].as_str().unwrap();
                let after = before.replacen(
                    edit["old_string"].as_str().unwrap(),
                    edit["new_string"].as_str().unwrap(),
                    1,
                );
                let hunk = crate::domain::patch::hunks(before, &after).remove(0);
                let mut rows = vec![format!("● Update({})", edit["file"].as_str().unwrap())];
                rows.push("  ⎿ \u{a0}Added 1 line, removed 1 line".to_owned());
                let lines = edit::edit_base(
                    &hunk,
                    &edit::Theme {
                        name: "dark",
                        overrides: edit::Overrides::NONE,
                        plain: edit::Plain {
                            text: Color::Reset,
                            inactive: Style::new(),
                            added: Color::Reset,
                            removed: Color::Reset,
                            added_word: Color::Reset,
                            removed_word: Color::Reset,
                            added_dimmed: Color::Reset,
                            removed_dimmed: Color::Reset,
                        },
                    },
                    Level::TrueColour,
                    false,
                    true,
                );
                rows.extend(
                    lines
                        .iter()
                        .map(|line| format!("     {}{}{}", line.gutter, line.marker, line.code)),
                );
                let recorded = &step["rows"];
                let first = (0..40)
                    .rev()
                    .find(|at| recorded[at.to_string()].as_str() == Some(rows[1].as_str()))
                    .unwrap_or_else(|| panic!("{context}: the result row"));
                let marks = edit_marks(&rows, colours, plain, 120);
                for (offset, row) in rows[2..].iter().enumerate() {
                    let index = first + 1 + offset;
                    assert_eq!(
                        recorded[index.to_string()].as_str(),
                        Some(row.trim_end()),
                        "{context}: row {index}"
                    );
                    let mut actual = vec![Vec::new(); 120];
                    for &(from, to, ref mark) in &marks[offset + 2] {
                        let &Mark::Edit(style) = mark else { panic!() };
                        for cell in &mut actual[from..to] {
                            *cell = attributes(style);
                        }
                    }
                    let mut expected = vec![Vec::new(); 120];
                    for run in step["styles"].as_array().unwrap() {
                        if run[0].as_u64() != Some(index as u64) {
                            continue;
                        }
                        let (from, to) = (run[1].as_u64().unwrap(), run[2].as_u64().unwrap());
                        for cell in &mut expected[from as usize..to as usize] {
                            let mut attributes: Vec<String> = run[3]
                                .as_str()
                                .unwrap()
                                .split(',')
                                .map(String::from)
                                .collect();
                            attributes.sort();
                            *cell = attributes;
                        }
                    }
                    let text: Vec<char> = row.chars().collect();
                    for (column, (actual, expected)) in
                        actual.iter_mut().zip(&mut expected).enumerate()
                    {
                        let blank = matches!(text.get(column), None | Some(' '));
                        for cell in [&mut *actual, &mut *expected] {
                            cell.retain(|attribute| !(blank && !attribute.starts_with("bg=")));
                        }
                    }
                    assert_eq!(
                        actual, expected,
                        "{context}: styles of row {index}: {row:?}"
                    );
                }
            }
        }
    }
}
