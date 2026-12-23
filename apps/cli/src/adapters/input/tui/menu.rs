//! The lists the composer offers, laid out for either renderer: the command menu after '/', its
//! row when nothing matches, a command's choices, and the @ list
//! (fixtures/discovery/slash-menu-120x40.json, slash-menu-80x24.json, unknown-command.json,
//! mention-list-80x24.json, argument-commands.json, classic-renderer-120x40.json,
//! classic-renderer-80x24.json, menu-and-mention-list-40x20.json). Labels and descriptions are
//! measured in terminal cells, as the @ rows are, and cut by whole graphemes
//! (menu-wide-descriptions-120x40.json, menu-wide-descriptions-80x24.json).

use unicode_segmentation::UnicodeSegmentation;

use super::draft;
use super::mentions;
use super::printable;
use super::wrap;
use crate::domain::command::{Catalog, Command, Origin};
use crate::domain::mention::Suggestion;

/// What the menu says of a command that runs a named workflow, before its description.
const WORKFLOW_TAG: &str = "[dynamic workflow] ";

/// The rows the fullscreen renderer gives a list, directly above the composer's top rule.
pub const FULLSCREEN_ROWS: usize = 5;

/// A command as the menu lists it: '/' and its name, with the alias a filter matched, and its
/// description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub description: String,
}

pub fn description(command: &Command) -> String {
    if runs_workflow(command) {
        return format!("{WORKFLOW_TAG}{}", one_line(&command.description));
    }
    match command.origin {
        Origin::User => format!("{} (user)", command.description),
        Origin::Project => format!("{} (project)", command.description),
        Origin::Local | Origin::Prompt | Origin::Plugin => command.description.clone(),
    }
}

/// Whether `command` runs a named workflow, which the menu and /help say of it
/// (fixtures/background/workflow-commands-120x40.json, t-menu and t-panels).
fn runs_workflow(command: &Command) -> bool {
    command.file.as_ref().is_some_and(|f| f.workflow.is_some())
}

/// A workflow's description on one row, whatever lines its `meta` gives it.
fn one_line(description: &str) -> String {
    description.replace(['\r', '\n'], " ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpCommand {
    pub item: Item,
    pub custom: bool,
}

/// Help lists the unfiltered menu in one alphabetical group.
pub fn help_commands(catalog: &Catalog) -> Vec<HelpCommand> {
    let mut commands: Vec<_> = catalog
        .listed()
        .into_iter()
        .map(|found| {
            let command = catalog.get(found.index);
            HelpCommand {
                item: Item {
                    label: format!("/{}", command.name),
                    description: match runs_workflow(command) {
                        true => format!("{} (dynamic workflow)", one_line(&command.description)),
                        false => description(command),
                    },
                },
                custom: matches!(
                    command.origin,
                    Origin::User | Origin::Project | Origin::Plugin
                ),
            }
        })
        .collect();
    commands.sort_by(|a, b| a.item.label.cmp(&b.item.label));
    commands
}

impl HelpCommand {
    pub fn row(&self, selected: bool, column: usize, width: usize) -> String {
        entry(&self.item, selected, column, width, 1).remove(0)
    }
}

/// An open list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Menu {
    /// Commands, the selected one if any, and the column where descriptions start.
    Commands {
        items: Vec<Item>,
        selected: Option<usize>,
        column: usize,
    },
    /// No command matches this draft.
    NoMatch(String),
    /// Suggestions for an @ mention; nothing is selected until Down or Up.
    Mentions {
        suggestions: Vec<Suggestion>,
        selected: Option<usize>,
    },
    /// The values a command's argument takes, four cells in; nothing is selected until Down or
    /// Up.
    Choices {
        choices: Vec<String>,
        selected: Option<usize>,
    },
}

/// The description column of a menu that lists `labels` ('/name'): four cells, the longest
/// label's cells, three cells. [`column_at`] holds it at narrow widths.
pub fn column<'a>(labels: impl IntoIterator<Item = &'a str>) -> usize {
    let longest = labels.into_iter().map(wrap::cells).max().unwrap_or(0);
    4 + longest + 3
}

