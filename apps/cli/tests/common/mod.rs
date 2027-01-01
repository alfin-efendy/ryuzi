// Each test crate uses its own part of these helpers.
#![allow(dead_code)]

#[cfg(windows)]
pub mod accounts;
pub mod fetch;
pub mod help;
pub mod json;
pub mod live;
pub mod mock;
pub mod plugin;
#[cfg(windows)]
pub mod shell;
pub mod tools;
#[cfg(windows)]
pub mod waits;
#[cfg(windows)]
pub mod worktree;

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use json::Json;

/// A loopback port that refuses every connection while the returned pair lives: the server end of
/// a connection the test holds, with its listener closed. The system hands a port in use to no
/// other socket that binds port 0, as the mocks of the same run do. A port taken and closed again
/// is free for them: one was handed out again within some 13,000 binds. The client end is no
/// substitute: on Linux, a connection to its port can take that same port as its source, and then
/// connects to itself.
pub fn held_refused_port() -> (u16, TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    (server.local_addr().unwrap().port(), client, server)
}

/// Whether a connection to `port` on loopback is refused.
pub fn refused(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port))
        .is_err_and(|error| error.kind() == ErrorKind::ConnectionRefused)
}

/// The Model ID Ryuzi sends for a family where the comparator's request names `recorded`: the
/// recordings' `sonnet` is Sonnet 5.5, Ryuzi's the newest Sonnet (ADR 0099). No recorded case names
/// that Model by its ID, and a recorded `opus` is the family of the main conversation's Model.
pub fn family_model(recorded: &str) -> &str {
    match recorded {
        "claude-sonnet-5-5" => "claude-sonnet-5-6",
        other => other,
    }
}

/// Initial definitions in fixtures/context/tool-search-select-print.json, restricted to Ryuzi.
/// Skill is eager in fixtures/extensions/skill-tool-print.json, even with no listed skill.
/// fixtures/background/subagent-offer-print.json offers Agent first,
/// fixtures/background/list-agents-command-120x40.json ListAgents directly, and Workflow between
/// ToolSearch and Write (fixtures/background/workflow-inline-print.json, wf-quick).
pub const OFFERED: [&str; 12] = [
    "Agent",
    "Bash",
    "Edit",
    "Glob",
    "Grep",
    "ListAgents",
    "Read",
    "ScheduleWakeup",
    "Skill",
    "ToolSearch",
    "Workflow",
    "Write",
];
/// The tools a Session and its sub-agents have besides Read, and besides Agent and Workflow,
/// which start them: with these denied, a type whose own list takes Read and Agent is left none.
pub const ALL_BUT_READ: &str = concat!(
    "Bash,Edit,Glob,Grep,Skill,Write,EnterWorktree,ExitWorktree,NotebookEdit,TaskStop,",
    "WebFetch,WebSearch,ListAgents,SendMessage,Monitor,",
    "CronCreate,CronDelete,CronList"
);

/// A foreground sub-agent's offer in fixtures/background/subagent-run-print.json (run-2, request
/// 2), restricted to Ryuzi: Agent too, below the spawn depth limit
/// (f12-background-and-delegated-work/02), and ListAgents, but no Workflow, which only the main
/// conversation is offered (f12-background-and-delegated-work/43). A background sub-agent is
/// offered no ListAgents (run-1, request 3; fixtures/background/list-agents-command-120x40.json,
/// expected.requests.subagentTools).
pub const SUBAGENT_OFFERED: [&str; 10] = [
    "Agent",
    "Bash",
    "Edit",
    "Glob",
    "Grep",
    "ListAgents",
    "Read",
    "Skill",
    "ToolSearch",
    "Write",
];
/// First main request in fixtures/background/subagent-run-120x40.json and
/// fixtures/authorization/ask-user-question-single-and-other-120x40.json, restricted to Ryuzi,
/// and Workflow between ToolSearch and Write, as workflow-shell-120x40.json's shell offers it
/// (f12-background-and-delegated-work/53).
pub const SHELL_OFFERED: [&str; 13] = [
    "Agent",
    "AskUserQuestion",
    "Bash",
    "Edit",
    "Glob",
    "Grep",
    "ListAgents",
    "Read",
    "ScheduleWakeup",
    "Skill",
    "ToolSearch",
    "Workflow",
    "Write",
];

