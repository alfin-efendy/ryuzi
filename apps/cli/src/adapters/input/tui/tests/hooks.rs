//! The two /hooks recordings, replayed through the shell with their project settings.
use super::*;
use serde_json::Value;
use std::fs;

const PYTHON: &str = "D:/tools/python/isolated-extensions-test-interpreter/python.exe";
const HOME: &str = "D:/workspaces/extensions/isolated-terminal-probe/home-directory";

fn fill(text: &str) -> String {
    text.replace("{python}", PYTHON)
        .replace("{homeFwd}", HOME)
        .replace(".claude", ".ryuzi")
}

fn recording(name: &str) -> Value {
    let file = format!("../../tests/fixtures/extensions/{name}-120x40.json");
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

fn workspace(fixture: &Value) -> Scratch {
    let scratch = Scratch::new(&format!("hooks-panel-{:?}", thread::current().id()));
    let files = &fixture["contributions"];
    fs::create_dir(scratch.0.join(".ryuzi")).unwrap();
    fs::write(
        scratch.0.join(settings::PROJECT_FILE),
        fill(
            files["workspace"][".claude/settings.json"]
                .as_str()
                .unwrap(),
        ),
    )
    .unwrap();
    if let Some(user) = files["userSettings"].as_str() {
        fs::create_dir(scratch.0.join("profile")).unwrap();
        fs::write(scratch.0.join("profile/settings.json"), user).unwrap();
    }
    scratch
}

fn press(shell: &mut Shell<'_>, key: &Value) {
    // Each Esc was a separate input, outside the double-Esc window.
    shell
        .composer
        .idle_until(Instant::now() + Duration::from_secs(2));
    shell.key(match key.as_str().unwrap() {
        "Enter" => Key::Enter,
        "Down" => Key::Down,
        "Up" => Key::Up,
        "Esc" => Key::Esc,
        other => panic!("unexpected key {other}"),
    });
}

fn check(shell: &Shell<'_>, rows: &Value, first: usize, last: usize) {
    let screen = shell.screen();
    for i in first..=last {
        let row = rows[i.to_string()].as_str().unwrap_or_default();
        let expected = match row {
            "{overlineFullWidth}" => "▔".repeat(WIDTH),
            "{ruleFullWidth}" | "{boxRule}" => "─".repeat(WIDTH),
            "❯" => "❯\u{a0}".into(),
            // Ryuzi has no Auto mode (ADR 0025) or vendor documentation link.
            "  ⏵⏵ auto mode on (shift+tab to cycle)" => DEFAULT_FOOTER.into(),
            text => fill(text)
                .replace("ask Claude", "ask Ryuzi")
                .replace(".ryuzi\\settings.json", ".ryuzi/settings.json")
                .trim_end_matches(" Learn more")
                .to_owned(),
        };
        assert_eq!(screen[i], expected, "row {i}");
    }
    assert!(shell.transcript.is_empty());
    assert_eq!(
        shell.inverse(),
        if first <= 9 || first == 36 {
            vec![(37, 2)]
        } else {
            vec![]
        }
    );
}

fn replay(index: usize) {
    let fixture = recording("hooks-panel");
    let scratch = workspace(&fixture);
    let steps = &fixture["launches"][0]["steps"];
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.workspace = scratch.0.clone();
    type_text(&mut shell, steps[0]["input"]["text"].as_str().unwrap());
    for step in &steps.as_array().unwrap()[1..=index] {
        for key in step["input"]["keys"].as_array().unwrap() {
            press(&mut shell, key);
        }
    }
    let rows = &steps[index]["rows"];
    let range = &rows["rowRange"];
    check(
        &shell,
        rows,
        range[0].as_u64().unwrap() as usize,
        range[1].as_u64().unwrap() as usize,
    );
}

macro_rules! steps {
    ($($name:ident: $step:literal),*) => {$(
        #[test]
        fn $name() {
            replay($step);
        }
    )*};
}

steps!(hooks_1: 1, hooks_2: 2, hooks_3: 3, hooks_4: 4, hooks_5: 5,
    hooks_6: 6, hooks_7: 7, hooks_8: 8, hooks_9: 9, hooks_10: 10);

// Resolve the second recording's rowsFrom references against the first recording.
fn project_rows(steps: &Value, step: usize) -> Value {
    let base = recording("hooks-panel");
    let original = &base["launches"][0]["steps"];
    let mut rows = steps[step]["rows"].clone();
    if step == 2 {
        let list = &original[1]["rows"];
        for (from, to) in [
            (19, 25),
            (20, 26),
            (23, 29),
            (25, 31),
            (26, 32),
            (31, 34),
            (32, 35),
            (37, 37),
            (39, 39),
        ] {
            rows[to.to_string()] = list[from.to_string()].clone();
        }
        for (i, meta) in [("32", "Bash · command"), ("35", "command")] {
            let prefix = rows[i].as_str().unwrap().split_once("bash ").unwrap().0;
            rows[i] = format!("{prefix}{}…   {meta}", &PYTHON[..49]).into();
        }
    } else {
        let detail = &original[5]["rows"];
        for (from, to) in [
            (26, 24),
            (27, 25),
            (30, 28),
            (32, 30),
            (33, 31),
            (35, 35),
            (37, 37),
            (39, 39),
        ] {
            rows[to.to_string()] = detail[from.to_string()].clone();
        }
    }
    rows
}

fn project(index: usize) {
    let fixture = recording("project-hooks-and-command-detail");
    let scratch = workspace(&fixture);
    let steps = &fixture["launches"][0]["steps"];
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.join("profile"));
    let input = &steps[2]["input"];
    type_text(&mut shell, input["text"].as_str().unwrap());
    press(&mut shell, &input["then"][0]);
    if index == 2 {
        return check(&shell, &project_rows(steps, 2), 25, 39);
    }
    press(&mut shell, &steps[3]["input"]["keys"][0]);
    if index == 3 {
        return check(&shell, &project_rows(steps, 3), 24, 39);
    }
    let prompt: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/extensions/user-and-flag-hooks-untrusted-120x40-and-print.json"
    ))
    .unwrap();
    let mut closed = prompt["interactive"]["snapshots"]["afterYes"]["rows"].clone();
    let rules: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/settings/permission-ask-rules-prompt-120x40.json"
    ))
    .unwrap();
    closed["39"] = rules["cases"][3]["expect"]["footerAfterEsc"].clone();
    for (i, key) in steps[4]["input"]["keys"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        press(&mut shell, key);
        match i {
            0 => check(&shell, &project_rows(steps, 3), 24, 39),
            1 => check(&shell, &project_rows(steps, 2), 25, 39),
            _ => check(&shell, &closed, 36, 39),
        }
    }
}

#[test]
fn project_2() {
    project(2);
}

#[test]
fn project_3() {
    project(3);
}

#[test]
fn project_4() {
    project(4);
}

#[test]
fn only_navigation_and_cancel_change_the_panel() {
    let scratch = workspace(&recording("hooks-panel"));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.workspace = scratch.0.clone();
    assert!(shell.enter("/hooks").is_empty());
    assert!(shell.conversation.modal());
    let list = shell.screen();
    for key in [Key::Tab, Key::Char('x'), Key::Left, Key::CtrlO] {
        shell.key(key);
        assert_eq!(shell.screen(), list);
    }
    shell.key(Key::Enter);
    let detail = shell.screen();
    shell.key(Key::Down);
    assert_eq!(shell.screen(), detail);
    shell.key(Key::CtrlC);
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to go back");
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.screen(), list);
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to close");
}
