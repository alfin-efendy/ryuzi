//! The theme picker's screens for custom themes: the name of a new theme, and the colour editor,
//! its list of tokens and the field of one token's colour
//! (fixtures/terminal/custom-themes-and-highlighting-120x40.json: newCustomTheme,
//! themesFolder.edit, editorPresets and customOverrides).

use ratatui::style::{Modifier, Style};

use super::super::keys::Key;
use super::custom::{self, Custom, TOKENS};
use super::{fg, Palette, Span};

/// The tokens the colour list shows at once; its row of counts follows them.
const SHOWN: usize = 7;

/// What a screen draws: its rows from the upper rule, the styled cells, and the cell of its drawn
/// cursor.
pub(super) type Drawn = (Vec<String>, Vec<Span>, Option<(usize, usize)>);

const BOLD: Style = Style::new().add_modifier(Modifier::BOLD);
const DIM: Style = Style::new().add_modifier(Modifier::DIM);

/// The text of a field and its placeholder from `column`: the text, or the placeholder dim after
/// the cursor's cell; the cursor after the text, or on the placeholder's first cell.
fn field(
    row: usize,
    column: usize,
    text: &str,
    placeholder: &str,
    spans: &mut Vec<Span>,
) -> (String, (usize, usize)) {
    if text.is_empty() {
        let cells = placeholder.chars().count();
        if cells > 1 {
            spans.push((row, column + 1, column + cells, DIM));
        }
        (placeholder.to_owned(), (row, column))
    } else {
        (text.to_owned(), (row, column + text.chars().count()))
    }
}

/// The name step of 'New custom theme…': the name typed, the base and the file it is saved to.
pub(super) fn name_rows(
    width: usize,
    text: &str,
    base: &str,
    folder: &str,
    existing: &[Custom],
    palette: Option<&Palette>,
) -> Drawn {
    let mut spans = Vec::new();
    let (shown, cursor) = field(4, 4, text, "my-theme", &mut spans);
    let file = format!("{}.json", custom::slug(text, existing));
    let saved = format!("  based on {base} · saved to {folder}\\{file}");
    let hints = if text.is_empty() {
        "  Esc to cancel"
    } else {
        "  Enter to continue · Esc to cancel"
    };
    let rows = vec![
        "▔".repeat(width),
        "  New custom theme".to_owned(),
        String::new(),
        "  Name".to_owned(),
        format!("  > {shown}"),
        saved,
        String::new(),
        hints.to_owned(),
    ];
    let Some(palette) = palette else {
        return (rows, Vec::new(), Some(cursor));
    };
    let notes = palette.secondary;
    spans.extend([
        (1, 2, cells(&rows[1]), BOLD),
        (4, 2, 4, notes),
        (5, 2, cells(&rows[5]), notes),
        (7, 2, cells(&rows[7]), notes),
    ]);
    (rows, spans, Some(cursor))
}

fn cells(row: &str) -> usize {
    row.chars().count()
}

/// The colour editor of a custom theme: the tokens that match the filter, the highlighted one's
/// value, and while a token is edited, the field of its colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Editor {
    pub theme: Custom,
    filter: String,
    /// The highlighted token, among those that match the filter.
    selected: usize,
    /// The first match the list shows.
    top: usize,
    /// The text of the colour field, while a token is edited.
    field: Option<String>,
}

/// What a key in the editor asks of the picker.
pub(super) enum Step {
    /// Write the theme's file, as the editor changed it.
    Save,
    /// Close the editor and choose the theme.
    Close,
}

impl Editor {
    pub fn new(theme: Custom) -> Editor {
        Editor {
            theme,
            filter: String::new(),
            selected: 0,
            top: 0,
            field: None,
        }
    }

    /// The tokens whose name holds the filter, ignoring case.
    fn matches(&self) -> Vec<usize> {
        let filter = self.filter.to_lowercase();
        (0..TOKENS.len())
            .filter(|&token| TOKENS[token].to_lowercase().contains(&filter))
            .collect()
    }

    /// The highlighted token.
    fn token(&self) -> Option<usize> {
        self.matches().get(self.selected).copied()
    }