impl Menu {
    /// The rows above the fullscreen composer, at most [`FULLSCREEN_ROWS`], to be drawn with the
    /// last directly above its top rule. A description wraps at word boundaries onto a second row
    /// at most, and the window over the entries is picked as [`span`] picks it, from the first
    /// entry while nothing is selected.
    pub fn fullscreen(&self, width: usize) -> Vec<String> {
        match self {
            Menu::NoMatch(draft) => no_match(draft, width),
            Menu::Commands {
                items,
                selected,
                column,
            } => {
                let column = column_at(*column, width);
                let entries: Vec<Vec<String>> = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| entry(item, Some(index) == *selected, column, width, 2))
                    .collect();
                let heights: Vec<usize> = entries.iter().map(Vec::len).collect();
                let (first, end) = span(&heights, selected.unwrap_or(0), FULLSCREEN_ROWS);
                entries[first..end].concat()
            }
            Menu::Mentions { .. } | Menu::Choices { .. } => {
                let rows = self.single_rows(width);
                let heights = vec![1; rows.len()];
                let selected = self.selected().unwrap_or(0);
                let (first, end) = span(&heights, selected, FULLSCREEN_ROWS);
                rows[first..end].to_vec()
            }
        }
    }

    /// The selected entry of a list.
    fn selected(&self) -> Option<usize> {
        match self {
            Menu::Commands { selected, .. }
            | Menu::Mentions { selected, .. }
            | Menu::Choices { selected, .. } => *selected,
            Menu::NoMatch(_) => None,
        }
    }

    /// The rows of a list whose entries take one row each, marked; none for the others.
    fn single_rows(&self, width: usize) -> Vec<String> {
        match self {
            Menu::Mentions {
                suggestions,
                selected,
            } => {
                let longest = mentions::longest_label(suggestions);
                suggestions
                    .iter()
                    .enumerate()
                    .map(|(index, suggestion)| {
                        let row = mentions::row(suggestion, longest, width);
                        format!("{}{row}", marker(Some(index) == *selected))
                    })
                    .map(printable::line)
                    .collect()
            }
            Menu::Choices { choices, selected } => choices
                .iter()
                .enumerate()
                .map(|(index, choice)| format!("{}{choice}", marker(Some(index) == *selected)))
                .map(printable::line)
                .collect(),
            Menu::Commands { .. } | Menu::NoMatch(_) => Vec::new(),
        }
    }

    /// The rows below the classic composer on a screen `rows` high, always [`classic_rows`] of
    /// them, padded with blank rows. A list longer than that gives its last row to a count of the
    /// entries above and below the window, and then only the selected entry wraps, onto two rows
    /// at most, while the others are cut with '…'. A shorter list wraps every entry when all of
    /// them fit wrapped. The no-match row takes as many rows as it wraps to, and the blank rows
    /// that pad a one-row list.
    pub fn classic(&self, width: usize, rows: usize) -> Vec<String> {
        let size = classic_rows(rows);
        let (mut lines, total) = match self {
            Menu::NoMatch(draft) => {
                let lines = no_match(draft, width);
                let total = lines.len() + size - 1;
                (lines, total)
            }
            Menu::Commands {
                items,
                selected,
                column,
            } => {
                let column = column_at(*column, width);
                let lines = classic_window(items.len(), *selected, size, |index, most| {
                    entry(&items[index], Some(index) == *selected, column, width, most)
                });
                (lines, size)
            }
            Menu::Mentions { .. } | Menu::Choices { .. } => {
                let rows = self.single_rows(width);
                let lines = classic_window(rows.len(), self.selected(), size, |index, _| {
                    vec![rows[index].clone()]
                });
                (lines, size)
            }
        };
        lines.resize(total, String::new());
        lines
    }
}

/// The rows a classic list takes on a screen `rows` high: half of them, at least six, and at
/// most three fewer than the screen.
fn classic_rows(rows: usize) -> usize {
    (rows / 2).max(6).min(rows.saturating_sub(3)).max(1)
}

/// The description column at `width`. Past two fifths of the width, less the list's two-cell
/// margin, it is held at those two fifths plus the marker's two cells and the margin.
fn column_at(column: usize, width: usize) -> usize {
    let cap = width * 2 / 5;
    match column.saturating_sub(2) > cap {
        true => cap + 4,
        false => column,
    }
}

/// The no-match row, wrapped as a notice is in a column four cells narrower than the screen, two
/// cells in (evidence 72a1d676, long80).
fn no_match(draft: &str, width: usize) -> Vec<String> {
    wrap::hard(
        &format!("No commands match \"{draft}\""),
        width.saturating_sub(4),
    )
    .into_iter()
    .map(|row| format!("  {row}"))
    .collect()
}

fn marker(selected: bool) -> String {
    match selected {
        true => format!("  {} ", super::glyphs::glyphs().pointer),
        false => "    ".into(),
    }
}

