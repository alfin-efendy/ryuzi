//! Result previews in result-kinds-120x40.json. Only the latest shell output is
//! always verbose. Clicking an older result affects just that entry.
use super::{result_rows, wrap, Entry, Role};

const PREVIEW_ROWS: usize = 10;

fn numbered_line(line: &str) -> (&str, &str) {
    let digits = line.trim_start();
    let gutter = digits
        .find(' ')
        .map_or(0, |n| line.len() - digits.len() + n + 1);
    line.split_at(gutter)
}

/// The click predicate in chunk-bf09em2v.js ($e) measures the code before
/// reserving the gutter. A long diff or Write already has its full rows saved.
pub(super) fn expandable(entry: &Entry, width: usize) -> bool {
    match entry {
        Entry::FileChange { full: Some(_), .. } => true,
        Entry::FileChange { rows, .. } if rows[1].starts_with("  ⎿ \u{a0}Wrote ") => {
            let columns = width.saturating_sub(12).max(1);
            rows[2..]
                .iter()
                .map(|row| wrap::cells(numbered_line(row).1).div_ceil(columns).max(1))
                .sum::<usize>()
                > PREVIEW_ROWS
        }
        Entry::FileError { error, .. } => error.matches('\n').count() >= 10,
        _ => false,
    }
}

pub(super) fn file_rows(
    rows: &[String],
    path: &str,
    full: Option<&[String]>,
    width: usize,
    verbose: bool,
    classic: bool,
) -> Vec<String> {
    let mut shown = rows[..2].to_vec();
    if verbose {
        if let Some((verb, _)) = shown[0].split_once('(') {
            shown[0] = format!("{verb}({path})");
        }
        if let Some((prefix, _)) = shown[1].split_once(" to ") {
            shown[1] = format!("{prefix} to {path}");
        }
    }
    let body = full.unwrap_or(&rows[2..]);
    // Keep the recorded preview and its gutter if the numbered rows already fit.
    if shown[1].starts_with("  ⎿ \u{a0}Wrote ")
        && (verbose
            || rows[2..]
                .iter()
                .any(|line| wrap::cells(line) > width.saturating_sub(7)))
    {
        // chunk-bf09em2v.js fe: the ten-row budget includes wrapped code.
        let columns = width.saturating_sub(12).max(1);
        let mut count = 0;
        for line in body {
            if !verbose && shown.len() >= PREVIEW_ROWS + 2 {
                break;
            }
            let (prefix, text) = numbered_line(line);
            let gutter = prefix.len();
            let pieces = wrap::graphemes(
                text,
                columns.saturating_sub(gutter.saturating_sub(5)).max(1),
            );
            let fits = verbose || shown.len() + pieces.len() <= PREVIEW_ROWS + 2;
            for (i, piece) in pieces.into_iter().enumerate() {
                if !verbose && shown.len() >= PREVIEW_ROWS + 2 {
                    break;
                }
                if i == 0 {
                    shown.push(format!("{prefix}{piece}"));
                } else {
                    shown.push(format!("{}{piece}", " ".repeat(gutter)));
                }
            }
            count += usize::from(fits);
        }
        if count < body.len() {
            let extra = body.len() - count;
            let noun = if extra == 1 { "line" } else { "lines" };
            shown.push(format!("     … +{extra} {noun}"));
        }
    } else if verbose {
        shown.extend_from_slice(body);
    } else {
        shown.extend_from_slice(&rows[2..]);
    }
    if classic && !verbose {
        if let Some(last) = shown.last_mut().filter(|s| s.starts_with("     … +")) {
            last.push_str(" (ctrl+o to expand)");
        }
    }
    shown
}

pub(super) fn error_rows(rows: &[String], path: &str, error: &str, width: usize) -> Vec<String> {
    let mut title = rows[0].clone();
    if let Some((verb, _)) = title.split_once('(').filter(|_| !path.is_empty()) {
        title = format!("{verb}({path})");
    }
    let mut shown = vec![title];
    shown.extend(result_rows(std::slice::from_ref(&error.to_owned()), width));
    shown.extend_from_slice(&rows[2..]);
    shown
}

pub(super) fn shell_preview(entry: &Entry, width: usize) -> Option<Entry> {
    let Entry::Shell { line, result } = entry else {
        return None;
    };
    let columns = width.saturating_sub(10).max(10);
    let mut pieces: Vec<_> = result
        .iter()
        .flat_map(|s| wrap::graphemes(s, columns))
        .collect();
    // chunk-z4hp8cxt.js E leaves the fourth row visible when it would stand alone.
    if pieces.len() <= 4 {
        return None;
    }
    let extra = pieces.len() - 3;
    pieces.truncate(3);
    pieces.push(format!("… +{extra} lines"));
    Some(Entry::Shell {
        line: line.clone(),
        result: pieces,
    })
}

pub(super) fn mark_errors(
    rows: &[String],
    roles: &mut [Role],
    entry: &Entry,
    opened: Option<usize>,
    folded: Option<usize>,
) {
    let mut failed = false;
    for (row, role) in rows.iter().zip(roles) {
        let title = row.starts_with("● ");
        if title {
            failed = match entry {
                Entry::FileError { .. } => true,
                Entry::Group(members) => members
                    .iter()
                    .any(|m| m.failed && m.detail.as_ref().is_some_and(|(name, _)| name == row)),
                _ => false,
            };
        }
        if failed && !row.is_empty() {
            *role = Role::Failed(
                if title { opened } else { opened.or(folded) },
                opened.is_some(),
            );
        }
    }
}