/// Print mode's deferred tools in fixtures/context/tool-search-select-print.json, restricted to
/// Ryuzi, with EnterWorktree and ExitWorktree (worktree-tools-print.json).
pub const ANNOUNCEMENT: &str = "The following deferred tools are now available via ToolSearch. Their schemas are NOT loaded — calling them directly will fail with InputValidationError. Use ToolSearch with query \"select:<name>[,<name>...]\" to load tool schemas before calling them:\nCronCreate\nCronDelete\nCronList\nEnterWorktree\nExitWorktree\nMonitor\nNotebookEdit\nSendMessage\nTaskStop\nWebFetch\nWebSearch";
/// fixtures/background/subagent-{offer-print,run-120x40}.json list agent types in the
/// environment. Ryuzi lists its built-in types before the deferred tools, in the recorded order
/// without the comparator's `claude` (fixtures/background/subagent-types-print.json), each with
/// Ryuzi's own description.
pub const AGENT_TYPES: &str = "Agent types the Agent tool can start:\n- Explore: For finding things fast without changing anything: files by name pattern, code by text or regular expression, and answers about how the code is laid out. Say in the prompt how thorough the search should be: quick, medium or very thorough. (Tools: All tools except Agent, ExitPlanMode, Edit, Write, NotebookEdit)\n- general-purpose: For a task of many steps that needs searching, reading and running commands: a question to research across the code, something to find, or a self-contained piece of work to carry out.\n- Plan: For designing how to carry out a task without changing anything: it studies the code, weighs the approaches and gives back a plan in steps with the files that matter most. (Tools: All tools except Agent, ExitPlanMode, Edit, Write, NotebookEdit)\n- statusline-setup: For setting up or changing the status line of the user's Ryuzi shell. (Tools: Read, Edit)";

/// The line of the built-in type `name` in [`AGENT_TYPES`].
pub fn agent_type_line(name: &str) -> &'static str {
    AGENT_TYPES
        .lines()
        .find(|line| line.starts_with(&format!("- {name}:")))
        .unwrap()
}

/// Deferred paragraph in fixtures/context/tool-search-120x40.json, restricted to Ryuzi.
/// EnterPlanMode and ExitPlanMode are deferred even in fixtures/authorization/plan-mode-120x40.json.
/// Monitor is the shell's too (fixtures/background/bg-monitor-tty-120x40.json, ADR 0092), and so
/// are EnterWorktree and ExitWorktree (worktree-shell-120x40.json, deferredTools).
pub const SHELL_ANNOUNCEMENT: &str = "The following deferred tools are now available via ToolSearch. Their schemas are NOT loaded — calling them directly will fail with InputValidationError. Use ToolSearch with query \"select:<name>[,<name>...]\" to load tool schemas before calling them:\nCronCreate\nCronDelete\nCronList\nEnterPlanMode\nEnterWorktree\nExitPlanMode\nExitWorktree\nMonitor\nNotebookEdit\nSendMessage\nTaskStop\nWebFetch\nWebSearch";

/// The announcement for a Model that is offered the four Task tools: another vendor's Model by
/// default (ADR 0059, a deliberate difference), or a Claude Model on the comparator's list.
pub fn with_tasks(announcement: &str) -> String {
    announcement.replace(
        "SendMessage\nTaskStop\n",
        "SendMessage\nTaskCreate\nTaskGet\nTaskList\nTaskStop\nTaskUpdate\n",
    )
}

pub fn select_all() -> String {
    mock::tool_use_script(
        "msg_select",
        "select",
        "ToolSearch",
        r#"{"query":"select:WebSearch,WebFetch,NotebookEdit,WebFetch,Unknown"}"#,
    )
}

/// fixtures/context/tool-search-select-print.json. Ryuzi sends text definitions instead
/// of references, then ordinary complete tools without a loading flag.
pub fn check_discovery(requests: &[Json]) {
    check_discovery_with(requests, &OFFERED);
}

