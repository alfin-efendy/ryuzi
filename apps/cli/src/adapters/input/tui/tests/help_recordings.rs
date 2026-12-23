//! Help at 120x40. The discovery cases refer to the snapshots in these two recordings.
use super::*;
use crate::domain::command::Command;
use serde_json::Value;

fn user_commands() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/user-commands-120x40.json"
    ))
    .unwrap()
}

fn filter() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/filter-and-help.json"
    ))
    .unwrap()
}

const SETTINGS: &str = r#"{"theme": "auto", "disableAutoMode": "disable"}"#;

fn setup(data: &Value) -> Scratch {
    let workspace = Scratch::new(data["case"].as_str().unwrap());
    for (dir, files) in [
        (
            "profile",
            user_commands()["contributions"]["profile"].clone(),
        ),
        ("", data["contributions"]["workspace"].clone()),
    ] {
        for (name, body) in files.as_object().unwrap() {
            let path = workspace.0.join(dir).join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body.as_str().unwrap()).unwrap();
        }
    }
    std::fs::write(workspace.0.join("profile/settings.json"), SETTINGS).unwrap();
    workspace
}

fn recorded(rows: &Value, first: usize) -> Vec<String> {
    (first..HEIGHT)
        .map(|i| match rows[i.to_string()].as_str().unwrap_or_default() {
            "{overlineFullWidth}" => "▔".repeat(WIDTH),
            "  For more help: {docsOverviewUrl}" => String::new(),
            text => text.into(),
        })
        .collect()
}

fn list(custom: bool) -> Vec<String> {
    if custom {
        return recorded(&user_commands()["launches"][0]["steps"][10]["rows"], 28);
    }
    commands_tab(vec![])
}

/// The Commands tab of a shell whose discovered commands among the built-in prompts are `found`.
fn commands_tab(found: Vec<Command>) -> Vec<String> {
    let mut expected = recorded(&filter()["steps"][6]["rows"], 2);
    // As in help::right_to_commands, substitute Ryuzi's alphabetical catalog.
    let catalog = Catalog::new(found, vec![], false);
    let mut commands: Vec<_> = catalog
        .listed()
        .iter()
        .map(|found| catalog.get(found.index))
        .collect();
    commands.sort_by_key(|cmd| &cmd.name);
    for (row, cmd) in expected[5..33].iter_mut().zip(&commands) {
        let marker = &row[..row.find('/').unwrap()];
        let text = &cmd.description;
        let description = if text.chars().count() > 84 {
            format!("{}…", text.chars().take(83).collect::<String>())
        } else {
            text.clone()
        };
        *row = format!("{marker}/{:<27}{description}", cmd.name);
    }
    expected[33] = format!("    ↓ {} more", commands.len() - 28);
    expected
}

/// The bundled workflow's command, which a shell that discovers its commands lists among the
/// built-in prompts, as the recorded Commands tab does (filter-and-help.json, F12 R79, R80).
fn bundled() -> Vec<Command> {
    let definitions = crate::application::workflow::bundled::definitions();
    (definitions.iter())
        .filter_map(|definition| crate::adapters::output::workflows::command(definition, false))
        .collect()
}

fn assert_panel(shell: &Shell, expected: &[String], snapshot: &Value) {
    let screen = shell.screen();
    assert_eq!(&screen[HEIGHT - expected.len()..], expected);
    let mut cells = vec![];
    for span in snapshot["drawnCursor"]["inverse"].as_array().unwrap() {
        for x in span[1].as_u64().unwrap()..span[2].as_u64().unwrap() {
            cells.push((span[0].as_u64().unwrap() as usize, x as usize));
        }
    }
    assert_eq!(shell.inverse(), cells);
}

#[test]
fn help_list_down_focus_120x40() {
    replay(include_str!(
        "../../../../../../../tests/fixtures/discovery/help-list-down-focus-120x40.json"
    ));
}

#[test]
fn help_list_typed_keys_120x40() {
    replay(include_str!(
        "../../../../../../../tests/fixtures/discovery/help-list-typed-keys-120x40.json"
    ));
}

