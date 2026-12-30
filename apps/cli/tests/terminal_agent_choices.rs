//! What a background agent of the shell runs on, with the packaged binary on a pseudo console
//! against the mock Provider: the Model, the effort and the worktree its Agent call or its type
//! names (spec f12-background-and-delegated-work R12 and R61), what its metadata and /tasks tell
//! of them, and the agent files the shell takes up while it runs (R13). Each effort is read from
//! the request the mock received.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, post, sleep, text, tree, wait_for, wait_for_within, wait_gone,
    Capture, Probe, Step,
};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const MODEL: &str = "claude-opus-5-5";
/// What the main conversation's requests hold and no agent's does.
const MAIN: &str = "Start the agents.";
/// The footer once every agent has ended.
const ALL_ENDED: &str = "/tasks to see subagents";

/// A reply of the main conversation: an Agent call with this ID and input, or a text.
enum Say<'a> {
    Call(&'a str, Value),
    Text(&'a str),
}

/// A shell about to start in a workspace of its own, the replies queued for it, and the file
/// that lets the held ones go.
struct Run {
    probe: Probe,
    ws: PathBuf,
    queue: Vec<String>,
    gate: PathBuf,
}

/// What a run left: its folders, its screens, the bodies of its requests in the order they came,
/// and the agents' metadata.
struct Left {
    _probe: Probe,
    capture: Capture,
    bodies: Vec<Value>,
    metadata: Vec<Value>,
}

impl Run {
    fn new() -> Run {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        let gate = probe.dir("gate").join("agents");
        Run {
            probe,
            ws,
            queue: Vec::new(),
            gate,
        }
    }

    /// Queues `script` for a request that `rules` accept.
    fn script(&mut self, rules: &[String], script: &str) {
        let head = rules.join("\n");
        self.queue.push(format!("{head}\n\n{script}"));
    }

    /// Queues the main conversation's replies, in order.
    fn main(&mut self, says: &[Say]) {
        for say in says {
            let id = format!("msg_main{}", self.queue.len());
            let script = match say {
                Say::Call(call, input) => tool_use_script(&id, call, "Agent", &input.to_string()),
                Say::Text(text) => text_script(&id, text),
            };
            self.script(&[format!("@match {MAIN}")], &script);
        }
    }

    /// Queues the reply to the next request of the agent whose prompt is `prompt`, held until
    /// the gate opens when `held`.
    fn agent(&mut self, prompt: &str, reply: &str, held: bool) {
        let id = format!("msg_agent{}", self.queue.len());
        let mut rules = vec![format!("@match {prompt}"), format!("@unless {MAIN}")];
        rules.extend(held.then(|| format!("@hold {}", self.gate.display())));
        let script = text_script(&id, reply);
        self.script(&rules, &script);
    }

    /// Runs the shell through `steps`, whose `release` steps each do the next of `releases`, and
    /// leaves it.
    fn launch(
        self,
        steps: impl FnOnce(&dyn Fn(&str) -> Step) -> Vec<Step>,
        releases: Vec<Box<dyn FnOnce() + Send>>,
    ) -> Left {
        let queue = self.probe.dir("queue");
        let mut args = vec!["--reply".to_owned(), "NOTED".to_owned()];
        for (n, script) in self.queue.iter().enumerate() {
            let file = queue.join(format!("{n}.sse"));
            fs::write(&file, script).unwrap();
            args.push("--queue-events".to_owned());
            args.push(file.to_string_lossy().into_owned());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let folder = self.probe.dir("mock");
        let mock = MockProvider::start_with(&folder, &args);
        let done = Arc::new(AtomicBool::new(false));
        let (log, stop) = (folder.join("mock.jsonl"), done.clone());
        let releaser = thread::spawn(move || {
            for (n, release) in releases.into_iter().enumerate() {
                while !stop.load(Ordering::SeqCst) {
                    let ticks = (fs::read_to_string(&log).unwrap_or_default().lines())
                        .filter(|line| line.contains(r#""type":"tick""#))
                        .count();
                    if ticks > n {
                        break;
                    }
                    thread::sleep(Duration::from_millis(20));
                }
                release();
            }
        });
        let base = mock.base_url();
        let release = |label: &str| post(label, &format!("{base}/__mock/tick?n=0"));
        let mut steps = steps(&release);
        steps.extend(exit_by_ctrl_c_twice());
        let env = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("PATH", path_with_git()),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            ("GIT_TERMINAL_PROMPT", "0".to_owned()),
        ];
        // An agent's Write runs without a question.
        let args = ["--model", MODEL, "--permission-mode", "acceptEdits"];
        let capture = (self.probe).launch_with(&args, &self.ws, (120, 40), &steps, &env);
        done.store(true, Ordering::SeqCst);
        releaser.join().unwrap();
        let bodies = (mock.finish().iter())
            .filter(|request| request["path"].str() == "/v1/messages")
            .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
            .collect();
        assert_eq!(capture.exit_code(), 0);
        let root = self.probe.profile.join("projects");
        let metadata = (tree(&root).iter())
            .filter(|path| path.contains("subagents") && path.ends_with(".meta.json"))
            .map(|path| serde_json::from_slice(&fs::read(root.join(path)).unwrap()).unwrap())
            .collect();
        Left {
            _probe: self.probe,
            capture,
            bodies,
            metadata,
        }
    }
}

impl Left {
    /// The requests of the agent whose prompt is `prompt`.
    fn agent(&self, prompt: &str) -> Vec<&Value> {
        (self.bodies.iter())
            .filter(|body| {
                let text = body.to_string();
                text.contains(prompt) && !text.contains(MAIN)
            })
            .collect()
    }

    /// The first request of the agent whose prompt is `prompt`.
    fn first(&self, prompt: &str) -> &Value {
        let requests = self.agent(prompt);
        (requests.first()).unwrap_or_else(|| panic!("no request of {prompt}: {}", self.results()))
    }

    /// The Model and the effort of the first request of the agent whose prompt is `prompt`.
    fn sent(&self, prompt: &str) -> [String; 2] {
        let body = self.first(prompt);
        [&body["model"], &body["output_config"]["effort"]]
            .map(|value| value.as_str().unwrap_or("none").to_owned())
    }

    /// The metadata of the agent the Agent call `call` launched, without the members every agent
    /// has.
    fn metadata(&self, call: &str) -> Value {
        let found = (self.metadata.iter()).find(|meta| meta["toolUseId"] == call);
        let mut meta = found
            .unwrap_or_else(|| panic!("no metadata of {call}: {:?}", self.metadata))
            .clone();
        for same in [
            "agentType",
            "isBuiltIn",
            "description",
            "toolUseId",
            "spawnDepth",
            "requestShape",
            "requestNonInteractive",
        ] {
            meta.as_object_mut().unwrap().remove(same);
        }
        meta
    }

    /// The text of every tool result the main conversation got.
    fn results(&self) -> String {
        let main = (self.bodies.iter()).filter(|body| body.to_string().contains(MAIN));
        let results = main.flat_map(|body| {
            let messages = body["messages"].as_array().unwrap().iter();
            let blocks = messages.filter_map(|m| m["content"].as_array()).flatten();
            blocks
                .filter(|block| block["type"] == "tool_result")
                .map(|block| block["content"].to_string())
                .collect::<Vec<_>>()
        });
        results.collect::<Vec<_>>().join("\n")
    }

    fn rows(&self, label: &str) -> Vec<String> {
        let rows: &Json = &self.capture.screen(label)["rows"];
        rows.strings()
    }
}

/// An Agent call's input with `prompt`, described as `description`, and the members of `more`.
fn call(description: &str, prompt: &str, more: Value) -> Value {
    let mut input = json!({"description": description, "prompt": prompt});
    for (name, value) in more.as_object().unwrap() {
        input[name] = value.clone();
    }
    input
}

/// The folder that holds git, from the test's own PATH.
fn git_folder() -> PathBuf {
    let path = env::var_os("PATH").expect("PATH");
    env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH")
}

fn path_with_git() -> String {
    let system = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{system}\System32;{system};{}", git_folder().display())
}

/// Runs git in `dir` with a fixed author and no configuration but the repository's.
fn git(probe: &Probe, dir: &Path, args: &[&str]) {
    let output = Command::new(git_folder().join("git.exe"))
        .args(args)
        .current_dir(dir)
        .env("HOME", &probe.home)
        .env("USERPROFILE", &probe.home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Probe")
        .env("GIT_AUTHOR_EMAIL", "probe@example.invalid")
        .env("GIT_COMMITTER_NAME", "Probe")
        .env("GIT_COMMITTER_EMAIL", "probe@example.invalid")
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "git {args:?}: {errors}");
}

/// Writes the project's agent file `name`, whose front matter holds `front` too.
fn agent_file(ws: &Path, name: &str, front: &str) {
    let folder = ws.join(".ryuzi/agents");
    fs::create_dir_all(&folder).unwrap();
    let head = format!("name: {name}\ndescription: Described {name}\n{front}");
    let text = format!("---\n{head}---\nBODY_{name}\n");
    fs::write(folder.join(format!("{name}.md")), text).unwrap();
}

/// An isolated agent that the person stops leaves its files in its worktree. The transcript names
/// it under the stop, and `/tasks` while the agent runs, where it says that it works there, and
/// afterwards. The Model is sent nothing of the stop.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_stopped_agents_worktree_is_named() {
    let mut run = Run::new();
    fs::write(run.ws.join("note.txt"), "NOTE\n").unwrap();
    git(&run.probe, &run.ws, &["init", "-q", "-b", "main"]);
    git(&run.probe, &run.ws, &["add", "."]);
    git(&run.probe, &run.ws, &["commit", "-q", "-m", "Start"]);
    let isolated = json!({"isolation": "worktree"});
    run.main(&[
        Say::Call("toolu_work", call("Work agent", "AGENT_WORK", isolated)),
        Say::Text("ALL_LAUNCHED"),
        Say::Text("SECOND_ANSWER"),
    ]);
    let write = json!({"file_path": "made.txt", "content": "Made.\n"});
    let rules = ["@match AGENT_WORK".to_owned(), format!("@unless {MAIN}")];
    let script = tool_use_script("msg_w", "toolu_w", "Write", &write.to_string());
    run.script(&rules, &script);
    run.agent("AGENT_WORK", "NEVER", true);
    let ws = run.ws.clone();
    let left = run.launch(
        |_| {
            vec![
                wait_for("composer", MODEL),
                text("type-run", MAIN),
                keys("submit-run", &["Enter"]),
                wait_for_within("launched", "ALL_LAUNCHED", 60_000),
                sleep("working", 8_000),
                text("type-tasks", "/tasks"),
                sleep("typed-tasks", 300),
                keys("open-tasks", &["Enter"]),
                wait_for("tasks", "Works in a worktree:"),
                keys("close-tasks", &["Esc"]),
                sleep("closed", 500),
                keys("stop", &["Ctrl+C"]),
                wait_for_within("stopped", "Work agent left its worktree:", 60_000),
                text("type-second", "Again."),
                keys("submit-second", &["Enter"]),
                wait_for_within("second", "SECOND_ANSWER", 60_000),
                text("type-after", "/tasks"),
                sleep("typed-after", 300),
                keys("open-after", &["Enter"]),
                wait_for("after", "Enter to view"),
                keys("view-after", &["Enter"]),
                wait_for("viewed", "Left its worktree:"),
                keys("close-after", &["Esc"]),
                sleep("closed-after", 500),
            ]
        },
        Vec::new(),
    );
    let trees: Vec<PathBuf> = fs::read_dir(ws.join(".ryuzi/worktrees"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(trees.len(), 1, "{trees:?}");
    assert!(trees[0].join("made.txt").is_file());
    let name = trees[0].file_name().unwrap().to_str().unwrap();
    for step in ["tasks", "stopped", "viewed"] {
        let rows = left.rows(step);
        // A long path is broken between two rows.
        let shown: String = rows.iter().map(|row| row.trim()).collect();
        assert!(shown.contains(name), "{step}: {rows:#?}");
    }
    assert!(left
        .rows("after")
        .concat()
        .contains("Work agent   stopped · Opus 5.5"));
    let rows = left.rows("stopped");
    let mut below = rows.iter().filter(|row| !row.trim().is_empty());
    assert!(below.any(|row| row.contains("Background agents stopped")));
    let next = below.next().unwrap();
    assert!(next.contains("Work agent left its worktree:"), "{rows:#?}");
    let again = (left.bodies.iter()).find(|body| body.to_string().contains("Again."));
    assert!(!again.unwrap()["messages"].to_string().contains(name));
}

/// An agent runs on the Model and the effort its call names, else its type's, else the
/// Session's, and its metadata and its /tasks row tell what its requests carry. Its metadata
/// keeps the Model family a call names, as print mode's records do.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_agent_runs_on_what_its_call_or_its_type_names() {
    let mut run = Run::new();
    agent_file(&run.ws, "typed", "model: sonnet\neffort: high\n");
    let named = json!({"model": "haiku", "effort": "low"});
    let typed = json!({"subagent_type": "typed"});
    run.main(&[
        Say::Call("toolu_named", call("Named agent", "AGENT_NAMED", named)),
        Say::Call("toolu_typed", call("Typed agent", "AGENT_TYPED", typed)),
        Say::Call("toolu_plain", call("Plain agent", "AGENT_PLAIN", json!({}))),
        Say::Text("ALL_LAUNCHED"),
    ]);
    for prompt in ["AGENT_NAMED", "AGENT_TYPED", "AGENT_PLAIN"] {
        run.agent(prompt, "AGENT_DONE", true);
    }
    let gate = run.gate.clone();
    let left = run.launch(
        |release| {
            vec![
                wait_for("composer", MODEL),
                text("type-run", MAIN),
                keys("submit-run", &["Enter"]),
                wait_for_within("launched", "ALL_LAUNCHED", 60_000),
                text("type-tasks", "/tasks"),
                sleep("typed-tasks", 300),
                keys("open-tasks", &["Enter"]),
                wait_for("tasks", "Enter to view"),
                keys("close-tasks", &["Esc"]),
                release("release"),
                wait_for_within("ended", ALL_ENDED, 60_000),
            ]
        },
        vec![Box::new(move || fs::write(gate, "").unwrap())],
    );
    assert!(left.capture.waited("ended"));
    assert_eq!(left.sent("AGENT_NAMED"), ["claude-haiku-5-5", "low"]);
    assert_eq!(left.sent("AGENT_TYPED"), ["claude-sonnet-5-6", "high"]);
    assert_eq!(left.sent("AGENT_PLAIN"), [MODEL, "medium"]);
    assert_eq!(
        left.metadata("toolu_named"),
        json!({"model": "haiku", "resolvedModel": "claude-haiku-5-5", "effort": "low",
               "pickedEffortModel": MODEL, "finished": true})
    );
    assert_eq!(
        left.metadata("toolu_typed"),
        json!({"model": "claude-sonnet-5-6", "modelNotNamed": true, "effort": "high",
               "pickedEffortModel": MODEL, "finished": true})
    );
    assert_eq!(
        left.metadata("toolu_plain"),
        json!({"model": MODEL, "modelNotNamed": true, "effort": "medium",
               "launchedWithDefaults": true, "pickedEffortModel": MODEL, "finished": true})
    );
    let rows = left.rows("tasks");
    for row in [
        "Named agent   running · claude-haiku-5-5 · low effort",
        "Typed agent   running · Sonnet 5.6 · high effort",
        "Plain agent   running · Opus 5.5 · medium effort",
    ] {
        assert!(rows.iter().any(|drawn| drawn.contains(row)), "{rows:#?}");
    }
    // What the Model reads of the tool no longer says that the members do not work.
    let tools = left.bodies[0]["tools"].as_array().unwrap();
    let agent = tools.iter().find(|tool| tool["name"] == "Agent").unwrap();
    let told = agent["description"].as_str().unwrap();
    assert!(!told.contains("unsupported"), "{told}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn subagent_defaults_from_settings_reach_both_dispatch_paths() {
    const DIRECT: &str = "DIRECT_SETTINGS_AGENT";
    const WORKFLOW: &str = "WORKFLOW_SETTINGS_AGENT";
    let mut run = Run::new();
    let folder = run.ws.join(".ryuzi");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("settings.json"),
        json!({
            "permissions": {"allow": ["Workflow"]},
            "env": {
                "RYUZI_SUBAGENT_MODEL": "sonnet",
                "RYUZI_WORKFLOW_SUBAGENT_MODEL": "haiku",
                "RYUZI_SUBAGENT_EFFORT": "low"
            }
        })
        .to_string(),
    )
    .unwrap();
    run.main(&[Say::Call(
        "toolu_direct",
        call("Direct settings agent", DIRECT, json!({})),
    )]);
    let workflow = json!({
        "script": format!("export const meta = {{ name: 'settings-probe', description: 'Settings probe' }};
            return await agent('{WORKFLOW}');")
    });
    run.script(
        &[format!("@match {MAIN}")],
        &tool_use_script(
            "msg_workflow",
            "toolu_workflow",
            "Workflow",
            &workflow.to_string(),
        ),
    );
    run.main(&[Say::Text("ALL_LAUNCHED")]);
    for prompt in [DIRECT, WORKFLOW] {
        run.agent(prompt, "AGENT_DONE", false);
    }
    let left = run.launch(
        |_| {
            vec![
                wait_for("composer", MODEL),
                text("type-run", MAIN),
                keys("submit-run", &["Enter"]),
                wait_for_within(
                    "completed",
                    "Dynamic workflow \"Settings probe\" completed",
                    60_000,
                ),
            ]
        },
        vec![],
    );
    assert!(left.capture.waited("completed"));
    assert_eq!(
        [left.sent(DIRECT), left.sent(WORKFLOW)],
        [
            ["claude-sonnet-5-6".to_owned(), "low".to_owned()],
            ["claude-haiku-5-5".to_owned(), "low".to_owned()],
        ]
    );
}

/// An agent whose call names isolation "worktree" works in a git worktree of its own: one it
/// changed nothing in goes when it ends, from its metadata too, and one with a new file stays,
/// named there and by its notification. Its type's file can name the isolation, and "remote", without a remote
/// service, does the same in a repository.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_isolated_agent_works_in_a_worktree_of_its_own() {
    const PROMPTS: [&str; 4] = ["AGENT_CLEAN", "AGENT_KEPT", "AGENT_REMOTE", "AGENT_APART"];
    let mut run = Run::new();
    agent_file(&run.ws, "apart", "isolation: worktree\n");
    fs::write(run.ws.join("note.txt"), "NOTE\n").unwrap();
    git(&run.probe, &run.ws, &["init", "-q", "-b", "main"]);
    git(&run.probe, &run.ws, &["add", "."]);
    git(&run.probe, &run.ws, &["commit", "-q", "-m", "Start"]);
    let worktree = || json!({"isolation": "worktree"});
    let remote = json!({"isolation": "remote"});
    let typed = json!({"subagent_type": "apart"});
    run.main(&[
        Say::Call("toolu_clean", call("Clean agent", PROMPTS[0], worktree())),
        Say::Call("toolu_kept", call("Kept agent", PROMPTS[1], worktree())),
        Say::Call("toolu_remote", call("Remote agent", PROMPTS[2], remote)),
        Say::Call("toolu_apart", call("Apart agent", PROMPTS[3], typed)),
        Say::Text("ALL_LAUNCHED"),
    ]);
    let write = json!({"file_path": "made.txt", "content": "Made.
"});
    let rules = [format!("@match {}", PROMPTS[1]), format!("@unless {MAIN}")];
    let script = tool_use_script("msg_write", "toolu_write", "Write", &write.to_string());
    run.script(&rules, &script);
    for prompt in PROMPTS {
        run.agent(prompt, "AGENT_DONE", false);
    }
    let ws = run.ws.clone();
    let left = run.launch(
        |_| {
            vec![
                wait_for("composer", MODEL),
                text("type-run", MAIN),
                keys("submit-run", &["Enter"]),
                wait_for_within("launched", "ALL_LAUNCHED", 60_000),
                wait_for_within("ended", ALL_ENDED, 90_000),
            ]
        },
        Vec::new(),
    );
    let place = format!(
        "Primary working directory: {}\\.ryuzi\\worktrees\\agent-",
        ws.display()
    );
    for prompt in PROMPTS {
        let text = left.first(prompt)["messages"].to_string();
        assert!(text.replace("\\\\", "\\").contains(&place), "{text}");
    }
    assert!(left.capture.waited("ended"));
    let removed = json!({"model": MODEL, "modelNotNamed": true, "effort": "medium",
        "pickedEffortModel": MODEL, "finished": true});
    for call in ["toolu_clean", "toolu_remote", "toolu_apart"] {
        assert_eq!(left.metadata(call), removed, "{call}");
    }
    let kept = left.metadata("toolu_kept");
    let path = PathBuf::from(kept["worktreePath"].as_str().expect("the kept worktree"));
    assert!(path.join("made.txt").is_file(), "{}", path.display());
    let named = format!("<worktreePath>{}</worktreePath>", path.display());
    let told = |body: &Value| body.to_string().replace("\\\\", "\\").contains(&named);
    assert!(left.bodies.iter().any(told), "no notification names it");
    // Of the four worktrees the changed one is left, unlocked.
    let trees: Vec<PathBuf> = (fs::read_dir(ws.join(".ryuzi/worktrees")).unwrap())
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(trees.len(), 1, "{trees:?}");
    let name = path.file_name().unwrap();
    assert_eq!(trees[0].file_name().unwrap(), name);
    let registered = ws.join(".git/worktrees").join(name);
    assert!(registered.is_dir() && !registered.join("locked").exists());
}

/// The next prompt after an agent file was added, changed or removed takes the change up: the
/// Agent tool's list of types and what a call of one starts.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_next_prompt_takes_up_a_changed_agent_file() {
    let mut run = Run::new();
    agent_file(&run.ws, "leaving", "");
    let late = json!({"subagent_type": "late"});
    run.main(&[
        Say::Text("FIRST_ANSWER"),
        Say::Call("toolu_added", call("Late agent", "AGENT_ADDED", late)),
        Say::Text("SECOND_ANSWER"),
    ]);
    run.agent("AGENT_ADDED", "AGENT_DONE", false);
    let ws = run.ws.clone();
    let left = run.launch(
        |release| {
            vec![
                wait_for("composer", MODEL),
                text("type-first", MAIN),
                keys("submit-first", &["Enter"]),
                wait_for_within("first", "FIRST_ANSWER", 60_000),
                release("change"),
                sleep("changed", 1_000),
                text("type-second", "Use the new type."),
                keys("submit-second", &["Enter"]),
                wait_for_within("second", "SECOND_ANSWER", 60_000),
                sleep("settled", 3_000),
            ]
        },
        vec![Box::new(move || {
            agent_file(&ws, "late", "effort: low\n");
            fs::remove_file(ws.join(".ryuzi/agents/leaving.md")).unwrap();
        })],
    );
    let listed = |body: &Value, name: &str| {
        let line = format!("- {name}: Described {name}");
        body["messages"].to_string().contains(&line)
    };
    let first = &left.bodies[0];
    assert!(listed(first, "leaving") && !listed(first, "late"));
    let second = (left.bodies.iter())
        .find(|body| body.to_string().contains("Use the new type."))
        .expect("the second prompt's request");
    assert!(listed(second, "late"), "an added type is not listed");
    assert!(!listed(second, "leaving"), "a removed type is still listed");
    let sent = left.first("AGENT_ADDED");
    assert!(sent["system"].to_string().contains("BODY_late"));
    assert_eq!(sent["output_config"]["effort"], "low");
}

/// Only the agent folders of the Workspace trusted at the launch are read at a prompt: a
/// repository that appears above it while the shell runs brings in no folder nobody trusted.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_repository_that_appears_above_the_trusted_folder_adds_no_agent() {
    let mut run = Run::new();
    // Only outer/ws is trusted.
    let outer = run.probe.dir("outer");
    let ws = run.probe.dir("outer/ws");
    run.probe.seed_profile(&[&ws]);
    run.ws = ws.clone();
    agent_file(&ws, "own", "");
    agent_file(&outer, "alien", "effort: max\n");
    run.main(&[Say::Text("FIRST_ANSWER"), Say::Text("SECOND_ANSWER")]);
    let left = run.launch(
        |release| {
            vec![
                wait_for("composer", MODEL),
                text("type-first", MAIN),
                keys("submit-first", &["Enter"]),
                wait_for_within("first", "FIRST_ANSWER", 60_000),
                release("change"),
                sleep("changed", 1_000),
                text("type-second", "Again."),
                keys("submit-second", &["Enter"]),
                wait_for_within("second", "SECOND_ANSWER", 60_000),
            ]
        },
        vec![Box::new(move || {
            fs::create_dir(outer.join(".git")).unwrap();
            agent_file(&ws, "late", "");
        })],
    );
    let second = (left.bodies.iter())
        .find(|body| body.to_string().contains("Again."))
        .expect("the second prompt's request");
    let listed = |name: &str| {
        let line = format!("- {name}: Described {name}");
        second["messages"].to_string().contains(&line)
    };
    assert!(
        listed("late"),
        "the trusted folder is not read at the prompt"
    );
    assert!(!listed("alien"), "an untrusted folder's agent is offered");
}

/// The shell is left at once while an agent's worktree waits for an origin that never answers,
/// and no worktree, branch or registration of the agent's is left.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_shell_is_left_while_a_worktree_waits_for_an_origin_that_never_answers() {
    let mut run = Run::new();
    fs::write(run.ws.join("note.txt"), "NOTE\n").unwrap();
    git(&run.probe, &run.ws, &["init", "-q", "-b", "main"]);
    git(&run.probe, &run.ws, &["add", "."]);
    git(&run.probe, &run.ws, &["commit", "-q", "-m", "Start"]);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}/x.git", listener.local_addr().unwrap());
    let (reached, reaches) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut held = Vec::new();
        for socket in listener.incoming() {
            held.push(socket);
            let _ = reached.send(());
        }
    });
    git(&run.probe, &run.ws, &["remote", "add", "origin", &origin]);
    let isolated = json!({"isolation": "worktree"});
    run.main(&[
        Say::Call("toolu_slow", call("Slow agent", "AGENT_SLOW", isolated)),
        Say::Text("ALL_LAUNCHED"),
    ]);
    let ws = run.ws.clone();
    // The harness fails a shell that does not end once it was left.
    let left = run.launch(
        |_| {
            vec![
                wait_for("composer", MODEL),
                text("type-run", MAIN),
                keys("submit-run", &["Enter"]),
                wait_for_within("launched", "ALL_LAUNCHED", 60_000),
                sleep("making", 3_000),
            ]
        },
        Vec::new(),
    );
    assert!(reaches.try_recv().is_ok(), "git never reached origin");
    assert!(left.capture.waited("launched"));
    assert!(!left.bodies.iter().any(|b| !b.to_string().contains(MAIN)));
    let within = |folder: &str| fs::read_dir(ws.join(folder)).map_or(0, Iterator::count);
    for (folder, count) in [
        (".ryuzi/worktrees", 0),
        (".git/worktrees", 0),
        (".git/refs/heads", 1),
    ] {
        assert_eq!(within(folder), count, "{folder}");
    }
    assert_eq!(left.metadata("toolu_slow")["stoppedByUser"], true);
}

