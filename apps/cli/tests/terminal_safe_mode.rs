//! `--safe-mode` in the shell, over a profile and a Workspace that hold every customization
//! (F09 R7, tests/fixtures/settings/safe-mode-120x40.json): the notice under the header, the
//! lists, the panels, the keys and the jobs, and `/statusline` (F02 R28).
#![cfg(windows)]

mod common;
#[path = "common/customized.rs"]
mod customized;

use std::fs;
use std::path::PathBuf;

use common::json::Json;
use common::mock::{text_script, MockProvider};
use common::shell::{
    cell_styles, exit_by_ctrl_c_twice, keys, row, text, wait_for, wait_gone, Capture, Probe, Step,
};
use customized::{marks, Customized};
use serde_json::Value;

const MODEL: &str = "claude-opus-5-5";
const SIZE: (usize, usize) = (120, 40);
const DETAILED: &str = "Showing detailed transcript";

fn recorded() -> Value {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/settings/safe-mode-120x40.json"
    ))
    .unwrap();
    fixture["expected"].clone()
}

struct Bench {
    probe: Probe,
    ws: PathBuf,
    made: Customized,
}

impl Bench {
    fn new() -> Bench {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        let made = Customized::new(&probe.profile, &ws, &probe.dir("out"));
        Bench { probe, ws, made }
    }

