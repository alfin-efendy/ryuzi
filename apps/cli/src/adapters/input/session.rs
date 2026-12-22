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
pub use crate::application::session::{is_uuid, Opened, Refusal};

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

pub fn shell_store(cwd: &Path) -> Option<Projects> {
    Some(Projects {
        data: profile::data_dir()?,
        workspace: cwd.to_owned(),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    })
}

pub fn open_selected(store: &dyn Store, saved: session::Saved) -> Result<Opened, String> {
    session::open_saved(store, saved).map_err(|refusal| refused(&refusal))
}

/// Copies the picked Session into the new Session `id`, leaving the picked one as it is.
pub fn fork_selected(
    store: &dyn Store,
    saved: &session::Saved,
    id: &str,
) -> Result<Opened, String> {
    store
        .fork(saved, id, true)
        .map_err(|refusal| refused(&refusal))
}

/// Opens the Session `reopen` names for `entrypoint` in `cwd`, writing nothing unless `persist`, or
/// the line that refuses it.
pub fn open(
    reopen: &Reopen,
    entrypoint: Entrypoint,
    persist: bool,
    cwd: &Path,
    recipient: Option<String>,
) -> Result<Opened, String> {
    open_in(
        profile::data_dir(),
        reopen,
        entrypoint,
        persist,
        cwd,
        recipient,
    )
}

pub fn check_print_ids(reopen: &Reopen, cwd: &Path) -> Result<(), Refusal> {
    let store = profile::data_dir().map(|data| Projects {
        data,
        workspace: cwd.to_owned(),
        entrypoint: Entrypoint::Print,
        recipient: None,
    });
    session::check_ids(store.as_ref().map(|store| store as &dyn Store), reopen)
}

pub fn open_in(
    data: Option<std::path::PathBuf>,
    reopen: &Reopen,
    entrypoint: Entrypoint,
    persist: bool,
    cwd: &Path,
    recipient: Option<String>,
) -> Result<Opened, String> {
    try_open_in(data, reopen, entrypoint, persist, cwd, recipient)
        .map_err(|refusal| refused(&refusal))
}

