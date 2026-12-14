//! Opening the Session a launch names through the application's Session store (ADR 0010, part 4),
//! with the lines that refuse it (fixtures/sessions/print-continue.json, print-resume.json,
//! print-resume-by-title.json, print-session-id.json, resume-picker-and-continue-120x40.json). A
//! journal another live process writes is not opened (ADR 0010; a deliberate difference from
//! fixtures/sessions/print-concurrent-writers.json).

use std::path::Path;

use crate::adapters::output::journal::{Entrypoint, Projects};
use crate::adapters::output::{history, process, profile};
use crate::application::chat::{Chat, Source};
use crate::application::session::{self, Store};
pub use crate::application::session::{is_uuid, Opened, Opener, Refusal};

use super::cli::Reopen;

/// Bind the pinned credential to the same endpoint settings used to build
/// the adapter. A Combo's first target cannot vouch for its eventual responder.
pub fn recipient(
    chat: &Chat,
    provider: &str,
    var: impl Fn(&str) -> Option<String>,
    persist: bool,
) -> Option<String> {
    use crate::adapters::output::credentials::fingerprint;
    if chat.is_combo() {
        return None;
    }
    let (key, source) = chat.credential(provider).ok()??;
    let var = |name| var(name).filter(|value| !value.is_empty());
    let endpoint = match provider {
        _ if key.is_plan() => "registered-subscription".into(),
        "anthropic" => {
            var("ANTHROPIC_BASE_URL").unwrap_or_else(|| "https://api.anthropic.com".into())
        }
        "openai" => var("OPENAI_BASE_URL").unwrap_or_else(|| "https://api.openai.com/v1".into()),
        "opencode-free" => "zen".into(),
        _ => return None,
    };
    let identity = match (&key.account_id, &key.revision) {
        (Some(id), Some(revision)) => serde_json::json!(["saved", id, revision]),
        (None, None) if provider == "opencode-free" => serde_json::json!("public"),
        (None, None) if matches!(source, Source::Environment(_)) => {
            let profile_key = profile::session_binding_key(persist)?;
            return Some(crate::adapters::output::journal::environment_recipient(
                &profile_key,
                provider,
                &endpoint,
                key.secret(),
            ));
        }
        _ => return None,
    };
    fingerprint(&serde_json::json!(["print-v1", provider, endpoint, identity]).to_string())
}

/// Opens the Session `reopen` names for `opener` in `cwd`, writing nothing unless `persist`, or
/// the line that refuses it.
pub fn open(
    reopen: &Reopen,
    opener: Opener,
    persist: bool,
    cwd: &Path,
    recipient: Option<String>,
) -> Result<Opened, String> {
    open_in(profile::data_dir(), reopen, opener, persist, cwd, recipient)
}

pub fn open_in(
    data: Option<std::path::PathBuf>,
    reopen: &Reopen,
    opener: Opener,
    persist: bool,
    cwd: &Path,
    recipient: Option<String>,
) -> Result<Opened, String> {
    let entrypoint = match opener {
        Opener::Print => Entrypoint::Print,
        Opener::Shell => Entrypoint::Shell,
    };
    let store = data.map(|data| Projects {
        data,
        workspace: cwd.to_owned(),
        entrypoint,
        recipient,
    });
    let store = store.as_ref().map(|store| store as &dyn Store);
    session::open(store, reopen, opener, persist, history::new_session_id)
        .map_err(|refusal| refused(&refusal))
}

/// The line that refuses a Session, with Ryuzi's command name (ADR 0001).
pub fn refused(refusal: &Refusal) -> String {
    match refusal {
        Refusal::NothingToContinue => "No conversation found to continue".to_owned(),
        Refusal::NoSuchId(id) => format!("No conversation found with session ID: {id}"),
        Refusal::NoSuchTitle(value) => format!(
            "{RESUME_USAGE}. Provided value \"{value}\" is not a UUID and does not match any \
             session title."
        ),
        Refusal::Ambiguous { value, matches } => {
            let mut lines = vec![format!(
                "Error: --resume \"{value}\" matches {} sessions. Pass one of these session IDs \
                 to disambiguate:",
                matches.len()
            )];
            lines.extend(matches.iter().map(|saved| {
                let modified = process::iso_time(saved.modified_ms);
                format!("  {}  (modified {modified})", saved.id)
            }));
            lines.join("\n")
        }
        Refusal::NeedsValue => RESUME_USAGE.to_owned(),
        Refusal::IdInUse(id) => format!("Error: Session ID {id} is already in use."),
        Refusal::CrossWorkspaceFork(id) => {
            format!("Error: Session {id} is in another workspace. Run the fork there.")
        }
        Refusal::Busy { id, pid } => format!(
            "Error: Session {id} is open in another Ryuzi process ({pid}). Wait for it to finish, \
             or continue in that process."
        ),
        Refusal::Unreadable { id, error } => {
            format!("Error: Session {id} cannot be opened: {error}")
        }
    }
}

