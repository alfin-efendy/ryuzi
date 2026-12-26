//! The journal's rows about the worktree a Session is in, which a resume goes back to
//! (fixtures/background/worktree-resume-print.json, `after.worktreeState`; F12 R56). They are
//! metadata: each has the journal's checksum and no place in the conversation, and a fork does
//! not copy them.

use std::path::{Component, PathBuf};

use serde_json::{json, Map, Value};

use super::decode::checked_object;
use crate::domain::removal::is_commit;
use crate::domain::worktree::resuming::Stay;

const KIND: &str = "worktree-state";

/// The row that says `session` is in the worktree of `stay` from now on, or in none.
pub(super) fn row(session: &str, stay: Option<&Stay>) -> Value {
    let stay = stay.map(|stay| {
        let mut members = Map::new();
        members.insert("originalCwd".into(), json!(stay.original));
        members.insert("worktreePath".into(), json!(stay.path));
        if let Some(name) = stay.path.file_name() {
            members.insert("worktreeName".into(), json!(name.to_string_lossy()));
        }
        if let Some(branch) = &stay.branch {
            members.insert("worktreeBranch".into(), json!(branch));
        }
        match &stay.made_from {
            Some(commit) => members.insert("originalHeadCommit".into(), json!(commit)),
            None => members.insert("enteredExisting".into(), json!(true)),
        };
        members
    });
    json!({"type": KIND, "worktreeSession": stay, "sessionId": session})
}

/// The worktree the journal of `bytes` says `session` is in, by its last whole row about one.
/// A row that names no plain absolute folder says nothing. Only a row that holds the kind's name
/// is parsed: most journals have none, and `-c` asks each one it looks at.
pub(super) fn last(bytes: &[u8], session: &str) -> Option<Stay> {
    let rows = bytes.split(|byte| *byte == b'\n').rev();
    let named = rows.filter(|row| std::str::from_utf8(row).is_ok_and(|row| row.contains(KIND)));
    let row = named.filter_map(checked_object).find(|row| {
        row.get("type").is_some_and(|kind| kind == KIND)
            && row.get("sessionId").is_some_and(|id| id == session)
    })?;
    let stay = row.get("worktreeSession")?.as_object()?;
    let text = |key: &str| stay.get(key).and_then(Value::as_str);
    let folder = |key: &str| {
        let folder = PathBuf::from(text(key)?);
        let climbs = folder.components().any(|part| part == Component::ParentDir);
        (folder.is_absolute() && !climbs).then_some(folder)
    };
    Some(Stay {
        original: folder("originalCwd")?,
        path: folder("worktreePath")?,
        branch: text("worktreeBranch").map(str::to_owned),
        made_from: text("originalHeadCommit")
            .filter(|commit| is_commit(commit))
            .map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::super::matches_recipient;
    use super::super::record::with_checksum;
    use super::super::tests::{mode_store, prompt};
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::Store;
    use crate::domain::journal::Record;

    fn stay(folder: &Path) -> Stay {
        Stay {
            original: folder.to_path_buf(),
            path: folder.join("wt"),
            branch: Some("worktree-wt".into()),
            made_from: Some("0123456789012345678901234567890123456789".into()),
        }
    }

    /// A Session launched into a worktree has no journal until it keeps something. Then the
    /// journal names the worktree, also to the next process, until the Session leaves it. A fork
    /// is in none, and `-c` passes over a Session in one (print-fork and print-continue).
    #[test]
    fn the_journal_names_the_worktree_until_the_session_leaves_it() {
        let scratch = Scratch::new("journal-stay");
        let store = mode_store(&scratch);
        let entered = stay(&scratch.0);
        let mut journal = store.create("s1");
        journal.worktree(Some(&entered)).unwrap();
        assert!(!store.holds("s1"));
        journal.append(&prompt("Hello.")).unwrap();
        drop(journal);

        let saved = store.find("s1").unwrap();
        assert_eq!(store.read(&saved).worktree.as_ref(), Some(&entered));
        assert_eq!(store.latest(true), None);
        let Ok(forked) = store.fork(&saved, "s2", true) else {
            panic!("no fork");
        };
        assert_eq!(forked.reopened.worktree, None);

        let Ok((mut journal, reopened)) = store.open(&saved) else {
            panic!("not opened");
        };
        assert_eq!(reopened.worktree.as_ref(), Some(&entered));
        let before = fs::read(&saved.location).unwrap();
        journal.worktree(Some(&entered)).unwrap();
        assert_eq!(fs::read(&saved.location).unwrap(), before);
        journal.worktree(None).unwrap();
        drop(journal);
        assert_eq!(store.read(&saved).worktree, None);
        assert_eq!(store.latest(true).unwrap().id, "s1");
    }

    /// A row that is not whole or is another Session's is passed over. One that names no plain
    /// absolute folder leads nowhere.
    #[test]
    fn a_changed_row_names_no_worktree() {
        let scratch = Scratch::new("journal-stay-changed");
        let entered = stay(&scratch.0);
        let line = |row: Value| with_checksum(row.as_object().unwrap().clone());
        let first = line(row("s1", Some(&entered)));
        let last = |second: String| last(format!("{first}\n{second}\n").as_bytes(), "s1");
        assert_eq!(last(String::new()), Some(entered.clone()));
        let whole = line(row("s1", None));
        assert_eq!(last(whole.clone()), None);
        assert_eq!(last(whole.replace("null", "[]")), Some(entered.clone()));
        assert_eq!(last(line(row("s2", None))), Some(entered.clone()));
        for path in [PathBuf::from("wt"), scratch.0.join("..").join("wt")] {
            let changed = Stay {
                path,
                ..entered.clone()
            };
            assert_eq!(last(line(row("s1", Some(&changed)))), None);
        }
    }

    /// The notice comes back with the conversation. The shell writes it before it knows whom the
    /// conversation goes to, and it says nothing of that.
    #[test]
    fn a_notice_leaves_the_recipient_of_the_conversation() {
        let scratch = Scratch::new("journal-notice");
        let store = mode_store(&scratch);
        let mut journal = store.create("s1");
        journal.bind_recipient(Some("binding"));
        journal.append(&prompt("Hello.")).unwrap();
        drop(journal);
        let saved = store.find("s1").unwrap();
        let Ok((mut journal, _)) = store.open(&saved) else {
            panic!("not opened");
        };
        let notice = Record::Notice("Gone.".into());
        journal.append(&notice).unwrap();
        journal.bind_recipient(Some("binding"));
        journal.append(&prompt("Go on.")).unwrap();
        drop(journal);

        let reopened = store.read(&saved);
        assert!(reopened.records.contains(&notice));
        assert!(matches_recipient(&reopened, Some("binding"), true));
    }
}