/// An entry's rows: the marker, the label padded to `column` and the description's first row,
/// then, when `most` is 2, a row that continues it at `column`, cut with '…' when the rest does
/// not fit, past [`WORKFLOW_TAG`] where the description begins with it (fixtures/discovery/
/// slash-menu-120x40.json, /deep-research). On one row the whole description is cut that way. A
/// label too long for the column
/// keeps its end after '…', as the comparator cuts a name that holds '/'.
fn entry(item: &Item, selected: bool, column: usize, width: usize, most: usize) -> Vec<String> {
    // A skill's or command's name and description are file text ([`printable`]).
    let name = printable::line(item.label.clone());
    let label = format!(
        "{}{}",
        marker(selected),
        cut_start(&name, column.saturating_sub(6))
    );
    let pad = column.saturating_sub(wrap::cells(&label)).max(1);
    let room = width.saturating_sub(2 + column).max(1);
    let text = &printable::line(item.description.clone());
    let hang = match text.starts_with(WORKFLOW_TAG) {
        true => WORKFLOW_TAG.len(),
        false => 0,
    };
    let description = match (wrap::cells(text) <= room, most) {
        (true, _) => vec![text.clone()],
        (false, 1) => vec![cut(text, room)],
        (false, _) => {
            let (first, rest) = first_row(text, room);
            vec![first, cut(rest, room.saturating_sub(hang).max(1))]
        }
    };
    let mut rows = vec![format!("{label}{}{}", " ".repeat(pad), description[0])];
    rows.extend(
        description[1..]
            .iter()
            .map(|row| format!("{}{row}", " ".repeat(column + hang))),
    );
    rows
}

/// The entries a window `limit` rows high shows over entries `heights` rows high, around
/// `selected`, as the comparator picks them: the entries above it that take at most half the
/// rows, then the entries below while they fit, then more above while they fit. An entry that
/// does not fit whole is left out, so the window may hold fewer rows. Returns the first entry and
/// one past the last.
fn span(heights: &[usize], selected: usize, limit: usize) -> (usize, usize) {
    let (mut first, mut end) = (selected, selected + 1);
    let mut used = heights[selected];
    let mut above = 0;
    while first > 0 && used < limit && above + heights[first - 1] <= limit / 2 {
        first -= 1;
        above += heights[first];
    }
    used += above;
    while end < heights.len() && used + heights[end] <= limit {
        used += heights[end];
        end += 1;
    }
    while first > 0 && used + heights[first - 1] <= limit {
        first -= 1;
        used += heights[first];
    }
    (first, end)
}

/// A classic window over `count` entries in `size` rows, from the first entry while nothing is
/// selected. `rows(index, most)` gives an entry's rows when its description may take `most`
/// rows. A list longer than `size` keeps the last row for the counts of the entries above and
/// below the window.
fn classic_window(
    count: usize,
    selected: Option<usize>,
    size: usize,
    rows: impl Fn(usize, usize) -> Vec<String>,
) -> Vec<String> {
    let counted = size >= 3 && count > size;
    let limit = if counted { size - 1 } else { size };
    let wraps = limit >= 2;
    let wrapped: Vec<Vec<String>> = (0..count)
        .map(
            |index| match wraps && (!counted || Some(index) == selected) {
                true => rows(index, 2),
                false => rows(index, 1),
            },
        )
        .collect();
    let every = !counted && wrapped.iter().map(Vec::len).sum::<usize>() <= limit;
    let alone = counted || count < limit;
    let entries: Vec<Vec<String>> = wrapped
        .into_iter()
        .enumerate()
        .map(
            |(index, entry)| match every || (alone && Some(index) == selected) {
                true => entry,
                false => rows(index, 1),
            },
        )
        .collect();
    let heights: Vec<usize> = entries.iter().map(Vec::len).collect();
    let (first, end) = span(&heights, selected.unwrap_or(0), limit);
    let mut lines = entries[first..end].concat();
    if counted {
        let counts: Vec<String> = [(first, '↑'), (count - end, '↓')]
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, arrow)| format!("{arrow} {count} more"))
            .collect();
        lines.push(format!("    {}", counts.join("  ")));
    }
    lines
}

