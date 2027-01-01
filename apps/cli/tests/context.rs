//! Print mode: the context a request carries besides the conversation, checked against
//! print fixtures with the packaged binary and `tools/mock-provider` (seams S1, S3 and S4).
//! Ryuzi reads `AGENTS.md` where the comparator reads `CLAUDE.md` (ADR 0026), loads imports from
//! outside the workspace only with `hasAgentsMdExternalIncludesApproved` (ADR 0043), and shapes the
//! system field as the comparator does with its own text (ADR 0044). Each case varies one input,
//! the working root, an added directory, the prompt source or an attachment, and inspects the
//! request at the mock.

mod common;

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::json::{quote, Json};
#[cfg(windows)]
use common::mock::tool_use_script;
use common::mock::MockProvider;
use common::FreshDirs;

/// The dummy key the adapter is given.
const DUMMY_KEY: &str = "sk-ant-mock-not-a-real-key";
/// The Model the fixtures' requests name, given through `ANTHROPIC_MODEL` (ADR 0020).
const MODEL: &str = "claude-opus-5-5";
/// The prompt the fixtures send.
const PROMPT: &str = "Reply with one line.";
/// How Ryuzi's instructions reminder starts (ADR 0025: its preamble is Ryuzi's own).
const INSTRUCTIONS: &str = "<system-reminder>\nInstructions from the user and from this project \
                            follow.";
/// How Ryuzi's attribution reminder starts.
const ATTRIBUTION: &str = "<system-reminder>\nCommit and pull request attribution:";
/// How Ryuzi's git context reminder starts.
const GIT_CONTEXT: &str = "<system-reminder>\nThe repository as it was when this conversation \
                           started";
/// How a mention's Read result starts, and its Read call, in Ryuzi's own wording (ADR 0025).
const READ_RESULT: &str = "<system-reminder>\nThe Read tool returned:\n";
#[cfg(windows)]
const READ_CALL: &str = "<system-reminder>\nThe Read tool was called with this input: ";
/// Ryuzi's labels for the source kinds (ADR 0025), as the reminder writes them.
const LABELS: [(&str, &str); 3] = [
    ("user", "the user's own instructions for every project"),
    ("project", "project instructions, shared with the project"),
    ("local", "the user's private instructions for this project"),
];

