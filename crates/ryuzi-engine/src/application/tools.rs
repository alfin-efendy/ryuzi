//! A Turn's Actions (the original product design "One turn through the layers"; ADR 0025): the
//! tools Ryuzi offers, the decision for each tool_use before any effect, its execution or its
//! refusal, and the loop that answers a reply's tool uses with their results in the next request
//! to the same destination. The short results keep the comparator's wording, with Ryuzi's name in
//! their identity spans; tool descriptions are Ryuzi's own.

pub mod agent;
pub mod bash;
pub mod board;
pub mod coordinator;
pub mod cron;
mod effects;
use effects::Worker;
pub use effects::{
    Answer, Attachments, Cancel, Change, Check, Effects, FilesBefore, Inquiry, Long, Offer,
    Question, Report, ShellCommand, ShellRun, Task, Work,
};
#[cfg(any(test, feature = "testing"))]
pub use effects::{FilePause, ToolStep};
mod judgement;
pub(in crate::application) use judgement::tells_of_directories;
use judgement::Reads;
pub use judgement::{directories_added, folder, judged, Folder, Judgement, SharedJudgement};
pub mod left_behind;
pub mod mcp;
pub mod mcp_clients;
pub mod mcp_result;
pub mod mcp_task;
pub mod messaging;
pub mod monitor;
mod permission_check;
use permission_check::{
    denial_text, read_aliases, Applying, EditText, BASH_CONTROL_ERROR, CURRENT, NO_CELLS,
};
#[cfg(all(test, windows))]
use permission_check::{
    many_matches, CHANGED_SINCE_READ, MODIFIED, NOT_A_NOTEBOOK_PATH, NO_CHANGE, STALE,
};
pub use permission_check::{refusal, unanswered_text, MISSING_FILE, NOT_READ, UNCLEAR_ARITHMETIC};
#[cfg(test)]
use permission_check::{DANGEROUS_REMOVAL, DANGEROUS_REMOVAL_PROSE};
pub mod plan;
pub use plan::PlanEntry;
pub mod question;
mod read;
mod run;
pub mod search;
pub use run::{is_web_tool, numbered, past_the_end};
mod turn_loop;
#[cfg(test)]
pub use turn_loop::run_turn;
pub use turn_loop::{
    delivered_prompt, run_with_hooks, waiting_blocks, EndsNow, RecordDetail, RecordMessage, Step,
    Turn, TurnRequest, WaitingPrompt,
};
use turn_loop::{BeforeTool, Capture};
mod shell_control;
pub use shell_control::{start_record, Background, Notification, RunningShell, Told};
use shell_control::{Start, Started};
mod specs;
pub mod structured_output;
pub mod team;
pub use specs::{conform, kept, ToolSpec, CANCELLED, MISSING, REJECTED, TOOLS};
use specs::{BASH_FOREGROUND, DECLINED, DONT_ASK_GUIDANCE};
mod tasks;
mod tool_search;
pub mod wakeup;
pub mod web_fetch;
pub mod web_search;
pub mod workflow;
pub mod worktree;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::client::ClientCapabilities;
use super::hooks::{self, Completion, Meta, Verdict};
use serde_json::Value;

use crate::domain::action::{Content, ToolResult, ToolUse};
use crate::domain::command::{Catalog, Command, SkillError, SkillPrompt};
use crate::domain::context::nested_reminder;
use crate::domain::journal::PlanFileId;
pub use crate::domain::journal::INTERRUPTED;
use crate::domain::notebook::{self, Operation, Unreadable};
use crate::domain::permission::{
    self, Ask, Call, Decision, Denial, Grant, McpServer, Mode, Places, Policy, Rule, Source,
};
use crate::domain::session::{Entrypoint, Message};
use crate::domain::turn::{Reply, TurnError};
use bash::Timeouts;
use read::Reading;
#[cfg(test)]
use search::{FileHits, Found};
use search::{FileQuery, LineQuery, Paging, Printing, SearchResult};

/// Expands a skill's command with its arguments.
pub(super) type ExpandSkill = fn(&Command, &str) -> Result<SkillPrompt, SkillError>;
/// Finds the skills of the folders between a file and the working directory.
pub(super) type FindSkills = fn(&Path, &Path) -> Vec<(PathBuf, Vec<Command>)>;

/// The Actions of a Session: the judgement calls are judged against, the effects they may have,
/// the files read or written so far, the change the last checked Write or Edit proposed, with
/// its call's ID, what a read attaches, how long a command may run, whether the shell is
/// interactive, the Session's ID and the folder long outputs are saved in, and the background
/// commands still running.
pub struct Actions<E: Effects> {
    pub agents: agent::Runner,
    /// The calls to tool servers that print mode moved to the background, and the delay after
    /// which it moves one. Fields drop in order: those calls end before their servers.
    mcp_tasks: mcp_task::McpTasks,
    /// The tool servers this conversation can call.
    mcp: mcp_clients::Clients,
    /// How large a tool server's result may be.
    result_limits: mcp_result::Limits,
    /// What counts a tool server's result: the driver sets it to the account of each reply.
    result_counter: Arc<Mutex<Option<super::chat::ResultCounter>>>,
    #[cfg(any(test, feature = "testing"))]
    pub steps: Option<std::sync::mpsc::Sender<(ToolStep, std::sync::mpsc::Sender<()>)>>,
    judgement: SharedJudgement,
    expand_skill: Option<ExpandSkill>,
    find_skills: Option<FindSkills>,
    /// Instructions checked for this call only, held back until approval.
    skill_body: Option<String>,
    /// The last check refused a dangerous removal, which the journal records as a safety check.
    dangerous_removal: bool,
    /// The last check refused a hook's allow for a sensitive path or a link that leaves the
    /// working directories, which the journal records as a safety check.
    safety_check: bool,
    /// The last check asks about a Monitor call only because a rule asks before the whole Bash
    /// tool runs: Bash's own decision would have let its command run.
    asks_as_bash: bool,
    effects: E,
    read: Reads,
    proposed: Option<(String, Change)>,
    /// What the last checked Workflow call was decided on, with its ID: its launch runs the
    /// script that was validated and allowed, whatever the file holds by then.
    reviewed: Option<(String, workflow::Reviewed)>,
    attachments: Option<Box<dyn Attachments + Send>>,
    tool_results: Option<PathBuf>,
    timeouts: Timeouts,
    plan_profile: Option<PathBuf>,
    session: Option<(String, PathBuf)>,
    /// The IDs of the Sessions this process had in hand, the one it has now among them.
    had: std::collections::HashSet<String>,
    tasks: Vec<Started>,
    /// Where the background commands and the moved calls to tool servers are posted while they
    /// run.
    board: board::Board,
    agent_owner: Option<agent::Owner>,
    /// The notifications of background commands whose ends were taken up before they could be
    /// delivered ([`Actions::take_up_ends`]), in the order they ended.
    taken: std::collections::VecDeque<Notification>,
    /// The ends taken up outside the interactive shell that [`Actions::ended_now`] has not given
    /// yet, wherever they were taken up, in the order they ended.
    untold: Vec<Notification>,
    /// What starts the background sub-agents an Agent call just launched, when a client starts
    /// them at the call (print mode), with what it starts them with: it takes them from the
    /// queue ([`Actions::next_agent`]).
    starter: Option<(StartAgents<E>, Box<dyn std::any::Any + Send>)>,
    /// Likewise for the teammates, which the shell starts at their calls. The Actions of each
    /// sub-agent and teammate share it, for a message of theirs starts a teammate again.
    mate_starter: Option<(StartAgents<E>, SharedStart)>,
    /// The ends of background sub-agents that ended on their own threads, for these Actions to
    /// take up between their own steps ([`Actions::take_up_ends`]), in the order they came.
    arrivals: (Sender<Arrived>, Receiver<Arrived>),
    /// The question of the worktree call a person just answered with Yes ([`Actions::agreed_to`]).
    agreed: Option<String>,
    /// The environment update the last worktree call's move of the working directory asks the
    /// next request to carry ([`Actions::take_moved`]).
    moved: Option<String>,
    /// What the Model is told beside the picture the last Read scaled down
    /// ([`Actions::take_pictured`]).
    pictured: Option<String>,
    /// The name and the folder of each plugin the launch loaded, whose workflows a Workflow call
    /// can name ([`Actions::set_plugins`]).
    plugins: Vec<(String, PathBuf)>,
    /// The Session's workflow runs.
    workflows: workflow::Runs,
    /// What starts the agents of a workflow run on the Session's shared child runner, and how
    /// many of a run's agents run at once, when the client set one
    /// ([`Actions::start_workflow_agents_with`]).
    workflow_agents: Option<(workflow::agents::Spawner, usize)>,
    /// What a run's records are kept with ([`Actions::keep_workflow_records`]).
    workflow_records: Option<workflow::records::Keeping>,
    /// What watches the conversation whose turn these Actions run.
    tap: Option<agent::observers::Tap>,
    /// Set for a workflow's agent: a call the user refuses is answered to it as denied, and it
    /// goes on.
    goes_on_after_no: bool,
}

/// Starts the background sub-agents queued in the Actions it is given, with what it was set with
/// ([`Actions::start_agents_with`]).
pub type StartAgents<E> = fn(&mut Actions<E>, &mut (dyn std::any::Any + Send));

/// What teammates are started with ([`Actions::start_teammates_with`]).
type SharedStart = Arc<Mutex<Box<dyn std::any::Any + Send>>>;

/// A background sub-agent's end as it reaches the main conversation's Actions from its own
/// thread: its ID, its notification unless it was stopped, and what follows once the Actions
/// took it up.
pub struct Arrived {
    pub id: String,
    pub end: Option<Notification>,
    pub then: Box<dyn FnOnce() + Send>,
    /// A sub-agent's background sub-agent that these Actions take over as running in its place
    /// ([`Actions::hand_over_agent`]), with no end yet.
    adopted: Option<agent::Active>,
    /// What stops the run the end is of.
    run: Option<Cancel>,
}

impl Arrived {
    /// Sub-agent `id`'s end, `None` when it was stopped, and what follows once it is taken up.
    pub fn ended(id: String, end: Option<Notification>, then: Box<dyn FnOnce() + Send>) -> Self {
        Arrived {
            id,
            end,
            then,
            adopted: None,
            run: None,
        }
    }

    /// The end as that of the run `run` stops ([`Actions::finish_run`]).
    pub fn of(mut self, run: Cancel) -> Self {
        self.run = Some(run);
        self
    }

    fn adopting(active: agent::Active) -> Self {
        Arrived {
            id: active.task.task.id.clone(),
            end: None,
            then: Box::new(|| {}),
            adopted: Some(active),
            run: None,
        }
    }
}

/// Whether the tool `name` runs a command in the shell, and is offered only where one is.
fn needs_shell(name: &str) -> bool {
    name == "Bash" || name == monitor::SPEC.name
}