/// fixtures/background/draft-interrupt-120x40.json, transcriptview-none-late and
/// classic-viewed-none-late: Ctrl+C leaves the detailed transcript alone, then stops the agent
/// whose view is open and closes the view, and a Turn tells the Model of it. Neither press says
/// how to exit; the next one does.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_in_an_agents_view_stops_that_agent_and_tells_the_model() {
    const HINT: &str = "Press Ctrl-C again to exit";
    for settings in [r#"{"theme":"auto"}"#, r#"{"theme":"auto","tui":"default"}"#] {
        let mut run = Run::new();
        run.probe.write_settings(settings);
        run.main(&[
            Say::Call("toolu_alpha", call("Alpha task", "AGENT_ALPHA", json!({}))),
            Say::Call("toolu_beta", call("Beta task", "AGENT_BETA", json!({}))),
            Say::Text("ALL_LAUNCHED"),
            Say::Text("WAS_TOLD"),
        ]);
        run.agent("AGENT_ALPHA", "NEVER", true);
        run.agent("AGENT_BETA", "NEVER", true);
        let left = run.launch(
            |_| {
                vec![
                    wait_for("composer", MODEL),
                    text("type-run", MAIN),
                    keys("submit-run", &["Enter"]),
                    wait_for_within("launched", "Waiting for 2 background agents", 60_000),
                    keys("down-1", &["Down"]),
                    keys("down-2", &["Down"]),
                    keys("open", &["Enter"]),
                    wait_for("view", "Message @general-purpose"),
                    keys("ctrl-o", &["Ctrl+O"]),
                    wait_for("transcript", "Showing detailed transcript"),
                    keys("press-leave", &["Ctrl+C"]),
                    wait_for("left", "Message @general-purpose"),
                    keys("press-stop", &["Ctrl+C"]),
                    wait_for_within("told", "WAS_TOLD", 60_000),
                    keys("press-others", &["Ctrl+C"]),
                    wait_for("others", "Background agents stopped"),
                    wait_gone("disarmed", HINT),
                ]
            },
            Vec::new(),
        );
        let states = |step: &str| {
            let rows = left.rows(step);
            assert!(
                !rows.concat().contains(HINT),
                "{settings} {step}: {rows:#?}"
            );
            ["Alpha task", "Beta task"].map(|task| {
                let row = |row: &&String| row.contains("general-purpose") && row.contains(task);
                let row = rows.iter().rfind(row);
                let row = row.unwrap_or_else(|| panic!("{settings} {step}: {rows:#?}"));
                row.contains("stopped")
            })
        };
        assert_eq!(states("left"), [false, false], "{settings}");
        assert_eq!(states("told"), [true, false], "{settings}");
        assert_eq!(states("disarmed"), [true, true], "{settings}");
        let rows = left.rows("told").concat();
        assert!(rows.contains("Agent \"Alpha task\" was stopped by user"));
        assert!(!rows.contains("Background agents stopped"), "{settings}");
        let mut main = (left.bodies.iter()).filter(|body| body.to_string().contains(MAIN));
        let told = main.next_back().unwrap()["messages"].to_string();
        assert!(told.contains("toolu_alpha") && told.contains("was stopped by user"));
        assert!(!told.contains("Beta task\\\" was stopped"), "{told}");
    }
}

