//! `--tmux` and `--tmux=classic`. On Windows neither runs tmux: the launch is refused
//! (fixtures/background/tmux-launch-piped.json). Elsewhere a launch with a worktree is parsed as
//! any other, which does not implement it.

use super::{help, hidden, refused, Invocation, UsageError};

/// What the launch `args` answers because of its `--tmux`, or `None` to parse it as before.
pub(super) fn parse(args: &[&str]) -> Option<Result<Invocation, UsageError>> {
    let (mut plain, mut classic, mut worktree, mut command) = (false, false, false, false);
    let mut rest = Vec::with_capacity(args.len());
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        match word {
            "--" => {
                rest.push(word);
                rest.extend(words);
                break;
            }
            // A background launch is not one of these.
            "--bg" | "--background" => return None,
            // A command's own words are its own.
            "--tmux" if !command => {
                plain = true;
                continue;
            }
            "--tmux=classic" if !command => classic = true,
            "-w" | "--worktree" if !command => {
                worktree = true;
                rest.push(word);
                rest.extend(words.next_if(|name| !name.starts_with('-')));
                continue;
            }
            _ if !command && word.starts_with("--worktree=") => worktree = true,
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
    if worktree && (plain || classic) {
        return cfg!(windows).then_some(Ok(Invocation::TmuxWorktree));
    }
    if !plain {
        return None;
    }
    Some(match super::parse_words(&rest) {
        Ok(
            Invocation::Interactive { .. } | Invocation::Print(_) | Invocation::RootPrompt(_),
        ) => refused("Error: --tmux requires --worktree"),
        other => other,
    })
}

/// Whether the option `word` always takes the next word as its value.
fn takes_value_always(word: &str) -> bool {
    help::term(word)
        .or_else(|| hidden::signature(word))
        .is_some_and(|term| term.contains('<'))
}
