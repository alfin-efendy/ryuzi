//! Replays the cases of fixtures/terminal/dialog-option-clicks-120x40.json (f02-terminal-interaction
//! R22) against the packaged binary: the recorded gesture on a cell of a command's dialog, and what
//! it did there. One launch a dialog; a dialog that a gesture leaves open takes the next one.
//!
//! Ryuzi's Model picker lists its own Models and no 'Default', so a recorded Model's row stands for
//! the row of a Model in Ryuzi's list.
//!
//! The questions of /permissions are replayed from
//! fixtures/terminal/permissions-answer-clicks-120x40.json the same way.

use std::fs;
use std::path::Path;

use crate::common;
use crate::common::json::Json;
use crate::common::mock::{text_script, tool_use_script, MockProvider};
use crate::common::shell::{
    exit_by_ctrl_c_twice, keys, quick, raw, row, sleep, text, wait_exit, wait_for, wait_gone,
    Capture, Probe, Step, PRODUCT, VERSION,
};
use crate::mouse::{queued, report};

const FIXTURE: &str = "terminal/dialog-option-clicks-120x40.json";
const ANSWERS: &str = "terminal/permissions-answer-clicks-120x40.json";
const MODEL: &str = "claude-opus-5-5";

/// What to compare on the screens a launch kept.
type Check = Box<dyn Fn(&Capture)>;

/// The steps of one launch and what to compare on their screens afterwards.
struct Run {
    fixture: Json,
    steps: Vec<Step>,
    checks: Vec<Check>,
    /// The label of the last step before which nothing was in motion.
    still: String,
    count: usize,
}