fn deferred(name: &str) -> bool {
    name == "NotebookEdit"
        || tasks::is_task(name)
        || name == bash::STOP.name
        || name == monitor::SPEC.name
        || name == plan::SPEC.name
        || name == plan::ENTER.name
        || worktree::is_tool(name)
        || cron::is_tool(name)
        || name == messaging::SEND.name
        || is_web_tool(name)
        || name.starts_with("mcp__")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// These clients answer permission questions while keeping print mode's entrypoint.
    pub(super) fn answering(policy: Policy, memory: &mut Memory) -> Actions<&mut Memory> {
        Actions::new(policy, places(), memory).for_client(
            ClientCapabilities {
                permission_question: true,
                ..ClientCapabilities::none()
            },
            Entrypoint::Print,
        )
    }

    pub(super) fn run_turn<E: Effects>(
        actions: &mut Actions<E>,
        messages: &[Message],
        send: &mut dyn FnMut(&[Message]) -> Result<Reply, TurnError>,
        ask: &mut dyn FnMut(&ToolUse, &Question) -> Answer,
        observe: &mut dyn FnMut(Step<'_>),
        cancel: &Cancel,
        record: &mut dyn FnMut(&Message) -> Result<(), String>,
    ) -> Result<Turn, TurnError> {
        super::run_turn(
            actions,
            messages,
            &mut |request| match request {
                TurnRequest::Conversation(messages, ..) => send(messages),
                _ => unreachable!("no helper requests in these tests"),
            },
            &mut |call, inquiry| match inquiry {
                Inquiry::Permission(question) => ask(call, question),
                Inquiry::Collect(_) | Inquiry::Plan(_) => unreachable!("expected permission"),
            },
            observe,
            cancel,
            &mut |message, _| record(message),
        )
    }
    use crate::domain::action::Outcome;
    use crate::domain::permission::Launch;
    #[cfg(windows)]
    use crate::domain::permission::SourceSettings;
    use crate::domain::turn::{Timeline, Usage};
    use std::collections::HashMap;
    use std::time::Instant;

    fn hook_bash(
        policy: Policy,
        command: &str,
        verdict: Verdict,
    ) -> (Vec<String>, ToolUse, Report, Meta) {
        let mut memory = Memory::default();
        let mut actions = Actions::new(policy, places(), &mut memory);
        let bash = hook_command(command);
        let mut replies = [
            reply(vec![Content::ToolUse(bash)], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut verdict = Some(verdict);
        let mut answered = None;
        run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |step, meta| {
                if let Step::Answered(call, _, report) = step {
                    answered = Some((call.clone(), report.clone(), meta));
                }
            },
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| {
                Some(hooks::ToolHooks {
                    before: verdict.take(),
                    ..Default::default()
                })
            },
            &mut 0,
        )
        .unwrap();
        let (call, report, meta) = answered.unwrap();
        (memory.commands, call, report, meta)
    }

    pub(super) fn hook_command(command: &str) -> ToolUse {
        call(
            "b",
            "Bash",
            &serde_json::json!({"command":command}).to_string(),
        )
    }

    fn hook_outside(command: &str, allowed: bool) {
        use crate::adapters::output::tools::Local;
        let root = std::env::current_dir().unwrap().join("src");
        let outside = root
            .parent()
            .unwrap()
            .join("outside")
            .to_string_lossy()
            .replace('\\', "/");
        let command = command
            .replace("OUT", &outside)
            .replace("BACK", &outside.replace('/', "\\"));
        let call = hook_command(&command);
        for mode in [Mode::Default, Mode::DontAsk] {
            let mut policy = Policy::default();
            policy.mode = mode;
            let places = Places {
                working: vec![root.clone()],
                home: Some(root.parent().unwrap().to_owned()),
            };
            let home = places.home.as_deref().unwrap().to_str().unwrap();
            let local = Local::new(|key| (key == "HOME").then(|| home.to_owned()), false);
            let mut actions = Actions::new(policy, places, local);
            let plain = actions.check(&call);
            let hooked = actions.check_with_rule(&call, true);
            if allowed && matches!(plain, Check::Run(_)) {
                assert_eq!(hooked, plain);
                continue;
            }
            assert!(
                matches!(
                    (allowed, mode, &hooked),
                    (true, _, Check::Run(Grant::Rule(Source::Session)))
                        | (false, Mode::Default, Check::Ask(_))
                        | (false, Mode::DontAsk, Check::ModeDenied(_))
                ),
                "{command} {mode:?}: {hooked:?}"
            );
            assert_eq!(actions.check(&call), plain);
        }
    }

    #[test]
    fn hook_shell_targets() {
        let places = Places {
            working: vec![std::env::current_dir().unwrap()],
            home: None,
        };
        let local = crate::adapters::output::tools::Local::new(|_| None, false);
        let allowed = |command| {
            Policy::default()
                .allow_hook_shell(command, &places, local.shell_home(), |p, d| {
                    local.bash_path(p, d)
                })
                .is_ok()
        };
        for command in [
            "touch a",
            "echo cd",
            "git config key value",
            "python -c 'pass'",
        ] {
            assert!(allowed(command), "{command}");
        }
        for command in [
            "cd .git && touch config",
            "(cd .git; touch config)",
            "pushd x",
            "touch a && popd",
            "touch .git/config",
            "tee .env",
        ] {
            assert!(!allowed(command), "{command}");
        }
    }

    #[test]
    fn hook_shell_outside() {
        for command in [
            "mkdir OUT/new",
            "touch OUT/file",
            "rm OUT/file",
            "rmdir OUT/dir",
            "cp file OUT/copy",
            "mv file OUT/moved",
            "cp OUT/file copy",
            "mkdir -p OUT/a/b OUT/c && touch OUT/c/file",
            "mkdir OUT/a | mkdir OUT/b",
            "rm -rf OUT/dir",
            "cat OUT/file | ls OUT",
            "echo hb > OUT/file",
            "cat 'OUT/a file' >OUT/file",
            "mkdir OUT/a && cat OUT/a/file",
        ] {
            hook_outside(command, true);
        }
    }

    // hc-out-a
    #[test]
    fn hook_shell_chmod() {
        hook_outside("chmod 600 OUT/file", true);
    }

    // hc-out-b, hc-out-c
    #[test]
    fn hook_shell_reference() {
        hook_outside("touch --reference=OUT/file local", true);
        hook_outside("touch -rOUT/file local", true);
    }

    // hc-out-d
    #[test]
    fn hook_shell_parent() {
        hook_outside("touch ../outside/file", true);
        hook_outside("touch OUT/sub/../file", false);
    }

    #[test]
    fn hook_shell_named_parent_no_grant() {
        for command in [
            "touch sub/../config",
            "cat sub/../secret.txt",
            "touch ~/sub/../config",
            "touch $HOME/sub/../config",
            "echo -n && touch sub/../config",
        ] {
            hook_no_grant(command);
        }
    }

    // hc-out-e, hc-out-f
    #[test]
    fn hook_shell_home() {
        hook_outside("touch $HOME/file", true);
        hook_outside("touch ~/file", true);
    }

    #[test]
    fn hook_shell_uncertain_home_no_grant() {
        for command in ["touch $HOME/config", "rm -rf ~/ws", "touch -c ~/file"] {
            for home in [None, Some("BASE/project"), Some("BASE/project/ws/.git")] {
                hook_no_grant_with_home(command, home);
            }
        }
    }

    #[test]
    fn hook_shell_empty_home_no_grant() {
        hook_no_grant("chmod 600 ~/");
        hook_no_grant("touch $HOME/");
        hook_no_grant("touch ~/.");
    }

    // hc-out-g, hc-out-h, hc-out-a
    #[test]
    fn hook_shell_join() {
        hook_outside("mkdir OUT/a ; touch OUT/file", true);
        hook_outside("mkdir OUT/a || touch OUT/file", true);
        hook_outside("mkdir OUT/a && chmod 600 local", true);
    }

    // hc-out-i, hc-out-j
    #[test]
    fn hook_shell_options() {
        hook_outside("cp -r file OUT/copy", true);
        hook_outside("mv -f file OUT/moved", true);
        hook_outside("cp -r OUT/d OUT/d2", true);
        hook_outside("mv -f OUT/a OUT/b", true);
    }

    // hc-out-k, hc-in-d
    #[test]
    fn hook_shell_glob() {
        hook_outside("touch OUT/*", true);
        hook_outside("touch OUT/*.txt", true);
        hook_outside("ls *.txt", true);
        hook_outside("cat OUT/*.txt", false);
    }

    #[test]
    fn hook_shell_pattern_no_grant() {
        for command in [
            "cat *.txt",
            "chmod 600 *.txt",
            "rm *.txt",
            "rmdir sub/*",
            "cp sub/* dest",
            "mv sub/* dest",
            "mkdir sub/*",
            "echo hi > *.txt",
            "cat file 2> *.txt",
            "rm -f *.txt",
            "echo -n > *.txt",
        ] {
            hook_no_grant(command);
        }
    }

    // hc-out-l
    #[test]
    fn hook_shell_append() {
        hook_outside("echo hb >> OUT/file", true);
    }

    // hc-out-m, hc-in-g
    #[test]
    fn hook_shell_stderr() {
        hook_outside("echo a > OUT/one 2> OUT/two", true);
        hook_outside("echo one 2>&1", true);
    }

    // hc-out-o
    #[test]
    fn hook_shell_backslashes() {
        // On Unix the leading backslash is ambiguous and needs approval.
        hook_outside("touch 'BACK\\file'", cfg!(windows));
    }

    // hc-in-b
    #[test]
    fn hook_shell_group() {
        hook_outside("(echo one)", true);
    }

    // hc-in-c, hc-in-f
    #[test]
    fn hook_shell_inside() {
        hook_outside("cat notes.txt >> log.txt", true);
        hook_outside("mkdir -v sub", true);
    }

    #[test]
    fn hook_shell_rejects_second_redirect() {
        hook_outside("echo hb > OUT/a > OUT/b", false);
    }

    #[test]
    fn hook_shell_rejects_unc() {
        hook_outside("touch //server/share/file", false);
    }

    #[test]
    fn hook_shell_rejects_drive_relative() {
        hook_outside("touch D:relative", false);
    }

    #[test]
    fn hook_shell_rejects_cd() {
        hook_outside("cd OUT && touch file", false);
    }

    #[test]
    fn hook_shell_rejects_here_document() {
        hook_outside("cat <<'EOF' > OUT/file\nhello\nEOF", false);
    }

    #[test]
    fn hook_shell_roots() {
        let drive = std::env::current_dir().unwrap();
        let drive = drive
            .ancestors()
            .last()
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        hook_no_grant(&format!("rm -rf {drive}"));
        for command in [
            "rm -rf BASE/project",
            "rm -rf BASE/users/home",
            "rm -rf BASE/users",
            "rm -rf .",
            "mv . BASE/outside",
            "mv . ../x",
            "rm -rf BASE/outside .",
            "rmdir BASE/extra",
            "cp BASE/extra/dir file",
            "rm -rf alias",
            "rm -rf /",
        ] {
            hook_no_grant(command);
        }
    }

    /// fixtures/authorization/default-mode-workspace-removal-print.json and
    /// extensions/pretooluse-allow-workspace-removal-print.json: the same refusal without a hook
    /// and after a hook's allow, also in dontAsk and bypassPermissions.
    #[test]
    fn dangerous_removal_with_and_without_a_hook() {
        assert_eq!(DANGEROUS_REMOVAL_PROSE.chars().count(), 221);
        let base = std::env::current_dir().unwrap();
        let root = base.join("outer").join("ws");
        let places = Places {
            working: vec![root.clone()],
            home: None,
        };
        for (command, path) in [
            ("rm -rf .", &root),
            ("rm -rf ../ws", &root),
            ("rm -rf ..", &base.join("outer")),
        ] {
            let call = hook_command(command);
            let text = format!(
                "Dangerous rm operation detected: '{}'\n\n{DANGEROUS_REMOVAL_PROSE}",
                path.display()
            );
            let refused = Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied);
            for mode in [Mode::Default, Mode::DontAsk, Mode::BypassPermissions] {
                let mut memory = Memory {
                    folders: places.working.clone(),
                    ..Memory::default()
                };
                let mut policy = Policy::default();
                policy.mode = mode;
                let mut actions = Actions::new(policy, places.clone(), &mut memory);
                assert_eq!(actions.check(&call), refused, "{command} {mode:?}");
                assert!(actions.dangerous_removal);
                assert_eq!(
                    actions.check_with_rule(&call, true),
                    refused,
                    "{command} {mode:?}"
                );
            }
        }
    }

    #[test]
    fn hook_shell_wrapped_tree_root_no_grant() {
        for command in [
            "env rm -rf .",
            "command rm -rf .",
            "nice mv . BASE/outside",
            "env rm alias",
            "command rm BASE/users",
            "nice mv BASE/users/home dest",
            "env rmdir BASE/extra/dir",
            "echo -n && env rm -rf .",
        ] {
            hook_no_grant(command);
        }
    }

    #[test]
    fn hook_shell_wildcard_root_no_grant() {
        hook_no_grant("rm -r .");
        hook_no_grant("rm -f .");
        hook_no_grant("sh -c 'rm -rf BASE/users'");
        hook_no_grant("eval 'rmdir BASE/extra/dir'");
        hook_no_grant("sh -c 'rm -rf alias'");
        hook_no_grant("tar --directory=alias -xf a.tar");
        hook_no_grant("echo -n && tar --directory=protected -xf a.tar");
    }

    #[test]
    fn hook_shell_unread_protected_no_grant() {
        for command in [
            "echo -n && tee .git/config",
            "tee --output-error=warn .env",
            "sed -i s/a/b/ .ryuzi/settings.json",
            "echo -n && sed -i s/a/b/ .ryuzi/settings.json",
            "tee --output-error=warn .env > file",
            "echo -n && tee '.claude/settings.json'",
            "echo -n && tee --file=.mcp.json",
            "echo -n && tee x:.ssh/config",
            "echo -n && tee .vscode/settings.json",
            "echo -n && tee .idea",
            "other --file=.env",
            "other key=.env",
        ] {
            hook_no_grant(command);
        }
    }

    // No grant leaves the policy and the no-hook decision unchanged in both modes.
    fn hook_no_grant(command: &str) {
        hook_no_grant_with_home(command, Some("BASE/users/home"));
    }

    fn hook_no_grant_with_home(command: &str, home: Option<&str>) {
        let base = std::env::current_dir().unwrap();
        let root = base.join("project/ws");
        let places = Places {
            working: vec![root.clone(), base.join("extra/dir")],
            home: Some(base.join("users/home")),
        };
        let command = command.replace("BASE", &base.to_string_lossy().replace('\\', "/"));
        let call = hook_command(&command);
        for mode in [Mode::Default, Mode::DontAsk] {
            let mut memory = Memory {
                shell_home: home.map(|s| s.replace("BASE", &base.to_string_lossy())),
                folders: places.working.clone(),
                ..Memory::default()
            };
            memory
                .links
                .push((root.join("alias"), base.join("project")));
            memory
                .links
                .push((root.join("protected"), root.join(".git/config")));
            let mut policy = Policy::default();
            policy.mode = mode;
            let mut actions = Actions::new(policy, places.clone(), &mut memory);
            let mut snapshot = actions.judged().clone();
            let original = snapshot.policy.clone();
            assert_eq!(
                actions.allow_one_call(&mut snapshot, &call, None),
                Err(permission::HookBlock::Ordinary),
                "{command}"
            );
            assert_eq!(snapshot.policy, original);
            let hooked = actions.check_with_rule(&call, true);
            assert_eq!(hooked, actions.check(&call), "{command}");
            // A removal of the working directory or its ancestor is refused in every mode.
            assert!(
                matches!(
                    (mode, &hooked),
                    (Mode::Default, Check::Ask(_)) | (Mode::DontAsk, Check::ModeDenied(_))
                ) || matches!(&hooked, Check::Refuse(result, Report::Denied)
                    if result.content.starts_with(DANGEROUS_REMOVAL)),
                "{command} {hooked:?}"
            );
        }
    }

    #[test]
    fn hook_shell_bounds() {
        for command in [
            "rm -rf ~",
            "rm -rf $HOME/..",
            "mv -f . BASE/outside",
            "chmod 600 ../.git/config",
            "touch ~/.claude/x",
            "rm -rf BASE/project/*",
            "touch --reference=.env local",
            "touch -r.git/config local",
            "echo x 2> .env",
        ] {
            hook_no_grant(command);
        }
    }

    #[test]
    fn hook_shell_protected_operands() {
        for command in [
            "chmod 600 .git/config",
            "chmod 600 .ryuzi/settings.json",
            "tee .env",
            "tee .git/config",
            "tee protected",
            "cat -n protected",
            "echo -n && echo x > protected",
            "cat -n alias",
        ] {
            hook_no_grant(command);
        }
    }

    #[test]
    fn hook_shell_read_only() {
        for command in [
            "cat BASE/outside/.git/config",
            "ls BASE/outside/.claude",
            "echo BASE/outside/.git/config > local",
        ] {
            hook_no_grant(command);
        }
    }

    #[test]
    fn hook_shell_crossing() {
        let base = std::env::current_dir().unwrap();
        let root = base.join("ws");
        let link = root.join("hc_link.txt");
        let target = base.join("outside").join("hc_link_target.txt");
        let mut memory = Memory::default();
        memory.folders.push(root.clone());
        memory.links.push((link.clone(), target.clone()));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let shown = link.to_string_lossy().replace('\\', "/");
        for command in [
            "touch hc_link.txt".to_string(),
            format!("touch {shown}"),
            format!("touch -r{shown} local"),
            "mv -f hc_link.txt moved".to_owned(),
            "echo one 2> hc_link.txt".to_owned(),
        ] {
            let call = hook_command(&command);
            let mut actions = Actions::new(Policy::default(), places.clone(), &mut memory);
            assert!(matches!(actions.check(&call), Check::Ask(_)));
            // hc-out-p
            let text = format!("{} resolves through a symlink to {}, which is outside the allowed working directories", link.display(), target.display());
            assert_eq!(
                actions.check_with_rule(&call, true),
                Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
            );
            let mut interactive = actions.for_client(ClientCapabilities::all(), Entrypoint::Shell);
            assert!(matches!(
                interactive.check_with_rule(&call, true),
                Check::Ask(_)
            ));
        }
    }

    #[test]
    fn hook_shell_dontask_links() {
        let base = std::env::current_dir().unwrap();
        let root = base.join("ws");
        let link = root.join("hc_link.txt");
        let target = base.join("outside");
        let mut memory = Memory::default();
        memory.folders.push(root.clone());
        memory.links.push((link.clone(), target.clone()));
        memory
            .links
            .push((base.join("incoming"), root.join("file")));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let mut policy = Policy::default();
        policy.mode = Mode::DontAsk;
        let mut actions = Actions::new(policy, places, &mut memory);
        // An outgoing link gets no grant and the hc-out-p refusal.
        let call = hook_command("touch hc_link.txt");
        let text = format!(
            "{} resolves through a symlink to {}, which is outside the allowed working directories",
            link.display(),
            target.display()
        );
        assert!(matches!(actions.check(&call), Check::ModeDenied(_)));
        assert_eq!(
            actions.check_with_rule(&call, true),
            Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
        );
        // The wildcard checks the incoming link's spelling and still denies it.
        let incoming = base.join("incoming").to_string_lossy().replace('\\', "/");
        let call = hook_command(&format!("touch {incoming}"));
        let mut snapshot = actions.judged().clone();
        assert_eq!(actions.allow_one_call(&mut snapshot, &call, None), Ok(()));
        assert!(matches!(
            actions.check_with_rule(&call, true),
            Check::ModeDenied(_)
        ));
    }

    #[test]
    fn hook_shell_incoming() {
        let base = std::env::current_dir().unwrap();
        let root = base.join("ws");
        let mut memory = Memory::default();
        memory.folders.push(root.clone());
        memory
            .links
            .push((base.join("incoming"), root.join("file")));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let incoming = base.join("incoming").to_string_lossy().replace('\\', "/");
        for name in ["touch", "cat", "ls", "chmod 600"] {
            let call = hook_command(&format!("{name} {incoming}"));
            assert!(
                matches!(actions.check_with_rule(&call, true), Check::Ask(_)),
                "{name}"
            );
        }
    }

    fn hook_file_blocked(link: &Path, target: &Path, names: &[&str]) {
        let mut memory = Memory::default();
        memory.links.push((link.to_owned(), target.to_owned()));
        let root = std::env::current_dir().unwrap().join("ws");
        memory.folders.push(root.clone());
        let places = Places {
            working: vec![root],
            home: None,
        };
        let actions = Actions::new(Policy::default(), places, &mut memory);
        for name in names {
            let mut snapshot = actions.judged().clone();
            let tool = call("f", name, "{}");
            assert_eq!(
                actions.allow_one_call(&mut snapshot, &tool, Some(link)),
                Err(permission::HookBlock::Ordinary),
                "{name}"
            );
            assert_eq!(snapshot.policy, Policy::default());
        }
    }

    #[test]
    fn hook_file_crossing() {
        let base = std::env::current_dir().unwrap();
        let inside = base.join("ws/file");
        let outside = base.join("outside/file");
        let names = ["Write", "Edit", "NotebookEdit", "Read"];
        hook_file_blocked(&inside, &outside, &names);
        hook_file_blocked(&outside, &inside, &names);

        // A direct spelling can also name the target of a linked Workspace.
        let mut memory = Memory::default();
        let root = base.join("ws");
        let target = base.join("real");
        memory.folders.push(target.clone());
        memory.links.push((root.clone(), target.clone()));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let actions = Actions::new(Policy::default(), places, &mut memory);
        let mut snapshot = actions.judged().clone();
        let tool = call("f", "Write", "{}");
        assert_eq!(
            actions.allow_one_call(&mut snapshot, &tool, Some(&target.join("file"))),
            Err(permission::HookBlock::Ordinary)
        );
    }

    #[test]
    fn hook_file_exception() {
        let root = std::env::current_dir().unwrap().join("ws");
        hook_file_blocked(&root.join("file"), &root.join(".env"), &["Write"]);
        hook_file_blocked(&root.join(".env"), &root.join(".ssh/config"), &["Write"]);
        hook_file_blocked(&root.join(".ssh/config"), &root.join("file"), &["Write"]);
    }

    #[test]
    fn hook_protected_interactive() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        for path in [".ryuzi/settings.json", ".git/config"] {
            let input = serde_json::json!({"file_path":path,"content":"test"});
            for call in [
                hook_command(&format!("touch {path}")),
                call("w", "Write", &input.to_string()),
            ] {
                let snapshot = actions.judged().clone();
                let plain = actions.check_snapshot(&call, false, snapshot.clone(), "");
                assert!(matches!(plain, Check::Ask(_)), "{plain:?}");
                assert_eq!(actions.check_snapshot(&call, true, snapshot, ""), plain);
            }
        }
    }

    #[test]
    fn hook_shell_protected_link() {
        let root = std::env::current_dir().unwrap();
        let outside = root.parent().unwrap().join("outside");
        let mut memory = Memory::default();
        memory.folders.extend([root.clone(), outside.clone()]);
        memory
            .links
            .push((outside.join("file"), root.join(".git/config")));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let dir = outside.to_string_lossy().replace('\\', "/");
        // With an unmeasured option the ordinary target check still follows the link.
        let call = hook_command(&format!("touch -c {dir}/file"));
        assert!(matches!(
            actions.check_with_rule(&call, true),
            Check::Ask(_)
        ));

        // The measured grammar also checks the implicit destination of cp and mv.
        for command in [
            format!("touch {dir}/file"),
            format!("cp file {dir}"),
            format!("mv file {dir}"),
            format!("echo x > {dir}/file"),
            format!("echo {dir}/file > {dir}/file"),
        ] {
            assert!(
                matches!(
                    actions.check_with_rule(&hook_command(&command), true),
                    Check::Refuse(_, Report::Denied)
                ),
                "{command}"
            );
        }
    }

    #[test]
    fn hook_shell_failed_resolution() {
        let root = std::env::current_dir().unwrap();
        let file = root.parent().unwrap().join("outside/file");
        let mut memory = Memory::default();
        memory.folders.push(root.clone());
        memory.unreadable = Some(file.clone());
        let places = Places {
            working: vec![root],
            home: None,
        };
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let command = format!("touch {}", file.to_string_lossy().replace('\\', "/"));
        assert!(!matches!(
            actions.check_with_rule(&hook_command(&command), true),
            Check::Run(_)
        ));
    }

    #[test]
    fn hook_mode_change_before_dispatch() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let shared = actions.judgement();
        let mut replies = [
            reply(
                vec![Content::ToolUse(hook_command("mkdir marker"))],
                "tool_use",
            ),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |step, _| assert!(!matches!(step, Step::Running(_))),
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, mode, _| {
                assert_eq!(mode, Mode::Default);
                judged(&shared).cycle_to(Mode::Plan);
                Some(hooks::ToolHooks {
                    before: Some(Verdict::Allow(None)),
                    ..Default::default()
                })
            },
            &mut 0,
        )
        .unwrap();
        assert_eq!(turn.denials.len(), 1);
        assert!(memory.commands.is_empty());
    }

    /// The hooks come before the decision: a deny rule the user adds while a hook runs refuses
    /// the call, as it refuses a call that no hook matched.
    #[test]
    fn hook_rule_change_before_decision() {
        use crate::domain::permission::Kind;
        let launch = Launch {
            allow: vec![Rule::parse("Bash(mkdir *)").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let shared = actions.judgement();
        let mut replies = [
            reply(
                vec![Content::ToolUse(hook_command("mkdir marker"))],
                "tool_use",
            ),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut reports = Vec::new();
        run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |step, _| match step {
                Step::Running(_) => panic!("the call runs"),
                Step::Answered(_, _, report) => reports.push(report.clone()),
                _ => {}
            },
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| {
                let denied = Rule::parse("Bash(mkdir *)").unwrap();
                judged(&shared)
                    .policy
                    .add(Kind::Deny, denied, Source::Session);
                Some(hooks::ToolHooks {
                    before: Some(Verdict::Pass),
                    ..Default::default()
                })
            },
            &mut 0,
        )
        .unwrap();
        assert_eq!(reports, [Report::Denied]);
        assert!(memory.commands.is_empty());
    }

    #[test]
    fn hook_plan_allow() {
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let (commands, _, report, _) = hook_bash(policy, "mkdir marker", Verdict::Allow(None));
        assert!(commands.is_empty(), "{commands:?}");
        assert_eq!(report, Report::Denied);
    }

    #[test]
    fn hook_plan_update() {
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let update = Verdict::Allow(Some(serde_json::json!({"command":"mkdir marker2"})));
        let (commands, effective, report, _) = hook_bash(policy, "mkdir marker", update);
        assert_eq!(effective.text("command"), Some("mkdir marker"));
        assert!(commands.is_empty());
        assert_eq!(report, Report::Denied);
    }

    #[test]
    fn hook_dont_ask_allow() {
        let mut policy = Policy::default();
        policy.mode = Mode::DontAsk;
        let (commands, _, report, _) = hook_bash(policy, "mkdir marker", Verdict::Allow(None));
        assert_eq!(commands, ["mkdir marker"]);
        assert!(matches!(
            report,
            Report::Ran {
                grant: Grant::Rule(Source::Session),
                ..
            }
        ));
    }

    #[test]
    fn hook_pass_redirection() {
        // user-tool-hook-inputs-and-matchers-print.json, hk-pre-allow.
        let command = "echo one > pre_allow_marker.txt";
        let (_, _, report, meta) = hook_bash(Policy::default(), command, Verdict::Pass);
        assert_eq!(report, Report::Denied);
        assert!(matches!(meta, Meta::Ordinary));
    }

    #[test]
    fn hook_pass_deny_rules() {
        for rule in ["Write(pre_allow_marker.txt)", "Bash(echo *)"] {
            let mut policy = Policy::default();
            policy.add(
                permission::Kind::Deny,
                Rule::parse(rule).unwrap(),
                Source::User,
            );
            let (_, _, report, meta) =
                hook_bash(policy, "echo one > pre_allow_marker.txt", Verdict::Pass);
            assert!(matches!(
                report,
                Report::Denied | Report::RedirectionDenied(Source::User)
            ));
            assert!(
                matches!(meta, Meta::DeniedByRule { notify: true }),
                "{rule}"
            );
        }
    }

    #[test]
    fn hook_pass_mode_refusal() {
        let mut policy = Policy::default();
        policy.mode = Mode::DontAsk;
        let (_, _, report, meta) = hook_bash(policy, "mkdir marker", Verdict::Pass);
        assert_eq!(report, Report::Denied);
        assert!(matches!(meta, Meta::Ordinary));
    }

    #[test]
    fn hook_skill_tools() {
        use crate::domain::command::{Origin, PromptFile};
        let skills = ["plain", "declared"].map(|name| Command {
            name: name.into(),
            description: name.into(),
            aliases: vec![],
            hint: None,
            origin: Origin::User,
            fullscreen_only: false,
            file: Some(PromptFile {
                path: name.into(),
                skill: true,
                user_invocable: true,
                model_invocable: true,
                workflow: None,
            }),
        });
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).with_skills(
            Catalog::new(skills.into(), vec![], false),
            |command, _| {
                Ok(SkillPrompt {
                    body: "instructions".into(),
                    declares_tools: command.name == "declared",
                })
            },
            |_, _| panic!("searched"),
        );
        let plain = call("p", "Skill", r#"{"skill":"plain"}"#);
        let declared = call("d", "Skill", r#"{"skill":"declared"}"#);
        assert_eq!(
            actions.check_with_rule(&plain, true),
            Check::Run(Grant::Workspace)
        );
        let question = actions.check(&declared);
        assert!(matches!(
            question,
            Check::Ask(Question {
                ask: Ask::Skill {
                    declares_tools: true,
                    ..
                },
                ..
            })
        ));
        assert_eq!(actions.check_with_rule(&declared, true), question);
    }

    #[test]
    #[cfg(windows)]
    fn interactive_bypass_limits_also_apply_in_the_agent_runner() {
        let rules = SourceSettings {
            deny: vec![
                Rule::parse("Bash(mkdir denied)").unwrap(),
                Rule::parse("Read(.ryuzi/**)").unwrap(),
            ],
            ask: vec![Rule::parse("Bash(mkdir ask)").unwrap()],
            ..Default::default()
        };
        let launch = Launch {
            skip: true,
            bypass_confirmed: true,
            ..Default::default()
        };
        let policy = Policy::new(&launch, &[(Source::User, &rules)], true);
        let mut memory = Memory::default();
        let mut actions = Actions::new(policy, places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        // Without the fork type a call can wait for its sub-agent.
        let switches = agent::Switches {
            fork: agent::Fork::Off,
            ..Default::default()
        };
        actions.enable_agents_with(&Default::default(), Vec::new(), None, switches);
        let agent = call(
            "a",
            "Agent",
            r#"{"description":"Check","prompt":"Check","run_in_background":false}"#,
        );
        assert!(actions
            .offered()
            .iter()
            .any(|tool| tool.name == agent::SPEC.name && !tool.description.contains("fork")));
        let write = call(
            "w",
            "Write",
            r#"{"file_path":".ryuzi/settings.json","content":"{}"}"#,
        );
        for (tool, expected) in [
            (hook_command("mkdir marker"), ""),
            (hook_command("mkdir denied"), "has been denied"),
            (hook_command("mkdir ask"), "haven't granted it yet"),
            (write, "Read deny rule"),
            (hook_command("rm -rf ."), "Dangerous rm operation detected"),
        ] {
            match actions.check(&tool) {
                Check::Run(Grant::Mode) => assert!(expected.is_empty()),
                Check::Ask(q) => {
                    assert_eq!(q.ask, Ask::Rule);
                    assert_eq!(expected, "haven't granted it yet");
                }
                Check::Refuse(result, Report::Denied) => {
                    assert!(!expected.is_empty() && result.content.contains(expected));
                }
                other => panic!("{other:?}"),
            }
            let mut replies = [
                reply(vec![Content::ToolUse(tool.clone())], "tool_use"),
                reply(vec![Content::Text("Done".into())], "end_turn"),
            ]
            .into_iter();
            let mut answered = Vec::new();
            agent::run(
                &mut actions,
                &agent,
                Grant::Mode,
                &mut |request| {
                    let TurnRequest::Isolated(request, Some(_), false) = request else {
                        panic!()
                    };
                    answered = request.messages;
                    Ok(replies.next().unwrap())
                },
                &Cancel::default(),
                &mut Vec::new(),
                &mut |_, _, _| None,
            )
            .unwrap();
            let Some(Message::UserBlocks(blocks)) = answered.last() else {
                panic!("{answered:?}")
            };
            let Content::ToolResult(result) = &blocks[0] else {
                panic!("{blocks:?}")
            };
            assert_eq!(result.tool_use_id, tool.id);
            assert!(result.content.contains(expected), "{result:?}");
        }
        assert_eq!(memory.commands, ["mkdir marker"]);
        assert!(memory.files.is_empty());
    }

    #[test]
    #[cfg(windows)]
    fn agent_cannot_overwrite_a_file_changed_since_the_parent_read_it() {
        let mut memory = Memory::default();
        let path = Path::new(r"D:\p\ws\note.txt");
        memory.files.insert(path.into(), b"changed".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        actions.set_shell_mode(Mode::AcceptEdits);
        actions.read.remember(path, b"original", true);
        let write = call(
            "w",
            "Write",
            r#"{"file_path":"note.txt","content":"replacement"}"#,
        );
        let Check::Refuse(expected, _) = actions.check(&write) else {
            panic!("main Write must be refused");
        };
        assert!(expected.content.contains(CHANGED_SINCE_READ));
        let mut replies = [
            reply(vec![Content::ToolUse(write)], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut answered = Vec::new();
        agent::run(
            &mut actions,
            &call(
                "a",
                "Agent",
                r#"{"description":"Write","prompt":"Write","run_in_background":false}"#,
            ),
            Grant::Mode,
            &mut |request| {
                let TurnRequest::Isolated(request, Some(_), false) = request else {
                    panic!()
                };
                answered = request.messages;
                Ok(replies.next().unwrap())
            },
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert_eq!(
            answered[2],
            Message::UserBlocks(vec![Content::ToolResult(expected)])
        );
        assert_eq!(memory.files[path], b"changed");
    }

    fn launch(id: &str) -> ToolUse {
        call(id, "Agent", r#"{"description":"Look","prompt":"Look."}"#)
    }

    /// A sub-agent launched in the background is a task of the main conversation that TaskStop
    /// does not reach: its ID is not found, and the launch stays queued.
    #[test]
    fn task_stop_does_not_reach_a_launched_sub_agent() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        start_background(&mut actions, 1);
        let (result, report) = agent::run(
            &mut actions,
            &launch("a"),
            Grant::Mode,
            &mut |_| panic!("a launch sends nothing"),
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert!(matches!(report, Report::Ran { shell: None, .. }));
        assert_eq!(result.outcome, Outcome::Ran(None), "no is_error member");
        let began = actions.began("a").unwrap();
        let id = began.task.id.clone();
        assert_eq!(
            result.content.lines().take(2).collect::<Vec<_>>(),
            [
                "Async agent launched successfully.",
                &format!("agentId: {id}")
            ]
        );
        assert_eq!(began.task.file, PathBuf::from(format!(r"D:\t\{id}.output")));
        assert_eq!(
            (began.call.as_str(), began.shell.description.as_str()),
            ("a", "Look")
        );
        let launched = began.launched.unwrap();
        assert_eq!(
            (launched.kind.as_str(), launched.prompt.as_str()),
            ("general-purpose", "Look.")
        );
        assert_eq!(launched.end, None);
        let running: Vec<_> = began.running.iter().map(|task| task.id.as_str()).collect();
        assert_eq!(running, ["b1", id.as_str()]);
        assert!(!actions.awaits_agent_turn());

        let stop = task_stop(&format!(r#"{{"task_id":"{id}"}}"#));
        let not_found = format!("No task found with ID: {id}");
        assert_eq!(actions.check(&stop), refused_with(&not_found));
        let (result, report, stopped) = actions.run_stop(&stop, Grant::Mode);
        assert_eq!(
            result.content,
            format!("<tool_use_error>{not_found}</tool_use_error>")
        );
        assert_eq!((report, stopped.is_none()), (Report::Refused, true));
        assert!(actions.effects.stops.is_empty(), "nothing was stopped");
        assert_eq!(actions.agents.queued.len(), 1);
        assert_eq!(actions.agents.stats.launched, 1);
    }

    /// A sub-agent whose output file cannot be created is not launched: its call answers with
    /// an error that names the failure, nothing is queued, and the call counts as failed.
    #[test]
    fn a_sub_agent_without_an_output_file_is_not_launched() {
        let mut memory = Memory {
            no_output: true,
            ..Memory::default()
        };
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        let (result, report) = agent::run(
            &mut actions,
            &launch("a"),
            Grant::Mode,
            &mut |_| panic!("nothing is sent"),
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert_eq!(report, Report::Refused);
        assert_eq!(
            result,
            ToolResult::not_run(
                "a",
                "The sub-agent could not be launched: Access is denied."
            )
        );
        assert!(actions.began("a").is_none());
        assert!(actions.agents.queued.is_empty());
        assert!(!actions.running());
        let stats = &actions.agents.stats;
        assert_eq!((stats.unset, stats.launched, stats.failed), (1, 0, 1));
        assert_eq!(stats.completed, 0);
    }

    /// Checking recipients holds the Session's Actions. Taking up a command end here would
    /// also join its thread under that lock (Effects::ended_task).
    #[test]
    fn listing_sub_agents_leaves_command_ends_to_the_task_loop() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        start_background(&mut actions, 1);
        actions.effects.ended.push_back("b1".into());
        assert!(actions.listed_agents().is_empty());
        assert_eq!(actions.shell_count(), 1);
        assert_eq!(actions.ended_now().len(), 1);
    }

    /// The end of a sub-agent launched in the background that arrived from its own thread is
    /// taken up between the main conversation's steps as a command's end is: told once
    /// ([`Actions::ended_now`]) and carried by the running Turn's next request
    /// ([`Actions::ended_within_turn`]), never again by a Turn of its own
    /// (fixtures/background/print-concurrency-print.json, in-turn-tool).
    #[test]
    fn a_launched_sub_agents_end_is_carried_by_the_next_request_of_a_running_turn() {
        let mut memory = Memory::default();
        let mut other = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        // The client starts the launch itself, below, as print mode's starter does on a thread.
        actions.start_agents_with(|_, _| {}, Box::new(()));
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(launch("a1"))], "tool_use"),
        ];
        super::run_turn(
            &mut actions,
            &[Message::User("Go.".into())],
            &mut |request| match request {
                TurnRequest::Conversation(..) => Ok(replies.pop().unwrap()),
                _ => panic!("no sub-agent request within the Turn"),
            },
            &mut |_, _| Answer::No,
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert!(!actions.awaits_agent_turn());
        let (mut worker, cancel) = actions.next_agent(|| &mut other).expect("the launch");
        let id = actions.began("a1").expect("running").task.id;
        let end = worker.run_agent(
            &cancel,
            &mut |_, _, _| Ok(reply(vec![Content::Text("Found.".into())], "end_turn")),
            &mut |_, _| Ok(()),
            &mut |_, _| Answer::No,
            &mut |_, _, _| None,
        );
        drop(worker);
        let arrival = actions.arrival();
        arrival
            .send(Arrived::ended(id.clone(), end, Box::new(|| {})))
            .unwrap();
        assert_eq!(
            actions.listed_agents()[0].status,
            messaging::Status::Completed
        );
        let told = actions.ended_now();
        let [told] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(
            (told.ended.call.as_str(), told.summary.as_str()),
            ("a1", "Agent \"Look\" finished")
        );
        assert_eq!(actions.ended_now(), []);
        let within = actions.ended_within_turn(&[]);
        assert_eq!(within.len(), 1);
        assert!(within[0].notice.contains("<result>Found.</result>"));
        assert!(!actions.awaits_agent_turn() && !actions.running());
        assert_eq!(notifications(&mut actions), []);
        assert_eq!(actions.agents.stats.completed, 1);
    }

    /// A client that starts each background sub-agent at its call ([`Actions::start_agents_with`])
    /// gets it at the call that launched it, in the order of the calls, while the Turn runs: no
    /// launch waits for the Turn to end.
    #[test]
    fn each_launch_is_started_at_its_call() {
        fn take(actions: &mut Actions<&mut Memory>, with: &mut (dyn std::any::Any + Send)) {
            let started = with.downcast_mut::<Vec<String>>().unwrap();
            while let Some(queued) = actions.agents.queued.pop_front() {
                started.push(queued.call().to_owned());
            }
        }
        let mut memory = Memory::default();
        let mut actions = answering(Policy::default(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        actions.start_agents_with(take, Box::new(Vec::<String>::new()));
        let calls = vec![
            Content::ToolUse(launch("a1")),
            Content::ToolUse(launch("a2")),
        ];
        let mut replies = vec![
            reply(vec![Content::Text("Next.".into())], "end_turn"),
            reply(calls, "tool_use"),
        ];
        let sent = std::cell::Cell::new(0);
        super::run_turn(
            &mut actions,
            &[Message::User("Go.".into())],
            &mut |request| match request {
                TurnRequest::Conversation(..) => {
                    sent.set(sent.get() + 1);
                    Ok(replies.pop().unwrap())
                }
                _ => panic!("no sub-agent request within the Turn"),
            },
            &mut |_, _| Answer::No,
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert_eq!(sent.get(), 2);
        let (_, with) = actions.starter.take().unwrap();
        let started = with.downcast::<Vec<String>>().unwrap();
        assert_eq!(*started, ["a1", "a2"]);
        assert!(actions.agents.queued.is_empty());
        assert_eq!(actions.agents.stats.launched, 2);
    }

    #[test]
    fn unavailable_skill_is_refused_before_lookup() {
        for (interactive, deny) in [(true, true), (false, true), (false, false)] {
            let mut launch = Launch::default();
            if deny {
                launch.deny = Rule::list("Skill");
            }
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
            if interactive {
                actions = actions.for_client(ClientCapabilities::all(), Entrypoint::Shell);
            }
            if deny {
                actions = actions.with_skills(
                    Catalog::default(),
                    |_, _| panic!("expanded"),
                    |_, _| panic!("searched"),
                );
            }
            assert!(!actions.offered().iter().any(|t| t.name == "Skill"));
            let call = call("load", "Skill", r#"{"skill":"missing"}"#);
            let Check::Refuse(result, Report::Refused) = actions.check(&call) else {
                panic!("expected the ordinary unavailable tool refusal");
            };
            assert_eq!(result.outcome, Outcome::NotRun);
            assert!(result.content.contains("No such tool available: Skill"));
        }
    }

    /// Deferred as in fixtures/context/tool-search-select-print.json. Input checks follow case 1 of
    /// fixtures/authorization/notebook-edit-print.json.
    #[test]
    fn notebook_edit_is_deferred_and_checks_its_input() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert!(!actions.offered().iter().any(|t| t.name == "NotebookEdit"));
        for input in [
            r#"{"cell_id":"c1","new_source":"x"}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":1}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","edit_mode":"move"}"#,
        ] {
            let edit = call("t1", "NotebookEdit", input);
            assert!(
                matches!(actions.check(&edit), Check::Refuse(result, Report::Refused)
                if result.content.contains("InputValidationError"))
            );
        }
    }

    #[test]
    fn unavailable_mcp_skips_hooks() {
        struct Refused;
        impl mcp::Mcp for Refused {
            fn servers(&self) -> &[mcp::Server] {
                &[]
            }
            fn refused_server(&self, tool: &str) -> Option<String> {
                (tool == "mcp__peer__echo").then(|| "peer".into())
            }
            fn retry_unavailable(&mut self, _: &str) -> Option<mcp::Retry> {
                Some(Box::new(|_| Some("peer unavailable".into())))
            }
            fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
                panic!("unexpected call")
            }
        }
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).with_mcp(Refused);
        let tool = call("a", "mcp__peer__echo", "{}");
        let mut replies = [
            reply(vec![Content::ToolUse(tool)], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!(),
            &mut |_, _| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| panic!("unexpected hook"),
            &mut 0,
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!()
        };
        let Content::ToolResult(result) = &blocks[0] else {
            panic!()
        };
        assert_eq!(
            result.content,
            "<tool_use_error>Error: No such tool available: mcp__peer__echo. peer unavailable</tool_use_error>"
        );
        assert!(turn.denials.is_empty());
    }

    /// While a server whose sign-in failed is tried again, the other conversations use the client.
    #[test]
    fn a_server_that_is_tried_again_holds_up_nobody_else() {
        use std::sync::mpsc;
        use std::time::Duration;
        struct Slow(mpsc::Sender<()>);
        impl mcp::Mcp for Slow {
            fn servers(&self) -> &[mcp::Server] {
                &[]
            }
            fn refused_server(&self, _: &str) -> Option<String> {
                Some("peer".into())
            }
            fn retry_unavailable(&mut self, _: &str) -> Option<mcp::Retry> {
                let began = self.0.clone();
                Some(Box::new(move |cancel| {
                    began.send(()).unwrap();
                    while !cancel.is_cancelled() {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    None
                }))
            }
            fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
                panic!("unexpected call")
            }
        }
        let limit = Duration::from_secs(5);
        let (began, trying) = mpsc::channel();
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory).with_mcp(Slow(began));
        let session = actions.mcp.get(mcp_clients::SESSION).unwrap();
        let (cancel, (send, used)) = (Cancel::default(), mpsc::channel());
        let turn = cancel.clone();
        let other = std::thread::spawn(move || {
            trying.recv_timeout(limit).unwrap();
            std::thread::spawn(move || send.send(session.lock().is_some()));
            let used = used.recv_timeout(limit);
            turn.cancel();
            used
        });
        assert_eq!(
            actions.retry_refused_server("mcp__peer__echo", &cancel),
            None
        );
        assert_eq!(other.join().unwrap(), Ok(true));
    }

    /// The wait for a result's count is stopped as a web tool's request is. What follows the
    /// count is an ordinary tool's again: Esc then stops the batch, and leaves the interrupt of
    /// the Turn's requests alone.
    #[test]
    fn a_result_that_was_counted_leaves_its_call_an_ordinary_tools() {
        use crate::adapters::output::{credentials, recording::Recording};
        use crate::application::chat::{Chat, Credential};
        struct Long(mcp::Server);
        impl mcp::Mcp for Long {
            fn servers(&self) -> &[mcp::Server] {
                std::slice::from_ref(&self.0)
            }
            fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
                Ok(mcp::CallResult {
                    content: vec![serde_json::json!({"type":"text","text":"x".repeat(60_000)})],
                    is_error: false,
                    plain_error: false,
                    reconnected_server: None,
                })
            }
        }
        let recording = Recording::new("anthropic", "Anthropic", &["m"], Some("m")).shared();
        let key = Credential::api_key("synthetic");
        let store = credentials::Memory::default().with("anthropic", key);
        let mut chat = Chat::new(vec![recording.clone()], Box::new(store));
        chat.login("anthropic").unwrap();
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_mcp(Long(mcp::Server {
            name: "peer".into(),
            source: "dynamic",
            display_name: Some("Peer".into()),
            instructions: None,
            tools: vec![mcp::Tool {
                title: None,
                name: "echo".into(),
                description: None,
                input_schema: serde_json::json!({"type":"object"}),
                read_only: false,
            }],
        }));
        let counter = chat.submit("Go.").unwrap().result_counter();
        assert!(counter.is_some());
        *actions.result_counter().lock().unwrap() = counter;
        let call = ToolUse {
            id: "toolu_1".into(),
            name: "mcp__peer__echo".into(),
            input: serde_json::Map::new(),
        };
        let cancel = Cancel::default();
        assert!(cancel.start(Worker::Tools));
        let grant = Grant::Rule(Source::CliArg);
        let (result, _) = actions.run_mcp(&call, grant, "m", &mut Vec::new(), &cancel);
        assert_eq!(result.content.len(), 60_000);
        assert_eq!(recording.counts().len(), 1);
        assert!(!cancel.stopped());
        assert!(cancel.escape(false, false));
        assert!(cancel.is_cancelled() && cancel.hooks().is_set());
        assert!(!cancel.interrupt.is_set());
    }

    #[test]
    fn mcp_rejects_non_text_blocks_and_keeps_calling() {
        use serde_json::json;
        struct Fake(mcp::Server);
        impl mcp::Mcp for Fake {
            fn servers(&self) -> &[mcp::Server] {
                std::slice::from_ref(&self.0)
            }
            fn call(
                &mut self,
                server: &str,
                tool: &str,
                call: &ToolUse,
            ) -> Result<mcp::CallResult, String> {
                assert_eq!((server, tool), ("peer", "echo"));
                assert_eq!(call.input["extra"], json!([42]));
                Ok(mcp::CallResult {
                    plain_error: false,
                    reconnected_server: None,
                    content: if call.id == "a" {
                        vec![json!({"type":"image"})]
                    } else {
                        vec![
                            json!({"type":"text","text":"one"}),
                            json!({"type":"text","text":"two"}),
                        ]
                    },
                    is_error: false,
                })
            }
        }
        let fake = Fake(mcp::Server {
            name: "peer".into(),
            source: "dynamic",
            display_name: Some("display".into()),
            instructions: Some("Echo text.".into()),
            tools: vec![mcp::Tool {
                title: None,
                name: "echo".into(),
                description: None,
                input_schema: json!({"type":"object"}),
                read_only: false,
            }],
        });
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        policy.allow(Rule::parse("mcp__peer__echo").unwrap(), Source::CliArg);
        let mut actions = Actions::new(policy, places(), &mut memory).with_mcp(fake);
        assert_eq!(actions.servers().len(), 1);
        assert_eq!(
            actions.judged().mcp_instructions,
            "MCP server peer provides this tool guidance\nEcho text."
        );
        let calls =
            ["a", "b"].map(|id| Content::ToolUse(call(id, "mcp__peer__echo", r#"{"extra":[42]}"#)));
        let mut replies = [
            reply(calls.into(), "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_turn(
            &mut actions,
            &[Message::User("go".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!(),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!()
        };
        let [Content::ToolResult(a), Content::ToolResult(b)] = blocks.as_slice() else {
            panic!()
        };
        assert!(a.content.contains("image"));
        assert_eq!(a.outcome, Outcome::Ran(Some(true)));
        assert_eq!(b.content, "one\ntwo");
    }

    /// Until the sign-in of f11-peer-and-control-protocols/20 exists, a call of either sign-in
    /// tool of a shell server that needs a sign-in fails at once as an error result: the server
    /// is not called and the Turn goes on.
    #[test]
    fn shell_sign_in_tools_fail_plainly_before_the_sign_in_exists() {
        struct NeedsAuth(mcp::Server, Vec<String>);
        impl mcp::Mcp for NeedsAuth {
            fn servers(&self) -> &[mcp::Server] {
                std::slice::from_ref(&self.0)
            }
            fn needs_auth(&self) -> &[String] {
                &self.1
            }
            fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
                panic!("a sign-in tool reached the server")
            }
        }
        let fake = NeedsAuth(
            mcp::Server {
                name: "peer".into(),
                source: "dynamic",
                display_name: None,
                instructions: None,
                tools: Vec::new(),
            },
            vec!["peer".into()],
        );
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        policy.allow(Rule::parse("mcp__peer").unwrap(), Source::CliArg);
        let mut actions = Actions::new(policy, places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell)
            .with_mcp(fake);
        let calls = [
            call("a", "mcp__peer__authenticate", "{}"),
            call(
                "c",
                "mcp__peer__complete_authentication",
                r#"{"callback_url":"http://localhost:1/callback?code=x&state=y"}"#,
            ),
        ]
        .map(Content::ToolUse);
        let mut replies = [
            reply(calls.into(), "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_turn(
            &mut actions,
            &[Message::User("Sign in".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!("unexpected permission question"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!()
        };
        let [Content::ToolResult(a), Content::ToolResult(c)] = blocks.as_slice() else {
            panic!("{blocks:?}")
        };
        for result in [a, c] {
            assert_eq!(result.outcome, Outcome::Ran(Some(true)), "{result:?}");
            assert!(
                result.content.starts_with("<tool_use_error>")
                    && result.content.contains("sign-in is not yet available"),
                "{}",
                result.content
            );
        }
    }

    #[test]
    fn mcp_inventory_supplies_the_owner() {
        struct Inventory(Vec<mcp::Server>);
        impl mcp::Mcp for Inventory {
            fn servers(&self) -> &[mcp::Server] {
                &self.0
            }
            fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
                unreachable!()
            }
        }
        let server = |name: &str, tool: &str| mcp::Server {
            name: name.into(),
            source: "dynamic",
            display_name: None,
            instructions: None,
            tools: vec![mcp::Tool {
                name: tool.into(),
                title: None,
                description: None,
                input_schema: serde_json::json!({"type":"object"}),
                read_only: false,
            }],
        };
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        for text in ["mcp__a__b__*", "mcp__plugin_x_y", "mcp__plugin_z_y__*"] {
            policy.allow(Rule::parse(text).unwrap(), Source::User);
        }
        let mut skipped = server("plugin:p:q", "unused");
        skipped.tools.clear();
        policy.allow(Rule::parse("mcp__plugin_p_q__*").unwrap(), Source::User);
        let mut actions = Actions::new(policy, places(), &mut memory).with_mcp(Inventory(vec![
            server("a", "b__c"),
            server("a__b", "d"),
            server("plugin:x:y", "one"),
            server("plugin_x_y", "two"),
            server("plugin:z:y", "echo"),
            server("plugin_p_q", "echo"),
            skipped,
        ]));
        for name in [
            "mcp__plugin_x_y__one",
            "mcp__plugin_x_y__two",
            "mcp__plugin_p_q__echo",
        ] {
            let check = actions.check(&call("a", name, "{}"));
            assert!(matches!(check, Check::Ask(_)), "{name}: {check:?}");
        }
        // `mcp__a__b__*` names the server `a__b` and, as a pattern, the tools of `a` that start
        // with `b__` (measurement server-rules, case p-allow-nested-two).
        for name in ["mcp__a__b__d", "mcp__a__b__c", "mcp__plugin_z_y__echo"] {
            assert_eq!(
                actions.check(&call("a", name, "{}")),
                Check::Run(Grant::Rule(Source::User))
            );
        }
        let mut judged = actions.judged();
        let deny = Rule::parse("mcp__a").unwrap();
        judged
            .policy
            .add(permission::Kind::Deny, deny, Source::User);
        let names = judged.enabled_mcp("").map(|t| t.name).collect::<Vec<_>>();
        // A deny for server `a` removes its own tool and, by name, the tool of `a__b`.
        assert!(!names.contains(&"mcp__a__b__d"));
        assert!(!names.contains(&"mcp__a__b__c"));
        assert!(names.contains(&"mcp__plugin_z_y__echo"));
    }

    /// A server whose list changes at its first call: it then has `late` too.
    struct Changing {
        server: mcp::Server,
        added: Vec<String>,
    }

    impl mcp::Mcp for Changing {
        fn servers(&self) -> &[mcp::Server] {
            std::slice::from_ref(&self.server)
        }
        fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
            if self.server.tools.len() == 1 {
                self.server.tools.push(mcp::Tool {
                    title: None,
                    name: "late".into(),
                    description: Some("Added later.".into()),
                    input_schema: serde_json::json!({"type":"object"}),
                    read_only: false,
                });
                self.added.push("mcp__peer__late".into());
            }
            Ok(mcp::CallResult {
                content: vec![serde_json::json!({"type":"text","text":"ok"})],
                is_error: false,
                plain_error: false,
                reconnected_server: None,
            })
        }
        fn take_added(&mut self) -> Vec<String> {
            std::mem::take(&mut self.added)
        }
    }

    /// A Turn of `model` that calls echo, and then the guessed late and an unknown tool, with tool
    /// search as `search` says and `launch` as the Model the Session was launched with. Returns
    /// the announcements and each call's result, in order.
    fn list_change_turn(launch: &str, model: &str, search: bool) -> (Vec<String>, Vec<String>) {
        let changing = Changing {
            server: mcp::Server {
                name: "peer".into(),
                source: "dynamic",
                display_name: Some("peer".into()),
                instructions: None,
                tools: vec![mcp::Tool {
                    title: None,
                    name: "echo".into(),
                    description: None,
                    input_schema: serde_json::json!({"type":"object"}),
                    read_only: false,
                }],
            },
            added: Vec::new(),
        };
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        // The server rule must cover tools added later as well as the initial list.
        policy.allow(Rule::parse("mcp__peer").unwrap(), Source::CliArg);
        let search = move |_: &str| (!search).then(|| "false".to_owned());
        let mut actions = Actions::new(policy, places(), &mut memory)
            .with_tool_search(search)
            .with_mcp(changing);
        actions.set_task_tools(Some(launch), |_| None);
        let mut replies = [
            reply_for(
                model,
                vec![Content::ToolUse(call("a", "mcp__peer__echo", "{}"))],
                "tool_use",
            ),
            reply_for(
                model,
                vec![
                    Content::ToolUse(call("b", "mcp__peer__late", "{}")),
                    Content::ToolUse(call("c", "mcp__peer__nope", "{}")),
                ],
                "tool_use",
            ),
            reply_for(model, vec![Content::Text("Done.".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_turn(
            &mut actions,
            &[Message::User("go".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!("unexpected permission question"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let mut announcements = Vec::new();
        let mut results = Vec::new();
        for message in &turn.messages {
            match message {
                Message::System(text) => announcements.push(text.clone()),
                Message::UserBlocks(blocks) => {
                    results.extend(blocks.iter().filter_map(|block| match block {
                        Content::ToolResult(result) => Some(result.content.clone()),
                        _ => None,
                    }))
                }
                _ => {}
            }
        }
        (announcements, results)
    }

    /// With tool search off a tool a list change added is never offered or announced, and a
    /// call of it by a guessed name is refused as any unknown name is. With tool search on it is
    /// announced, and a call of it reaches the server.
    #[test]
    fn a_tool_a_list_change_added_is_callable_only_where_offered() {
        let unknown = |name: &str| {
            format!("<tool_use_error>Error: No such tool available: {name}</tool_use_error>")
        };
        let (announcements, results) = list_change_turn("m", "m", false);
        assert!(announcements.is_empty());
        assert_eq!(
            results,
            [
                "ok".into(),
                unknown("mcp__peer__late"),
                unknown("mcp__peer__nope")
            ]
        );

        let (announcements, results) = list_change_turn("m", "m", true);
        assert_eq!(
            announcements,
            [format!("{}mcp__peer__late", tool_search::NOW_AVAILABLE)]
        );
        assert_eq!(results[..2], ["ok", "ok"]);
        assert_eq!(results[2], unknown("mcp__peer__nope"));
    }

    /// Whether a list change is announced follows the Model of the running Turn, not the one the
    /// Session was launched with.
    #[test]
    fn a_list_change_is_announced_for_the_model_of_the_turn() {
        let without = "claude-3-5-sonnet-20241022";
        let (announcements, results) = list_change_turn("claude-opus-5-5", without, true);
        assert!(announcements.is_empty());
        assert!(results[1].contains("No such tool available: mcp__peer__late"));
        let (announcements, results) = list_change_turn(without, "claude-opus-5-5", true);
        assert_eq!(
            announcements,
            [format!("{}mcp__peer__late", tool_search::NOW_AVAILABLE)]
        );
        assert_eq!(results[1], "ok");
    }

    /// A tool a list change added in a Turn whose Model has no tool search is refused there; once
    /// the Session switches to a Model with tool search, the first reply's calls are followed by
    /// its announcement, once, and from then it is callable; a later Turn announces nothing.
    #[test]
    fn a_tool_added_without_tool_search_is_announced_after_a_switch() {
        let changing = Changing {
            server: mcp::Server {
                name: "peer".into(),
                source: "dynamic",
                display_name: Some("peer".into()),
                instructions: None,
                tools: vec![mcp::Tool {
                    title: None,
                    name: "echo".into(),
                    description: None,
                    input_schema: serde_json::json!({"type":"object"}),
                    read_only: false,
                }],
            },
            added: Vec::new(),
        };
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        for rule in ["mcp__peer__echo", "mcp__peer__late"] {
            policy.allow(Rule::parse(rule).unwrap(), Source::CliArg);
        }
        let (without, with) = ("claude-3-5-sonnet-20241022", "claude-opus-5-5");
        let mut actions = Actions::new(policy, places(), &mut memory).with_mcp(changing);
        actions.set_task_tools(Some(without), |_| None);
        let mut turn = |model: &str, calls: &[&[&str]]| {
            let mut replies = calls
                .iter()
                .map(|names| {
                    let uses = names
                        .iter()
                        .map(|name| {
                            Content::ToolUse(call(name, &format!("mcp__peer__{name}"), "{}"))
                        })
                        .collect();
                    reply_for(model, uses, "tool_use")
                })
                .chain([reply_for(
                    model,
                    vec![Content::Text("Done.".into())],
                    "end_turn",
                )]);
            let turn = run_turn(
                &mut actions,
                &[Message::User("go".into())],
                &mut |_| Ok(replies.next().unwrap()),
                &mut |_, _| panic!("unexpected permission question"),
                &mut |_| {},
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            turn.messages
                .iter()
                .flat_map(|message| match message {
                    Message::System(text) => vec![format!("system: {text}")],
                    Message::UserBlocks(blocks) => blocks
                        .iter()
                        .filter_map(|block| match block {
                            Content::ToolResult(result) => Some(result.content.clone()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                })
                .collect::<Vec<_>>()
        };
        let unknown =
            "<tool_use_error>Error: No such tool available: mcp__peer__late</tool_use_error>";
        let announcement = format!("system: {}mcp__peer__late", tool_search::NOW_AVAILABLE);
        assert_eq!(turn(without, &[&["echo"], &["late"]]), ["ok", unknown]);
        assert_eq!(
            turn(with, &[&["late"], &["late"]]),
            [unknown, announcement.as_str(), "ok"]
        );
        assert_eq!(turn(with, &[&["late"]]), ["ok"]);
    }

    fn search_call(query: &str) -> ToolUse {
        call(
            "s",
            "ToolSearch",
            &serde_json::json!({"query":query}).to_string(),
        )
    }

    #[test]
    fn task_offers_in_the_shell() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/selection/task-tools-offer-by-model.json"
        ))
        .unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            if !case["name"].as_str().unwrap().starts_with("tty-") {
                continue;
            }
            // Deliberate difference (ADR 0059): another vendor's Model gets the four by default,
            // where the recording gives it none.
            if !case["mockTargetModel"].as_str().unwrap().contains("claude") {
                continue;
            }
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory)
                .for_client(ClientCapabilities::all(), Entrypoint::Shell);
            let model = case["mockTargetModel"].as_str().unwrap();
            actions.set_task_tools(Some(model), |_| None);
            let requests = &case["observed"]["launches"][0]["requests"];
            let initial = requests[0]["tools"].as_array().unwrap();
            let recorded = requests[0]["newMessages"].to_string();
            let names = |tools: &[Value]| {
                tools
                    .iter()
                    .map(|entry| entry.as_str().unwrap().trim_end_matches(" (defer_loading)"))
                    .filter(|name| tasks::is_task(name))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            let offered = |actions: &Actions<_>| {
                actions
                    .judged()
                    .offered_for(true, model)
                    .iter()
                    .filter(|t| tasks::is_task(t.name))
                    .map(|t| t.name.to_owned())
                    .collect::<Vec<_>>()
            };
            assert_eq!(offered(&actions), names(initial));
            let announcement = actions.judged().announcement_for(model).unwrap();
            for tool in [tasks::CREATE, tasks::GET, tasks::LIST, tasks::UPDATE] {
                assert_eq!(
                    announcement.lines().any(|n| n == tool.name),
                    recorded.contains(&format!("\\n{}\\n", tool.name)),
                    "{model}"
                );
            }
            let query = case["scriptedReplies"][0]["toolUse"]["input"]["query"]
                .as_str()
                .unwrap();
            search_turn_for(
                &mut actions,
                query,
                Answer::Unanswerable,
                &Cancel::default(),
                model,
                &mut |_| Ok(()),
            )
            .unwrap();
            let loaded = requests[1]["tools"].as_array().unwrap_or(initial);
            assert_eq!(offered(&actions), names(loaded), "{model}");
        }
    }

    /// The eight print cases: the four in the first request's tool list at once, only among the
    /// deferred tools, or absent from both.
    #[test]
    fn task_offers_by_model_in_print() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/selection/task-tools-offer-by-model-print.json"
        ))
        .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 8);
        for case in cases {
            let request = &case["expected"]["requests"][0];
            let model = request["model"].as_str().unwrap();
            let mut memory = Memory::default();
            let actions = Actions::new(Policy::default(), places(), &mut memory);
            actions.set_task_tools(Some(model), |_| None);
            let tools = actions
                .judged()
                .offered_for(true, model)
                .iter()
                .map(|t| t.name.to_owned())
                .collect::<Vec<_>>();
            let announcement = actions.judged().announcement_for(model).unwrap_or_default();
            for tool in [tasks::CREATE, tasks::GET, tasks::LIST, tasks::UPDATE] {
                assert_eq!(
                    tools.iter().any(|name| name == tool.name),
                    request["fiveInTools"][tool.name].as_bool().unwrap(),
                    "{model} {} in tools",
                    tool.name
                );
                assert_eq!(
                    announcement.lines().any(|line| line == tool.name),
                    request["fiveDeferred"][tool.name].as_bool().unwrap(),
                    "{model} {} deferred",
                    tool.name
                );
            }
            assert!(!tools.iter().any(|name| name == "TodoWrite"), "{model}");
        }
    }

    #[test]
    fn task_reads_use_the_session_list() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_task_tools(Some("claude-sonnet-4-6"), |_| None);
        let mut replies = [
            reply_for(
                "claude-sonnet-4-6",
                vec![Content::ToolUse(search_call(
                    "select:TaskCreate,TaskGet,TaskList,TaskUpdate",
                ))],
                "tool_use",
            ),
            reply_for(
                "claude-sonnet-4-6",
                vec![
                    Content::ToolUse(call(
                        "c",
                        "TaskCreate",
                        r#"{"subject":"one","description":"first","activeForm":"Doing one"}"#,
                    )),
                    Content::ToolUse(call(
                        "u",
                        "TaskUpdate",
                        r#"{"taskId":"1","status":"in_progress"}"#,
                    )),
                    Content::ToolUse(call("g", "TaskGet", r#"{"taskId":"1"}"#)),
                    Content::ToolUse(call("l", "TaskList", "{}")),
                ],
                "tool_use",
            ),
            reply_for(
                "claude-sonnet-4-6",
                vec![Content::Text("Done.".into())],
                "end_turn",
            ),
        ]
        .into_iter();
        let mut reads = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Tasks".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!("unexpected permission question"),
            &mut |step| {
                if let Step::Answered(call, result, _) = step {
                    if matches!(call.name.as_str(), "TaskGet" | "TaskList") {
                        reads.push(serde_json::from_str::<Value>(&result.content).unwrap());
                    }
                }
            },
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let list = serde_json::json!(actions.judged().tasks());
        assert_eq!(list[0]["status"], "in_progress");
        assert_eq!(list[0]["activeForm"], "Doing one");
        assert_eq!(reads, [list[0].clone(), list]);
        actions.clear_session();
        assert!(actions.judged().tasks().is_empty());
    }

    #[test]
    fn task_offers_follow_the_request_model_and_keep_the_list() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_task_tools(Some("claude-opus-5-5"), |_| None);
        let offered = |actions: &Actions<_>, model: &str| {
            actions
                .judged()
                .offered_for(true, model)
                .iter()
                .filter(|t| tasks::is_task(t.name))
                .map(|t| t.name.to_owned())
                .collect::<Vec<_>>()
        };
        assert!(offered(&actions, "claude-opus-5-5").is_empty());
        assert!(actions
            .judged()
            .announcement_for("claude-opus-5-5")
            .unwrap()
            .lines()
            .all(|line| !tasks::is_task(line)));

        let search = search_call("select:TaskCreate,TaskGet,TaskList,TaskUpdate");
        let found = actions
            .judged()
            .search(&search, true, "claude-sonnet-4-6")
            .unwrap();
        actions.judged().discovery.loaded.extend(found.names);
        assert_eq!(
            offered(&actions, "claude-sonnet-4-6"),
            ["TaskCreate", "TaskGet", "TaskList", "TaskUpdate"]
        );
        let mut replies = [
            reply_for(
                "claude-sonnet-4-6",
                vec![Content::ToolUse(call(
                    "c",
                    "TaskCreate",
                    r#"{"subject":"one","description":"first"}"#,
                ))],
                "tool_use",
            ),
            reply_for(
                "claude-sonnet-4-6",
                vec![Content::Text("Done.".into())],
                "end_turn",
            ),
        ]
        .into_iter();
        run_turn(
            &mut actions,
            &[Message::User("Tasks".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!("unexpected permission question"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let list = actions.judged().tasks().to_vec();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "1");

        assert!(offered(&actions, "claude-opus-5-5").is_empty());
        let refused = actions.check_for(&call("l", "TaskList", "{}"), "claude-opus-5-5");
        assert!(
            matches!(&refused, Check::Refuse(result, Report::Refused)
                if result.content.contains("No such tool available: TaskList")),
            "{refused:?}"
        );
        assert_eq!(actions.judged().tasks(), list.as_slice());
    }

    #[test]
    fn tool_search_inputs_print() {
        use serde_json::{json, Value};
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/context/tool-search-inputs-print.json"
        ))
        .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 44);
        let mut failures = Vec::new();
        for (index, case) in cases.iter().enumerate() {
            let input = case["input"].as_str().unwrap();
            let search = call("s", "ToolSearch", input);
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let mut replies = [
                reply(vec![Content::ToolUse(search)], "tool_use"),
                reply(vec![Content::Text("Done.".into())], "end_turn"),
            ]
            .into_iter();
            let turn = run_turn(
                &mut actions,
                &[Message::User("Search the tools.".into())],
                &mut |_| Ok(replies.next().unwrap()),
                &mut |_, _| panic!("unexpected question for {input}"),
                &mut |_| {},
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            let Message::UserBlocks(blocks) = &turn.messages[1] else {
                panic!("{input}")
            };
            let [Content::ToolResult(result)] = blocks.as_slice() else {
                panic!("{input}")
            };
            let tools = case["tools"].as_array().unwrap();
            let expected: Vec<_> = tools
                .iter()
                .map(|name| name.as_str().unwrap())
                .filter(|name| TOOLS.iter().any(|t| *name == t.name))
                .collect();
            if !tools.is_empty() && expected.is_empty() {
                continue;
            }
            let error = match result.outcome {
                Outcome::Ran(flag) => flag,
                Outcome::NotRun => Some(true),
                Outcome::Unknown => panic!("{input}"),
            };
            let names: Vec<_> = result
                .content
                .lines()
                .filter_map(|line| line.strip_prefix("<function>"))
                .map(|line| {
                    let tool: Value =
                        serde_json::from_str(line.strip_suffix("</function>").unwrap()).unwrap();
                    tool["name"].as_str().unwrap().to_owned()
                })
                .collect();
            let loaded = expected
                .iter()
                .copied()
                .filter(|name| deferred(name))
                .collect();
            if error != case.get("is_error").map(|v| v.as_bool().unwrap())
                || names != expected
                || actions.judged().discovery.loaded != loaded
                || (!case["text"].as_array().unwrap().is_empty()
                    && case["text"] != json!([result.content]))
            {
                failures.push(index + 1);
                eprintln!(
                    "row {} {input}: {error:?} {names:?} {}",
                    index + 1,
                    result.content
                );
            }
        }
        assert!(failures.is_empty(), "failed rows {failures:?}");
    }

    fn search_turn(
        actions: &mut Actions<&mut Memory>,
        query: &str,
        answer: Answer,
        cancel: &Cancel,
        record: &mut dyn FnMut(&Message) -> Result<(), String>,
    ) -> Result<Turn, TurnError> {
        search_turn_for(actions, query, answer, cancel, "m", record)
    }

    fn search_turn_for(
        actions: &mut Actions<&mut Memory>,
        query: &str,
        answer: Answer,
        cancel: &Cancel,
        model: &str,
        record: &mut dyn FnMut(&Message) -> Result<(), String>,
    ) -> Result<Turn, TurnError> {
        let mut replies = vec![
            reply_for(model, vec![Content::Text("Done.".into())], "end_turn"),
            reply_for(
                model,
                vec![Content::ToolUse(search_call(query))],
                "tool_use",
            ),
        ];
        run_turn(
            actions,
            &[Message::User("Find tools.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, question| {
                assert_eq!(
                    question.offer,
                    Offer::Rule(Rule::parse("ToolSearch").unwrap())
                );
                answer.clone()
            },
            &mut |_| {},
            cancel,
            record,
        )
    }

    #[test]
    fn tool_search_cancelled_turn_records_no_hit() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let cancel = Cancel::default();
        cancel.cancel();
        let mut records = Vec::new();
        let turn = search_turn(
            &mut actions,
            "select:NotebookEdit",
            Answer::Yes,
            &cancel,
            &mut |m| {
                records.push(m.clone());
                Ok(())
            },
        )
        .unwrap();
        assert!(turn.stopped);
        assert_eq!(
            records[1],
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
                "s", REJECTED
            ))])
        );
        assert!(actions.judged().discovery.loaded.is_empty());
    }

    #[test]
    fn tool_search_cancelled_before_append_rejects_computed_hit() {
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let cancel = Cancel::default();
        let search = actions
            .judged()
            .search(&search_call("select:NotebookEdit"), true, "")
            .unwrap();
        assert!(search.text.contains("NotebookEdit"));
        let answer = (
            ToolResult::ran("s", search.text, None),
            Report::Ran {
                grant: Grant::Mode,
                shell: None,
                change: None,
            },
        );
        cancel.cancel();
        let mut records = Vec::new();
        let (_, report) = actions
            .record_search(answer, search.names, &cancel, |message, _| {
                records.push(message.clone());
                Ok(())
            })
            .unwrap();
        assert_eq!(report, Report::Rejected);
        assert_eq!(
            records,
            [Message::UserBlocks(vec![Content::ToolResult(
                ToolResult::not_run("s", REJECTED)
            )])]
        );
        assert!(actions.judged().discovery.loaded.is_empty());
    }

    #[test]
    fn tool_search_deny_during_append_only_hides_the_hit() {
        use crate::domain::permission::Kind;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let shared = actions.judgement();
        let deny = Rule::parse("WebFetch").unwrap();
        search_turn(
            &mut actions,
            "select:WebFetch",
            Answer::Yes,
            &Cancel::default(),
            &mut |message| {
                if let Message::UserBlocks(_) = message {
                    judged(&shared)
                        .policy
                        .add(Kind::Deny, deny.clone(), Source::Local);
                }
                Ok(())
            },
        )
        .unwrap();
        assert!(!actions.offered().iter().any(|t| t.name == "WebFetch"));
        assert!(actions
            .judged()
            .policy
            .remove(Kind::Deny, &deny, Source::Local));
        assert!(actions.offered().iter().any(|t| t.name == "WebFetch"));
    }

    #[test]
    fn tool_search_failed_record_does_not_load() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let result = search_turn(
            &mut actions,
            "NotebookEdit",
            Answer::Yes,
            &Cancel::default(),
            &mut |m| {
                if matches!(m, Message::UserBlocks(_)) {
                    return Err("disk full".into());
                }
                Ok(())
            },
        );
        assert!(matches!(result, Err(TurnError::Failed(why)) if why.contains("disk full")));
        assert!(actions.judged().discovery.loaded.is_empty());
    }

    /// fixtures/context/tool-search-select-print.json, eagerName.
    #[test]
    fn tool_search_exact_offered_names_only_return_definitions() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let before = actions.offered();
        for query in ["select:Read", "read"] {
            let turn = search_turn(
                &mut actions,
                query,
                Answer::Yes,
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            let Message::UserBlocks(blocks) = &turn.messages[1] else {
                panic!()
            };
            let Content::ToolResult(result) = &blocks[0] else {
                panic!()
            };
            let definition = result
                .content
                .strip_prefix("<functions>\n<function>")
                .unwrap()
                .strip_suffix("</function>\n</functions>")
                .unwrap();
            let value: serde_json::Value = serde_json::from_str(definition).unwrap();
            assert_eq!(value["name"], "Read");
            // fixtures/context/read-tool-results-more-print.json, retry of big.txt.
            let schema = &value["parameters"];
            let flag = &schema["properties"]["allow_large"];
            assert_eq!(flag["type"], "boolean");
            assert!(!flag["description"].as_str().unwrap().is_empty());
            assert_eq!(schema["required"], serde_json::json!(["file_path"]));
            assert_eq!(schema["additionalProperties"], false);
            assert_eq!(actions.offered(), before);
            assert!(actions.judged().discovery.loaded.is_empty());
        }
    }

    #[test]
    fn tool_search_switch_and_deny() {
        use crate::domain::permission::Kind;
        for switch in [true, false] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory)
                .with_tool_search(|_| switch.then(|| "false".into()));
            let suffix = if switch {
                ""
            } else {
                actions.judged().policy.add(
                    Kind::Deny,
                    Rule::parse("ToolSearch").unwrap(),
                    Source::Local,
                );
                ". ToolSearch is disabled for this session, in subagents as well as here."
            };
            let Check::Refuse(result, _) = actions.check(&search_call("Read")) else {
                panic!()
            };
            assert_eq!(result.content, format!("<tool_use_error>Error: No such tool available: ToolSearch{suffix}</tool_use_error>"));
            assert_eq!(
                actions.offered().iter().map(|t| t.name).collect::<Vec<_>>(),
                [
                    "Bash",
                    "CronCreate",
                    "CronDelete",
                    "CronList",
                    "Edit",
                    "EnterWorktree",
                    "ExitWorktree",
                    "Glob",
                    "Grep",
                    "ListAgents",
                    "Monitor",
                    "NotebookEdit",
                    "Read",
                    "ScheduleWakeup",
                    "SendMessage",
                    "TaskStop",
                    "WebFetch",
                    "WebSearch",
                    "Write"
                ]
            );
        }
    }

    #[test]
    fn question_unsupported() {
        use serde_json::json;
        let item = json!({"question":"Which?", "header":"Color", "multiSelect":false,
            "options":[{"label":"Red","description":"R"},{"label":"Blue","description":"B"}]});
        let mut many = item.clone();
        many["multiSelect"] = json!(true);
        let mut preview = item.clone();
        preview["options"][1]["preview"] = json!("");
        let mut second = item.clone();
        second["question"] = json!("Which next?");
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let single = call(
            "q",
            "AskUserQuestion",
            &json!({"questions":[item]}).to_string(),
        );
        let Check::Collect(collected) = actions.check(&single) else {
            panic!("expected dialog for valid single-choice question");
        };
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0].question, "Which?");
        assert_eq!(
            collected[0].options,
            vec![("Red".into(), "R".into()), ("Blue".into(), "B".into()),]
        );
        for questions in [json!([item, second]), json!([many])] {
            let q = call(
                "q",
                "AskUserQuestion",
                &json!({"questions":questions}).to_string(),
            );
            assert!(
                matches!(actions.check(&q), Check::Collect(_)),
                "expected dialog: {questions}"
            );
        }
        // tests/fixtures/terminal/question-preview-format-120x40.json: a preview reaches the
        // dialog, and with RYUZI_QUESTION_PREVIEW_FORMAT=html one that is no HTML is refused.
        let q = call(
            "q",
            "AskUserQuestion",
            &json!({"questions":[preview]}).to_string(),
        );
        let Check::Collect(collected) = actions.check(&q) else {
            panic!("expected dialog for preview")
        };
        assert_eq!(collected[0].previews, [None, Some(String::new())]);
        assert!(actions.offered().contains(&question::SPEC));
        let mut actions = actions.with_question_previews(|name| {
            (name == "RYUZI_QUESTION_PREVIEW_FORMAT").then(|| "html".into())
        });
        assert!(actions.offered().contains(&question::HTML));
        let Check::Refuse(result, Report::Refused) = actions.check(&q) else {
            panic!("expected the html refusal")
        };
        assert_eq!(
            result,
            ToolResult::not_run(
                "q",
                r#"<tool_use_error>Option "Blue" in question "Which?": preview must contain HTML (previewFormat is set to "html"). Wrap content in a tag like <div> or <pre>.</tool_use_error>"#
            )
        );
    }

    #[test]
    fn question_reserved_label() {
        use serde_json::json;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        for label in [
            "[No preference]",
            "\u{feff} [No\t \u{a0}preference]\n",
            "[no preference]",
            "[No\u{85}preference]",
        ] {
            let input = json!({"questions":[{"question":"Which?", "header":"Color", "multiSelect":false,
                "options":[{"label":"Red","description":"R"},{"label":label,"description":"B"}]}]});
            let q = call("q", "AskUserQuestion", &input.to_string());
            if label.starts_with("[no") || label.contains('\u{85}') {
                let Check::Collect(collected) = actions.check(&q) else {
                    panic!("allowed label refused: {label:?}");
                };
                let labels: Vec<&str> = collected[0]
                    .options
                    .iter()
                    .map(|(text, _)| text.as_str())
                    .collect();
                assert_eq!(labels, vec!["Red", label]);
            } else {
                let Check::Refuse(result, Report::Refused) = actions.check(&q) else {
                    panic!("reserved label offered")
                };
                assert_eq!(
                    result,
                    ToolResult::not_run(
                        "q",
                        r#"<tool_use_error>InputValidationError: The label "[No preference]" is reserved for a skipped question. Reword that option and ask again.</tool_use_error>"#
                    )
                );
            }
        }
    }

    #[test]
    fn ask_user_question_still_needs_an_answer_in_bypass_and_plan() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json"
        ))
        .unwrap();
        let input = &fixture["cases"][3]["scriptedReplies"][0]["toolUse"]["input"];
        let question = call("id", "AskUserQuestion", &input.to_string());
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        for mode in [Mode::BypassPermissions, Mode::Plan] {
            actions.set_mode(mode);
            assert!(matches!(actions.check(&question), Check::Collect(_)));
        }
    }

    #[test]
    fn tool_search_ask_modes_and_print() {
        use crate::domain::permission::Kind;
        for mode in [
            Mode::Default,
            Mode::AcceptEdits,
            Mode::Plan,
            Mode::BypassPermissions,
            Mode::DontAsk,
        ] {
            for answer in [Answer::Yes, Answer::No, Answer::Unanswerable] {
                let mut memory = Memory::default();
                let mut actions = answering(Policy::default(), &mut memory);
                actions.set_mode(mode);
                actions.judged().policy.add(
                    Kind::Ask,
                    Rule::parse("ToolSearch").unwrap(),
                    Source::Local,
                );
                let turn = search_turn(
                    &mut actions,
                    "WebFetch",
                    answer.clone(),
                    &Cancel::default(),
                    &mut |_| Ok(()),
                )
                .unwrap();
                let denied = mode == Mode::DontAsk || answer == Answer::Unanswerable;
                assert_eq!(turn.denials.len(), usize::from(denied));
                assert_eq!(turn.stopped, !denied && answer == Answer::No);
                assert_eq!(
                    actions.judged().discovery.loaded.contains("WebFetch"),
                    !denied && answer == Answer::Yes
                );
            }
        }
    }

    #[test]
    fn tool_search_restore_requires_a_complete_correlated_success() {
        use crate::domain::journal::Record;
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let search = Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(
            search_call("WebFetch"),
        )]));
        let hit = actions
            .judged()
            .search(&search_call("WebFetch"), true, "")
            .unwrap()
            .text;
        let result = |text: &str, outcome| {
            let mut result = ToolResult::ran("s", text, None);
            result.outcome = outcome;
            Record::Message(Message::UserBlocks(vec![Content::ToolResult(result)]))
        };
        let ok = result(&hit, Outcome::Ran(None));
        actions.restore_tools(&[search.clone(), ok.clone()]);
        assert!(actions.judged().discovery.loaded.contains("WebFetch"));
        for outcome in [Outcome::Ran(Some(true)), Outcome::NotRun, Outcome::Unknown] {
            actions.restore_tools(&[search.clone(), result(&hit, outcome)]);
            assert!(actions.judged().discovery.loaded.is_empty());
        }
        actions.restore_tools(std::slice::from_ref(&ok));
        assert!(actions.judged().discovery.loaded.is_empty());
        for broken in [
            hit.lines().nth(1).unwrap(),
            hit.trim_end_matches("</functions>"),
            &hit.replace("</functions>", "<function>broken</function>\n</functions>"),
        ] {
            actions.restore_tools(&[search.clone(), result(broken, Outcome::Ran(None))]);
            assert!(actions.judged().discovery.loaded.is_empty(), "{broken}");
        }
    }

    #[test]
    fn tool_search_restore_accepts_explicit_false() {
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let call = search_call("WebFetch");
        let hit = actions.judged().search(&call, true, "").unwrap().text;
        let messages = [
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
                "s",
                hit,
                Some(false),
            ))]),
        ];
        actions.restore_messages(messages.iter());
        assert!(actions.judged().discovery.loaded.contains("WebFetch"));
    }

    #[test]
    fn tool_search_restore_stops_at_boundaries_and_excludes_disabled_tools() {
        use crate::domain::journal::Record;
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let call = search_call("WebSearch");
        let hit = actions.judged().search(&call, true, "").unwrap().text;
        let search = Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(call)]));
        let ok = Record::Message(Message::UserBlocks(vec![Content::ToolResult(
            ToolResult::ran("s", hit, None),
        )]));
        for boundary in [
            Record::NoResponse,
            Record::Message(Message::User("next".into())),
            Record::Prompt {
                message: Message::User("next".into()),
                model: "m".into(),
            },
            Record::Message(Message::Summary("summary".into())),
        ] {
            actions.restore_tools(&[search.clone(), boundary, ok.clone()]);
            assert!(actions.judged().discovery.loaded.is_empty());
        }
        let actions = actions.with_web_search(web_search::Service::Off);
        actions.restore_tools(&[search, ok]);
        assert!(actions.judged().discovery.loaded.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn tool_search_discovery_preserves_target_permissions() {
        use crate::domain::journal::Record;
        use crate::domain::permission::Kind;
        let read = call("r", "Read", r#"{"file_path":"nb.ipynb"}"#);
        for (target, rule) in [
            (
                call(
                    "e",
                    "NotebookEdit",
                    r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x"}"#,
                ),
                "Edit(nb.ipynb)",
            ),
            (
                call(
                    "f",
                    "WebFetch",
                    r#"{"url":"https://example.org","prompt":"page"}"#,
                ),
                "WebFetch(domain:example.org)",
            ),
            (
                call("w", "WebSearch", r#"{"query":"garden birds"}"#),
                "WebSearch",
            ),
        ] {
            for kind in [Kind::Allow, Kind::Ask, Kind::Deny] {
                let mut policy = Policy::default();
                if target.name == "WebSearch" && kind == Kind::Deny {
                    // A bare deny removes WebSearch from the pool. DontAsk denies an offered call.
                    policy.mode = Mode::DontAsk;
                } else {
                    policy.add(kind, Rule::parse(rule).unwrap(), Source::Local);
                }
                let mut memory = Memory::default();
                memory.files.insert(
                    PathBuf::from(r"D:\p\ws\nb.ipynb"),
                    br#"{"cells":[{"cell_type":"markdown","id":"c1","source":"one"}]}"#.to_vec(),
                );
                let mut actions = Actions::new(policy.clone(), places(), &mut memory);
                actions.run(&read, Grant::Workspace, &Cancel::default());
                let before = actions.check(&target);
                assert!(
                    matches!(
                        (&before, kind),
                        (Check::Run(_), Kind::Allow)
                            | (Check::Ask(_), Kind::Ask)
                            | (Check::Refuse(_, Report::Denied), Kind::Deny)
                    ) || matches!(
                        (&before, kind),
                        (Check::ModeDenied(_), Kind::Deny) if target.name == "WebSearch"
                    ),
                    "{target:?} {kind:?}: {before:?}"
                );
                let mut records = Vec::new();
                search_turn(
                    &mut actions,
                    &target.name,
                    Answer::Yes,
                    &Cancel::default(),
                    &mut |m| {
                        records.push(Record::Message(m.clone()));
                        Ok(())
                    },
                )
                .unwrap();
                assert!(actions.offered().iter().any(|t| t.name == target.name));
                assert_eq!(actions.check(&target), before);
                let mut reopened = Actions::new(policy, places(), &mut memory);
                reopened.restore_tools(&records);
                reopened.run(&read, Grant::Workspace, &Cancel::default());
                assert!(reopened.offered().iter().any(|t| t.name == target.name));
                assert_eq!(reopened.check(&target), before);
            }
        }
    }

    /// fixtures/context/tool-search-120x40.json and tool-search-select-print.json.
    /// A match supplies text and an ordinary definition, never permission.
    #[test]
    fn tool_search_rules_and_availability() {
        use crate::domain::permission::Kind;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .with_web_search(web_search::Service::Off);
        let search = call(
            "s",
            "ToolSearch",
            r#"{"query":"select:WebFetch,WebSearch,NotebookEdit"}"#,
        );
        let add = |a: &Actions<_>, kind, name: &str| {
            a.judged()
                .policy
                .add(kind, Rule::parse(name).unwrap(), Source::Local)
        };
        add(&actions, Kind::Deny, "NotebookEdit");
        let announced = actions.judged().announcement().unwrap();
        assert_eq!(
            announced.lines().skip(1).collect::<Vec<_>>(),
            [
                "CronCreate",
                "CronDelete",
                "CronList",
                "EnterWorktree",
                "ExitWorktree",
                "Monitor",
                "SendMessage",
                "TaskStop",
                "WebFetch"
            ]
        );
        assert!(actions
            .offered()
            .iter()
            .all(|t| !t.description.contains("WebSearch")));
        assert!(matches!(actions.check(&search), Check::Run(_)));
        let turn = search_turn(
            &mut actions,
            search.text("query").unwrap(),
            Answer::Yes,
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!()
        };
        let Content::ToolResult(result) = &blocks[0] else {
            panic!()
        };
        assert!(result.content.contains("WebFetch"));
        assert!(!result.content.contains("WebSearch") && !result.content.contains("NotebookEdit"));
        assert!(actions.offered().iter().any(|t| t.name == "WebFetch"));
        actions.clear_session();
        assert!(!actions.offered().iter().any(|t| t.name == "WebFetch"));
        add(&actions, Kind::Ask, "ToolSearch");
        assert!(matches!(
            actions.check(&search),
            Check::Ask(Question {
                ask: Ask::ToolSearch {
                    source: Source::Local,
                    ..
                },
                ..
            })
        ));
        add(&actions, Kind::Deny, "WebFetch");
        add(&actions, Kind::Deny, "TaskStop");
        add(&actions, Kind::Deny, "Monitor");
        add(&actions, Kind::Deny, "EnterWorktree");
        add(&actions, Kind::Deny, "ExitWorktree");
        add(&actions, Kind::Deny, "CronCreate");
        add(&actions, Kind::Deny, "CronDelete");
        add(&actions, Kind::Deny, "CronList");
        add(&actions, Kind::Deny, "SendMessage");
        assert!(!actions.offered().iter().any(|t| t.name == "ToolSearch"));
        assert_eq!(actions.judged().announcement(), None);
        assert!(
            matches!(actions.check(&search),Check::Refuse(result,_) if result.content.contains("ToolSearch is disabled"))
        );
    }

    /// fixtures/authorization/notebook-edit-print.json, expected.rule and invalidNotebook.
    #[test]
    #[cfg(windows)]
    fn notebook_edit_checks_read_then_change_then_cell_before_asking() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        let read = call("r", "Read", r#"{"file_path":"nb.ipynb"}"#);
        let edit = call(
            "e",
            "NotebookEdit",
            r#"{"notebook_path":"nb.ipynb","cell_id":"nope","new_source":"x"}"#,
        );
        let refused = |text: &str| {
            Check::Refuse(
                ToolResult::not_run("e", format!("<tool_use_error>{text}</tool_use_error>")),
                Report::Refused,
            )
        };
        assert_eq!(actions.check(&edit), refused(NOT_READ));
        let invalid = b"{ not json";
        actions.effects.write(&path, invalid).unwrap();
        let cancel = Cancel::default();
        let invalid_read = |actions: &mut Actions<&mut Memory>| {
            let (result, report) = actions.run(&read, Grant::Workspace, &cancel);
            assert_eq!(report, Report::Refused);
            assert!(result
                .content
                .starts_with("Notebook file is not valid JSON"));
        };
        invalid_read(&mut actions);
        assert_eq!(actions.check(&edit), refused(NOT_READ));
        let valid = br#"{"cells":[{"id":"c1","cell_type":"code","source":["one"]}]}"#;
        actions.effects.write(&path, valid).unwrap();
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(result.content, r#"<cell id="c1">one</cell id="c1">"#);
        assert_eq!(
            actions.check(&edit),
            refused("Cell with ID \"nope\" not found in notebook.")
        );
        assert_eq!(actions.effects.read(&path).unwrap(), valid);
        actions.effects.write(&path, invalid).unwrap();
        assert_eq!(actions.check(&edit), refused(CHANGED_SINCE_READ));
        invalid_read(&mut actions);
        assert_eq!(actions.check(&edit), refused(CHANGED_SINCE_READ));
        assert_eq!(actions.effects.read(&path).unwrap(), invalid);
    }

    /// fixtures/authorization/notebook-edit-more-print.json, expected.schema and inputChecks:
    /// what the schema refuses, then the checks in the comparator's order, each before the next.
    #[test]
    #[cfg(windows)]
    fn notebook_edit_checks_its_schema_then_path_cell_type_read_and_file() {
        let mut memory = Memory::default();
        memory.folders.push(PathBuf::from(r"D:\p\ws\dir.ipynb"));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let checked = |actions: &mut Actions<&mut Memory>, input: &str| match actions.check(&call(
            "e",
            "NotebookEdit",
            input,
        )) {
            Check::Refuse(result, Report::Refused) => result.content,
            other => panic!("{input}: {other:?}"),
        };
        for input in [
            r#"{"notebook_path":"nb.ipynb","cell_id":1,"new_source":"x"}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","cell_type":"raw"}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","extra":1}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","edit_mode":"delete"}"#,
        ] {
            assert_eq!(
                checked(&mut actions, input),
                "<tool_use_error>InputValidationError: NotebookEdit failed due to missing or \
                 invalid input</tool_use_error>"
            );
        }
        let wrapped = |text: &str| format!("<tool_use_error>{text}</tool_use_error>");
        // The extension comes first, whatever else is wrong, and its case counts.
        for path in ["notes.txt", "UPPER.IPYNB", "folder", ""] {
            let input =
                format!(r#"{{"notebook_path":"{path}","new_source":"x","edit_mode":"insert"}}"#);
            assert_eq!(
                checked(&mut actions, &input),
                wrapped(NOT_A_NOTEBOOK_PATH),
                "{path}"
            );
        }
        assert_eq!(
            checked(
                &mut actions,
                r#"{"notebook_path":"nb.ipynb","new_source":"x","edit_mode":"insert"}"#
            ),
            wrapped("Cell type is required when using edit_mode=insert.")
        );
        for path in ["nb.ipynb", "dir.ipynb"] {
            let input = format!(r#"{{"notebook_path":"{path}","new_source":"x"}}"#);
            assert_eq!(checked(&mut actions, &input), wrapped(NOT_READ), "{path}");
        }
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        let notebook =
            br#"{"cells":[{"cell_type":"code","source":["one"]}],"nbformat":4,"nbformat_minor":4}"#;
        actions.effects.write(&path, notebook).unwrap();
        let cancel = Cancel::default();
        let read = call(
            "r",
            "Read",
            r#"{"file_path":"nb.ipynb","offset":5,"limit":1}"#,
        );
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(
            result.content,
            r#"<cell id="cell-0">one</cell id="cell-0">"#
        );
        assert_eq!(
            checked(
                &mut actions,
                r#"{"notebook_path":"nb.ipynb","new_source":"x"}"#
            ),
            wrapped("Cell ID must be specified when not inserting a new cell.")
        );
        // An insert that names no cell is proposed, at the start and without an ID.
        let insert = call(
            "e",
            "NotebookEdit",
            r#"{"notebook_path":"nb.ipynb","new_source":"x","edit_mode":"insert","cell_type":"markdown"}"#,
        );
        let Check::Ask(question) = actions.check(&insert) else {
            panic!("an insert asks in the default mode")
        };
        let cell = question.change.unwrap().cell.unwrap();
        assert_eq!(cell.result(), "Inserted a new cell with x");
        actions.effects.files.clear();
        assert_eq!(
            checked(
                &mut actions,
                r#"{"notebook_path":"nb.ipynb","cell_id":"cell-0","new_source":"x"}"#
            ),
            wrapped(
                "Error calling tool (NotebookEdit): ENOENT: no such file or directory, stat \
                 'D:\\p\\ws\\nb.ipynb'"
            )
        );
    }

    /// An accepted edit is written, and the notebook read again shows the new cell among the
    /// others, whose outputs and metadata the file keeps
    /// (fixtures/authorization/notebook-edit-more-print.json, expected.replace and insert).
    #[test]
    #[cfg(windows)]
    fn notebook_edit_runs_and_the_notebook_reads_back_with_its_other_cells() {
        let notebook = serde_json::json!({
            "cells": [
                {"cell_type": "code", "execution_count": 2, "id": "c1", "metadata": {"tags": ["keep"]},
                 "outputs": [{"name": "stdout", "output_type": "stream", "text": ["out\n"]}],
                 "source": ["one"]},
                {"cell_type": "markdown", "id": "c2", "metadata": {}, "source": ["# Two"]},
            ],
            "metadata": {"language_info": {"name": "python"}}, "nbformat": 4, "nbformat_minor": 5
        });
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        let mut memory = Memory::default();
        memory
            .files
            .insert(path.clone(), notebook.to_string().into_bytes());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let cancel = Cancel::default();
        let read = call("r", "Read", r#"{"file_path":"nb.ipynb"}"#);
        let first = "<cell id=\"c1\">one</cell id=\"c1\">\n\nout\n";
        let second = "<cell id=\"c2\"><cell_type>markdown</cell_type># Two</cell id=\"c2\">";
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(result.content, format!("{first}\n{second}"));
        let edit = call(
            "e",
            "NotebookEdit",
            r##"{"notebook_path":"nb.ipynb","cell_id":"c2","new_source":"# New"}"##,
        );
        assert_eq!(actions.check(&edit), Check::Run(Grant::Mode));
        let (result, report) = actions.run(&edit, Grant::Mode, &cancel);
        assert_eq!(result.content, "Updated cell c2 with # New");
        assert!(matches!(report, Report::Ran { .. }));
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(
            result.content,
            format!("{first}\n{}", second.replace("# Two", "# New"))
        );
        let written: Value = serde_json::from_slice(&actions.effects.read(&path).unwrap()).unwrap();
        let mut expected = notebook;
        expected["cells"][1]["source"] = Value::from("# New");
        assert_eq!(written, expected);
        // The next edit needs no Read between: the Session knows what it wrote.
        let insert = call(
            "e2",
            "NotebookEdit",
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","edit_mode":"insert","cell_type":"code"}"#,
        );
        assert_eq!(actions.check(&insert), Check::Run(Grant::Mode));
        let (result, _) = actions.run(&insert, Grant::Mode, &cancel);
        assert!(
            result.content.starts_with("Inserted cell "),
            "{}",
            result.content
        );
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        let cells: Vec<&str> = result.content.split("\n<cell id=").collect();
        assert_eq!(cells.len(), 3, "{}", result.content);
        assert!(cells[1].contains("\">x</cell id=\""), "{}", cells[1]);
    }

    /// fixtures/authorization/notebook-edit-more-print.json, deny-edit-rule,
    /// deny-edit-rule-after-input-checks, deny-tool-rule-with-path, ask-edit-rule, ask-tool-rule
    /// and attachments-and-removed-file: the rules come after the input checks, and the
    /// attachments check after the rules.
    #[test]
    #[cfg(windows)]
    fn notebook_edit_meets_its_rules_after_its_input_checks() {
        let notebook = br#"{"cells":[{"attachments":{"a.png":{}},"cell_type":"markdown","id":"c1","source":"one"}]}"#;
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        let edit = |input: &str| call("e", "NotebookEdit", input);
        let replace = edit(r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x"}"#);
        let checked = |rules: SourceSettings, read: bool, call: &ToolUse| {
            let mut memory = Memory::default();
            memory.files.insert(path.clone(), notebook.to_vec());
            let launch = Launch {
                mode: Some(Mode::AcceptEdits),
                ..Launch::default()
            };
            let policy = Policy::new(&launch, &[(Source::User, &rules)], true);
            let mut actions = Actions::new(policy, places(), &mut memory);
            if read {
                let read = call_read();
                actions.run(&read, Grant::Workspace, &Cancel::default());
            }
            let check = actions.check(call);
            let ran = matches!(check, Check::Run(_))
                .then(|| actions.run(call, Grant::Mode, &Cancel::default()));
            (check, ran)
        };
        fn call_read() -> ToolUse {
            call("r", "Read", r#"{"file_path":"nb.ipynb"}"#)
        }
        let rules = |list: &str, rule: &str| {
            let rule = vec![Rule::parse(rule).unwrap()];
            match list {
                "deny" => SourceSettings {
                    deny: rule,
                    ..SourceSettings::default()
                },
                _ => SourceSettings {
                    ask: rule,
                    ..SourceSettings::default()
                },
            }
        };
        let denied = Check::Refuse(
            ToolResult::not_run("e", r"Permission to edit D:\p\ws\nb.ipynb has been denied."),
            Report::Denied,
        );
        assert_eq!(
            checked(rules("deny", "Edit(nb.ipynb)"), true, &replace).0,
            denied
        );
        let unread = Check::Refuse(
            ToolResult::not_run("e", format!("<tool_use_error>{NOT_READ}</tool_use_error>")),
            Report::Refused,
        );
        assert_eq!(
            checked(rules("deny", "Edit(nb.ipynb)"), false, &replace).0,
            unread
        );
        // A NotebookEdit rule that names a path matches nothing.
        let (check, _) = checked(rules("deny", "NotebookEdit(nb.ipynb)"), true, &replace);
        assert_eq!(check, Check::Run(Grant::Mode));
        let asked = |rule: &str| match checked(rules("ask", rule), true, &replace).0 {
            Check::Ask(question) => unanswered_text("NotebookEdit", &question.ask),
            other => panic!("{rule}: {other:?}"),
        };
        assert_eq!(
            asked("Edit(nb.ipynb)"),
            r"Ryuzi requested permissions to write to D:\p\ws\nb.ipynb, but you haven't granted it yet."
        );
        assert_eq!(
            asked("NotebookEdit"),
            "Ryuzi requested permissions to use NotebookEdit, but you haven't granted it yet."
        );
        // A code cell cannot hold attachments: the call passes the checks and fails when it
        // runs, its text as it is, and under a deny rule it is denied instead.
        let typed = edit(
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","cell_type":"code"}"#,
        );
        assert_eq!(
            checked(rules("deny", "Edit(nb.ipynb)"), true, &typed).0,
            denied
        );
        let (check, ran) = checked(SourceSettings::default(), true, &typed);
        assert_eq!(check, Check::Run(Grant::Mode));
        let (result, report) = ran.unwrap();
        assert_eq!(report, Report::Refused);
        assert!(result
            .content
            .starts_with("The notebook was not changed: this cell has attachments"));
    }

    /// fixtures/authorization/notebook-edit-more-print.json, read-valid, read-broken and
    /// read-large: a notebook with no cells, a folder named as a notebook, cells over the limit.
    #[test]
    #[cfg(windows)]
    fn notebook_read_reports_no_cells_a_folder_and_cells_over_the_limit() {
        let mut memory = Memory::default();
        memory.folders.push(PathBuf::from(r"D:\p\ws\dir.ipynb"));
        memory.folders.push(PathBuf::from(r"D:\p\ws\dir"));
        let empty = PathBuf::from(r"D:\p\ws\empty.IPYNB");
        memory.files.insert(empty, br#"{"cells":[]}"#.to_vec());
        let large = serde_json::json!({"cells": [{"cell_type": "code", "id": "c", "source": "s".repeat(300_000)}]});
        let path = PathBuf::from(r"D:\p\ws\large.ipynb");
        memory.files.insert(path, large.to_string().into_bytes());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let mut read = |file: &str| {
            let read = call("r", "Read", &format!(r#"{{"file_path":"{file}"}}"#));
            let (result, report) = actions.run(&read, Grant::Workspace, &Cancel::default());
            (result.content, matches!(report, Report::Ran { .. }))
        };
        assert_eq!(read("empty.IPYNB"), (NO_CELLS.to_owned(), true));
        assert_eq!(
            read("dir.ipynb"),
            (
                "EISDIR: illegal operation on a directory, read".to_owned(),
                false
            )
        );
        assert_eq!(
            read("dir"),
            (
                r"EISDIR: illegal operation on a directory, read 'D:\p\ws\dir'".to_owned(),
                false
            )
        );
        let (text, ran) = read("large.ipynb");
        assert!(!ran);
        assert!(
            text.starts_with(
                "Notebook content (293KB) exceeds maximum allowed size (256KB). Use Bash with jq \
                 to read specific portions:\n  cat <notebook_path> | jq '.cells[:20]' # First 20 \
                 cells\n"
            ),
            "{text}"
        );
        assert!(text.ends_with("| .source' # All code sources"), "{text}");
    }

    /// Effects in memory: files, folders, links (a path and where it leads), paths missing
    /// behind a link, a shell whose
    /// commands print nothing, and background commands, each of which ends, with the exit code
    /// `code`, while the next command runs, or, once `release` is raised, by the next look for an
    /// end. A monitor is a background command that nobody keeps: its watch is told what it
    /// wrote by the test, and only the Actions' look stops it. With `no_shell` there is no shell.
    #[derive(Default)]
    pub(super) struct Memory {
        pub(super) workflows: bool,
        /// The custom workflows a Workflow call's name can run, and those there are once they were
        /// read, when somebody edits them then.
        pub(super) named: std::cell::RefCell<crate::application::workflow::lookup::Found>,
        pub(super) edited: std::cell::Cell<Option<crate::application::workflow::lookup::Found>>,
        no_shell: bool,
        no_output: bool,
        code: i32,
        pub(super) release: Option<std::rc::Rc<std::cell::Cell<bool>>>,
        shell_home: Option<String>,
        shell_result: Option<ShellRun>,
        /// Whether no command's output can be saved, and the files of long outputs that went.
        unsaved: bool,
        discarded: Vec<PathBuf>,
        unreadable: Option<PathBuf>,
        /// The files a write to fails.
        pub(super) unwritable: Vec<PathBuf>,
        /// The other processes that run.
        pub(super) processes: Vec<u32>,
        /// Whether another process holds every lock file.
        pub(super) locked: bool,
        /// The work given to go on beside the Session, which the test does; without it, such work
        /// is done at once.
        pub(super) beside: Option<Vec<Work>>,
        /// Why a background job cannot be written.
        pub(super) unrecorded: Option<String>,
        /// What a check of the Session's worktree finds, when git can tell.
        pub(super) tree_changes:
            std::rc::Rc<std::cell::Cell<Option<crate::domain::worktree::Changes>>>,
        /// The worktree `git worktree list` shows at any path asked for.
        pub(super) found: Option<crate::domain::worktree::Found>,
        /// Whether git removes a worktree, and those it removed with whether it was forced to.
        pub(super) removes: bool,
        pub(super) removed: Vec<(PathBuf, bool)>,
        /// Why git refuses to remove the Session's worktree, once.
        pub(super) removal_refused: Option<crate::domain::worktree::RemovalError>,
        /// The worktrees whose lock was released, and why releasing it fails.
        pub(super) unlocked: Vec<PathBuf>,
        pub(super) unlock_refused: Option<String>,
        pub(super) during_bash: Option<Box<dyn FnOnce()>>,
        leave_on_probe: std::cell::Cell<Option<SharedJudgement>>,
        enter_on_plan_probe: std::cell::Cell<Option<SharedJudgement>>,
        pub(super) files: HashMap<PathBuf, Vec<u8>>,
        pub(super) folders: Vec<PathBuf>,
        pub(super) commands: Vec<String>,
        pub(super) links: Vec<(PathBuf, PathBuf)>,
        missing: Vec<PathBuf>,
        running: Vec<String>,
        ended: std::collections::VecDeque<String>,
        stops: Vec<String>,
        page: Option<web_fetch::Page>,
    }

    impl Effects for &mut Memory {
        fn record_job_worktree(
            &mut self,
            _job: &str,
            session: &str,
            _worktree: Option<(&Path, &str)>,
        ) -> Result<(), String> {
            let unrecorded = self.unrecorded.as_ref();
            unrecorded.map_or(Ok(()), |why| Err(format!("{why} {session}")))
        }

        fn worktree_changes(
            &self,
            _path: &Path,
            _base: &str,
        ) -> Option<crate::domain::worktree::Changes> {
            self.tree_changes.get()
        }

        fn find_worktree(
            &self,
            _working: &Path,
            _path: &Path,
        ) -> Option<crate::domain::worktree::Found> {
            self.found.clone()
        }

        fn unlock_worktree(
            &mut self,
            session: &crate::domain::worktree::Session,
        ) -> Result<(), String> {
            self.unlocked.push(session.path.clone());
            self.unlock_refused.clone().map_or(Ok(()), Err)
        }

        /// Git refuses, for the reason in `removal_refused`, unless it `removes`.
        fn remove_worktree(
            &mut self,
            session: &crate::domain::worktree::Session,
            discard: bool,
        ) -> Result<(), crate::domain::worktree::RemovalError> {
            if self.removes {
                self.removed.push((session.path.clone(), discard));
                return Ok(());
            }
            Err(self.removal_refused.take().unwrap_or_else(|| {
                crate::domain::worktree::RemovalError::Worktree(
                    "Worktrees are not available".to_owned(),
                )
            }))
        }

        fn save_output(&mut self, folder: &Path, output: &str) -> io::Result<PathBuf> {
            if self.unsaved {
                return Err(io::ErrorKind::StorageFull.into());
            }
            let file = folder.join("output.txt");
            self.files.insert(file.clone(), output.into());
            Ok(file)
        }

        fn save_output_file(&mut self, folder: &Path, output: &Path) -> io::Result<PathBuf> {
            let output = String::from_utf8(self.files[output].clone()).unwrap();
            self.save_output(folder, &output)
        }

        fn discard_output(&mut self, file: &Path) {
            self.discarded.push(file.to_owned());
        }

        fn save_mcp_picture(
            &mut self,
            folder: &Path,
            server: &str,
            extension: &str,
            data: &[u8],
        ) -> io::Result<PathBuf> {
            let file = folder.join(format!("{server}.{extension}"));
            self.files.insert(file.clone(), data.to_vec());
            Ok(file)
        }

        fn workflow_runner(
            &self,
        ) -> Option<Arc<dyn crate::application::workflow::Runner + Send + Sync>> {
            self.workflows
                .then(|| Arc::new(crate::adapters::output::workflow::QuickJs::default()) as Arc<_>)
        }

        fn workflows(
            &self,
            _cwd: &Path,
            _print: bool,
        ) -> crate::application::workflow::lookup::Found {
            let read = self.named.borrow().clone();
            if let Some(edited) = self.edited.take() {
                *self.named.borrow_mut() = edited;
            }
            read
        }

        fn has_shell(&self) -> bool {
            !self.no_shell
        }

        fn shell_home(&self) -> Option<&str> {
            self.shell_home.as_deref()
        }

        fn bash(
            &mut self,
            command: &ShellCommand<'_>,
            cancel: &Cancel,
        ) -> Result<ShellRun, String> {
            self.commands.push(command.command.to_owned());
            if let Some(change) = self.during_bash.take() {
                change();
            }
            self.ended.extend(self.running.drain(..));
            if let Some(result) = self.shell_result.take() {
                return Ok(result);
            }
            Ok(ShellRun {
                code: Some(0),
                interrupted: cancel.is_cancelled(),
                ..ShellRun::default()
            })
        }

        /// A task `b{n}`, the `n`th started when none was stopped, whose output goes to
        /// `D:\t\b{n}.output`.
        fn start_task(&mut self, _: &ShellCommand<'_>, _: &str) -> Result<Task, String> {
            let id = format!(
                "b{}",
                self.running.len() + self.ended.len() + self.stops.len() + 1
            );
            self.running.push(id.clone());
            let file = PathBuf::from(format!(r"D:\t\{id}.output"));
            Ok(Task { id, file })
        }

        fn ended_task(&mut self, _: Option<Duration>) -> Option<(String, i32)> {
            if self
                .release
                .as_ref()
                .is_some_and(|release| release.replace(false))
            {
                self.ended.extend(self.running.drain(..));
            }
            self.ended.pop_front().map(|id| (id, self.code))
        }

        fn start_monitor(
            &mut self,
            command: &ShellCommand<'_>,
            id: &str,
            _: &monitor::Shared,
        ) -> Result<Task, String> {
            self.start_task(command, id)
        }

        /// The output file of sub-agent `id` is `D:\t\{id}.output`, in no file system; with
        /// `no_output` it cannot be created.
        fn agent_output(&mut self, id: &str, _: &Path, _: &str) -> Result<PathBuf, String> {
            if self.no_output {
                return Err("Access is denied.".to_owned());
            }
            Ok(PathBuf::from(format!(r"D:\t\{id}.output")))
        }

        /// Stops the running task `id`; `stops` notes every stop asked for.
        fn stop_task(&mut self, id: &str) -> bool {
            self.stops.push(id.to_owned());
            let at = self.running.iter().position(|running| running == id);
            at.map(|at| self.running.remove(at)).is_some()
        }

        /// The file at `path`, its name's case ignored as on Windows.
        fn process_runs(&self, pid: u32, _started: Option<u64>) -> bool {
            self.processes.contains(&pid)
        }

        fn hold_lock(&mut self, _path: &Path) -> bool {
            !self.locked
        }

        fn beside(&mut self, work: Work) -> Option<Work> {
            match &mut self.beside {
                Some(works) => works.push(work),
                None => return Some(work),
            }
            None
        }

        fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
            self.files
                .iter()
                .find(|(file, _)| permission::same_path(file, path))
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }

        fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
            let bytes = self.read(path)?;
            Ok((bytes.len() as u64, Box::new(io::Cursor::new(bytes))))
        }

        fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
            if self.unwritable.iter().any(|file| file == path) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            self.files.insert(path.to_path_buf(), content.to_owned());
            Ok(())
        }

        fn write_plan(
            &mut self,
            path: &Path,
            content: &[u8],
            replace: Option<PlanFileId>,
        ) -> io::Result<PlanFileId> {
            if replace.is_none() && self.exists(path) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            self.write(path, content)?;
            Ok((0, [1; 16]))
        }

        fn plan_entry(&self, path: &Path) -> Option<PlanEntry> {
            if let Some(shared) = self.enter_on_plan_probe.take() {
                judged(&shared).cycle_by_key(Mode::Plan);
            }
            if !self.missing_or_regular_file(path)
                || path.ancestors().skip(1).any(|p| self.files.contains_key(p))
            {
                return None;
            }
            Some(match self.files.get(path) {
                Some(bytes) => PlanEntry::File {
                    id: (0, [1; 16]),
                    empty: bytes.is_empty(),
                },
                None => PlanEntry::Missing,
            })
        }

        fn exists(&self, path: &Path) -> bool {
            if let Some(shared) = self.leave_on_probe.take() {
                judged(&shared).cycle_to(Mode::Default);
            }
            self.files.contains_key(path) || self.is_dir(path)
        }

        fn missing_or_regular_file(&self, path: &Path) -> bool {
            !self.is_dir(path) && self.resolved(path).is_none()
        }

        fn is_dir(&self, path: &Path) -> bool {
            self.folders.iter().any(|folder| folder == path)
        }

        /// The path under a link, with the link's part replaced by where it leads, unless it is
        /// one of the missing paths.
        fn resolved(&self, path: &Path) -> Option<PathBuf> {
            if self.missing.iter().any(|gone| gone == path) {
                return None;
            }
            self.links.iter().find_map(|(link, target)| {
                let rest = path.strip_prefix(link).ok()?;
                Some(target.join(rest))
            })
        }

        fn bash_path(&self, path: &Path, directory: bool) -> Option<PathBuf> {
            if self.unreadable.as_deref() == Some(path) {
                return None;
            }
            let target = self
                .resolved(path)
                .map_or_else(|| path.to_owned(), |p| p.components().collect());
            // The standard test Session starts in this directory even when
            // no file or folder has been added to Memory.
            (!directory || target == Path::new(fixture_path!("ws")) || self.is_dir(&target))
                .then_some(target)
        }

        fn find_files(&mut self, _: &FileQuery) -> Result<SearchResult<Found>, String> {
            Ok(SearchResult::complete(Vec::new()))
        }

        fn search(&mut self, _: &LineQuery) -> Result<SearchResult<FileHits>, String> {
            Ok(SearchResult::complete(Vec::new()))
        }

        fn fetch(
            &mut self,
            _: &web_fetch::Fetch<'_>,
            _: Option<&Path>,
            _: &Cancel,
        ) -> web_fetch::Fetched {
            self.page.clone().map_or_else(
                || web_fetch::Fetched::Error("WebFetch is unavailable.".into()),
                web_fetch::Fetched::Page,
            )
        }
    }

    pub(super) fn places() -> Places {
        Places {
            working: vec![PathBuf::from(fixture_path!("ws"))],
            home: None,
        }
    }

    #[test]
    #[cfg(windows)]
    fn plan_collision_keeps_the_other_sessions_bytes() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(Path::new(fixture_path!("profile")), "Plan the marker.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"ours"});
        let write = call("w", "Write", &input.to_string());
        let input = serde_json::json!({"file_path":file});
        let read = call("r", "Read", &input.to_string());
        let input =
            serde_json::json!({"file_path":file, "old_string":"theirs", "new_string":"ours"});
        let edit = call("e", "Edit", &input.to_string());
        assert!(actions.effects.files.is_empty());
        actions
            .effects
            .files
            .insert(file.clone(), b"theirs".to_vec());
        assert!(matches!(actions.check(&read), Check::Ask(_)));
        for change in [&write, &edit] {
            assert!(matches!(actions.check(change), Check::Refuse(..)));
        }
        actions.run(&read, Grant::Rule(Source::Session), &Cancel::default());
        for change in [&write, &edit] {
            assert!(matches!(actions.check(change), Check::Ask(_)));
        }
        assert_eq!(actions.effects.files[&file], b"theirs");
    }

    #[test]
    #[cfg(windows)]
    // plan-ctrlg-and-names-120x40.json grants the Session's own file in these plan cases.
    fn plan_first_write_requires_exclusive_creation() {
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        let scratch = Scratch::new("plan-create");
        let session = || {
            Actions::new(Policy::default(), places(), Local::new(|_| None, false))
                .for_client(ClientCapabilities::all(), Entrypoint::Shell)
        };
        for tool in ["Write", "Edit"] {
            let mut actions = session();
            actions.set_shell_mode(Mode::Plan);
            actions.prepare_plan(&scratch.0, tool);
            let mut other = session();
            other.judged().plan = actions.judged().plan.clone();
            let file = actions.judged().plan.file().unwrap().to_owned();
            let input = if tool == "Write" {
                serde_json::json!({"file_path":file, "content":"ours"})
            } else {
                serde_json::json!({"file_path":file, "old_string":"", "new_string":"ours"})
            };
            let change = call("w", tool, &input.to_string());
            assert_eq!(actions.check(&change), Check::Run(Grant::PlanFile));
            // Both Sessions checked a free name. The other created it first.
            let input = serde_json::json!({"file_path":file, "content":""});
            let first = call("first", "Write", &input.to_string());
            assert_eq!(other.check(&first), Check::Run(Grant::PlanFile));
            other.run(&first, Grant::PlanFile, &Cancel::default());
            let (_, report) = actions.run(&change, Grant::PlanFile, &Cancel::default());
            assert_eq!(report, Report::Refused);
            assert!(std::fs::read(file).unwrap().is_empty());
        }
    }

    #[test]
    #[cfg(windows)]
    fn plan_replacement_does_not_inherit_ownership() {
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        let scratch = Scratch::new("plan-owner");
        let mut actions = Actions::new(Policy::default(), places(), Local::new(|_| None, false))
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(&scratch.0, "First.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"original"});
        let write = call("w", "Write", &input.to_string());
        let input = serde_json::json!({"file_path":file});
        let read = call("r", "Read", &input.to_string());
        assert_eq!(actions.check(&write), Check::Run(Grant::PlanFile));
        actions.run(&write, Grant::PlanFile, &Cancel::default());
        assert_eq!(actions.check(&read), Check::Run(Grant::PlanFile));
        let folder = file.parent().unwrap();
        let name = file.file_name().unwrap().to_str().unwrap();
        let read_at = |path: PathBuf| {
            let input = serde_json::json!({"file_path":path});
            call("r", "Read", &input.to_string())
        };
        let alias = folder.join("other").join("..").join(name);
        assert_eq!(actions.check(&read_at(alias)), Check::Run(Grant::PlanFile));
        for other in [
            folder.join(name.to_uppercase()),
            folder.join(format!("{name}.bak")),
            folder.join("other").join(name),
        ] {
            assert!(matches!(actions.check(&read_at(other)), Check::Ask(_)));
        }
        std::fs::rename(&file, file.with_extension("old")).unwrap();
        std::fs::write(&file, "original").unwrap();
        assert!(matches!(actions.check(&read), Check::Ask(_)));
        assert!(matches!(actions.check(&write), Check::Ask(_)));
    }

    #[test]
    #[cfg(windows)]
    fn plan_unresolvable_parent_gets_no_grant() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        let profile = Path::new(fixture_path!("profile"));
        actions.prepare_plan(profile, "Plan.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file});
        let read = call("r", "Read", &input.to_string());
        let input = serde_json::json!({"file_path":file, "content":"draft"});
        let write = call("w", "Write", &input.to_string());
        for parent in file.ancestors().skip(1).take(3) {
            actions.effects.files.insert(parent.into(), Vec::new());
            assert!(matches!(actions.check(&write), Check::Ask(_)), "{parent:?}");
            assert!(matches!(actions.check(&read), Check::Ask(_)), "{parent:?}");
            actions.effects.files.clear();
            actions.effects.links.push((parent.into(), parent.into()));
            assert!(matches!(actions.check(&write), Check::Ask(_)), "{parent:?}");
            assert!(matches!(actions.check(&read), Check::Ask(_)), "{parent:?}");
            actions.effects.links.clear();
        }
        assert!(matches!(actions.check(&read), Check::Ask(_)));
        assert_eq!(actions.check(&write), Check::Run(Grant::PlanFile));

        // A missing plans directory must not hide a junction higher up.
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        use std::os::windows::process::CommandExt;
        let scratch = Scratch::new("plan-junction");
        let profile = scratch.0.join("profile");
        let target = scratch.0.join("target");
        std::fs::create_dir(&target).unwrap();
        let mut local = Actions::new(Policy::default(), places(), Local::new(|_| None, false))
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        local.set_shell_mode(Mode::Plan);
        local.prepare_plan(&profile, "Plan.");
        let file = local.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"draft"});
        let write = call("w", "Write", &input.to_string());
        assert!(matches!(local.check(&write), Check::Ask(_)));
        let junction = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&profile)
            .arg(&target)
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(junction.status.success(), "{junction:?}");
        assert!(matches!(local.check(&write), Check::Ask(_)));
        assert!(!target.join("plans").exists());
    }

    /// plan-ctrlg-and-names-120x40, w9-e2-taken. The exception belongs to one Session.
    #[test]
    #[cfg(windows)]
    fn plan_file_permission_is_limited_to_the_active_file() {
        use crate::domain::permission::Kind;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        let profile = Path::new(fixture_path!("profile"));
        actions.prepare_plan(profile, "Plan the marker.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let path = file.as_path();
        let write = |path: &Path| {
            let input = serde_json::json!({"file_path":path, "content":"draft"});
            call("w", "Write", &input.to_string())
        };
        actions.effects.files.insert(path.into(), Vec::new());
        let run = Check::Run(Grant::PlanFile);
        assert_eq!(actions.check(&write(path)), run);
        let (result, _) = actions.run(&write(path), Grant::PlanFile, &Cancel::default());
        assert!(result.content.starts_with("File created successfully at:"));
        let edit = serde_json::json!({"file_path":path, "old_string":"draft", "new_string":"plan"});
        let edit = call("e", "Edit", &edit.to_string());
        assert_eq!(actions.check(&edit), run);
        actions.run(&edit, Grant::PlanFile, &Cancel::default());
        assert_eq!(actions.effects.files[path], b"plan");
        let read = serde_json::json!({"file_path":path});
        assert_eq!(actions.check(&call("r", "Read", &read.to_string())), run);
        let sibling = path.with_extension("copy.md");
        assert!(matches!(actions.check(&write(&sibling)), Check::Ask(_)));
        actions.effects.links.push((path.into(), sibling));
        assert!(matches!(actions.check(&write(path)), Check::Ask(_)));
        actions.effects.links.clear();
        actions.prepare_plan(profile, "Next.");
        let instructions = actions.judged().plan_instructions(&[]).unwrap();
        assert!(instructions.contains("existing plan"));
        actions.set_shell_mode(Mode::Default);
        assert!(actions.judged().plan_instructions(&[]).is_none());
        assert!(matches!(actions.check(&write(path)), Check::Ask(_)));
        actions.set_shell_mode(Mode::Plan);
        actions
            .judged()
            .policy
            .add(Kind::Ask, Rule::parse("Edit").unwrap(), Source::Local);
        assert!(matches!(actions.check(&write(path)), Check::Ask(_)));
        actions
            .judged()
            .policy
            .add(Kind::Deny, Rule::parse("Read").unwrap(), Source::Local);
        assert!(matches!(actions.check(&write(path)), Check::Refuse(..)));
        actions.clear_session();
        actions.set_shell_mode(Mode::Plan);
        assert!(actions.judged().plan.file().is_none());
    }

    #[test]
    fn webfetch_cancellation_discards_a_dispatched_helper_summary() {
        let mut effects = Memory {
            page: Some(web_fetch::Page {
                text: "Page contents.".into(),
                saved: String::new(),
                receipt: web_fetch::Receipt {
                    bytes: 14,
                    status: "200 OK".into(),
                },
            }),
            ..Memory::default()
        };
        let policy = Policy::new(&Launch::default(), &[], true);
        let mut actions = Actions::new(policy, places(), &mut effects);
        let fetch = call(
            "toolu_fetch",
            "WebFetch",
            r#"{"url":"https://example.invalid/","prompt":"Read it."}"#,
        );
        let cancel = Cancel::default();
        let (result, report) = actions.run_web_fetch(
            &fetch,
            Grant::Mode,
            &cancel,
            || {},
            |prompt| {
                assert!(prompt.contains("Page contents."));
                assert!(prompt.contains("Request: Read it."));
                cancel.cancel();
                Ok(reply(
                    vec![Content::Text("Late summary.".into())],
                    "end_turn",
                ))
            },
        );
        assert_eq!(report, Report::Rejected);
        assert_eq!(result.tool_use_id, fetch.id);
        assert_eq!(result.outcome, Outcome::NotRun);
        assert_eq!(result.content, REJECTED);
    }

    #[test]
    fn print_batch_records_and_reopens_in_request_order() {
        use crate::domain::journal::{self, Record};
        struct Nested;
        impl Attachments for Nested {
            fn clear_session(&mut self) {}

            fn for_sub_agent(&self) -> Box<dyn Attachments + Send> {
                Box::new(Nested)
            }

            fn after_read(&mut self, path: &Path) -> Vec<(PathBuf, String)> {
                vec![(
                    path.with_file_name("AGENTS.md"),
                    "child instructions".into(),
                )]
            }
        }
        let mut memory = Memory::default();
        memory.files.insert(
            fixture_path!("ws", "child", "notes.txt").into(),
            b"note".to_vec(),
        );
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.attach_with(Box::new(Nested));
        let first = call("read", "Read", r#"{"file_path":"child/notes.txt"}"#);
        let second = call("other", "Read", r#"{"file_path":"other.txt"}"#);
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![Content::ToolUse(first), Content::ToolUse(second)],
                "tool_use",
            ),
        ];
        let prompt = Message::User("Read both.".into());
        let mut records = vec![Record::Message(prompt.clone())];
        let mut sent = Vec::new();
        run_turn(
            &mut actions,
            &[prompt],
            &mut |wire| {
                sent = wire.to_vec();
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |message| {
                records.push(Record::Message(message.clone()));
                Ok(())
            },
        )
        .unwrap();
        assert!(
            matches!(&sent[2], Message::UserBlocks(b) if matches!(&b[..],
            [Content::ToolResult(a), Content::ToolResult(b), Content::Text(t)]
                if a.tool_use_id == "read" && b.tool_use_id == "other" && t.contains("child instructions"))),
            "{sent:?}"
        );
        assert_eq!(journal::history(&records)[..sent.len()], sent);
        assert_eq!(journal::reopen(records).history[..sent.len()], sent);
    }

    #[test]
    fn clear_releases_child_instructions_for_the_next_read() {
        use crate::adapters::output::instructions::{Loaded, ReadAttachments};
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("clear-attachments");
        let root = &scratch.0;
        std::fs::create_dir(root.join("child")).unwrap();
        std::fs::write(root.join("child/AGENTS.md"), "Remember this.").unwrap();
        let mut effects = Memory::default();
        let mut actions = Actions::new(
            Policy::default(),
            Places {
                working: vec![root.clone()],
                home: None,
            },
            &mut effects,
        );
        actions.attach_with(Box::new(ReadAttachments::new(root, &Loaded::default())));
        let read = call("read", "Read", r#"{"file_path":"child/notes.txt"}"#);
        let first = actions.after_read(&read);
        assert_eq!(first.len(), 1);
        assert!(actions.after_read(&read).is_empty());
        actions.clear_session();
        assert_eq!(actions.after_read(&read), first);
    }

    pub(super) fn call(id: &str, name: &str, input: &str) -> ToolUse {
        let serde_json::Value::Object(input) = serde_json::from_str(input).unwrap() else {
            panic!("an object")
        };
        ToolUse {
            id: id.into(),
            name: name.into(),
            input,
        }
    }

    pub(super) fn reply(content: Vec<Content>, stop: &str) -> Reply {
        reply_for("m", content, stop)
    }

    pub(super) fn reply_for(model: &str, content: Vec<Content>, stop: &str) -> Reply {
        let now = Instant::now();
        let text = content
            .iter()
            .filter_map(|block| match block {
                Content::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        Reply {
            model: model.into(),
            text,
            stop_reason: Some(stop.into()),
            refused: false,
            usage: Usage {
                input_tokens: 12,
                output_tokens: 5,
                ..Usage::default()
            },
            timeline: Timeline {
                sent: now,
                first_event: now,
                first_text: None,
                finished: now,
            },
            requests: 1,
            after: None,
            cut_call: false,
            content,
        }
    }

    #[test]
    fn turn_keys_answer_then_cycle() {
        let mut memory = Memory::default();
        let mut actions = answering(Policy::default(), &mut memory);
        let shared = actions.judgement();
        let mut pending = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![
                    Content::ToolUse(call(
                        "first",
                        "Write",
                        r#"{"file_path":"a.txt","content":"a"}"#,
                    )),
                    Content::ToolUse(call(
                        "second",
                        "Write",
                        r#"{"file_path":"b.txt","content":"b"}"#,
                    )),
                ],
                "tool_use",
            ),
        ];
        let mut asked = Vec::new();
        run_turn(
            &mut actions,
            &[],
            &mut |_| Ok(pending.pop().unwrap()),
            &mut |call, q| {
                asked.push(call.id.clone());
                if call.id == "first" {
                    assert_eq!(q.offer, Offer::AcceptEdits);
                    // Both keys reach the shell before the worker receives the answer.
                    let (grant, dir) = judged(&shared).accept(&q.offer);
                    judged(&shared).cycle_to(Mode::Plan);
                    Answer::Granted(grant, dir)
                } else {
                    Answer::No
                }
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(asked, ["first", "second"]);
        assert!(actions.judged().plan.active);
        assert_eq!(memory.files.len(), 1);
    }

    #[test]
    fn turn_keys_manual_plan_path() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(Path::new(fixture_path!("profile")), "Plan.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"ours"});
        let write = call("w", "Write", &input.to_string());
        let Check::Run(automatic) = actions.check(&write) else {
            panic!("expected a plan grant");
        };
        actions
            .effects
            .files
            .insert(file.clone(), b"theirs".to_vec());
        let input = serde_json::json!({"file_path":file});
        let read = call("r", "Read", &input.to_string());
        actions.set_shell_mode(Mode::Default);
        actions.run(&read, Grant::Rule(Source::Session), &Cancel::default());
        let Check::Ask(question) = actions.check(&write) else {
            panic!("expected an outside Write question");
        };
        assert!(matches!(question.offer, Offer::AcceptEditsIn(_)));
        let (manual, _) = actions.judged().accept(&question.offer);
        actions.set_shell_mode(Mode::Plan);
        let (_, report) = actions.run(&write, automatic, &Cancel::default());
        assert_eq!(report, Report::Refused);
        assert_eq!(actions.effects.files[&file], b"theirs");
        let (_, report) = actions.run(&write, manual, &Cancel::default());
        assert!(matches!(report, Report::Ran { .. }), "{report:?}");
        assert_eq!(actions.effects.files[&file], b"ours");
        assert_ne!(automatic, manual);
    }

    #[test]
    fn turn_keys_running_starts_call() {
        let mut memory = Memory::default();
        let mut actions = answering(Policy::default(), &mut memory);
        actions.set_shell_mode(Mode::AcceptEdits);
        let shared = actions.judgement();
        let mut pending = vec![reply(
            vec![
                Content::ToolUse(call("a", "Write", r#"{"file_path":"a","content":"a"}"#)),
                Content::ToolUse(call("b", "Write", r#"{"file_path":"b","content":"b"}"#)),
            ],
            "tool_use",
        )];
        let mut asked = Vec::new();
        let mut started = Vec::new();
        run_turn(
            &mut actions,
            &[],
            &mut |_| Ok(pending.pop().unwrap()),
            &mut |call, _| {
                asked.push(call.id.clone());
                Answer::No
            },
            &mut |step| {
                if let Step::Running(id) = step {
                    started.push(id.to_owned());
                    judged(&shared).cycle_to(Mode::Plan);
                }
            },
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(started, ["a"]);
        assert_eq!(asked, ["b"]);
        assert_eq!(memory.files.len(), 1);
    }

    #[test]
    fn plan_reminder_reentry_during_exit_probe() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let profile = PathBuf::from(fixture_path!("profile"));
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(&profile, "Plan.");
        actions.set_plan_profile(Some(profile));
        let reminder = actions.judged().plan_instructions(&[]).unwrap();
        actions.judged().cycle_by_key(Mode::Default);
        actions.judged().cycle_by_key(Mode::AcceptEdits);
        actions
            .effects
            .enter_on_plan_probe
            .set(Some(actions.judgement()));
        let messages = [Message::System(reminder), Message::User("Next.".into())];
        run_turn(
            &mut actions,
            &messages,
            &mut |wire| {
                assert_eq!(wire, messages);
                Ok(reply(vec![Content::Text("Done.".into())], "end_turn"))
            },
            &mut |_, _| unreachable!(),
            &mut |_| {},
            &Cancel::default(),
            &mut |message| {
                assert!(!plan::is_exit(message));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(actions.mode(), Mode::Plan);
    }

    #[test]
    fn turn_keys_recheck_before_dispatch() {
        let mut memory = Memory::default();
        let mut actions = answering(Policy::default(), &mut memory);
        actions.set_shell_mode(Mode::AcceptEdits);
        // Change mode during the preview, before the last check.
        actions
            .effects
            .leave_on_probe
            .set(Some(actions.judgement()));
        let mut pending = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![Content::ToolUse(call(
                    "w",
                    "Write",
                    r#"{"file_path":"a.txt","content":"a"}"#,
                ))],
                "tool_use",
            ),
        ];
        let turn = run_turn(
            &mut actions,
            &[],
            &mut |_| Ok(pending.pop().unwrap()),
            &mut |_, _| Answer::No,
            &mut |step| assert!(!matches!(step, Step::Running(_))),
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(turn.stopped && memory.files.is_empty());
    }

    #[test]
    // plan-ctrlg-and-names-120x40.json, the Session's plan file.
    fn turn_keys_plan_ownership_during_write() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(Path::new(fixture_path!("profile")), "Plan.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"ours"});
        let write = call("w", "Write", &input.to_string());
        assert_eq!(actions.check(&write), Check::Run(Grant::PlanFile));
        // Once dispatch has started, leaving plan must not skip its path
        // checks, exclusive creation or ownership record.
        actions
            .effects
            .leave_on_probe
            .set(Some(actions.judgement()));
        actions.run(&write, Grant::PlanFile, &Cancel::default());
        assert!(!actions.judged().plan.active);
        actions.set_shell_mode(Mode::Plan);
        assert!(actions.judged().plan.owns(&file));
    }

    #[test]
    fn turn_keys_bash_then_write_one_reply() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.set_shell_mode(Mode::Plan);
        actions.set_plan_profile(Some(PathBuf::from(fixture_path!("profile"))));
        actions.prepare_plan(Path::new(fixture_path!("profile")), "Plan it.");
        actions.set_shell_mode(Mode::AcceptEdits);
        let shared = actions.judgement();
        actions.effects.during_bash = Some(Box::new(move || judged(&shared).cycle_to(Mode::Plan)));
        let mut pending = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![
                    Content::ToolUse(call("b", "Bash", r#"{"command":"mkdir marker"}"#)),
                    Content::ToolUse(call("w", "Write", r#"{"file_path":"a.txt","content":"a"}"#)),
                ],
                "tool_use",
            ),
        ];
        let mut sent = Vec::new();
        let mut asked = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Go.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(pending.pop().unwrap())
            },
            &mut |call, q| {
                asked.push((call.id.clone(), q.offer.clone()));
                Answer::Yes
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(memory.commands, ["mkdir marker"]);
        assert_eq!(asked, [("w".to_owned(), Offer::Nothing)]);
        assert_eq!(memory.files.len(), 1);
        assert_eq!(sent[0], [Message::User("Go.".into())]);
        assert!(
            matches!(&sent[1][..], [.., Message::UserBlocks(results), Message::System(plan)]
            if results.len() == 2 && plan.contains("Create the plan at"))
        );
    }

    /// ADR 0010, part 4: the reply that asks for a call is recorded before the call runs, and the
    /// call's result as soon as it has one, before it is reported and before the next request; a
    /// reply that cannot be recorded ends the Turn before its call runs.
    #[test]
    fn a_reply_is_recorded_before_its_actions_and_each_result_as_it_comes() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash(mkdir marker)").unwrap()],
            ..Launch::default()
        };
        let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
        let replies = || {
            vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::ToolUse(bash.clone())], "tool_use"),
            ]
        };
        let log = std::cell::RefCell::new(Vec::new());
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let mut pending = replies();
        let turn = run_turn(
            &mut actions,
            &[Message::User("Make it.".into())],
            &mut |_| {
                log.borrow_mut().push("send".to_owned());
                Ok(pending.pop().unwrap())
            },
            &mut |_, _| panic!("nothing is asked"),
            &mut |step| {
                log.borrow_mut().push(match step {
                    Step::Running(_) => "run".to_owned(),
                    Step::Answered(..) => "answered".to_owned(),
                    Step::Loaded(..) => "loaded".to_owned(),
                    Step::Reported(_) => "reported".to_owned(),
                    Step::AgentStarted(_)
                    | Step::AgentAnswered(..)
                    | Step::AgentPart(_)
                    | Step::AgentReply(..)
                    | Step::Messaged(..)
                    | Step::AgentSpent(_) => unreachable!("no sub-agent"),
                    Step::Stopped(_) => "stopped".to_owned(),
                    Step::Began(_) => "began".to_owned(),
                    Step::Ended(_) => "ended".to_owned(),
                    Step::Delegated(_) => "delegated".to_owned(),
                    Step::Progress(_) => "progress".to_owned(),
                    Step::TakePrompts(_) => unreachable!("not interactive"),
                    Step::GoingOn(..) => unreachable!("each reply is finished"),
                })
            },
            &Cancel::default(),
            &mut |message| {
                log.borrow_mut().push(match message {
                    Message::AssistantBlocks(blocks) => format!("record reply of {}", blocks.len()),
                    Message::UserBlocks(blocks) => format!("record results of {}", blocks.len()),
                    other => format!("record {other:?}"),
                });
                Ok(())
            },
        )
        .unwrap();
        assert!(!turn.stopped);
        assert_eq!(memory.commands, ["mkdir marker"]);
        assert_eq!(
            log.into_inner(),
            [
                "send",
                "record reply of 1",
                "run",
                "record results of 1",
                "answered",
                "send",
                "record reply of 1",
            ]
        );

        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let mut pending = replies();
        let mut sent = 0;
        let failed = run_turn(
            &mut actions,
            &[Message::User("Make it.".into())],
            &mut |_| {
                sent += 1;
                Ok(pending.pop().unwrap())
            },
            &mut |_, _| panic!("nothing is asked"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Err("this process no longer owns the Session".into()),
        );
        assert_eq!(
            failed.unwrap_err(),
            TurnError::Failed(
                "the Session could not be recorded: this process no longer owns the Session".into()
            )
        );
        assert_eq!(sent, 1);
        assert!(memory.commands.is_empty(), "the call did not run");
    }

    /// A background command that ends while its Turn runs, as in the parity check's o19
    /// (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa: a background echo, then a foreground
    /// 'sleep 3; echo'): outside the interactive shell, the request after the foreground call's
    /// result carries the command's notice, as it is, in a system message after that result, the
    /// journal records it, and the Turn goes on to its third request with nothing left to notify.
    /// The interactive shell's Actions leave the end to the shell, which notifies once the Turn
    /// has ended.
    #[test]
    fn a_background_commands_end_during_its_turn_is_sent_within_the_turn() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash").unwrap()],
            ..Launch::default()
        };
        let background = call(
            "t1",
            "Bash",
            r#"{"command": "echo bg", "description": "Echo in the background",
                "run_in_background": true}"#,
        );
        let foreground = call("t2", "Bash", r#"{"command": "sleep 3; echo fg"}"#);
        let summary = "Background command \"Echo in the background\" completed (exit code 0)";
        let file = Path::new(r"D:\t\b1.output");
        let notice = bash::notice(bash::NOTICE, "b1", "t1", file, "completed", summary, &[]);
        for interactive in [false, true] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
            if interactive {
                actions = actions.for_client(ClientCapabilities::all(), Entrypoint::Shell);
            }
            let mut replies = vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::ToolUse(foreground.clone())], "tool_use"),
                reply(vec![Content::ToolUse(background.clone())], "tool_use"),
            ];
            let mut sent: Vec<Vec<Message>> = Vec::new();
            let mut recorded = Vec::new();
            let turn = run_turn(
                &mut actions,
                &[Message::User("Run the commands.".into())],
                &mut |messages| {
                    sent.push(messages.to_vec());
                    Ok(replies.pop().unwrap())
                },
                &mut |_, _| panic!("nothing is asked"),
                &mut |_| {},
                &Cancel::default(),
                &mut |message| {
                    recorded.push(message.clone());
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(sent.len(), 3, "interactive: {interactive}");
            assert_eq!(turn.reply.requests, 3);
            let result_of = |message: &Message| match message {
                Message::UserBlocks(blocks) => match blocks.as_slice() {
                    [Content::ToolResult(result)] => result.tool_use_id.clone(),
                    other => panic!("{other:?}"),
                },
                other => panic!("{other:?}"),
            };
            assert_eq!(result_of(sent[1].last().unwrap()), "t1");
            let within = Message::System(notice.clone());
            match interactive {
                false => {
                    let [.., results, last] = sent[2].as_slice() else {
                        panic!("{:?}", sent[2]);
                    };
                    assert_eq!(result_of(results), "t2");
                    assert_eq!(last, &within);
                    assert_eq!(
                        turn.messages.last(),
                        Some(&Message::AssistantBlocks(vec![Content::Text(
                            "Done.".into()
                        )]))
                    );
                    assert!(turn.messages.contains(&within));
                    assert!(recorded.contains(&within));
                    assert!(!actions.running());
                    assert_eq!(actions.notification(), None);
                }
                true => {
                    assert_eq!(result_of(sent[2].last().unwrap()), "t2");
                    assert!(!recorded.contains(&within));
                    assert!(actions.running());
                    let later = actions.notification().unwrap();
                    assert_eq!(later.notice, notice);
                    assert_eq!(later.prompt, bash::notification(&notice));
                }
            }
        }
    }

    /// The notice of a background command's end holds its description with entities, as a monitor's
    /// does (fixtures/terminal/reopened-call-kinds-120x100.json, told, journal).
    #[test]
    fn a_background_commands_end_holds_its_description_with_entities() {
        let input = r#"{"command": "echo bg", "description": "Wait <a> & go",
                "run_in_background": true}"#;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        actions.run(&call("t1", "Bash", input), Grant::Mode, &Cancel::default());
        exited(&mut actions, "b1", 0);
        let told = actions.notification().unwrap();
        let summary = "Background command \"Wait <a> & go\" completed (exit code 0)";
        assert_eq!(told.summary, summary);
        let held = bash::summary_of(&told.prompt).unwrap();
        assert_eq!(held, monitor::escape(summary));
        assert_ne!(held, summary);
    }

    /// A Monitor call `id` for `command`, described as `description`, with the timeout 10000 ms.
    fn monitor_described(id: &str, description: &str, command: &str) -> ToolUse {
        let input = serde_json::json!({"description": description, "timeout_ms": 10000, "command": command});
        call(id, "Monitor", &input.to_string())
    }

    pub(super) fn monitor(id: &str, command: &str) -> ToolUse {
        monitor_described(id, "m", command)
    }

    /// Runs the Monitor `call` in `actions` and gives its task's ID. The monitor is then held as
    /// started `ago` milliseconds earlier with the timeout `timeout`, so that what it wrote since
    /// is due without a wait.
    pub(super) fn start_monitor(
        actions: &mut Actions<&mut Memory>,
        call: &ToolUse,
        ago: u64,
        timeout: f64,
    ) -> String {
        let (result, report) = actions.run_monitor(call, Grant::Mode);
        assert!(matches!(report, Report::Ran { shell: None, .. }));
        assert_eq!(result.outcome, Outcome::Ran(None), "no is_error member");
        let started = Instant::now() - Duration::from_millis(ago);
        let entrypoint = actions.judged().entrypoint;
        let held = actions.tasks.last_mut().unwrap();
        match entrypoint {
            Entrypoint::Print => {
                assert_eq!(result.content, monitor::started(&held.task.id, 10_000.0))
            }
            Entrypoint::Shell => {
                assert!(result
                    .content
                    .starts_with(&format!("Monitor started (task {}, ", held.task.id)));
                assert!(result.content.contains("10s") && result.content.contains("TaskStop"));
            }
        }
        held.shell.started = started;
        held.watch = Some(Arc::new(Mutex::new(monitor::Watch::new(started, timeout))));
        held.task.id.clone()
    }

    /// Tells the watch of `actions`' monitor `task` what its command wrote, as the shell that
    /// keeps a command does: each piece with the milliseconds after the monitor's start it was
    /// read at, and when it closed its standard output.
    pub(super) fn wrote(
        actions: &mut Actions<&mut Memory>,
        task: &str,
        pieces: &[(u64, &str)],
        closed: Option<u64>,
    ) {
        let held = actions.tasks.iter().find(|held| held.task.id == task);
        let held = held.unwrap();
        let started = held.shell.started;
        let at = |ms: u64| started + Duration::from_millis(ms);
        let mut watch = monitor::locked(held.watch.as_ref().unwrap());
        for (ms, piece) in pieces {
            watch.wrote(at(*ms), piece.as_bytes());
        }
        if let Some(closed) = closed {
            watch.shut(at(closed));
        }
    }

    /// Ends the command of `actions`' monitor `task` with the exit code `code`.
    pub(super) fn exited(actions: &mut Actions<&mut Memory>, task: &str, code: i32) {
        actions.effects.running.retain(|running| running != task);
        actions.effects.ended.push_back(task.to_owned());
        actions.effects.code = code;
    }

    pub(super) fn notifications(actions: &mut Actions<&mut Memory>) -> Vec<Notification> {
        std::iter::from_fn(|| actions.notification()).collect()
    }

    /// Monitor is a deferred tool of print mode's main conversation
    /// (fixtures/background/bg-monitor-print.json: the queue's first call loads it). A deny rule
    /// for the whole Monitor tool takes it away as any tool, and so does one for the whole Bash
    /// tool, with the text of a tool that is not among those available; a sub-agent does not have
    /// it. The interactive shell's main conversation has it too
    /// ([`monitor_is_a_deferred_tool_of_the_shells_main_conversation`]).
    #[test]
    fn monitor_is_a_deferred_tool_of_print_modes_main_conversation() {
        use crate::domain::permission::Kind;
        let watch = monitor("m1", "echo READONLY");
        let no_such = |more: &str| {
            let text = format!(
                "<tool_use_error>Error: No such tool available: Monitor{more}</tool_use_error>"
            );
            Check::Refuse(ToolResult::not_run("m1", text), Report::Refused)
        };
        let has = |tools: Vec<ToolSpec>| tools.iter().any(|tool| tool.name == "Monitor");
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert!(deferred("Monitor"));
        assert!(!has(actions.offered()), "not before a search loads it");
        assert!(has(actions.listed()));
        assert!(actions.available("Monitor"));
        assert_eq!(actions.check(&watch), Check::Run(Grant::Workspace));
        actions.judged().discovery.loaded.insert("Monitor");
        assert!(has(actions.offered()));

        for (rule, more) in [
            (
                "Monitor",
                ". Monitor is disabled for this session, in subagents as well as here.",
            ),
            (
                "Bash",
                ". Monitor is not among the tools available here. Continue with the tools you \
                 have.",
            ),
        ] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let rule = Rule::parse(rule).unwrap();
            actions.judged().policy.add(Kind::Deny, rule, Source::Local);
            assert!(!has(actions.listed()));
            assert!(!actions.available("Monitor"));
            assert_eq!(actions.check(&watch), no_such(more));
        }

        let mut memory = Memory::default();
        let mut child = Actions::new(Policy::default(), places(), &mut memory);
        child.judged().agents = agent::Scope::Child(vec!["Bash", "TaskStop"]);
        assert!(!has(child.listed()));
        assert_eq!(child.check(&watch), no_such(""));
        child.judged().agents = agent::Scope::Child(vec!["Bash", "Monitor"]);
        assert!(!actions_offer_monitor(&child));
    }

    /// The interactive shell's main conversation has Monitor as print mode's has it (ADR 0092;
    /// fixtures/background/bg-monitor-tty-120x40.json: the queue's first call loads it):
    /// deferred, decided as its command, and once loaded offered with the shell's schema. A deny
    /// rule for the whole Bash tool takes it away with print mode's text, and a sub-agent of the
    /// shell has none.
    #[test]
    fn monitor_is_a_deferred_tool_of_the_shells_main_conversation() {
        use crate::domain::permission::Kind;
        let watch = monitor("m1", "echo READONLY");
        let shell = |memory| {
            Actions::new(Policy::default(), places(), memory)
                .for_client(ClientCapabilities::all(), Entrypoint::Shell)
        };
        let offered = |actions: &Actions<&mut Memory>| {
            (actions.offered().into_iter()).find(|tool| tool.name == "Monitor")
        };
        let mut memory = Memory::default();
        let mut actions = shell(&mut memory);
        assert_eq!(offered(&actions), None, "not before a search loads it");
        assert!(actions.available("Monitor"));
        assert_eq!(actions.check(&watch), Check::Run(Grant::Workspace));
        actions.judged().discovery.loaded.insert("Monitor");
        assert_eq!(offered(&actions), Some(monitor::SHELL));

        let mut memory = Memory::default();
        let mut denied = shell(&mut memory);
        let rule = Rule::parse("Bash").unwrap();
        denied.judged().policy.add(Kind::Deny, rule, Source::Local);
        assert!(!denied.available("Monitor"));
        let text = "<tool_use_error>Error: No such tool available: Monitor. Monitor is not among \
                    the tools available here. Continue with the tools you have.</tool_use_error>";
        assert_eq!(
            denied.check(&watch),
            Check::Refuse(ToolResult::not_run("m1", text), Report::Refused)
        );

        let mut memory = Memory::default();
        let mut child = shell(&mut memory);
        child.judged().agents = agent::Scope::Child(vec!["Bash", "TaskStop"]);
        let text = "<tool_use_error>Error: No such tool available: Monitor</tool_use_error>";
        assert_eq!(
            child.check(&watch),
            Check::Refuse(ToolResult::not_run("m1", text), Report::Refused)
        );
        assert!(!actions_offer_monitor(&child));
    }

    fn actions_offer_monitor(actions: &Actions<&mut Memory>) -> bool {
        let judged = actions.judged();
        (judged.offered(true).iter()).any(|tool| tool.name == "Monitor")
            || judged
                .listed(true)
                .iter()
                .any(|tool| tool.name == "Monitor")
    }

    /// Monitor's input is checked before its permission decision, each fault with the
    /// comparator's text in the error wrapper, and a refused input is no denial.
    #[test]
    fn monitor_refuses_an_input_its_schema_refuses_before_any_decision() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_mode(Mode::DontAsk);
        let refused = |text: &str| {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
            Check::Refuse(ToolResult::not_run("m1", text), Report::Refused)
        };
        for (input, text) in [
            (
                r#"{"command":"touch made.txt"}"#,
                "InputValidationError: Monitor failed due to the following issue:\nThe required \
                 parameter `description` is missing",
            ),
            (
                r#"{"description":"m","command":"touch made.txt","ws":{"url":"ws://127.0.0.1:1"}}"#,
                "InputValidationError: [\n  {\n    \"code\": \"custom\",\n    \"path\": [],\n    \
                 \"message\": \"exactly one of command or ws\"\n  }\n]",
            ),
            (
                r#"{"description":"m","command":"touch a\u0007b"}"#,
                BASH_CONTROL_ERROR,
            ),
            (
                r#"{"description":"m","ws":{"url":"ws://127.0.0.1:1"}}"#,
                "Monitor cannot watch a WebSocket in this build. Give a command instead.",
            ),
            (
                r#"{"description":"m","command":7}"#,
                "InputValidationError: Monitor failed due to missing or invalid input",
            ),
        ] {
            assert_eq!(
                actions.check(&call("m1", "Monitor", input)),
                refused(text),
                "{input}"
            );
        }
        // A long first sleep is no fault for a monitor, as it is for a foreground command, and
        // a member the schema does not name is left alone.
        actions.set_mode(Mode::BypassPermissions);
        let sleep = r#"{"description":"m","command":"sleep 60","extra":1}"#;
        let sleep = call("m1", "Monitor", sleep);
        assert_eq!(actions.check(&sleep), Check::Run(Grant::Mode));
        assert!(actions.effects.running.is_empty());
    }

    /// Monitor's permission decision (evidence 7076caf7-8c7c-4ce1-99ef-7b361ea82479 and the
    /// measurement beside it): an ask rule for the whole Monitor tool or the whole Bash tool asks
    /// first; otherwise the decision is Bash's for the command, made with the allow rules for the
    /// whole Monitor tool in the place of those for the whole Bash tool. Where nobody can be
    /// asked, each question has the comparator's text.
    #[test]
    fn monitor_is_decided_as_its_command_with_its_own_rule_in_the_whole_bash_rules_place() {
        use crate::domain::permission::Kind::{self, Allow, Ask as Asks, Deny};
        const ASKED: &str = r#"bash -c "echo ASKED""#;
        const NOT_GRANTED: &str = ", but you haven't granted it yet.";
        fn check(rules: &[(Kind, &str)], mode: Mode, command: &str) -> (Check, Option<String>) {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            actions.set_mode(mode);
            for (kind, rule) in rules {
                let rule = Rule::parse(rule).unwrap();
                actions.judged().policy.add(*kind, rule, Source::Local);
            }
            let check = actions.check(&monitor("m1", command));
            let unanswered = match &check {
                Check::Ask(question) => Some(actions.monitor_unanswered(&question.ask)),
                _ => None,
            };
            assert!(actions.effects.running.is_empty(), "a check starts nothing");
            (check, unanswered)
        }
        let asked =
            |rules: &[(Kind, &str)], command: &str| match check(rules, Mode::Default, command) {
                (Check::Ask(question), Some(text)) => (question.ask, text),
                other => panic!("{rules:?} {command}: {other:?}"),
            };
        let runs = |rules: &[(Kind, &str)], mode, command: &str| match check(rules, mode, command) {
            (Check::Run(grant), _) => grant,
            other => panic!("{rules:?} {command}: {other:?}"),
        };
        let by_rule = Grant::Rule(Source::Local);
        assert_eq!(runs(&[(Allow, "Monitor")], Mode::Default, ASKED), by_rule);
        assert_eq!(
            runs(&[(Allow, "Monitor")], Mode::Default, "echo READONLY"),
            by_rule
        );
        assert_eq!(runs(&[], Mode::Default, "echo READONLY"), Grant::Workspace);
        assert_eq!(
            runs(&[(Allow, "Bash(bash -c *)")], Mode::Default, ASKED),
            Grant::Workspace
        );
        assert_eq!(
            runs(&[], Mode::AcceptEdits, "touch made.txt"),
            Grant::Workspace
        );
        assert_eq!(runs(&[], Mode::BypassPermissions, ASKED), Grant::Mode);
        assert_eq!(
            runs(&[(Allow, "Monitor")], Mode::BypassPermissions, ASKED),
            Grant::Mode
        );
        assert_eq!(
            runs(&[(Allow, "Monitor")], Mode::Default, "touch made.txt"),
            by_rule
        );

        // An allow rule for the whole Bash tool does not let a monitor run.
        for rules in [&[(Allow, "Bash")][..], &[]] {
            let (ask, text) = asked(rules, ASKED);
            assert!(matches!(ask, Ask::Command(_)), "{ask:?}");
            assert_eq!(text, "This command requires approval");
        }
        let (ask, text) = asked(&[(Asks, "Bash(echo *)"), (Allow, "Monitor")], "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            format!("Ryuzi requested permissions to use Bash{NOT_GRANTED}")
        );
        let (ask, text) = asked(&[(Asks, "Bash"), (Allow, "Monitor")], "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            "Monitor runs code as Bash does, and a rule asks before Bash runs."
        );
        // A pattern that covers a tool's name is a rule for the whole tool (measurement
        // server-rules, case p-settings-ask).
        let (ask, text) = asked(&[(Asks, "Ba*"), (Allow, "Monitor")], "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            "Monitor runs code as Bash does, and a rule asks before Bash runs."
        );
        let (ask, text) = asked(&[(Asks, "Mon*"), (Allow, "Bash")], "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            format!("Ryuzi requested permissions to use Monitor{NOT_GRANTED}")
        );
        for rules in [
            &[(Asks, "Monitor"), (Allow, "Bash")][..],
            &[(Asks, "Bash"), (Asks, "Monitor"), (Allow, "Monitor")],
        ] {
            let (ask, text) = asked(rules, "echo X");
            assert_eq!(ask, Ask::Rule);
            assert_eq!(
                text,
                format!("Ryuzi requested permissions to use Monitor{NOT_GRANTED}")
            );
        }
        // A command asked about for a path gets the text the Bash tool gives for that path.
        let (ask, text) = asked(&[], "touch made.txt");
        assert_eq!(text, unanswered_text("Bash", &ask));
        assert!(
            text.starts_with(&format!(
                "touch in '{}' needs approval.",
                fixture_path!("ws", "made.txt")
            )),
            "{text}"
        );

        let (denied, _) = check(
            &[(Deny, "Bash(bash -c *)"), (Allow, "Monitor")],
            Mode::Default,
            ASKED,
        );
        let text = format!("Permission to use Bash with command {ASKED} has been denied.");
        assert_eq!(
            denied,
            Check::Refuse(ToolResult::not_run("m1", text), Report::Denied)
        );
        // A rule that asks before the whole Bash tool runs hides no deny rule that matches the
        // command, in no mode (chunk-pttehbb1.js, `He`: `h.behavior==="deny"` is returned).
        for (rules, mode) in [
            (
                &[(Asks, "Bash"), (Deny, "Bash(bash -c *)")][..],
                Mode::Default,
            ),
            (&[(Asks, "Bash"), (Deny, "Bash(bash -c *)")], Mode::DontAsk),
            (
                &[
                    (Asks, "Bash"),
                    (Deny, "Bash(bash -c *)"),
                    (Allow, "Monitor"),
                ],
                Mode::Default,
            ),
        ] {
            let (denied, _) = check(rules, mode, ASKED);
            let text = format!("Permission to use Bash with command {ASKED} has been denied.");
            assert_eq!(
                denied,
                Check::Refuse(ToolResult::not_run("m1", text), Report::Denied),
                "{rules:?} {mode:?}"
            );
        }
        // It asks in the decision's place about a command no rule matches, which Bash's
        // decision passes on without a question of its own (`behavior:"passthrough"`), and
        // about one the decision lets run.
        for rules in [
            &[(Asks, "Bash")][..],
            &[(Asks, "Bash"), (Allow, "Bash")],
            &[(Asks, "Bash"), (Allow, "Bash(bash -c *)")],
            &[(Asks, "Bash"), (Allow, "Monitor")],
        ] {
            let (ask, text) = asked(rules, ASKED);
            assert_eq!(ask, Ask::Rule, "{rules:?}");
            assert_eq!(
                text, "Monitor runs code as Bash does, and a rule asks before Bash runs.",
                "{rules:?}"
            );
        }
        // A question that a rule with content or a path puts stays that question.
        let both = [(Asks, "Bash"), (Asks, "Bash(echo *)"), (Allow, "Monitor")];
        let (ask, text) = asked(&both, "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            format!("Ryuzi requested permissions to use Bash{NOT_GRANTED}")
        );
        let (ask, text) = asked(&[(Asks, "Bash")], "touch made.txt");
        assert_eq!(text, unanswered_text("Bash", &ask));
        assert!(
            text.starts_with(&format!(
                "touch in '{}' needs approval.",
                fixture_path!("ws", "made.txt")
            )),
            "{text}"
        );
        for rules in [&[][..], &[(Asks, "Bash")], &[(Asks, "Monitor")]] {
            let (denied, _) = check(rules, Mode::DontAsk, ASKED);
            let text = denial_text("Monitor", &Denial::DontAsk);
            assert!(text.starts_with("Permission to use Monitor has been denied because"));
            assert_eq!(
                denied,
                Check::ModeDenied(ToolResult::not_run("m1", text)),
                "{rules:?}"
            );
        }
    }

    /// The lines that waited when a monitor's command ended go into its last notification and
    /// are no event of their own; the notification's status and summary follow the exit code
    /// and whether the command wrote anything, the summary written with entities in the notice
    /// and as it is in the records.
    #[test]
    fn a_monitors_end_carries_the_lines_that_waited_and_says_how_it_ended() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let ended =
            |actions: &mut Actions<&mut Memory>, description: &str, lines: &[(u64, &str)], code| {
                let watch = monitor_described("m1", description, "true");
                let task = start_monitor(actions, &watch, 5_000, 10_000.0);
                wrote(actions, &task, lines, Some(1_000));
                exited(actions, &task, code);
                let told = notifications(actions);
                assert!(!actions.running());
                told
            };
        let told = ended(&mut actions, "m", &[(900, "ASKED\n")], 0);
        let [last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert!(last.notice.ends_with(
            "<status>completed</status>\n<summary>Monitor \"m\" stream ended</summary>\n\
             <event>ASKED</event>\n</task-notification>"
        ));

        let told = ended(
            &mut actions,
            "a<b",
            &[(0, "F<1>\n"), (950, "last & least")],
            3,
        );
        let [event, last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert!(event.notice.ends_with(
            "<summary>Monitor event: \"a&lt;b\"</summary>\n<event>F&lt;1&gt;</event>\n\
             </task-notification>"
        ));
        assert!(last.notice.ends_with(
            "<status>failed</status>\n<summary>Monitor \"a&lt;b\" script failed (exit 3)\
             </summary>\n<event>last &amp; least</event>\n</task-notification>"
        ));
        assert_eq!(last.summary, "Monitor \"a<b\" script failed (exit 3)");
        assert_eq!(last.code, 3);

        let told = ended(&mut actions, "m", &[], 0);
        let [last] = told.as_slice() else {
            panic!("{told:?}");
        };
        let summary = "Monitor \"m\" ended without producing output (exit 0)";
        assert_eq!(last.summary, summary);
        assert!(last.notice.ends_with(&format!(
            "<summary>{summary}</summary>\n</task-notification>"
        )));
    }

    /// At its timeout a monitor sends the lines that wait and one notice, and is stopped through
    /// the shell's own stop, as a TaskStop call stops a command: nothing follows, and it is no
    /// longer held as running.
    #[test]
    fn a_monitor_is_stopped_at_its_timeout_with_one_notice() {
        let watch = monitor("m1", "echo EX_1; sleep 20");
        for (lines, expected) in [
            (
                &[(0, "EX_1\n"), (1_950, "EX_2\npart")][..],
                &[
                    "EX_1",
                    "EX_2",
                    "[Monitor expired after 2s with 2 events delivered. Re-arm it if you still \
                     need the watch.]",
                ][..],
            ),
            (
                &[],
                &[
                    "[Monitor expired after 2s with no events delivered. Re-arm it if you still \
                   need the watch \u{2014} and widen the filter if silence was unexpected.]",
                ],
            ),
        ] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let task = start_monitor(&mut actions, &watch, 2_500, 2_000.0);
            wrote(&mut actions, &task, lines, None);
            let told = notifications(&mut actions);
            let texts: Vec<String> = (expected.iter())
                .map(|text| bash::event_notice("b1", "Monitor event: \"m\"", text))
                .collect();
            assert_eq!(
                told.iter().map(|told| &told.notice).collect::<Vec<_>>(),
                texts.iter().collect::<Vec<_>>()
            );
            let [events @ .., last] = told.as_slice() else {
                panic!("{told:?}");
            };
            assert!(events.iter().all(|event| event.told == Told::Event));
            assert_eq!(last.told, Told::Expired);
            assert_eq!(last.summary, "m", "a stop's records give the description");
            assert!(last.ended.running.is_empty());
            assert_eq!(actions.effects.stops, ["b1"]);
            assert!(!actions.running());
            assert_eq!(actions.notification(), None);
        }
        // A command that ended before the stop reached it ends by itself.
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &watch, 2_500, 2_000.0);
        wrote(&mut actions, &task, &[(0, "EX_1\n")], Some(1_000));
        exited(&mut actions, &task, 0);
        let told = notifications(&mut actions);
        let kinds: Vec<Told> = told.iter().map(|told| told.told).collect();
        assert_eq!(kinds, [Told::Event, Told::Ended]);
    }

    /// An event taken up while a Turn runs is carried by the Turn's next request, and no end is
    /// told for it: the monitor still runs.
    #[test]
    fn a_monitors_event_within_a_turn_is_sent_with_the_next_request_and_tells_no_end() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(
            &mut actions,
            &monitor("m1", "echo M1; sleep 3"),
            1_000,
            10_000.0,
        );
        wrote(&mut actions, &task, &[(0, "M1\n")], None);
        assert_eq!(actions.ended_now(), []);
        let within = actions.ended_within_turn(&[]);
        let [event] = within.as_slice() else {
            panic!("{within:?}");
        };
        assert_eq!(event.told, Told::Event);
        assert!(event.notice.contains("<event>M1</event>"));
        assert!(actions.running());
        assert_eq!(actions.ended_within_turn(&[]), []);

        // Its stop at the timeout is told as an end, once.
        let held = actions.tasks.last_mut().unwrap();
        let sooner = monitor::Watch::new(held.shell.started, 500.0);
        held.watch = Some(Arc::new(Mutex::new(sooner)));
        let ended = actions.ended_now();
        assert_eq!(
            ended.iter().map(|ended| ended.told).collect::<Vec<_>>(),
            [Told::Expired]
        );
        assert_eq!(actions.ended_now(), []);
        assert_eq!(actions.ended_within_turn(&[]).len(), 1);
    }

    /// TaskStop ends a monitor as it ends a background command
    /// (fixtures/background/bk-stop-print.json), and nothing is sent for it afterwards; a
    /// sub-agent's call does not reach it.
    #[test]
    fn task_stop_ends_a_monitor_and_nothing_follows() {
        let command = "echo S1; sleep 60";
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &monitor("m1", command), 1_000, 10_000.0);
        let stop = task_stop(r#"{"task_id":"b1"}"#);
        actions.judged().agents = agent::Scope::Child(vec!["Bash", "TaskStop"]);
        assert_eq!(
            actions.check(&stop),
            refused_with("No task found with ID: b1")
        );
        actions.judged().agents = agent::Scope::Disabled;
        assert_eq!(actions.check(&stop), Check::Run(Grant::Mode));
        let (result, _, stopped) = actions.run_stop(&stop, Grant::Mode);
        assert_eq!(result.content, bash::stopped(&task, command));
        let stopped = stopped.unwrap();
        assert_eq!(
            (stopped.call.as_str(), stopped.shell.description.as_str()),
            ("m1", "m")
        );
        assert_eq!(actions.effects.stops, ["b1"]);
        assert!(!actions.running());
        assert_eq!(actions.notification(), None);
    }

    /// The notice of the event `text` of the monitor `b1`, described as `m`.
    fn monitor_event(text: &str) -> String {
        bash::event_notice("b1", "Monitor event: \"m\"", text)
    }

    /// A monitor whose command writes a line every 300 ms uses its budget up: the next event it
    /// may send comes after the notice of those left out, and once events have been left out
    /// for more than 30 s it is stopped as at its timeout, with the notice of that as its last
    /// event. A command that ended by itself before that stop reached it ends as any other,
    /// without the lines left out.
    #[test]
    fn a_monitor_that_prints_too_fast_tells_what_it_left_out_and_is_stopped() {
        let lines: Vec<(u64, String)> = (0..120).map(|n| (n * 300, format!("L{n}\n"))).collect();
        let lines: Vec<(u64, &str)> = lines.iter().map(|(at, line)| (*at, &**line)).collect();
        let suppressed = |count: usize| {
            monitor_event(&format!(
                "[{count} events suppressed \u{2014} output rate too high. Consider using \
                 TaskStop to restart this monitor with a more selective filter.]"
            ))
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &monitor("m1", "yes"), 40_000, 600_000.0);
        wrote(&mut actions, &task, &lines, None);
        let told = notifications(&mut actions);
        let [events @ .., notice, event, last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert!(events.iter().all(|event| event.told == Told::Event));
        assert_eq!(events[10].notice, monitor_event("L10"));
        assert_eq!(events[11].notice, suppressed(2));
        assert_eq!(events[12].notice, monitor_event("L13"));
        assert_eq!(
            (notice.told, notice.notice.as_str()),
            (Told::Event, suppressed(5).as_str())
        );
        assert_eq!(event.notice, monitor_event("L106"));
        assert_eq!(last.told, Told::Expired);
        assert_eq!(
            last.notice,
            monitor_event(
                "[Monitor stopped \u{2014} too much output (6 events suppressed over 30s). \
                 Restart with a more selective source.]"
            )
        );
        assert_eq!(last.summary, "m");
        assert!(last.ended.running.is_empty());
        assert_eq!(actions.effects.stops, ["b1"]);
        assert!(!actions.running());
        assert_eq!(actions.notification(), None);

        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &monitor("m1", "yes"), 40_000, 600_000.0);
        wrote(&mut actions, &task, &lines, Some(36_000));
        exited(&mut actions, &task, 0);
        let told = notifications(&mut actions);
        let [events @ .., event, last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert!(events.iter().all(|event| event.told == Told::Event));
        assert_eq!(event.notice, monitor_event("L106"));
        assert_eq!(last.told, Told::Ended);
        assert!(last.notice.ends_with(
            "<status>completed</status>\n<summary>Monitor \"m\" stream ended</summary>\n\
             </task-notification>"
        ));
        assert!(actions.effects.stops.contains(&"b1".to_owned()));
        assert!(!actions.running());
    }

    /// Several monitors run at once: the one whose timeout is reached is stopped and no longer
    /// held, in the middle of the look at all of them, and the other goes on to its own end.
    #[test]
    fn one_of_two_monitors_expires_and_the_other_goes_on() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let short = monitor("m1", "echo A; sleep 20");
        let long = monitor_described("m2", "n", "echo B; sleep 20");
        let first = start_monitor(&mut actions, &short, 5_000, 2_000.0);
        let second = start_monitor(&mut actions, &long, 5_000, 10_000.0);
        assert_eq!((first.as_str(), second.as_str()), ("b1", "b2"));
        wrote(&mut actions, &second, &[(0, "B\n")], None);
        wrote(&mut actions, &first, &[(0, "A\n")], None);
        let told = notifications(&mut actions);
        let seen: Vec<(&str, Told)> = told
            .iter()
            .map(|told| (told.ended.task.id.as_str(), told.told))
            .collect();
        assert_eq!(
            seen,
            [
                ("b1", Told::Event),
                ("b1", Told::Expired),
                ("b2", Told::Event)
            ]
        );
        assert_eq!(told[0].notice, monitor_event("A"));
        assert_eq!(
            told[1].notice,
            monitor_event(
                "[Monitor expired after 2s with 1 event delivered. Re-arm it if you still need \
                 the watch.]"
            )
        );
        let left: Vec<&str> = (told[1].ended.running.iter())
            .map(|shell| shell.id.as_str())
            .collect();
        assert_eq!(left, ["b2"]);
        assert_eq!(
            told[2].notice,
            bash::event_notice("b2", "Monitor event: \"n\"", "B")
        );
        assert_eq!(actions.effects.stops, ["b1"]);
        assert!(actions.running());

        wrote(&mut actions, &second, &[(3_000, "C\n")], Some(3_100));
        exited(&mut actions, &second, 0);
        let told = notifications(&mut actions);
        let [last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(
            (last.told, last.ended.task.id.as_str()),
            (Told::Ended, "b2")
        );
        assert!(last.notice.ends_with(
            "<summary>Monitor \"n\" stream ended</summary>\n<event>C</event>\n\
             </task-notification>"
        ));
        assert_eq!(actions.effects.stops, ["b1"]);
        assert!(!actions.running());
    }

    /// What a monitor's command wrote after the timeout is told nowhere, however late the
    /// Actions look: not with the expiry of a command that still runs, and not with the end of
    /// one that ended by itself before the stop reached it.
    #[test]
    fn a_monitor_tells_nothing_its_command_wrote_after_the_timeout() {
        let lines = [(0, "EX_1\n"), (4_000, "LATE\n")];
        let watch = monitor("m1", "echo EX_1; sleep 4; echo LATE");
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &watch, 8_000, 2_000.0);
        wrote(&mut actions, &task, &lines, None);
        let told = notifications(&mut actions);
        let notices: Vec<&str> = told.iter().map(|told| told.notice.as_str()).collect();
        let expiry = monitor_event(
            "[Monitor expired after 2s with 1 event delivered. Re-arm it if you still need the \
             watch.]",
        );
        assert_eq!(notices, [monitor_event("EX_1").as_str(), expiry.as_str()]);
        assert_eq!(told[1].told, Told::Expired);

        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &watch, 8_000, 2_000.0);
        wrote(&mut actions, &task, &lines, Some(4_000));
        exited(&mut actions, &task, 0);
        let told = notifications(&mut actions);
        let [event, last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(event.notice, monitor_event("EX_1"));
        assert_eq!(last.told, Told::Ended);
        assert!(last
            .notice
            .ends_with("<summary>Monitor \"m\" stream ended</summary>\n</task-notification>"));
        assert!(!told.iter().any(|told| told.notice.contains("LATE")));
    }

    /// Without a shell Monitor is offered nowhere: no list has it, the deferred tools that the
    /// first request announces and that ToolSearch searches are without it, so that a search
    /// neither finds nor loads it, and a call is answered as one for a tool that is disabled.
    #[test]
    fn monitor_is_not_offered_or_found_without_a_shell() {
        let named = |tools: Vec<ToolSpec>| tools.iter().any(|tool| tool.name == "Monitor");
        for no_shell in [false, true] {
            let mut memory = Memory {
                no_shell,
                ..Memory::default()
            };
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            assert_eq!(named(actions.listed()), !no_shell);
            assert_eq!(actions.available("Monitor"), !no_shell);
            let judged = actions.judged();
            let pool = judged.pool();
            assert!(pool.iter().any(|tool| tool.name == "TaskStop"));
            assert_eq!(named(pool), !no_shell);
            let announced = judged.announcement().unwrap();
            assert_eq!(
                announced.lines().any(|line| line == "Monitor"),
                !no_shell,
                "{announced}"
            );
            let found = judged
                .search(&search_call("select:Monitor"), !no_shell, "")
                .unwrap();
            assert_eq!(found.names.contains(&"Monitor"), !no_shell);
            if no_shell {
                assert_eq!(found.text, "No matching deferred tools found");
            }
            drop(judged);
            if no_shell {
                let text = "<tool_use_error>Error: No such tool available: Monitor. Monitor is \
                            disabled for this session, in subagents as well as here.\
                            </tool_use_error>";
                assert_eq!(
                    actions.check(&monitor("m1", "echo READONLY")),
                    Check::Refuse(ToolResult::not_run("m1", text), Report::Refused)
                );
            }
        }
    }

    /// Starts `count` background commands in `actions`, the `n`th described as `Task {n}`.
    fn start_background(actions: &mut Actions<&mut Memory>, count: usize) {
        for n in 1..=count {
            let input = format!(
                r#"{{"command":"sleep {n}","description":"Task {n}","run_in_background":true}}"#
            );
            let start = call(&format!("start{n}"), "Bash", &input);
            let (result, _) = actions.run(&start, Grant::Mode, &Cancel::default());
            assert!(result.content.starts_with("Command running in background"));
        }
    }

    #[test]
    fn a_sub_agents_background_commands_stop_without_stopping_main_commands() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        actions.set_shell_mode(Mode::AcceptEdits);
        start_background(&mut actions, 1);
        let bash = |id| {
            Content::ToolUse(call(
                id,
                "Bash",
                r#"{"command":"sleep 5","description":"Child","run_in_background":true}"#,
            ))
        };
        let mut replies = [
            reply(vec![bash("child1"), bash("child2")], "tool_use"),
            reply(vec![Content::Text("Started.".into())], "end_turn"),
        ]
        .into_iter();
        agent::run(
            &mut actions,
            &call(
                "agent",
                "Agent",
                r#"{"description":"Start","prompt":"Start","run_in_background":false}"#,
            ),
            Grant::Mode,
            &mut |_| Ok(replies.next().unwrap()),
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert_eq!(actions.effects.stops, ["b2", "b3"]);
        assert_eq!(actions.effects.running, ["b1"]);
        assert_eq!(
            actions.shells().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["b1"]
        );
        exited(&mut actions, "b2", 1);
        exited(&mut actions, "b3", 1);
        exited(&mut actions, "b1", 0);
        let ends = notifications(&mut actions);
        assert_eq!(ends.len(), 1);
        assert_eq!(ends[0].ended.task.id, "b1");
    }

    /// A background command stopped at print mode's background limit is told as killed, with a
    /// note after its summary on whether to start it again and to report the stop (the
    /// comparator's timeout-stream-json recording, the third request; the note in Ryuzi's own
    /// words, ADR 0025).
    #[test]
    fn a_background_deadline_is_told_with_a_note() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        start_background(&mut actions, 1);
        exited(&mut actions, "b1", bash::BACKGROUND_TIMEOUT);
        let told = notifications(&mut actions);
        let [ended] = told.as_slice() else {
            panic!("{told:?}");
        };
        let summary =
            "Background command \"Task 1\" was stopped after reaching its background time limit";
        let note = "<note>If the work still needs this command, run it in the background again \
                    with a longer timeout; if it already had the longest timeout allowed, do not \
                    run it again. Either way, say that it was stopped.</note>";
        assert_eq!(
            ended.notice,
            bash::notice(
                bash::NOTICE,
                "b1",
                "start1",
                Path::new(r"D:\t\b1.output"),
                "killed",
                summary,
                &[note.to_owned()],
            )
        );
        assert_eq!((ended.summary.as_str(), ended.code), (summary, -1));
    }

    fn task_stop(input: &str) -> ToolUse {
        call("stop", "TaskStop", input)
    }

    fn refused_with(text: &str) -> Check {
        Check::Refuse(
            ToolResult::not_run("stop", format!("<tool_use_error>{text}</tool_use_error>")),
            Report::Refused,
        )
    }

    /// TaskStop reaches only a command this Session's main conversation started and still holds,
    /// by the ID its Bash result gave, under task_id or the deprecated shell_id
    /// (fixtures/background/bk-stop-print.json, bk-stop-shellid-print.json), and ends it through
    /// the shell's own stop. An invented ID, another Session's task, a sub-agent's task, a call
    /// from a sub-agent and a task stopped already ask for no stop at all
    /// (fixtures/background/bg-unknown-stop-print.json).
    #[test]
    fn task_stop_reaches_only_the_sessions_own_held_commands() {
        let mut other = Memory::default();
        let mut second = Actions::new(Policy::default(), places(), &mut other);
        start_background(&mut second, 2);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        start_background(&mut actions, 1);
        for id in ["b2", "bunknown1", "B1", " b1"] {
            let stop = task_stop(&format!(r#"{{"task_id":"{id}"}}"#));
            let not_found = format!("No task found with ID: {id}");
            assert_eq!(actions.check(&stop), refused_with(&not_found), "{id}");
            let (result, report, stopped) = actions.run_stop(&stop, Grant::Mode);
            assert_eq!(
                result.content,
                format!("<tool_use_error>{not_found}</tool_use_error>")
            );
            assert_eq!((report, stopped.is_none()), (Report::Refused, true));
        }
        assert!(actions.effects.stops.is_empty(), "nothing was stopped");
        assert_eq!(second.effects.running, ["b1", "b2"]);
        assert!(second.effects.stops.is_empty());

        // A sub-agent's command, and any call from a sub-agent, reach nothing.
        actions.judged().agents = agent::Scope::Child(vec!["Bash", "TaskStop"]);
        actions.agent_owner = Some(agent::Owner {
            id: "child".into(),
            foreground: true,
            depth: 1,
        });
        start_background(&mut actions, 1);
        let from_agent = task_stop(r#"{"task_id":"b1"}"#);
        assert_eq!(
            actions.check(&from_agent),
            refused_with("No task found with ID: b1")
        );
        actions.judged().agents = agent::Scope::Disabled;
        actions.agent_owner = None;
        let agents = task_stop(r#"{"task_id":"b2"}"#);
        assert_eq!(
            actions.check(&agents),
            refused_with("No task found with ID: b2")
        );
        assert!(actions.effects.stops.is_empty());

        for (input, id) in [
            (r#"{"task_id":"b1"}"#, "b1"),
            (r#"{"shell_id":"b2"}"#, "b2"),
        ] {
            let stop = task_stop(input);
            if id == "b2" {
                // Held as the main conversation's now, to show the deprecated spelling.
                actions.tasks.iter_mut().for_each(|task| task.owner = None);
            }
            assert_eq!(actions.check(&stop), Check::Run(Grant::Mode), "{input}");
            let (result, report, stopped) = actions.run_stop(&stop, Grant::Mode);
            assert_eq!(result.content, bash::stopped(id, "sleep 1"));
            assert_eq!(result.outcome, Outcome::Ran(None), "no is_error member");
            assert!(matches!(report, Report::Ran { shell: None, .. }));
            let stopped = stopped.unwrap();
            assert_eq!(stopped.task.id, id);
            assert_eq!(
                stopped.task.file,
                PathBuf::from(format!(r"D:\t\{id}.output"))
            );
            assert_eq!(stopped.call, "start1");
            assert_eq!(stopped.shell.description, "Task 1");
            assert_eq!(
                stopped
                    .running
                    .iter()
                    .map(|s| s.id.as_str())
                    .collect::<Vec<_>>(),
                match id {
                    "b1" => vec!["b2"],
                    _ => vec![],
                }
            );
        }
        assert_eq!(actions.effects.stops, ["b1", "b2"]);
        assert!(!actions.running());
        // A stopped command sends no notification, and a second stop finds no task.
        assert_eq!(actions.notification(), None);
        let again = task_stop(r#"{"task_id":"b1"}"#);
        assert_eq!(
            actions.check(&again),
            refused_with("No task found with ID: b1")
        );
        assert_eq!(actions.effects.stops, ["b1", "b2"]);
    }

    /// TaskStop's input checks come before its permission decision: an empty input is refused
    /// as missing task_id (fixtures/background/background-task-stop-print.json, bs-stop-empty),
    /// an input its schema refuses as invalid. It runs without a question unless an ask rule
    /// names it; dontAsk then denies it, and a deny rule takes it out of the tools offered.
    #[test]
    fn task_stop_checks_its_input_then_follows_the_rules_that_name_it() {
        use crate::domain::permission::Kind;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        start_background(&mut actions, 1);
        for input in ["{}", r#"{"task_id":""}"#] {
            assert_eq!(
                actions.check(&task_stop(input)),
                refused_with("Missing required parameter: task_id"),
                "{input}"
            );
        }
        let invalid = "InputValidationError: TaskStop failed due to missing or invalid input";
        for input in [
            r#"{"task_id":1}"#,
            r#"{"task_id":"b1","pid":4}"#,
            r#"{"shell_id":null}"#,
        ] {
            assert_eq!(
                actions.check(&task_stop(input)),
                refused_with(invalid),
                "{input}"
            );
        }
        let stop = task_stop(r#"{"task_id":"b1"}"#);
        actions
            .judged()
            .policy
            .add(Kind::Ask, Rule::parse("TaskStop").unwrap(), Source::Local);
        assert!(matches!(
            actions.check(&stop),
            Check::Ask(Question { ask: Ask::Rule, .. })
        ));
        actions.set_mode(Mode::DontAsk);
        assert!(matches!(actions.check(&stop), Check::ModeDenied(_)));
        actions
            .judged()
            .policy
            .add(Kind::Deny, Rule::parse("TaskStop").unwrap(), Source::Local);
        assert!(!actions.offered().iter().any(|tool| tool.name == "TaskStop"));
        assert!(matches!(
            actions.check(&stop),
            Check::Refuse(result, Report::Refused) if result.content.contains("No such tool available: TaskStop")
        ));
        assert!(actions.effects.stops.is_empty());
        assert!(actions.running());
    }

    /// A Turn's TaskStop calls: the stop is reported before the call's answer, the journal keeps
    /// the stopped command's object or the error's text (fixtures/background/bk-stop-print.json,
    /// bg-unknown-stop-print.json and background-task-stop-print.json, the journals), and the
    /// stopped command's end is sent in no later request.
    #[test]
    fn a_turns_task_stop_reports_the_stop_before_its_answer_and_journals_it() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let start = call(
            "t1",
            "Bash",
            r#"{"command":"for i in 1 2 3; do sleep 1; done","description":"BK_TICKS",
                "run_in_background":true}"#,
        );
        let calls = [
            start,
            task_stop("{}"),
            task_stop(r#"{"task_id":"bgunknown01"}"#),
            task_stop(r#"{"task_id":"b1"}"#),
        ];
        let mut replies = calls
            .iter()
            .map(|call| reply(vec![Content::ToolUse(call.clone())], "tool_use"))
            .chain([reply(vec![Content::Text("Stopped.".into())], "end_turn")])
            .collect::<std::collections::VecDeque<_>>();
        let mut sent = Vec::new();
        let mut steps = Vec::new();
        let mut journal = Vec::new();
        run_with_hooks(
            &mut actions,
            &[Message::User("Start it and stop it.".into())],
            &mut |request| {
                if let TurnRequest::Conversation(messages, ..) = request {
                    sent.push(messages.to_vec());
                }
                Ok(replies.pop_front().unwrap())
            },
            &mut |_, _| panic!("nothing is asked"),
            &mut |step, _| {
                steps.push(match step {
                    Step::Stopped(stopped) => format!("stopped {}", stopped.task.id),
                    Step::Answered(call, ..) => format!("answered {}", call.id),
                    _ => return,
                })
            },
            &Cancel::default(),
            &mut |_, detail| {
                if let Some(RecordDetail::Tool(super::super::session::ToolRecord::Stop(used))) =
                    detail
                {
                    journal.push(used);
                }
                Ok(())
            },
            &mut |_, _, _| None,
            &mut 0,
        )
        .unwrap();
        assert_eq!(
            steps,
            [
                "answered t1",
                "answered stop",
                "answered stop",
                "stopped b1",
                "answered stop"
            ]
        );
        let command = "for i in 1 2 3; do sleep 1; done";
        assert_eq!(
            journal,
            [
                serde_json::json!("Error: Missing required parameter: task_id"),
                serde_json::json!("Error: No task found with ID: bgunknown01"),
                serde_json::json!({"message":format!("Successfully stopped task: b1 ({command})"),
                    "task_id":"b1","task_type":"local_bash","command":command}),
            ]
        );
        assert_eq!(actions.effects.stops, ["b1"]);
        assert_eq!(sent.len(), 5);
        let last = sent.last().unwrap();
        assert!(matches!(last.last(), Some(Message::UserBlocks(_))));
        assert!(!format!("{last:?}").contains("task-notification"));
        assert!(!actions.running());
    }

    /// A TaskStop for a command that has ended, its end not yet taken up by the Turn, finds no
    /// task before its permission decision: under an ask rule naming TaskStop it gets the error
    /// that no task has its ID, with no question and no denial
    /// (fixtures/background/bk-stop-ended-print.json), and the command's notification still comes
    /// with the Turn's next request, after the round's results.
    #[test]
    fn a_task_stop_for_an_ended_command_finds_no_task_and_its_notification_still_comes() {
        use crate::domain::permission::Kind;
        let launch = Launch {
            allow: vec![Rule::parse("Bash").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        actions
            .judged()
            .policy
            .add(Kind::Ask, Rule::parse("TaskStop").unwrap(), Source::Local);
        let start = call(
            "t1",
            "Bash",
            r#"{"command":"sleep 1","description":"BK_QUICK","run_in_background":true}"#,
        );
        // The background command ends while this one runs (Memory::bash), in the stop's round.
        let quick = call("t2", "Bash", r#"{"command":"true"}"#);
        let mut replies = [
            reply(vec![Content::ToolUse(start)], "tool_use"),
            reply(
                vec![
                    Content::ToolUse(quick),
                    Content::ToolUse(task_stop(r#"{"task_id":"b1"}"#)),
                ],
                "tool_use",
            ),
            reply(vec![Content::Text("Done.".into())], "end_turn"),
        ]
        .into_iter()
        .collect::<std::collections::VecDeque<_>>();
        let mut sent = Vec::new();
        let turn = run_with_hooks(
            &mut actions,
            &[Message::User("Start it, then stop it.".into())],
            &mut |request| {
                if let TurnRequest::Conversation(messages, ..) = request {
                    sent.push(messages.to_vec());
                }
                Ok(replies.pop_front().unwrap())
            },
            &mut |_, _| panic!("nothing is asked"),
            &mut |_, _| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| None,
            &mut 0,
        )
        .unwrap();
        assert!(turn.denials.is_empty());
        assert!(actions.effects.stops.is_empty());
        assert_eq!(sent.len(), 3);
        let last = sent.last().unwrap();
        let [.., Message::UserBlocks(results), Message::System(notice)] = last.as_slice() else {
            panic!("the round's results, then the notification: {last:?}");
        };
        assert_eq!(
            results.last(),
            Some(&Content::ToolResult(ToolResult::not_run(
                "stop",
                "<tool_use_error>No task found with ID: b1</tool_use_error>"
            )))
        );
        assert!(notice.contains("<task-id>b1</task-id>\n<tool-use-id>t1</tool-use-id>"));
        assert!(notice.contains("Background command \"BK_QUICK\" completed (exit code 0)"));
        assert!(!actions.running());
        assert_eq!(actions.notification(), None);
    }

    /// A background command that ends after the last event of the reply that holds a TaskStop
    /// call for it, before the call's check, whose lookup takes its end up: the end is told once,
    /// before the call's answer, as the recording's task records all precede the TaskStop user
    /// record (fixtures/background/bk-stop-ended-print.json,
    /// stdout.taskRecordsRelativeToTaskStopUser), also when a later call of the batch is refused
    /// by the user and the Turn stops there; otherwise its notice still comes with the next
    /// request.
    #[test]
    fn an_end_a_task_stops_lookup_takes_up_is_told_once_before_its_answer() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash(sleep 1)").unwrap()],
            ..Launch::default()
        };
        for stops in [false, true] {
            let release = std::rc::Rc::new(std::cell::Cell::new(false));
            let mut memory = Memory {
                release: Some(release.clone()),
                ..Memory::default()
            };
            let mut actions = answering(Policy::new(&launch, &[], true), &mut memory);
            let start = call(
                "t1",
                "Bash",
                r#"{"command":"sleep 1","description":"BK_QUICK","run_in_background":true}"#,
            );
            let mut batch = vec![Content::ToolUse(task_stop(r#"{"task_id":"b1"}"#))];
            if stops {
                batch.push(Content::ToolUse(call(
                    "t3",
                    "Bash",
                    r#"{"command":"mkdir asked"}"#,
                )));
            }
            let mut replies = [
                reply(vec![Content::ToolUse(start)], "tool_use"),
                reply(batch, "tool_use"),
                reply(vec![Content::Text("Done.".into())], "end_turn"),
            ]
            .into_iter()
            .collect::<std::collections::VecDeque<_>>();
            let mut sent = Vec::new();
            let mut steps = Vec::new();
            let turn = run_with_hooks(
                &mut actions,
                &[Message::User("Start it, then stop it.".into())],
                &mut |request| {
                    if let TurnRequest::Conversation(messages, ..) = request {
                        sent.push(messages.to_vec());
                    }
                    let next = replies.pop_front().unwrap();
                    // The command ends once the TaskStop call's reply has come.
                    release.set(replies.len() == 1);
                    Ok(next)
                },
                &mut |_, _| Answer::No,
                &mut |step, _| {
                    steps.push(match step {
                        Step::Began(began) => format!("began {}", began.task.id),
                        Step::Ended(ended) => format!("ended {}", ended.ended.task.id),
                        Step::Answered(call, ..) => format!("answered {}", call.id),
                        _ => return,
                    })
                },
                &Cancel::default(),
                &mut |_, _| Ok(()),
                &mut |_, _, _| None,
                &mut 0,
            )
            .unwrap();
            let mut expected = vec!["began b1", "answered t1", "ended b1", "answered stop"];
            if stops {
                expected.push("answered t3");
            }
            assert_eq!(steps, expected, "stops: {stops}");
            assert!(actions.effects.stops.is_empty());
            assert_eq!(turn.stopped, stops);
            assert_eq!(sent.len(), if stops { 2 } else { 3 });
            if !stops {
                let last = sent.last().unwrap();
                let [.., Message::UserBlocks(_), Message::System(notice)] = last.as_slice() else {
                    panic!("the round's results, then the notification: {last:?}");
                };
                assert!(notice.contains("<task-id>b1</task-id>"));
                assert!(!actions.running());
            }
        }
    }

    /// In the interactive shell the end a TaskStop's lookup took up waits in the queue after the
    /// Turn: no command runs, a notification is still to come, and leaving the Session drops it,
    /// so that none is delivered into the next Session.
    #[test]
    fn leaving_the_session_drops_a_queued_notification() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let start = call(
            "t1",
            "Bash",
            r#"{"command":"sleep 1","description":"BK_QUICK","run_in_background":true}"#,
        );
        // The background command ends while this one runs (Memory::bash), in the stop's round.
        let quick = call("t2", "Bash", r#"{"command":"true"}"#);
        let mut replies = [
            reply(vec![Content::ToolUse(start)], "tool_use"),
            reply(
                vec![
                    Content::ToolUse(quick),
                    Content::ToolUse(task_stop(r#"{"task_id":"b1"}"#)),
                ],
                "tool_use",
            ),
            reply(vec![Content::Text("Done.".into())], "end_turn"),
        ]
        .into_iter()
        .collect::<std::collections::VecDeque<_>>();
        run_with_hooks(
            &mut actions,
            &[Message::User("Start it, then stop it.".into())],
            &mut |_| Ok(replies.pop_front().unwrap()),
            &mut |_, _| panic!("nothing is asked"),
            &mut |_, _| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| None,
            &mut 0,
        )
        .unwrap();
        assert!(actions.effects.stops.is_empty());
        assert_eq!(actions.shell_count(), 0);
        assert!(actions.running());
        actions.leave_session();
        assert!(!actions.running());
        assert_eq!(actions.notification(), None);
    }

    /// r-home-unset has a Windows profile but no explicit HOME for Bash.
    #[test]
    fn bash_shapes_home_unset() {
        let mut memory = Memory::default();
        let mut places = places();
        places.home = Some(PathBuf::from(r"D:\p"));
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let bash = call("t1", "Bash", r#"{"command":"echo $HOME"}"#);
        assert_eq!(actions.check(&bash), Check::Run(Grant::Workspace));
    }

    /// The Bash command refinement in chunk-apeq4vjx.js uses iH from chunk-aesextkh.js.
    #[test]
    fn bash_control_characters_are_refused_before_permission() {
        let mut memory = Memory::default();
        let launch = Launch {
            mode: Some(Mode::BypassPermissions),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let mut bash = call("t1", "Bash", r#"{"run_in_background":true}"#);
        for c in ['\t', '\n', ' ', '~', '\u{a0}', 'é'] {
            bash.input
                .insert("command".into(), Value::String(format!("echo {c}x")));
            assert_eq!(actions.check(&bash), Check::Run(Grant::Mode), "{c:?}");
        }
        for c in [
            '\0', '\x08', '\x0b', '\x0c', '\r', '\x1f', '\x7f', '\u{80}', '\u{9f}',
        ] {
            bash.input
                .insert("command".into(), Value::String(format!("echo {c}x")));
            let check = actions.check(&bash);
            assert!(
                matches!(&check, Check::Refuse(result, Report::Refused)
                    if result.content.contains("command contains control characters that would be hidden in the approval dialog")),
                "{c:?} {check:?}"
            );
        }
    }

    /// A Bash call that needs approval in print mode: denied with the needs-approval text, the
    /// next request carries the tool_use and its result, and the Turn's reply is the second's.
    #[test]
    #[cfg(windows)]
    fn a_call_that_needs_approval_is_denied_where_nobody_can_be_asked() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(bash.clone())], "tool_use"),
        ];
        let mut sent = Vec::new();
        let turn = run_turn(
            &mut actions,
            &[Message::User("Make it.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(turn.reply.text, "Done.");
        assert_eq!(turn.reply.requests, 2);
        assert_eq!(turn.reply.usage.input_tokens, 24);
        assert_eq!(turn.denials, std::slice::from_ref(&bash));
        let result = ToolResult::not_run(
            "t1",
            r"mkdir in 'D:\p\ws\marker' needs approval. The path is inside the working directories for this session ('D:\p\ws'), and Ryuzi asks before a shell command creates, changes or removes files there.",
        );
        assert_eq!(
            sent[1],
            [
                Message::User("Make it.".into()),
                Message::AssistantBlocks(vec![Content::ToolUse(bash)]),
                Message::UserBlocks(vec![Content::ToolResult(result)]),
            ]
        );
        assert!(memory.commands.is_empty());
    }

    /// A file command whose path lies outside the working directories is denied in print mode
    /// with the comparator's outside text (probe evidence e55720c8-0424-42ce-83e0-e30a2cce3910,
    /// q16), and its prompt offers the folder that holds the path
    /// (fixtures/authorization/grant-outside-and-repeat-120x40.json).
    #[test]
    #[cfg(windows)]
    fn a_path_outside_the_working_directories_gets_the_outside_text() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let rm = call("t1", "Bash", r#"{"command": "rm ../outside.txt"}"#);
        let Check::Ask(question) = actions.check(&rm) else {
            panic!("rm outside needs approval")
        };
        assert_eq!(question.offer, Offer::Directory(PathBuf::from(r"D:\p")));
        assert_eq!(
            unanswered_text("Bash", &question.ask),
            r"rm in 'D:\p\outside.txt' needs approval. The path is outside the working directories for this session ('D:\p\ws'). Allowing runs the command as written."
        );
        let two = Ask::ShellOutside {
            command: "mkdir".into(),
            path: PathBuf::from(r"D:\q\made"),
            shown: "/d/q/made".into(),
            working: vec![PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\ws\m")],
        };
        assert_eq!(
            unanswered_text("Bash", &two),
            r"mkdir in '/d/q/made' needs approval. The path is outside the working directories for this session ('D:\p\ws', 'D:\p\ws\m'). Allowing runs the command as written."
        );
        // fixtures/settings/add-dir-120x40-and-print.json, print-default-mode.
        let inside = Ask::ShellPath {
            command: "mkdir".into(),
            path: PathBuf::from(r"D:\p\extraA\c09-sub"),
            shown: "/d/p/extraA/c09-sub".into(),
            working: vec![PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\extraA")],
        };
        assert_eq!(
            unanswered_text("Bash", &inside),
            r"mkdir in '/d/p/extraA/c09-sub' needs approval. The path is inside the working directories for this session ('D:\p\ws', 'D:\p\extraA'), and Ryuzi asks before a shell command creates, changes or removes files there."
        );
    }

    /// A cp with an option is denied in print mode with the comparator's text for it, and its
    /// prompt offers the rule for the command's first word, which does not keep the next one
    /// from asking (comparator runs of 2026-12-14, ticket 34's second comment of that date: the
    /// text in print mode with `Bash(cp *)` and without a rule; in the prompt, the second choice
    /// "Yes, and don’t ask again for: cp *" saves `Bash(cp *)` to the local settings and the
    /// same command is asked about again).
    #[test]
    #[cfg(windows)]
    fn a_cp_with_an_option_gets_the_flags_text_and_the_first_word_rule() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let cp = call(
            "t1",
            "Bash",
            r#"{"command": "cp --target-directory=.. a.txt"}"#,
        );
        let Check::Ask(question) = actions.check(&cp) else {
            panic!("cp with an option needs approval")
        };
        assert_eq!(question.ask, Ask::ShellFlags("cp".into()));
        assert_eq!(
            question.offer,
            Offer::Rule(Rule::parse("Bash(cp *)").unwrap())
        );
        assert_eq!(
            unanswered_text("Bash", &question.ask),
            "cp with flags requires manual approval to ensure path safety. For security, Ryuzi cannot automatically validate cp commands that use flags, as some flags like --target-directory=PATH can bypass path validation."
        );
        let launch = Launch {
            allow: vec![Rule::parse("Bash(cp *)").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        assert!(matches!(actions.check(&cp), Check::Ask(_)));
    }

    mod client;
    mod long_output;

    // MEASURED/outside-forms.md, print mode on 2026-12-15.
    #[cfg(windows)]
    mod bash_outside {
        use super::*;

        mod measured;

        fn memory() -> Memory {
            Memory {
                files: HashMap::from([
                    (PathBuf::from(r"D:\p\outside-note.txt"), b"amber".to_vec()),
                    (PathBuf::from(r"D:\p\ws\inside.txt"), Vec::new()),
                ]),
                folders: vec![PathBuf::from(r"D:\p"), PathBuf::from(r"D:\p\ws")],
                ..Memory::default()
            }
        }

        fn check(
            command: &str,
            rules: &str,
            mode: Mode,
            places: Places,
            memory: &mut Memory,
        ) -> Check {
            let launch = Launch {
                mode: Some(mode),
                allow: Rule::list(rules),
                ..Launch::default()
            };
            let mut actions = Actions::new(Policy::new(&launch, &[], true), places, memory);
            let input = serde_json::json!({"command": command});
            actions.check(&call("t1", "Bash", &input.to_string()))
        }

        fn refused(command: &str, rules: &str, text: &str) {
            refused_in(command, rules, Mode::Default, text);
        }

        fn refused_in(command: &str, rules: &str, mode: Mode, text: &str) {
            let decision = check(command, rules, mode, places(), &mut memory());
            let Check::Ask(question) = decision else {
                panic!("{command}: {decision:?}");
            };
            assert_eq!(unanswered_text("Bash", &question.ask), text);
        }

        fn blocked(subject: &str, action: &str) -> String {
            format!(
                "{subject} was blocked. For security, Ryuzi may only {action} the allowed working \
                 directories for this session: 'D:\\p\\ws'."
            )
        }

        fn cat_text() -> String {
            blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from")
        }

        #[test]
        fn control() {
            refused("cat ../outside-note.txt", "Bash(cat *)", &cat_text());
        }

        #[test]
        fn missing() {
            refused(
                "cat ../missing-note.txt",
                "Bash(cat *)",
                &blocked(r"cat in 'D:\p\missing-note.txt'", "concatenate files from"),
            );
        }

        #[test]
        fn quoted() {
            refused("cat \"../outside-note.txt\"", "Bash(cat *)", &cat_text());
        }

        #[test]
        fn absolute() {
            refused(
                "cat /d/p/outside-note.txt",
                "Bash(cat *)",
                &blocked(r"cat in '/d/p/outside-note.txt'", "concatenate files from"),
            );
        }

        #[test]
        fn flag() {
            refused("cat -n ../outside-note.txt", "Bash(cat *)", &cat_text());
        }

        #[test]
        fn two() {
            refused(
                "cat inside.txt ../outside-note.txt",
                "Bash(cat *)",
                &cat_text(),
            );
        }

        #[test]
        fn head() {
            refused(
                "head -n 1 ../outside-note.txt",
                "Bash(head *)",
                &blocked(
                    r"head in 'D:\p\outside-note.txt'",
                    "read the beginning of files from",
                ),
            );
        }

        #[test]
        fn tail() {
            refused(
                "tail -n 1 ../outside-note.txt",
                "Bash(tail *)",
                &blocked(
                    r"tail in 'D:\p\outside-note.txt'",
                    "read the end of files from",
                ),
            );
        }

        #[test]
        fn grep() {
            refused(
                "grep amber ../outside-note.txt",
                "Bash(grep *)",
                &blocked(
                    r"grep in 'D:\p\outside-note.txt'",
                    "search for patterns in files from",
                ),
            );
        }

        #[test]
        fn wc() {
            refused(
                "wc -l ../outside-note.txt",
                "Bash(wc *)",
                &blocked(
                    r"wc in 'D:\p\outside-note.txt'",
                    "count lines/words/bytes in files from",
                ),
            );
        }

        #[test]
        fn lsdir() {
            refused(
                "ls ..",
                "Bash(ls *)",
                &blocked(r"ls in 'D:\p'", "list files in"),
            );
        }

        #[test]
        fn pipe() {
            refused(
                "cat ../outside-note.txt | head -n 1",
                "Bash(cat *), Bash(head *)",
                "This Bash command contains multiple operations. The following part requires \
                 approval: cat ../outside-note.txt",
            );
        }

        #[test]
        fn redirect() {
            refused(
                "cat < ../outside-note.txt",
                "Bash(cat *)",
                &blocked(
                    r"Input redirection from 'D:\p\outside-note.txt'",
                    "read files in",
                ),
            );
        }

        #[test]
        fn cd() {
            refused(
                "cd .. && cat outside-note.txt",
                "Bash(cd *), Bash(cat *)",
                &blocked(r"cd in 'D:\p'", "change directories to"),
            );
        }

        #[test]
        fn exact() {
            refused(
                "cat ../outside-note.txt",
                "Bash(cat ../outside-note.txt)",
                &cat_text(),
            );
        }

        #[test]
        fn legacy() {
            refused("cat ../outside-note.txt", "Bash(cat:*)", &cat_text());
        }

        #[test]
        fn accept() {
            refused_in(
                "cat ../outside-note.txt",
                "Bash(cat *)",
                Mode::AcceptEdits,
                &cat_text(),
            );
        }

        #[test]
        fn added_alias() {
            let mut memory = memory();
            let added = PathBuf::from(r"D:\p\added");
            let alias = PathBuf::from(r"D:\p\alias");
            memory.folders.extend([alias.clone(), added.clone()]);
            memory.links.push((alias.clone(), added));
            let mut dirs = places();
            dirs.add(alias);
            assert_eq!(
                check(
                    "ls ../added",
                    "Bash(ls *)",
                    Mode::Default,
                    dirs,
                    &mut memory
                ),
                Check::Run(Grant::Rule(Source::CliArg))
            );
        }

        #[test]
        fn unresolved_directory() {
            // REVIEW-2.md, unresolved additional directory. Rule 4 explicitly
            // withdraws round 2's grant even for an unrelated invalid root.
            let mut dirs = places();
            dirs.add(PathBuf::from(r"D:\gone"));
            assert!(matches!(
                check(
                    "cat ../outside-note.txt",
                    "Bash(cat *)",
                    Mode::Default,
                    dirs,
                    &mut memory()
                ),
                Check::Ask(Question {
                    ask: Ask::ShellOutside { .. },
                    ..
                })
            ));
        }

        #[test]
        fn missing_without_rule() {
            // MEASURED/outside-forms.md (missing) and outside-links.md
            // (norule-outside-head): absence of a grant does not skip the check.
            refused(
                "cat ../missing-note.txt",
                "",
                &blocked(r"cat in 'D:\p\missing-note.txt'", "concatenate files from"),
            );
        }

        #[test]
        fn linked_root() {
            // MEASURED/outside-links.md: resolve both sides of the check.
            let mut memory = memory();
            memory.folders.push(PathBuf::from(r"D:\q\ws"));
            memory
                .links
                .push((PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\q\ws")));
            assert!(matches!(
                check(
                    "cat ../outside-note.txt",
                    "Bash(cat *)",
                    Mode::Default,
                    places(),
                    &mut memory
                ),
                Check::Ask(Question { ask: Ask::ShellOutside { shown, .. }, .. }) if shown == r"D:\q\outside-note.txt"
            ));
        }

        #[test]
        fn plan_mode() {
            assert_eq!(
                check(
                    "cat ../outside-note.txt",
                    "Bash(cat *)",
                    Mode::Plan,
                    places(),
                    &mut memory()
                ),
                Check::Run(Grant::Rule(Source::CliArg))
            );
        }
    }

    #[test]
    #[cfg(windows)]
    fn bash_outside_links_and_interactive_calls_ask() {
        // MEASURED/outside-links.md (junction-cat) and
        // fixtures/authorization/grant-outside-and-repeat-120x40.json.
        let mut policy = Policy::default();
        policy.allow(Rule::parse("Bash(cat *)").unwrap(), Source::Local);
        let file = PathBuf::from(r"D:\p\note.txt");
        let mut memory = Memory {
            files: HashMap::from([(file.clone(), b"outside".to_vec())]),
            folders: places().working,
            links: vec![(file, PathBuf::from(r"D:\q\other.txt"))],
            ..Memory::default()
        };
        let mut actions = Actions::new(policy, places(), &mut memory);
        let bash = call("t1", "Bash", r#"{"command":"cat ../note.txt"}"#);
        assert!(matches!(actions.check(&bash), Check::Ask(Question {
            ask: Ask::ShellOutside { shown, .. }, ..
        }) if shown == r"D:\q\other.txt"));
        actions.effects.links.clear();
        assert!(matches!(
            actions.check(&bash),
            Check::Ask(Question {
                ask: Ask::ShellOutside { .. },
                ..
            })
        ));
        assert!(matches!(
            actions
                .for_client(ClientCapabilities::all(), Entrypoint::Shell)
                .check(&bash),
            Check::Ask(Question {
                ask: Ask::ShellOutside { .. },
                ..
            })
        ));
    }

    /// An allowed call runs, a disabled tool is refused without a denial, and an interrupted call
    /// stops the Turn with the rejection.
    #[test]
    fn allowed_calls_run_and_an_interrupt_stops_the_turn() {
        let mut memory = Memory::default();
        let launch = Launch {
            allow: vec![Rule::parse("Bash(mkdir marker)").unwrap()],
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
        assert_eq!(
            actions.check(&bash),
            Check::Run(Grant::Rule(crate::domain::permission::Source::CliArg))
        );
        let (result, _) = actions.run(&bash, Grant::Mode, &Cancel::default());
        assert_eq!(result.content, "(Bash completed with no output)");
        assert_eq!(result.outcome, Outcome::Ran(Some(false)));
        let cancel = Cancel::default();
        cancel.cancel();
        let (result, report) = actions.run(&bash, Grant::Mode, &cancel);
        assert_eq!(result, ToolResult::not_run("t1", REJECTED));
        assert_eq!(report, Report::Rejected);
        let agent = call("t2", "Agent", r#"{"prompt": "*"}"#);
        assert!(matches!(
            actions.check(&agent),
            Check::Refuse(_, Report::Refused)
        ));
    }

    /// A Turn decides and records a call conformed, while the next request sends the reply's call
    /// back as the history keeps it: a Grep denied outside the workspace is listed in schema
    /// order and echoed in the model's.
    #[test]
    #[cfg(windows)]
    fn a_turn_records_the_call_conformed_and_echoes_it_as_kept() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let grep = call(
            "t1",
            "Grep",
            r#"{"path": "D:\\p\\elsewhere", "output_mode": "count", "pattern": "x"}"#,
        );
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(grep.clone())], "tool_use"),
        ];
        let mut sent = Vec::new();
        let turn = run_turn(
            &mut actions,
            &[Message::User("Count.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let names = |call: &ToolUse| call.input.keys().cloned().collect::<Vec<_>>();
        assert_eq!(turn.denials.len(), 1);
        assert_eq!(names(&turn.denials[0]), ["pattern", "path", "output_mode"]);
        assert_eq!(
            sent[1][1],
            Message::AssistantBlocks(vec![Content::ToolUse(grep)])
        );
    }

    /// A call that needs approval runs once the user says yes; a no rejects it and stops the Turn
    /// without another request.
    #[test]
    fn an_answer_runs_the_call_or_stops_the_turn() {
        let bash = call("t1", "Bash", r#"{"command": "ping -n 1 127.0.0.1"}"#);
        for (answer, requests) in [(Answer::Yes, 2), (Answer::No, 1)] {
            let mut memory = Memory::default();
            let mut actions = answering(Policy::default(), &mut memory);
            let mut replies = vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::ToolUse(bash.clone())], "tool_use"),
            ];
            let mut sent = 0;
            let turn = run_turn(
                &mut actions,
                &[Message::User("Ping.".into())],
                &mut |_| {
                    sent += 1;
                    Ok(replies.pop().unwrap())
                },
                &mut |_, question| {
                    assert_eq!(question.ask, Ask::Command("ping -n 1 127.0.0.1".into()));
                    assert_eq!(
                        question.offer,
                        Offer::Rule(Rule::parse("Bash(ping *)").unwrap())
                    );
                    answer.clone()
                },
                &mut |_| {},
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            assert_eq!(sent, requests, "{answer:?}");
            assert_eq!(turn.stopped, answer == Answer::No);
            assert!(turn.denials.is_empty());
            let ran = memory.commands.len();
            assert_eq!(ran, usize::from(answer == Answer::Yes), "{answer:?}");
            if answer == Answer::No {
                let Some(Message::UserBlocks(results)) = turn.messages.last() else {
                    panic!("{:?}", turn.messages)
                };
                assert_eq!(
                    results[0],
                    Content::ToolResult(ToolResult::not_run("t1", REJECTED))
                );
            }
        }
    }

    /// An Edit of a file the Session never read runs, its result without the note that the
    /// file's state is current; an Edit of a file read since carries it
    /// (fixtures/authorization/edit-write-remaining-print.json, write-over-and-edit-failures-print.json).
    #[test]
    #[cfg(windows)]
    fn an_edit_needs_no_read_first_and_notes_a_file_read_since() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\a.txt");
        memory.files.insert(file.clone(), "alpha\n".into());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let edit = |id: &str, old: &str, new: &str| {
            let input = format!(
                r#"{{"file_path": "D:\\p\\ws\\a.txt", "old_string": "{old}", "new_string": "{new}"}}"#
            );
            call(id, "Edit", &input)
        };
        let (result, report) = actions.run(
            &edit("t1", "alpha", "beta"),
            Grant::Mode,
            &Cancel::default(),
        );
        assert_eq!(
            result.content,
            r"The file D:\p\ws\a.txt has been updated successfully."
        );
        let change = Change {
            path: file.clone(),
            before: Some(b"alpha\n".to_vec()),
            after: b"beta\n".to_vec(),
            cell: None,
        };
        assert!(matches!(report, Report::Ran { change: Some(made), .. } if made == change));
        let read = call("t2", "Read", r#"{"file_path": "D:\\p\\ws\\a.txt"}"#);
        let (result, _) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(result.content, "1\tbeta\n2\t");
        let (result, _) = actions.run(
            &edit("t3", "beta", "gamma"),
            Grant::Mode,
            &Cancel::default(),
        );
        assert_eq!(
            result.content,
            r"The file D:\p\ws\a.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        assert_eq!(memory.files[&file], b"gamma\n");
    }

    /// An Edit matches in the file's text with every CRLF read as LF, as Read shows it, and
    /// saves CRLF line ends where they outnumber bare LF ones; a Write saves its content as sent
    /// (static reading of the comparator's bundle, chunk-apeq4vjx.js `savesTextAsSent`,
    /// chunk-z95m62s3.js `lineEndings`, chunk-h8q3eefp.js `!=="CRLF"`; not measured).
    #[test]
    #[cfg(windows)]
    fn an_edit_keeps_a_files_line_ends_and_a_write_saves_as_sent() {
        let mut memory = Memory::default();
        let at = |name: &str| PathBuf::from(format!(r"D:\p\ws\{name}"));
        for (name, bytes) in [
            ("crlf.txt", "one\r\ntwo\r\nthree\r\n"),
            ("lf.txt", "one\ntwo\nthree\n"),
            ("mostly-lf.txt", "one\ntwo\r\nthree\nfour\n"),
            ("blank.txt", "\r\n\r\n"),
            ("over.txt", "old\r\ntext\r\n"),
        ] {
            memory.files.insert(at(name), bytes.into());
        }
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let edit = |name: &str, old: &str, new: &str| {
            let input = serde_json::json!({
                "file_path": at(name), "old_string": old, "new_string": new
            });
            call(name, "Edit", &input.to_string())
        };
        let read = call("r", "Read", r#"{"file_path": "D:\\p\\ws\\crlf.txt"}"#);
        let (result, _) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(result.content, "1\tone\n2\ttwo\n3\tthree\n4\t");
        let crlf = edit("crlf.txt", "one\ntwo\n", "1\n2\r\nmore\n");
        let (result, _) = actions.run(&crlf, Grant::Mode, &Cancel::default());
        assert_eq!(
            result.content,
            r"The file D:\p\ws\crlf.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        let recorded = Change::recorded(
            &crlf,
            at("crlf.txt"),
            Some(b"one\r\ntwo\r\nthree\r\n".to_vec()),
        );
        assert_eq!(
            recorded.map(|change| change.after),
            Some(b"1\r\n2\r\nmore\r\nthree\r\n".to_vec())
        );
        for (name, old, new) in [
            ("lf.txt", "one\ntwo\n", "1\n2\n"),
            ("mostly-lf.txt", "two\nthree\n", "2\n3\r\n"),
            ("blank.txt", "", "a\nb\n"),
            ("made.txt", "", "a\nb\n"),
        ] {
            let (result, _) = actions.run(&edit(name, old, new), Grant::Mode, &Cancel::default());
            assert!(result.content.contains("has been updated"), "{name}");
        }
        let read = call("r2", "Read", r#"{"file_path": "D:\\p\\ws\\over.txt"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let input = serde_json::json!({ "file_path": at("over.txt"), "content": "new\ntext\n" });
        let write = call("w", "Write", &input.to_string());
        let (result, _) = actions.run(&write, Grant::Mode, &Cancel::default());
        assert!(result.content.contains("has been updated"), "{result:?}");
        for (name, bytes) in [
            ("crlf.txt", "1\r\n2\r\nmore\r\nthree\r\n"),
            ("lf.txt", "1\n2\nthree\n"),
            ("mostly-lf.txt", "one\n2\n3\r\nfour\n"),
            ("blank.txt", "a\r\nb\r\n"),
            ("made.txt", "a\nb\n"),
            ("over.txt", "new\ntext\n"),
        ] {
            let saved = String::from_utf8_lossy(&memory.files[&at(name)]).into_owned();
            assert_eq!(saved, bytes, "{name}");
        }
    }

    /// A Write of a new file outside the working directories asks with its change and offers
    /// acceptEdits with the file's folder (fixtures/authorization/edit-write-remaining-120x40.json,
    /// its outside Write); taking it switches the mode and adds the folder, which the next
    /// request announces.
    #[test]
    #[cfg(windows)]
    fn a_write_outside_offers_accept_edits_with_its_folder() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\outside\\new.txt", "content": "outside note\n"}"#,
        );
        let Check::Ask(question) = actions.check(&write) else {
            panic!("a Write asks in the default mode")
        };
        let folder = PathBuf::from(r"D:\p\outside");
        assert_eq!(question.offer, Offer::AcceptEditsIn(folder.clone()));
        let change = Change {
            path: PathBuf::from(r"D:\p\outside\new.txt"),
            before: None,
            after: b"outside note\n".to_vec(),
            cell: None,
        };
        assert_eq!(question.change, Some(change));
        assert_eq!(
            actions.judged().accept(&question.offer),
            (Grant::Mode, Some(folder.clone()))
        );
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        assert_eq!(
            actions.places().holding(&folder.join("new.txt")),
            Some(folder.as_path())
        );
    }

    /// In acceptEdits, a Write outside the working directories offers its folder alone, which
    /// adds it and leaves the mode (fixtures/settings/add-dir-120x40-and-print.json,
    /// writeOutsideAddedDir).
    #[test]
    #[cfg(windows)]
    fn a_write_outside_in_accept_edits_offers_its_folder_alone() {
        let mut memory = Memory::default();
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\extraB\\note.txt", "content": "c09 note\n"}"#,
        );
        let Check::Ask(question) = actions.check(&write) else {
            panic!("a Write outside asks in acceptEdits")
        };
        let folder = PathBuf::from(r"D:\p\extraB");
        assert_eq!(question.offer, Offer::SessionFolder(folder.clone()));
        assert_eq!(
            actions.judged().accept(&question.offer),
            (Grant::Rule(Source::Session), Some(folder.clone()))
        );
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        assert!(actions.places().holding(&folder.join("note.txt")).is_some());
    }

    /// A Write's or an Edit's deny rules come before its file is read, after only the check that
    /// an Edit changes something: an Edit rule refuses an Edit whatever its old_string would find,
    /// and a Read rule refuses a change to a file the Session may not read, in every mode, each
    /// listed among the denials; nothing is written (evidence
    /// 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4, cases deny-default and deny-bypass).
    #[test]
    #[cfg(windows)]
    fn deny_rules_refuse_a_change_before_its_file_is_read() {
        let mut memory = Memory::default();
        let a = PathBuf::from(r"D:\p\ws\src\a.txt");
        let secret = PathBuf::from(r"D:\p\ws\secret\data.txt");
        memory.files.insert(a.clone(), b"alpha\nalpha\n".to_vec());
        memory
            .files
            .insert(secret.clone(), b"secret line\n".to_vec());
        let launch = Launch {
            mode: Some(Mode::BypassPermissions),
            deny: vec![
                Rule::parse("Edit(src/a.txt)").unwrap(),
                Rule::parse("Read(secret/**)").unwrap(),
            ],
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let edit = |file: &str, old: &str, new: &str| {
            let input = format!(
                r#"{{"file_path": "D:\\p\\ws\\{file}", "old_string": "{old}", "new_string": "{new}"}}"#
            );
            call("t1", "Edit", &input)
        };
        let write = |file: &str| {
            let input = format!(r#"{{"file_path": "D:\\p\\ws\\{file}", "content": "x\n"}}"#);
            call("t1", "Write", &input)
        };
        let refusal = |actions: &mut Actions<_>, call: &ToolUse| match actions.check(call) {
            Check::Refuse(result, report) => (result.content, report),
            other => panic!("{} is refused: {other:?}", call.input["file_path"]),
        };
        let path_denied = "<tool_use_error>File is in a directory that is denied by your \
                           permission settings.</tool_use_error>";
        for old in ["zeta", "alpha", r"alpha\nalpha"] {
            assert_eq!(
                refusal(&mut actions, &edit(r"src\\a.txt", old, "beta")),
                (path_denied.to_owned(), Report::Denied),
                "{old:?}"
            );
        }
        assert_eq!(
            refusal(&mut actions, &edit(r"src\\a.txt", "alpha", "alpha")),
            (
                format!("<tool_use_error>{NO_CHANGE}</tool_use_error>"),
                Report::Refused
            )
        );
        let read_denied = |verb: &str| {
            format!(
                "<tool_use_error>File is covered by a Read deny rule in your permission settings \
                 and cannot be {verb}.</tool_use_error>"
            )
        };
        for old in ["secret line", "absent"] {
            assert_eq!(
                refusal(&mut actions, &edit(r"secret\\data.txt", old, "x")),
                (read_denied("edited"), Report::Denied),
                "{old:?}"
            );
        }
        for file in [r"secret\\data.txt", r"secret\\new.txt"] {
            assert_eq!(
                refusal(&mut actions, &write(file)),
                (read_denied("written"), Report::Denied),
                "{file}"
            );
        }
        assert_eq!(memory.files[&a], b"alpha\nalpha\n");
        assert_eq!(memory.files[&secret], b"secret line\n");
        assert_eq!(memory.files.len(), 2);
    }

    /// The extension and trailing dots and spaces are read in chunk-apeq4vjx.js
    /// (mayWriteWithoutFullRead) and chunk-2mqctdsf.js (yP), not measured.
    #[test]
    #[cfg(windows)]
    fn write_requires_a_read_only_for_an_existing_notebook_in_the_workspace() {
        for name in ["nb.ipynb", "upper.IPYNB", "mixed.IpYnB. . "] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let write = call(
                "w",
                "Write",
                &format!(r#"{{"file_path":"{name}","content":"new"}}"#),
            );
            assert!(matches!(actions.check(&write), Check::Ask(_)));
            let path = Path::new(r"D:\p\ws").join(name);
            actions.effects.write(&path, b"original").unwrap();
            let error =
                ToolResult::not_run("w", format!("<tool_use_error>{NOT_READ}</tool_use_error>"));
            assert_eq!(
                actions.run(&write, Grant::Mode, &Cancel::default()),
                (error.clone(), Report::Refused)
            );
            assert_eq!(actions.check(&write), Check::Refuse(error, Report::Refused));
            assert_eq!(memory.files[&path], b"original");
        }
    }

    /// Ordering and the repeated check at execution are read in chunk-pxyy77ek.js and
    /// chunk-apeq4vjx.js, not measured. The notebook error is measured in
    /// fixtures/authorization/notebook-edit-write-tools-print.json.
    #[test]
    #[cfg(windows)]
    fn edit_notebook_checks_creation_before_the_suffix_and_the_suffix_before_read_access() {
        let mut memory = Memory::default();
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        memory.files.insert(path.clone(), b"alpha".to_vec());
        let rules = SourceSettings {
            ask: vec![Rule::parse("Read(nb.ipynb)").unwrap()],
            ..SourceSettings::default()
        };
        let policy = Policy::new(&Launch::default(), &[(Source::User, &rules)], true);
        let mut actions = Actions::new(policy, places(), &mut memory);
        let edit = |file: &str, old: &str| {
            call(
                "e",
                "Edit",
                &format!(r#"{{"file_path":"{file}","old_string":"{old}","new_string":"beta"}}"#),
            )
        };
        let error = |text: &str| {
            ToolResult::not_run("e", format!("<tool_use_error>{text}</tool_use_error>"))
        };
        assert_eq!(
            actions.check(&edit("missing.ipynb", "alpha")),
            Check::Refuse(
                error(r"File does not exist. Note: your current working directory is D:\p\ws."),
                Report::Refused
            )
        );
        assert_eq!(
            actions.check(&edit("nb.ipynb", "")),
            Check::Refuse(
                error("Cannot create new file - file already exists."),
                Report::Refused
            )
        );
        let call = edit("nb.ipynb", "alpha");
        let result = error("File is a Jupyter Notebook. Use the NotebookEdit to edit this file.");
        assert_eq!(
            actions.check(&call),
            Check::Refuse(result.clone(), Report::Refused)
        );
        assert_eq!(
            actions.run(&call, Grant::Mode, &Cancel::default()),
            (result, Report::Refused)
        );
        assert_eq!(memory.files[&path], b"alpha");
    }

    /// An Edit of a file that does not exist is refused before the permission check with the Read
    /// tool's text, unless its old_string is empty, which makes the file and says it updated it,
    /// its state current; an empty old_string over a file that holds more than whitespace is
    /// refused (evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4, cases create-default and
    /// create-acceptedits).
    #[test]
    #[cfg(windows)]
    fn an_edit_of_a_missing_file_fails_unless_it_makes_the_file() {
        let mut memory = Memory::default();
        let full = PathBuf::from(r"D:\p\ws\b.txt");
        let blank = PathBuf::from(r"D:\p\ws\blank.txt");
        memory.files.insert(full.clone(), b"beta line\n".to_vec());
        memory.files.insert(blank.clone(), b"  \n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let edit = |file: &str, old: &str, new: &str| {
            let input = format!(
                r#"{{"file_path": "D:\\p\\ws\\{file}", "old_string": "{old}", "new_string": "{new}"}}"#
            );
            call("t1", "Edit", &input)
        };
        let refused = |text: &str| {
            Check::Refuse(
                ToolResult::not_run("t1", format!("<tool_use_error>{text}</tool_use_error>")),
                Report::Refused,
            )
        };
        assert_eq!(
            actions.check(&edit("missing.txt", "x", "y")),
            refused(r"File does not exist. Note: your current working directory is D:\p\ws.")
        );
        assert_eq!(
            actions.check(&edit("b.txt", "", "z")),
            refused("Cannot create new file - file already exists.")
        );
        let Check::Ask(question) = actions.check(&edit("made.txt", "", "made\\n")) else {
            panic!("an Edit that makes a file asks in the default mode")
        };
        let made = PathBuf::from(r"D:\p\ws\made.txt");
        assert_eq!(
            question.change,
            Some(Change {
                path: made.clone(),
                before: None,
                after: b"made\n".to_vec(),
                cell: None,
            })
        );
        let (result, _) = actions.run(
            &edit("made.txt", "", "made\\n"),
            Grant::Rule(Source::Session),
            &Cancel::default(),
        );
        assert_eq!(
            result.content,
            r"The file D:\p\ws\made.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        let Check::Ask(question) = actions.check(&edit("blank.txt", "", "filled\\n")) else {
            panic!("an Edit of a blank file asks in the default mode")
        };
        assert_eq!(
            question.change.map(|change| change.after),
            Some(b"filled\n".to_vec())
        );
        assert_eq!(memory.files[&made], b"made\n");
        assert_eq!(memory.files[&full], b"beta line\n");
    }

    /// The Session reads a file before someone else rewrites it (measured on 2026-12-14,
    /// cases changed-write, changed-edit-gone and changed-edit).
    #[cfg(windows)]
    fn changed_since_read<'a>(memory: &'a mut Memory, now: &[u8]) -> Actions<&'a mut Memory> {
        let file = PathBuf::from(r"D:\p\ws\read.txt");
        memory.files.insert(file.clone(), b"read line\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), memory);
        let read = call("t1", "Read", r#"{"file_path": "D:\\p\\ws\\read.txt"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        actions.effects.write(&file, now).unwrap();
        actions
    }

    #[cfg(windows)]
    fn edit_read_line() -> ToolUse {
        call(
            "t2",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "old_string": "read line", "new_string": "new line"}"#,
        )
    }

    #[cfg(windows)]
    fn modified_refusal() -> Check {
        Check::Refuse(
            ToolResult::not_run(
                "t2",
                "<tool_use_error>File has been modified since read, either by the user or by a \
                 linter. Read it again before attempting to write it.</tool_use_error>",
            ),
            Report::Refused,
        )
    }

    /// Measured on 2026-12-14, case changed-write.
    #[test]
    #[cfg(windows)]
    fn changed_since_read_refuses_a_write_before_asking() {
        let mut memory = Memory::default();
        let now = b"read line\nadded meanwhile\n";
        let mut actions = changed_since_read(&mut memory, now);
        let write = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "content": "new line\n"}"#,
        );
        assert_eq!(actions.check(&write), modified_refusal());
        assert_eq!(memory.files[Path::new(r"D:\p\ws\read.txt")], now);
    }

    /// Measured on 2026-12-14, case changed-edit-gone.
    #[test]
    #[cfg(windows)]
    fn changed_since_read_takes_precedence_over_a_missing_string() {
        let mut memory = Memory::default();
        let now = b"another line\n";
        let mut actions = changed_since_read(&mut memory, now);
        let edit = edit_read_line();
        assert_eq!(actions.check(&edit), modified_refusal());
        assert_eq!(memory.files[Path::new(r"D:\p\ws\read.txt")], now);
    }

    /// Measured on 2026-12-14, case changed-edit.
    #[test]
    #[cfg(windows)]
    fn changed_since_read_previews_and_edits_the_current_file_with_a_note() {
        let mut memory = Memory::default();
        let now = b"read line\nadded meanwhile\n";
        let mut actions = changed_since_read(&mut memory, now);
        let edit = edit_read_line();
        let Check::Ask(question) = actions.check(&edit) else {
            panic!("an Edit that still applies asks in the default mode")
        };
        let file = PathBuf::from(r"D:\p\ws\read.txt");
        let after = b"new line\nadded meanwhile\n";
        assert_eq!(
            question.change,
            Some(Change {
                path: file.clone(),
                before: Some(now.to_vec()),
                after: after.to_vec(),
                cell: None,
            })
        );
        let (result, _) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(
            result.content,
            format!(r"The file D:\p\ws\read.txt has been updated successfully.{MODIFIED}")
        );
        assert_eq!(memory.files[&file], after);
    }

    /// Only replace_all can recover an ambiguous Edit. The saved file becomes the next
    /// comparison's baseline (static reading of the comparator's bundle, chunk-apeq4vjx.js).
    #[test]
    #[cfg(windows)]
    fn changed_since_read_requires_replace_all_for_multiple_matches() {
        let mut memory = Memory::default();
        let mut actions = changed_since_read(&mut memory, b"read line\nread line\n");
        let mut edit = edit_read_line();
        assert_eq!(actions.check(&edit), modified_refusal());
        edit.input.insert("replace_all".into(), Value::Bool(true));
        assert!(matches!(actions.check(&edit), Check::Ask(_)));
        let (result, _) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert!(result.content.ends_with(MODIFIED));
        let file = Path::new(r"D:\p\ws\read.txt");
        assert_eq!(actions.effects.files[file], b"new line\nnew line\n");
        let write = call(
            "t3",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "content": "last line\n"}"#,
        );
        assert!(matches!(actions.check(&write), Check::Ask(_)));
        actions.run(&write, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(actions.effects.files[file], b"last line\n");
        assert!(matches!(actions.check(&write), Check::Ask(_)));
    }

    /// A second Read replaces the first one, even under another spelling of the path (static
    /// reading of the comparator's bundle, chunk-951pchen.js and chunk-apeq4vjx.js).
    #[test]
    #[cfg(windows)]
    fn changed_since_read_is_cleared_by_reading_again() {
        let mut memory = Memory::default();
        let mut actions = changed_since_read(&mut memory, b"another line\n");
        let read = call("t3", "Read", r#"{"file_path": "D:\\P\\WS\\READ.TXT"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let write = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "content": "new line\n"}"#,
        );
        assert!(matches!(actions.check(&write), Check::Ask(_)));
        let file = Path::new(r"D:\p\ws\read.txt");
        actions.effects.write(file, b"read line\n").unwrap();
        assert_eq!(actions.check(&write), modified_refusal());
        actions.clear_session();
        assert!(matches!(actions.check(&write), Check::Ask(_)));
    }

    /// A recovered Edit records the new file but cannot vouch for the Model's context until
    /// another Read (static reading of the comparator's bundle, chunk-apeq4vjx.js).
    #[test]
    #[cfg(windows)]
    fn changed_since_read_recovery_does_not_make_the_context_current() {
        let mut memory = Memory::default();
        let mut actions = changed_since_read(&mut memory, b"read line\nadded meanwhile\n");
        let edit = edit_read_line();
        let undo = call(
            "t3",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "old_string": "new line", "new_string": "read line"}"#,
        );
        let grant = Grant::Rule(Source::Session);
        let cancel = Cancel::default();
        let (first, _) = actions.run(&edit, grant, &cancel);
        assert!(first.content.ends_with(MODIFIED));
        let (second, _) = actions.run(&undo, grant, &cancel);
        assert_eq!(
            second.content,
            r"The file D:\p\ws\read.txt has been updated successfully."
        );
        let read = call("t4", "Read", r#"{"file_path": "D:\\p\\ws\\read.txt"}"#);
        actions.run(&read, Grant::Workspace, &cancel);
        let (third, _) = actions.run(&edit, grant, &cancel);
        assert!(third.content.ends_with(CURRENT));
    }

    /// A range Read can detect changes outside the range but does not put the rest of the
    /// file in context (static reading of the comparator's bundle, chunk-951pchen.js).
    #[test]
    #[cfg(windows)]
    fn changed_since_read_detects_changes_outside_a_read_range() {
        let mut memory = Memory::default();
        let mut actions = changed_since_read(&mut memory, b"read line\nanother line\n");
        let read = call(
            "t3",
            "Read",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "limit": 1}"#,
        );
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let edit = edit_read_line();
        let (result, _) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(
            result.content,
            r"The file D:\p\ws\read.txt has been updated successfully."
        );
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let file = Path::new(r"D:\p\ws\read.txt");
        actions.effects.write(file, b"new line\nchanged\n").unwrap();
        let write = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "content": "x"}"#,
        );
        assert_eq!(actions.check(&write), modified_refusal());
    }

    /// An Edit whose file changed while its prompt was open so that it holds old_string twice
    /// writes nothing: a file the Session never read fails with the input check's text, not as a
    /// tool_use_error (evidence d9f504d6-edd5-4b44-b7e2-e21ae4159e55, case stale-edit-many), and
    /// one it read with the stale text (static reading of the comparator's bundle).
    #[test]
    #[cfg(windows)]
    fn a_changed_file_holding_old_string_twice_is_not_edited() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\unread.txt");
        memory.files.insert(file.clone(), b"unread line\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let edit = call(
            "t1",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\unread.txt", "old_string": "unread line", "new_string": "edited line"}"#,
        );
        assert!(matches!(actions.check(&edit), Check::Ask(_)));
        let twice = b"unread line\nunread line\n".to_vec();
        actions.effects.files.insert(file.clone(), twice.clone());
        let (result, report) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(report, Report::Refused);
        assert_eq!(result.outcome, Outcome::NotRun);
        assert_eq!(result.content, many_matches(2, "unread line"));
        let read_file = PathBuf::from(r"D:\p\ws\read.txt");
        actions
            .effects
            .files
            .insert(read_file.clone(), b"one\n".to_vec());
        let read = call("t2", "Read", r#"{"file_path": "D:\\p\\ws\\read.txt"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let edit = call(
            "t3",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "old_string": "one", "new_string": "two"}"#,
        );
        assert!(matches!(actions.check(&edit), Check::Ask(_)));
        actions
            .effects
            .files
            .insert(read_file.clone(), b"one\none\n".to_vec());
        let (result, _) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(result.content, STALE);
        assert_eq!(memory.files[&file], twice);
        assert_eq!(memory.files[&read_file], b"one\none\n");
    }

    /// A Write or an Edit of an existing file the Session never read is judged by its Read
    /// permission: where the Session may read the file without asking, the file is changed unread
    /// (fixtures/authorization/write-over-and-edit-failures-print.json, unread.txt in
    /// acceptEdits); where it may not, the call is refused before the permission check
    /// (fixtures/settings/add-dir-120x40-and-print.json, print-accept-edits-not-added, its Edit;
    /// the Write and the Edit outside in the default mode and acceptEdits, and under a Read ask
    /// rule, measured outside any fixture: evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, cases
    /// outside-* and askrule-acceptEdits).
    #[test]
    #[cfg(windows)]
    fn an_unread_file_is_changed_only_where_it_may_be_read_without_asking() {
        let mut memory = Memory::default();
        let unread = PathBuf::from(r"D:\p\ws\unread.txt");
        let outside = PathBuf::from(r"D:\p\extraA\a.txt");
        memory
            .files
            .insert(unread.clone(), b"unread original\n".to_vec());
        memory.files.insert(outside.clone(), b"alpha\n".to_vec());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let not_read = Check::Refuse(
            ToolResult::not_run("t1", format!("<tool_use_error>{NOT_READ}</tool_use_error>")),
            Report::Refused,
        );
        let outside_edit = call(
            "t1",
            "Edit",
            r#"{"file_path": "D:\\p\\extraA\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        );
        assert_eq!(actions.check(&outside_edit), not_read);
        let outside_write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\extraA\\a.txt", "content": "beta\n"}"#,
        );
        assert_eq!(actions.check(&outside_write), not_read);
        let inside = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\unread.txt", "content": "unread replaced\n"}"#,
        );
        assert_eq!(actions.check(&inside), Check::Run(Grant::Mode));
        let (result, _) = actions.run(&inside, Grant::Mode, &Cancel::default());
        assert_eq!(
            result,
            ToolResult::ran(
                "t2",
                r"The file D:\p\ws\unread.txt has been updated successfully. (file state is current in your context — no need to Read it back)",
                None
            )
        );
        assert_eq!(memory.files[&unread], b"unread replaced\n");
        assert_eq!(memory.files[&outside], b"alpha\n");
    }

    /// A file made while a Write's Create prompt was open, which the Session never read, is
    /// written over, the change being the diff against what the file held then (evidence
    /// d9f504d6-edd5-4b44-b7e2-e21ae4159e55 and 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case
    /// stale-write-new), where the Session may read it
    /// without asking; outside the working directories the Write is refused instead (static
    /// reading of the comparator's bundle, chunk-apeq4vjx.js).
    #[test]
    #[cfg(windows)]
    fn a_file_made_while_its_create_prompt_was_open_is_written_over() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\fresh.txt", "content": "new line\n"}"#,
        );
        let Check::Ask(question) = actions.check(&write) else {
            panic!("a Write asks in the default mode")
        };
        assert_eq!(question.change.and_then(|change| change.before), None);
        let fresh = PathBuf::from(r"D:\p\ws\fresh.txt");
        actions
            .effects
            .files
            .insert(fresh.clone(), b"made meanwhile\n".to_vec());
        let (result, report) =
            actions.run(&write, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(
            result,
            ToolResult::ran(
                "t1",
                r"The file D:\p\ws\fresh.txt has been updated successfully. (file state is current in your context — no need to Read it back)",
                None
            )
        );
        let change = Change {
            path: fresh.clone(),
            before: Some(b"made meanwhile\n".to_vec()),
            after: b"new line\n".to_vec(),
            cell: None,
        };
        assert!(matches!(report, Report::Ran { change: Some(made), .. } if made == change));

        let outside = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\outside\\new.txt", "content": "outside note\n"}"#,
        );
        assert!(matches!(actions.check(&outside), Check::Ask(_)));
        let made = PathBuf::from(r"D:\p\outside\new.txt");
        actions
            .effects
            .files
            .insert(made.clone(), b"made meanwhile\n".to_vec());
        let (result, report) =
            actions.run(&outside, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(
            result,
            ToolResult::not_run("t2", format!("<tool_use_error>{NOT_READ}</tool_use_error>"))
        );
        assert_eq!(report, Report::Refused);
        assert_eq!(memory.files[&fresh], b"new line\n");
        assert_eq!(memory.files[&made], b"made meanwhile\n");
    }

    /// An Edit of a file the Session has not read, or a Write over one, where a Read of the file
    /// would itself need approval, is refused as unread before the permission check and is not a
    /// denial (fixtures/settings/add-dir-120x40-and-print.json, print-accept-edits-not-added). A
    /// deny rule still refuses first, as the comparator checks it before the read; a new file, a
    /// file a Read reaches and a file the Session read go on to the permission check.
    #[test]
    #[cfg(windows)]
    fn a_change_to_an_unread_file_a_read_cannot_reach_waits_for_a_read() {
        let mut memory = Memory::default();
        memory
            .files
            .insert(PathBuf::from(r"D:\p\extraA\a.txt"), "alpha\n".into());
        memory
            .files
            .insert(PathBuf::from(r"D:\p\ws\b.txt"), "beta\n".into());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let read_first = |id: &str| {
            Check::Refuse(
                ToolResult::not_run(
                    id,
                    "<tool_use_error>File has not been read yet. Read it first before writing \
                     to it.</tool_use_error>",
                ),
                Report::Refused,
            )
        };
        let edit = call(
            "t1",
            "Edit",
            r#"{"file_path": "D:\\p\\extraA\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        );
        assert_eq!(actions.check(&edit), read_first("t1"));
        let write = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\extraA\\a.txt", "content": "x"}"#,
        );
        assert_eq!(actions.check(&write), read_first("t2"));
        let new = call(
            "t3",
            "Write",
            r#"{"file_path": "D:\\p\\extraA\\new.txt", "content": "x"}"#,
        );
        assert!(matches!(actions.check(&new), Check::Ask(_)));
        let inside = call(
            "t4",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\b.txt", "old_string": "beta", "new_string": "gamma"}"#,
        );
        assert_eq!(actions.check(&inside), Check::Run(Grant::Mode));
        actions.read.push(PathBuf::from(r"D:\p\extraA\a.txt"));
        assert!(matches!(actions.check(&edit), Check::Ask(_)));

        let mut memory = Memory::default();
        memory
            .files
            .insert(PathBuf::from(r"D:\p\extraA\a.txt"), "alpha\n".into());
        let source = SourceSettings {
            deny: vec![Rule::parse("Edit(//d/p/extraA/**)").unwrap()],
            ..SourceSettings::default()
        };
        let policy = Policy::new(&launch, &[(Source::User, &source)], true);
        let mut actions = Actions::new(policy, places(), &mut memory);
        assert_eq!(
            actions.check(&edit),
            Check::Refuse(
                ToolResult::not_run(
                    "t1",
                    "<tool_use_error>File is in a directory that is denied by your permission \
                     settings.</tool_use_error>",
                ),
                Report::Denied,
            )
        );
    }

    /// A Write of a new file says it created it; a Write over a file that was read says it updated
    /// it, as the comparator's does
    /// (fixtures/authorization/write-default-and-accept-edits-print.json;
    /// write-over-and-edit-failures-print.json, existing.txt).
    #[test]
    #[cfg(windows)]
    fn a_write_says_whether_it_created_or_updated_the_file() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\existing.txt");
        memory.files.insert(file.clone(), "old line\n".into());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let write = |id: &str, name: &str| {
            let input = format!(r#"{{"file_path": "D:\\p\\ws\\{name}", "content": "new line\n"}}"#);
            call(id, "Write", &input)
        };
        let (result, _) = actions.run(&write("t1", "note.txt"), Grant::Mode, &Cancel::default());
        assert_eq!(
            result.content,
            r"File created successfully at: D:\p\ws\note.txt (file state is current in your context — no need to Read it back)"
        );
        let read = call("t2", "Read", r#"{"file_path": "D:\\p\\ws\\existing.txt"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let (result, _) = actions.run(
            &write("t3", "existing.txt"),
            Grant::Mode,
            &Cancel::default(),
        );
        assert_eq!(result.outcome, Outcome::Ran(None));
        assert_eq!(
            result.content,
            r"The file D:\p\ws\existing.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        assert_eq!(memory.files[&file], b"new line\n");
    }

    /// An Edit replaces bytes, so bytes that are not UTF-8 elsewhere in the file are kept; a path
    /// read in another case counts as read, as Windows paths ignore case.
    #[test]
    #[cfg(windows)]
    fn edit_keeps_other_bytes_and_ignores_the_paths_case() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\a.txt");
        memory
            .files
            .insert(file.clone(), b"\xff alpha \xfe\n".to_vec());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let read = call("t1", "Read", r#"{"file_path": "D:\\P\\WS\\A.TXT"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let edit = call(
            "t2",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        );
        let (result, _) = actions.run(&edit, Grant::Mode, &Cancel::default());
        assert_eq!(result.outcome, Outcome::Ran(None), "{}", result.content);
        assert_eq!(memory.files[&file], b"\xff beta \xfe\n");
    }

    /// A shell command's text drops its output's leading blank lines and trailing whitespace, as
    /// ping's leading CRLF goes (differential evidence 61488211-c61f-4abc-af5f-506be06e21b6,
    /// bash-repeat-approval-120x40); nothing printed gives the no-output text.
    #[test]
    fn a_commands_text_drops_its_leading_blank_lines() {
        let text = bash::success_text;
        assert_eq!(
            text("\r\nPinging 127.0.0.1\r\n    Minimum = 0ms\r\n"),
            "Pinging 127.0.0.1\r\n    Minimum = 0ms"
        );
        assert_eq!(text(" \n\n  indented\n"), "  indented");
        assert_eq!(text("out\nerr \n"), "out\nerr");
        assert_eq!(text("\r\n "), bash::NO_OUTPUT);
    }

    /// Once a call is refused, each later call of the same reply gets the cancellation without
    /// running or being asked about, and the history pairs every tool use with its result.
    #[test]
    fn a_refused_call_cancels_the_rest_of_its_reply() {
        let mut memory = Memory::default();
        let mut actions = answering(Policy::default(), &mut memory);
        let first = call("t1", "Bash", r#"{"command": "ping -n 1 127.0.0.1"}"#);
        let second = call("t2", "Bash", r#"{"command": "ping -n 2 127.0.0.1"}"#);
        let mut replies = vec![reply(
            vec![
                Content::ToolUse(first.clone()),
                Content::ToolUse(second.clone()),
            ],
            "tool_use",
        )];
        let mut asked = 0;
        let turn = run_turn(
            &mut actions,
            &[Message::User("Ping.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, _| {
                asked += 1;
                Answer::No
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(turn.stopped);
        assert_eq!(asked, 1);
        assert!(memory.commands.is_empty());
        assert_eq!(
            turn.messages.last(),
            Some(&Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run("t1", REJECTED)),
                Content::ToolResult(ToolResult::not_run("t2", CANCELLED)),
            ]))
        );
    }

    /// fixtures/authorization/grant-update-request-120x40.json (ADR 0048): choice 2 for the
    /// primary working directory itself is still announced, once, without adding it twice;
    /// grant-outside-and-repeat-120x40.json: a folder `--add-dir` added is not announced.
    #[test]
    fn granting_the_primary_folder_announces_it_once() {
        let mut memory = Memory::default();
        let root = PathBuf::from(fixture_path!("ws"));
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        assert_eq!(
            actions.judged().accept(&Offer::Directory(root.clone())),
            (Grant::Rule(Source::Session), Some(root.clone()))
        );
        assert_eq!(
            actions.judged().accept(&Offer::Directory(root.clone())),
            (Grant::Rule(Source::Session), None)
        );
        assert_eq!(actions.places().working, std::slice::from_ref(&root));
        let added = PathBuf::from(fixture_path!("extra"));
        let places = Places {
            working: vec![root, added.clone()],
            home: None,
        };
        let actions = Actions::new(Policy::default(), places, &mut memory);
        assert_eq!(
            actions.judged().accept(&Offer::Directory(added)),
            (Grant::Rule(Source::Session), None)
        );
    }

    /// The words added to a Yes follow every result of the reply's calls, since a request's text
    /// must come after all its tool_result blocks (the Messages API's tool-use rules); the case of
    /// more than one call is not measured.
    #[test]
    fn words_added_to_a_yes_follow_every_result_of_the_reply() {
        let mut memory = Memory::default();
        let mut actions = answering(Policy::default(), &mut memory);
        let first = call("t1", "Bash", r#"{"command": "mkdir a"}"#);
        let second = call("t2", "Bash", r#"{"command": "mkdir b"}"#);
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![Content::ToolUse(first), Content::ToolUse(second)],
                "tool_use",
            ),
        ];
        let mut answers = vec![Answer::Yes, Answer::YesWith("Then report.".into())];
        let mut sent = Vec::new();
        let mut recorded = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Go.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| answers.pop().unwrap(),
            &mut |_| {},
            &Cancel::default(),
            &mut |message| {
                recorded.push(message.clone());
                Ok(())
            },
        )
        .unwrap();
        let ran = |id: &str| Content::ToolResult(ToolResult::ran(id, bash::NO_OUTPUT, Some(false)));
        assert_eq!(
            sent[1].last(),
            Some(&Message::UserBlocks(vec![
                ran("t1"),
                ran("t2"),
                Content::Text("Then report.".into()),
            ]))
        );
        assert_eq!(
            recorded[1..4],
            [
                Message::UserBlocks(vec![ran("t1")]),
                Message::UserBlocks(vec![ran("t2")]),
                Message::UserBlocks(vec![Content::Text("Then report.".into())]),
            ]
        );
    }

    /// The images pasted into the question dialog follow the call's result as image blocks of the
    /// same user message, in the order pasted, and the journal keeps them
    /// (fixtures/terminal/question-attachments-120x40.json, keep2).
    #[test]
    fn images_pasted_into_a_question_follow_its_result() {
        use crate::domain::action::Image;
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/terminal/question-attachments-120x40.json"
        ))
        .unwrap();
        let png = |name: &str| Image {
            media_type: "image/png".into(),
            data: fixture["images"][name]["pngBase64"]
                .as_str()
                .unwrap()
                .into(),
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Print);
        let question = call(
            "q",
            "AskUserQuestion",
            &fixture["questions"]["color"].to_string(),
        );
        let items = question::parse(&question, question::Format::Markdown).unwrap();
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(question)], "tool_use"),
        ];
        let answer = vec![(
            "Which color?".to_owned(),
            vec!["Green (Image attached)".to_owned()],
        )];
        let mut answers = vec![Answer::Pasted(
            Box::new(Answer::Selected(answer.clone())),
            vec![png("first"), png("second")],
        )];
        let mut sent = Vec::new();
        let mut recorded = Vec::new();
        super::run_turn(
            &mut actions,
            &[Message::User("Ask me.".into())],
            &mut |request| match request {
                TurnRequest::Conversation(messages, ..) => {
                    sent.push(messages.to_vec());
                    Ok(replies.pop().unwrap())
                }
                _ => unreachable!("no helper requests here"),
            },
            &mut |_, inquiry| match inquiry {
                Inquiry::Collect(_) => answers.pop().unwrap(),
                _ => unreachable!("expected the question"),
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |message, _| {
                recorded.push(message.clone());
                Ok(())
            },
        )
        .unwrap();
        let (result, _) = question::result("q", &items, Answer::Selected(answer));
        let images = [Content::Image(png("first")), Content::Image(png("second"))];
        let mut blocks = vec![Content::ToolResult(result)];
        blocks.extend(images.iter().cloned());
        assert_eq!(sent[1].last(), Some(&Message::UserBlocks(blocks)));
        assert!(recorded.contains(&Message::UserBlocks(images.to_vec())));
    }

    /// A Write over an existing file the Session never read is refused with the read-first text
    /// where the Session may not read the file without asking, as outside the working directories
    /// in the default mode; nothing is written. the permission rule refuses it before the prompt (its
    /// unread_refused, after the static reading of the comparator's bundle and evidence
    /// 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc; a clearance record condition (4)).
    #[test]
    #[cfg(windows)]
    fn a_write_over_an_unread_file_it_may_not_read_is_refused() {
        let file = PathBuf::from(r"D:\p\other\unread.txt");
        let mut memory = Memory::default();
        memory.files.insert(file.clone(), b"old\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\other\\unread.txt", "content": "new\n"}"#,
        );
        assert_eq!(
            actions.check(&write),
            Check::Refuse(
                ToolResult::not_run(
                    "t1",
                    "<tool_use_error>File has not been read yet. Read it first before writing \
                     to it.</tool_use_error>"
                ),
                Report::Refused
            )
        );
        drop(actions);
        assert_eq!(memory.files[&file], b"old\n");
    }

    /// fixtures/authorization/write-over-and-edit-failures-print.json, unread.txt: a Write over a
    /// file the Session never read is decided as any Write. The default mode asks, and acceptEdits
    /// runs it with the update text.
    #[test]
    #[cfg(windows)]
    fn a_write_over_an_unread_file_is_decided_as_any_write() {
        let file = PathBuf::from(r"D:\p\ws\unread.txt");
        let mut memory = Memory::default();
        memory.files.insert(file.clone(), b"old\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\unread.txt", "content": "new\n"}"#,
        );
        assert!(matches!(actions.check(&write), Check::Ask(_)));
        actions.set_mode(Mode::AcceptEdits);
        let Check::Run(grant) = actions.check(&write) else {
            panic!("acceptEdits runs a Write in the workspace")
        };
        let (result, report) = actions.run(&write, grant, &Cancel::default());
        assert_eq!(
            result,
            ToolResult::ran(
                "t1",
                r"The file D:\p\ws\unread.txt has been updated successfully. (file state is current in your context — no need to Read it back)",
                None
            )
        );
        assert!(matches!(report, Report::Ran { .. }), "{report:?}");
        drop(actions);
        assert_eq!(memory.files[&file], b"new\n");
    }

    /// fixtures/authorization/bash-prompt-amend-120x40.json: No with the user's words refuses the
    /// call with them as the reason, and the Turn goes on at once with no interruption; Yes with
    /// words runs the call and sends them after its result, in the same message.
    #[test]
    fn an_amended_answer_sends_the_users_words_with_the_result() {
        let said =
            "The user doesn't want to proceed with this tool use. The tool use was rejected \
                    (eg. if it was a file edit, the new_string was NOT written to the file). To \
                    tell you how to proceed, the user said:\nUse marker2 instead.";
        let cases = [
            (
                Answer::NoWith("Use marker2 instead.".into()),
                vec![Content::ToolResult(ToolResult::not_run("t1", said))],
                0,
            ),
            (
                Answer::YesWith("Then report the path.".into()),
                vec![
                    Content::ToolResult(ToolResult::ran("t1", bash::NO_OUTPUT, Some(false))),
                    Content::Text("Then report the path.".into()),
                ],
                1,
            ),
        ];
        for (answer, results, ran) in cases {
            let mut memory = Memory::default();
            let mut actions = answering(Policy::default(), &mut memory);
            let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
            let mut replies = vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::ToolUse(bash)], "tool_use"),
            ];
            let mut sent = Vec::new();
            let turn = run_turn(
                &mut actions,
                &[Message::User("Make it.".into())],
                &mut |messages| {
                    sent.push(messages.to_vec());
                    Ok(replies.pop().unwrap())
                },
                &mut |_, _| answer.clone(),
                &mut |_| {},
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            assert!(!turn.stopped, "{answer:?}");
            assert_eq!(sent.len(), 2, "{answer:?}");
            assert_eq!(sent[1].last(), Some(&Message::UserBlocks(results)));
            drop(actions);
            assert_eq!(memory.commands.len(), ran, "{answer:?}");
        }
    }

    /// A clear keeps every grant of the Session, as the comparator does. This test expected the
    /// folders of the launch and of a prompt's choice, and the read rule, to be dropped, which no
    /// fixture held; the pinned 2.1.337, measured on 2026-12-14 (ticket 34's comment of that day),
    /// keeps the `--add-dir` folder, the folders of the Bash and Write prompts' choices and of
    /// /add-dir, the read rule of the Read prompt's choice and the mode its Write choice set.
    #[test]
    #[cfg(windows)]
    fn clear_keeps_the_sessions_grants() {
        let mut base = places();
        let configured = PathBuf::from(r"D:\q\configured");
        base.working.push(configured.clone());
        let [launched, bash_folder, write_folder, edits_folder] =
            ["launched", "bash", "write", "edits"].map(|name| Path::new(r"D:\q").join(name));
        let read = call("read", "Read", r#"{"file_path":"D:\\q\\read\\a.txt"}"#);
        let bash = call("bash", "Bash", r#"{"command":"echo marker"}"#);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), base, &mut memory);
        assert!(actions.grant_directory(launched.clone()));
        actions
            .judged()
            .accept(&Offer::Directory(bash_folder.clone()));
        actions
            .judged()
            .accept(&Offer::SessionFolder(write_folder.clone()));
        actions
            .judged()
            .accept(&Offer::AcceptEditsIn(edits_folder.clone()));
        actions
            .judged()
            .accept(&Offer::ReadFolder(PathBuf::from(r"D:\q\read")));
        actions
            .judged()
            .accept(&Offer::Rule(Rule::parse("Bash(echo marker)").unwrap()));
        let before = actions.places();
        assert_eq!(
            before.additional(),
            [
                configured,
                launched,
                bash_folder,
                write_folder,
                edits_folder
            ]
        );
        actions.clear_session();
        assert_eq!(actions.places(), before);
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        assert!(matches!(actions.check(&read), Check::Run(_)));
        assert!(matches!(actions.check(&bash), Check::Run(_)));
    }

    /// A path inside the workspace that leads outside through a link or a junction is judged by
    /// where it leads too, so it asks as an outside read does, naming the path asked for; a link
    /// that stays inside, or a workspace reached through a link, does not ask. Glob and Grep judge
    /// the folder they search the same way.
    #[test]
    #[cfg(windows)]
    fn an_indirect_path_does_not_widen_the_working_directories() {
        let mut memory = Memory {
            links: vec![
                (PathBuf::from(r"D:\p\ws\out"), PathBuf::from(r"D:\q\secret")),
                (PathBuf::from(r"D:\p\ws\in"), PathBuf::from(r"D:\p\ws\src")),
            ],
            ..Memory::default()
        };
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let read = |path: &str| call("t1", "Read", &format!(r#"{{"file_path": {path:?}}}"#));
        let Check::Ask(question) = actions.check(&read(r"D:\p\ws\out\key.txt")) else {
            panic!("a read through the link asks")
        };
        assert_eq!(
            question.ask,
            Ask::Read(PathBuf::from(r"D:\p\ws\out\key.txt"))
        );
        assert_eq!(
            question.offer,
            Offer::ReadFolder(PathBuf::from(r"D:\p\ws\out"))
        );
        assert_eq!(
            actions.check(&read(r"D:\p\ws\in\a.txt")),
            Check::Run(Grant::Workspace)
        );
        let glob = call(
            "t2",
            "Glob",
            r#"{"pattern": "*", "path": "D:\\p\\ws\\out"}"#,
        );
        assert!(matches!(actions.check(&glob), Check::Ask(_)));
        let grep = call("t3", "Grep", r#"{"pattern": "x", "path": "..\\other"}"#);
        let Check::Ask(question) = actions.check(&grep) else {
            panic!("a search outside asks")
        };
        assert_eq!(question.ask, Ask::Read(PathBuf::from(r"D:\p\other")));
        let inside = call("t4", "Grep", r#"{"pattern": "x"}"#);
        assert_eq!(actions.check(&inside), Check::Run(Grant::Workspace));
    }

    /// Read, Grep and Glob read the running Session's own saved tool results without the
    /// outside question, in every mode, in the shell and in print mode; another Session's
    /// folder, the journal beside it, a `..` out of it and a link in it that leads out still ask,
    /// a deny rule still denies and an ask rule still asks; a Write, an Edit and a command naming
    /// the folder get the answer they get without the allowance.
    #[test]
    #[cfg(windows)]
    fn a_session_reads_its_own_saved_tool_results() {
        let project = r"D:\prof\projects\key";
        let own = PathBuf::from(format!(r"{project}\s1\tool-results"));
        let saved = own.join("b1.txt");
        let other = PathBuf::from(format!(r"{project}\s2\tool-results\b1.txt"));
        let fresh = || Memory {
            files: HashMap::from([
                (saved.clone(), b"saved\n".to_vec()),
                (other.clone(), b"other\n".to_vec()),
            ]),
            folders: own_levels(&own),
            links: vec![(own.join("out"), PathBuf::from(r"D:\q\secret"))],
            ..Memory::default()
        };
        let quoted = |path: &Path| serde_json::to_string(&path.to_string_lossy()).unwrap();
        let read = |path: &Path| {
            call(
                "r",
                "Read",
                &format!(r#"{{"file_path": {}}}"#, quoted(path)),
            )
        };
        let search = |tool: &str, path: &Path| {
            let input = format!(r#"{{"pattern": "s", "path": {}}}"#, quoted(path));
            call("s", tool, &input)
        };
        let journal = PathBuf::from(format!(r"{project}\s1.jsonl"));
        let escape = PathBuf::from(format!(r"{project}\s1\tool-results\..\..\s1.jsonl"));
        for interactive in [false, true] {
            for mode in [
                Mode::Default,
                Mode::AcceptEdits,
                Mode::Plan,
                Mode::DontAsk,
                Mode::BypassPermissions,
            ] {
                let mut memory = fresh();
                let mut actions = Actions::new(Policy::default(), places(), &mut memory);
                if interactive {
                    actions = actions.for_client(ClientCapabilities::all(), Entrypoint::Shell);
                }
                actions.set_session("s1", own.clone());
                actions.set_mode(mode);
                let allowed = match mode {
                    Mode::BypassPermissions => Grant::Mode,
                    _ => Grant::Workspace,
                };
                for call in [
                    read(&saved),
                    search("Grep", &own),
                    search("Grep", &saved),
                    search("Glob", &own),
                ] {
                    assert_eq!(
                        actions.check(&call),
                        Check::Run(allowed),
                        "{mode:?} {call:?}"
                    );
                }
                if mode == Mode::BypassPermissions {
                    continue;
                }
                for path in [
                    &other,
                    &other.parent().unwrap().to_path_buf(),
                    &journal,
                    &own.parent().unwrap().to_path_buf(),
                    &escape,
                    &own.join(r"out\key.txt"),
                ] {
                    let check = actions.check(&read(path));
                    let refused = match mode {
                        Mode::DontAsk => matches!(check, Check::ModeDenied(_)),
                        _ => matches!(
                            check,
                            Check::Ask(Question {
                                ask: Ask::Read(_),
                                ..
                            })
                        ),
                    };
                    assert!(refused, "{mode:?} {path:?}: {check:?}");
                }
            }
        }

        // The rules still hold.
        for (deny, ask) in [(true, false), (false, true)] {
            let rule = vec![Rule::parse("Read(//d/prof/**)").unwrap()];
            let settings = permission::SourceSettings {
                deny: if deny { rule.clone() } else { Vec::new() },
                ask: if ask { rule } else { Vec::new() },
                ..Default::default()
            };
            let policy = Policy::new(&Launch::default(), &[(Source::User, &settings)], true);
            let mut memory = fresh();
            let mut actions = Actions::new(policy, places(), &mut memory);
            actions.set_session("s1", own.clone());
            let check = actions.check(&read(&saved));
            match deny {
                true => assert!(
                    matches!(check, Check::Refuse(_, Report::Denied)),
                    "{check:?}"
                ),
                false => assert!(
                    matches!(check, Check::Ask(Question { ask: Ask::Rule, .. })),
                    "{check:?}"
                ),
            }
            let check = actions.check(&search("Grep", &own));
            match deny {
                true => assert!(
                    matches!(check, Check::Refuse(_, Report::Denied)),
                    "{check:?}"
                ),
                false => assert!(matches!(check, Check::Ask(_)), "{check:?}"),
            }
        }

        // A change or a command keeps the answer it gets without the allowance.
        let changes = [
            call(
                "w",
                "Write",
                &format!(
                    r#"{{"file_path": {}, "content": "x\n"}}"#,
                    quoted(&own.join("new.txt"))
                ),
            ),
            call(
                "e",
                "Edit",
                &format!(
                    r#"{{"file_path": {}, "old_string": "saved", "new_string": "x"}}"#,
                    quoted(&saved)
                ),
            ),
            call(
                "b",
                "Bash",
                &format!(
                    r#"{{"command": {}}}"#,
                    quoted(Path::new(&format!("cat '{}'", saved.display())))
                ),
            ),
        ];
        for interactive in [false, true] {
            for call in &changes {
                let answer = |session: bool| {
                    let mut memory = fresh();
                    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
                    if interactive {
                        actions = actions.for_client(ClientCapabilities::all(), Entrypoint::Shell);
                    }
                    if session {
                        actions.set_session("s1", own.clone());
                    }
                    let check = actions.check(call);
                    assert!(!matches!(check, Check::Run(_)), "{call:?}: {check:?}");
                    check
                };
                assert_eq!(answer(true), answer(false), "{call:?}");
            }
        }

        // Only `{sessionId}/tool-results` of the Session's own identifier is its own.
        let mut memory = fresh();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_session("s2", own.clone());
        assert!(matches!(actions.check(&read(&saved)), Check::Ask(_)));
    }

    /// `own` and the three folders above it, up to `projects`.
    #[cfg(windows)]
    fn own_levels(own: &Path) -> Vec<PathBuf> {
        own.ancestors().take(4).map(Path::to_path_buf).collect()
    }

    /// The own folder holds only where it resolves to the resolved `projects` folder joined with
    /// the same three names: a junction at `tool-results`, at `{sessionId}` or at the project key
    /// grants nothing. A missing target is judged by its nearest existing ancestor, so one behind
    /// a link that leads out asks, while a missing file in the folder, or in a folder not made
    /// yet, does not. Grep and Glob given a place above the folder ask, and a Session identifier
    /// with `..` or a separator has no own folder.
    #[test]
    #[cfg(windows)]
    fn a_link_at_or_above_the_own_folder_grants_nothing() {
        let project = PathBuf::from(r"D:\prof\projects\key");
        let session = project.join("s1");
        let own = session.join("tool-results");
        let saved = own.join("b1.txt");
        let secret = PathBuf::from(r"D:\q\secret");
        let memory = |folders: Vec<PathBuf>, links: Vec<(PathBuf, PathBuf)>, missing| Memory {
            files: HashMap::from([(saved.clone(), b"saved\n".to_vec())]),
            folders,
            links,
            missing,
            ..Memory::default()
        };
        let linked = |link: &Path| {
            memory(
                own_levels(&own),
                vec![(link.into(), secret.clone())],
                vec![],
            )
        };
        let quoted = |path: &Path| serde_json::to_string(&path.to_string_lossy()).unwrap();
        let read = |path: &Path| {
            let input = format!(r#"{{"file_path": {}}}"#, quoted(path));
            call("r", "Read", &input)
        };
        let search = |tool: &str, path: &Path| {
            let input = format!(r#"{{"pattern": "s", "path": {}}}"#, quoted(path));
            call("s", tool, &input)
        };
        let check = |mut memory: Memory, id: &str, folder: &Path, mode: Mode, call: &ToolUse| {
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            actions.set_session(id, folder.to_path_buf());
            actions.set_mode(mode);
            actions.check(call)
        };
        let asks = |check: Check, mode: Mode, call: &ToolUse| match (mode, check) {
            (Mode::DontAsk, Check::ModeDenied(_)) => {}
            (Mode::Default, Check::Ask(question)) => {
                match (&question.ask, call.text("file_path")) {
                    (Ask::Read(asked), Some(path)) => assert_eq!(asked, Path::new(path)),
                    (Ask::Read(_), None) => {}
                    (ask, _) => panic!("{call:?}: {ask:?}"),
                }
            }
            (mode, check) => panic!("{mode:?} {call:?}: {check:?}"),
        };
        let glob_above = call(
            "g",
            "Glob",
            &serde_json::json!({"pattern": format!(r"{}\**\*.txt", session.display())}).to_string(),
        );
        for mode in [Mode::Default, Mode::DontAsk] {
            let base = || memory(own_levels(&own), vec![], vec![]);
            // The plain folder holds, an existing file and a missing one alike.
            for call in [
                read(&saved),
                read(&own.join("gone.txt")),
                search("Grep", &own),
            ] {
                let ran = check(base(), "s1", &own, mode, &call);
                assert_eq!(ran, Check::Run(Grant::Workspace), "{mode:?} {call:?}");
            }
            // A junction at each level below `projects`.
            for link in [&own, &session, &project] {
                for call in [read(&saved), search("Grep", &own), search("Glob", &own)] {
                    asks(check(linked(link), "s1", &own, mode, &call), mode, &call);
                }
            }
            // A missing target behind a link inside the folder.
            let out = own.join("out");
            let gone = out.join("missing.txt");
            let behind = || {
                memory(
                    own_levels(&own),
                    vec![(out.clone(), secret.clone())],
                    vec![gone.clone()],
                )
            };
            let call = read(&gone);
            asks(check(behind(), "s1", &own, mode, &call), mode, &call);
            // The own folder not made yet: a file in it is missing, unless `{sessionId}` leads out.
            let fresh = own.join("new.txt");
            let levels = own_levels(&own)[1..].to_vec();
            let call = read(&fresh);
            let ran = check(
                memory(levels.clone(), vec![], vec![]),
                "s1",
                &own,
                mode,
                &call,
            );
            assert_eq!(ran, Check::Run(Grant::Workspace), "{mode:?}");
            let away = memory(
                levels,
                vec![(session.clone(), secret.clone())],
                vec![fresh.clone(), own.clone()],
            );
            asks(check(away, "s1", &own, mode, &call), mode, &call);
            // A place above the folder: the target itself must be inside it.
            for call in [
                search("Grep", &session),
                search("Glob", &session),
                search("Grep", &project),
                glob_above.clone(),
            ] {
                asks(check(base(), "s1", &own, mode, &call), mode, &call);
            }
            // An identifier with `..` or a separator.
            let dotted = project.join(r"..\tool-results");
            for (id, folder) in [("..", &dotted), (r"key\s1", &own), ("..", &own)] {
                let call = read(&saved);
                asks(check(base(), id, folder, mode, &call), mode, &call);
            }
        }
    }

    /// grep-glob-default-mode-120x40.json, remember. Either search offers the same Read
    /// grant. It adds no working directory and covers neither a sibling nor a fresh launch.
    #[test]
    #[cfg(windows)]
    fn grep_glob_default_mode_grants_only_the_read_folder() {
        let folder = PathBuf::from(r"D:\p\outside");
        let searches = ["Grep", "Glob"]
            .map(|tool| call("s", tool, r#"{"pattern":"x","path":"D:\\p\\outside"}"#));
        let read = call("r", "Read", r#"{"file_path":"D:\\p\\outside\\a.txt"}"#);
        let other = call("o", "Glob", r#"{"pattern":"*","path":"D:\\p\\other"}"#);
        let mut memory = Memory::default();
        memory.folders.push(folder.clone());
        for search in &searches {
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let Check::Ask(question) = actions.check(search) else {
                panic!("an outside search asks")
            };
            assert_eq!(question.offer, Offer::ReadFolder(folder.clone()));
            let grant = Grant::Rule(Source::Session);
            assert_eq!(actions.judged().accept(&question.offer), (grant, None));
            for call in [&searches[0], &searches[1], &read] {
                assert_eq!(actions.check(call), Check::Run(grant));
            }
            assert!(actions.advertised().is_empty());
            assert!(matches!(actions.check(&other), Check::Ask(_)));
        }
    }

    /// A Unix folder name can include glob characters that would grant other folders too.
    #[cfg(unix)]
    #[test]
    fn read_folders_with_glob_characters_only_offer_one_time_access() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        for folder in ["/d/p/out*", "/d/p/o?t"] {
            let input = serde_json::json!({"file_path": format!("{folder}/a.txt")});
            let read = call("t", "Read", &input.to_string());
            let Check::Ask(question) = actions.check(&read) else {
                panic!("an outside read asks")
            };
            assert_eq!(question.offer, Offer::Nothing);
        }
    }

    /// The read prompt's second choice lets the Session read the folder without asking again;
    /// a read an ask rule matches offers acceptEdits, then Yes and No only once it is on.
    #[test]
    #[cfg(windows)]
    fn the_read_prompts_choices_grant_the_folder_or_accept_edits() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let outside = call("t1", "Read", r#"{"file_path": "D:\\p\\notes\\a.txt"}"#);
        let Check::Ask(question) = actions.check(&outside) else {
            panic!("an outside read asks")
        };
        assert_eq!(
            actions.judged().accept(&question.offer).0,
            Grant::Rule(Source::Session)
        );
        assert_eq!(
            actions.check(&outside),
            Check::Run(Grant::Rule(Source::Session))
        );
        let elsewhere = call("t2", "Read", r#"{"file_path": "D:\\p\\other\\a.txt"}"#);
        assert!(matches!(actions.check(&elsewhere), Check::Ask(_)));

        let settings = permission::SourceSettings {
            ask: vec![Rule::parse("Read(src/**)").unwrap()],
            ..Default::default()
        };
        let policy = Policy::new(&Launch::default(), &[(Source::User, &settings)], true);
        let mut memory = Memory::default();
        let mut actions = Actions::new(policy, places(), &mut memory);
        let source = call("t3", "Read", r#"{"file_path": "D:\\p\\ws\\src\\a.txt"}"#);
        let Check::Ask(question) = actions.check(&source) else {
            panic!("an ask rule asks")
        };
        assert_eq!(question.offer, Offer::AcceptEdits);
        actions.judged().accept(&question.offer);
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        let Check::Ask(question) = actions.check(&source) else {
            panic!("the ask rule still asks")
        };
        assert_eq!(question.offer, Offer::Nothing);
    }

    /// Grep's paging inputs must be whole numbers of 0 or more, with the comparator's message;
    /// Read's offset and limit fail the schema when they are not.
    #[test]
    fn number_inputs_are_checked_before_the_call() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let grep = call("t1", "Grep", r#"{"pattern": "x", "head_limit": -1}"#);
        assert_eq!(
            actions.check(&grep),
            Check::Refuse(
                ToolResult::not_run(
                    "t1",
                    "<tool_use_error>head_limit must be a whole number of 0 or more, got -1. \
                     Pass 0 for unlimited.</tool_use_error>"
                ),
                Report::Refused
            )
        );
        let paged = call(
            "t2",
            "Grep",
            r#"{"pattern": "x", "offset": "2", "head_limit": 0}"#,
        );
        assert_eq!(actions.check(&paged), Check::Run(Grant::Workspace));
        let read = call(
            "t3",
            "Read",
            r#"{"file_path": "D:\\p\\ws\\a.txt", "limit": 0}"#,
        );
        assert!(matches!(
            actions.check(&read),
            Check::Refuse(result, Report::Refused) if result.content.contains("InputValidationError")
        ));
    }

    /// Outside the Workspace, Edit and Write require a prior Read. Approve a single
    /// Read at a time so the folder itself stays outside the Session's grants.
    #[test]
    #[cfg(windows)]
    fn read_refusals_preserve_edit_and_write_state() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        for name in ["large.txt", "image.bmp"] {
            let path = Path::new(r"D:\p\outside").join(name);
            let mut bytes = b"first\n".to_vec();
            if name == "large.txt" {
                bytes.resize(256 * 1024 + 1, b'x');
            }
            actions.effects.write(&path, &bytes).unwrap();
            let read = call(
                "r",
                "Read",
                &serde_json::json!({"file_path": path}).to_string(),
            );
            let changes = [
                call(
                    "e",
                    "Edit",
                    &serde_json::json!({
                        "file_path": path, "old_string": "first", "new_string": "last"
                    })
                    .to_string(),
                ),
                call(
                    "w",
                    "Write",
                    &serde_json::json!({"file_path": path, "content": "new"}).to_string(),
                ),
            ];
            let once = Grant::Rule(Source::Session);
            let cancel = Cancel::default();
            let before = actions.judged().clone();
            let (result, report) = match actions.check(&read) {
                Check::Ask(_) => actions.run(&read, once, &cancel),
                Check::Refuse(result, report) => (result, report),
                other => panic!("{other:?}"),
            };
            assert_eq!(report, Report::Refused, "{name}");
            assert_eq!(*actions.judged(), before, "{name}");
            assert!(result.content.contains(if name == "large.txt" {
                "exceeds maximum allowed size"
            } else {
                "a binary .bmp file"
            }));
            for change in &changes {
                assert_eq!(
                    actions.check(change),
                    Check::Refuse(
                        ToolResult::not_run(
                            &change.id,
                            format!("<tool_use_error>{NOT_READ}</tool_use_error>")
                        ),
                        Report::Refused,
                    )
                );
            }
            if name == "large.txt" {
                let mut retry = read.clone();
                retry.input.insert("limit".into(), 1.into());
                assert_eq!(actions.run(&retry, once, &cancel).0.content, "1\tfirst");
                assert_eq!(actions.run(&read, once, &cancel).1, Report::Refused);
                for change in &changes {
                    assert!(matches!(actions.check(change), Check::Ask(_)));
                }
                bytes.push(b'y');
                actions.effects.write(&path, &bytes).unwrap();
                assert_eq!(actions.run(&read, once, &cancel).1, Report::Refused);
                for change in &changes {
                    assert!(
                        matches!(actions.check(change), Check::Refuse(result, Report::Refused)
                        if result.content.contains(CHANGED_SINCE_READ))
                    );
                }
            }
        }
    }

    /// Read's validateInput checks the extension, and J2t passes the byte cap to iht only
    /// without a line limit. Neither error reaches J2t's readFileState update
    /// (chunk-apeq4vjx.js, chunk-z262zky7.js CW and chunk-m10az2rm.js).
    #[test]
    #[cfg(windows)]
    fn read_errors_leave_the_file_unread() {
        let mut memory = Memory::default();
        let large = PathBuf::from(r"D:\p\ws\large.txt");
        let binary = PathBuf::from(r"D:\p\ws\archive.ZIP");
        let mut bytes = vec![b'x'; 256 * 1024 + 1];
        bytes[..2].copy_from_slice(b"a\n");
        memory.files.insert(large.clone(), bytes);
        memory.files.insert(binary.clone(), b"text".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let mut run = |input| {
            let read = call("t1", "Read", input);
            actions.run(&read, Grant::Workspace, &Cancel::default())
        };
        let (result, report) = run(r#"{"file_path":"archive.ZIP"}"#);
        assert_eq!(report, Report::Refused);
        assert!(result.content.contains("a binary .zip file"));
        let (result, report) = run(r#"{"file_path":"large.txt","offset":2}"#);
        assert_eq!(report, Report::Refused);
        assert!(result.content.starts_with("File content (256KB) exceeds"));
        assert!(!actions.was_read(&binary));
        assert!(!actions.was_read(&large));

        let read = call("t1", "Read", r#"{"file_path":"large.txt","limit":1}"#);
        let (result, _) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(result, ToolResult::ran("t1", "1\ta", None));
    }

    /// A Read of a folder or of a missing file gives the comparator's texts as error results,
    /// a picture an image, and the offset and limit select lines.
    #[test]
    #[cfg(windows)]
    fn a_read_returns_lines_an_image_or_the_measured_errors() {
        let mut memory = Memory::default();
        memory.files.insert(
            PathBuf::from(r"D:\p\ws\a.txt"),
            b"one\ntwo\nthree\n".to_vec(),
        );
        memory.files.insert(
            PathBuf::from(r"D:\p\ws\p.png"),
            b"\x89PNG\r\n\x1a\n".to_vec(),
        );
        memory.folders.push(PathBuf::from(r"D:\p\ws\adir"));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let read = |input: &str| call("t1", "Read", input);
        let run = |actions: &mut Actions<&mut Memory>, input: &str| {
            actions
                .run(&read(input), Grant::Workspace, &Cancel::default())
                .0
        };
        let lines = run(
            &mut actions,
            r#"{"file_path": "D:\\p\\ws\\a.txt", "offset": 2, "limit": 1}"#,
        );
        assert_eq!(lines, ToolResult::ran("t1", "2\ttwo", None));
        let folder = run(&mut actions, r#"{"file_path": "D:\\p\\ws\\adir"}"#);
        assert_eq!(
            folder,
            ToolResult::not_run(
                "t1",
                r"EISDIR: illegal operation on a directory, read 'D:\p\ws\adir'"
            )
        );
        let missing = run(&mut actions, r#"{"file_path": "D:\\p\\ws\\no.txt"}"#);
        assert_eq!(
            missing,
            ToolResult::not_run(
                "t1",
                r"File does not exist. Note: your current working directory is D:\p\ws."
            )
        );
        let picture = run(&mut actions, r#"{"file_path": "D:\\p\\ws\\p.png"}"#);
        assert_eq!(picture.content, "");
        assert_eq!(
            picture.image.map(|image| image.media_type),
            Some("image/png".to_owned())
        );
    }

    /// fixtures/authorization/prompt-choice-wrap-120x40-80x24.json: for a single command whose
    /// first two words are plain command/subcommand words (`{w1} {w2} --probe`), choice 2 offers
    /// and saves the two-word prefix `Bash({w1} {w2} *)`, while the folder cases keep their folder
    /// offer up to 160 characters and fall back to `Bash(mkdir *)` past it. Unmeasured shapes (one
    /// word, flag as second word, compound command, path in first or second word) keep Ryuzi's
    /// existing first-word rule. The saved two-word rule covers the same two words and does not
    /// cover a different second word or the same two words inside a compound command.
    #[test]
    fn choice_two_offers_the_measured_two_word_bash_prefix_and_bounds_what_it_covers() {
        let words = |w1: usize, w2: usize| {
            (
                format!("c08wrap-{}", "a".repeat(w1 - 8)),
                format!("sub-{}", "b".repeat(w2 - 4)),
            )
        };
        // All six rule cases of prompt-choice-wrap-120x40-80x24.json.
        for (l1, l2) in [(40, 40), (40, 41), (41, 41), (48, 49), (20, 21)] {
            let (w1, w2) = words(l1, l2);
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let cmd = call(
                "t1",
                "Bash",
                &format!(r#"{{"command": "{w1} {w2} --probe"}}"#),
            );
            let Check::Ask(question) = actions.check(&cmd) else {
                panic!("command needs approval")
            };
            assert_eq!(
                question.offer,
                Offer::Rule(Rule::parse(&format!("Bash({w1} {w2} *)")).unwrap())
            );
        }

        // Folder cases of prompt-choice-wrap-120x40-80x24.json: folder114, folder160, folder161,
        // and bash80-L30/L36/L44 keep their folder choice up to 160 chars and Bash(mkdir *) past it.
        let root = PathBuf::from(format!(r"D:\{}\ws", "p".repeat(27)));
        for (d_len, over_cap) in [(80, false), (126, false), (127, true)] {
            let mut memory = Memory::default();
            let places = Places {
                working: vec![root.clone()],
                home: None,
            };
            let mut actions = Actions::new(Policy::default(), places, &mut memory);
            let d = "d".repeat(d_len);
            let mkdir = call(
                "t1",
                "Bash",
                &format!(r#"{{"command": "mkdir -p {d}/marker"}}"#),
            );
            let Check::Ask(question) = actions.check(&mkdir) else {
                panic!("mkdir needs approval")
            };
            match over_cap {
                false => assert_eq!(question.offer, Offer::Directory(root.join(&d))),
                true => assert_eq!(
                    question.offer,
                    Offer::Rule(Rule::parse("Bash(mkdir *)").unwrap())
                ),
            }
        }
        for root_len in [30usize, 36, 44] {
            let ws = PathBuf::from(format!(r"D:\{}\ws", "p".repeat(root_len - 3)));
            let mut memory = Memory::default();
            let places = Places {
                working: vec![ws.clone()],
                home: None,
            };
            let mut actions = Actions::new(Policy::default(), places, &mut memory);
            let mkdir = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
            let Check::Ask(question) = actions.check(&mkdir) else {
                panic!("mkdir marker needs approval")
            };
            assert_eq!(question.offer, Offer::Directory(ws));
        }

        // Unmeasured shapes leave Ryuzi's existing first-word rule unchanged.
        for (command, expected) in [
            ("c08wrap", "Bash(c08wrap *)"),
            ("ping -n 1 127.0.0.1", "Bash(ping *)"),
            ("c08wrap --probe", "Bash(c08wrap *)"),
            ("c08wrap sub --probe && other", "Bash(c08wrap *)"),
            ("echo ok && c08wrap sub --probe", "Bash(c08wrap *)"),
            ("./c08wrap sub --probe", "Bash(./c08wrap *)"),
            ("c08wrap dir/sub --probe", "Bash(c08wrap *)"),
            ("c08wrap dir\\sub --probe", "Bash(c08wrap *)"),
            ("c08wrap script.py --probe", "Bash(c08wrap *)"),
        ] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let input = serde_json::json!({ "command": command }).to_string();
            let cmd = call("t1", "Bash", &input);
            let Check::Ask(question) = actions.check(&cmd) else {
                panic!("{command} needs approval")
            };
            assert_eq!(
                question.offer,
                Offer::Rule(Rule::parse(expected).unwrap()),
                "{command}"
            );
        }

        // Once saved, the two-word rule allows the same two words and does not allow a different
        // second word or the same two words inside a compound command.
        let (w1, w2) = words(40, 40);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let probe = call(
            "t1",
            "Bash",
            &format!(r#"{{"command": "{w1} {w2} --probe"}}"#),
        );
        let Check::Ask(question) = actions.check(&probe) else {
            panic!("probe needs approval")
        };
        let (grant, added) = judged(&actions.judgement()).accept(&question.offer);
        assert_eq!(grant, Grant::Rule(crate::domain::permission::Source::Local));
        assert!(added.is_none());

        assert_eq!(
            actions.check(&probe),
            Check::Run(Grant::Rule(crate::domain::permission::Source::Local))
        );
        let other_flag = call(
            "t2",
            "Bash",
            &format!(r#"{{"command": "{w1} {w2} --other"}}"#),
        );
        assert_eq!(
            actions.check(&other_flag),
            Check::Run(Grant::Rule(crate::domain::permission::Source::Local))
        );
        for uncovered in [
            format!("{w1} other --probe"),
            format!("{w1} {w2}x --probe"),
            format!("{w1} {w2} --probe && other-cmd"),
            format!("other-cmd && {w1} {w2} --probe"),
            format!("{w1} {w2} --probe; other-cmd"),
            format!("{w1} {w2} --probe && {w1} other --probe"),
        ] {
            let cmd = call("t3", "Bash", &format!(r#"{{"command": "{uncovered}"}}"#));
            assert!(
                matches!(actions.check(&cmd), Check::Ask(_)),
                "saved two-word rule must not cover {uncovered:?}"
            );
        }
    }

    /// Without a workspace to judge calls against, no tool is offered and every call is refused.
    #[test]
    fn without_a_workspace_no_tool_is_offered() {
        let mut memory = Memory::default();
        let empty = Places {
            working: vec![PathBuf::new()],
            home: None,
        };
        let mut actions = Actions::new(Policy::default(), empty, &mut memory);
        assert!(actions.offered().is_empty());
        let read = call("t1", "Read", r#"{"file_path": "D:\\p\\ws\\a.txt"}"#);
        assert!(matches!(
            actions.check(&read),
            Check::Refuse(_, Report::Refused)
        ));
    }
}
