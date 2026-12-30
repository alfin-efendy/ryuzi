//! Shortcodes in the prompt (emoji-completion-120x40.json). The name and Unicode
//! pairs in emoji.txt follow build 2.1.337's getEmojiSuggestions table order,
//! including aliases after the primary names.

use super::{Draft, List};
use crate::domain::turn::is_whitespace;

fn table() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("emoji.txt")
        .lines()
        .map(|line| line.split_once(' ').unwrap())
}

// eTe and TTo match only the text to the left of the cursor. Draft offsets count chars.
fn suffix(draft: &Draft, closed: bool) -> Option<(usize, String)> {
    let left = &draft.chars()[..draft.cursor()];
    let left = if closed {
        left.strip_suffix(&[':'])?
    } else {
        left
    };
    let start = left.iter().rposition(|&c| c == ':')?;
    let name = &left[start + 1..];
    if (start > 0 && !is_whitespace(left[start - 1]))
        || name.len() < if closed { 1 } else { 2 }
        || !name
            .iter()
            .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '+' | '-'))
    {
        return None;
    }
    Some((start, name.iter().collect()))
}

// xTo: the change from `before` inserted name characters and a closing colon at the cursor, as
// one write or paste does.
fn closed_by_insertion(draft: &Draft, before: &str) -> bool {
    let (chars, cursor) = (draft.chars(), draft.cursor());
    let before: Vec<char> = before.chars().collect();
    let Some(start) = (chars.len().checked_sub(before.len()))
        .filter(|&added| added > 0)
        .and_then(|added| cursor.checked_sub(added))
    else {
        return false;
    };
    chars[..start] == before[..start]
        && chars[cursor..] == before[start..]
        && chars[start..cursor].ends_with(&[':'])
        && chars[start..cursor - 1]
            .iter()
            .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '+' | '-'))
}

pub(super) fn replace(draft: &mut Draft, before: &str) {
    if !closed_by_insertion(draft, before) {
        return;
    }
    if let Some((start, name)) = suffix(draft, true) {
        if let Some((_, glyph)) = table().find(|(key, _)| *key == name) {
            draft.replace_before_cursor(start, glyph);
        }
    }
}

pub(super) fn suggestions(draft: &Draft, old: Option<&List>) -> Option<List> {
    let (start, query) = suffix(draft, false)?;
    let mut matches: Vec<_> = table().filter(|(name, _)| name.contains(&query)).collect();
    if matches.is_empty() {
        return None;
    }
    matches.sort_by_key(|(name, _)| (!name.starts_with(&query), name.len()));
    matches.truncate(20);
    let selected = match old {
        Some(List::Emoji {
            matches: previous,
            selected,
            ..
        }) => matches
            .iter()
            .position(|item| *item == previous[*selected])
            .unwrap_or(0),
        _ => 0,
    };
    Some(List::Emoji {
        start,
        matches,
        selected,
    })
}