/// `text` without its blanks, which wrapping moves.
fn squash(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn rows(screen: &Json) -> Vec<String> {
    screen["rows"].strings()
}

/// The rows of a screen whose gesture chose nothing, apart from what time and a drag add to them:
/// a point's age and the copy's notice on a rule.
fn unchanged(screen: &Json) -> Vec<String> {
    rows(screen)
        .into_iter()
        .map(|row| match row.split_once("s ago)") {
            Some((head, _)) => head
                .trim_end_matches(|c: char| c.is_ascii_digit())
                .to_owned(),
            None if row.contains("copied ") => "▔".repeat(120),
            None => row,
        })
        .collect()
}

impl Run {
    fn new() -> Run {
        Run::of(FIXTURE)
    }

    fn of(fixture: &str) -> Run {
        Run {
            fixture: common::fixture(fixture),
            steps: vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))],
            checks: Vec::new(),
            still: "ready".into(),
            count: 0,
        }
    }

    fn label(&mut self, what: &str) -> String {
        self.count += 1;
        format!("{what}-{}", self.count)
    }

    fn case(&self, name: &str) -> &Json {
        self.fixture["cases"]
            .array()
            .iter()
            .find(|case| case["name"].str() == name)
            .unwrap_or_else(|| panic!("no case {name}"))
    }

    fn cell(&self, name: &str) -> (i64, i64) {
        let cell = &self.case(name)["cell"];
        (cell[0].integer(), cell[1].integer())
    }

    /// The recording's row `at` after the case `name`.
    fn recorded(&self, name: &str, at: usize) -> String {
        let case = self.case(name);
        let shown = match &case["after"]["rows"] {
            Json::String(_) => &self.fixture["screens"][case["before"].str()]["rows"],
            rows => rows,
        };
        shown
            .get(&at.to_string())
            .map(|row| row.str().replace("Claude Code", PRODUCT))
            .unwrap_or_default()
    }

    /// The answer the recording's case `name` put under its command, squashed.
    fn answer(&self, name: &str) -> String {
        let at = (0..40)
            .find(|&at| self.recorded(name, at).contains('⎿'))
            .unwrap_or_else(|| panic!("{name}: no answer"));
        let mut answer = self.recorded(name, at);
        for next in at + 1..40 {
            let row = self.recorded(name, next);
            if !row.starts_with("     ") {
                break;
            }
            answer.push_str(&row);
        }
        squash(&answer)
    }

    /// Waits for `shown` and for the dialog's settle time.
    fn settled(&mut self, shown: &str) {
        let wait = self.label("shown");
        let settled = self.label("settled");
        self.steps
            .extend([wait_for(&wait, shown), sleep(&settled, 500)]);
        self.still = settled;
    }

    /// Types `command` and waits for its dialog, which shows `shown`.
    fn open(&mut self, command: &str, shown: &str) {
        let typed = self.label("type");
        let entered = self.label("enter");
        self.steps
            .extend([text(&typed, command), keys(&entered, &["Enter"])]);
        self.settled(shown);
    }

    fn press(&mut self, name: &str) {
        let label = self.label("key");
        self.steps.push(keys(&label, &[name]));
        let still = self.label("keyed");
        self.steps.push(sleep(&still, 300));
        self.still = still;
    }

    /// Checks that the row `at` shows `option`, where the next gesture lands.
    fn expect_at(&mut self, at: i64, option: &str) {
        let (since, option) = (self.still.clone(), option.to_owned());
        self.checks.push(Box::new(move |capture| {
            let screen = capture.screen(&since);
            assert!(
                row(screen, at as usize).contains(&option),
                "row {at} is not {option:?}: {:#?}",
                rows(screen)
            );
        }));
    }

    /// The report of the recorded case `name`, on the row `at` of Ryuzi's screen.
    fn report(&self, name: &str, at: i64) -> String {
        let column = self.cell(name).1;
        let press = report(0, at, column, 'M');
        match self.case(name)["gesture"].str() {
            "click" => press + &report(0, at, column, 'm'),
            "drag" => {
                let to = &self.case(name)["to"];
                let (row, column) = (to[0].integer(), to[1].integer());
                press + &report(32, row, column, 'M') + &report(0, row, column, 'm')
            }
            other => panic!("{name}: gesture {other}"),
        }
    }

    /// The case `name`'s gesture on the row `at`, where the recording's screen stayed as it was:
    /// the same is asked of Ryuzi. A drag only adds the copy's notice to a rule.
    fn nothing_at(&mut self, name: &str, at: i64) {
        match &self.case(name)["after"]["rows"] {
            Json::String(same) => assert_eq!(same, "same", "{name}"),
            _ => {
                assert_eq!(self.case(name)["gesture"].str(), "drag", "{name}");
                assert!(self.recorded(name, 18).contains("copied "), "{name}");
                assert!(self.recorded(name, 19).contains("Theme"), "{name}");
            }
        }
        let (gesture, after) = (self.label("click"), self.label("after"));
        let report = self.report(name, at);
        self.steps
            .extend([raw(&gesture, &report), sleep(&after, 600)]);
        let (since, name) = (
            std::mem::replace(&mut self.still, after.clone()),
            name.to_owned(),
        );
        self.checks.push(Box::new(move |capture| {
            assert_eq!(
                unchanged(capture.screen(&after)),
                unchanged(capture.screen(&since)),
                "{name}"
            );
        }));
    }

    fn nothing(&mut self, name: &str) {
        self.nothing_at(name, self.cell(name).0);
    }

    /// The case `name`'s click on the row `at`; then `wait`, and every one of `expected` is on
    /// the screen.
    fn click_at(
        &mut self,
        name: &str,
        at: i64,
        wait: impl FnOnce(&str) -> Step,
        expected: &[String],
    ) {
        let (gesture, done) = (self.label("click"), self.label("done"));
        let report = self.report(name, at);
        self.steps.extend([raw(&gesture, &report), wait(&done)]);
        self.still = done.clone();
        let expected: Vec<String> = expected.iter().map(|text| squash(text)).collect();
        let name = name.to_owned();
        self.checks.push(Box::new(move |capture| {
            let screen = squash(&rows(capture.screen(&done)).join(""));
            for text in &expected {
                assert!(
                    screen.contains(text),
                    "{name}: no {text:?} in {:#?}",
                    rows(capture.screen(&done))
                );
            }
        }));
    }

    fn launch(
        mut self,
        probe: &Probe,
        args: &[&str],
        workspace: &Path,
        env: &[(&'static str, String)],
        exit: bool,
    ) -> Capture {
        if exit {
            self.steps.extend(exit_by_ctrl_c_twice());
        }
        let capture = probe.launch_with(args, workspace, (120, 40), &self.steps, env);
        assert_eq!(capture.exit_code(), 0);
        for check in &self.checks {
            check(&capture);
        }
        capture
    }
}

fn prepared(settings: &str) -> (Probe, std::path::PathBuf) {
    let probe = Probe::with_short_home();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(settings);
    (probe, workspace)
}

fn environment(mock: &MockProvider) -> Vec<(&'static str, String)> {
    vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ]
}

