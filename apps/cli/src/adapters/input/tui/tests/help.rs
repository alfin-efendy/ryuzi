//! Help through the same input and frame paths as the shell. Step numbers are zero based.

use super::*;
use serde_json::Value;

fn filter() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/filter-and-help.json"
    ))
    .unwrap()
}

fn classic() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/classic-renderer-panels-80x24.json"
    ))
    .unwrap()
}

fn replay(
    shell: &mut Shell,
    steps: &Value,
    range: std::ops::RangeInclusive<usize>,
    size: (usize, usize),
) -> Vec<Effect> {
    let mut effects = Vec::new();
    for i in range {
        let input = &steps[i]["input"];
        if let Some(text) = input["text"].as_str() {
            for c in text.chars() {
                effects.extend(shell.key_at(Key::Char(c), size.0, size.1));
            }
        } else {
            for key in input["keys"].as_array().unwrap() {
                let key = match key.as_str().unwrap() {
                    "Tab" => Key::Tab,
                    "Enter" => Key::Enter,
                    "Right" => Key::Right,
                    "Esc" => Key::Esc,
                    other => panic!("unexpected key {other}"),
                };
                effects.extend(shell.key_at(key, size.0, size.1));
            }
        }
    }
    effects
}

fn recorded(rows: &Value, first: usize, last: usize) -> Vec<String> {
    (first..=last)
        .map(|i| rows[i.to_string()].as_str().unwrap_or_default().to_owned())
        .collect()
}

// The discovery fixtures start in auto mode. ADR 0025 uses manual mode here.
// authorization/turn-keys-120x40.json (k-early-1) gives the draft row and
// authorization/mode-cycle-no-auto-120x40.json (12 s later) the idle row.
fn manual_footer(row: &Value, draft: bool) -> &'static str {
    assert_eq!(row, "  ⏵⏵ auto mode on (shift+tab to cycle)");
    if draft {
        "  ⏸ manual mode on"
    } else {
        DEFAULT_FOOTER
    }
}

fn general(rows: &Value, classic: bool) -> Vec<String> {
    let mut expected = if classic {
        recorded(rows, 5, 22)
    } else {
        recorded(rows, 24, 39)
    };
    expected[0] = if classic {
        "─".repeat(80)
    } else {
        "▔".repeat(120)
    };
    expected[3] =
        "  Ryuzi reads your code, changes it with your permission and runs commands".into();
    if classic {
        expected[4] = "  from your terminal.".into();
    } else {
        expected[3].push_str(" from your terminal.");
    }
    // The supported entries of the ? panel, packed within their recorded columns.
    let column = if classic { 24 } else { 26 };
    expected[6..].fill(String::new());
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
        expected[6 + i] = format!("{left:column$}{middle}");
    }
    *expected.last_mut().unwrap() = rows[if classic { "22" } else { "39" }]
        .as_str()
        .unwrap()
        .into();
    expected
}

fn commands(rows: &Value, classic: bool) -> Vec<String> {
    let (mut expected, count, width, end) = if classic {
        (recorded(rows, 1, 22), 12, 80, 78)
    } else {
        (recorded(rows, 2, 39), 28, 120, 116)
    };
    expected[0] = if classic {
        "─".repeat(width)
    } else {
        "▔".repeat(width)
    };
    // Both renderers list the current commands in alphabetical order.
    let catalog = Catalog::new(vec![], vec![], classic);
    let mut listed: Vec<_> = catalog
        .listed()
        .iter()
        .map(|found| catalog.get(found.index))
        .collect();
    listed.sort_by_key(|command| &command.name);
    for (row, command) in expected[5..5 + count].iter_mut().zip(&listed) {
        // Keep the fixture's marker and description column, replacing the catalog.
        let prefix = &row[..row.find('/').unwrap()];
        let description = &command.description;
        let text = if description.chars().count() > end - 32 {
            format!(
                "{}…",
                description.chars().take(end - 33).collect::<String>()
            )
        } else {
            description.clone()
        };
        *row = format!("{prefix}/{:<27}{text}", command.name);
    }
    expected[5 + count] = format!("    ↓ {} more", listed.len() - count);
    expected[7 + count].clear(); // No Ryuzi documentation link.
    expected
}

fn fullscreen(step: usize) {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    let before = shell.screen();
    let steps = &filter()["steps"];
    let effects = replay(&mut shell, steps, 3..=step, (120, 40));
    let mut expected = before.clone();
    let rows = &steps[step]["rows"];
    let inverse = match step {
        5 | 9 => {
            expected[4..24].fill(String::new());
            expected[24..].clone_from_slice(&general(rows, false));
            (7..16).map(|x| (25, x)).collect::<Vec<_>>()
        }
        6 => {
            expected[0] = before[3].clone();
            expected[1].clear();
            expected[2..].clone_from_slice(&commands(rows, false));
            (17..27).map(|x| (3, x)).collect()
        }
        7 | 10 => {
            expected[37] = rows["37"].as_str().unwrap().into();
            expected[39] = manual_footer(&rows["39"], false).into();
            vec![(37, 2)]
        }
        _ => unreachable!(),
    };
    assert_eq!(shell.screen(), expected);
    assert_eq!(shell.inverse(), inverse);
    assert_eq!(effects, [Effect::History("/help".into())]);
    assert!(shell.transcript.is_empty());
}

