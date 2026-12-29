//! `/statusline` starts the agent that sets the status line up, with leave to read the person's
//! own files until the next Turn starts, and the change to the settings asks
//! (tests/fixtures/terminal/statusline-setup-120x40.json). The home folder is the probe's own, and
//! its shell profile is made up.
#![cfg(windows)]
mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    checkpoint, exit_by_ctrl_c_twice, keys, text, wait_for, wait_gone, Capture, Probe, Step,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const MODEL: &str = "claude-opus-5-5";
/// What only the setup agent's instructions say.
const SETUP: &str = "You set up or change the status line";
const PS1: &str = r"PS1='\u@probe \W\$ '";
const ASKS_TO_READ: &str = "Do you want to proceed?";
const ASKS_TO_EDIT: &str = "Do you want to make this edit to settings.json?";

/// A home folder with a shell profile that sets PS1, a note and Ryuzi's own folder.
struct Home {
    probe: Probe,
    ws: PathBuf,
    scripts: Vec<String>,
}

impl Home {
    fn new(settings: Value) -> Home {
        let mut probe = Probe::new();
        probe.profile = probe.home.join(".ryuzi");
        fs::create_dir(&probe.profile).unwrap();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings(&serde_json::to_string_pretty(&settings).unwrap());
        fs::write(probe.home.join(".bashrc"), format!("{PS1}\n")).unwrap();
        fs::write(probe.home.join("note.txt"), "OTHER\n").unwrap();
        Home {
            probe,
            ws,
            scripts: Vec::new(),
        }
    }

    fn path(&self, name: &str) -> String {
        let path = name
            .split('/')
            .fold(self.probe.home.clone(), |p, n| p.join(n));
        path.to_string_lossy().into_owned()
    }

    /// The conversation's next reply, after the `directives` of the mock.
    fn main(&mut self, directives: &str, reply: &str) {
        self.reply(&format!("@unless {SETUP}{directives}"), reply);
    }

    /// The setup agent's next reply.
    fn setup(&mut self, directives: &str, reply: &str) {
        self.reply(&format!("@match {SETUP}{directives}"), reply);
    }

    fn reply(&mut self, directives: &str, reply: &str) {
        let path = self
            .probe
            .dir("scripts")
            .join(format!("{}.sse", self.scripts.len()));
        fs::write(&path, format!("{directives}\n\n{reply}")).unwrap();
        self.scripts.push(path.to_string_lossy().into_owned());
    }

    fn call(&self, tool: &str, input: Value) -> String {
        let id = format!("call_{}", self.scripts.len());
        tool_use_script("msg_call", &id, tool, &input.to_string())
    }

    fn read(&self, name: &str) -> String {
        self.call("Read", json!({"file_path": self.path(name)}))
    }

    /// The call of the setup agent, which the conversation makes for the command.
    fn start(&self) -> String {
        let prompt = "Set it up from PS1.";
        self.call(
            "Agent",
            json!({"description": "Set up status line", "prompt": prompt, "subagent_type": "statusline-setup"}),
        )
    }

    fn launch(&self, args: &[&str], steps: Vec<Step>) -> (Capture, Vec<Value>) {
        self.launch_with(args, steps, |_, _| ())
    }

    /// Runs `args` through `steps`, telling `observe` the label of each as it is done; a
    /// checkpoint waits for it. Gives the requests that offered tools.
    fn launch_with(
        &self,
        args: &[&str],
        mut steps: Vec<Step>,
        observe: impl Fn(&str, &MockProvider),
    ) -> (Capture, Vec<Value>) {
        let mut options = vec!["--target-tools"];
        for script in &self.scripts {
            options.extend(["--queue-events", script]);
        }
        let mock = MockProvider::start_with(&self.probe.dir("mock"), &options);
        steps.extend(exit_by_ctrl_c_twice());
        let args = [&["--model", MODEL], args].concat();
        let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
        let size = (120, 40);
        let capture = (self.probe).launch_observed(&args, &self.ws, size, &steps, &env, |record| {
            if let Some(label) = record.get("label") {
                observe(label.str(), &mock);
            }
        });
        assert_eq!(capture.exit_code(), 0);
        (capture, bodies_of(mock.finish()))
    }
}

