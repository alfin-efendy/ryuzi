//! `rm <id>` (chunk-06334fgv.js `cRc`; fixtures/background/rm-piped.json and
//! bg-worktree-permission.json): the job whose id starts with `<id>` is removed, its Session
//! ended first, its worktree and branch with it when nothing keeps them, and its conversation
//! kept.

use std::process::ExitCode;

use super::{answer, refuse, report, unsupported};
use crate::adapters::output::daemon;
use crate::domain::removal::{self, Consent, Pin};

/// What `rm --help` says under its usage line (bg-launch-options-piped.json, `help`).
const HELP: &str = "If it's safe, remove a background session from the list and delete its worktree. Its conversation is kept: `ryuzi --resume` lists it. Unlike `stop`, works on already-exited sessions.
  --discard-unpushed <commit>@<worktree-id>  also discard the worktree's unpushed commits (and any uncommitted changes) while it is still the same worktree at that commit — pass the value a previous 'ryuzi rm <id>' reported
  --force-remove-worktree <worktree-id>      delete the worktree directory even though the WorktreeRemove hook or git couldn't remove it (its repository must list it as a worktree, or have dropped it in a removal that couldn't delete it; no uncommitted changes to tracked files, submodules included; the branch is kept) — pass the value a previous 'ryuzi rm <id>' reported";
/// The usage line of `rm` (rm-piped.json `negativePaths[1]`).
const USAGE: &str = "Usage: ryuzi rm <id> [--discard-unpushed <commit>@<worktree-id>] [--force-remove-worktree <worktree-id>]";

/// What the words after `rm` name.
#[derive(Debug, PartialEq, Eq)]
struct Words<'a> {
    id: &'a str,
    consent: Consent,
    /// The operands after the id, which are ignored.
    extra: Vec<&'a str>,
}

/// The words after `rm` as the reference reads them: the first operand is the id, each consent
/// takes the next word or the text after `=`, in any case, and the first option that is none of
/// them ends the reading. The error is the refusal's text, or `None` for a request for help.
fn parsed(words: &[String]) -> Result<Words<'_>, Option<String>> {
    let mut consent = Consent::default();
    let (mut id, mut extra) = (None, Vec::new());
    let refused = |why: &str| Err(Some(format!("{why}\n{USAGE}")));
    let taken = |name: &str, value: &str| {
        refused(&format!(
            "option '{name}' takes the {value} value shown by a previous 'ryuzi rm <id>' refusal"
        ))
    };
    let mut words = words.iter().map(String::as_str);
    while let Some(word) = words.next() {
        let (name, joined) = match word.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value)),
            _ => (word, None),
        };
        match name {
            "--discard-unpushed" => {
                let value = joined.or_else(|| words.next()).unwrap_or_default();
                let value = value.to_lowercase();
                let pin = value.split_once('@').filter(|(head, worktree)| {
                    removal::is_commit(head) && removal::is_worktree_id(worktree)
                });
                let Some((head, worktree)) = pin else {
                    return taken(name, "<commit>@<worktree-id>");
                };
                consent.discard = Some(Pin {
                    head: head.to_owned(),
                    worktree: worktree.to_owned(),
                });
            }
            "--force-remove-worktree" => {
                let value = joined.or_else(|| words.next()).unwrap_or_default();
                let value = value.to_lowercase();
                if !removal::is_worktree_id(&value) {
                    return taken(name, "<worktree-id>");
                }
                consent.force = Some(value);
            }
            _ => match word {
                "--help" | "-h" => return Err(None),
                "--debug" | "-d" | "--debug-to-stderr" | "-d2e" => {}
                "--debug-file" | "--setting-sources" => {
                    words.next();
                }
                option if option.starts_with('-') => {
                    return refused(&format!("unknown option '{option}'"))
                }
                operand if id.is_none() => id = Some(operand),
                operand => extra.push(operand),
            },
        }
    }
    match id.filter(|id| !id.is_empty()) {
        Some(id) => Ok(Words { id, consent, extra }),
        None => Err(Some(USAGE.to_owned())),
    }
}

/// `rm <id>`.
pub fn rm(words: &[String]) -> ExitCode {
    if let Some(refused) = super::refused_off("rm", None) {
        return refused;
    }
    let Words { id, consent, extra } = match parsed(words) {
        Ok(words) => words,
        Err(Some(message)) => return refuse(&message, 1),
        Err(None) => return super::explained(USAGE, HELP),
    };
    if !extra.is_empty() {
        report(format!(
            "warning: extra arguments ignored: {}",
            extra.join(" ")
        ));
    }
    let Some(profile) = daemon::Profile::current() else {
        return unsupported();
    };
    match daemon::remove(&profile, id, &consent) {
        daemon::Rm::NoMatch => refuse(&format!("No session matching '{id}'"), 1),
        daemon::Rm::Ambiguous(shorts) => refuse(
            &format!(
                "'{id}' matches more than one session: {}",
                shorts.join(", ")
            ),
            1,
        ),
        daemon::Rm::Unconfirmed(short, reason) => {
            let reason = reason.unwrap_or_else(|| {
                "the background service may be restarting. Try again in a moment.".into()
            });
            refuse(&format!("couldn't remove {short} — {reason}"), 1)
        }
        daemon::Rm::Kept {
            short,
            path,
            reason,
        } => {
            let _ = answer(&removal::kept(&short, &path, &reason));
            ExitCode::FAILURE
        }
        daemon::Rm::Removed(short, what) => answer(&removal::removed(&short, &what)),
        daemon::Rm::Left(short, why) => refuse(
            &format!(
                "couldn't remove {short} — couldn't remove the session's state directory ({why})"
            ),
            1,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";
    const HEAD: &str = "89abcdef0123456789abcdef0123456789abcdef";

    /// chunk-06334fgv.js `cRc`: the first operand is the id and each consent takes its value as
    /// the next word or after `=`, in any case; a wrong value and an unknown option are refused
    /// with the usage line.
    #[test]
    fn rm_reads_its_id_and_its_consents() {
        let owned = |words: &[&str]| -> Vec<String> {
            words.iter().map(|word| (*word).to_owned()).collect()
        };
        let pin = format!("--discard-unpushed={HEAD}@{ID}");
        let upper = ID.to_uppercase();
        let words = owned(&[
            "0c12",
            &pin,
            "--force-remove-worktree",
            &upper,
            "--debug",
            "more",
        ]);
        let consent = Consent {
            discard: Some(Pin {
                head: HEAD.into(),
                worktree: ID.into(),
            }),
            force: Some(ID.into()),
            confirmed: false,
        };
        assert_eq!(
            parsed(&words),
            Ok(Words {
                id: "0c12",
                consent,
                extra: vec!["more"],
            })
        );
        for wrong in [
            &["0c12", "--discard-unpushed", ID][..],
            &["0c12", "--force-remove-worktree"],
            &["--force", "0c12"],
            &[],
        ] {
            let words = owned(wrong);
            let refusal = parsed(&words).unwrap_err().unwrap();
            assert!(refusal.ends_with(USAGE), "{refusal}");
        }
        assert_eq!(parsed(&owned(&["-h"])), Err(None));
    }
}