    pub fn key(&mut self, key: Key) -> Option<Step> {
        if let Some(text) = &mut self.field {
            match key {
                Key::Char(c) => text.push(c),
                Key::Backspace => {
                    text.pop();
                }
                Key::Enter => {
                    let value = text.trim().to_owned();
                    let token = self.token()?;
                    custom::colour(&value)?;
                    self.theme.set(token, value);
                    self.field = None;
                    return Some(Step::Save);
                }
                Key::Esc | Key::CtrlC => self.field = None,
                _ => {}
            }
            return None;
        }
        let count = self.matches().len();
        match key {
            Key::Up if self.selected > 0 => {
                self.selected -= 1;
                self.top = self.top.min(self.selected);
            }
            Key::Down if self.selected + 1 < count => {
                self.selected += 1;
                if self.selected >= self.top + SHOWN {
                    self.top = self.selected + 1 - SHOWN;
                }
            }
            Key::Enter => {
                let token = self.token()?;
                self.field = Some(self.theme.current(token).to_owned());
            }
            Key::Tab => {
                let token = self.token()?;
                self.theme.overridden(token)?;
                self.theme.reset(token);
                return Some(Step::Save);
            }
            Key::Char(c) => {
                self.filter.push(c);
                (self.selected, self.top) = (0, 0);
            }
            Key::Backspace => {
                self.filter.pop();
                (self.selected, self.top) = (0, 0);
            }
            Key::Esc | Key::CtrlC => return Some(Step::Close),
            _ => {}
        }
        None
    }

    /// The editor's rows on a screen `width` columns wide, in `palette`'s colours.
    pub fn rows(&self, width: usize, palette: Option<&Palette>) -> Drawn {
        match (&self.field, self.token()) {
            (Some(text), Some(token)) => self.field_rows(width, token, text, palette),
            _ => self.list_rows(width, palette),
        }
    }

    fn list_rows(&self, width: usize, palette: Option<&Palette>) -> Drawn {
        let theme = &self.theme;
        let mut spans = Vec::new();
        let mut rows = vec![
            "▔".repeat(width),
            format!("  {} · based on {}", theme.name, theme.base),
        ];
        let (filter, cursor) = field(2, 4, &self.filter, "Filter color tokens…", &mut spans);
        rows.push(format!("  ⌕ {filter}"));
        let matches = self.matches();
        let shown = matches.iter().enumerate().skip(self.top).take(SHOWN);
        let mut names = Vec::new();
        for (index, &token) in shown {
            let highlighted = index == self.selected;
            let custom = if theme.overridden(token).is_some() {
                " (custom)"
            } else {
                ""
            };
            rows.push(format!(
                "  {} ██ {}{custom}",
                if highlighted { '❯' } else { ' ' },
                TOKENS[token]
            ));
            names.push((rows.len() - 1, token, highlighted, !custom.is_empty()));
        }
        rows.resize(3 + SHOWN, String::new());
        let above = self.top;
        let below = matches.len().saturating_sub(self.top + SHOWN);
        let mut counts = String::from("    ");
        let mut count_spans = Vec::new();
        for (arrow, count) in [('↑', above), ('↓', below)] {
            if count > 0 {
                if counts.len() > 4 {
                    counts.push_str("  ");
                }
                let from = cells(&counts);
                counts.push_str(&format!("{arrow} {count} more"));
                count_spans.push((from, cells(&counts)));
            }
        }
        rows.push(if count_spans.is_empty() {
            String::new()
        } else {
            counts
        });
        let customized = theme.overrides.len();
        let file = format!("{}.json", theme.slug);
        rows.push(match customized {
            0 => format!("  editing {file}"),
            1 => format!("  1 color customized · {file}"),
            n => format!("  {n} colors customized · {file}"),
        });
        let token = self.token();
        let preset = token.filter(|&token| theme.overridden(token).is_some());
        if let Some(token) = token {
            rows.push(format!("  current: ██ {}", theme.current(token)));
        }
        if let Some(token) = preset {
            rows.push(format!(
                "  preset: ██ {}",
                custom::preset(theme.base, token)
            ));
        }
        rows.extend([
            String::new(),
            "  ↑/↓ to navigate · Tab to reset · Enter to edit · Esc to close".to_owned(),
        ]);
        let Some(palette) = palette else {
            return (rows, Vec::new(), Some(cursor));
        };
        let (notes, suggestion) = (palette.secondary, fg(palette.suggestion));
        spans.extend([(1, 2, cells(&rows[1]), BOLD)]);
        // The glyph before the filter, and the placeholder after the cursor's cell.
        if self.filter.is_empty() {
            spans.retain(|span| span.0 != 2);
            spans.extend([(2, 2, 3, suggestion), (2, 5, cells(&rows[2]), notes)]);
        } else {
            spans.push((2, 2, 4, suggestion));
        }
        for (row, token, highlighted, custom) in names {
            let swatch = swatch(theme.current(token));
            spans.extend(swatch.map(|style| (row, 4, 6, style)));
            let end = 7 + cells(TOKENS[token]);
            if highlighted {
                spans.extend([(row, 2, 3, suggestion), (row, 7, end, suggestion)]);
            }
            if custom {
                spans.push((row, end + 1, end + 9, notes));
            }
        }
        let counts_row = 3 + SHOWN;
        spans.extend(
            count_spans
                .into_iter()
                .map(|(from, to)| (counts_row, from, to, notes)),
        );
        spans.push((counts_row + 1, 2, cells(&rows[counts_row + 1]), notes));
        if let Some(token) = token {
            let row = counts_row + 2;
            spans.extend(swatch(theme.current(token)).map(|style| (row, 11, 13, style)));
        }
        if let Some(token) = preset {
            let row = counts_row + 3;
            spans.push((row, 2, 10, notes));
            spans.extend(
                swatch(custom::preset(theme.base, token)).map(|style| (row, 10, 12, style)),
            );
            spans.push((row, 13, cells(&rows[row]), notes));
        }
        let last = rows.len() - 1;
        spans.push((last, 2, cells(&rows[last]), notes));
        (rows, spans, Some(cursor))
    }