/// The bodies of the requests that offered tools.
fn bodies_of(log: Vec<Json>) -> Vec<Value> {
    let bodies = (log.iter())
        .filter_map(|record| record.get("bodyUtf8"))
        .map(|body| serde_json::from_str(body.str()).unwrap());
    bodies
        .filter(|body: &Value| body["tools"].as_array().is_some_and(|it| !it.is_empty()))
        .collect()
}

/// Waits until `done` holds.
fn until(done: impl Fn() -> bool) {
    let limit = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < limit, "the mock saw no such request");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn is_setup(body: &Value) -> bool {
    body["system"].to_string().contains(SETUP)
}

/// The text of the tool results of `bodies`' last request, each with whether it is an error.
fn results<'a>(bodies: impl DoubleEndedIterator<Item = &'a Value>) -> Vec<(bool, String)> {
    let last = bodies.last().expect("a request");
    let messages = last["messages"].as_array().unwrap().iter();
    messages
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .filter(|block| block["type"] == "tool_result")
        .map(|block| (block["is_error"] == true, block["content"].to_string()))
        .collect()
}

fn command(line: &str) -> Vec<Step> {
    vec![
        wait_for("composer", MODEL),
        text("type", line),
        keys("submit", &["Enter"]),
    ]
}

/// default: the conversation is asked for the setup agent, the agent reads the shell profile and
/// the settings unasked, its edit of the settings asks, and the line it set is drawn.
#[test]
#[ignore = "pseudo-console lane"]
fn statusline_sets_the_line_up_once_the_person_agrees() {
    let mut home = Home::new(json!({"theme": "auto"}));
    home.main("", &home.start());
    home.main("", &text_script("m", "MAIN_ONE"));
    home.main("", &text_script("m", "MAIN_TWO"));
    home.setup("", &home.read(".bashrc"));
    home.setup("", &home.read(".ryuzi/settings.json"));
    let new = r#""theme": "auto",
  "statusLine": {"type": "command", "command": "printf PROBE_LINE"}"#;
    let edit = json!({"file_path": home.path(".ryuzi/settings.json"),
        "old_string": "\"theme\": \"auto\"", "new_string": new});
    home.setup("", &home.call("Edit", edit));
    home.setup("", &text_script("m", "SETUP_DONE"));
    let mut steps = command("/statusline");
    steps.extend([
        wait_for("asked", ASKS_TO_EDIT),
        keys("agree", &["Enter"]),
        wait_for("drawn", "PROBE_LINE"),
        wait_for("told", "MAIN_TWO"),
    ]);
    let (capture, bodies) = home.launch(&[], steps);

    let first = bodies[0]["messages"].to_string();
    for fact in [
        "<command-name>/statusline</command-name>",
        "statusline-setup",
        "PS1",
    ] {
        assert!(first.contains(fact), "{fact} in {first}");
    }
    assert!(!first.contains("<command-args>"), "{first}");
    let read = results(bodies.iter().filter(|body| is_setup(body)));
    assert_eq!(read.len(), 3, "{read:?}");
    assert!(read.iter().all(|(error, _)| !error), "{read:?}");
    assert!(read[0].1.contains("PS1="), "{read:?}");
    let asked = capture.screen("asked")["rows"].strings().join("\n");
    assert!(asked.contains("from the statusline-setup agent"), "{asked}");
    let settings = home.probe.settings();
    assert_eq!(settings["theme"].str(), "auto");
    assert_eq!(settings["statusLine"]["command"].str(), "printf PROBE_LINE");
}

