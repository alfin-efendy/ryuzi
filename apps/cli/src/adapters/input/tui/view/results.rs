//! Result previews in result-kinds-120x40.json. Only the latest shell output is
//! always verbose. Clicking an older result affects just that entry.
use super::{own_colours, result_rows, wrap, Entry, Laid, Role};

const PREVIEW_ROWS: usize = 10;

fn numbered_line(line: &str) -> (&str, &str) {
    let digits = line.trim_start();
    let gutter = digits
        .find(' ')
        .map_or(0, |n| line.len() - digits.len() + n + 1);
    line.split_at(gutter)
}

/// The errors of missing tools that joined a change's `rows` under its own
/// (fixtures/terminal/missing-tool-after-change-120x40.json).
pub(super) fn joined_errors(rows: &[String]) -> &[String] {
    let joined = rows.iter().skip(2).rev();
    let joined = joined.take_while(|row| row.starts_with("  ⎿ ")).count();
    &rows[rows.len() - joined..]
}

/// The click predicate in chunk-bf09em2v.js ($e) measures the code before
/// reserving the gutter. A long diff or Write already has its full rows saved.
pub(super) fn expandable(entry: &Entry, width: usize) -> bool {
    match entry {
        Entry::FileChange { full: Some(_), .. } => true,
        Entry::FileChange { rows, .. } if rows[1].starts_with("  ⎿ \u{a0}Wrote ") => {
            let columns = width.saturating_sub(12).max(1);
            rows[2..rows.len() - joined_errors(rows).len()]
                .iter()
                .map(|row| wrap::cells(numbered_line(row).1).div_ceil(columns).max(1))
                .sum::<usize>()
                > PREVIEW_ROWS
        }
        Entry::ShellChange(change) => change.expandable(),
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
    // The change is laid out on its own: its full rows never hold the errors under it.
    let errors = joined_errors(rows);
    let rows = &rows[..rows.len() - errors.len()];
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
    shown.extend_from_slice(errors);
    shown
}

/// The cells a selection never takes of [`file_rows`]: none of the call's row, and of a Write
/// preview's rows the line numbers and the space after them
/// (fixtures/terminal/copy-soft-wraps-120x40.json, write).
pub(super) fn file_gutters(rows: &[String]) -> Vec<(usize, usize)> {
    let mut gutters = Vec::new();
    if rows.first().is_some_and(|row| row.starts_with("● ")) {
        gutters.push((0, 0));
    }
    let wrote = "  ⎿ \u{a0}Wrote ";
    if !rows.get(1).is_some_and(|row| row.starts_with(wrote)) {
        return gutters;
    }
    // The numbers are right-aligned in one column, so the first tells its width.
    let numbers = rows[2..].iter().find_map(|row| {
        let text = row.trim_start();
        let digits = text.chars().take_while(char::is_ascii_digit).count();
        (digits > 0).then(|| row.len() - text.len() + digits + 1)
    });
    if let Some(numbers) = numbers {
        let own = rows.len() - joined_errors(rows).len();
        let numbered = rows[..own].iter().enumerate().skip(2);
        gutters.extend(
            numbered
                .filter(|(_, row)| !row.starts_with("     … +"))
                .map(|(index, _)| (index, numbers)),
        );
    }
    gutters
}

pub(super) fn error_rows(rows: &[String], path: &str, error: &str, width: usize) -> Laid {
    let mut title = rows[0].clone();
    if let Some((verb, _)) = title.split_once('(').filter(|_| !path.is_empty()) {
        title = format!("{verb}({path})");
    }
    let mut shown = Laid::from(vec![title]).selectable_call();
    shown.append(result_rows(std::slice::from_ref(&error.to_owned()), width));
    shown.append(rows[2..].to_vec().into());
    shown
}

/// The command of shell mode `entry` as it shows once another came after it, where that differs:
/// without the empty rows its output ends with (thinking-with-calls-120x40.json, shellMode), and
/// with more than four rows cut to three. Whether it was cut.
pub(in super::super) fn shell_preview(entry: &Entry, width: usize) -> Option<(Entry, bool)> {
    let Entry::Shell { line, result } = entry else {
        return None;
    };
    let shown = (result.iter()).rposition(|row| !own_colours::empty(row));
    let shown = shown.map_or(result.len(), |last| last + 1);
    let ended = shown < result.len();
    let result = &result[..shown];
    let columns = width.saturating_sub(10).max(10);
    let mut pieces = Vec::new();
    // Whether a line ends with the third piece, the last one shown when the rest is cut.
    let mut whole = false;
    for line in result {
        pieces.extend(wrap::graphemes(line, columns));
        whole |= pieces.len() == 3;
    }
    // chunk-z4hp8cxt.js E leaves the fourth row visible when it would stand alone.
    let cut = pieces.len() > 4;
    if !cut && !ended {
        return None;
    }
    if cut {
        let extra = pieces.len() - 3;
        pieces.truncate(3);
        // An own colour goes on into the count, but not out of a line whose rest is cut
        // (own-colours-120x40.json, bang-full `edges` and fold-full `after`).
        let coloured = result.iter().any(|line| own_colours::held(line));
        let edge = match coloured && !whole {
            true => own_colours::FRESH.into(),
            false => String::new(),
        };
        pieces.push(format!("{edge}… +{extra} lines"));
    }
    let entry = Entry::Shell {
        line: line.clone(),
        result: if cut { pieces } else { result.to_vec() },
    };
    Some((entry, cut))
}

pub(super) fn mark_errors(
    rows: &[String],
    roles: &mut [Role],
    entry: &Entry,
    opened: Option<usize>,
    folded: Option<usize>,
) {
    let mut failed = false;
    // Whether the row is one of a call's own, before its result.
    let mut call = false;
    for (row, role) in rows.iter().zip(roles) {
        let title = row.starts_with("● ");
        call = title || call && !row.starts_with("  ⎿");
        if call && !title && matches!(entry, Entry::Group(_)) {
            continue;
        }
        if title {
            failed = match entry {
                Entry::FileError { .. } => true,
                Entry::Group(members) => members
                    .iter()
                    .filter_map(|m| m.detail.as_ref().map(|(name, _)| (name, m.failed)))
                    // The row holds the whole call, or the first cells of one that wraps.
                    .filter(|(name, _)| name.starts_with(row.as_str()))
                    .min_by_key(|(name, _)| name.len())
                    .is_some_and(|(_, failed)| failed),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// fixtures/terminal/missing-tool-after-change-120x40.json, two: the errors of two missing
    /// tools follow the whole file that stands for a preview cut short.
    #[test]
    fn two_missing_tools_errors_follow_the_whole_change() {
        let errors = [
            "  ⎿ \u{a0}Error: No such tool available: MultiEdit",
            "  ⎿ \u{a0}Error: No such tool available: NotebookRead",
        ];
        let owned = |rows: &[&str]| rows.iter().map(|row| row.to_string()).collect::<Vec<_>>();
        let mut rows = owned(&[
            "● Write(a.txt)",
            "  ⎿ \u{a0}Wrote 2 lines to a.txt",
            "      1 one",
            "     … +1 line",
        ]);
        rows.extend(owned(&errors));
        let full = owned(&["      1 one", "      2 two"]);
        let shown = file_rows(&rows, "a.txt", Some(&full), 120, true, false);
        assert_eq!(shown[2..4], full);
        assert_eq!(shown[4..], errors);
        let classic = file_rows(&rows, "a.txt", Some(&full), 120, false, true);
        assert_eq!(classic[3], "     … +1 line (ctrl+o to expand)");
        assert_eq!(classic[4..], errors);
    }

    /// Not recorded: an Edit whose diff is cut behind its size keeps its whole diff apart, as a
    /// long Write keeps its file, and the error follows it.
    #[test]
    fn a_missing_tools_error_follows_an_edits_whole_diff() {
        let owned = |rows: &[&str]| rows.iter().map(|row| row.to_string()).collect::<Vec<_>>();
        let rows = owned(&[
            "● Update(a.txt)",
            "  ⎿ \u{a0}Added 1 line, removed 1 line",
            "     … +2 lines (~240 KB)",
            "  ⎿ \u{a0}Error: No such tool available: MultiEdit",
        ]);
        let full = owned(&["      1 -one", "      1 +two"]);
        let shown = file_rows(&rows, "a.txt", Some(&full), 120, true, false);
        assert_eq!(shown[2..4], full);
        assert_eq!(shown[4..], rows[3..]);
        let short = file_rows(&rows, "a.txt", Some(&full), 120, false, false);
        assert_eq!(short, rows);
    }
}