pub fn check_discovery_with(requests: &[Json], offered: &[&str]) {
    let body = |index: usize| {
        serde_json::from_str::<serde_json::Value>(requests[index]["bodyUtf8"].str()).unwrap()
    };
    let first = body(0);
    let second = body(1);
    let names = |body: &serde_json::Value| {
        body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&first), offered);
    fn definition<'a>(body: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
        body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap()
    }
    let announcement = if offered.contains(&"AskUserQuestion") {
        SHELL_ANNOUNCEMENT
    } else {
        ANNOUNCEMENT
    };
    for request in [&first, &second] {
        let environment = &request["messages"][1];
        assert_eq!(environment["role"], "system");
        let content = &environment["content"];
        let text = content
            .as_str()
            .unwrap_or_else(|| content[0]["text"].as_str().unwrap());
        assert!(text.ends_with(&format!("\n\n{AGENT_TYPES}\n\n{announcement}")));
        assert_eq!(
            request
                .to_string()
                .matches("available via ToolSearch")
                .count(),
            1
        );
    }
    let fixture = fixture("context/tool-search-select-print.json");
    let schema = &fixture["cases"][0]["observed"]["definitions"]["ToolSearch"]["input_schema"];
    assert_eq!(
        definition(&first, "ToolSearch")["input_schema"],
        serde_json::from_str::<serde_json::Value>(&schema.to_text()).unwrap()
    );
    let mut loaded = offered.to_vec();
    loaded.extend(["NotebookEdit", "WebFetch", "WebSearch"]);
    loaded.sort_unstable();
    assert_eq!(names(&second), loaded);
    let result = &second["messages"].as_array().unwrap().last().unwrap()["content"][0];
    assert_eq!(result["tool_use_id"], "select");
    assert!(result.get("is_error").is_none());
    let mut lines = result["content"].as_str().unwrap().lines();
    assert_eq!(lines.next(), Some("<functions>"));
    for name in ["WebSearch", "WebFetch", "NotebookEdit"] {
        let tool = definition(&second, name);
        let line = lines
            .next()
            .unwrap()
            .strip_prefix("<function>")
            .unwrap()
            .strip_suffix("</function>")
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(line).unwrap(),
            serde_json::json!({
                "description":tool["description"],"name":tool["name"],"parameters":tool["input_schema"]
            })
        );
        assert_eq!(tool.as_object().unwrap().len(), 3);
    }
    assert_eq!(lines.collect::<Vec<_>>(), ["</functions>"]);
}

/// The observed directories, in the order `FreshDirs` keeps them.
pub const OBSERVED: [&str; 6] = ["workspace", "home", "config", "local", "roaming", "temp"];

/// The stdin of a process that is to read `input` and then the end: a pipe for the caller to write
/// `input` to, or, without any input, a pipe that is at its end from the start. On macOS that one
/// is the null device: there a new pipe is marked close-on-exec in a second step, and a process
/// that another test starts in between keeps its write end open, so that print mode waits three
/// seconds for an end of file and warns.
pub fn stdin_for(input: &[u8]) -> Stdio {
    if !input.is_empty() {
        return Stdio::piped();
    }
    if cfg!(target_os = "macos") {
        return Stdio::null();
    }
    let (reader, writer) = std::io::pipe().unwrap();
    drop(writer);
    reader.into()
}

/// Fresh workspace, home, profile, app data and temporary directories for one run of the
/// packaged binary, removed with everything in them when dropped.
pub struct FreshDirs {
    root: PathBuf,
    pub workspace: PathBuf,
    observed: [PathBuf; 6],
}

impl FreshDirs {
    pub fn new() -> FreshDirs {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let parent = test_root();
        let root = parent.join(format!("ryuzi-cli-{}-{run}-{nonce}", process::id()));
        fs::create_dir(&root).unwrap();
        let observed = OBSERVED.map(|name| {
            let path = root.join(name);
            fs::create_dir(&path).unwrap();
            path
        });
        FreshDirs {
            workspace: observed[0].clone(),
            root,
            observed,
        }
    }

    /// A directory for harness files beside, not inside, the observed directories.
    pub fn harness(&self) -> &Path {
        &self.root
    }

    /// The workspace as Git Bash spells it when /tmp is the test root: `/tmp/` and the path of the
    /// workspace below `test_root()`. A test process whose own keeper held the account's mount
    /// table (`keep_bash_tmp`) sees it so; when another Git Bash process held the table, `pwd`
    /// prints the drive form, `/d/...`, and a test that compares a path accepts both.
    pub fn workspace_in_bash_tmp(&self) -> String {
        let below = self.workspace.strip_prefix(test_root()).unwrap();
        format!("/tmp/{}", below.to_string_lossy().replace('\\', "/"))
    }

