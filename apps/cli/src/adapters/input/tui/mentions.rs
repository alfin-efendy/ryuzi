//! The @ list in the composer: the token being typed, the text Tab and Enter put in the draft,
//! and the suggestions' rows, as the comparator draws them (fixtures/discovery/file-mention.json,
//! mention-list-80x24.json, mention-keys-120x40.json, agent-mentions-120x40.json, and a static
//! reading of its suggestion rows).

use unicode_segmentation::UnicodeSegmentation;

use super::wrap::cells;
use super::{draft, view};
use crate::domain::mention::Suggestion;

/// The cells a row leaves of the width for a path: the margin, the marker and the '+ ' icon,
/// and two more.
const PATH_MARGIN: usize = 8;
/// A label column held at this share of the width, unless the row's own label is longer.
const LABEL_SHARE: (usize, usize) = (2, 5);

/// The @ token that ends at the cursor: where its text starts in the draft (after '@', and
/// after an opening quote) and the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub query: String,
    /// The token began with '@"'.
    pub quoted: bool,
}

fn path_character(c: char) -> bool {
    c.is_alphanumeric() || "_-./\\()[]~:".contains(c)
}

/// The @ token before `cursor` in `text`: '@' at the start or after whitespace, then path
/// characters, or a quote and anything but a quote.
pub fn token(text: &[char], cursor: usize) -> Option<Token> {
    let before = &text[..cursor];
    let at = before.iter().rposition(|c| *c == '@')?;
    if at > 0 && !before[at - 1].is_whitespace() {
        return None;
    }
    let rest = &before[at + 1..];
    if rest.first() == Some(&'"') {
        let inner = &rest[1..];
        if inner.contains(&'"') {
            return None;
        }
        return Some(Token {
            start: at + 2,
            query: inner.iter().collect(),
            quoted: true,
        });
    }
    if !rest.iter().all(|c| path_character(*c)) {
        return None;
    }
    Some(Token {
        start: at + 1,
        query: rest.iter().collect(),
        quoted: false,
    })
}

/// The word before `cursor` that the comparator goes on listing for while its @ list is open and
/// [`token`] finds none: the path characters after the last '@', wherever that '@' is, or else
/// the path characters before the cursor, with no '@' (evidence
/// c248d0ad-740f-4286-9035-b8d30907ff42, atopen2120, and a static reading of its word rule).
/// Its text starts after the '@', if there is one, so Tab and Enter keep the '@' only when the
/// word had it.
pub fn continued(text: &[char], cursor: usize) -> Option<Token> {
    let before = &text[..cursor];
    let word = before
        .iter()
        .rev()
        .take_while(|c| path_character(**c))
        .count();
    let start = cursor - word;
    if word == 0 && before.last() != Some(&'@') {
        return None;
    }
    Some(Token {
        start,
        query: before[start..].iter().collect(),
        quoted: false,
    })
}

/// What replaces a token's text: the suggestion's text, quoted when it holds a space. A
/// completed mention closes its quote and is followed by a space; a partial one is not.
pub fn replacement(text: &str, complete: bool) -> String {
    match (text.contains(' '), complete) {
        (true, true) => format!("\"{text}\" "),
        (true, false) => format!("\"{text}"),
        (false, true) => format!("{text} "),
        (false, false) => text.to_owned(),
    }
}

/// The longest prefix the texts of all `suggestions` share.
pub fn common_prefix(suggestions: &[Suggestion]) -> String {
    let texts: Vec<String> = suggestions.iter().map(Suggestion::text).collect();
    let Some(first) = texts.first() else {
        return String::new();
    };
    let mut prefix: Vec<char> = first.chars().collect();
    for text in &texts[1..] {
        let shared = prefix
            .iter()
            .zip(text.chars())
            .take_while(|(a, b)| **a == *b)
            .count();
        prefix.truncate(shared);
    }
    prefix.into_iter().collect()
}