fn replay(raw: &str) {
    let data: Value = serde_json::from_str(raw).unwrap();
    let workspace = setup(&data);
    for case in data["cases"].as_array().unwrap() {
        let custom = case["name"]
            .as_str()
            .unwrap()
            .starts_with("Custom commands");
        let provider = anthropic().shared();
        let mut boot = Boot::default();
        let conversation = talk(chat(std::slice::from_ref(&provider))).0;
        let mut shell = if custom {
            contribution_shell(&mut boot, conversation, &workspace.0, vec![])
        } else {
            shell(&mut boot, conversation)
        };
        assert_eq!(
            shell.enter(if custom { "/help" } else { "/he" }),
            [Effect::History("/help".into())]
        );
        assert!(shell.key(Key::Right).is_empty());
        if custom {
            // The Commands tab excludes the three entries on Custom commands.
            assert_eq!(&shell.screen()[2..], commands_tab(bundled()));
            assert!(shell.key(Key::Right).is_empty());
        }
        let mut expected = list(custom);
        if let Some(text) = case["typed"].as_str() {
            assert_panel(&shell, &expected, case);
            let before = shell.screen();
            for c in text.chars() {
                assert!(shell.key(Key::Char(c)).is_empty());
                assert_eq!(shell.screen(), before);
                assert_panel(&shell, &expected, case);
            }
            assert!(shell.key(Key::Esc).is_empty());
            assert_eq!(shell.inverse(), [(37, 2)]);
            assert!(shell.key(Key::CtrlC).is_empty());
            assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
        } else {
            assert_panel(&shell, &expected, &case["before"]);
            assert!(shell.key(Key::Down).is_empty());
            *expected.last_mut().unwrap() =
                "  ↓ to navigate · ←/→ to switch · Esc to go back".into();
            assert_panel(&shell, &expected, &case["after"]);
        }
        if custom {
            for (file, body) in user_commands()["contributions"]["profile"]
                .as_object()
                .unwrap()
            {
                assert_eq!(
                    std::fs::read_to_string(workspace.0.join("profile").join(file)).unwrap(),
                    *body
                );
            }
            assert!(!workspace.0.join(".ryuzi/settings.json").exists());
            assert!(!workspace.0.join(".ryuzi/settings.local.json").exists());
            assert_eq!(
                std::fs::read_to_string(workspace.0.join("profile/settings.json")).unwrap(),
                SETTINGS
            );
        }
        assert!(shell.transcript.is_empty());
        assert!(provider.requests().is_empty());
    }
}

fn tab(data: &Value, name: &str) -> Vec<String> {
    match name {
        "Commands" => list(false),
        "Custom commands" => {
            let mut lines = recorded(&data["screens"]["customEmpty"]["rows"], 31);
            lines[4] = lines[4].replace(".claude/", ".ryuzi/");
            lines[6].clear();
            lines
        }
        "General" => {
            let mut lines = recorded(&filter()["steps"][5]["rows"], 24);
            lines[3] = "  Ryuzi reads your code, changes it with your permission and runs commands from your terminal.".into();
            // The supported shortcuts, as in help::completed_general.
            lines[6..15].fill(String::new());
            for (i, (left, middle)) in [
                ("  / for commands", "esc esc to clear input"),
                ("  @ for file paths", "shift+tab to cycle modes"),
                ("", "ctrl+o to see full transcript"),
                ("", "backslash (\\) then enter for"),
                ("", "newline"),
            ]
            .iter()
            .enumerate()
            {
                lines[6 + i] = format!("{left:26}{middle}");
            }
            lines
        }
        _ => panic!("unknown tab {name}"),
    }
}