/// The first row of `text` in `room` cells, as the comparator breaks a description: cut at
/// `room` cells by whole graphemes, then back to the last space when the cut falls inside a
/// word; and the text after it.
fn first_row(text: &str, room: usize) -> (String, &str) {
    let mut used = 0;
    let mut end = 0;
    for (at, grapheme) in text.grapheme_indices(true) {
        used += draft::grapheme_cells(grapheme);
        if used > room {
            break;
        }
        end = at + grapheme.len();
    }
    let (kept, rest) = text.split_at(end);
    if !kept.ends_with(' ') && !rest.starts_with(' ') {
        if let Some(space) = kept.rfind(' ') {
            return (
                text[..space].trim_end().into(),
                text[space + 1..].trim_start(),
            );
        }
    }
    (kept.trim_end().into(), rest.trim_start())
}

/// `text` in at most `room` cells, ending in '…' when it had to be cut: whole graphemes while
/// one more and '…' fit.
pub(super) fn cut(text: &str, room: usize) -> String {
    if wrap::cells(text) <= room {
        return text.into();
    }
    let mut kept = String::new();
    let mut used = 0;
    for grapheme in text.graphemes(true) {
        used += draft::grapheme_cells(grapheme);
        if used + 1 > room {
            break;
        }
        kept.push_str(grapheme);
    }
    kept.push('…');
    kept
}