    /// The observed directory `name`, one of `OBSERVED`.
    pub fn dir(&self, name: &str) -> &Path {
        let index = OBSERVED.iter().position(|observed| *observed == name);
        &self.observed[index.unwrap_or_else(|| panic!("no observed directory {name}"))]
    }

    /// The scrubbed environment the S1 fixtures were measured with, pointing at these
    /// directories.
    pub fn environment(&self) -> Vec<(&'static str, OsString)> {
        let [_, home, config, local, roaming, temp] = &self.observed;
        let mut vars = vec![
            ("NO_COLOR", OsString::from("1")),
            ("HOME", home.into()),
            ("USERPROFILE", home.into()),
            ("XDG_CONFIG_HOME", config.into()),
            ("LOCALAPPDATA", local.into()),
            ("APPDATA", roaming.into()),
            ("TEMP", temp.into()),
            ("TMP", temp.into()),
            ("TMPDIR", temp.into()),
        ];
        #[cfg(target_os = "macos")]
        vars.push((
            "RYUZI_TEST_KEYCHAIN",
            self.harness()
                .join(ryuzi_engine::adapters::output::credentials::tests::TEST_KEYCHAIN)
                .into(),
        ));
        if let Some(system_root) = env::var_os("SystemRoot") {
            vars.push(("SystemRoot", system_root));
        }
        vars
    }

    /// The git egress guard of the workflow's run conditions, for runs whose Bash tool may run
    /// git: git may use only file remotes and never prompts, and its ssh command is a stub that
    /// logs its arguments to `ssh.log` in the harness folder and fails. [`FreshDirs::ssh_log`]
    /// reads the log.
    pub fn git_guard(&self) -> Vec<(&'static str, String)> {
        let forward = |path: &Path| path.to_string_lossy().replace('\\', "/");
        let stub = self.harness().join("ssh-stub.sh");
        let log = forward(&self.harness().join("ssh.log"));
        fs::write(
            &stub,
            format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{log}'\nexit 255\n"),
        )
        .unwrap();
        vec![
            ("GIT_ALLOW_PROTOCOL", "file".into()),
            ("GIT_TERMINAL_PROMPT", "0".into()),
            ("GIT_SSH_COMMAND", format!("sh '{}'", forward(&stub))),
        ]
    }

    /// What the git egress guard's ssh stub logged; empty when git never tried ssh.
    pub fn ssh_log(&self) -> String {
        fs::read_to_string(self.harness().join("ssh.log")).unwrap_or_default()
    }

    /// The packaged binary with `args`, this environment and the workspace as its directory.
    pub fn command<S: AsRef<OsStr>>(&self, args: &[S]) -> Command {
        self.command_of(env!("CARGO_BIN_EXE_ryuzi"), args)
    }

    /// `program` with `args`, this environment and the workspace as its directory.
    pub fn command_of<P: AsRef<OsStr>, S: AsRef<OsStr>>(&self, program: P, args: &[S]) -> Command {
        let mut cli = Command::new(program);
        cli.args(args)
            .current_dir(&self.workspace)
            .env_clear()
            .envs(self.environment());
        cli
    }

    /// Fails if any observed directory gained an entry.
    pub fn assert_untouched(&self) {
        for dir in &self.observed {
            assert!(
                fs::read_dir(dir).unwrap().next().is_none(),
                "{dir:?} was modified"
            );
        }
    }

    /// The entries in the observed directory `name` (one of `OBSERVED`): paths relative to it,
    /// with `/` separators and a final `/` for directories, sorted.
    pub fn entries(&self, name: &str) -> Vec<String> {
        entries_of(self.dir(name))
    }

    /// The entries in the observed directory `name` without the Session journal a print run
    /// keeps in the profile: in `config` when it is the profile override, or in home's `.ryuzi/`
    /// without one (see [`without_journal`]).
    pub fn entries_but_journal(&self, name: &str) -> Vec<String> {
        let prefix = match name {
            "home" => ".ryuzi/",
            _ => "",
        };
        without_journal(&self.entries(name), prefix)
    }