/// fixtures/background/draft-interrupt-120x40.json, agent-one-late, agent-one-up and
/// classic-agent-one-late: in both renderers the first Ctrl+C on a draft clears it and leaves the
/// agent at work, Up brings the draft back, and once it is cleared again the next Ctrl+C stops
/// the agent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_clears_a_draft_before_it_stops_the_agent() {
    const HINT: &str = "Press Ctrl-C again to exit";
    const STOPPED: &str = "Background agents stopped";
    for settings in [r#"{"theme":"auto"}"#, r#"{"theme":"auto","tui":"default"}"#] {
        let mut run = Run::new();
        run.probe.write_settings(settings);
        run.main(&[
            Say::Call("toolu_alpha", call("Alpha task", "AGENT_ALPHA", json!({}))),
            Say::Text("ALL_LAUNCHED"),
        ]);
        run.agent("AGENT_ALPHA", "NEVER", true);
        let left = run.launch(
            |_| {
                vec![
                    wait_for("composer", MODEL),
                    text("type-run", MAIN),
                    keys("submit-run", &["Enter"]),
                    wait_for_within("launched", "ALL_LAUNCHED", 60_000),
                    text("type-draft", "draft one"),
                    wait_for("draft", "draft one"),
                    keys("press-clear", &["Ctrl+C"]),
                    wait_gone("cleared", "draft one"),
                    wait_gone("disarmed", HINT),
                    keys("press-up", &["Up"]),
                    wait_for("back", "draft one"),
                    keys("press-clear-again", &["Ctrl+C"]),
                    wait_gone("cleared-again", "draft one"),
                    wait_gone("disarmed-again", HINT),
                    keys("press-stop", &["Ctrl+C"]),
                    wait_for("stopped", STOPPED),
                    wait_gone("disarmed-last", HINT),
                ]
            },
            Vec::new(),
        );
        for step in ["cleared", "back", "disarmed-again"] {
            let rows = left.rows(step);
            let working = |row: &String| row.contains("general-purpose  Alpha task");
            assert!(rows.iter().any(working), "{settings} {step}: {rows:#?}");
            assert!(!rows.concat().contains(STOPPED), "{settings} {step}");
        }
    }
}