#[test]
fn classic_help_custom_right_120x40() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/classic-help-custom-right-120x40.json"
    ))
    .unwrap();
    let steps = &data["steps"];
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
    shell.composer.set_renderer(Renderer::Classic);
    let draw =
        |shell: &Shell| view::classic_frame(WIDTH, HEIGHT, &shell.frame(None, WIDTH, HEIGHT).1);
    let closed = draw(&shell);
    type_text(&mut shell, steps[0]["input"]["text"].as_str().unwrap());
    assert!(draw(&shell)[3].starts_with("  ❯ /help "));
    assert_eq!(shell.key(Key::Enter), [Effect::History("/help".into())]);
    let general = draw(&shell);
    assert!(general[1].contains("\x1b[7m General \x1b[27m"));
    assert!(shell.key(Key::Right).is_empty());
    assert!(draw(&shell)[1].contains("\x1b[7m Commands \x1b[27m"));
    assert!(shell.key(Key::Right).is_empty());

    // The inline frame starts at the rule below the header and command echo.
    let panel = |step: &Value| {
        let rows = &step["rows"];
        let mut expected = recorded(rows, 7);
        expected.truncate(rows["rowRange"][1].as_u64().unwrap() as usize + 1 - 7);
        expected[0] = "─".repeat(WIDTH);
        expected[1].push(' ');
        let span = &step["drawnCursor"]["inverse"][0];
        let strip = &mut expected[span[0].as_u64().unwrap() as usize - 7];
        strip.insert_str(span[2].as_u64().unwrap() as usize, "\x1b[27m");
        strip.insert_str(span[1].as_u64().unwrap() as usize, "\x1b[7m");
        expected
    };
    let mut custom = panel(&steps[3]);
    custom[4] = custom[4].replace(".claude/", ".ryuzi/");
    custom[6].clear(); // No Ryuzi documentation link.
    assert_eq!(draw(&shell), custom);

    assert!(shell.key(Key::Right).is_empty());
    assert_eq!(draw(&shell), general);
    let mut expected = panel(&steps[4]);
    // Use the same Ryuzi description and supported shortcuts as the left wrap.
    let supported = tab(&data, "General");
    expected[3].clone_from(&supported[3]);
    expected[6..12].clone_from_slice(&supported[6..12]);
    expected[13].clear();
    assert_eq!(draw(&shell), expected);

    assert!(shell.key(Key::Esc).is_empty());
    assert_eq!(draw(&shell), closed);
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    assert!(shell.transcript.is_empty());
    assert!(provider.requests().is_empty());
}

#[test]
fn help_tabs_left_wrap_120x40() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/help-tabs-left-wrap-120x40.json"
    ))
    .unwrap();
    let cases = data["cases"].as_array().unwrap();
    for (n, case) in cases.iter().enumerate() {
        let provider = anthropic().shared();
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
        type_text(
            &mut shell,
            data["steps"][0]["input"]["text"].as_str().unwrap(),
        );
        assert_eq!(
            shell.rows(31, 35),
            [
                "  ❯ /help              Show help and available commands",
                "    /theme             Change the theme",
                "    /rewind            Restore earlier code, conversation, or both",
                "    /tasks             View and manage this session's background work",
                "    /debug             Turn on debug logging and investigate problems",
            ]
        );
        assert_eq!(shell.key(Key::Enter), [Effect::History("/help".into())]);
        for (i, before) in cases.iter().enumerate().take(n + 1) {
            if i > 0 {
                assert!(shell.key(Key::Right).is_empty());
            }
            let expected = tab(&data, before["tabBefore"].as_str().unwrap());
            assert_eq!(&shell.screen()[HEIGHT - expected.len()..], expected);
        }
        assert!(shell.key(Key::Left).is_empty());
        let expected = tab(&data, case["tabAfter"].as_str().unwrap());
        assert_panel(
            &shell,
            &expected,
            &serde_json::json!({"drawnCursor": case["drawnCursorAfter"]}),
        );
        assert!(shell.key(Key::Esc).is_empty());
        assert_eq!(shell.inverse(), [(37, 2)]);
        assert!(shell.key(Key::CtrlC).is_empty());
        assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
        assert!(shell.transcript.is_empty());
        assert!(provider.requests().is_empty());
    }
}