    fn field_rows(
        &self,
        width: usize,
        token: usize,
        text: &str,
        palette: Option<&Palette>,
    ) -> Drawn {
        let theme = &self.theme;
        let preset = custom::preset(theme.base, token);
        let mut spans = Vec::new();
        let placeholder = custom::placeholder(theme.current(token));
        let (shown, cursor) = field(7, 4, text, &placeholder, &mut spans);
        let rows = vec![
            "▔".repeat(width),
            format!("  {}", theme.name),
            String::new(),
            format!("  ██ {}", TOKENS[token]),
            format!("  preset: {preset}"),
            String::new(),
            "  Color".to_owned(),
            format!("  > {shown}"),
            "  Accepts rgb(r,g,b), #rrggbb, ansi256(n), or ansi:name".to_owned(),
            String::new(),
            if text.is_empty() {
                "  Esc to go back"
            } else {
                "  Enter to save · Esc to go back"
            }
            .to_owned(),
        ];
        let Some(palette) = palette else {
            return (rows, Vec::new(), Some(cursor));
        };
        let notes = palette.secondary;
        // The swatch shows the colour typed, or the token's while the field names none.
        let colour = swatch(text).or_else(|| swatch(theme.current(token)));
        spans.extend(colour.map(|style| (3, 2, 4, style)));
        spans.extend([
            (1, 2, cells(&rows[1]), BOLD),
            (3, 5, cells(&rows[3]), BOLD),
            (4, 2, cells(&rows[4]), notes),
            (7, 2, 4, notes),
            (8, 2, cells(&rows[8]), notes),
            (10, 2, cells(&rows[10]), notes),
        ]);
        (rows, spans, Some(cursor))
    }
}

/// The style of a swatch of the colour `value`.
fn swatch(value: &str) -> Option<Style> {
    custom::colour(value).map(fg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        Editor::new(Custom::new("my-theme", "dark", &[]))
    }

    #[test]
    fn the_list_scrolls_by_one_and_counts_the_tokens_hidden() {
        let mut editor = editor();
        let (rows, _, _) = editor.rows(120, None);
        assert_eq!(rows[3], "  ❯ ██ autoAccept");
        assert_eq!(rows[10], "    ↓ 65 more");
        for _ in 0..7 {
            editor.key(Key::Down);
        }
        let (rows, _, _) = editor.rows(120, None);
        assert_eq!(rows[9], "  ❯ ██ briefLabelYou");
        assert_eq!(rows[10], "    ↑ 1 more  ↓ 64 more");
        assert_eq!(rows[12], "  current: ██ rgb(122,180,232)");
        for _ in 0..100 {
            editor.key(Key::Down);
        }
        let (rows, _, _) = editor.rows(120, None);
        assert_eq!(rows[9], "  ❯ ██ yellow_FOR_SUBAGENTS_ONLY");
        assert_eq!(rows[10], "    ↑ 65 more");
    }

    #[test]
    fn an_invalid_colour_is_not_saved() {
        let mut editor = editor();
        editor.key(Key::Enter);
        for _ in 0.."rgb(175,135,255)".len() {
            editor.key(Key::Backspace);
        }
        for c in "#ff00".chars() {
            editor.key(Key::Char(c));
        }
        assert!(editor.key(Key::Enter).is_none());
        editor.key(Key::Char('0'));
        editor.key(Key::Char('0'));
        assert!(matches!(editor.key(Key::Enter), Some(Step::Save)));
        assert_eq!(editor.theme.overrides, [(0, "#ff0000".to_owned())]);
        assert!(matches!(editor.key(Key::Tab), Some(Step::Save)));
        assert!(editor.theme.overrides.is_empty());
        assert!(editor.key(Key::Tab).is_none());
    }

    #[test]
    fn the_filter_keeps_the_tokens_that_hold_it() {
        let mut editor = editor();
        for c in "SUC".chars() {
            editor.key(Key::Char(c));
        }
        let (rows, _, cursor) = editor.rows(120, None);
        assert_eq!(rows[2], "  ⌕ SUC");
        assert_eq!(cursor, Some((2, 7)));
        assert_eq!(rows[3], "  ❯ ██ success");
        assert!(rows[4..11].iter().all(String::is_empty));
        assert!(matches!(editor.key(Key::Esc), Some(Step::Close)));
    }
}
