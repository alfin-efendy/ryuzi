//! A file change as its preview and its result show it (docs/plans/001-product-design.md "Action and
//! permission"): the line diff between a file's text before a Write or an Edit and after it,
//! grouped in hunks as a unified diff groups them, with up to three lines of context around each
//! run of changed lines, and the removed lines of a run before its added lines
//! (fixtures/authorization/write-over-and-edit-failures-120x40.json: the replace_all preview of
//! multi.txt shows both removed lines, then both added lines).

/// The lines of context a hunk keeps around its changes; runs of changes closer together than
/// twice this share a hunk.
const CONTEXT: usize = 3;

/// The most cells of the table that finds the lines two texts share; texts that differ in more
/// lines than its square root allows are shown as every line removed and every line added.
const MOST_CELLS: usize = 16_000_000;

/// How a line of a hunk takes part in the change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Context,
    Removed,
    Added,
}

/// A line of a hunk, without its line end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub kind: Kind,
    pub text: String,
}

/// A run of changes with its context: the line of the old text it starts at, counted from 1, and
/// its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub old_start: usize,
    pub lines: Vec<Line>,
}

/// The hunks that turn `old` into `new`, compared line by line, each line with its line end;
/// none when they are the same.
pub fn hunks(old: &str, new: &str) -> Vec<Hunk> {
    let old: Vec<&str> = old.split_inclusive('\n').collect();
    let new: Vec<&str> = new.split_inclusive('\n').collect();
    let script = script(&old, &new);
    let changed: Vec<usize> = script
        .iter()
        .enumerate()
        .filter(|(_, step)| !matches!(step, Step::Same(..)))
        .map(|(at, _)| at)
        .collect();
    let mut hunks = Vec::new();
    let mut at = 0;
    while at < changed.len() {
        let first = changed[at];
        let mut last = first;
        while at + 1 < changed.len() && changed[at + 1] - last <= 2 * CONTEXT + 1 {
            at += 1;
            last = changed[at];
        }
        at += 1;
        let start = first.saturating_sub(CONTEXT);
        let end = (last + CONTEXT + 1).min(script.len());
        let old_start = script[..start]
            .iter()
            .filter(|step| !matches!(step, Step::Added(_)))
            .count()
            + 1;
        let lines = script[start..end]
            .iter()
            .map(|step| match *step {
                Step::Same(index) => line(Kind::Context, old[index]),
                Step::Removed(index) => line(Kind::Removed, old[index]),
                Step::Added(index) => line(Kind::Added, new[index]),
            })
            .collect();
        hunks.push(Hunk { old_start, lines });
    }
    hunks
}

/// The lines a hunk adds and the lines it removes, over all `hunks`.
pub fn counts(hunks: &[Hunk]) -> (usize, usize) {
    let count = |kind| {
        hunks
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .filter(|line| line.kind == kind)
            .count()
    };
    (count(Kind::Added), count(Kind::Removed))
}

fn line(kind: Kind, text: &str) -> Line {
    let text = text.strip_suffix('\n').unwrap_or(text);
    Line {
        kind,
        text: text.strip_suffix('\r').unwrap_or(text).to_owned(),
    }
}

/// A step of the script that turns the old lines into the new: a line both keep (its index in
/// the old), or one removed from the old or added from the new.
#[derive(Debug, Clone, Copy)]
enum Step {
    Same(usize),
    Removed(usize),
    Added(usize),
}