pub fn try_open_in(
    data: Option<std::path::PathBuf>,
    reopen: &Reopen,
    entrypoint: Entrypoint,
    persist: bool,
    cwd: &Path,
    recipient: Option<String>,
) -> Result<Opened, Refusal> {
    let store = data.map(|data| Projects {
        data,
        workspace: cwd.to_owned(),
        entrypoint,
        recipient,
    });
    let store = store.as_ref().map(|store| store as &dyn Store);
    session::open(store, reopen, entrypoint, persist, history::new_session_id)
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

    fn shell(data: &Path, workspace: &Path) -> Projects {
        Projects {
            data: data.to_owned(),
            workspace: workspace.to_owned(),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        }
    }

    #[test]
    fn picker_never_falls_back_to_another_projects_id() {
        let scratch = Scratch::new("picker-gone");
        let store = shell(&scratch.0, Path::new("local"));
        let other = shell(&scratch.0, Path::new("elsewhere"));
        let id = "0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
        for project in [&store, &other] {
            project
                .create(id)
                .append(&Record::Message(Message::User("Topic".into())))
                .unwrap();
        }
        let selected = store.picker_pages().next().unwrap().pop().unwrap().saved;
        let foreign = other.find(id).unwrap().location;
        let before = std::fs::read(&foreign).unwrap();
        std::fs::remove_file(&selected.location).unwrap();
        let error = open_selected(&store, selected.clone()).err().unwrap();
        assert!(error.starts_with(&format!("Error: Session {id} cannot be opened:")));
        assert!(!selected.location.exists());
        assert!(!selected.location.with_extension("lock").exists());
        assert_eq!(std::fs::read(foreign).unwrap(), before);
    }

    #[test]
    fn picker_uses_the_forks_own_entrypoint() {
        let scratch = Scratch::new("picker-forks");
        let store = shell(&scratch.0, Path::new("local"));
        for (id, parent, child) in [
            ("shell", Entrypoint::Print, Entrypoint::Shell),
            ("print", Entrypoint::Shell, Entrypoint::Print),
        ] {
            let mut project = shell(&scratch.0, &store.workspace);
            project.entrypoint = parent;
            let parent_id = format!("{id}-parent");
            project
                .create(&parent_id)
                .append(&Record::Message(Message::User(parent_id.clone())))
                .unwrap();
            let saved = project.find(&parent_id).unwrap();
            project.entrypoint = child;
            let mut fork = project.fork(&saved, id, true).unwrap();
            fork.recorder.message(&Message::User(id.into())).unwrap();
        }
        let mut ids: Vec<_> = store.picker_pages().flatten().map(|c| c.saved.id).collect();
        ids.sort();
        assert_eq!(ids, ["print-parent", "shell"]);
    }

    #[test]
    fn picker_large_first_prompt_uses_the_first_200_characters() {
        let scratch = Scratch::new("picker-long");
        let store = shell(&scratch.0, Path::new("local"));
        let text = format!("Topic\n{}", "x".repeat(140_000));
        store
            .create("long")
            .append(&Record::Prompt {
                message: Message::User(text),
                model: "test".into(),
            })
            .unwrap();
        let names: Vec<_> = store.picker_pages().flatten().map(|c| c.name).collect();
        assert_eq!(names, [format!("Topic {}", "x".repeat(194))]);
    }

    #[test]
    fn picker_large_first_prompt_after_a_system_row() {
        let scratch = Scratch::new("picker-preface");
        let store = shell(&scratch.0, Path::new("local"));
        let mut writer = store.create("long");
        writer
            .append(&Record::Message(Message::System("Earlier".into())))
            .unwrap();
        writer
            .append(&Record::Message(Message::User("x".repeat(140_000))))
            .unwrap();
        let names: Vec<_> = store.picker_pages().flatten().map(|c| c.name).collect();
        assert_eq!(names, ["x".repeat(200)]);
    }

    #[test]
    fn picker_tail_uses_the_open_file_size() {
        let scratch = Scratch::new("picker-growth");
        let store = shell(&scratch.0, Path::new("local"));
        let mut writer = store.create("growing");
        writer
            .append(&Record::Message(Message::User("first".into())))
            .unwrap();
        let mut pages = store.picker_pages();
        writer
            .append(&Record::Message(Message::Assistant("x".repeat(140_000))))
            .unwrap();
        writer
            .append(&Record::Message(Message::User("latest".into())))
            .unwrap();
        let choice = pages.next().unwrap().pop().unwrap();
        assert_eq!(choice.name, "latest");
        assert_eq!(
            choice.saved.bytes,
            std::fs::metadata(choice.saved.location).unwrap().len()
        );
    }

    #[test]
    fn picker_reads_only_head_and_tail_and_pages_visible_sessions() {
        let scratch = Scratch::new("picker-page");
        let store = shell(&scratch.0, Path::new("local"));
        let mut writer = store.create("large");
        for message in [
            Message::User("first".into()),
            Message::Assistant("x".repeat(65536)),
            Message::User("middle".into()),
            Message::Assistant("y".repeat(65536)),
            Message::User("last".into()),
        ] {
            let middle = matches!(&message, Message::User(text) if text == "middle");
            writer.append(&Record::Message(message)).unwrap();
            if middle {
                writer
                    .append(&Record::Title("outside both windows".into()))
                    .unwrap();
            }
        }
        drop(writer);
        let choice = store.picker_pages().next().unwrap().pop().unwrap();
        assert_eq!(choice.name, "last");
        assert_eq!(store.read(&choice.saved).records.len(), 6);
        for n in 0..50 {
            store
                .create(&n.to_string())
                .append(&Record::Message(Message::User("topic".into())))
                .unwrap();
        }
        let mut pages = store.picker_pages();
        assert_eq!(pages.next().unwrap().len(), 50);
        assert_eq!(pages.next().unwrap().len(), 1);
        assert!(pages.next().is_none());
    }

    #[test]
    fn picker_filters_colliding_folders_but_accepts_windows_spelling() {
        let scratch = Scratch::new("picker-folders");
        let local = scratch.0.join("a-b");
        let other = scratch.0.join("a_b");
        let store = shell(&scratch.0, &local);
        let alternate = local.to_string_lossy().to_uppercase().replace('\\', "/");
        std::fs::create_dir_all(&local).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        for (id, cwd) in [
            ("local", local.as_path()),
            ("other", other.as_path()),
            ("case", Path::new(&alternate)),
        ] {
            Writer::create(
                journal::path(&scratch.0, &local, id),
                cwd,
                Entrypoint::Shell,
            )
            .append(&Record::Message(Message::User(id.into())))
            .unwrap();
        }
        let mut names: Vec<_> = store.picker_pages().flatten().map(|c| c.name).collect();
        names.sort();
        assert_eq!(names, ["case", "local"]);
    }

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
        let store = |entrypoint| Projects {
            data: scratch.0.clone(),
            workspace: ws.to_owned(),
            recipient: None,
            entrypoint,
        };
        let open = |reopen: &Reopen, entrypoint| {
            let store = store(entrypoint);
            session::open(Some(&store), reopen, entrypoint, true, || "new".into())
        };
        assert_eq!(
            open(&Reopen::Continue, Entrypoint::Shell)
                .err()
                .map(|r| refused(&r)),
            Some("No conversation found to continue".to_owned())
        );
        let continued = open(&Reopen::Continue, Entrypoint::Print).unwrap();
        assert_eq!(continued.id, print);
        assert_eq!(continued.reopened.repairs, [Record::NoResponse]);
        drop(continued);
        let unknown = "1f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
        assert_eq!(
            open(&Reopen::Resume(unknown.into()), Entrypoint::Shell)
                .err()
                .map(|r| refused(&r)),
            Some(format!("No conversation found with session ID: {unknown}"))
        );
        assert_eq!(
            open(&Reopen::Resume("Alpha topic.".into()), Entrypoint::Print).err(),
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
            bytes: 0,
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