/// How print mode's `--resume` is used (fixtures/sessions/print-resume-by-title.json).
const RESUME_USAGE: &str = "Error: --resume requires a valid session ID or session title when \
                            used with --print. Usage: ryuzi -p --resume <session-id|title>";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::journal::{self, Writer};
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::{Journal, Saved};
    use crate::domain::journal::Record;
    use crate::domain::session::Message;

    /// fixtures/sessions/resume-picker-and-continue-120x40.json, launch 8 and printSessionsOnly:
    /// the shell's `--continue` takes only the shell's Sessions and is refused without one, where
    /// print mode's `-c` continues a print Session; an unknown ID and a value that is neither a
    /// UUID nor a title are refused (print-resume.json), through the journal's store.
    #[test]
    fn continue_without_an_interactive_session_refuses() {
        let scratch = Scratch::new("session-open");
        let ws = Path::new(r"D:\w\ws-a");
        let print = "0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
        let mut writer =
            Writer::create(journal::path(&scratch.0, ws, print), ws, Entrypoint::Print);
        writer.recipient = Some("test".into());
        writer
            .append(&Record::Message(Message::User("Alpha topic.".into())))
            .unwrap();
        drop(writer);
        let store = |opener| Projects {
            data: scratch.0.clone(),
            workspace: ws.to_owned(),
            recipient: None,
            entrypoint: match opener {
                Opener::Print => Entrypoint::Print,
                Opener::Shell => Entrypoint::Shell,
            },
        };
        let open = |reopen: &Reopen, opener| {
            let store = store(opener);
            session::open(Some(&store), reopen, opener, true, || "new".into())
        };
        assert_eq!(
            open(&Reopen::Continue, Opener::Shell)
                .err()
                .map(|r| refused(&r)),
            Some("No conversation found to continue".to_owned())
        );
        let continued = open(&Reopen::Continue, Opener::Print).unwrap();
        assert_eq!(continued.id, print);
        assert_eq!(continued.reopened.repairs, [Record::NoResponse]);
        drop(continued);
        let unknown = "1f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
        assert_eq!(
            open(&Reopen::Resume(unknown.into()), Opener::Shell)
                .err()
                .map(|r| refused(&r)),
            Some(format!("No conversation found with session ID: {unknown}"))
        );
        assert_eq!(
            open(&Reopen::Resume("Alpha topic.".into()), Opener::Print).err(),
            Some(Refusal::NoSuchTitle("Alpha topic.".into()))
        );
    }

    /// fixtures/sessions/print-resume-by-title.json steps 8 and 10: several matches are listed
    /// one per line, two spaces in, with the journal's modification time in ISO 8601 UTC with
    /// milliseconds; `--resume` without a value gets the usage alone.
    #[test]
    fn the_refusals_of_resume_by_title_name_the_matches() {
        let saved = |id: &str, modified_ms| Saved {
            id: id.into(),
            location: id.into(),
            modified_ms,
        };
        let refusal = Refusal::Ambiguous {
            value: "Shared title".into(),
            matches: vec![
                saved("s3", 1_765_540_800_123),
                saved("s2", 1_765_540_799_001),
            ],
        };
        assert_eq!(
            refused(&refusal),
            "Error: --resume \"Shared title\" matches 2 sessions. Pass one of these session IDs \
             to disambiguate:\n  s3  (modified 2025-12-12T12:00:00.123Z)\n  s2  (modified \
             2025-12-12T11:59:59.001Z)"
        );
        assert_eq!(
            refused(&Refusal::NeedsValue),
            "Error: --resume requires a valid session ID or session title when used with \
             --print. Usage: ryuzi -p --resume <session-id|title>"
        );
    }
}