/// background, esc-sub and background-next: after the command's Turn, ended or stopped, the agent
/// still reads the home folder unasked; once another prompt's Turn has started its read asks.
#[test]
#[ignore = "pseudo-console lane"]
fn the_setup_agent_reads_unasked_until_the_next_turn() {
    for stopped in [false, true] {
        let mut home = Home::new(json!({}));
        fs::write(home.probe.home.join("later.txt"), "LATER\n").unwrap();
        let gates = home.probe.dir("gates");
        let hold = |name: &str| format!("\n@hold {}", gates.join(name).display());
        home.main("", &home.start());
        // A stopped Turn never gets its reply.
        let held = if stopped {
            hold("never")
        } else {
            String::new()
        };
        home.main(&held, &text_script("m", "MAIN_ONE"));
        home.main("", &text_script("m", "MAIN_TWO"));
        home.main("", &text_script("m", "MAIN_THREE"));
        home.setup("", &home.read(".bashrc"));
        home.setup(&hold("ended"), &home.read("note.txt"));
        home.setup(&hold("two"), &home.read("later.txt"));
        home.setup("", &text_script("m", "SETUP_DONE"));
        let mut steps = command("/statusline");
        steps.push(wait_for("started", "Set up status line"));
        steps.extend(match stopped {
            true => vec![
                keys("stop", &["Escape"]),
                checkpoint(wait_for("ended", "Interrupted")),
            ],
            false => vec![checkpoint(wait_for("ended", "MAIN_ONE"))],
        });
        steps.extend([
            text("say", "Say two."),
            keys("send", &["Enter"]),
            checkpoint(wait_for("two", "MAIN_TWO")),
            wait_for("asked", ASKS_TO_READ),
            keys("agree", &["Enter"]),
            wait_for("told", "MAIN_THREE"),
        ]);
        let (capture, bodies) = home.launch_with(&[], steps, |label, mock| {
            if ["ended", "two"].contains(&label) {
                fs::write(gates.join(label), "").unwrap();
            }
            if label == "ended" {
                // The agent has read the note before the next prompt is typed.
                until(|| {
                    bodies_of(mock.log())
                        .iter()
                        .filter(|it| is_setup(it))
                        .count()
                        == 3
                });
            }
        });
        let asked = capture.screen("asked")["rows"].strings().join("\n");
        assert!(asked.contains("later.txt"), "{asked}");
        assert!(asked.contains("from the statusline-setup agent"), "{asked}");
        let read = results(bodies.iter().filter(|body| is_setup(body)));
        assert!(!read[0].0 && read[0].1.contains("PS1="), "{read:?}");
        assert!(!read[1].0 && read[1].1.contains("OTHER"), "{read:?}");
        assert!(!read[2].0 && read[2].1.contains("LATER"), "{read:?}");
    }
}

/// notified and default: the agent's end starts a Turn that may read nothing unasked.
#[test]
#[ignore = "pseudo-console lane"]
fn the_turn_that_tells_of_the_agents_end_asks_to_read() {
    let mut home = Home::new(json!({}));
    home.main("", &home.start());
    home.main("", &text_script("m", "MAIN_ONE"));
    home.main("", &home.read(".bashrc"));
    home.setup("", &text_script("m", "SETUP_DONE"));
    let mut steps = command("/statusline");
    steps.extend([
        wait_for("asked", ASKS_TO_READ),
        keys("refuse", &["Escape"]),
        wait_for("stopped", "Interrupted"),
    ]);
    let (capture, _) = home.launch(&[], steps);
    let asked = capture.screen("asked")["rows"].strings().join("\n");
    assert!(asked.contains(".bashrc"), "{asked}");
    assert!(
        !asked.contains("from the statusline-setup agent"),
        "{asked}"
    );
}

