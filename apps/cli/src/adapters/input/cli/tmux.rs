//! `--tmux` and `--tmux=classic`. On Windows neither runs tmux: the launch is refused
//! (fixtures/background/tmux-launch-piped.json). Elsewhere a launch with a worktree is parsed as
//! any other, which does not implement it.

use super::{help, hidden, refused, Invocation, UsageError};

/// What the launch `args` answers because of its `--tmux`, or `None` to parse it as before.
///
/// With a worktree the option counts wherever it stands, also after a command, for the comparator
/// looks for both before it reads a command (chunk-qeekhzgc.js, `B_e`). Without one, a command's
/// own words are its own.
pub(super) fn parse(args: &[&str]) -> Option<Result<Invocation, UsageError>> {
    // The commands of background Sessions answer first.
    if let Some(&("attach" | "kill" | "logs" | "respawn" | "rm" | "stop")) = args.first() {
        return None;
    }
    let (mut tmux, mut plain, mut worktree, mut command) = (false, false, false, false);
    let mut rest = Vec::with_capacity(args.len());
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        match word {
            "--" => {
                rest.push(word);
                rest.extend(words);
                break;
            }
            // A background launch and a desktop launch are not among these.
            "--bg" | "--background" | "--desktop" => return None,
            "--tmux" => {
                tmux = true;
                if !command {
                    plain = true;
                    continue;
                }
            }
            "--tmux=classic" => tmux = true,
            "-w" | "--worktree" => {
                worktree = true;
                rest.push(word);
                rest.extend(words.next_if(|name| !name.starts_with('-')));
                continue;
            }
            _ if word.starts_with("--worktree=") => worktree = true,
            // An option's required value is no flag and no command.
            _ if takes_value_always(word) => {
                rest.push(word);
                rest.extend(words.next());
                continue;
            }
            _ => command |= hidden::may_name_command(word),
        }
        rest.push(word);
    }
    if worktree && tmux {
        return cfg!(windows).then_some(Ok(Invocation::TmuxWorktree));
    }
    if !plain {
        return None;
    }
    Some(match super::parse_words(&rest) {
        Ok(Invocation::Interactive { .. } | Invocation::Print(_) | Invocation::RootPrompt(_)) => {
            refused("Error: --tmux requires --worktree")
        }
        other => other,
    })
}

/// Whether the option `word` always takes the next word as its value.
fn takes_value_always(word: &str) -> bool {
    help::term(word)
        .or_else(|| hidden::signature(word))
        .is_some_and(|term| term.contains('<'))
}

/// Proof of the gate: a type error that only a build for Windows sees.
#[cfg(windows)]
pub fn proof_of_the_gate() -> u32 {
    "gate"
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// The comparator looks for `--tmux` and `-w` before it knows any command and skips only the
    /// values of options (chunk-qeekhzgc.js `B_e`, called by the entry module `cli`), so a word
    /// before them that names a command changes nothing.
    #[test]
    fn a_worktree_launch_is_refused_after_any_word() {
        for args in [
            &["-p", "test", "-w", "c12wt", "--tmux"][..],
            &["mcp", "list", "-w", "c12wt", "--tmux"],
            &["mcp", "list", "--worktree=c12wt", "--tmux=classic"],
            &["--tmux", "mcp", "list", "-w"],
        ] {
            let refused = matches!(parse(args), Some(Ok(Invocation::TmuxWorktree)));
            assert!(refused, "{args:?}");
        }
    }

    /// The launches the comparator answers before it looks for `--tmux`, the desktop launch it
    /// refuses for another reason, and words that are no options.
    #[test]
    fn other_launches_keep_their_answer() {
        for args in [
            &["logs", "1a2b3c4d", "-w", "c12wt", "--tmux"][..],
            &["--bg", "-w", "c12wt", "--tmux", "Say hi."],
            &["--desktop", "-w", "c12wt", "--tmux"],
            &["-w", "c12wt", "--model", "--tmux"],
            &["-w", "c12wt", "--", "--tmux"],
            &["mcp", "list", "--tmux"],
        ] {
            assert!(parse(args).is_none(), "{args:?}");
        }
    }
}