    /// The shell with `args` and `env` through `steps`, with colours, and its requests.
    fn launch(
        &self,
        args: &[&str],
        env: &[(&'static str, String)],
        mut steps: Vec<Step>,
    ) -> (Capture, Vec<String>) {
        let replies = ["REPLY_ONE", "REPLY_TWO", "REPLY_THREE"];
        let mut options = vec!["--target-tools".to_owned()];
        for reply in replies {
            let path = self.probe.dir("scripts").join(format!("{reply}.sse"));
            fs::write(&path, text_script("msg", reply)).unwrap();
            options.extend([
                "--queue-events".to_owned(),
                path.to_string_lossy().into_owned(),
            ]);
        }
        let options: Vec<&str> = options.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&self.probe.dir("mock"), &options);
        steps.extend(exit_by_ctrl_c_twice());
        // No `--model`: a shell takes `--plugin-dir` without other options only.
        let base = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        let env = [&base, env].concat();
        let capture = (self.probe).launch_coloured(args, &self.ws, SIZE, &steps, &env);
        assert_eq!(capture.exit_code(), 0);
        let bodies = (mock.finish().iter())
            .map(|request| request["bodyUtf8"].str().to_owned())
            .collect();
        (capture, bodies)
    }
}

fn rows(screen: &Json) -> Vec<String> {
    (0..SIZE.1).map(|index| row(screen, index)).collect()
}

/// `screen` holds the recorded `texts` in rows that follow one another.
fn holds(screen: &Json, texts: &Value) {
    let texts: Vec<&str> = (texts.as_array().unwrap().iter())
        .map(|text| text.as_str().unwrap())
        .collect();
    let rows = rows(screen);
    let found = rows.windows(texts.len()).any(|window| window == texts);
    assert!(found, "{texts:#?} in {rows:#?}");
}

fn submit(label: &str, line: &str) -> [Step; 2] {
    [text(label, line), keys("submit", &["Enter"])]
}

/// Without safe mode the shell shows and runs what the next test expects to be off.
#[test]
#[ignore = "pseudo-console lane"]
fn a_normal_shell_shows_every_customization() {
    let bench = Bench::new();
    // The shell runs no hook of an installed plugin, but those of one the launch names.
    let (capture, bodies) = bench.launch(
        &["--plugin-dir", "given"],
        &[],
        vec![
            wait_for("line", "MARK status line"),
            text("menu", "/project-"),
            wait_for("listed", "MARK project-command"),
            keys("clear", &["Ctrl+U"]),
            wait_gone("cleared", "MARK project-command"),
            keys("bound", &["Ctrl+E"]),
            wait_for("toggled", DETAILED),
            keys("back", &["Ctrl+O"]),
            wait_gone("composer", DETAILED),
            text("prompt", "Say one."),
            keys("submit", &["Enter"]),
            wait_for("answered", "REPLY_ONE"),
        ],
    );
    let screen = rows(capture.screen("line")).join("\n");
    assert!(!screen.contains("afe mode"), "{screen}");
    assert!(!marks(&bodies.concat()).is_empty());
    let ran = bench.made.ran();
    for name in ["user", "project", "given", "status-line"] {
        assert!(ran.iter().any(|ran| ran == name), "{name}: {ran:?}");
    }
    assert!(!bench.made.started().is_empty());
}

/// `start`, `menu`, `keys`, `clear` and `jobs`.
#[test]
#[ignore = "pseudo-console lane"]
fn a_safe_mode_shell_shows_and_runs_none() {
    let recorded = recorded();
    let bench = Bench::new();
    let jobs = bench.made.schedule();
    let saved = fs::read(&jobs).unwrap();
    let mut steps = vec![
        wait_for("start", "start a normal session there to run them."),
        text("menu", "/project-"),
        wait_for("typed", "❯\u{a0}/project-"),
        keys("clear-draft", &["Ctrl+U"]),
        wait_gone("cleared", "/project-"),
        text("prompt", "Say one"),
        keys("bound", &["Ctrl+E"]),
        text("more", " more."),
        wait_for("still", "❯\u{a0}Say one more."),
        keys("submit", &["Enter"]),
        wait_for("answered", "REPLY_ONE"),
    ];
    steps.extend(submit("clear", "/clear"));
    steps.push(wait_gone("new", "REPLY_ONE"));
    steps.extend(submit("again", "Say two."));
    steps.push(wait_for("second", "REPLY_TWO"));
    let (capture, bodies) = bench.launch(&["--safe-mode", "--plugin-dir", "given"], &[], steps);

    let start = capture.screen("start");
    let notice = &recorded["start"]["notice"];
    for (at, text) in notice.as_array().unwrap().iter().enumerate() {
        let index = 5 + at;
        assert_eq!(row(start, index), text.as_str().unwrap());
        let colour = recorded["start"]["colours"][at].as_str().unwrap();
        assert_eq!(cell_styles(start, index)[2], format!("fg={colour}"));
    }
    // Ryuzi's rows do not name the restricted mode, which it does not have.
    let told = rows(start).join(" ");
    let told = told.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(told.contains("∷ Scheduled tasks saved in the folder this session started in won't run, because the session is in safe mode. They stay saved."), "{told}");
    for label in ["typed", "still", "second"] {
        let screen = rows(capture.screen(label)).join("\n");
        assert!(!screen.contains("MARK"), "{label}: {screen}");
        assert!(!screen.contains(DETAILED), "{label}: {screen}");
    }
    holds(capture.screen("second"), notice);

    assert!(bodies.len() >= 2);
    assert_eq!(marks(&bodies.concat()), [""; 0]);
    assert_eq!(bench.made.ran(), [""; 0]);
    assert_eq!(bench.made.started(), [""; 0]);
    assert_eq!(fs::read(&jobs).unwrap(), saved);
}

/// `hooks`, `skills`, `memory`, `theme` and `reloadSkills`.
#[test]
#[ignore = "pseudo-console lane"]
fn the_panels_say_that_safe_mode_is_on() {
    let recorded = recorded();
    let bench = Bench::new();
    let mut steps = vec![wait_for("start", "Restart without --safe-mode")];
    for (label, command, shown) in [
        ("hooks", "/hooks", "Esc to close"),
        ("skills", "/skills", "Esc to close"),
        ("memory", "/memory", "Esc to close"),
        ("theme", "/theme", "Esc to cancel"),
    ] {
        steps.extend(submit("type", command));
        steps.push(wait_for(label, shown));
        steps.push(keys("close", &["Esc"]));
        steps.push(wait_gone("closed", shown));
    }
    steps.extend(submit("reload", "/reload-skills"));
    steps.push(wait_for("reloaded", "Reloaded skills:"));
    let (capture, bodies) = bench.launch(&["--safe-mode"], &[], steps);
    let named = |screen: &Json| rows(screen).join("\n");
    holds(capture.screen("skills"), &recorded["skills"]["rows"]);
    holds(capture.screen("memory"), &recorded["memory"]["notice"]);
    holds(capture.screen("theme"), &recorded["theme"]["notice"]);
    let hooks = named(capture.screen("hooks"));
    let first = recorded["hooks"]["notice"][0].as_str().unwrap();
    assert!(hooks.contains(first), "{hooks}");
    assert!(
        hooks.contains("[User]") && hooks.contains("[Project]"),
        "{hooks}"
    );
    assert!(!hooks.contains("[Plugin]"), "{hooks}");
    let theme = named(capture.screen("theme"));
    assert!(theme.contains("❯   Auto (match terminal)"), "{theme}");
    assert!(
        !theme.contains("New custom theme") && !theme.contains("MARK"),
        "{theme}"
    );
    let reloaded = named(capture.screen("reloaded"));
    let told = recorded["reloadSkills"].as_str().unwrap();
    assert!(reloaded.contains(told), "{reloaded}");
    assert_eq!(bodies, [""; 0]);
    assert_eq!(bench.made.ran(), [""; 0]);
}

/// terminal/statusline-setup-120x40.json, `safe` and `safe-text`: the Model is told that it is
/// off and how to leave safe mode; no agent is offered, nothing is granted or edited. The launch
/// is in it by the variable (`variable`).
#[test]
#[ignore = "pseudo-console lane"]
fn statusline_in_safe_mode_starts_nothing() {
    let bench = Bench::new();
    let settings = bench.probe.profile.join("settings.json");
    let before = fs::read(&settings).unwrap();
    let mut steps = vec![wait_for("start", "Unset RYUZI_SAFE_MODE")];
    steps.extend(submit("type", "/statusline show the branch"));
    steps.push(wait_for("answered", "REPLY_ONE"));
    let variable = [("RYUZI_SAFE_MODE", "true".to_owned())];
    let (capture, bodies) = bench.launch(&[], &variable, steps);
    holds(capture.screen("start"), &recorded()["variable"]["notice"]);
    let body = (bodies.iter())
        .find(|body| body.contains("<command-name>/statusline"))
        .expect("the command's request");
    assert!(
        body.contains("safe mode, where /statusline is unavailable"),
        "{body}"
    );
    assert!(body.contains("unset RYUZI_SAFE_MODE, then enter /statusline again"));
    assert!(!body.contains("- statusline-setup"), "{body}");
    assert_eq!(fs::read(&settings).unwrap(), before);
}

/// `start`: the classic renderer and the screen reader's lines name the mode too.
#[test]
#[ignore = "pseudo-console lane"]
fn every_renderer_names_the_mode() {
    let bench = Bench::new();
    let told = [
        wait_for("off", "Safe mode: all customizations are off"),
        wait_for(
            "way",
            "Restart without --safe-mode to turn customizations back on",
        ),
    ];
    let reader = ["--safe-mode", "--ax-screen-reader"];
    bench.launch(&reader, &[], told.to_vec());
    let classic = [("RYUZI_NO_FLICKER", "0".to_owned())];
    bench.launch(&["--safe-mode"], &classic, told.to_vec());
    assert_eq!(bench.made.ran(), [""; 0]);
}
