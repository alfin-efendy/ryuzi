//! What a shell command did to a Git repository, read from the command and what it printed, as
//! print mode reports it in system/vcs_state_changed records
//! (fixtures/print/stream-json-session-state-records.json, the shell cases; chunk-19h2agpx.js,
//! the function that writes them, offset 704648). A commit names its branch, a push each branch
//! it pushed, a merge and a rebase none.

use std::sync::LazyLock;

use regex::Regex;

/// One change: its kind (`commit`, `push`, `merge` or `rebase`) and the branch it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: &'static str,
    pub branch: Option<String>,
}

/// `git <subcommand>`, with `-c name=value` and `--name=value` options between, then `after`.
fn subcommand(name: &str, after: &str) -> Regex {
    Regex::new(&format!(
        r"\bgit(?:\s+-[cC]\s+\S+|\s+--[^\s=]+=\S+)*\s+{name}\b{after}"
    ))
    .expect("a valid pattern")
}

static GIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bgit\b").expect("a valid pattern"));
static COMMIT: LazyLock<Regex> = LazyLock::new(|| subcommand("commit", ""));
static CHERRY_PICK: LazyLock<Regex> = LazyLock::new(|| subcommand("cherry-pick", ""));
static PUSH: LazyLock<Regex> = LazyLock::new(|| subcommand("push", ""));
// `merge`, but not `merge-base` or another command that starts with it.
static MERGE: LazyLock<Regex> = LazyLock::new(|| subcommand("merge", "(?:[^-]|$)"));
static REBASE: LazyLock<Regex> = LazyLock::new(|| subcommand("rebase", ""));
static DRY_RUN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\s)(?:-n|--dry-run)(?:\s|$)").expect("a valid pattern"));
/// The line `git commit` prints first: `[<branch> <sha>]` or `[detached HEAD <sha>]`.
static COMMITTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\[(?:([A-Za-z0-9_./-]+)|detached HEAD)(?: \(root-commit\))? ([0-9a-f]{4,})\]")
        .expect("a valid pattern")
});
/// A ref line of `git push`: `<source> -> <destination>` after a new branch or a range.
static PUSHED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^[\s&&[^\n\r\x{2028}\x{2029}]]*(?:[+\-*!=]\s*)?(?:\[new branch\]|[0-9a-f]+\.\.+[0-9a-f]+)\s+(\S+)\s*->\s*(\S+)",
    )
    .expect("a valid pattern")
});

/// The changes the shell command `command` made, from its `output` (standard output and error
/// together) and its exit `code`, in the order the records tell them: the commit, the pushes,
/// then the last merge or rebase.
pub fn changes(command: &str, output: &str, code: Option<i32>) -> Vec<Change> {
    let output = &plain(output);
    let mut changes = Vec::new();
    if COMMIT.is_match(command) || CHERRY_PICK.is_match(command) {
        if let Some(found) = COMMITTED.captures(output) {
            let branch = found.get(1).map(|branch| branch.as_str().to_owned());
            changes.push(Change {
                kind: "commit",
                branch,
            });
        }
    }
    let unnamed = || Change {
        kind: "push",
        branch: None,
    };
    if pushed(command, output) {
        let all = pushed_branches(output);
        let named: Vec<String> = all.iter().filter(|b| is_branch(b)).cloned().collect();
        if named.len() < all.len().max(1) {
            changes.push(unnamed());
        }
        changes.extend(named.into_iter().map(|branch| Change {
            kind: "push",
            branch: Some(branch),
        }));
    } else {
        let unquoted = match GIT.is_match(command) {
            true => unquote(command),
            false => String::new(),
        };
        if code == Some(0) && PUSH.is_match(&unquoted) && !DRY_RUN.is_match(after_push(&unquoted)) {
            changes.push(unnamed());
        }
    }
    let merged = MERGE.is_match(command)
        && (output.contains("Fast-forward") || output.contains("Merge made by"));
    let rebased = REBASE.is_match(command) && output.contains("Successfully rebased");
    if rebased {
        changes.push(Change {
            kind: "rebase",
            branch: None,
        });
    } else if merged {
        changes.push(Change {
            kind: "merge",
            branch: None,
        });
    }
    changes
}

/// Whether `command` pushed a branch that `output` names: a push that is no dry run, with a ref
/// line under a `To` line or, failing that, one whose destination is not the source's remote
/// branch.
fn pushed(command: &str, output: &str) -> bool {
    if !PUSH.is_match(command) || DRY_RUN.is_match(after_push(command)) {
        return false;
    }
    !pushed_branches(output).is_empty()
        || PUSHED.captures_iter(output).any(|found| {
            let (source, destination) = (&found[1], &found[2]);
            !destination.ends_with(&format!("/{source}"))
        })
}

/// What follows the first `git push` of `command`, up to the next one and the end of its command.
fn after_push(command: &str) -> &str {
    let Some(found) = PUSH.find(command) else {
        return "";
    };
    let rest = &command[found.end()..];
    let rest = PUSH.find(rest).map_or(rest, |next| &rest[..next.start()]);
    rest.split(['&', '|', ';', '\n']).next().unwrap_or_default()
}

