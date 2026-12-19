//! The built-in themes that /theme and the `theme` setting choose, their colours, the theme
//! picker, and the colours of the fullscreen frame's rows under a theme. Every colour is the
//! comparator's, as fixtures/terminal/theme-picker-120x40.json records it with `NO_COLOR` unset;
//! a row it records no colour for is drawn without one.
use std::env;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use super::keys::Key;
use crate::identity::{PRODUCT, VERSION};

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

/// The theme setting of a launch, the terminal's `COLORFGBG`, and whether colours are drawn at
/// all: not under `NO_COLOR`, as every earlier recording ran, which drew none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Theme {
    setting: Option<String>,
    colorfgbg: Option<String>,
    coloured: bool,
}

impl Theme {
    /// The theme `setting` names, in the launch's environment.
    pub fn from_environment(setting: Option<String>) -> Theme {
        Theme {
            setting,
            colorfgbg: env::var("COLORFGBG").ok(),
            coloured: env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()),
        }
    }

    /// The value the picker puts its check mark on.
    pub fn setting(&self) -> &str {
        self.setting.as_deref().unwrap_or(DEFAULT)
    }

    pub fn set(&mut self, value: &str) {
        self.setting = Some(value.to_owned());
    }

    /// The colours of the saved theme, none without colours.
    pub fn palette(&self) -> Option<&'static Palette> {
        self.preview(self.setting())
    }

    /// The colours of the theme `value`, as the picker previews it.
    pub fn preview(&self, value: &str) -> Option<&'static Palette> {
        self.coloured
            .then(|| palette(value, self.colorfgbg.as_deref()))
    }
}

/// The colours of the theme `value`. `auto` is the light theme when COLORFGBG's last field is 7
/// or 9 to 15, and the dark one otherwise, as when it is unset or not such a number
/// (colorfgbg: 15;0, 0;15, 0;7, 0;8, unset and 'x'). A custom theme draws the dark colours until
/// it can be read (light-term-custom).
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
#[derive(Debug, PartialEq, Eq)]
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
    /// The composer's rules under a Session colour, one for each name of [`SESSION_COLOURS`].
    session: [Color; 8],
    /// The line numbers of a written file's rows.
    gutter: Style,
    /// The lines of a written file's rows.
    content: Style,
    preview: Preview,
}

/// The picker's diff preview: its syntax theme's name and the styles of its rows.
#[derive(Debug, PartialEq, Eq)]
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
    session: SESSION_TRUE,
    gutter: DIM,
    content: NONE,
    preview: MONOKAI,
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
    session: SESSION_TRUE,
    gutter: DIM,
    content: NONE,
    preview: GITHUB,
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
    ..DARK
};

const LIGHT_DALTONIZED: Palette = Palette {
    submitted: rgb(0xdcdcdc),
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
    session: indexed([9, 12, 10, 11, 13, 9, 13, 14]),
    gutter: dim(Color::Indexed(7)),
    content: fg(Color::Indexed(7)),
    preview: ansi(7, fg(Color::Indexed(7))),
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
    session: indexed([1, 4, 2, 3, 5, 9, 13, 6]),
    gutter: dim(Color::Indexed(0)),
    content: fg(Color::Indexed(0)),
    preview: ansi(0, fg(Color::Indexed(8))),
};

/// Cells of a panel's row drawn in a style: its row from the panel's first, its first column,
/// its end column (exclusive) and the style.
pub(super) type Span = (usize, usize, usize, Style);

pub(super) enum Decision {
    Cancel,
    Choose(&'static str),
}

/// The picker of /theme: the highlight on the current theme, or on the first row for a theme it
/// does not list, the check mark on the current one. Once the highlight moves, the screen
/// previews the theme it is on; before, the current theme's colours stay, as for a custom theme
/// with the highlight on Auto (light-term-custom). Its last row, 'New custom theme…', and Ctrl+T
/// on its syntax line are ticket 18's, so the highlight stays on the built-in themes.
pub(super) struct Picker {
    current: Option<usize>,
    highlight: usize,
    moved: bool,
}

impl Picker {
    pub fn new(current: &str) -> Picker {
        let current = THEMES.iter().position(|(value, _)| *value == current);
        Picker {
            current,
            highlight: current.unwrap_or(0),
            moved: false,
        }
    }

    /// The theme the highlight is on.
    pub fn highlighted(&self) -> &'static str {
        THEMES[self.highlight].0
    }