/// The longest label among the agents of `suggestions`, in cells, which the label column
/// follows.
pub fn longest_label(suggestions: &[Suggestion]) -> usize {
    suggestions
        .iter()
        .filter(|suggestion| matches!(suggestion, Suggestion::Agent(_)))
        .map(|suggestion| cells(&suggestion.text()))
        .max()
        .unwrap_or(0)
}

/// A suggestion's row on a screen `width` cells wide, after the list's marker: '+ ' and a path
/// cut to fit, or '* ', an agent's label padded to its column and the description cut with '…'
/// to end two cells short of the width. The column follows `longest`, the longest label in
/// the list, held at two fifths of the width but never short of this row's own label. Text is
/// measured in terminal cells, as the command menu measures its rows (menu.rs).
pub fn row(suggestion: &Suggestion, longest: usize, width: usize) -> String {
    match suggestion {
        Suggestion::Path(path) => {
            format!("+ {}", shortened(path, width.saturating_sub(PATH_MARGIN)))
        }
        Suggestion::Agent(agent) => {
            let label = agent.label();
            let own = cells(&label);
            let held = own.max(longest.min(width * LABEL_SHARE.0 / LABEL_SHARE.1));
            // descriptions-wide-120x40.json: the description also stops at 60
            // terminal cells, even when fewer than 60 characters fit.
            let room = width.saturating_sub(PATH_MARGIN + held + 3).min(60);
            let gap = " ".repeat(held - own + 3);
            format!("* {label}{gap}{}", view::cut(&agent.description, room))
        }
    }
}

/// `path` in at most `room` cells: its head cut with '…' before its last segment, or, when
/// that segment is too long, its last cells after '…'.
fn shortened(path: &str, room: usize) -> String {
    if cells(path) <= room {
        return path.to_owned();
    }
    let split = path.rfind('/').or_else(|| path.rfind('\\')).unwrap_or(0);
    let tail = &path[split..];
    let kept = cells(tail);
    if kept + 1 >= room {
        return format!("…{}", fitting(path, room.max(1) - 1, true));
    }
    format!("{}…{tail}", fitting(path, room - 1 - kept, false))
}