    /// Fails if any observed directory gained an entry other than the Session journal a print
    /// run that reached its request keeps in the profile.
    pub fn assert_untouched_but_journal(&self) {
        for name in OBSERVED {
            let entries = match name {
                "config" | "home" => self.entries_but_journal(name),
                _ => self.entries(name),
            };
            assert!(entries.is_empty(), "{name} was modified: {entries:?}");
        }
    }
}

/// `entries` of a profile directory without the Session journal of one print run (
/// fixtures/sessions/print-create.json): `{prefix}projects/`, the working directory's project
/// folder and one `{sessionId}.jsonl` in it with the Session's lock file `{sessionId}.lock`
/// beside it when that is still there, and `prefix` itself when the journal was all it
/// held. An environment-backed Session can also leave its profile binding key (ADR 0055).
/// Without a journal no such key is exempt. Reject all other additions.
pub fn without_journal(entries: &[String], prefix: &str) -> Vec<String> {
    let projects = format!("{prefix}projects/");
    let journal: Vec<&String> = entries
        .iter()
        .filter(|entry| entry.starts_with(&projects))
        .collect();
    if journal.is_empty() {
        return entries.to_vec();
    }
    let files: Vec<&str> = journal
        .iter()
        .filter_map(|entry| entry.strip_suffix(".jsonl"))
        .collect();
    let lock = match files.as_slice() {
        [file] => journal.contains(&&format!("{file}.lock")),
        _ => false,
    };
    assert!(
        journal.len() == 3 + usize::from(lock) && files.len() == 1,
        "not the journal of one Session: {journal:?}"
    );
    let binding = format!("{prefix}session-binding.key");
    let kept: Vec<String> = entries
        .iter()
        .filter(|entry| !entry.starts_with(&projects) && **entry != binding)
        .cloned()
        .collect();
    match kept.as_slice() {
        [only] if !prefix.is_empty() && only == prefix => Vec::new(),
        _ => kept,
    }
}

/// The entries under `dir`: paths relative to it, with `/` separators and a final `/` for
/// directories, sorted.
pub fn entries_of(dir: &Path) -> Vec<String> {
    let mut entries = Vec::new();
    collect_entries(dir, "", &mut entries);
    entries.sort();
    entries
}

fn collect_entries(dir: &Path, prefix: &str, entries: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type().unwrap().is_dir() {
            entries.push(format!("{name}/"));
            collect_entries(&entry.path(), &format!("{name}/"), entries);
        } else {
            entries.push(name);
        }
    }
}

impl Drop for FreshDirs {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Where fresh directories are made: `RYUZI_TEST_ROOT` when it is set, and otherwise the system
/// temporary directory. Fails, instead of choosing another directory, when that directory is a
/// drive root, lies in the user's home, as the temporary directory does by default on Windows,
/// or is below a directory that holds a project or profile marker: a product that looks for
/// files in the directories above its workspace would reach the real profile's there.
pub fn test_root() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let path = env::var_os("RYUZI_TEST_ROOT").map_or_else(env::temp_dir, PathBuf::from);
        let root = vetted_root(path);
        // Either FreshDirs or a terminal Probe can start the account's first Git Bash.
        #[cfg(windows)]
        keep_bash_tmp(&root);
        root
    })
    .clone()
}