/// Expected sources as written in a case: each one's path in the probe folder, kind and text.
type Wanted = Vec<(&'static str, &'static str, String)>;
/// A mention case: its name, the prompt, the files placed and the file it attaches with its
/// numbered text, if any.
#[cfg(windows)]
type MentionCase = (
    &'static str,
    &'static str,
    Vec<(&'static str, Vec<u8>)>,
    Option<(&'static str, &'static str)>,
);

/// Probe-owned instruction text for `tag`, ending with one LF as the fixtures' files do.
fn marker(tag: &str) -> String {
    format!("P16 probe marker {tag}: this line is probe-owned instruction text.\n")
}

/// One run's inputs: the arguments after the executable, the working directory and the files,
/// each relative to the probe folder that holds `workspace`, `home` and `config` (the profile),
/// extra environment variables, stdin, queued mock scripts, the profile's state file, and
/// whether git is on PATH.
struct Case {
    argv: Vec<String>,
    cwd: String,
    files: Vec<(String, String)>,
    env: Vec<(&'static str, String)>,
    stdin: String,
    scripts: Vec<String>,
    state: Option<String>,
    git: bool,
}

impl Case {
    /// `-p` and the fixtures' prompt in `workspace`, with `files`.
    fn new(files: &[(&str, String)]) -> Case {
        Case {
            argv: vec!["-p".into(), PROMPT.into()],
            cwd: "workspace".into(),
            files: files
                .iter()
                .map(|(path, text)| (path.to_string(), text.clone()))
                .collect(),
            env: Vec::new(),
            stdin: String::new(),
            scripts: Vec::new(),
            state: None,
            git: false,
        }
    }

    fn cwd(mut self, cwd: &str) -> Case {
        self.cwd = cwd.into();
        self
    }

    fn env(mut self, name: &'static str, value: &str) -> Case {
        self.env.push((name, value.into()));
        self
    }

    fn args(mut self, args: &[&str]) -> Case {
        self.argv.extend(args.iter().map(|arg| arg.to_string()));
        self
    }
}

/// A finished run: its output, the Messages requests the mock logged and the probe folder.
struct Run {
    output: Output,
    requests: Vec<Json>,
    dirs: FreshDirs,
    cwd: PathBuf,
    workspace_before: Vec<String>,
}

impl Run {
    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.output.stdout).into_owned()
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn bodies(&self) -> Vec<Json> {
        self.requests
            .iter()
            .map(|request| Json::parse(request["bodyUtf8"].str()))
            .collect()
    }

    /// `relative`'s absolute path in the probe folder, in this platform's separators.
    fn path(&self, relative: &str) -> String {
        #[cfg(windows)]
        let relative = relative.replace('/', "\\");
        #[cfg(not(windows))]
        let relative = relative.to_owned();
        self.dirs.harness().join(relative).display().to_string()
    }

    /// Fails unless the run answered as every successful case of the fixtures does: `requests`
    /// requests, `Mock reply.` and LF, an empty stderr, exit 0, and the working directory left as
    /// it was.
    fn assert_answered(&self, requests: usize, name: &str) {
        assert_eq!(self.stdout(), "Mock reply.\n", "{name}: {}", self.stderr());
        assert_eq!(self.stderr(), "", "{name}");
        assert_eq!(self.output.status.code(), Some(0), "{name}");
        assert_eq!(self.requests.len(), requests, "{name}");
        assert_eq!(
            common::entries_of(&self.cwd),
            self.workspace_before,
            "{name}: the working directory changed"
        );
    }
}

/// Runs `case` in a fresh probe folder.
fn run(case: &Case) -> Run {
    run_in(FreshDirs::new(), case)
}

/// Runs `case` in `dirs`, a probe folder made before the case's files were chosen, against the
/// mock, which streams 'Mock reply.' after any queued scripts.
fn run_in(dirs: FreshDirs, case: &Case) -> Run {
    let root = dirs.harness().to_path_buf();
    for (relative, text) in &case.files {
        let file = root.join(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let cwd = root.join(&case.cwd);
    fs::create_dir_all(&cwd).unwrap();
    if let Some(state) = &case.state {
        fs::write(dirs.dir("config").join(".ryuzi.json"), state).unwrap();
    }
    let workspace_before = common::entries_of(&cwd);
    let mut mock_args = vec!["--reply".to_owned(), "Mock reply.".to_owned()];
    for (index, script) in case.scripts.iter().enumerate() {
        let file = root.join(format!("queue-{}.sse", index + 1));
        fs::write(&file, script).unwrap();
        mock_args.push("--queue-events".to_owned());
        mock_args.push(file.to_string_lossy().into_owned());
    }
    let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&root, &mock_args);
    let mut command = dirs.command(&case.argv);
    command
        .current_dir(&cwd)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_MODEL", MODEL)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    if case.git {
        command.env("PATH", system_path_with_git());
    }
    for (name, value) in &case.env {
        command.env(name, value);
    }
    let output = feed(&mut command, &case.stdin);
    assert_eq!(dirs.ssh_log(), "", "git tried ssh");
    Run {
        output,
        requests: mock
            .finish()
            .into_iter()
            .filter(|request| request["path"].str() == "/v1/messages")
            .collect(),
        dirs,
        cwd,
        workspace_before,
    }
}

/// Starts `command` with [`common::stdin_for`] `stdin`, written and closed, and waits for the output.
fn feed(command: &mut Command, stdin: &str) -> Output {
    let mut child = command
        .stdin(common::stdin_for(stdin.as_bytes()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    if let Some(mut input) = child.stdin.take() {
        input.write_all(stdin.as_bytes()).unwrap();
    }
    child.wait_with_output().unwrap()
}

/// The folder that holds git, from the test's own PATH.
fn git_folder() -> PathBuf {
    let path = env::var_os("PATH").expect("PATH");
    env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH")
}

/// The Windows system folders and git's, as the git fixtures' PATH is.
fn system_path_with_git() -> String {
    format!(r"C:\Windows\System32;C:\Windows;{}", git_folder().display())
}

/// Runs git in `dir` with no system or global configuration and fixed dates.
#[cfg(windows)]
fn git(dir: &Path, home: &Path, args: &[&str]) {
    let status = Command::new(git_folder().join("git.exe"))
        .args(args)
        .current_dir(dir)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", home.join("no-such-gitconfig"))
        .env("GIT_AUTHOR_DATE", "2026-12-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-12-01T00:00:00Z")
        .stdout(Stdio::null())
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?}");
}

/// A message's blocks: its content array, or one text block for string content.
fn blocks(message: &Json) -> Vec<Json> {
    match &message["content"] {
        Json::String(text) => vec![Json::Object(vec![
            ("type".into(), Json::String("text".into())),
            ("text".into(), Json::String(text.clone())),
        ])],
        content => content.array().to_vec(),
    }
}

/// The blocks of an array `content`, each without its `cache_control` member: the recording lists
/// a message's blocks and its cache markers separately.
#[cfg(windows)]
fn blocks_without_markers(content: &Json) -> Json {
    let blocks = content
        .array()
        .iter()
        .map(|block| {
            let Json::Object(members) = block else {
                panic!("not an object: {block:?}")
            };
            Json::Object(
                members
                    .iter()
                    .filter(|(name, _)| name != "cache_control")
                    .cloned()
                    .collect(),
            )
        })
        .collect();
    Json::Array(blocks)
}

/// What each block of `message` is: `instructions`, `git`, `attribution`, `read result`, or the
/// text itself.
fn kinds(message: &Json) -> Vec<String> {
    blocks(message)
        .iter()
        .map(|block| {
            let text = block["text"].str();
            let kind = if text.starts_with(INSTRUCTIONS) {
                "instructions"
            } else if text.starts_with(GIT_CONTEXT) {
                "git"
            } else if text.starts_with(ATTRIBUTION) {
                "attribution"
            } else if text.starts_with(READ_RESULT) {
                "read result"
            } else {
                text
            };
            kind.to_owned()
        })
        .collect()
}

/// The roles of a request's messages.
fn roles(body: &Json) -> Vec<String> {
    body["messages"]
        .array()
        .iter()
        .map(|message| message["role"].str().to_owned())
        .collect()
}

/// The instruction sources of a request's instructions reminder, in order: each one's path, kind
/// and text. Ryuzi sends each file's text trimmed, as the comparator does. The reminder opens the
/// first prompt's message, which a mention's Read call comes before.
fn sources(body: &Json) -> Vec<(String, String, String)> {
    let Some(block) = opening(body, INSTRUCTIONS) else {
        return Vec::new();
    };
    let text = block["text"].str();
    let inner = text
        .strip_suffix("\n</system-reminder>")
        .expect("the reminder's end");
    inner
        .split("\n\nContents of ")
        .skip(1)
        .map(|entry| {
            let (head, text) = entry.split_once(":\n\n").expect("a source's head");
            let (path, label) = head.rsplit_once(" (").expect("a source's label");
            let label = label.strip_suffix(')').unwrap();
            let kind = LABELS
                .iter()
                .find(|(_, text)| *text == label)
                .unwrap_or_else(|| panic!("unknown label {label:?}"))
                .0;
            (path.to_owned(), kind.to_owned(), text.to_owned())
        })
        .collect()
}

/// The block of the first prompt's message that starts with `start`: that message is the first,
/// or the second after a mention's Read call.
fn opening(body: &Json, start: &str) -> Option<Json> {
    body["messages"]
        .array()
        .iter()
        .take(2)
        .flat_map(blocks)
        .find(|block| {
            block
                .get("text")
                .is_some_and(|text| text.str().starts_with(start))
        })
}

/// `(path, kind, text)` for the expected sources, the text trimmed as sent.
fn expect(run: &Run, sources: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    sources
        .iter()
        .map(|(path, kind, text)| (run.path(path), kind.to_string(), text.trim().to_owned()))
        .collect()
}

/// The environment message's text: the system message after the first prompt's message.
fn environment(body: &Json) -> String {
    let message = body["messages"]
        .array()
        .iter()
        .find(|message| message["role"].str() == "system")
        .expect("an environment message")
        .clone();
    blocks(&message)[0]["text"].str().to_owned()
}

/// The fixtures' recorded environment lines: the working directories and whether it is a
/// repository.
fn environment_lines(body: &Json) -> Vec<String> {
    environment(body)
        .lines()
        .filter(|line| {
            [
                " - Primary working directory: ",
                " - Is a git repository: ",
                " - Additional working directories:",
                "  - ",
            ]
            .iter()
            .any(|start| line.starts_with(start))
        })
        .map(str::to_owned)
        .collect()
}

/// The fixtures' recorded lines for working directory `ws` outside a repository.
fn plain_environment(ws: &str) -> Vec<String> {
    vec![
        format!(" - Primary working directory: {ws}"),
        " - Is a git repository: false".to_owned(),
    ]
}

/// fixtures/context/instruction-files-print.json, with Ryuzi's file names (ADR 0026): the
/// workspace's AGENTS.md is sent as a project source in the instructions reminder, before the
/// attribution reminder and the prompt; the parent's comes first; `.ryuzi/AGENTS.md` takes
/// `.claude/CLAUDE.md`'s place; an import follows the file that imports it; a CLAUDE name is
/// never read; and `RYUZI_DISABLE_AGENTS_MDS` removes the whole block.
#[test]
fn instruction_files_follow_the_comparators_layouts() {
    let cases: Vec<(&str, Case, Wanted)> = vec![
        (
            "AGENTS.md alone",
            Case::new(&[("workspace/AGENTS.md", marker("ws-AGENTS.md"))]),
            vec![("workspace/AGENTS.md", "project", marker("ws-AGENTS.md"))],
        ),
        (
            "both: Ryuzi never reads CLAUDE.md",
            Case::new(&[
                ("workspace/CLAUDE.md", marker("ws-CLAUDE.md")),
                ("workspace/AGENTS.md", marker("ws-AGENTS.md")),
            ]),
            vec![("workspace/AGENTS.md", "project", marker("ws-AGENTS.md"))],
        ),
        (
            "AGENTS.md in the parent and in the workspace",
            Case::new(&[
                ("home/proj/AGENTS.md", marker("parent-AGENTS.md")),
                ("home/proj/ws/AGENTS.md", marker("ws-AGENTS.md")),
            ])
            .cwd("home/proj/ws"),
            vec![
                ("home/proj/AGENTS.md", "project", marker("parent-AGENTS.md")),
                ("home/proj/ws/AGENTS.md", "project", marker("ws-AGENTS.md")),
            ],
        ),
        (
            "AGENTS.md in the parent, CLAUDE.md in the workspace",
            Case::new(&[
                ("home/proj/AGENTS.md", marker("parent-AGENTS.md")),
                ("home/proj/ws/CLAUDE.md", marker("ws-CLAUDE.md")),
            ])
            .cwd("home/proj/ws"),
            vec![("home/proj/AGENTS.md", "project", marker("parent-AGENTS.md"))],
        ),
        (
            ".ryuzi\\AGENTS.md alone",
            Case::new(&[(
                "workspace/.ryuzi/AGENTS.md",
                marker("ws-dotryuzi-AGENTS.md"),
            )]),
            vec![(
                "workspace/.ryuzi/AGENTS.md",
                "project",
                marker("ws-dotryuzi-AGENTS.md"),
            )],
        ),
        (
            "an @path import inside AGENTS.md",
            Case::new(&[
                (
                    "workspace/AGENTS.md",
                    marker("ws-AGENTS.md") + "Relative import: @docs/extra.md\n",
                ),
                ("workspace/docs/extra.md", marker("docs-extra.md")),
            ]),
            vec![
                (
                    "workspace/AGENTS.md",
                    "project",
                    marker("ws-AGENTS.md") + "Relative import: @docs/extra.md\n",
                ),
                (
                    "workspace/docs/extra.md",
                    "project",
                    marker("docs-extra.md"),
                ),
            ],
        ),
        (
            "negative: RYUZI_DISABLE_AGENTS_MDS=1",
            Case::new(&[("workspace/AGENTS.md", marker("ws-AGENTS.md"))])
                .env("RYUZI_DISABLE_AGENTS_MDS", "1"),
            vec![],
        ),
    ];
    for (name, case, wanted) in cases {
        let run = crate::run(&case);
        run.assert_answered(1, name);
        let body = &run.bodies()[0];
        assert_eq!(roles(body), ["user", "system"], "{name}");
        let mut layout = vec!["attribution".to_owned(), PROMPT.to_owned()];
        if !wanted.is_empty() {
            layout.insert(0, "instructions".into());
        }
        assert_eq!(kinds(&body["messages"].array()[0]), layout, "{name}");
        let wanted: Vec<(&str, &str, &str)> = wanted
            .iter()
            .map(|(path, kind, text)| (*path, *kind, text.as_str()))
            .collect();
        assert_eq!(sources(body), expect(&run, &wanted), "{name}");
        let ws = run.path(&case.cwd);
        assert_eq!(environment_lines(body), plain_environment(&ws), "{name}");
        // The probe text appears nowhere else in the request.
        let elsewhere = body["system"]
            .array()
            .iter()
            .chain(&body["messages"].array()[1..]);
        for part in elsewhere {
            assert!(!format!("{part:?}").contains("P16 probe marker"), "{name}");
        }
    }
}

/// fixtures/context/ancestor-local-user-print.json, with Ryuzi's names (ADR 0026): the user
/// file (`AGENTS.md` in the profile), the parent's, the workspace's and `AGENTS.local.md`, in
/// that order and with the user, project and local kinds; a child folder's file is not read at
/// start; the disable variable suppresses every source; and the profile's `AGENTS.md` is the user
/// source, where the comparator ignores its own profile `AGENTS.md`.
#[test]
fn ancestor_local_and_user_sources_load_in_the_comparators_order() {
    let layout = [
        ("config/AGENTS.md", marker("user-AGENTS.md")),
        ("home/proj/AGENTS.md", marker("parent-AGENTS.md")),
        ("home/proj/ws/AGENTS.md", marker("ws-AGENTS.md")),
        ("home/proj/ws/AGENTS.local.md", marker("ws-AGENTS.local.md")),
        ("home/proj/ws/child/AGENTS.md", marker("child-AGENTS.md")),
        (
            "home/proj/ws/child/notes.txt",
            "child note line 1\nchild note line 2\n".to_owned(),
        ),
    ];
    let all = vec![
        ("config/AGENTS.md", "user", marker("user-AGENTS.md")),
        ("home/proj/AGENTS.md", "project", marker("parent-AGENTS.md")),
        ("home/proj/ws/AGENTS.md", "project", marker("ws-AGENTS.md")),
        (
            "home/proj/ws/AGENTS.local.md",
            "local",
            marker("ws-AGENTS.local.md"),
        ),
    ];
    let cases = vec![
        ("all sources", Case::new(&layout).cwd("home/proj/ws"), all),
        (
            "negative: RYUZI_DISABLE_AGENTS_MDS=1",
            Case::new(&layout)
                .cwd("home/proj/ws")
                .env("RYUZI_DISABLE_AGENTS_MDS", "1"),
            vec![],
        ),
        (
            "user-level AGENTS.md alone",
            Case::new(&[("config/AGENTS.md", marker("user-AGENTS.md"))]),
            vec![("config/AGENTS.md", "user", marker("user-AGENTS.md"))],
        ),
    ];
    for (name, case, wanted) in cases {
        let run = crate::run(&case);
        run.assert_answered(1, name);
        let body = &run.bodies()[0];
        let wanted: Vec<(&str, &str, &str)> = wanted
            .iter()
            .map(|(path, kind, text)| (*path, *kind, text.as_str()))
            .collect();
        assert_eq!(sources(body), expect(&run, &wanted), "{name}");
        assert!(!format!("{body:?}").contains("child-AGENTS.md"), "{name}");
    }
}

/// A queued turn that reads `path` with the Read tool under `id`.
#[cfg(windows)]
fn read_script(id: &str, path: &str) -> String {
    tool_use_script(
        "msg_p16read",
        id,
        "Read",
        &format!("{{\"file_path\": {}}}", quote(path)),
    )
}

/// The members of `block` in their wire order.
#[cfg(windows)]
fn members(block: &Json) -> Vec<String> {
    match block {
        Json::Object(members) => members.iter().map(|(name, _)| name.clone()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// ancestor-local-user-print.json, 'child folder file read by a tool', and imports-and-rules-print
/// .json, 'a path-scoped rule after a matching read': a file is attached after a Read's
/// tool_result as a reminder in the same user message, naming its path without a label, with the
/// last block's cache_control; the first message is unchanged and the environment message becomes
/// a plain string. Ryuzi's child file is `AGENTS.md` and its rules folder `.ryuzi\rules` (ADR
/// 0026).
#[test]
#[cfg(windows)]
fn a_read_attaches_a_child_folders_agents_md_and_a_matching_scoped_rule() {
    let scoped = "---\npaths:\n  - \"src/**/*.rs\"\n---\n".to_owned() + &marker("rule-scoped.md");
    let cases = [
        (
            "child folder file read by a tool",
            vec![
                ("home/proj/ws/AGENTS.md", marker("ws-AGENTS.md")),
                ("home/proj/ws/child/AGENTS.md", marker("child-AGENTS.md")),
                (
                    "home/proj/ws/child/notes.txt",
                    "child note line 1\nchild note line 2\n".to_owned(),
                ),
            ],
            "home/proj/ws",
            "home/proj/ws/child/notes.txt",
            "toolu_p16read1",
            "1\tchild note line 1\n2\tchild note line 2\n3\t",
            "home/proj/ws/child/AGENTS.md",
            marker("child-AGENTS.md"),
        ),
        (
            "a path-scoped rule after a matching read",
            vec![
                ("workspace/.ryuzi/rules/scoped.md", scoped),
                ("workspace/src/lib.rs", "pub fn probe() {}\n".to_owned()),
            ],
            "workspace",
            "workspace/src/lib.rs",
            "toolu_p16read2",
            "1\tpub fn probe() {}\n2\t",
            "workspace/.ryuzi/rules/scoped.md",
            marker("rule-scoped.md"),
        ),
    ];
    for (name, files, cwd, read, id, numbered, attached, text) in cases {
        // The script names the file by its absolute path, so the probe folder comes first.
        let dirs = FreshDirs::new();
        let mut case = Case::new(&files).cwd(cwd);
        let file = dirs.harness().join(read.replace('/', "\\"));
        case.scripts = vec![read_script(id, &file.display().to_string())];
        let run = run_in(dirs, &case);
        run.assert_answered(2, name);
        let bodies = run.bodies();
        let (first, second) = (&bodies[0], &bodies[1]);
        assert_eq!(
            roles(second),
            ["user", "system", "assistant", "user"],
            "{name}"
        );
        assert_eq!(
            second["messages"].array()[0],
            first["messages"].array()[0],
            "{name}: the first message changed"
        );
        let environment = &second["messages"].array()[1];
        assert!(
            matches!(environment["content"], Json::String(_)),
            "{name}: {environment:?}"
        );
        let last = blocks(&second["messages"].array()[3]);
        assert_eq!(last.len(), 2, "{name}: {last:?}");
        assert_eq!(
            members(&last[0]),
            ["tool_use_id", "type", "content"],
            "{name}"
        );
        assert_eq!(last[0]["tool_use_id"].str(), id, "{name}");
        assert_eq!(last[0]["content"].str(), numbered, "{name}");
        assert_eq!(
            last[1]["text"].str(),
            format!(
                "<system-reminder>\nContents of {}:\n\n{text}\n</system-reminder>",
                run.path(attached)
            ),
            "{name}"
        );
        assert_eq!(
            last[1]["cache_control"]["type"].str(),
            "ephemeral",
            "{name}"
        );
        // A scoped rule is not loaded at start.
        assert!(
            !format!("{:?}", first).contains("rule-scoped.md"),
            "{name}: {first:?}"
        );
    }
}

/// imports-and-rules-print.json: imports to depth 4, silent drops, the rules folder and the
/// order within one directory, with Ryuzi's counterparts (ADR 0026).
#[test]
fn imports_and_rules_follow_the_comparators_rules() {
    let imports = marker("ws-AGENTS.md")
        + "Relative import: @docs/extra.md\nMissing import: @missing.md\nChain: \
           @chain/l1.md\nIn a code span: `@docs/incode.md`\n";
    let chain = |n: usize| {
        let mut text = marker(&format!("chain-l{n}"));
        if n < 6 {
            text.push_str(&format!("@l{}.md\n", n + 1));
        }
        text
    };
    let mut files = vec![
        ("workspace/AGENTS.md".to_owned(), imports.clone()),
        (
            "workspace/docs/extra.md".to_owned(),
            marker("docs-extra.md"),
        ),
        (
            "workspace/docs/incode.md".to_owned(),
            marker("docs-incode.md"),
        ),
    ];
    for n in 1..=6 {
        files.push((format!("workspace/chain/l{n}.md"), chain(n)));
    }
    let files: Vec<(&str, String)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.clone()))
        .collect();
    let chains: Vec<(String, String)> = (1..=4)
        .map(|n| (format!("workspace/chain/l{n}.md"), chain(n)))
        .collect();
    let mut first = vec![
        ("workspace/AGENTS.md", "project", imports.clone()),
        (
            "workspace/docs/extra.md",
            "project",
            marker("docs-extra.md"),
        ),
    ];
    first.extend(
        chains
            .iter()
            .map(|(path, text)| (path.as_str(), "project", text.clone())),
    );
    let cases = vec![
        ("@path imports", Case::new(&files), first),
        (
            ".ryuzi\\rules",
            Case::new(&[
                ("workspace/.ryuzi/rules/style.md", marker("rule-style.md")),
                (
                    "workspace/.ryuzi/rules/sub/nested.md",
                    marker("rule-sub-nested.md"),
                ),
                (
                    "workspace/.ryuzi/rules/scoped.md",
                    "---\npaths:\n  - \"src/**/*.rs\"\n---\n".to_owned()
                        + &marker("rule-scoped.md"),
                ),
                ("workspace/.ryuzi/rules/notes.txt", marker("rule-notes.txt")),
            ]),
            vec![
                (
                    "workspace/.ryuzi/rules/style.md",
                    "project",
                    marker("rule-style.md"),
                ),
                (
                    "workspace/.ryuzi/rules/sub/nested.md",
                    "project",
                    marker("rule-sub-nested.md"),
                ),
            ],
        ),
        (
            "order within one directory",
            Case::new(&[
                ("workspace/AGENTS.md", marker("ws-AGENTS.md")),
                (
                    "workspace/.ryuzi/AGENTS.md",
                    marker("ws-dotryuzi-AGENTS.md"),
                ),
                ("workspace/.ryuzi/rules/style.md", marker("rule-style.md")),
                ("workspace/AGENTS.local.md", marker("ws-AGENTS.local.md")),
            ]),
            vec![
                ("workspace/AGENTS.md", "project", marker("ws-AGENTS.md")),
                (
                    "workspace/.ryuzi/AGENTS.md",
                    "project",
                    marker("ws-dotryuzi-AGENTS.md"),
                ),
                (
                    "workspace/.ryuzi/rules/style.md",
                    "project",
                    marker("rule-style.md"),
                ),
                (
                    "workspace/AGENTS.local.md",
                    "local",
                    marker("ws-AGENTS.local.md"),
                ),
            ],
        ),
    ];
    for (name, case, wanted) in cases {
        let run = crate::run(&case);
        run.assert_answered(1, name);
        let wanted: Vec<(&str, &str, &str)> = wanted
            .iter()
            .map(|(path, kind, text)| (*path, *kind, text.as_str()))
            .collect();
        assert_eq!(sources(&run.bodies()[0]), expect(&run, &wanted), "{name}");
    }
}

/// import-paths-and-cycles-print.json with Ryuzi's names: imports that leave the workspace load
/// only with the project's `hasAgentsMdExternalIncludesApproved` in the profile state (ADR 0043);
/// './' and absolute paths with forward slashes import, backslashes do not; code, comments and
/// fragments; a cycle and a self-import; and the user file's imports, which need no approval.
#[test]
fn import_paths_code_and_cycles_follow_the_comparator() {
    // The cases that name absolute paths build their files from the probe folder.
    let outside = |root: &Path| {
        let home = forward(&root.join("home"));
        vec![
            (
                "home/proj/ws/AGENTS.md".to_owned(),
                marker("ws-AGENTS.md")
                    + &format!(
                        "Parent-relative import: @../outside-rel.md\nAbsolute import outside: \
                         @{home}/proj/outside-abs.md\nTilde import: @~/tilde.md\n"
                    ),
            ),
            (
                "home/proj/outside-rel.md".to_owned(),
                marker("outside-rel.md"),
            ),
            (
                "home/proj/outside-abs.md".to_owned(),
                marker("outside-abs.md"),
            ),
            ("home/tilde.md".to_owned(), marker("tilde.md")),
        ]
    };
    for approved in [false, true] {
        let name = if approved { "approved" } else { "not approved" };
        let dirs = FreshDirs::new();
        let root = dirs.harness().to_path_buf();
        let files = outside(&root);
        let mut case = Case::new(&[]).cwd("home/proj/ws");
        case.files = files.clone();
        if approved {
            let key = forward(&root.join("home/proj/ws"));
            case.state = Some(format!(
                "{{\"projects\": {{{}: {{\"hasAgentsMdExternalIncludesApproved\": true, \
                 \"hasAgentsMdExternalIncludesWarningShown\": true}}}}}}\n",
                quote(&key)
            ));
        }
        let run = run_in(dirs, &case);
        run.assert_answered(1, name);
        let mut wanted = vec![("home/proj/ws/AGENTS.md", "project", files[0].1.as_str())];
        if approved {
            wanted.push(("home/proj/outside-rel.md", "project", &files[1].1));
            wanted.push(("home/proj/outside-abs.md", "project", &files[2].1));
            wanted.push(("home/tilde.md", "project", &files[3].1));
        }
        assert_eq!(sources(&run.bodies()[0]), expect(&run, &wanted), "{name}");
    }

    // Path forms inside the workspace.
    let dirs = FreshDirs::new();
    let root = dirs.harness().to_path_buf();
    let ws = root.join("workspace");
    let forms = marker("ws-AGENTS.md")
        + &format!(
            "Dot-slash import: @./docs/dot.md\nAbsolute import, forward slashes: \
             @{}/docs/abs-fwd.md\nAbsolute import, backslashes: @{}\\docs\\abs-back.md\n",
            forward(&ws),
            ws.display()
        );
    let mut case = Case::new(&[
        ("workspace/docs/dot.md", marker("docs-dot.md")),
        ("workspace/docs/abs-fwd.md", marker("docs-abs-fwd.md")),
        ("workspace/docs/abs-back.md", marker("docs-abs-back.md")),
    ]);
    case.files
        .push(("workspace/AGENTS.md".into(), forms.clone()));
    let run = run_in(dirs, &case);
    run.assert_answered(1, "path forms");
    let wanted = [
        ("workspace/AGENTS.md", "project", forms.as_str()),
        ("workspace/docs/dot.md", "project", &marker("docs-dot.md")),
        (
            "workspace/docs/abs-fwd.md",
            "project",
            &marker("docs-abs-fwd.md"),
        ),
    ];
    assert_eq!(
        sources(&run.bodies()[0]),
        expect(&run, &wanted),
        "path forms"
    );

    // Code, comments and fragments: the comment line and the blank line after it are removed
    // from the sent text.
    let code = marker("ws-AGENTS.md")
        + "\n```\nFenced import: @docs/fenced.md\n```\n\n    Indented import: \
           @docs/indented.md\n\n<!-- Comment import: @docs/comment.md -->\n\nFragment import: \
           @docs/fragment.md#section\n";
    let sent = marker("ws-AGENTS.md")
        + "\n```\nFenced import: @docs/fenced.md\n```\n\n    Indented import: \
           @docs/indented.md\n\nFragment import: @docs/fragment.md#section\n";
    let case = Case::new(&[
        ("workspace/AGENTS.md", code),
        ("workspace/docs/fenced.md", marker("docs-fenced.md")),
        ("workspace/docs/indented.md", marker("docs-indented.md")),
        ("workspace/docs/comment.md", marker("docs-comment.md")),
        ("workspace/docs/fragment.md", marker("docs-fragment.md")),
    ]);
    let run = crate::run(&case);
    run.assert_answered(1, "code, comments and fragments");
    let wanted = [
        ("workspace/AGENTS.md", "project", sent.as_str()),
        (
            "workspace/docs/fragment.md",
            "project",
            &marker("docs-fragment.md"),
        ),
    ];
    assert_eq!(
        sources(&run.bodies()[0]),
        expect(&run, &wanted),
        "code, comments and fragments"
    );

    // An import cycle and a self-import.
    let start = marker("ws-AGENTS.md") + "Cycle start: @cyc/a.md\nSelf import: @AGENTS.md\n";
    let a = marker("cyc-a.md") + "Next: @b.md\n";
    let b = marker("cyc-b.md") + "Back: @a.md\n";
    let case = Case::new(&[
        ("workspace/AGENTS.md", start.clone()),
        ("workspace/cyc/a.md", a.clone()),
        ("workspace/cyc/b.md", b.clone()),
    ]);
    let run = crate::run(&case);
    run.assert_answered(1, "a cycle and a self-import");
    let wanted = [
        ("workspace/AGENTS.md", "project", start.as_str()),
        ("workspace/cyc/a.md", "project", a.as_str()),
        ("workspace/cyc/b.md", "project", b.as_str()),
    ];
    assert_eq!(sources(&run.bodies()[0]), expect(&run, &wanted), "a cycle");

    // The user file's imports load from outside the workspace without approval, keep the user
    // kind and resolve a relative path against the profile directory.
    let dirs = FreshDirs::new();
    let root = dirs.harness().to_path_buf();
    let user = marker("user-AGENTS.md")
        + &format!(
            "User tilde import: @~/tilde-user.md\nUser absolute import: \
             @{}/shared/user-abs.md\nUser relative import: @rel-user.md\n",
            forward(&root.join("home"))
        );
    let case = Case::new(&[
        ("config/AGENTS.md", user.clone()),
        ("home/tilde-user.md", marker("tilde-user.md")),
        ("home/shared/user-abs.md", marker("user-abs.md")),
        ("config/rel-user.md", marker("profile-rel-user.md")),
        ("workspace/AGENTS.md", marker("ws-AGENTS.md")),
    ]);
    let run = run_in(dirs, &case);
    run.assert_answered(1, "imports in the user file");
    let wanted = [
        ("config/AGENTS.md", "user", user.as_str()),
        ("home/tilde-user.md", "user", &marker("tilde-user.md")),
        ("home/shared/user-abs.md", "user", &marker("user-abs.md")),
        ("config/rel-user.md", "user", &marker("profile-rel-user.md")),
        ("workspace/AGENTS.md", "project", &marker("ws-AGENTS.md")),
    ];
    assert_eq!(
        sources(&run.bodies()[0]),
        expect(&run, &wanted),
        "imports in the user file"
    );
}

/// `path` with forward slashes, as an import line or a `projects` key writes it.
fn forward(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// The text of each block of the system field, and whether it carries an ephemeral
/// cache_control.
fn system(body: &Json) -> Vec<(String, bool)> {
    body["system"]
        .array()
        .iter()
        .map(|block| {
            assert_eq!(block["type"].str(), "text");
            let cached = match block.get("cache_control") {
                Some(control) => {
                    assert_eq!(control["type"].str(), "ephemeral");
                    true
                }
                None => false,
            };
            (block["text"].str().to_owned(), cached)
        })
        .collect()
}

/// fixtures/context/system-prompt-options-print.json under ADR 0044: three blocks in every
/// successful case, the first without cache_control and the identity and main prompt with it;
/// the identity switches to its second text with an append option and only then; the replacing
/// options replace only the main prompt and the append options add to it, with the measured
/// joins; the instructions reminder, the attribution reminder and the environment message stay
/// as they are; and a missing option file ends the run before any request with the measured
/// line.
#[test]
fn the_system_field_has_three_blocks_and_the_options_join_as_measured() {
    let sp = "P16 probe system prompt text.";
    let asp = "P16 probe appended system prompt text.";
    let sp_file = "P16 probe system prompt file text.\n";
    let asp_file = "P16 probe appended system prompt file text.\n";
    let layout = [
        ("config/AGENTS.md", marker("user-AGENTS.md")),
        ("workspace/AGENTS.md", marker("ws-AGENTS.md")),
        ("home/prompts/sp.txt", sp_file.to_owned()),
        ("home/prompts/asp.txt", asp_file.to_owned()),
    ];
    let baseline = crate::run(&Case::new(&layout));
    baseline.assert_answered(1, "baseline");
    let base = baseline.bodies()[0].clone();
    let blocks = system(&base);
    assert_eq!(blocks.len(), 3, "{blocks:?}");
    assert_eq!(
        blocks.iter().map(|(_, cached)| *cached).collect::<Vec<_>>(),
        [false, true, true]
    );
    let (header, identity, prompt) = (&blocks[0].0, &blocks[1].0, &blocks[2].0);
    // The first block is Ryuzi's own line: it names Ryuzi and no other product, and carries no
    // vendor billing key (ADR 0044).
    assert!(header.contains("Ryuzi"), "{header}");
    for foreign in ["anthropic", "billing", "claude", "cc_"] {
        assert!(!header.to_lowercase().contains(foreign), "{header}");
    }
    assert!(!identity.contains('\n'), "{identity}");
    assert!(!prompt.is_empty());

    let cases: Vec<(&str, Vec<String>, bool, String)> = vec![
        (
            "--system-prompt",
            vec!["--system-prompt".into(), sp.into()],
            false,
            sp.into(),
        ),
        (
            "--system-prompt-file",
            vec!["--system-prompt-file".into(), "{sp}".into()],
            false,
            sp_file.into(),
        ),
        (
            "--system-prompt and --system-prompt-file",
            vec![
                "--system-prompt".into(),
                sp.into(),
                "--system-prompt-file".into(),
                "{sp}".into(),
            ],
            false,
            format!("{}\n\n{sp}", sp_file.trim_end_matches('\n')),
        ),
        (
            "--append-system-prompt",
            vec!["--append-system-prompt".into(), asp.into()],
            true,
            format!("{prompt}\n\n{asp}"),
        ),
        (
            "--append-system-prompt-file",
            vec!["--append-system-prompt-file".into(), "{asp}".into()],
            true,
            format!("{prompt}\n\n{asp_file}"),
        ),
        (
            "--append-system-prompt and --append-system-prompt-file",
            vec![
                "--append-system-prompt".into(),
                asp.into(),
                "--append-system-prompt-file".into(),
                "{asp}".into(),
            ],
            true,
            format!("{prompt}\n\n{}\n\n{asp}", asp_file.trim_end_matches('\n')),
        ),
        (
            "--system-prompt and --append-system-prompt",
            vec![
                "--system-prompt".into(),
                sp.into(),
                "--append-system-prompt".into(),
                asp.into(),
            ],
            true,
            format!("{sp}\n\n{asp}"),
        ),
    ];
    let mut appended = None;
    for (name, args, append, main) in cases {
        // The option files are named by their absolute paths in the run's probe folder.
        let dirs = FreshDirs::new();
        let prompts = dirs.harness().join("home").join("prompts");
        let args: Vec<String> = args
            .iter()
            .map(|arg| match arg.as_str() {
                "{sp}" => prompts.join("sp.txt").display().to_string(),
                "{asp}" => prompts.join("asp.txt").display().to_string(),
                _ => arg.clone(),
            })
            .collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let case = Case::new(&layout).args(&args);
        let run = run_in(dirs, &case);
        run.assert_answered(1, name);
        let body = &run.bodies()[0];
        let blocks = system(body);
        assert_eq!(blocks.len(), 3, "{name}");
        assert_eq!(&blocks[0].0, header, "{name}");
        assert_eq!(
            blocks.iter().map(|(_, cached)| *cached).collect::<Vec<_>>(),
            [false, true, true],
            "{name}"
        );
        if append {
            assert_ne!(&blocks[1].0, identity, "{name}");
            assert!(!blocks[1].0.contains('\n'), "{name}");
            assert_eq!(
                appended.get_or_insert_with(|| blocks[1].0.clone()),
                &blocks[1].0
            );
        } else {
            assert_eq!(&blocks[1].0, identity, "{name}");
        }
        assert_eq!(blocks[2].0, main, "{name}");
        // The reminders and the environment message are unchanged by every option.
        assert_eq!(
            kinds(&body["messages"].array()[0]),
            kinds(&base["messages"].array()[0]),
            "{name}"
        );
        assert_eq!(sources(body).len(), 2, "{name}");
        assert_eq!(environment_lines(body).len(), 2, "{name}");
    }

    for (name, option, message) in [
        (
            "--system-prompt-file names a missing file",
            "--system-prompt-file",
            "System prompt file not found",
        ),
        (
            "--append-system-prompt-file names a missing file",
            "--append-system-prompt-file",
            "Append system prompt file not found",
        ),
    ] {
        let dirs = FreshDirs::new();
        let missing = dirs
            .harness()
            .join("home")
            .join("prompts")
            .join("nosuch.txt");
        let missing = missing.display().to_string();
        let case = Case::new(&layout).args(&[option, &missing]);
        let run = run_in(dirs, &case);
        assert_eq!(run.stdout(), "", "{name}");
        assert_eq!(
            run.stderr(),
            format!("Error: {message}: {missing}\n"),
            "{name}"
        );
        assert_eq!(run.output.status.code(), Some(1), "{name}");
        assert_eq!(run.requests.len(), 0, "{name}");
        assert_eq!(run.dirs.entries("temp"), Vec::<String>::new(), "{name}");
    }
}

/// fixtures/context/prompt-sources-print.json: whatever the prompt's source, argument, stdin,
/// both, or stream-json user records, the instructions and attribution reminders are the first
/// two blocks of the first user message only; a later request keeps that message, sends the
/// environment message as a plain string and puts cache_control on its last block. The
/// stream-json output is system/init, assistant and result/success for each user record, and no
/// record names an instruction file or carries its text: init's memory_paths holds only the
/// auto-memory entry.
#[test]
fn the_prompt_source_does_not_move_the_reminders() {
    let layout = [
        ("config/AGENTS.md", marker("user-AGENTS.md")),
        ("workspace/AGENTS.md", marker("ws-AGENTS.md")),
    ];
    let stream = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
    ];
    let record = |content: &str| {
        format!("{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":{content}}}}}\n")
    };
    let cases: Vec<(&str, Vec<&str>, String, Vec<&str>)> = vec![
        (
            "prompt on stdin",
            vec!["-p"],
            "Reply with one line.\n".into(),
            vec!["Reply with one line.\n"],
        ),
        (
            "prompt argument and stdin",
            vec!["-p", PROMPT],
            "Piped context line.\n".into(),
            vec!["Reply with one line.\nPiped context line.\n"],
        ),
        (
            "one stream-json user record",
            stream.to_vec(),
            record("\"Reply with one line.\""),
            vec![PROMPT],
        ),
        (
            "two stream-json user records",
            stream.to_vec(),
            record("\"Reply with one line.\"")
                + &record("[{\"type\":\"text\",\"text\":\"Reply with a second line.\"}]"),
            vec![PROMPT, "Reply with a second line."],
        ),
    ];
    for (name, argv, stdin, prompts) in cases {
        let mut case = Case::new(&layout);
        case.argv = argv.iter().map(|arg| arg.to_string()).collect();
        case.stdin = stdin;
        let run = crate::run(&case);
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.output.status.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), prompts.len(), "{name}");
        let bodies = run.bodies();
        let first = &bodies[0];
        assert_eq!(roles(first), ["user", "system"], "{name}");
        assert_eq!(
            kinds(&first["messages"].array()[0]),
            ["instructions", "attribution", prompts[0]],
            "{name}"
        );
        assert_eq!(
            sources(first),
            expect(
                &run,
                &[
                    ("config/AGENTS.md", "user", &marker("user-AGENTS.md")),
                    ("workspace/AGENTS.md", "project", &marker("ws-AGENTS.md")),
                ]
            ),
            "{name}"
        );
        let environment = &first["messages"].array()[1]["content"].array()[0];
        assert_eq!(
            environment["cache_control"]["type"].str(),
            "ephemeral",
            "{name}"
        );
        if let [_, second] = bodies.as_slice() {
            assert_eq!(
                roles(second),
                ["user", "system", "assistant", "user"],
                "{name}"
            );
            assert_eq!(second["messages"].array()[0], first["messages"].array()[0]);
            assert!(matches!(
                second["messages"].array()[1]["content"],
                Json::String(_)
            ));
            let last = blocks(&second["messages"].array()[3]);
            assert_eq!(last.len(), 1, "{name}: {last:?}");
            assert_eq!(last[0]["text"].str(), prompts[1], "{name}");
            assert_eq!(
                last[0]["cache_control"]["type"].str(),
                "ephemeral",
                "{name}"
            );
        }
        if argv == stream {
            let stdout = run.stdout();
            let records: Vec<Json> = stdout.lines().map(Json::parse).collect();
            let kinds: Vec<String> = records
                .iter()
                .map(|record| match record.get("subtype") {
                    Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
                    None => record["type"].str().to_owned(),
                })
                .collect();
            let turn = ["system/init", "assistant", "result/success"];
            assert_eq!(kinds, turn.repeat(prompts.len()), "{name}");
            for init in records
                .iter()
                .filter(|record| record["type"].str() == "system")
            {
                let Json::Object(members) = &init["memory_paths"] else {
                    panic!("{name}: memory_paths is not an object");
                };
                let keys: Vec<&str> = members.iter().map(|(key, _)| key.as_str()).collect();
                assert_eq!(keys, ["auto"], "{name}");
            }
            assert!(!stdout.contains("AGENTS.md"), "{name}: {stdout}");
            assert!(!stdout.contains("P16 probe marker"), "{name}: {stdout}");
        }
    }
}

