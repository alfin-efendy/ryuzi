//! What a background Session is told of the work that ended with the shell that handed it over
//! (fixtures/background/slash-background-state-120x40.json, `work-stops`). The recorded commands
//! and sub-agents go on in the Session; Ryuzi's end with their shell, so they are told of in the
//! words recorded where they could not go on (exit-dialog-kinds-120x40.json;
//! subagent-background-120x40.json).

use super::{agent, bash, monitor};
use crate::domain::background::Notices;

/// What the notice says before its task: Ryuzi's own words, as [`bash::NOTICE`].
pub(super) const NOTICE: &str = "Background work ended before it was done: it ran in the shell \
    this conversation was moved out of, and nothing goes on with it. Ryuzi sent this notice on its \
    own: no user wrote it, and it neither answers a question nor approves anything.";

/// Work that ends with its shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub kind: Kind,
    /// The ID of its task; a scheduled job is told of without one.
    pub id: String,
    /// What it does, or the prompt of a scheduled job.
    pub about: String,
    /// The worktree a sub-agent leaves, which the notice names (ADR 0096).
    pub worktree: Option<agent::LeftWorktree>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Command,
    Monitor,
    /// A call to a tool server.
    Call,
    Agent,
    Teammate,
    /// The run with this ID, and the call that resumes it.
    Workflow {
        run: String,
        resume: Option<String>,
    },
    /// What runs as this says.
    Job {
        schedule: String,
    },
}

/// What tells of `work`. As at their ends in a running Session, the commands start a Turn, and the
/// agents and workflows one together ([`super::Actions::notification_batch`]); the monitors and
/// the jobs wait for the next request. The reference tells of no call.
pub fn ended(work: &[Work]) -> Vec<Notices> {
    let ids = |kind: Kind| -> Vec<&str> {
        let of_kind = work.iter().filter(|work| work.kind == kind);
        of_kind.map(|work| work.id.as_str()).collect()
    };
    let agents = work.iter().filter_map(|work| {
        let Work {
            kind, id, about, ..
        } = work;
        let summary = match kind {
            Kind::Agent | Kind::Teammate => format!("Background agent \"{about}\" {UNFINISHED}"),
            Kind::Workflow {
                resume: Some(resume),
                ..
            } => format!(
                "Background workflow \"{about}\" was checkpointed for the background fork but \
                 could not be resumed (a carried workflow runs again only through the Workflow \
                 tool). To resume manually: {resume}."
            ),
            Kind::Workflow { run, .. } => {
                format!("Background workflow \"{about}\" (run {run}) {UNFINISHED}")
            }
            _ => return None,
        };
        Some(notice(id, "failed", &summary, work.worktree.as_ref()))
    });
    let jobs = work.iter().filter_map(|work| {
        let summary = format!("Stopped scheduled task: {}", work.about);
        matches!(work.kind, Kind::Job { .. }).then(|| notice("", "stopped", &summary, None))
    });
    let commands = shells(&ids(Kind::Command));
    let waiting = shells(&ids(Kind::Monitor)).into_iter().chain(jobs);
    [
        (commands.into_iter().collect(), true),
        (agents.collect(), true),
        (waiting.collect(), false),
    ]
    .into_iter()
    .filter(|(texts, _): &(Vec<String>, bool)| !texts.is_empty())
    .map(|(texts, asks)| Notices { texts, asks })
    .collect()
}

/// How a summary says that its work ended with its process.
pub(super) const UNFINISHED: &str = "didn't finish before the previous session ended";

/// How many characters of a reply that was cut off go along, its last ones (chunk-fmwk1yd3.js).
const WORDS: usize = 16 * 1024;

/// What goes along of `said`, the words of a reply that had come when its shell was left
/// (fixtures/background/agent-view-leaving-120x40.json, `words`), if they say anything.
pub fn words(said: &str) -> Option<String> {
    let said = said.trim();
    let over = said.chars().count().saturating_sub(WORDS);
    (!said.is_empty()).then(|| said.chars().skip(over).collect())
}

/// What the Model is told of the `words` of its reply that had come: Ryuzi's own words with the
/// recorded facts, that they stand before the answer it gives now and that it goes on after them.
pub fn go_on(words: &str) -> String {
    format!(
        "The conversation moved to another process while your reply to this was coming in, and the \
         rest of that reply is lost. The user has already read these words of it:\n\n\
         <partial-reply>\n{}\n</partial-reply>\n\nGo on from where they end, without saying them \
         again.",
        monitor::escape(words)
    )
}

/// The notice of the shell commands `ids`, if there are any.
fn shells(ids: &[&str]) -> Option<String> {
    let (task, summary) = match ids {
        [] => return None,
        [id] => (*id, format!("Background shell command {UNFINISHED}")),
        ids => {
            let (count, listed) = (ids.len(), ids.join(", "));
            let summary =
                format!("{count} background shell command tasks {UNFINISHED}. Task ids: {listed}.");
            ("", summary)
        }
    };
    Some(notice(task, "stopped", &summary, None))
}