/// Git for Windows' runtime keeps one mount table for all of its processes that run at once,
/// with /tmp at the TEMP of the process that made it. Runs that overlap would otherwise share
/// the /tmp of whichever run's bash came first, and once that run's directories are removed,
/// each later bash writes 'bash.exe: warning: could not find /tmp, please create!' into its
/// output while any runtime process still lives. A bash started before any run, with `root` as
/// TEMP, holds the table for the life of the test process: it waits on a pipe whose writing end
/// only this process holds, and ends when this process ends and the pipe closes.
///
/// This is best effort, as the table is the account's, not this process's. When another Git
/// Bash process of the account already holds it, the keeper only joins it, and the runs get that
/// process's /tmp. While the keeper holds it, every Git Bash process the account starts, in this
/// test process or any other, resolves /tmp inside `root`. The lookup tries only the two default
/// Git for Windows folders, not the product's bash lookup, and does nothing when neither exists.
#[cfg(windows)]
fn keep_bash_tmp(root: &Path) {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, ChildStdin};
    use std::sync::Mutex;

    static KEEPER: OnceLock<Mutex<Option<(Child, ChildStdin)>>> = OnceLock::new();
    KEEPER.get_or_init(|| {
        let bash = [r"C:\Program Files\Git", r"C:\Program Files (x86)\Git"]
            .iter()
            .map(|git| Path::new(git).join(r"usr\bin\bash.exe"))
            .find(|bash| bash.exists());
        let mut keeper = bash.and_then(|bash| {
            Command::new(bash)
                .args(["--noprofile", "--norc", "-c", "echo ready; read line"])
                .env_clear()
                .envs([("TEMP", root), ("TMP", root), ("TMPDIR", root)])
                .envs(env::var_os("SystemRoot").map(|system| ("SystemRoot", system)))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .ok()
        });
        let ready = keeper.as_mut().and_then(|keeper| {
            let mut line = String::new();
            BufReader::new(keeper.stdout.take()?)
                .read_line(&mut line)
                .ok()?;
            keeper.stdin.take()
        });
        Mutex::new(keeper.zip(ready))
    });
}

/// `root`, created when it is missing and canonicalized, after the checks `test_root` makes.
pub fn vetted_root(root: PathBuf) -> PathBuf {
    fs::create_dir_all(&root).unwrap_or_else(|error| panic!("create {root:?}: {error}"));
    let root = root.canonicalize().unwrap();
    assert!(
        root.parent().is_some(),
        "{root:?} is a drive root: set RYUZI_TEST_ROOT below it"
    );
    for name in ["USERPROFILE", "HOME"] {
        let home = env::var_os(name).filter(|home| !home.is_empty());
        if let Some(home) = home.and_then(|home| Path::new(&home).canonicalize().ok()) {
            assert!(
                !root.starts_with(&home),
                "{root:?} lies in the home directory: set RYUZI_TEST_ROOT, TEMP and TMP \
                 outside it"
            );
        }
    }
    for dir in root.ancestors() {
        for marker in ["AGENTS.md", ".ryuzi", ".ryuzi.json", ".git"] {
            assert!(
                !dir.join(marker).exists(),
                "{dir:?} holds {marker}: set RYUZI_TEST_ROOT elsewhere"
            );
        }
    }
    // `canonicalize` adds the verbatim prefix, which a program never sees in its cwd.
    PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"))
}

/// Runs the packaged binary as the S1 fixtures were measured: piped stdin at EOF, a scrubbed
/// environment and fresh workspace, profile and temporary directories. Fails if any of those
/// directories gained an entry.
pub fn run_in_fresh_pipe<S: AsRef<OsStr>>(args: &[S]) -> Output {
    let dirs = FreshDirs::new();
    let output = dirs
        .command(args)
        .stdin(Stdio::piped())
        .output()
        .expect("launch the packaged binary with piped EOF");
    dirs.assert_untouched();
    output
}

/// An anonymous pipe as the fixture harness made it: `CreatePipe` with a buffer size of 0, the
/// system default (4096 bytes). `Stdio::piped()` uses a larger buffer, which the help fits in.
/// Returns the read end and the write end to hand to the child.
#[cfg(windows)]
pub fn default_buffer_pipe() -> (fs::File, Stdio) {
    use std::ffi::c_void;
    use std::os::windows::io::{FromRawHandle, OwnedHandle, RawHandle};
    use std::{io, ptr};

    #[link(name = "kernel32")]
    extern "system" {
        fn CreatePipe(
            read: *mut RawHandle,
            write: *mut RawHandle,
            attributes: *const c_void,
            size: u32,
        ) -> i32;
    }

    let (mut read, mut write) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: both pointers are valid for writes; default security attributes are allowed.
    let created = unsafe { CreatePipe(&mut read, &mut write, ptr::null(), 0) };
    assert_ne!(created, 0, "CreatePipe: {}", io::Error::last_os_error());
    // SAFETY: CreatePipe succeeded, so both handles are open and owned by nothing else.
    unsafe {
        (
            OwnedHandle::from_raw_handle(read).into(),
            OwnedHandle::from_raw_handle(write).into(),
        )
    }
}

/// Reads and parses a fixture, named relative to `fixtures/`.
pub fn fixture(name: &str) -> Json {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    Json::parse(&text)
}
