//! The lists the composer offers, laid out for either renderer: the command menu after '/', its
//! row when nothing matches, and the @ list (fixtures/discovery/slash-menu-120x40.json,
//! slash-menu-80x24.json, unknown-command.json, mention-list-80x24.json,
//! classic-renderer-120x40.json, classic-renderer-80x24.json).

use super::wrap;

/// The rows the fullscreen renderer gives a list, directly above the composer's top rule.
pub const FULLSCREEN_ROWS: usize = 5;

/// A command as the menu lists it: '/' and its name, with the alias a filter matched, and its
/// description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub description: String,
}

/// An open list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Menu {
    /// Commands, the selected one, and the column where descriptions start.
    Commands {
        items: Vec<Item>,
        selected: usize,
        column: usize,
    },
    /// No command matches this draft.
    NoMatch(String),
    /// Paths for an @ mention; nothing is selected until Down or Up.
    Mentions {
        paths: Vec<String>,
        selected: Option<usize>,
    },
}

impl Menu {
    /// The rows above the fullscreen composer, at most [`FULLSCREEN_ROWS`], to be drawn with the
    /// last directly above its top rule. A description wraps at word boundaries onto a second row
    /// at most; the window keeps the selected entry's first row on the middle row where it can
    /// and shows no entry in part.
    pub fn fullscreen(&self, width: usize) -> Vec<String> {
        match self {
            Menu::NoMatch(draft) => vec![no_match(draft)],
            Menu::Commands {
                items,
                selected,
                column,
            } => {
                let entries: Vec<Vec<String>> = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| entry(item, index == *selected, *column, width, 2))
                    .collect();
                window(&entries, Some(*selected))
            }
            Menu::Mentions { paths, selected } => {
                let entries: Vec<Vec<String>> = paths
                    .iter()
                    .enumerate()
                    .map(|(index, path)| vec![mention(path, Some(index) == *selected)])
                    .collect();
                window(&entries, *selected)
            }
        }
    }

    /// The rows below the classic composer on a screen `rows` high. The command menu takes half
    /// the screen less one row for its entries and a row that counts the entries above and below
    /// them. When every entry fits wrapped, all are shown wrapped; otherwise only the selected
    /// entry's description wraps, onto two rows at most, and the others are cut with '…'. The
    /// @ list takes half the screen.
    pub fn classic(&self, width: usize, rows: usize) -> Vec<String> {
        let room = (rows / 2).max(2);
        match self {
            Menu::NoMatch(draft) => vec![no_match(draft)],
            Menu::Commands {
                items,
                selected,
                column,
            } => classic_commands(items, *selected, *column, width, room - 1),
            Menu::Mentions { paths, selected } => {
                let shown = room.min(paths.len());
                let top = classic_top(selected.unwrap_or(0), room, paths.len(), shown);
                (top..top + shown)
                    .map(|index| mention(&paths[index], Some(index) == *selected))
                    .collect()
            }
        }
    }
}

fn no_match(draft: &str) -> String {
    format!("  No commands match \"{draft}\"")
}

fn marker(selected: bool) -> &'static str {
    match selected {
        true => "  ❯ ",
        false => "    ",
    }
}

fn mention(path: &str, selected: bool) -> String {
    format!("{}+ {path}", marker(selected))
}

/// An entry's rows: the marker, the label padded to `column` and the description's first row,
/// then up to `most - 1` rows that continue it at `column`, the last cut with '…' when the
/// description does not fit.
fn entry(item: &Item, selected: bool, column: usize, width: usize, most: usize) -> Vec<String> {
    let label = format!("{}{}", marker(selected), item.label);
    let pad = column.saturating_sub(label.chars().count()).max(1);
    let room = width.saturating_sub(2 + column).max(1);
    let mut description = wrap::words(&item.description, room);
    if description.len() > most {
        let rest = description[most - 1..].join(" ");
        description.truncate(most - 1);
        description.push(cut(&rest, room));
    }
    let mut rows = vec![format!("{label}{}{}", " ".repeat(pad), description[0])];
    rows.extend(
        description[1..]
            .iter()
            .map(|row| format!("{}{row}", " ".repeat(column))),
    );
    rows
}