/// The theme cases: every option chooses between the dialog's paddings, and nothing else does.
pub fn theme() {
    let (probe, workspace) = prepared(r#"{"theme":"auto"}"#);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let log = probe.dir("clipboard").join("writes.jsonl");
    fs::write(&log, "").unwrap();
    let mut env = environment(&mock);
    env.push(("CLIPBOARD_STAND_IN_LOG", log.to_string_lossy().into_owned()));
    let mut run = Run::new();
    let title = "Choose the text style";
    run.open("/theme", title);
    for (name, option) in [
        ("t-cur", "Auto (match terminal)"),
        ("t-light", "Light mode"),
    ] {
        let at = run.cell(name).0;
        run.expect_at(at, option);
    }
    for name in ["t-c0", "t-c1", "t-title", "t-preview", "t-r118", "t-r119"] {
        run.nothing(name);
    }
    // A drag selects: the rows stay, and the clipboard takes the text.
    run.nothing_at("t-drag", run.cell("t-drag").0);
    for (name, down) in [
        ("t-curunf", true),
        ("t-focus", true),
        ("t-light", false),
        ("t-c2", false),
        ("t-c4", false),
        ("t-c37", false),
        ("t-c38", false),
        ("t-c100", false),
        ("t-r117", false),
    ] {
        if name != "t-curunf" {
            run.open("/theme", title);
        }
        if down {
            run.press("Down");
        }
        let answer = run.answer(name);
        let at = run.cell(name).0;
        run.click_at(name, at, |done| wait_gone(done, title), &[answer]);
    }
    run.open("/theme", title);
    let at = run.cell("t-new").0;
    run.expect_at(at, "New custom theme…");
    let step = "New custom theme";
    let named = run.recorded("t-new", 35);
    assert!(named.contains("Name"), "{named:?}");
    run.click_at("t-new", at, |done| wait_gone(done, title), &[step.into()]);
    run.press("Esc");
    run.press("Esc");
    // A click in the dialog's first moments chooses nothing.
    let (typed, entered, shown) = (run.label("type"), run.label("enter"), run.label("shown"));
    let (early, after) = (run.label("early"), run.label("after"));
    let report = run.report("t-light", run.cell("t-early").0);
    run.steps.extend([
        text(&typed, "/theme"),
        keys(&entered, &["Enter"]),
        quick(wait_for(&shown, title)),
        raw(&early, &report),
        sleep(&after, 700),
    ]);
    run.still = after.clone();
    run.checks.push(Box::new(move |capture| {
        let screen = rows(capture.screen(&after));
        assert!(screen.iter().any(|row| row.contains(title)), "{screen:#?}");
    }));
    run.press("Esc");
    run.launch(&probe, &[], &workspace, &env, true);
    assert_eq!(probe.settings()["theme"].str(), "light");
    let writes = fs::read_to_string(log).unwrap();
    assert_eq!(writes.lines().count(), 1, "the drag's copy: {writes}");
    assert!(mock.finish().is_empty());
}

/// Ryuzi's rows of the Model picker over the Models `original` and `other`.
const ORIGINAL: i64 = 30;
const OTHER: i64 = 31;

/// The launch of the Model picker cases: two Models, the saved one `other`, and the proxy that
/// takes the catalog's tunnels for as long as the launch.
fn models(mock: &MockProvider, probe: &Probe) -> (MockProvider, Vec<(&'static str, String)>) {
    probe.write_settings(r#"{"theme":"auto","model":"anthropic::other"}"#);
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("HTTPS_PROXY", proxy.base_url()),
    ];
    (proxy, env)
}

fn open_picker(run: &mut Run) {
    let (typed, loaded) = (run.label("type"), run.label("loaded"));
    let entered = run.label("enter");
    let shown = run.label("shown");
    run.steps.extend([
        text(&typed, "/model"),
        keys(&entered, &["Enter"]),
        wait_for(&shown, "Select model"),
        wait_gone(&loaded, "Reloading catalogs"),
    ]);
    let settled = run.label("settled");
    run.steps.push(sleep(&settled, 500));
    run.still = settled;
}

/// The Model picker cases: a Model's row chooses it as its number does; the effort row, the title
/// and the blank rows choose nothing.
pub fn model() {
    let (probe, workspace) = prepared("{}");
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let (proxy, env) = models(&mock, &probe);
    let mut run = Run::new();
    open_picker(&mut run);
    run.expect_at(ORIGINAL, "1. original");
    run.expect_at(OTHER, "2. other");
    run.nothing_at("m-c0", OTHER);
    run.nothing_at("m-c1", OTHER);
    run.nothing_at("m-c118", OTHER);
    run.nothing_at("m-title", 26);
    run.nothing_at("m-blankrow", 28);
    run.nothing_at("m-gap", OTHER + 3);
    for (name, at, chosen) in [
        ("m-3", OTHER, "other"),
        ("m-1", ORIGINAL, "original"),
        ("m-desc", OTHER, "other"),
        ("m-r117", ORIGINAL, "original"),
    ] {
        assert!(
            run.answer(name).starts_with(&squash("⎿  Set model to")),
            "{name}"
        );
        let answer = format!("⎿  Set model to {chosen} and saved as your default for new sessions");
        if name != "m-3" {
            open_picker(&mut run);
        }
        run.click_at(name, at, |done| wait_gone(done, "Select model"), &[answer]);
    }
    run.launch(
        &probe,
        &["--model", "anthropic::original"],
        &workspace,
        &env,
        true,
    );
    assert_eq!(probe.settings()["model"].str(), "anthropic::original");
    proxy.finish();
    mock.finish();
}

/// The model switch confirmation cases: Yes and No answer as their numbers do.
pub fn switch() {
    let (probe, workspace) = prepared("{}");
    let mock = MockProvider::start(&probe.dir("mock"), "First reply.");
    let (proxy, env) = models(&mock, &probe);
    let mut run = Run::new();
    let prompt = run.label("prompt");
    let answered = run.label("answered");
    run.steps.extend([
        raw(&prompt, "Hello.\r"),
        wait_for(&answered, "First reply."),
    ]);
    open_picker(&mut run);
    // The focus is on the launch's Model, so Down and Enter pick the other one.
    let ask = |run: &mut Run| {
        run.press("Down");
        let entered = run.label("enter");
        run.steps.push(keys(&entered, &["Enter"]));
        run.settled("Switch model?");
    };
    ask(&mut run);
    let (yes, no) = (run.cell("s-yes").0, run.cell("s-no").0);
    run.expect_at(yes, "1. Yes, switch to other");
    run.expect_at(no, "2. No, go back");
    for name in ["s-c0", "s-c1", "s-r118"] {
        run.nothing(name);
    }
    let picker = "Your pick is the default".to_owned();
    run.click_at(
        "s-no",
        no,
        |done| wait_gone(done, "Switch model?"),
        &[picker],
    );
    let settled = run.label("settled");
    run.steps.push(sleep(&settled, 500));
    ask(&mut run);
    assert!(run.answer("s-c2").starts_with(&squash("⎿  Set model to")));
    let answer = "⎿  Set model to other and saved as your default for new sessions".to_owned();
    run.click_at(
        "s-c2",
        yes,
        |done| wait_gone(done, "Switch model?"),
        &[answer],
    );
    run.launch(
        &probe,
        &["--model", "anthropic::original"],
        &workspace,
        &env,
        true,
    );
    assert_eq!(probe.settings()["model"].str(), "anthropic::other");
    proxy.finish();
    mock.finish();
}

/// The /add-dir cases: the trust question and the three choices after it.
pub fn add_dir() {
    let (probe, workspace) = prepared(r#"{"theme":"auto"}"#);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let folders = ["extraA", "extraB"].map(|name| probe.dir(name));
    let mut run = Run::new();
    let asked = "Enter to confirm";
    let choices = "Yes, for this session";
    let open = |run: &mut Run, folder: usize| {
        run.open(&format!("/add-dir {}", folders[folder].display()), asked);
    };
    let answered = |run: &mut Run, name: &str, folder: usize| {
        let answer = run.answer(name).replace(
            &squash(r"{root}\extraA"),
            &squash(&folders[folder].display().to_string()),
        );
        let at = run.cell(name).0;
        run.click_at(name, at, |done| wait_gone(done, asked), &[answer]);
    };
    let trusted = |run: &mut Run, name: &str| {
        let at = run.cell(name).0;
        run.click_at(name, at, |done| wait_for(done, choices), &[]);
        let settled = run.label("settled");
        run.steps.push(sleep(&settled, 500));
        run.still = settled;
    };

    open(&mut run, 0);
    let (no, yes) = (run.cell("tr-no").0, run.cell("tr-yes").0);
    run.expect_at(no, "No, leave it out");
    run.expect_at(yes, "Yes, add it");
    for name in ["tr-c0", "edge-tr-1", "edge-tr-2", "edge-tr-117"] {
        run.nothing(name);
    }
    run.press("Down");
    answered(&mut run, "tr-nounf", 0);

    open(&mut run, 0);
    // The choices take no click before they settled (step-trust).
    let (first, early, after) = (run.label("click"), run.label("early"), run.label("after"));
    let (trust, choice) = (
        run.report("tr-yes", yes),
        run.report("c-1", run.cell("c-1").0),
    );
    run.steps.extend([
        raw(&first, &trust),
        quick(wait_for(&early, choices)),
        raw(&format!("{early}-click"), &choice),
        sleep(&after, 700),
    ]);
    run.still = after.clone();
    run.checks.push(Box::new(move |capture| {
        let screen = rows(capture.screen(&after));
        assert!(
            screen.iter().any(|row| row.contains(choices)),
            "{screen:#?}"
        );
    }));
    for (name, option) in [("c-1", "1. Yes"), ("c-2", "2. Yes"), ("c-3", "3. No")] {
        let at = run.cell(name).0;
        run.expect_at(at, option);
    }
    run.nothing("edge-c-1");
    run.nothing("edge-c-118");
    answered(&mut run, "c-3", 0);

    open(&mut run, 0);
    run.press("Down");
    trusted(&mut run, "tr-yesfoc");
    answered(&mut run, "c-1", 0);

    open(&mut run, 1);
    trusted(&mut run, "edge-tr-3");
    answered(&mut run, "c-2", 1);

    let env = environment(&mock);
    run.launch(&probe, &[], &workspace, &env, true);
    let saved = fs::read_to_string(workspace.join(".ryuzi/settings.local.json")).unwrap();
    let saved = Json::parse(&saved);
    assert_eq!(
        saved["permissions"]["additionalDirectories"].strings(),
        [folders[1].display().to_string()]
    );
    assert!(mock.finish().is_empty());
}

/// The destination cases: a click saves the new rule where its number would.
pub fn destination() {
    let (probe, workspace) = prepared(r#"{"theme":"auto"}"#);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let question = "Where should this rule be saved";
    let mut run = Run::new();
    let rules = ["Bash(echo one)", "Bash(echo two)", "Bash(echo three)"];
    for (name, rule) in ["d-1", "d-2", "d-3"].into_iter().zip(rules) {
        run.open("/permissions", "to switch");
        for key in ["Right", "Down", "Enter"] {
            run.press(key);
        }
        let (typed, entered) = (run.label("rule"), run.label("enter"));
        run.steps
            .extend([text(&typed, rule), keys(&entered, &["Enter"])]);
        run.settled(question);
        let at = run.cell(name).0;
        let number = &name[2..];
        run.expect_at(at, &format!("{number}. "));
        if name == "d-1" {
            run.nothing("d-c0");
            run.nothing("edge-d-1");
            run.nothing("edge-d-118");
        }
        run.click_at(
            name,
            at,
            |done| wait_gone(done, question),
            &[rule.to_owned()],
        );
        run.press("Esc");
    }
    let env = environment(&mock);
    run.launch(&probe, &[], &workspace, &env, true);
    let ask = |path: std::path::PathBuf| {
        Json::parse(&fs::read_to_string(path).unwrap())["permissions"]["ask"].strings()
    };
    assert_eq!(
        ask(workspace.join(".ryuzi/settings.local.json")),
        [rules[0]]
    );
    assert_eq!(ask(workspace.join(".ryuzi/settings.json")), [rules[1]]);
    assert_eq!(ask(probe.profile.join("settings.json")), [rules[2]]);
    assert!(mock.finish().is_empty());
}

/// The rows of the first and the last choice of the exit dialog.
const EXIT: i64 = 35;
const STAY: i64 = 37;

/// The exit cases: Stay stays, and Exit, the launch's last click, exits with the resume hint.
pub fn exit() {
    let (probe, workspace) = prepared(r#"{"theme":"auto","permissions":{"allow":["Bash"]}}"#);
    let call = tool_use_script(
        "msg_bg",
        "toolu_bg",
        "Bash",
        r#"{"command":"sleep 90","description":"Wait in the background","run_in_background":true}"#,
    );
    let mock = queued(
        &probe,
        MODEL,
        &[call, text_script("msg_done", "STARTED_DONE")],
    );
    let title = "Background work is running";
    let mut run = Run::new();
    let (go, done, idle) = (run.label("go"), run.label("done"), run.label("idle"));
    run.steps.extend([
        raw(&go, "Go.\r"),
        wait_for(&done, "STARTED_DONE"),
        sleep(&idle, 800),
    ]);
    let asked = |run: &mut Run| {
        for _ in 0..2 {
            let label = run.label("key");
            run.steps.push(keys(&label, &["Ctrl+C"]));
        }
        run.settled(title);
    };
    asked(&mut run);
    run.expect_at(EXIT, "1. Exit and stop tasks");
    run.expect_at(STAY, "3. Stay");
    run.nothing("edge-e-1");
    run.nothing("edge-e-118");
    assert!(run.case("e-3").get("exitCode").is_none());
    run.click_at("e-3", STAY, |done| wait_gone(done, title), &[]);
    asked(&mut run);
    assert_eq!(run.case("e-1")["exitCode"].integer(), 0);
    assert!(run.recorded("e-1", 1).contains("Resume this session with:"));
    let gesture = run.label("click");
    let report = run.report("e-1", EXIT);
    run.steps.push(raw(&gesture, &report));
    // Without it the harness ends a shell that takes longer than the last step.
    run.steps.push(wait_exit("exited"));
    let env = environment(&mock);
    let capture = run.launch(&probe, &[], &workspace, &env, false);
    let transcript = capture.transcript();
    assert!(
        transcript
            .iter()
            .any(|row| row.contains("Resume this session with:")),
        "{transcript:#?}"
    );
    mock.finish();
}

/// Opens the confirmation of the newest point of /rewind.
fn confirmation(run: &mut Run) {
    run.open("/rewind", "Enter to continue");
    run.press("Up");
    let entered = run.label("enter");
    run.steps.push(keys(&entered, &["Enter"]));
    run.settled("Restore to the point");
}

/// The rows from `from` down are the recording's after the case `name`.
fn recorded_rows(run: &mut Run, name: &str, from: usize) {
    let want: Vec<String> = (from..40).map(|at| run.recorded(name, at)).collect();
    let (since, name) = (run.still.clone(), name.to_owned());
    run.checks.push(Box::new(move |capture| {
        let screen = capture.screen(&since);
        for (at, want) in (from..40).zip(&want) {
            assert_eq!(&row(screen, at), want, "{name}: row {at}");
        }
    }));
}

/// The rewind cases of a point without file changes: a summary's option takes the focus, and
/// 'Never mind' and 'Restore conversation' are chosen.
pub fn rewind() {
    let (probe, workspace) = prepared(r#"{"theme":"auto"}"#);
    let mock = queued(
        &probe,
        MODEL,
        &[
            text_script("msg_one", "REPLY_ONE"),
            text_script("msg_two", "REPLY_TWO"),
        ],
    );
    let mut run = Run::new();
    for (i, (prompt, reply)) in [
        ("Alpha topic.\r", "REPLY_ONE"),
        ("Delta topic.\r", "REPLY_TWO"),
    ]
    .into_iter()
    .enumerate()
    {
        let (sent, answered) = (run.label("prompt"), run.label("answered"));
        let idle = run.label("idle");
        run.steps.extend([
            raw(&sent, prompt),
            wait_for(&answered, reply),
            sleep(&idle, 500 + i as u64),
        ]);
    }
    confirmation(&mut run);
    run.nothing("edge-r-1");
    run.nothing("edge-r-118");
    let from = run.cell("r-2").0;
    run.expect_at(from, "2. Summarize from here");
    let input = ": add context (optional)".to_owned();
    run.click_at("r-2", from, |done| wait_for(done, &input), &[]);
    recorded_rows(&mut run, "r-2", 34);
    let again = run.label("settled");
    run.steps.push(sleep(&again, 500));
    run.still = again;
    // The focused input takes no click.
    run.nothing_at("r-2foc", from);
    let until = run.cell("r-3").0;
    run.click_at(
        "r-3",
        until,
        |done| wait_for(done, "Earlier messages will be summarized"),
        &[],
    );
    recorded_rows(&mut run, "r-3", 34);
    let settled = run.label("settled");
    run.steps.push(sleep(&settled, 500));
    run.still = settled;
    let never = run.cell("r-4").0;
    run.click_at(
        "r-4",
        never,
        |done| wait_for(done, "Enter to continue"),
        &[],
    );
    let entered = run.label("enter");
    run.steps.push(keys(&entered, &["Enter"]));
    run.settled("Restore to the point");
    let restore = run.cell("r-1").0;
    run.expect_at(restore, "1. Restore conversation");
    assert!(squash(&run.recorded("r-1", 37)).ends_with("Deltatopic."));
    run.click_at(
        "r-1",
        restore,
        |done| wait_gone(done, "Restore to the point"),
        &["❯ Delta topic.".to_owned()],
    );
    run.press("Ctrl+U");
    let env = environment(&mock);
    run.launch(&probe, &[], &workspace, &env, true);
    mock.finish();
}

/// The rewind cases of a point whose Turn wrote a file: the choices end above the warning.
pub fn rewind_files() {
    for (name, option) in [
        ("rf-1", "1. Restore code and conversation"),
        ("rf-3", "3. Restore code"),
    ] {
        let (probe, workspace) = prepared(r#"{"theme":"auto","permissions":{"allow":["Write"]}}"#);
        let note = workspace.join("note.txt");
        let input = format!(
            r#"{{"file_path":{},"content":"NOTE\n"}}"#,
            common::json::quote(&note.display().to_string())
        );
        let mock = queued(
            &probe,
            MODEL,
            &[
                tool_use_script("msg_write", "toolu_write", "Write", &input),
                text_script("msg_done", "WRITE_DONE"),
            ],
        );
        let mut run = Run::new();
        let (sent, answered) = (run.label("prompt"), run.label("answered"));
        let idle = run.label("idle");
        run.steps.extend([
            raw(&sent, "Write it.\r"),
            wait_for(&answered, "WRITE_DONE"),
            sleep(&idle, 500),
        ]);
        confirmation(&mut run);
        let at = run.cell(name).0;
        run.expect_at(at, option);
        run.click_at(
            name,
            at,
            |done| wait_gone(done, "Restore to the point"),
            &[],
        );
        // Restoring the conversation takes its reply away and brings its prompt back.
        let done = run.still.clone();
        let prompt = run.recorded(name, 37);
        let replied = (0..36).any(|at| run.recorded(name, at).contains("WRITE_DONE"));
        run.checks.push(Box::new(move |capture| {
            let screen = capture.screen(&done);
            assert_eq!(row(screen, 37).trim_end(), prompt, "{name}");
            let shown = rows(screen).iter().any(|row| row.contains("WRITE_DONE"));
            assert_eq!(shown, replied, "{name}: {:#?}", rows(screen));
        }));
        if name == "rf-1" {
            run.press("Ctrl+U");
        }
        let env = environment(&mock);
        run.launch(&probe, &[], &workspace, &env, true);
        assert!(!note.exists(), "{name}");
        mock.finish();
    }
}

/// The offer's cases: the classic renderer takes no click, and the fullscreen one does.
pub fn offer() {
    let title = "Try the new fullscreen renderer?";
    let forced = ("RYUZI_FORCE_FULLSCREEN_UPSELL", "1".to_owned());
    for (name, classic) in [("o-1", true), ("of-2", false), ("of-1", false)] {
        let settings = match classic {
            true => r#"{"theme":"auto","tui":"default"}"#,
            false => r#"{"theme":"auto"}"#,
        };
        let (probe, workspace) = prepared(settings);
        let mock = MockProvider::start(&probe.dir("mock"), "unused");
        let mut env = environment(&mock);
        env.push(forced.clone());
        let mut run = Run::new();
        run.steps.clear();
        run.settled(title);
        let at = run.cell(name).0;
        if classic {
            // Ryuzi's classic screen has fewer notices above the offer: four rows higher.
            run.expect_at(at - 4, "1. Yes, try it");
            run.nothing_at("o-1", at - 4);
            run.nothing_at("o-2", at - 3);
            run.press("Esc");
        } else {
            run.expect_at(
                at,
                if name == "of-1" {
                    "1. Yes, try it"
                } else {
                    "2. Not now"
                },
            );
            run.nothing("of-c1");
            run.nothing("of-c118");
            let trial = "Using flicker-free rendering";
            if name == "of-1" {
                assert!(run.recorded(name, 5).contains(trial));
                run.click_at(name, at, |done| wait_for(done, trial), &[]);
            } else {
                assert!((0..40).all(|at| !run.recorded(name, at).contains(trial)));
                run.click_at(name, at, |done| wait_gone(done, title), &[]);
            }
        }
        run.launch(&probe, &[], &workspace, &env, true);
        // Every answer counts the offer as seen for good (fullscreen-offer-120x40.json).
        assert_eq!(
            probe.global_state()["fullscreenUpsellSeenCount"].integer(),
            3,
            "{name}"
        );
        assert!(mock.finish().is_empty());
    }
}

/// The answer cases of /permissions: the questions that delete a rule, trust a directory and
/// remove one, each declined by a click and then accepted by one.
pub fn permissions_answers() {
    let (probe, workspace) = prepared(r#"{"theme":"auto"}"#);
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let folders = ["extraA", "extraB", "extraC"].map(|name| probe.dir(name).display().to_string());
    let quoted = |text: &String| common::json::quote(text);
    let local = workspace.join(".ryuzi/settings.local.json");
    fs::create_dir_all(local.parent().unwrap()).unwrap();
    let settings = format!(
        r#"{{"permissions":{{"allow":["Bash(echo local-allow)","Bash(echo second)"],"additionalDirectories":[{},{}]}}}}"#,
        quoted(&folders[0]),
        quoted(&folders[1])
    );
    fs::write(&local, settings).unwrap();

    let mut run = Run::of(ANSWERS);
    let enter = |run: &mut Run, question: &str| {
        let entered = run.label("enter");
        run.steps.push(keys(&entered, &["Enter"]));
        run.settled(question);
    };
    // The click of the case `name` closes the question and leaves the list with every one of
    // `shown` and without `gone`.
    let answered = |run: &mut Run, name: &str, question: &str, shown: &[&str], gone: &str| {
        let shown: Vec<_> = shown.iter().map(|text| (*text).to_owned()).collect();
        let at = run.cell(name).0;
        run.click_at(name, at, |done| wait_gone(done, question), &shown);
        let (done, name, gone) = (run.still.clone(), name.to_owned(), squash(gone));
        run.checks.push(Box::new(move |capture| {
            let screen = squash(&rows(capture.screen(&done)).join(""));
            assert!(!screen.contains(&gone), "{name}: {gone:?} is still listed");
        }));
    };

    let deletes = "stops applying this rule";
    let (rule, second) = ("Bash(echo local-allow)", "Bash(echo second)");
    run.open("/permissions", "to switch");
    run.press("Down");
    run.press("Down");
    enter(&mut run, deletes);
    let (yes, no) = (run.cell("d-yes-focused").0, run.cell("d-no-focused").0);
    run.expect_at(yes, "Yes, delete");
    run.expect_at(no, "No, cancel");
    for name in [
        "d-yes-c1",
        "d-yes-c118",
        "d-title",
        "d-body",
        "d-blank",
        "d-footer",
    ] {
        run.nothing(name);
    }
    answered(&mut run, "d-no-focused", deletes, &[rule, second], deletes);
    run.press("Down");
    enter(&mut run, deletes);
    answered(&mut run, "d-yes-c2", deletes, &[second], rule);
    run.press("Esc");

    let trusts = "Adding a new directory";
    let added = &folders[2];
    let path = |run: &mut Run| {
        run.press("Enter");
        let typed = run.label("path");
        run.steps.push(text(&typed, added));
    };
    run.open("/permissions", "to switch");
    for key in ["Right", "Right", "Right", "Down"] {
        run.press(key);
    }
    path(&mut run);
    // A click in the question's first moments trusts nothing.
    let (entered, shown) = (run.label("enter"), run.label("shown"));
    let (early, after) = (run.label("early"), run.label("after"));
    assert!(run.case("t-at-50").get("before").is_none());
    let report = run.report("t-at-50", run.cell("t-at-50").0);
    run.steps.extend([
        keys(&entered, &["Enter"]),
        quick(wait_for(&shown, trusts)),
        raw(&early, &report),
        sleep(&after, 900),
    ]);
    run.still = after.clone();
    run.checks.push(Box::new(move |capture| {
        let screen = rows(capture.screen(&after));
        assert!(screen.iter().any(|row| row.contains(trusts)), "{screen:#?}");
    }));
    let (no, yes) = (run.cell("t-no-focused").0, run.cell("t-yes-focused").0);
    run.expect_at(no, "No, leave it out");
    run.expect_at(yes, "Yes, add it");
    for name in ["t-yes-c2", "t-yes-c117", "t-title", "t-blank"] {
        run.nothing(name);
    }
    let list = "Add directory…";
    answered(
        &mut run,
        "t-no-focused",
        trusts,
        &[list, &folders[0]],
        added,
    );
    path(&mut run);
    enter(&mut run, trusts);
    // Its answers settle in 500 ms.
    let settled = run.label("settled");
    run.steps.push(sleep(&settled, 300));
    answered(&mut run, "t-yes-unfocused", trusts, &[list, added], trusts);

    let removes = "no longer have access";
    run.press("Down");
    enter(&mut run, removes);
    let (yes, no) = (run.cell("r-yes-focused").0, run.cell("r-no-focused").0);
    run.expect_at(yes, "Yes, remove");
    run.expect_at(no, "No, cancel");
    for name in ["r-yes-c1", "r-yes-c118", "r-title"] {
        run.nothing(name);
    }
    answered(
        &mut run,
        "r-no-focused",
        removes,
        &[list, &folders[0]],
        removes,
    );
    // The mark is still on the folder.
    enter(&mut run, removes);
    answered(
        &mut run,
        "r-yes-c117",
        removes,
        &[list, &folders[1], added],
        &folders[0],
    );
    run.press("Esc");
    let (done, changes) = (
        run.still.clone(),
        [
            format!("Deleted allow rule {rule}"),
            format!("Added directory {added} to workspace for this session"),
            format!("Removed directory {} from workspace", folders[0]),
        ]
        .map(|change| squash(&change)),
    );
    run.checks.push(Box::new(move |capture| {
        let screen = squash(&rows(capture.screen(&done)).join(""));
        for change in &changes {
            assert!(screen.contains(change), "no {change:?} in {screen}");
        }
    }));

    let env = environment(&mock);
    run.launch(&probe, &[], &workspace, &env, true);
    let saved = Json::parse(&fs::read_to_string(&local).unwrap());
    assert_eq!(saved["permissions"]["allow"].strings(), [second]);
    // Trusting or removing a directory here is the Session's alone, as recorded.
    assert_eq!(
        saved["permissions"]["additionalDirectories"].strings(),
        folders[..2]
    );
    assert!(mock.finish().is_empty());
}