/// `text` in at most `room` cells, starting with '…' and keeping its end, by whole graphemes,
/// when it had to be cut.
fn cut_start(text: &str, room: usize) -> String {
    if wrap::cells(text) <= room {
        return text.into();
    }
    let mut kept: Vec<&str> = Vec::new();
    let mut used = 0;
    for grapheme in text.graphemes(true).rev() {
        used += draft::grapheme_cells(grapheme);
        if used + 1 > room {
            break;
        }
        kept.push(grapheme);
    }
    kept.reverse();
    format!("…{}", kept.concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::workflow_command::NamedWorkflow;

    fn items(names: &[(&str, &str)]) -> Vec<Item> {
        names
            .iter()
            .map(|(label, description)| Item {
                label: (*label).into(),
                description: (*description).into(),
            })
            .collect()
    }

    /// F12 R80: a built-in workflow is listed as any other is, tagged, and its description
    /// continues past the tag, at the column recorded for the comparator's /deep-research
    /// (fixtures/discovery/slash-menu-120x40.json, menu.entries). Ticket 55 supplies the real
    /// one.
    #[test]
    fn a_built_in_workflow_is_tagged_and_continues_past_its_tag() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/discovery/slash-menu-120x40.json"
        ))
        .unwrap();
        let entries = fixture["menu"]["entries"].as_array().unwrap();
        let recorded = (entries.iter())
            .find(|entry| entry["name"] == "/deep-research")
            .unwrap();
        let tag = recorded["description"]
            .as_str()
            .unwrap()
            .split('{')
            .next()
            .unwrap();
        let workflow = NamedWorkflow {
            name: "deep-research".into(),
            description: "Stand-in words ".repeat(12),
            when_to_use: None,
            phases: Vec::new(),
        };
        let command = workflow.command(Origin::Prompt, Default::default(), false);
        let menu = Menu::Commands {
            items: vec![Item {
                label: format!("/{}", command.name),
                description: description(&command),
            }],
            selected: None,
            column: 32,
        };

        let rows = menu.fullscreen(120);

        assert!(rows[0][32..].starts_with(tag), "{rows:?}");
        let at = recorded["continuationColumn"].as_u64().unwrap() as usize;
        assert_eq!(rows[1].len() - rows[1].trim_start().len(), at, "{rows:?}");
    }

    #[test]
    fn a_two_row_entry_cut_at_the_top_is_left_out() {
        let menu = Menu::Commands {
            items: items(&[
                ("/a", "one"),
                (
                    "/init",
                    "Initialize a new AGENTS.md file with codebase documentation",
                ),
                ("/insights", "Generate a report"),
                ("/statusline", "Set up the status line"),
                (
                    "/team-onboarding",
                    "Help teammates ramp on Ryuzi with a guide from your usage",
                ),
            ]),
            selected: Some(4),
            column: 23,
        };
        let rows = menu.fullscreen(80);
        assert_eq!(rows.len(), 4);
        assert!(rows[0].starts_with("    /insights"));
        assert_eq!(
            rows[2],
            "  ❯ /team-onboarding   Help teammates ramp on Ryuzi with a guide from your"
        );
        assert_eq!(rows[3], format!("{}usage", " ".repeat(23)));
    }

    #[test]
    fn the_classic_window_counts_what_it_leaves_out() {
        let many: Vec<(String, String)> = (0..30)
            .map(|n| (format!("/c{n:02}"), "word ".repeat(30)))
            .collect();
        let list: Vec<(&str, &str)> = many
            .iter()
            .map(|(name, description)| (name.as_str(), description.as_str()))
            .collect();
        let menu = Menu::Commands {
            items: items(&list),
            selected: Some(15),
            column: 10,
        };
        let rows = menu.classic(40, 24);
        // Eleven rows: the selected entry's two and nine others, then the counts.
        assert_eq!(rows.len(), 12);
        assert!(rows[0].starts_with("    /c10"));
        assert!(rows[0].ends_with('…'));
        assert!(rows[5].starts_with("  ❯ /c15"));
        assert_eq!(rows[11], "    ↑ 10 more  ↓ 10 more");
    }

    #[test]
    fn a_window_fills_from_above_when_the_entry_below_does_not_fit() {
        // The comparator at 120x40, column 38, with /bug selected: /clear below it takes two
        // rows and does not fit, so /background above it fills the fifth row (evidence of the
        // wave 7 differential, menu120 walk06).
        let long = "Start a new session with empty context; loops carry over, and the old one";
        let list = [
            ("/a0", "zero"),
            ("/a1", "one"),
            ("/a2", "two"),
            ("/a3", "three"),
            ("/a4", "four"),
            ("/a5", "five"),
            ("/a6", "six"),
            ("/a7", "seven"),
            ("/a8", long),
            ("/a9", "nine"),
        ];
        let menu = Menu::Commands {
            items: items(&list),
            selected: Some(6),
            column: 10,
        };
        let rows = menu.fullscreen(60);
        let labels: Vec<&str> = rows.iter().map(|row| &row[..row.len().min(10)]).collect();
        assert_eq!(rows.len(), 5, "{rows:?}");
        assert!(rows[0].starts_with("    /a3"), "{labels:?}");
        assert!(rows[3].starts_with("  ❯ /a6"), "{labels:?}");
        assert!(rows[4].starts_with("    /a7"), "{labels:?}");
    }

    /// fixtures/terminal/terminal-setup-120x40.json case none: "  > /terminal-setup ...".
    #[test]
    fn without_a_unicode_marker_the_selected_entry_takes_the_fallback_pointer() {
        let menu = Menu::Commands {
            items: items(&[("/terminal-setup", "Set up Shift+Enter for newlines")]),
            selected: Some(0),
            column: 23,
        };
        let rows = super::super::glyphs::with_fallback(|| menu.fullscreen(120));
        assert_eq!(
            rows,
            [format!(
                "  > /terminal-setup{}Set up Shift+Enter for newlines",
                " ".repeat(4)
            )]
        );
    }

    #[test]
    fn the_column_is_held_at_two_fifths_of_the_width() {
        // The comparator at 80 columns with a 31-cell name: column 36, not 38 (menu80).
        let menu = Menu::Commands {
            items: items(&[("/add-dir", "Add a working directory")]),
            selected: Some(0),
            column: 38,
        };
        assert_eq!(
            menu.fullscreen(80),
            [format!(
                "  ❯ /add-dir{}Add a working directory",
                " ".repeat(24)
            )]
        );
        assert_eq!(
            menu.fullscreen(120),
            [format!(
                "  ❯ /add-dir{}Add a working directory",
                " ".repeat(26)
            )]
        );
    }

    #[test]
    fn a_label_longer_than_the_held_column_keeps_its_end() {
        // The comparator cuts a label that holds '/' from its start (menu80 run 2, '/zqx').
        let menu = Menu::Commands {
            items: items(&[("/zqx-differential-column-anchor", "Anchor the column")]),
            selected: Some(0),
            column: 38,
        };
        assert_eq!(
            menu.fullscreen(80),
            ["  ❯ …qx-differential-column-anchor  Anchor the column"]
        );
    }

    #[test]
    fn descriptions_and_labels_are_measured_in_cells() {
        // fixtures/discovery/menu-wide-descriptions-120x40.json and -80x24.json: from column 32,
        // 86 cells a row at 120 columns and 46 at 80; a wide character is never split, and the
        // second row ends with '…' once one more character and '…' would not fit.
        let cjk = "漢字かなカナ".repeat(17);
        let odd = format!("x{}", "漢".repeat(100));
        let emoji = ["Emoji 👍 row ✨"; 14].join(" ");
        let take = |text: &str, skip: usize, count: usize| -> String {
            text.chars().skip(skip).take(count).collect()
        };
        let menu = |label: &str, description: &str| Menu::Commands {
            items: items(&[(label, description)]),
            selected: Some(0),
            column: 32,
        };
        let pad = |label: &str| format!("  ❯ {label}{}", " ".repeat(28 - label.len()));
        assert_eq!(
            menu("/wide-cjk", &cjk).fullscreen(120),
            [
                format!("{}{}", pad("/wide-cjk"), take(&cjk, 0, 43)),
                format!("{}{}…", " ".repeat(32), take(&cjk, 43, 42)),
            ]
        );
        assert_eq!(
            menu("/wide-odd", &odd).fullscreen(120),
            [
                format!("{}x{}", pad("/wide-odd"), "漢".repeat(42)),
                format!("{}{}…", " ".repeat(32), "漢".repeat(42)),
            ]
        );
        assert_eq!(
            menu("/wide-emoji", &emoji).fullscreen(120),
            [
                format!(
                    "{}{} Emoji",
                    pad("/wide-emoji"),
                    ["Emoji 👍 row ✨"; 5].join(" ")
                ),
                format!(
                    "{}{} 👍 ro…",
                    " ".repeat(32),
                    ["👍 row ✨ Emoji"; 5].join(" ")
                ),
            ]
        );
        assert_eq!(
            menu("/wide-short", "短い説明 👍 (user)").fullscreen(120),
            [format!("{}短い説明 👍 (user)", pad("/wide-short"))]
        );
        assert_eq!(
            menu("/wide-cjk", &cjk).fullscreen(80),
            [
                format!("{}{}", pad("/wide-cjk"), take(&cjk, 0, 23)),
                format!("{}{}…", " ".repeat(32), take(&cjk, 23, 22)),
            ]
        );
        assert_eq!(
            menu("/wide-odd", &odd).fullscreen(80)[0],
            format!("{}x{}", pad("/wide-odd"), "漢".repeat(22))
        );
        // A wide label takes its cells in the column and the padding.
        assert_eq!(column(["/漢字", "/ab"]), 12);
        let wide = Menu::Commands {
            items: items(&[("/漢字", "Wide name")]),
            selected: None,
            column: 12,
        };
        assert_eq!(wide.fullscreen(80), ["    /漢字   Wide name"]);
        // A counted classic list cuts an unselected description to one row, in cells too.
        let mut many = vec![("/wide-cjk", cjk.as_str())];
        many.extend(["/b", "/c", "/d", "/e", "/f", "/g"].map(|label| (label, "short")));
        let classic = Menu::Commands {
            items: items(&many),
            selected: Some(1),
            column: 32,
        };
        assert_eq!(
            classic.classic(120, 10)[0],
            format!("    /wide-cjk{}{}…", " ".repeat(19), take(&cjk, 0, 42))
        );
    }

    #[test]
    fn the_no_match_row_wraps_four_cells_short_of_the_width() {
        // The comparator at 80 columns (evidence 72a1d676, long80): two cells in, as the list's
        // other rows.
        let draft = format!("/{}-tail", "x".repeat(70));
        let menu = Menu::NoMatch(draft.clone());
        let rows = [
            format!("  No commands match \"/{}", "x".repeat(56)),
            format!("  {}-tail\"", "x".repeat(14)),
        ];
        assert_eq!(menu.fullscreen(80), rows);
        assert_eq!(
            menu.fullscreen(120),
            [format!("  No commands match \"{draft}\"")]
        );
        // The classic list pads the row with blank rows to its size, less one.
        let classic = menu.classic(80, 24);
        assert_eq!(classic.len(), 13);
        assert_eq!(classic[..2], rows);
        assert!(classic[2..].iter().all(String::is_empty));
        assert_eq!(Menu::NoMatch("/zz".into()).classic(80, 24).len(), 12);
    }

    #[test]
    fn the_classic_list_takes_its_rows_whole() {
        // Half the screen, at least six rows and at most three fewer than the screen, padded.
        let menu = Menu::Mentions {
            suggestions: vec![
                Suggestion::Path("a.txt".into()),
                Suggestion::Path("b.txt".into()),
            ],
            selected: None,
        };
        let rows = menu.classic(80, 24);
        assert_eq!(rows.len(), 12);
        assert_eq!(rows[..2], ["    + a.txt", "    + b.txt"]);
        assert!(rows[2..].iter().all(String::is_empty));
        assert_eq!(menu.classic(80, 10).len(), 6);
        assert_eq!(menu.classic(80, 7).len(), 4);
    }
}