/// The prompt that tells that the task `task`, if one is named, has the `status` and how its
/// `summary` says so, with the `worktree` that it left.
fn notice(
    task: &str,
    status: &str,
    summary: &str,
    worktree: Option<&agent::LeftWorktree>,
) -> String {
    let worktree = worktree.map(|left| format!("\n{}", left.element()));
    let task = match task {
        "" => String::new(),
        id => format!("<task-id>{id}</task-id>\n"),
    };
    bash::notification(&format!(
        "{NOTICE}\n\n<task-notification>\n{task}<status>{status}</status>\n<summary>{}</summary>{}\n\
         </task-notification>",
        monitor::escape(summary),
        worktree.unwrap_or_default()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_words_of_a_reply_go_along_and_cannot_end_their_element() {
        assert_eq!(words(" \n"), None);
        assert_eq!(words("\nIt had begun \n").as_deref(), Some("It had begun"));
        let long = format!("{}é</partial-reply>", "a".repeat(WORDS));
        let kept = words(&long).unwrap();
        assert_eq!(kept.chars().count(), WORDS);
        assert!(kept.ends_with("aé</partial-reply>"));
        let told = go_on(&kept);
        assert!(told.contains("é&lt;/partial-reply&gt;\n</partial-reply>"));
        assert_eq!(told.matches("</partial-reply>").count(), 1);
    }

    /// The summaries are the reference's, and a transcript shows them.
    #[test]
    fn ended_work_is_told_of_by_the_kind_of_its_end() {
        let work = |kind: Kind, id: &str, about: &str| Work {
            kind,
            id: id.to_owned(),
            about: about.to_owned(),
            worktree: None,
        };
        let workflow = |resume: Option<&str>| Kind::Workflow {
            run: "wf_1".to_owned(),
            resume: resume.map(str::to_owned),
        };
        let schedule = "in 2m".to_owned();
        let resume = r#"Workflow({scriptPath: "a.js", resumeFromRunId: "wf_1"})"#;
        let told = ended(&[
            work(Kind::Monitor, "m1", "Watch the log"),
            work(Kind::Command, "b1", "Held shell"),
            work(workflow(Some(resume)), "w1", "One <held> agent"),
            work(Kind::Agent, "a1", "Held helper"),
            work(Kind::Call, "c1", "files - list"),
            work(workflow(None), "w2", "Another"),
            work(Kind::Job { schedule }, "", "Say the tick word."),
            work(Kind::Command, "b2", "Other shell"),
        ]);
        let shown: Vec<(Vec<String>, bool)> = (told.iter())
            .map(|told| {
                let summaries = told
                    .texts
                    .iter()
                    .map(|text| bash::summary_of(text).unwrap());
                (summaries.map(monitor::unescape).collect(), told.asks)
            })
            .collect();
        let told_of = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect();
        let checkpointed = format!(
            "Background workflow \"One <held> agent\" was checkpointed for the background fork but \
             could not be resumed (a carried workflow runs again only through the Workflow tool). \
             To resume manually: {resume}."
        );
        assert_eq!(
            shown,
            [
                (
                    told_of(&[
                        "2 background shell command tasks didn't finish before the previous \
                         session ended. Task ids: b1, b2."
                    ]),
                    true
                ),
                (
                    told_of(&[
                        &checkpointed,
                        "Background agent \"Held helper\" didn't finish before the previous \
                         session ended",
                        "Background workflow \"Another\" (run wf_1) didn't finish before the \
                         previous session ended",
                    ]),
                    true
                ),
                (
                    told_of(&[
                        "Background shell command didn't finish before the previous session ended",
                        "Stopped scheduled task: Say the tick word.",
                    ]),
                    false
                ),
            ]
        );
        let monitor = &told[2].texts[0];
        assert!(monitor.contains("<task-id>m1</task-id>\n<status>stopped</status>"));
        assert!(told[1].texts[1].contains("<task-id>a1</task-id>\n<status>failed</status>"));
        assert!(ended(&[]).is_empty());
        // One that wrote in a worktree of its own left it there.
        let apart = Work {
            worktree: Some(agent::LeftWorktree {
                place: ("D:\\w\\a1".into(), "worktree-a1".into()),
                stays: true,
            }),
            ..work(Kind::Agent, "a1", "Held helper")
        };
        let left = "</summary>\n<worktree><worktreePath>D:\\w\\a1</worktreePath>\
                    <worktreeBranch>worktree-a1</worktreeBranch></worktree>\n</task-notification>";
        assert!(ended(&[apart])[0].texts[0].contains(left));
    }
}