/// The script from `old` to `new` that keeps the most lines, each run of changes with its
/// removals first.
fn script(old: &[&str], new: &[&str]) -> Vec<Step> {
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (
        &old[prefix..old.len() - suffix],
        &new[prefix..new.len() - suffix],
    );
    let mut steps: Vec<Step> = (0..prefix).map(Step::Same).collect();
    // The longest common subsequence of the middle lines, from the end.
    let shared = match (a.len() + 1).saturating_mul(b.len() + 1) <= MOST_CELLS {
        true => {
            let width = b.len() + 1;
            let mut table = vec![0u32; (a.len() + 1) * width];
            for i in (0..a.len()).rev() {
                for j in (0..b.len()).rev() {
                    table[i * width + j] = match a[i] == b[j] {
                        true => table[(i + 1) * width + j + 1] + 1,
                        false => table[(i + 1) * width + j].max(table[i * width + j + 1]),
                    };
                }
            }
            let (mut i, mut j, mut pairs) = (0, 0, Vec::new());
            while i < a.len() && j < b.len() {
                if a[i] == b[j] {
                    pairs.push((i, j));
                    i += 1;
                    j += 1;
                } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
                    i += 1;
                } else {
                    j += 1;
                }
            }
            pairs
        }
        false => Vec::new(),
    };
    let (mut i, mut j) = (0, 0);
    for (si, sj) in shared.into_iter().chain([(a.len(), b.len())]) {
        steps.extend((i..si).map(|at| Step::Removed(prefix + at)));
        steps.extend((j..sj).map(|at| Step::Added(prefix + at)));
        if si < a.len() {
            steps.push(Step::Same(prefix + si));
        }
        (i, j) = (si + 1, sj + 1);
    }
    let from = old.len() - suffix;
    steps.extend((0..suffix).map(|at| Step::Same(from + at)));
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(hunk: &Hunk) -> Vec<String> {
        hunk.lines
            .iter()
            .map(|line| {
                let sign = match line.kind {
                    Kind::Context => ' ',
                    Kind::Removed => '-',
                    Kind::Added => '+',
                };
                format!("{sign}{}", line.text)
            })
            .collect()
    }

    /// The overwrite and replace_all previews of
    /// fixtures/authorization/write-over-and-edit-failures-120x40.json: one hunk each, its
    /// removed lines before its added lines.
    #[test]
    fn a_changed_run_shows_its_removed_lines_before_its_added_lines() {
        let one = hunks("old line\n", "new line\n");
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].old_start, 1);
        assert_eq!(lines(&one[0]), ["-old line", "+new line"]);
        let two = hunks("x = 1\nx = 1\n", "x = 2\nx = 2\n");
        assert_eq!(lines(&two[0]), ["-x = 1", "-x = 1", "+x = 2", "+x = 2"]);
        assert_eq!(counts(&two), (2, 2));
        assert!(hunks("same\n", "same\n").is_empty());
    }

    /// Three lines of context around a change; changes more than six unchanged lines apart get
    /// hunks of their own, each starting at its first old line.
    #[test]
    fn hunks_keep_three_lines_of_context_and_split_far_changes() {
        let text = |changed: &[(usize, &str)]| -> String {
            (1..=20)
                .map(|n| match changed.iter().find(|(at, _)| *at == n) {
                    Some((_, word)) => format!("{word}\n"),
                    None => format!("{n}\n"),
                })
                .collect()
        };
        let old = text(&[]);
        let new = text(&[(5, "five"), (18, "eighteen")]);
        let found = hunks(&old, &new);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].old_start, 2);
        assert_eq!(
            lines(&found[0]),
            [" 2", " 3", " 4", "-5", "+five", " 6", " 7", " 8"]
        );
        assert_eq!(found[1].old_start, 15);
        let near = text(&[(5, "five"), (12, "twelve")]);
        assert_eq!(hunks(&old, &near).len(), 1);
        let apart = text(&[(5, "five"), (13, "thirteen")]);
        assert_eq!(hunks(&old, &apart).len(), 2);
    }

    /// An added line between kept ones, and a file that gains its first lines.
    #[test]
    fn insertions_and_a_new_text_are_added_lines() {
        let found = hunks("a\nc\n", "a\nb\nc\n");
        assert_eq!(lines(&found[0]), [" a", "+b", " c"]);
        let created = hunks("", "one\ntwo\n");
        assert_eq!(lines(&created[0]), ["+one", "+two"]);
    }
}