/// The whole graphemes of `text`, from its start or, `from_end`, from its end, that fit in
/// `room` cells.
fn fitting(text: &str, room: usize, from_end: bool) -> String {
    let mut graphemes: Vec<&str> = text.graphemes(true).collect();
    if from_end {
        graphemes.reverse();
    }
    let mut used = 0;
    let mut kept: Vec<&str> = graphemes
        .into_iter()
        .take_while(|grapheme| {
            used += draft::grapheme_cells(grapheme);
            used <= room
        })
        .collect();
    if from_end {
        kept.reverse();
    }
    kept.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(name: &str, description: &str) -> Suggestion {
        Suggestion::Agent(crate::domain::agent::agent(name, description))
    }

    #[test]
    fn a_token_starts_at_an_at_sign_after_a_space() {
        let text: Vec<char> = "look at @src/ap".chars().collect();
        let found = token(&text, text.len()).unwrap();
        assert_eq!((found.start, found.query.as_str()), (9, "src/ap"));
        let text: Vec<char> = "mail@host".chars().collect();
        assert_eq!(token(&text, text.len()), None);
        let text: Vec<char> = "@src please".chars().collect();
        assert_eq!(token(&text, text.len()), None);
        let text: Vec<char> = "@\"my no".chars().collect();
        assert_eq!(token(&text, text.len()).unwrap().query, "my no");
    }

    #[test]
    fn a_continued_word_follows_the_last_at_sign_or_stands_alone() {
        let found = |text: &str| {
            let text: Vec<char> = text.chars().collect();
            continued(&text, text.len()).map(|found| (found.start, found.query))
        };
        assert_eq!(found("@src\\app\\@READ"), Some((10, "READ".into())));
        assert_eq!(found("@src\\app\\@"), Some((10, String::new())));
        assert_eq!(found("@src READ"), Some((5, "READ".into())));
        assert_eq!(found("@src "), None);
        assert_eq!(found("@src\""), None);
    }

    #[test]
    fn tab_and_enter_text() {
        let paths: Vec<Suggestion> = ["src/app\\", "src/app/main.rs", "src/app/util.rs"]
            .map(|path| Suggestion::Path(path.into()))
            .into();
        assert_eq!(common_prefix(&paths), "src/app");
        assert_eq!(replacement("src\\", true), "src\\ ");
        assert_eq!(replacement("my notes.txt", true), "\"my notes.txt\" ");
        let shared = agent("shared-agent", "Shared agent (project copy)");
        assert_eq!(
            replacement(&shared.text(), true),
            "\"shared-agent (agent)\" "
        );
    }

    #[test]
    fn agent_rows_share_a_label_column() {
        // agent-mentions-120x40.json: the longest label sets the column at 52, and the
        // description, already cut to 60, ends two cells short of the width.
        let long = agent(
            "agent-with-a-much-longer-probe-name",
            "Probe agent whose description is long enough to be cut at t…",
        );
        let shared = agent("shared-agent", "Shared agent (project copy)");
        let longest = longest_label(&[long.clone(), shared.clone()]);
        assert_eq!(
            row(&long, longest, 120),
            "* agent-with-a-much-longer-probe-name (agent)   Probe agent whose description is long enough to be cut at t…"
        );
        assert_eq!(
            row(&shared, longest, 120),
            format!(
                "* shared-agent (agent){}Shared agent (project copy)",
                " ".repeat(26)
            )
        );
        // Alone, its own label sets the column; at 40 columns the share holds it.
        assert_eq!(
            row(&shared, 20, 120),
            "* shared-agent (agent)   Shared agent (project copy)"
        );
        assert_eq!(row(&shared, 43, 40), "* shared-agent (agent)   Shared a…");
    }

    #[test]
    fn rows_count_wide_characters_in_cells() {
        // As the command menu does (fixtures/discovery/menu-wide-descriptions-120x40.json): a
        // CJK character takes two cells. No fixture has wide characters in the @ list.
        let wide = agent("日本語の名前", "Wide");
        let plain = agent("abc", "Plain");
        let longest = longest_label(&[wide.clone(), plain.clone()]);
        assert_eq!(longest, 20);
        assert_eq!(row(&wide, longest, 120), "* 日本語の名前 (agent)   Wide");
        assert_eq!(
            row(&plain, longest, 120),
            format!("* abc (agent){}Plain", " ".repeat(12))
        );
        // The description ends two cells short of the width: 19 cells and '…'.
        let described = agent("a", "日本語日本語日本語日本語");
        assert_eq!(row(&described, 0, 40), "* a (agent)   日本語日本語日本語…");
        // A path is cut by cells, keeping its last segment, or its last cells.
        let path = Suggestion::Path("src\\日本語日本語日本語\\a.rs".into());
        assert_eq!(row(&path, 0, 30), "+ src\\日本語日本語…\\a.rs");
        let tail = Suggestion::Path("src\\日本語日本語日本語日本語".into());
        assert_eq!(row(&tail, 0, 20), "+ …本語日本語");
    }

    #[test]
    fn a_long_path_keeps_its_last_segment() {
        let path = Suggestion::Path(format!("D:\\{}\\agents\\probe.md", "x".repeat(40)));
        assert_eq!(
            row(&path, 0, 60),
            format!("+ D:\\{}…\\probe.md", "x".repeat(39))
        );
        let tail = Suggestion::Path(format!("D:\\{}", "y".repeat(60)));
        assert_eq!(row(&tail, 0, 40), format!("+ …{}", "y".repeat(31)));
        assert_eq!(row(&Suggestion::Path("a.txt".into()), 0, 40), "+ a.txt");
    }
}