/// fixtures/background/classic-launches-120x40.json, classic-two: in the classic renderer the
/// rows of two sub-agents that one Turn launched in two replies stay, and the reply after them
/// and the next Turn are drawn under them.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_classic_renderer_draws_the_reply_after_two_launches() {
    let mut run = Run::new();
    run.probe
        .write_settings(r#"{"theme":"auto","tui":"default"}"#);
    run.main(&[
        Say::Call("toolu_alpha", call("Alpha task", "AGENT_ALPHA", json!({}))),
        Say::Call("toolu_beta", call("Beta task", "AGENT_BETA", json!({}))),
        Say::Text("BOTH-LAUNCHED"),
        Say::Text("AFTER-DONE"),
    ]);
    run.agent("AGENT_ALPHA", "NEVER", true);
    run.agent("AGENT_BETA", "NEVER", true);
    let left = run.launch(
        |_| {
            vec![
                wait_for("composer", MODEL),
                text("type-run", MAIN),
                keys("submit-run", &["Enter"]),
                wait_for_within("launched", "Waiting for 2 background agents", 60_000),
                text("type-after", "Say after."),
                keys("submit-after", &["Enter"]),
                wait_for_within("after", "AFTER-DONE", 60_000),
            ]
        },
        Vec::new(),
    );
    let rows = left.rows("after");
    let drawn = [
        "● Agent(Alpha task)",
        "● Agent(Beta task)",
        "● BOTH-LAUNCHED",
        "❯ Say after.",
        "● AFTER-DONE",
    ];
    let at = drawn.map(|of| {
        let found: Vec<_> = (0..rows.len()).filter(|n| rows[*n] == of).collect();
        assert_eq!(found.len(), 1, "{of}: {rows:#?}");
        found[0]
    });
    assert!(at.is_sorted(), "{rows:#?}");
}