    /// The theme the screen previews, once the highlight moved.
    pub fn previewed(&self) -> Option<&'static str> {
        self.moved.then(|| self.highlighted())
    }

    pub fn key(&mut self, key: Key) -> Option<Decision> {
        match key {
            Key::Up if self.highlight > 0 => {
                self.highlight -= 1;
                self.moved = true;
            }
            Key::Down if self.highlight + 1 < THEMES.len() => {
                self.highlight += 1;
                self.moved = true;
            }
            Key::Enter => return Some(Decision::Choose(self.highlighted())),
            Key::Esc | Key::CtrlC => return Some(Decision::Cancel),
            _ => {}
        }
        None
    }

    /// The picker's rows on a screen `width` columns wide, and their styles under `palette`, the
    /// previewed theme's (rows 18 to 39 of each highlight's recording at 120x40).
    pub fn rows(&self, width: usize, palette: Option<&Palette>) -> (Vec<String>, Vec<Span>) {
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
        for (index, (_, label)) in THEMES.iter().enumerate() {
            let highlighted = index == self.highlight;
            let checked = self.current == Some(index);
            rows.push(format!(
                "  {} {} {label}",
                if highlighted { '❯' } else { ' ' },
                if checked { '✔' } else { ' ' }
            ));
            if let Some(palette) = palette {
                let row = rows.len() - 1;
                if highlighted {
                    spans.push((row, 2, 3, fg(palette.suggestion)));
                    spans.push(text(&rows, row, 6, fg(palette.suggestion)));
                }
                if checked {
                    spans.push((row, 4, 5, fg(palette.success)));
                }
            }
        }
        let syntax = palette.map_or(MONOKAI.syntax, |palette| palette.preview.syntax);
        let rule = format!("  {}", "╌".repeat(width.saturating_sub(4)));
        let preview = preview_rows(width);
        rows.extend([
            "      New custom theme…".to_owned(),
            String::new(),
            rule.clone(),
        ]);
        let first = rows.len();
        rows.extend(preview.iter().map(|segments| line(segments)));
        rows.extend([
            rule,
            format!("   Syntax theme: {syntax} (ctrl+t to disable)"),
            String::new(),
            "  ↑/↓ to navigate · Enter to select · Esc to cancel".to_owned(),
        ]);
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
                if let Some(style) = role.style(&palette.preview) {
                    spans.push((first + offset, column, column + cells, style));
                }
                column += cells;
            }
        }
        (rows, spans)
    }
}

/// What a part of a preview row is, for its style.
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
}

impl Part {
    fn style(self, preview: &Preview) -> Option<Style> {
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
        })
    }
}

fn line(segments: &[(String, Part)]) -> String {
    let text: String = segments.iter().map(|(part, _)| part.as_str()).collect();
    text.trim_end().to_owned()
}

/// The preview's four rows: a context line, a removed and an added one whose changed word is
/// marked, and a context line. The changed lines' background fills the row to two cells before
/// its end. The added line greets Ryuzi where the comparator's greets itself (ADR 0001).
fn preview_rows(width: usize) -> [Vec<(String, Part)>; 4] {
    let part = |text: &str, part: Part| (text.to_owned(), part);
    let fill = |segments: &mut Vec<(String, Part)>, part: Part| {
        let used: usize = segments.iter().map(|(text, _)| text.chars().count()).sum();
        let room = width.saturating_sub(2).saturating_sub(used);
        segments.push((" ".repeat(room), part));
    };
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

impl Palette {
    /// The colour of the composer's rules under the Session colour `name`, the theme's own for
    /// none or `default`.
    fn rule(&self, name: Option<&str>) -> Color {
        name.and_then(|name| SESSION_COLOURS.iter().position(|known| *known == name))
            .map_or(self.border, |at| self.session[at])
    }
}

/// Paints the rows of `area` by their `roles` in `palette`'s colours, the composer's rules in the
/// Session colour `bar`.
pub(super) fn paint(
    buf: &mut Buffer,
    area: Rect,
    roles: &[Role],
    palette: &Palette,
    bar: Option<&str>,
) {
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
                        set(x, x + 1, fg(palette.rule(bar)));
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

    #[test]
    fn up_on_the_first_row_keeps_the_custom_theme_until_the_highlight_moves() {
        let mut picker = Picker::new("custom:mine");
        picker.key(Key::Up);
        assert_eq!(picker.previewed(), None);
        picker.key(Key::Down);
        picker.key(Key::Up);
        assert_eq!(picker.previewed(), Some("auto"));
    }

    #[test]
    fn the_highlight_moves_over_the_built_in_themes_and_keeps_the_check_mark() {
        let mut picker = Picker::new("auto");
        picker.key(Key::Up);
        assert_eq!(picker.highlighted(), "auto");
        picker.key(Key::Down);
        let (rows, _) = picker.rows(120, None);
        assert_eq!(rows[4], "    ✔ Auto (match terminal)");
        assert_eq!(rows[5], "  ❯   Dark mode");
        for _ in 0..10 {
            picker.key(Key::Down);
        }
        assert!(matches!(
            picker.key(Key::Enter),
            Some(Decision::Choose("light-ansi"))
        ));
        let custom = Picker::new("custom:mine");
        let (rows, _) = custom.rows(120, None);
        assert_eq!(rows[4], "  ❯   Auto (match terminal)");
        assert!(rows.iter().all(|row| !row.contains('✔')));
    }
}