/// deny-agent: the refused call says why on the screen and to the Model, and no agent starts.
#[test]
#[ignore = "pseudo-console lane"]
fn a_denied_setup_agent_is_named_and_not_started() {
    let mut home = Home::new(json!({"permissions": {"deny": ["Agent(statusline-setup)"]}}));
    home.main("", &home.start());
    home.main("", &text_script("m", "MAIN_ONE"));
    let mut steps = command("/statusline use my prompt");
    steps.push(wait_for("ended", "MAIN_ONE"));
    let (capture, bodies) = home.launch(&[], steps);
    let why = "Agent type 'statusline-setup' has been denied by permission rule";
    let screen = capture.screen("ended")["rows"].strings().join("\n");
    assert!(screen.contains(&format!("Error: {why}")), "{screen}");
    let told = results(bodies.iter());
    assert!(told[0].0 && told[0].1.contains(why), "{told:?}");
    assert!(!bodies.iter().any(is_setup));
    let first = bodies[0]["messages"].to_string();
    assert!(
        first.contains("<command-args>use my prompt</command-args>"),
        "{first}"
    );
}

/// A reopened Session runs the command as a fresh one does, and holds no leave from before.
#[test]
#[ignore = "pseudo-console lane"]
fn a_reopened_session_starts_without_the_leave() {
    let mut home = Home::new(json!({}));
    home.main("", &home.read(".bashrc"));
    home.main("", &text_script("m", "MAIN_ONE"));
    let mut steps = command("/statusline");
    steps.push(wait_for("ended", "MAIN_ONE"));
    let (_, bodies) = home.launch(&[], steps);
    assert!(!results(bodies.iter())[0].0);

    home.scripts.clear();
    home.main("", &home.read("note.txt"));
    home.main("", &home.read("note.txt"));
    home.main("", &text_script("m", "MAIN_TWO"));
    let mut steps = vec![
        // The mock's address, which the first launch did not have, is another recipient.
        wait_for("consent", "Send conversation history to anthropic?"),
        common::shell::sleep("consent ready", common::shell::CONSENT_QUIET_MS),
        keys("yes", &["Up", "Enter"]),
        wait_for("reopened", "MAIN_ONE"),
        text("say", "Read it."),
        keys("send", &["Enter"]),
        wait_for("asked", ASKS_TO_READ),
        keys("refuse", &["Escape"]),
        wait_for("stopped", "Interrupted"),
    ];
    steps.extend([
        text("again", "/statusline"),
        keys("submit", &["Enter"]),
        wait_for("ended", "MAIN_TWO"),
    ]);
    let (_, bodies) = home.launch(&["--continue"], steps);
    let read = results(bodies.iter());
    let last = read.last().unwrap();
    assert!(!last.0 && last.1.contains("OTHER"), "{read:?}");
}

/// live: with no key pressed the shell takes up what another program writes to a settings file. A
/// line shows, another takes its place, a file that is not whole JSON or that turns the hooks off
/// leaves none, and a whole one shows its line again.
#[test]
#[ignore = "pseudo-console lane"]
fn an_idle_shell_takes_up_a_line_that_another_program_sets() {
    let home = Home::new(json!({}));
    let line = |command: &str| json!({"statusLine": {"type": "command", "command": command}, "disableAllHooks": false});
    let whole = |command: &str| serde_json::to_string_pretty(&line(command)).unwrap();
    let steps = vec![
        checkpoint(wait_for("composer", MODEL)),
        checkpoint(wait_for("set", "LINE_A")),
        checkpoint(wait_for("replaced", "LINE_B")),
        checkpoint(wait_gone("broken", "LINE_B")),
        checkpoint(wait_for("whole", "LINE_C")),
        wait_gone("off", "LINE_C"),
    ];
    let project = home.ws.join(".ryuzi");
    fs::create_dir(&project).unwrap();
    home.launch_with(&[], steps, |label, _| match label {
        "composer" => home.probe.write_settings(&whole("printf LINE_A")),
        "set" => fs::write(project.join("settings.json"), whole("printf LINE_B")).unwrap(),
        "replaced" => {
            home.probe.write_settings("{}");
            let whole = whole("printf LINE_C");
            fs::write(project.join("settings.json"), &whole[..whole.len() / 2]).unwrap();
        }
        "broken" => {
            fs::write(project.join("settings.json"), whole("printf LINE_C")).unwrap();
        }
        "whole" => fs::write(
            project.join("settings.local.json"),
            r#"{"disableAllHooks": true}"#,
        )
        .unwrap(),
        _ => {}
    });
}