#[test]
fn completed_general() {
    fullscreen(5);
}
#[test]
fn right_to_commands() {
    fullscreen(6);
}
#[test]
fn close_commands() {
    fullscreen(7);
}
#[test]
fn selected_general() {
    fullscreen(9);
}
#[test]
fn close_general() {
    fullscreen(10);
}

fn inline(step: usize) {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.composer.set_renderer(Renderer::Classic);
    let draw = |shell: &Shell| view::classic_frame(80, 24, &shell.frame(None, 80, 24).1);
    let before = draw(&shell);
    let steps = &classic()["launches"][0]["steps"];
    let effects = replay(&mut shell, steps, 1..=step, (80, 24));
    let rows = &steps[step]["rows"];
    // Compare the inline frame below the transcript. Help leaves no transcript rows in Ryuzi.
    let mut expected = match step {
        2 => general(rows, true),
        3 => commands(rows, true),
        4 => {
            let mut rows = recorded(rows, 7, 15);
            rows[0] = "─".repeat(80);
            rows[4] = rows[4].replace(".claude/", ".ryuzi/");
            rows[6].clear();
            rows
        }
        5 => {
            let mut expected = before;
            *expected.last_mut().unwrap() = manual_footer(&rows["11"], false).into();
            expected
        }
        _ => unreachable!(),
    };
    if step < 5 {
        let tab = [" General ", " Commands ", " Custom commands "][step - 2];
        expected[1].push(' ');
        expected[1] = expected[1].replace(tab, &format!("\x1b[7m{tab}\x1b[27m"));
    }
    assert_eq!(draw(&shell), expected);
    assert_eq!(effects, [Effect::History("/help".into())]);
    assert!(shell.transcript.is_empty());
}

#[test]
fn classic_general() {
    inline(2);
}
#[test]
fn classic_commands() {
    inline(3);
}
#[test]
fn classic_custom() {
    inline(4);
}
#[test]
fn classic_close() {
    inline(5);
}

fn timing(launch: &Value) {
    let mut boot = Boot::default();
    let provider = anthropic().shared();
    let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
    let journal = Scratch::new("help");
    shell
        .conversation
        .open_journal(cleared_journal(&journal), &Default::default());
    let before = shell.screen();
    let steps = &launch["steps"];
    for step in 0..=2 {
        let effects = replay(&mut shell, steps, step..=step, (120, 40));
        let rows = &steps[step]["rows"];
        let screen = shell.screen();
        if step == 1 {
            for i in [24, 25, 39] {
                assert_eq!(screen[i], rows[i.to_string()]);
            }
            assert_eq!(effects, [Effect::History("/help".into())]);
        } else {
            assert_eq!(screen[36], "─".repeat(120));
            assert_eq!(
                screen[37].trim_end(),
                rows["37"].as_str().unwrap().trim_end()
            );
            assert_eq!(screen[38], screen[36]);
            assert_eq!(screen[39], manual_footer(&rows["39"], step == 0));
            assert!(effects.is_empty());
        }
        assert!(!shell.conversation.busy());
        assert!(shell.transcript.is_empty());
    }
    assert_eq!(shell.screen(), before);
    assert_eq!(shell.inverse(), [(37, 2)]);
    drop(shell);
    assert!(!journal.0.join("new.jsonl").exists());
    assert!(provider.requests().is_empty());
}

#[test]
fn panel_and_clear() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/panel-and-clear-status-timing-120x40.json"
    ))
    .unwrap();
    timing(&data["launches"][0]);
}

#[test]
fn submission() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/submission-status-timing-120x40.json"
    ))
    .unwrap();
    timing(&data["launches"][1]);
}

#[test]
fn custom_commands_footer() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/user-commands-120x40.json"
    ))
    .unwrap();
    let steps = &data["launches"][0]["steps"];
    let (workspace, _) = skill_workspace("help-footer");
    let mut boot = Boot::default();
    let mut shell = contribution_shell(&mut boot, talk(chat(&[])).0, &workspace.0, vec![]);
    shell.enter("/help");
    shell.key(Key::Right);
    shell.key(Key::Right);
    assert_eq!(shell.screen()[39], steps[10]["rows"]["39"]);
    shell.key(Key::Esc);
    assert_eq!(
        shell.screen()[39],
        manual_footer(&steps[11]["rows"]["39"], false)
    );
}

#[test]
fn custom_commands_come_from_the_menu() {
    let (workspace, _) = skill_workspace("help-custom");
    let mut boot = Boot::default();
    let mut shell = contribution_shell(&mut boot, talk(chat(&[])).0, &workspace.0, vec![]);
    type_text(&mut shell, "/p29-skill");
    let Some(Menu::Commands { items, .. }) = shell.composer.menu() else {
        panic!("missing skill")
    };
    let skill = &items[0];
    shell.key(Key::Esc);
    for _ in 0..10 {
        shell.key(Key::Backspace);
    }
    shell.enter("/help");
    shell.key(Key::Right);
    shell.key(Key::Right);
    let screen = shell.screen();
    assert!(
        screen
            .iter()
            .any(|row| row.contains(&skill.label) && row.contains(&skill.description)),
        "{screen:?}"
    );
    for key in [
        Key::Char('a'),
        Key::Down,
        Key::Left,
        Key::Tab,
        Key::Right,
        Key::Enter,
    ] {
        shell.key(key);
        assert_eq!(shell.screen(), screen);
    }
}