/// The destinations of the ref lines under each `To` line of a push's `output`, each once.
fn pushed_branches(output: &str) -> Vec<String> {
    let lines: Vec<&str> = output.split('\n').filter(|line| !line.is_empty()).collect();
    let mut branches: Vec<String> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if !line.starts_with("To ") {
            continue;
        }
        let refs = lines[at + 1..]
            .iter()
            .take_while(|line| line.starts_with(char::is_whitespace));
        for line in refs {
            if let Some(found) = PUSHED.captures(line) {
                let branch = found[2].to_owned();
                if !branches.contains(&branch) {
                    branches.push(branch);
                }
            }
        }
    }
    branches
}

/// A destination that names a branch: not HEAD, no option and no number.
fn is_branch(name: &str) -> bool {
    let digits = name.strip_prefix('#').unwrap_or(name);
    name != "HEAD"
        && !name.starts_with('-')
        && !(!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// `output` without the line-clearing escapes, with cursor moves and carriage returns as line
/// ends.
fn plain(output: &str) -> String {
    static CLEAR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]*K").expect("a valid pattern"));
    static COLUMN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\x1b\[[0-9]*G").expect("a valid pattern"));
    let output = CLEAR.replace_all(output, "");
    COLUMN.replace_all(&output, "\n").replace('\r', "\n")
}

/// `command` with each closed quoted string replaced by one space. A double quote that no
/// unescaped double quote closes, or whose escape ends the line, closes nothing, and quotes
/// before where its search ended stay as they are.
fn unquote(command: &str) -> String {
    let chars: Vec<char> = command.chars().collect();
    let mut out = String::new();
    let (mut copied, mut searched, mut at) = (0, 0, 0);
    while let Some(open) = (at..chars.len()).find(|&i| chars[i] == '\'' || chars[i] == '"') {
        let close = if chars[open] == '\'' {
            (open + 1..chars.len()).find(|&i| chars[i] == '\'')
        } else if open >= searched {
            let mut i = open + 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] != '\\' {
                    i += 1;
                } else if chars
                    .get(i + 1)
                    .is_none_or(|next| "\n\r\u{2028}\u{2029}".contains(*next))
                {
                    break;
                } else {
                    i += 2;
                }
            }
            match chars.get(i) {
                Some('"') => Some(i),
                _ => {
                    searched = i;
                    None
                }
            }
        } else {
            None
        };
        match close {
            Some(close) => {
                out.extend(&chars[copied..open]);
                out.push(' ');
                copied = close + 1;
                at = close + 1;
            }
            None => at = open + 1,
        }
    }
    out.extend(&chars[copied..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(kind: &'static str, branch: Option<&str>) -> Change {
        Change {
            kind,
            branch: branch.map(str::to_owned),
        }
    }

    #[test]
    fn the_recorded_commands_report_their_change() {
        let push = "branch 'main' set up to track 'origin/main'.\nTo ../origin.git\n * [new branch]      main -> main\n";
        assert_eq!(
            changes("git push -u origin main", push, Some(0)),
            [change("push", Some("main"))]
        );
        let merge = "Merge made by the 'ort' strategy.\n f.txt | 1 +\n";
        assert_eq!(
            changes("git merge --no-edit feature", merge, Some(0)),
            [change("merge", None)]
        );
        let rebase = "Rebasing (1/1)\rSuccessfully rebased and updated refs/heads/feature.\n";
        assert_eq!(
            changes("git rebase main", rebase, Some(0)),
            [change("rebase", None)]
        );
        let commit = "warning: in the working copy of 'c.txt', LF will be replaced by CRLF\n[main 60ead25] third\n 1 file changed\n";
        assert_eq!(
            changes(
                "echo c > c.txt && git add c.txt && git commit -m third",
                commit,
                Some(0)
            ),
            [change("commit", Some("main"))]
        );
    }

    #[test]
    fn a_push_without_a_ref_line_or_on_a_dry_run() {
        assert_eq!(
            changes("git push", "Everything up-to-date\n", Some(0)),
            [change("push", None)]
        );
        assert_eq!(changes("git push", "fatal: no remote\n", Some(128)), []);
        assert_eq!(
            changes("git push --dry-run", "Everything up-to-date\n", Some(0)),
            []
        );
        assert_eq!(changes("echo 'git push'", "git push\n", Some(0)), []);
        let tag = "To ../origin.git\n * [new branch]      HEAD -> HEAD\n";
        assert_eq!(
            changes("git push origin HEAD", tag, Some(0)),
            [change("push", None)]
        );
    }

    #[test]
    fn a_detached_commit_and_a_merge_base_name_nothing_more() {
        assert_eq!(
            changes("git commit -m x", "[detached HEAD 1a2b3c4] x\n", Some(0)),
            [change("commit", None)]
        );
        assert_eq!(changes("git merge-base a b", "Fast-forward\n", Some(0)), []);
        assert_eq!(
            changes("git -c core.x=y merge main", "Fast-forward\n", Some(0)),
            [change("merge", None)]
        );
    }

    #[test]
    fn unquote_replaces_closed_quotes_only() {
        assert_eq!(unquote(r#"echo "a b" 'c' d"#), "echo     d");
        assert_eq!(unquote(r#"echo "open 'x'"#), r#"echo "open  "#);
    }
}