/// The fullscreen window over `entries`: from two rows above the selected entry's first row,
/// moved up to show the last rows when the list ends, and on to the next entry when that falls
/// inside one; entries that would not fit whole are left out.
fn window(entries: &[Vec<String>], selected: Option<usize>) -> Vec<String> {
    let mut starts = Vec::with_capacity(entries.len());
    let mut total = 0;
    for entry in entries {
        starts.push(total);
        total += entry.len();
    }
    let first = selected.map_or(0, |index| starts[index]);
    let top = first
        .saturating_sub(2)
        .min(total.saturating_sub(FULLSCREEN_ROWS));
    let from = starts
        .iter()
        .position(|start| *start >= top)
        .unwrap_or(entries.len());
    let mut rows = Vec::new();
    for entry in &entries[from..] {
        if rows.len() + entry.len() > FULLSCREEN_ROWS {
            break;
        }
        rows.extend(entry.iter().cloned());
    }
    rows
}

fn classic_commands(
    items: &[Item],
    selected: usize,
    column: usize,
    width: usize,
    room: usize,
) -> Vec<String> {
    let wrapped: Vec<Vec<String>> = items
        .iter()
        .enumerate()
        .map(|(index, item)| entry(item, index == selected, column, width, usize::MAX))
        .collect();
    if wrapped.iter().map(Vec::len).sum::<usize>() <= room {
        return wrapped.concat();
    }
    let chosen = entry(&items[selected], true, column, width, 2);
    let shown = (room + 1).saturating_sub(chosen.len()).min(items.len());
    let top = classic_top(selected, room, items.len(), shown);
    let mut rows = Vec::new();
    for (index, item) in items.iter().enumerate().skip(top).take(shown) {
        match index == selected {
            true => rows.extend(chosen.iter().cloned()),
            false => rows.extend(entry(item, false, column, width, 1)),
        }
    }
    let above = top;
    let below = items.len() - top - shown;
    let counts: Vec<String> = [(above, '↑'), (below, '↓')]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, arrow)| format!("{arrow} {count} more"))
        .collect();
    if !counts.is_empty() {
        rows.push(format!("    {}", counts.join("  ")));
    }
    rows
}

/// The first of `shown` entries in a classic window of `room` rows that keeps `selected` near
/// its middle.
fn classic_top(selected: usize, room: usize, total: usize, shown: usize) -> usize {
    selected
        .saturating_sub(room.saturating_sub(1) / 2)
        .min(total - shown)
}

/// `text` in at most `room` characters, ending in '…' when it had to be cut.
fn cut(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.into();
    }
    let mut kept: String = text.chars().take(room.saturating_sub(1)).collect();
    kept.push('…');
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[(&str, &str)]) -> Vec<Item> {
        names
            .iter()
            .map(|(label, description)| Item {
                label: (*label).into(),
                description: (*description).into(),
            })
            .collect()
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
            selected: 4,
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
            selected: 15,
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
        // P04 wave 7 differential, menu120 walk06).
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
            selected: 6,
            column: 10,
        };
        let rows = menu.fullscreen(60);
        let labels: Vec<&str> = rows.iter().map(|row| &row[..row.len().min(10)]).collect();
        assert_eq!(rows.len(), 5, "{rows:?}");
        assert!(rows[0].starts_with("    /a3"), "{labels:?}");
        assert!(rows[3].starts_with("  ❯ /a6"), "{labels:?}");
        assert!(rows[4].starts_with("    /a7"), "{labels:?}");
    }

    #[test]
    fn the_column_is_held_at_two_fifths_of_the_width() {
        // The comparator at 80 columns with a 31-cell name: column 36, not 38 (menu80).
        let menu = Menu::Commands {
            items: items(&[("/add-dir", "Add a working directory")]),
            selected: 0,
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
    fn a_label_longer_than_the_held_column_is_cut() {
        let menu = Menu::Commands {
            items: items(&[("/zqx-differential-column-anchor", "Anchor the column")]),
            selected: 0,
            column: 38,
        };
        assert_eq!(
            menu.fullscreen(80),
            ["  ❯ /zqx-differential-column-anch…  Anchor the column"]
        );
    }

    #[test]
    fn the_classic_list_takes_its_rows_whole() {
        // Half the screen, at least six rows and at most three fewer than the screen, padded.
        let menu = Menu::Mentions {
            paths: vec!["a.txt".into(), "b.txt".into()],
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
