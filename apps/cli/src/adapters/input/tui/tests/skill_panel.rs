//! Replay the two /skills recordings through the shell and its command catalog.

use super::*;
use serde_json::Value;

fn discovery() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/skills-120x40.json"
    ))
    .unwrap()
}

fn project() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/extensions/skills-panel-120x40.json"
    ))
    .unwrap()
}

fn seed(root: &Path, fixture: &Value) {
    for (scope, files) in fixture["contributions"].as_object().unwrap() {
        let dir = if scope == "profile" {
            root.join("profile")
        } else {
            root.to_owned()
        };
        for (name, text) in files.as_object().unwrap() {
            let path = dir.join(name.replace(".claude/", ".ryuzi/"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text.as_str().unwrap()).unwrap();
        }
    }
}

// The three-skill recording references discovery's frame and gives only changed rows.
// Drop the unanswered search row and following blank, moving everything below the
// count two rows higher within the panel. Keep only the keys the panel answers.
fn expected(steps: &[Value]) -> Vec<String> {
    let frame = &discovery()["launches"][0]["steps"][12]["rows"];
    let first = if steps[0]["rows"]["31"].is_string() {
        31
    } else {
        30
    };
    let mut rows = vec![
        frame["28"]
            .as_str()
            .unwrap()
            .replace("{overlineFullWidth}", &"▔".repeat(WIDTH)),
        frame["29"].as_str().unwrap().to_owned(),
        steps[0]["rows"][first.to_string()]
            .as_str()
            .unwrap()
            .to_owned(),
        String::new(),
    ];
    for row in first + 4..=37 {
        rows.push(
            steps
                .iter()
                .rev()
                .find_map(|step| step["rows"][row.to_string()].as_str())
                .unwrap()
                .to_owned(),
        );
    }
    rows.push(String::new());
    rows.push(
        frame["39"]
            .as_str()
            .unwrap()
            .replace("Space to change · / to search · t to sort · ", ""),
    );
    rows
}

fn replay(fixture: Value, range: std::ops::RangeInclusive<usize>) {
    let root = Scratch::new(&format!("skill-panel-{}", range.end()));
    seed(&root.0, &fixture);
    let mut boot = Boot::default();
    let mut shell = contribution_shell(&mut boot, talk(chat(&[])).0, &root.0, vec![]);
    let steps = &fixture["launches"][0]["steps"].as_array().unwrap()[range];
    for step in steps {
        let input = &step["input"];
        if let Some(text) = input["text"].as_str() {
            for c in text.chars() {
                shell.key(Key::Char(c));
            }
        }
        for key in input
            .get("then")
            .unwrap_or(&input["keys"])
            .as_array()
            .unwrap()
        {
            shell.key(match key.as_str().unwrap() {
                "Enter" => Key::Enter,
                "Down" => Key::Down,
                "Esc" => Key::Esc,
                other => panic!("unexpected key {other}"),
            });
        }
    }
    let rows = &steps.last().unwrap()["rows"];
    if rows["36"] == "{ruleFullWidth}" {
        // Discovery step 13 shows only the composer. ADR 0025 uses manual mode.
        let rule = "─".repeat(WIDTH);
        assert_eq!(rows["39"], "  ⏵⏵ auto mode on (shift+tab to cycle)");
        assert_eq!(
            shell.rows(36, 39),
            [
                rule.clone(),
                format!("{}\u{a0}", rows["37"].as_str().unwrap()),
                rule,
                DEFAULT_FOOTER.into()
            ]
        );
        assert_eq!(shell.inverse(), [(37, 2)]);
    } else {
        let panel = expected(steps);
        assert_eq!(shell.rows(HEIGHT - panel.len(), HEIGHT - 1), panel);
        assert!(shell.inverse().is_empty());
    }
    assert!(shell.transcript.is_empty());
}

#[test]
fn includes_hidden_user_skill() {
    replay(discovery(), 12..=12);
}

#[test]
fn three_project_skills() {
    replay(project(), 0..=0);
}

#[test]
fn down_selects_beta() {
    replay(project(), 0..=1);
}

#[test]
fn esc_restores_composer() {
    replay(discovery(), 12..=13);
}

#[test]
fn bounds_inert_keys_and_ctrl_c() {
    let root = Scratch::new("skill-panel-keys");
    seed(&root.0, &project());
    let mut boot = Boot::default();
    let mut shell = contribution_shell(&mut boot, talk(chat(&[])).0, &root.0, vec![]);
    assert!(shell.enter("/skills").is_empty());
    let first = shell.screen();
    assert!(shell.conversation.modal());
    for key in [
        Key::Up,
        Key::Enter,
        Key::Char(' '),
        Key::Char('/'),
        Key::Char('t'),
    ] {
        shell.key(key);
        assert_eq!(shell.screen(), first);
    }
    shell.key(Key::Down);
    shell.key(Key::Down);
    let last = shell.screen();
    assert!(last[37].contains("❯ ✔ gamma-skill"));
    shell.key(Key::Down);
    assert_eq!(shell.screen(), last);
    shell.key(Key::Up);
    shell.key(Key::Up);
    assert_eq!(shell.screen(), first);
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(&shell.screen()[..39], &first[..39]);
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to close");
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(!shell.conversation.modal());
    assert!(shell.transcript.is_empty());
}

#[test]
fn plugin_follows_user_and_commands_are_excluded() {
    let root = Scratch::new("skill-panel-plugin");
    for file in [
        "profile/skills/z/SKILL.md",
        "demo/skills/a/SKILL.md",
        "demo/commands/other.md",
        ".ryuzi/commands/local.md",
    ] {
        let path = root.0.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "Short.").unwrap();
    }
    let mut boot = Boot::default();
    let mut shell = contribution_shell(&mut boot, talk(chat(&[])).0, &root.0, vec!["demo".into()]);
    shell.enter("/skills");
    assert_eq!(shell.screen()[34], "  2 skills");
    assert_eq!(
        shell.rows(36, 37),
        [
            "  ❯ ✔ z        user · < 20 tokens",
            "    ✔ demo:a   demo · < 20 tokens",
        ]
    );
}

#[test]
fn one_skill_even_when_neither_caller_can_invoke_it() {
    let (root, path) = skill_workspace("skill-panel-single");
    std::fs::write(
        path,
        "---\nuser-invocable: false\ndisable-model-invocation: true\n---\nShort.",
    )
    .unwrap();
    let mut boot = Boot::default();
    let mut shell = contribution_shell(&mut boot, talk(chat(&[])).0, &root.0, vec![]);
    shell.enter("/skills");
    assert_eq!(shell.screen()[35], "  1 skill");
    assert_eq!(
        shell.screen()[37],
        "  ❯ ✔ p29-skill   project · < 20 tokens"
    );
}