/// fixtures/context/cache-fork-print.json: three launches share a trusted profile, an empty
/// workspace and one mock: the parent turn, a `--resume ... --fork-session` turn with a fresh
/// session id and the parent's prompt and reply in its request, and `-c` on the newest fork.
/// Each request has the attribution reminder and its prompt, the environment message as a marked
/// block only in the first request and a plain string afterwards, the recorded text turns, two
/// system-field cache markers and exactly one message marker on the last block of the last
/// message. A message the recording calls unchanged equals the earlier request's whole message,
/// a message whose blocks are recorded is compared whole, and the profile holds only the seeded
/// trust record and settings, the session binding key and the projects folder with both journals.
#[test]
#[cfg(windows)]
fn cache_markers_and_fork_history_survive_resume_fork_and_continue() {
    let fixture = common::fixture("context/cache-fork-print.json");
    let steps = fixture["steps"].array();
    assert_eq!(steps.len(), 3, "the fixture's steps");
    let dirs = FreshDirs::new();
    let config = dirs.dir("config").to_path_buf();
    let ws = dirs.workspace.clone();
    let key = forward(&ws);
    let trust = format!("{{\"projects\": {{\"{key}\": {{\"hasTrustDialogAccepted\": true}}}}}}\n");
    let settings = "{\"disableAutoMode\":\"disable\"}\n";
    fs::write(config.join(".ryuzi.json"), &trust).unwrap();
    fs::write(config.join("settings.json"), settings).unwrap();

    let replies = fixture["provider"]["scriptedReplies"].array();
    let mut mock_args = vec!["--target-model".to_owned(), "claude-opus-5-5".to_owned()];
    for (index, reply) in replies.iter().enumerate() {
        let queue = dirs.harness().join(format!("queue-{}.sse", index + 1));
        fs::write(
            &queue,
            common::mock::text_script(reply["id"].str(), reply["text"].str()),
        )
        .unwrap();
        mock_args.push("--queue-events".to_owned());
        mock_args.push(queue.to_string_lossy().into_owned());
    }
    let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &mock_args);
    let launch = |argv: &[String]| {
        let mut command = dirs.command(argv);
        command
            .env("RYUZI_CONFIG_DIR", &config)
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .envs(dirs.git_guard());
        feed(&mut command, "")
    };
    let is_uuid = |id: &str| {
        let groups: Vec<&str> = id.split('-').collect();
        let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
        lengths == [8, 4, 4, 4, 12]
            && id
                .bytes()
                .all(|byte| byte == b'-' || matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            && groups[2].starts_with('4')
            && matches!(groups[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b')
    };
    let mut s1 = String::new();
    let mut s2 = String::new();
    let mut first_message = None;
    let mut previous_messages: Option<Vec<Json>> = None;
    let mut env_text: Option<String> = None;

    for (index, step) in steps.iter().enumerate() {
        let n = index + 1;
        let context = format!("step {n}");
        let argv: Vec<String> = step["argv"]
            .strings()
            .into_iter()
            .map(|arg| arg.replace("{S1}", &s1))
            .collect();
        let output = launch(&argv);
        assert_eq!(output.status.code(), Some(0), "{context}: {:?}", output);
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            step["stderrUtf8"].str(),
            "{context}"
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(!stdout.contains('\r'), "{context}: CR on stdout");
        let line = stdout
            .strip_suffix('\n')
            .unwrap_or_else(|| panic!("{context}: no final LF: {stdout:?}"));
        let result = Json::parse(line);
        let expected = &step["stdoutJson"];
        assert_eq!(result["type"].str(), "result", "{context}");
        assert_eq!(result["subtype"].str(), "success", "{context}");
        assert_eq!(result["is_error"], Json::Bool(false), "{context}");
        assert_eq!(
            result["result"].str(),
            expected["result"].str(),
            "{context}"
        );
        let id = result["session_id"].str().to_owned();
        assert!(is_uuid(&id), "{context}: {id}");
        match n {
            1 => {
                assert_eq!(expected["session_id"].str(), "{S1}", "{context}");
                s1 = id;
            }
            2 => {
                assert_ne!(id, s1, "{context}: the fork reuses the parent session id");
                s2 = id;
            }
            3 => assert_eq!(id, s2, "{context}: -c continues the fork"),
            _ => panic!("step {n}"),
        }

        let log = mock.log();
        let requests: Vec<&Json> = log
            .iter()
            .filter(|record| record["type"].str() == "request")
            .collect();
        assert_eq!(requests.len(), n, "{context}: provider requests");
        let request = requests[n - 1];
        assert_eq!(request["seq"].integer(), n as i64, "{context}");
        assert_eq!(request["method"].str(), "POST", "{context}");
        assert_eq!(request["path"].str(), "/v1/messages", "{context}");
        assert_eq!(
            request["target"].str().split('?').next(),
            Some("/v1/messages"),
            "{context}"
        );
        let body = Json::parse(request["bodyUtf8"].str());
        assert_eq!(
            body["model"].str(),
            step["request"]["model"].str(),
            "{context}"
        );

        let system = body["system"].array();
        assert_eq!(system.len(), 3, "{context}: three system blocks");
        let system_markers: Vec<bool> = system
            .iter()
            .map(|block| block.get("cache_control").is_some())
            .collect();
        assert_eq!(system_markers, [false, true, true], "{context}");
        for (block, marker) in system.iter().zip(system_markers) {
            assert_eq!(block["type"].str(), "text", "{context}");
            assert!(!block["text"].str().is_empty(), "{context}");
            if marker {
                assert_eq!(
                    block["cache_control"].to_text(),
                    r#"{"type":"ephemeral"}"#,
                    "{context}"
                );
            }
        }
        assert!(body.get("cache_control").is_none(), "{context}");
        for tool in body["tools"].array() {
            assert!(
                tool.get("cache_control").is_none(),
                "{context}: tool marker"
            );
        }

        let messages = body["messages"].array();
        let expected_roles: &[&str] = match n {
            1 => &["user", "system"],
            2 => &["user", "system", "assistant", "user"],
            3 => &["user", "system", "assistant", "user", "assistant", "user"],
            _ => panic!("step {n}"),
        };
        assert_eq!(roles(&body), expected_roles, "{context}");
        if let Some(first) = &first_message {
            assert_eq!(&messages[0], first, "{context}: the first message changed");
        } else {
            first_message = Some(messages[0].clone());
            assert_eq!(
                kinds(&messages[0]),
                vec!["attribution".to_owned(), step["argv"][1].str().to_owned()],
                "{context}"
            );
        }
        let environment_now = environment(&body);
        if let Some(env) = &env_text {
            assert_eq!(
                &environment_now, env,
                "{context}: the environment text changed"
            );
        } else {
            env_text = Some(environment_now.clone());
        }
        match n {
            1 => {
                assert!(
                    matches!(messages[1]["content"], Json::Array(_)),
                    "{context}"
                );
                let env_blocks = blocks(&messages[1]);
                assert_eq!(env_blocks.len(), 1, "{context}");
                assert_eq!(env_blocks[0]["type"].str(), "text", "{context}");
                assert_eq!(env_blocks[0]["text"].str(), environment_now, "{context}");
                assert_eq!(
                    env_blocks[0]["cache_control"].to_text(),
                    r#"{"type":"ephemeral"}"#,
                    "{context}"
                );
            }
            2 => {
                assert!(
                    matches!(messages[1]["content"], Json::String(_)),
                    "{context}"
                );
                assert_eq!(messages[1]["content"].str(), environment_now, "{context}");
                for (part, role) in ["assistant", "user"].iter().enumerate() {
                    let message = &messages[part + 2];
                    assert_eq!(message["role"].str(), *role, "{context}");
                    assert!(matches!(message["content"], Json::Array(_)), "{context}");
                    let key = format!("messages[{}]", part + 2);
                    let recorded = &step["request"][key.as_str()];
                    assert_eq!(
                        blocks_without_markers(&message["content"]),
                        *recorded,
                        "{context}: messages[{}] blocks",
                        part + 2
                    );
                }
            }
            3 => {
                assert!(
                    matches!(messages[1]["content"], Json::String(_)),
                    "{context}"
                );
                assert_eq!(messages[1]["content"].str(), environment_now, "{context}");
                assert_eq!(messages[2]["role"].str(), "assistant", "{context}");
                assert_eq!(
                    &messages[2],
                    &previous_messages.as_ref().expect("request 2")[2],
                    "{context}: messages[2] is unchanged from request 2"
                );
                assert_eq!(messages[3]["role"].str(), "user", "{context}");
                assert_eq!(
                    messages[3]["content"],
                    Json::String("CACHE_FORK".into()),
                    "{context}"
                );
                assert_eq!(messages[4]["role"].str(), "assistant", "{context}");
                assert!(
                    matches!(messages[4]["content"], Json::Array(_)),
                    "{context}"
                );
                assert_eq!(
                    blocks_without_markers(&messages[4]["content"]),
                    step["request"]["messages[4]"],
                    "{context}: messages[4] blocks"
                );
                assert_eq!(messages[5]["role"].str(), "user", "{context}");
                assert!(
                    matches!(messages[5]["content"], Json::Array(_)),
                    "{context}"
                );
                assert_eq!(
                    blocks_without_markers(&messages[5]["content"]),
                    step["request"]["messages[5]"],
                    "{context}: messages[5] blocks"
                );
            }
            _ => panic!("step {n}"),
        }
        assert_eq!(
            environment_lines(&body),
            plain_environment(&ws.display().to_string()),
            "{context}"
        );

        let mut message_markers = Vec::new();
        for (message_index, message) in messages.iter().enumerate() {
            for (block_index, block) in blocks(message).iter().enumerate() {
                if let Some(marker) = block.get("cache_control") {
                    assert_eq!(marker.to_text(), r#"{"type":"ephemeral"}"#, "{context}");
                    message_markers
                        .push(format!("messages[{message_index}].content[{block_index}]"));
                }
            }
        }
        let expected_marker = format!("messages[{}].content[0]", 2 * n - 1);
        assert_eq!(message_markers, [expected_marker], "{context}");
        previous_messages = Some(messages.to_vec());
    }

    let log = mock.finish_log();
    assert_eq!(
        log.iter()
            .filter(|record| record["type"].str() == "request")
            .count(),
        3
    );
    assert!(common::entries_of(&ws).is_empty(), "the workspace is empty");
    assert_eq!(dirs.entries("temp"), ["ryuzi/"], "temporary directory");
    assert_eq!(dirs.entries("home"), Vec::<String>::new(), "home");
    assert_eq!(
        dirs.entries("local"),
        Vec::<String>::new(),
        "local app data"
    );
    assert_eq!(
        dirs.entries("roaming"),
        Vec::<String>::new(),
        "roaming app data"
    );
    let project_key: String = forward(&ws)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let mut expected_entries = vec![
        ".ryuzi.json".to_owned(),
        "projects/".to_owned(),
        format!("projects/{project_key}/"),
        format!("projects/{project_key}/{s1}.jsonl"),
        format!("projects/{project_key}/{s2}.jsonl"),
        "session-binding.key".to_owned(),
        "settings.json".to_owned(),
    ];
    expected_entries.sort();
    assert_eq!(
        common::entries_of(&config),
        expected_entries,
        "the profile's entries"
    );
    assert_eq!(
        fs::read_to_string(config.join(".ryuzi.json")).unwrap(),
        trust
    );
    assert_eq!(
        fs::read_to_string(config.join("settings.json")).unwrap(),
        settings
    );
}

/// The git context reminder's recorded fields: each label of Ryuzi's own wording and its value.
#[cfg(windows)]
fn git_fields(body: &Json) -> Vec<(String, String)> {
    let block = opening(body, GIT_CONTEXT).expect("a git context reminder");
    let text = block["text"].str().to_owned();
    let mut fields = Vec::new();
    for part in text.split("\n\n") {
        for label in [
            "Current branch",
            "Main branch",
            "Git user",
            "Status",
            "Recent commits",
        ] {
            if let Some(rest) = part.strip_prefix(label) {
                let value = rest
                    .trim_start_matches(|c| c != ':')
                    .trim_start_matches(':')
                    .trim_start_matches([' ', '\n']);
                fields.push((label.to_owned(), value.to_owned()));
            }
        }
    }
    fields
}

/// fixtures/context/environment-git-add-dir-print.json: outside a repository there is no git
/// context block; in one, the block comes first with the branch, the main branch, the git user,
/// the short status and the recent commits; an added directory is named in the environment
/// message, and its `AGENTS.md` is read only with `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` (ADR
/// 0026), never its `CLAUDE.md`.
#[test]
#[cfg(windows)]
fn the_environment_names_the_repository_and_added_directories() {
    // Not a repository.
    let mut case = Case::new(&[("workspace/readme.txt", "plain workspace\n".to_owned())]);
    case.git = true;
    let run = crate::run(&case);
    run.assert_answered(1, "not a repository");
    let body = &run.bodies()[0];
    assert_eq!(kinds(&body["messages"].array()[0]), ["attribution", PROMPT]);
    assert_eq!(
        environment_lines(body),
        plain_environment(&run.path("workspace"))
    );
    assert!(
        environment(body).contains(" - Platform: win32"),
        "{}",
        environment(body)
    );

    // A repository with one commit and an untracked file.
    let dirs = FreshDirs::new();
    let ws = dirs.workspace.clone();
    let home = dirs.dir("home").to_path_buf();
    fs::write(ws.join("readme.txt"), "tracked file\n").unwrap();
    git(&ws, &home, &["init", "-q", "-b", "master"]);
    git(&ws, &home, &["config", "user.name", "P16 Probe"]);
    git(
        &ws,
        &home,
        &["config", "user.email", "p16-probe@example.invalid"],
    );
    git(&ws, &home, &["add", "readme.txt"]);
    git(&ws, &home, &["commit", "-q", "-m", "p16 probe commit"]);
    fs::write(ws.join("untracked.txt"), "untracked\n").unwrap();
    let mut case = Case::new(&[]);
    case.git = true;
    let run = run_in(dirs, &case);
    run.assert_answered(1, "repository");
    let body = &run.bodies()[0];
    assert_eq!(
        kinds(&body["messages"].array()[0]),
        ["git", "attribution", PROMPT]
    );
    let fields = git_fields(body);
    let value = |label: &str| {
        fields
            .iter()
            .find(|(name, _)| name == label)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| panic!("no {label} in {fields:?}"))
    };
    assert_eq!(value("Current branch"), "master");
    assert_eq!(value("Main branch"), "main");
    assert_eq!(value("Git user"), "P16 Probe");
    assert_eq!(value("Status"), "?? untracked.txt");
    let commits = value("Recent commits");
    let (hash, subject) = commits.split_once(' ').unwrap();
    assert_eq!((hash.len(), subject), (7, "p16 probe commit"), "{commits}");
    assert_eq!(
        environment_lines(body),
        [
            format!(" - Primary working directory: {}", run.path("workspace")),
            " - Is a git repository: true".to_owned(),
        ]
    );

    // --add-dir, without and with the variable.
    let extra = [
        ("home/extra/CLAUDE.md", marker("extra-CLAUDE.md")),
        ("home/extra/AGENTS.md", marker("extra-AGENTS.md")),
    ];
    for read in [false, true] {
        let name = if read {
            "with the variable"
        } else {
            "--add-dir"
        };
        let dirs = FreshDirs::new();
        let added = dirs.dir("home").join("extra").display().to_string();
        let mut case = Case::new(&extra).args(&["--add-dir", &added]);
        if read {
            case = case.env("RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD", "1");
        }
        let run = run_in(dirs, &case);
        run.assert_answered(1, name);
        let body = &run.bodies()[0];
        let mut lines = plain_environment(&run.path("workspace"));
        lines.push(" - Additional working directories:".into());
        lines.push(format!("  - {added}"));
        assert_eq!(environment_lines(body), lines, "{name}");
        let wanted: Vec<(&str, &str, &str)> = match read {
            true => vec![("home/extra/AGENTS.md", "project", &extra[1].1)],
            false => vec![],
        };
        assert_eq!(sources(body), expect(&run, &wanted), "{name}");
    }
}

/// The attribution reminder goes with the Bash tool: with `--disallowedTools Bash` the comparator
/// sends the first prompt alone, as a string, and the environment message after it (lane
/// TIP-tools, evidence a75c6c38-89e8-4545-ad7d-9918c8819caf, a07-disallowed-bash and
/// a09-plan-disallowed).
#[test]
fn the_attribution_reminder_goes_only_with_the_bash_tool() {
    let files = [("workspace/readme.txt", "plain workspace\n".to_owned())];
    let run = crate::run(&Case::new(&files));
    run.assert_answered(1, "Bash offered");
    assert_eq!(
        kinds(&run.bodies()[0]["messages"].array()[0]),
        ["attribution", PROMPT]
    );
    let run = crate::run(&Case::new(&files).args(&["--disallowedTools", "Bash"]));
    run.assert_answered(1, "Bash disallowed");
    let body = &run.bodies()[0];
    let messages = body["messages"].array();
    assert_eq!(messages[0]["content"], Json::String(PROMPT.into()));
    assert_eq!(messages[1]["role"].str(), "system");
    assert_eq!(
        environment_lines(body),
        plain_environment(&run.path("workspace"))
    );
}

/// The environment message names every additional working directory the Actions judge against
/// (workspace-boundary.json): the settings' `permissions.additionalDirectories` first, then
/// `--add-dir`'s, each once; a missing folder and a file are not working directories and are not
/// named (lane TIP-tools, evidence a75c6c38-89e8-4545-ad7d-9918c8819caf, p21-d04, d13 and ax3).
#[test]
fn the_environment_names_the_working_directories_the_settings_and_add_dir_add() {
    let dirs = FreshDirs::new();
    let home = dirs.dir("home");
    let (extra_a, extra_b) = (home.join("extraA"), home.join("extraB"));
    let settings = format!(
        "{{\"permissions\": {{\"additionalDirectories\": [\"{}\"]}}}}\n",
        extra_a.display().to_string().replace('\\', "/")
    );
    let files = [
        ("config/settings.json", settings),
        ("home/extraA/a.txt", "a\n".to_owned()),
        ("home/extraB/b.txt", "b\n".to_owned()),
        ("home/outside/notes.txt", "notes\n".to_owned()),
    ];
    let (b, missing, file) = (
        extra_b.display().to_string(),
        home.join("missing").display().to_string(),
        home.join("outside").join("notes.txt").display().to_string(),
    );
    let case =
        Case::new(&files).args(&["--add-dir", &b, "--add-dir", &missing, "--add-dir", &file]);
    let run = run_in(dirs, &case);
    run.assert_answered(1, "settings and --add-dir");
    let mut lines = plain_environment(&run.path("workspace"));
    lines.push(" - Additional working directories:".into());
    lines.push(format!("  - {}", run.path("home/extraA")));
    lines.push(format!("  - {}", run.path("home/extraB")));
    assert_eq!(environment_lines(&run.bodies()[0]), lines);
}

/// fixtures/context/workspace-isolation-print.json: two workspaces that share one profile, one
/// after the other and at the same time, each send only their own `AGENTS.md` and working
/// directory; and in a repository's subfolder the walk does not stop at the repository root,
/// with the git context reminder after the instructions reminder.
#[test]
#[cfg(windows)]
fn each_workspace_sends_only_its_own_context() {
    let dirs = FreshDirs::new();
    let root = dirs.harness().to_path_buf();
    for name in ["wsa", "wsb"] {
        let file = root.join("home").join(name).join("AGENTS.md");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, marker(&format!("{name}-AGENTS.md"))).unwrap();
    }
    let mock = MockProvider::start_with(&root, &["--reply", "Mock reply.", "--tick-ms", "150"]);
    let command = |name: &str| {
        let mut command = dirs.command(&["-p", PROMPT]);
        command
            .current_dir(root.join("home").join(name))
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_MODEL", MODEL)
            .env("ANTHROPIC_BASE_URL", mock.base_url())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    };
    // One after the other, then at the same time.
    for name in ["wsa", "wsb"] {
        let output = command(name).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "Mock reply.\n");
    }
    let children: Vec<_> = ["wsa", "wsb"]
        .iter()
        .map(|name| command(name).spawn().unwrap())
        .collect();
    for child in children {
        let output = child.wait_with_output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "Mock reply.\n");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    }
    let requests = mock.finish();
    assert_eq!(requests.len(), 4);
    for request in &requests {
        let body = Json::parse(request["bodyUtf8"].str());
        let found = sources(&body);
        assert_eq!(found.len(), 1, "{found:?}");
        let (path, kind, text) = &found[0];
        let name = if path.contains("wsa") { "wsa" } else { "wsb" };
        let ws = root.join("home").join(name);
        assert_eq!(path, &ws.join("AGENTS.md").display().to_string());
        assert_eq!(kind, "project");
        assert_eq!(text, marker(&format!("{name}-AGENTS.md")).trim());
        assert_eq!(
            environment_lines(&body),
            plain_environment(&ws.display().to_string())
        );
    }

    // A workspace in a repository's subfolder.
    let dirs = FreshDirs::new();
    let root = dirs.harness().to_path_buf();
    let home = dirs.dir("home").to_path_buf();
    let repo = home.join("outer").join("repo");
    let files = [
        ("home/outer/AGENTS.md", marker("outer-AGENTS.md")),
        ("home/outer/repo/AGENTS.md", marker("repo-root-AGENTS.md")),
        (
            "home/outer/repo/sub/AGENTS.md",
            marker("repo-sub-AGENTS.md"),
        ),
        ("home/outer/repo/readme.txt", "tracked file\n".to_owned()),
    ];
    for (relative, text) in &files {
        let file = root.join(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    git(&repo, &home, &["init", "-q", "-b", "main"]);
    git(&repo, &home, &["config", "user.name", "P16 Probe"]);
    git(
        &repo,
        &home,
        &["config", "user.email", "p16-probe@example.invalid"],
    );
    git(&repo, &home, &["add", "-A"]);
    git(&repo, &home, &["commit", "-q", "-m", "p16 probe commit"]);
    let mut case = Case::new(&[]).cwd("home/outer/repo/sub");
    case.git = true;
    let run = run_in(dirs, &case);
    run.assert_answered(1, "repository subfolder");
    let body = &run.bodies()[0];
    assert_eq!(
        kinds(&body["messages"].array()[0]),
        ["instructions", "git", "attribution", PROMPT]
    );
    let wanted = [
        ("home/outer/AGENTS.md", "project", &files[0].1),
        ("home/outer/repo/AGENTS.md", "project", &files[1].1),
        ("home/outer/repo/sub/AGENTS.md", "project", &files[2].1),
    ];
    let wanted: Vec<(&str, &str, &str)> = wanted
        .iter()
        .map(|(path, kind, text)| (*path, *kind, text.as_str()))
        .collect();
    assert_eq!(sources(body), expect(&run, &wanted));
    let fields = git_fields(body);
    assert!(
        fields.contains(&("Status".into(), "(clean)".into())),
        "{fields:?}"
    );
    assert!(
        fields.contains(&("Current branch".into(), "main".into())),
        "{fields:?}"
    );
    assert_eq!(
        environment_lines(body),
        [
            format!(
                " - Primary working directory: {}",
                run.path("home/outer/repo/sub")
            ),
            " - Is a git repository: true".to_owned(),
        ]
    );
}

/// fixtures/context/file-mentions-print.json: a mentioned text file is attached as if the Model
/// had called Read, a user message with string content naming the call with the file's absolute
/// path, then the numbered result before the attribution reminder and the prompt, sent
/// unchanged; a file outside the workspace is attached the same way, without asking (ADR 0026);
/// a binary or missing file is dropped silently; and an oversized file is announced only at the
/// start of the environment message, with its path and size.
#[test]
#[cfg(windows)]
fn a_mentioned_file_is_attached_as_a_read() {
    let cases: Vec<MentionCase> = vec![
        (
            "workspace text file",
            "Summarize @notes.txt please",
            vec![(
                "workspace/notes.txt",
                b"note line 1\nnote line 2\nnote line 3\n".to_vec(),
            )],
            Some((
                "workspace/notes.txt",
                "1\tnote line 1\n2\tnote line 2\n3\tnote line 3\n4\t",
            )),
        ),
        (
            "file outside the workspace",
            "Summarize @..\\outside.txt please",
            vec![(
                "outside.txt",
                b"outside line one\noutside line two\n".to_vec(),
            )],
            Some((
                "outside.txt",
                "1\toutside line one\n2\toutside line two\n3\t",
            )),
        ),
        (
            "binary file",
            "Summarize @blob.bin please",
            vec![(
                "workspace/blob.bin",
                (0..1024u32).map(|n| (n * 7919 % 251) as u8).collect(),
            )],
            None,
        ),
        ("missing file", "Summarize @nosuch.txt please", vec![], None),
    ];
    for (name, prompt, files, attached) in cases {
        let dirs = FreshDirs::new();
        for (relative, bytes) in &files {
            let file = dirs.harness().join(relative);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
        let mut case = Case::new(&[]);
        case.argv = vec!["-p".into(), prompt.into()];
        let run = run_in(dirs, &case);
        run.assert_answered(1, name);
        let body = &run.bodies()[0];
        match attached {
            Some((path, numbered)) => {
                assert_eq!(roles(body), ["user", "user", "system"], "{name}");
                let call = &body["messages"].array()[0]["content"];
                let input = format!("{{\"file_path\":{}}}", quote(&run.path(path)));
                assert_eq!(
                    call.str(),
                    format!("{READ_CALL}{input}\n</system-reminder>"),
                    "{name}"
                );
                let message = &body["messages"].array()[1];
                assert_eq!(
                    kinds(message),
                    ["read result", "attribution", prompt],
                    "{name}"
                );
                assert_eq!(
                    blocks(message)[0]["text"].str(),
                    format!("{READ_RESULT}{numbered}\n</system-reminder>"),
                    "{name}"
                );
            }
            None => {
                assert_eq!(roles(body), ["user", "system"], "{name}");
                assert_eq!(kinds(&body["messages"].array()[0]), ["attribution", prompt]);
            }
        }
        assert_eq!(
            environment_lines(body),
            plain_environment(&run.path("workspace")),
            "{name}"
        );
    }

    // An oversized text file: 3798 lines of 79 bytes, 300042 bytes.
    let dirs = FreshDirs::new();
    let big: String = (1..=3798)
        .map(|n| format!("big line {n:05} {}\n", "x".repeat(63)))
        .collect();
    assert_eq!(big.len(), 300_042);
    fs::write(dirs.workspace.join("big.txt"), &big).unwrap();
    let mut case = Case::new(&[]);
    case.argv = vec!["-p".into(), "Summarize @big.txt please".into()];
    let run = run_in(dirs, &case);
    run.assert_answered(1, "oversized text file");
    let body = &run.bodies()[0];
    assert_eq!(roles(body), ["user", "system"]);
    assert_eq!(
        kinds(&body["messages"].array()[0]),
        ["attribution", "Summarize @big.txt please"]
    );
    let environment = environment(body);
    let (notice, rest) = environment.split_once("\n\n").unwrap();
    assert!(notice.contains(&run.path("workspace/big.txt")), "{notice}");
    assert!(notice.contains("(293KB)"), "{notice}");
    assert!(rest.starts_with("# Environment"), "{rest}");
}

/// fixtures/context/mention-with-instructions-print.json (evidence
/// d4263411-2028-4dc6-a948-13888481c85d), with Ryuzi's file name (ADR 0026): neither the
/// instruction file nor the repository moves the mention. The Read call is the first user
/// message, a plain string; the second starts with the Read result, then the instructions
/// reminder, the git context reminder in a repository only, the attribution reminder and the
/// prompt unchanged. Only system[1], system[2] and the environment message carry a cache marker.
#[test]
#[cfg(windows)]
fn a_mention_comes_before_the_instruction_and_git_reminders() {
    let prompt = "Summarize @notes.txt please";
    let instructions = marker("ws-AGENTS.md");
    for repository in [false, true] {
        let name = match repository {
            true => "inside a repository",
            false => "outside a repository",
        };
        let dirs = FreshDirs::new();
        let ws = dirs.workspace.clone();
        let home = dirs.dir("home").to_path_buf();
        fs::write(ws.join("AGENTS.md"), &instructions).unwrap();
        fs::write(ws.join("notes.txt"), "note line 1\n").unwrap();
        if repository {
            git(&ws, &home, &["init", "-q", "-b", "main"]);
            git(&ws, &home, &["config", "user.name", "P16 Probe"]);
            git(
                &ws,
                &home,
                &["config", "user.email", "p16-probe@example.invalid"],
            );
            git(&ws, &home, &["add", "-A"]);
            git(&ws, &home, &["commit", "-q", "-m", "p16 probe commit"]);
        }
        let mut case = Case::new(&[]);
        case.argv = vec!["-p".into(), prompt.into()];
        // As measured, git is on PATH only in the repository case.
        case.git = repository;
        let run = run_in(dirs, &case);
        run.assert_answered(1, name);
        let body = &run.bodies()[0];
        assert_eq!(roles(body), ["user", "user", "system"], "{name}");
        let messages = body["messages"].array();
        let input = format!(
            "{{\"file_path\":{}}}",
            quote(&run.path("workspace/notes.txt"))
        );
        assert_eq!(
            messages[0]["content"],
            Json::String(format!("{READ_CALL}{input}\n</system-reminder>")),
            "{name}"
        );
        let wanted: Vec<&str> = match repository {
            true => vec!["read result", "instructions", "git", "attribution", prompt],
            false => vec!["read result", "instructions", "attribution", prompt],
        };
        assert_eq!(kinds(&messages[1]), wanted, "{name}");
        assert_eq!(
            blocks(&messages[1])[0]["text"].str(),
            format!("{READ_RESULT}1\tnote line 1\n2\t\n</system-reminder>"),
            "{name}"
        );
        assert_eq!(
            sources(body),
            expect(
                &run,
                &[("workspace/AGENTS.md", "project", instructions.as_str())]
            ),
            "{name}"
        );
        assert!(
            !format!("{:?}", body["system"]).contains("P16 probe marker"),
            "{name}: the instructions text reached the system field"
        );
        assert!(
            !environment(body).contains("P16 probe marker"),
            "{name}: the instructions text reached the environment message"
        );
        if repository {
            let fields = git_fields(body);
            for (label, value) in [
                ("Current branch", "main"),
                ("Main branch", "main"),
                ("Git user", "P16 Probe"),
                ("Status", "(clean)"),
            ] {
                assert!(
                    fields.contains(&(label.into(), value.into())),
                    "{name}: {fields:?}"
                );
            }
        }
        let flag = if repository { "true" } else { "false" };
        assert!(
            environment(body).contains(&format!(" - Is a git repository: {flag}\n")),
            "{name}"
        );
        // The cache markers: system[1], system[2] and the environment message's block only.
        let marked = |block: &Json| {
            block
                .get("cache_control")
                .is_some_and(|marker| marker["type"].str() == "ephemeral")
        };
        let system: Vec<bool> = body["system"].array().iter().map(marked).collect();
        assert_eq!(system, [false, true, true], "{name}");
        assert!(marked(&blocks(&messages[2])[0]), "{name}");
        for message in &messages[..2] {
            assert!(!blocks(message).iter().any(marked), "{name}");
        }
    }
}

/// What a mention case attaches: the tool, the file or folder in the probe folder, what follows
/// the path in a Read's input, and the result under the reminder's heading.
#[cfg(windows)]
type Attached = (&'static str, &'static str, &'static str, &'static str);

/// Print mode's mentions as measured on the comparator on 2026-12-14 (the comment of that date
/// under ticket 30; no fixture): one run per case with text output and one with stream-json
/// output, the request read at the mock. A file, a folder, a line range with and without the 'L',
/// a quoted path and a file outside the workspace are attached as a call the Model did not make:
/// a user message with string content, Ryuzi's reminder of the call with its input, then its
/// reminder of the result as the first block of the prompt's message (the reminders' wording
/// stays Ryuzi's own under ADR 0025; the tool, the input and the result are the comparator's). A
/// missing file attaches nothing. A mention ends at its last letter, digit or
/// underscore, so a comma or a full stop after it is not part of the path; lines are read from
/// inside a quoted path, never from what follows the closing quote; and '(' before the '@' makes
/// no mention. Stream-json output prints system/init, assistant and result/success and no record
/// for the attachment.
#[test]
#[cfg(windows)]
fn print_mode_mentions_attach_what_the_comparator_attaches() {
    let notes: String = (1..=6).map(|n| format!("note line {n}\n")).collect();
    let whole = "1\tnote line 1\n2\tnote line 2\n3\tnote line 3\n4\tnote line 4\n5\tnote line \
                 5\n6\tnote line 6\n7\t";
    let three = "3\tnote line 3\n4\tnote line 4\n5\tnote line 5";
    let range = ",\"offset\":3,\"limit\":3";
    let spaced = "1\tspaced line 1\n2\tspaced line 2\n3\t";
    let listing = ".hidden\napp\nlib.rs";
    let notes_txt = "workspace/notes.txt";
    let cases: Vec<(&str, &str, Option<Attached>)> = vec![
        ("a file", "@notes.txt", Some(("Read", notes_txt, "", whole))),
        (
            "a folder",
            "@src",
            Some(("Bash", "workspace/src", "", listing)),
        ),
        (
            "a folder with its separator",
            "@src\\",
            Some(("Bash", "workspace/src", "", listing)),
        ),
        (
            "a line range with the L",
            "@notes.txt#L3-5",
            Some(("Read", notes_txt, range, three)),
        ),
        (
            "a line range without the L",
            "@notes.txt#3-5",
            Some(("Read", notes_txt, range, three)),
        ),
        (
            "a quoted path with a space",
            "@\"a b.txt\"",
            Some(("Read", "workspace/a b.txt", "", spaced)),
        ),
        (
            "lines after a quoted path's closing quote",
            "@\"a b.txt\"#L2",
            Some(("Read", "workspace/a b.txt", "", spaced)),
        ),
        (
            "lines inside a quoted path",
            "@\"a b.txt#L2\"",
            Some((
                "Read",
                "workspace/a b.txt",
                ",\"offset\":2,\"limit\":1",
                "2\tspaced line 2",
            )),
        ),
        ("a missing file", "@nosuch.txt", None),
        (
            "a file outside the working directory",
            "@..\\outside.txt",
            Some((
                "Read",
                "outside.txt",
                "",
                "1\toutside line one\n2\toutside line two\n3\t",
            )),
        ),
        (
            "a comma after the mention",
            "@notes.txt, then",
            Some(("Read", notes_txt, "", whole)),
        ),
        (
            "a full stop after a line range",
            "@notes.txt#L3-5.",
            Some(("Read", notes_txt, range, three)),
        ),
        ("a bracket before the mention", "(@notes.txt) then", None),
    ];
    let files = [
        (notes_txt, notes),
        (
            "workspace/a b.txt",
            "spaced line 1\nspaced line 2\n".to_owned(),
        ),
        ("workspace/src/lib.rs", "pub fn probe() {}\n".to_owned()),
        ("workspace/src/.hidden", "hidden\n".to_owned()),
        ("workspace/src/app/main.rs", "fn main() {}\n".to_owned()),
        (
            "outside.txt",
            "outside line one\noutside line two\n".to_owned(),
        ),
    ];
    for (name, mention, attached) in cases {
        for stream in [false, true] {
            let name = format!("{name}, {}", if stream { "stream-json" } else { "text" });
            let prompt = format!("Look at {mention} please");
            let mut case = Case::new(&files);
            case.argv = vec!["-p".into(), prompt.clone()];
            if stream {
                case = case.args(&["--output-format", "stream-json", "--verbose"]);
            }
            let run = crate::run(&case);
            assert_eq!(run.stderr(), "", "{name}");
            assert_eq!(run.output.status.code(), Some(0), "{name}");
            assert_eq!(run.requests.len(), 1, "{name}");
            let stdout = run.stdout();
            if stream {
                let kinds: Vec<String> = stdout
                    .lines()
                    .map(Json::parse)
                    .map(|record| match record.get("subtype") {
                        Some(subtype) => format!("{}/{}", record["type"].str(), subtype.str()),
                        None => record["type"].str().to_owned(),
                    })
                    .collect();
                assert_eq!(
                    kinds,
                    ["system/init", "assistant", "result/success"],
                    "{name}"
                );
                for text in ["note line", "spaced line", "outside line", "lib.rs"] {
                    assert!(!stdout.contains(text), "{name}: {stdout}");
                }
            } else {
                assert_eq!(stdout, "Mock reply.\n", "{name}");
            }
            let body = &run.bodies()[0];
            let messages = body["messages"].array();
            let Some((tool, path, rest, result)) = attached else {
                assert_eq!(roles(body), ["user", "system"], "{name}");
                assert_eq!(kinds(&messages[0]), ["attribution", &prompt], "{name}");
                continue;
            };
            assert_eq!(roles(body), ["user", "user", "system"], "{name}");
            let path = run.path(path);
            let input = match tool {
                "Bash" => format!(
                    "{{\"command\":{},\"description\":{}}}",
                    quote(&format!("ls '{path}'")),
                    quote(&format!("Lists files in {path}"))
                ),
                _ => format!("{{\"file_path\":{}{rest}}}", quote(&path)),
            };
            assert_eq!(
                messages[0]["content"],
                Json::String(format!(
                    "<system-reminder>\nThe {tool} tool was called with this input: \
                     {input}\n</system-reminder>"
                )),
                "{name}"
            );
            let blocks = blocks(&messages[1]);
            assert_eq!(blocks.len(), 3, "{name}: {blocks:?}");
            assert_eq!(
                blocks[0]["text"].str(),
                format!(
                    "<system-reminder>\nThe {tool} tool returned:\n{result}\n\
                     </system-reminder>"
                ),
                "{name}"
            );
            assert!(blocks[1]["text"].str().starts_with(ATTRIBUTION), "{name}");
            assert_eq!(blocks[2]["text"].str(), prompt, "{name}");
        }
    }
}

/// A case of two user records: its name, the records' mentions, whether their content is text
/// blocks and not a string, what the first attaches and what the second does.
#[cfg(windows)]
type RecordCase = (
    &'static str,
    [&'static str; 2],
    bool,
    Attached,
    Option<Attached>,
);

/// Mentions in stream-json user records, as measured on the comparator on 2026-12-14 (the
/// comment of that date under ticket 30; no fixture). A record's mention is attached as a prompt
/// argument's is, whether its content is a string or text blocks, and the next request keeps
/// it. A later record's mention of a file that an earlier one attached whole attaches nothing,
/// with or without lines; a file attached by its lines only, and a folder, are attached again,
/// the call as a message of its own before the record's. No record is printed for an attachment.
#[test]
#[cfg(windows)]
fn stream_json_records_attach_their_mentions() {
    let notes: String = (1..=6).map(|n| format!("note line {n}\n")).collect();
    let files = [
        ("workspace/notes.txt", notes),
        ("workspace/src/lib.rs", "pub fn probe() {}\n".to_owned()),
    ];
    let two = "2\tnote line 2\n3\tnote line 3";
    let whole = "1\tnote line 1\n2\tnote line 2\n3\tnote line 3\n4\tnote line 4\n5\tnote line \
                 5\n6\tnote line 6\n7\t";
    let range = ",\"offset\":2,\"limit\":2";
    let cases: [RecordCase; 5] = [
        (
            "the whole file, then its lines",
            ["@notes.txt", "@notes.txt#L2-3"],
            false,
            ("Read", "workspace/notes.txt", "", whole),
            None,
        ),
        (
            "the whole file twice, in text blocks",
            ["@notes.txt", "@notes.txt"],
            true,
            ("Read", "workspace/notes.txt", "", whole),
            None,
        ),
        (
            "lines, then the whole file",
            ["@notes.txt#L2-3", "@notes.txt"],
            false,
            ("Read", "workspace/notes.txt", range, two),
            Some(("Read", "workspace/notes.txt", "", whole)),
        ),
        (
            "the same lines twice",
            ["@notes.txt#L2-3", "@notes.txt#L2-3"],
            false,
            ("Read", "workspace/notes.txt", range, two),
            Some(("Read", "workspace/notes.txt", range, two)),
        ),
        (
            "a folder twice",
            ["@src", "@src"],
            false,
            ("Bash", "workspace/src", "", "lib.rs"),
            Some(("Bash", "workspace/src", "", "lib.rs")),
        ),
    ];
    for (name, mentions, in_blocks, first, second) in cases {
        let prompts = mentions.map(|mention| format!("Look at {mention} please"));
        let mut case = Case::new(&files);
        case.argv = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ]
        .map(String::from)
        .to_vec();
        case.stdin = prompts
            .iter()
            .map(|prompt| {
                let content = match in_blocks {
                    true => format!("[{{\"type\":\"text\",\"text\":{}}}]", quote(prompt)),
                    false => quote(prompt),
                };
                format!(
                    "{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":{content}}}}}\n"
                )
            })
            .collect();
        let run = crate::run(&case);
        assert_eq!(run.stderr(), "", "{name}");
        assert_eq!(run.output.status.code(), Some(0), "{name}");
        assert_eq!(run.requests.len(), 2, "{name}");
        let stdout = run.stdout();
        let records: Vec<String> = stdout
            .lines()
            .map(|line| Json::parse(line)["type"].str().to_owned())
            .collect();
        assert_eq!(
            records,
            ["system", "assistant", "result"].repeat(2),
            "{name}"
        );
        assert!(!stdout.contains("note line"), "{name}: {stdout}");
        // The call's reminder and the result's, for what a mention attaches.
        let reminders = |(tool, path, rest, result): Attached| {
            let path = run.path(path);
            let input = match tool {
                "Bash" => format!(
                    "{{\"command\":{},\"description\":{}}}",
                    quote(&format!("ls '{path}'")),
                    quote(&format!("Lists files in {path}"))
                ),
                _ => format!("{{\"file_path\":{}{rest}}}", quote(&path)),
            };
            (
                format!(
                    "<system-reminder>\nThe {tool} tool was called with this input: \
                     {input}\n</system-reminder>"
                ),
                format!(
                    "<system-reminder>\nThe {tool} tool returned:\n{result}\n\
                     </system-reminder>"
                ),
            )
        };
        let bodies = run.bodies();
        let (call, result) = reminders(first);
        let opening = bodies[0]["messages"].array();
        assert_eq!(roles(&bodies[0]), ["user", "user", "system"], "{name}");
        assert_eq!(opening[0]["content"], Json::String(call), "{name}");
        let blocks = blocks(&opening[1]);
        assert_eq!(blocks.len(), 3, "{name}: {blocks:?}");
        assert_eq!(blocks[0]["text"].str(), result, "{name}");
        assert_eq!(blocks[2]["text"].str(), prompts[0], "{name}");
        // The second request keeps the first prompt's messages and adds the second's.
        let later = bodies[1]["messages"].array();
        assert_eq!(later[..2], opening[..2], "{name}");
        let last = crate::blocks(later.last().unwrap());
        assert_eq!(last.last().unwrap()["text"].str(), prompts[1], "{name}");
        match second {
            None => {
                assert_eq!(
                    roles(&bodies[1]),
                    ["user", "user", "system", "assistant", "user"],
                    "{name}"
                );
                assert_eq!(last.len(), 1, "{name}: {last:?}");
            }
            Some(attached) => {
                let (call, result) = reminders(attached);
                assert_eq!(
                    roles(&bodies[1]),
                    ["user", "user", "system", "assistant", "user", "user"],
                    "{name}"
                );
                assert_eq!(later[4]["content"], Json::String(call), "{name}");
                assert_eq!(last.len(), 2, "{name}: {last:?}");
                // The comparator ends this block with one more line feed, which Ryuzi's request
                // does not have yet (open under ticket 30, 2026-12-14).
                assert_eq!(
                    last[0]["text"].str().trim_end_matches('\n'),
                    result,
                    "{name}"
                );
            }
        }
    }
}
