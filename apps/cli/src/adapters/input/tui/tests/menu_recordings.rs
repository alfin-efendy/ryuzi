//! Discovery recordings, with Ryuzi's catalog and manual footer as in terminal_discovery.
use super::*;
use serde_json::Value;

fn keys(shell: &mut Shell, input: &Value, size: (usize, usize)) -> Vec<Effect> {
    let mut keys = Vec::new();
    if input["afterDraft"] == "" {
        keys.push(Key::End);
        keys.extend(vec![
            Key::Backspace;
            shell.composer.draft().text().chars().count() + 2
        ]);
    }
    if let Some(text) = input["text"].as_str() {
        keys.extend(text.chars().map(Key::Char));
    } else {
        for key in input["keys"].as_array().unwrap() {
            keys.push(match key.as_str().unwrap() {
                "Down" => Key::Down,
                "Up" => Key::Up,
                "Home" => Key::Home,
                "PageUp" => Key::PageUp,
                "PageDown" => Key::PageDown,
                "Tab" => Key::Tab,
                "Esc" => Key::Esc,
                "Backspace" => Key::Backspace,
                "Ctrl+C" => Key::CtrlC,
                other => panic!("unexpected key {other}"),
            });
        }
    }
    keys.into_iter()
        .flat_map(|key| shell.key_at(key, size.0, size.1))
        .collect()
}

fn check(
    shell: &Shell,
    size: (usize, usize),
    rows: &Value,
    cursor: &Value,
    list: &[String],
    step: usize,
) {
    let (width, height) = size;
    let screen = shell.screen_at(width, height);
    let mut expected = vec![String::new(); 5 - list.len()];
    expected.extend_from_slice(list);
    for row in height - 4..height {
        let line = rows[row.to_string()].as_str().unwrap();
        expected.push(match line {
            "{ruleFullWidth}" => "─".repeat(width),
            "❯" => "❯\u{a0}".into(),
            "  ⏵⏵ auto mode on (shift+tab to cycle)"
                if shell.composer.draft().text().is_empty() =>
            {
                DEFAULT_FOOTER.into()
            }
            "  ⏵⏵ auto mode on (shift+tab to cycle)" => "  ⏸ manual mode on".into(),
            _ => line.into(),
        });
    }
    assert_eq!(&screen[height - 9..], expected, "step {step}");
    let (_, frame) = shell.frame(None, width, height);
    let area = ratatui::layout::Rect::new(0, 0, width as u16, height as u16);
    let mut buffer = ratatui::buffer::Buffer::empty(area);
    ratatui::widgets::Widget::render(&frame, area, &mut buffer);
    let inverse: Vec<_> = buffer
        .content()
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.modifier.contains(ratatui::style::Modifier::REVERSED))
        .map(|(i, _)| (i / width, i % width))
        .collect();
    assert_eq!(
        inverse,
        [(
            cursor["row"].as_u64().unwrap() as usize,
            cursor["column"].as_u64().unwrap() as usize
        )],
        "step {step}"
    );
}

// Without the bundled skills but /batch, /debug and /loop the description column is 23 and more
// entries fit.
fn builtins(entries: &[(&str, &str)], selected: usize) -> Vec<String> {
    entries
        .iter()
        .enumerate()
        .map(|(i, (name, description))| {
            let marker = if selected == i { "  ❯ " } else { "    " };
            format!("{marker}{name:19}{description}")
        })
        .collect()
}

const OPEN: &[(&str, &str)] = &[
    ("/add-dir", "Add a working directory"),
    ("/auto-mode-setup", "Teach auto mode about your environment"),
    (
        "/autocompact",
        "Set how full the context gets before auto-summarizing",
    ),
    (
        "/background",
        "Send this session to the background and free the",
    ),
    ("", "terminal"),
];
const HE: &[(&str, &str)] = &[
    ("/help", "Show help and available commands"),
    ("/theme", "Change the theme"),
    ("/rewind", "Restore earlier code, conversation, or both"),
    ("/tasks", "View and manage this session's background work"),
    ("/debug", "Turn on debug logging and investigate problems"),
    (
        "/fork",
        "Copy this conversation into a new background session",
    ),
    ("", "and keep working here"),
    (
        "/subtask",
        "Send a subagent off with your full context; its result",
    ),
    ("", "comes back here"),
    (
        "/team-onboarding",
        "Help teammates ramp on Ryuzi with a guide from your",
    ),
    ("", "usage"),
];

#[test]
fn menu_keys_80x24() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/menu-keys-80x24.json"
    ))
    .unwrap();
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
    let size = (80, 24);
    let steps = data["launches"][0]["steps"].as_array().unwrap();
    for (i, step) in steps.iter().enumerate() {
        // The theme picker and the bundled /simplify skill aren't available.
        if matches!(i, 5 | 6 | 28 | 29) {
            continue;
        }
        let input = &step["input"];
        for press in 0..input["repeat"].as_u64().unwrap_or(1) as usize {
            let effects = keys(&mut shell, input, size);
            if i == 30 {
                assert_eq!(effects, [Effect::Exit]);
                continue;
            }
            assert!(effects.is_empty(), "{i}: {effects:?}");
            if let Some(hint) = step["escAgainToClearDrawn"].as_bool() {
                let row = shell.screen_at(80, 24)[19].clone();
                if hint {
                    assert_eq!(row, format!("{}esc again to clear", " ".repeat(60)));
                    shell
                        .composer
                        .expire(Instant::now() + Duration::from_secs(2));
                } else {
                    assert!(row.is_empty());
                }
            }
            let (rows, cursor) = if i == 22 {
                (
                    &step["rowsAfterEachPress"][press],
                    &step["drawnCursorAfterEachPress"][press],
                )
            } else {
                (&step["rows"], &step["drawnCursor"])
            };
            let list = match i {
                0 | 1 | 3 | 4 | 7 | 9 | 20 | 21 => {
                    builtins(&HE[..5], usize::from(i == 1 || i == 4))
                }
                8 | 10 => builtins(&HE[7..], 2),
                11 => builtins(&HE[4..9], 3),
                12..=15 => builtins(OPEN, 0),
                16 | 17 => builtins(OPEN, 1),
                22 if press == 0 => builtins(
                    &[
                        HE[0],
                        ("/hooks", "View hook configurations for tool events"),
                        HE[1],
                        (
                            "/batch",
                            "Plan a large change; background agents each open a PR",
                        ),
                    ],
                    0,
                ),
                22 if press == 1 => builtins(OPEN, 0),
                25 => vec![rows["19"].as_str().unwrap().into()],
                _ => vec![],
            };
            check(&shell, size, rows, cursor, &list, i);
        }
    }
    assert!(shell.transcript.is_empty());
    assert!(provider.requests().is_empty());
}

fn commands(data: &Value, count: usize) -> Scratch {
    let workspace = Scratch::new(data["case"].as_str().unwrap());
    for (name, body) in data["contributions"]
        .as_object()
        .unwrap()
        .iter()
        .take(count)
    {
        let file = workspace.0.join(name.split(" (").next().unwrap());
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, body.as_str().unwrap()).unwrap();
    }
    workspace
}

// Reflow only the rows whose wording differs in Ryuzi (ADR 0038 and /connect).
fn reflow(label: &str, text: &str, column: usize, width: usize) -> Vec<String> {
    let room = width - column - 2;
    let mut lines = Vec::new();
    let mut rest = text;
    for prefix in [label, ""] {
        let line = if rest.len() <= room {
            rest
        } else if lines.is_empty() {
            &rest[..rest[..=room].rfind(' ').unwrap()]
        } else {
            lines.push(format!("{}{}…", " ".repeat(column), &rest[..room - 1]));
            break;
        };
        lines.push(format!("    {prefix:pad$}{line}", pad = column - 4));
        rest = rest[line.len()..].trim_start();
        if rest.is_empty() {
            break;
        }
    }
    lines
}

fn entries(launch: &Value, width: usize) -> Vec<Vec<String>> {
    let column = launch["descriptionColumn"].as_u64().unwrap() as usize;
    let mut all = Vec::new();
    for entry in launch["entries"].as_array().unwrap() {
        let label = entry["label"].as_str().unwrap();
        // The bundled /deep-research workflow, whose words are the comparator's (F12 R80).
        if label == "/deep-research" {
            all.push(research(column));
            continue;
        }
        // Of the bundled skills Ryuzi ships /batch (batch-command-120x40.json), /debug
        // (fixtures/terminal/debug-command-120x40.json) and /loop.
        if !matches!(label, "/batch" | "/debug" | "/loop")
            && entry["rows"][0]
                .as_str()
                .unwrap()
                .contains("{bundledSkillDescription")
        {
            continue;
        }
        if label == "/context" {
            all.push(reflow(
                "/connect",
                "Connect a Provider and manage its accounts",
                column,
                width,
            ));
        }
        let changed = match label {
            "/btw" => "Ask a side question without interrupting Ryuzi",
            "/fast" => "Toggle fast mode",
            "/feedback" => "Send feedback to the hosted service or report a bug",
            "/goal" => "Set a goal Ryuzi checks before stopping",
            "/list-agents" => "List subagents, teammates, and other Ryuzi sessions you can message",
            "/login" => "Switch Provider accounts",
            "/logout" => "Sign out from your Provider account",
            "/memory" => "Inspect loaded instruction files",
            "/mobile" => "Show QR code to download the hosted mobile app",
            "/model" => "Choose a Model, its effort or a Combo",
            "/plugin" => "Manage Ryuzi plugins",
            "/powerup" => "Learn Ryuzi features in short lessons",
            "/radio" => "Listen to the hosted lo-fi radio",
            "/stickers" => "Check Ryuzi sticker availability",
            "/batch" => "Plan a large change; background agents each open a PR",
            "/debug" => "Turn on debug logging and investigate problems",
            "/init" => "Initialize a new AGENTS.md file with codebase documentation",
            "/insights" => "Generate a report analyzing your Ryuzi sessions",
            "/loop" => "Run a task again and again, at an interval or at the model's pace",
            "/team-onboarding" => "Help teammates ramp on Ryuzi with a guide from your usage",
            _ => {
                all.push(
                    entry["rows"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r.as_str().unwrap().to_owned())
                        .collect(),
                );
                continue;
            }
        };
        all.push(reflow(label, changed, column, width));
    }
    all
}

/// The rows of /deep-research in Ryuzi's menu at `column` (slash-menu-120x40.json): a dynamic
/// workflow's second row stands past its tag, and what does not fit in it is cut.
fn research(column: usize) -> Vec<String> {
    let (first, second) = match column {
        38 => (
            "Deep research harness — fan-out web searches, fetch sources,",
            "adversarially verify claims, synthesize a cited report.",
        ),
        52 => (
            "Deep research harness — fan-out web searches,",
            "fetch sources, adversarially verify claims, sy…",
        ),
        _ => ("Deep research harness —", "fan-out web searches, …"),
    };
    let tag = "[dynamic workflow] ";
    vec![
        format!(
            "    {:pad$}{tag}{first}",
            "/deep-research",
            pad = column - 4
        ),
        format!("{}{second}", " ".repeat(column + tag.len())),
    ]
}

// Apply the recording's windowModel to the remaining entries. Keep whole blocks.
fn bounds<T>(entries: &[Vec<T>], selected: usize) -> [usize; 2] {
    let mut first = selected;
    let mut last = selected;
    let mut above = 0;
    while first > 0 && above + entries[first - 1].len() <= 2 {
        first -= 1;
        above += entries[first].len();
    }
    let mut used = above + entries[selected].len();
    while last + 1 < entries.len() && used + entries[last + 1].len() <= 5 {
        last += 1;
        used += entries[last].len();
    }
    while first > 0 && used + entries[first - 1].len() <= 5 {
        first -= 1;
        used += entries[first].len();
    }
    [first, last]
}

fn window(entries: &[Vec<String>], selected: usize) -> Vec<String> {
    let [first, last] = bounds(entries, selected);
    let mut visible = entries[first..=last].to_vec();
    visible[selected - first][0].replace_range(..4, "  ❯ ");
    visible.concat()
}

fn walk(raw: &str, size: (usize, usize)) {
    let data: Value = serde_json::from_str(raw).unwrap();
    for (n, launch) in data["launches"].as_array().unwrap().iter().enumerate() {
        let workspace = commands(&data, n + 1);
        let provider = anthropic().shared();
        let mut boot = Boot::default();
        let mut shell = contribution_shell(
            &mut boot,
            talk(chat(std::slice::from_ref(&provider))).0,
            &workspace.0,
            vec![],
        );
        let all = entries(launch, size.0);
        let steps = launch["steps"].as_array().unwrap();
        for (i, step) in steps.iter().enumerate() {
            let input = &step["input"];
            if i == 3 {
                // Check the model against every captured range before using
                // it with the shorter catalog and reflowed descriptions.
                let original = launch["entries"].as_array().unwrap();
                let blocks: Vec<_> = original
                    .iter()
                    .map(|entry| entry["rows"].as_array().unwrap().clone())
                    .collect();
                for j in 0..input["repeat"].as_u64().unwrap() as usize {
                    let selected = (j + 1) % original.len();
                    assert_eq!(
                        step["selectedAfterEachPress"][j],
                        original[selected]["label"]
                    );
                    assert_eq!(
                        step["windowAfterEachPress"][j],
                        serde_json::json!(bounds(&blocks, selected))
                    );
                }
                // One circuit and one further Down, omitting unshipped skills.
                for press in 1..=all.len() + 1 {
                    assert!(keys(&mut shell, input, size).is_empty());
                    let list = window(&all, press % all.len());
                    check(
                        &shell,
                        size,
                        &steps[0]["rows"],
                        &steps[0]["drawnCursor"],
                        &list,
                        press,
                    );
                }
                continue;
            }
            assert!(keys(&mut shell, input, size).is_empty());
            let list = match i {
                0 | 2 => window(&all, 0),
                1 => window(&all, all.len() - 1),
                4 => vec![],
                5 => recorded_list(&step["rows"], size.1),
                _ => {
                    let mut matches = Vec::new();
                    if input["text"] == "/he" {
                        matches.push("/help");
                    }
                    if n == 1 {
                        matches.push("…");
                    }
                    if input["text"] == "/he" {
                        // /debug before /fork, as menu-keys-80x24.json records '/he'.
                        matches.extend(["/theme", "/rewind", "/tasks", "/debug"]);
                    }
                    let filtered: Vec<_> = matches
                        .iter()
                        .map(|label| {
                            all.iter()
                                .find(|block| block[0].trim_start().starts_with(label))
                                .unwrap()
                                .clone()
                        })
                        .collect();
                    window(&filtered, 0)
                }
            };
            check(&shell, size, &step["rows"], &step["drawnCursor"], &list, i);
        }
        assert!(shell.transcript.is_empty());
        assert!(provider.requests().is_empty());
    }
}

fn recorded_list(rows: &Value, height: usize) -> Vec<String> {
    (height - 9..height - 4)
        .map(|i| {
            rows[i.to_string()]
                .as_str()
                .unwrap_or_default()
                .replace('\\', std::path::MAIN_SEPARATOR_STR)
        })
        .collect()
}

#[test]
fn menu_window_and_long_names_120x40() {
    walk(
        include_str!(
            "../../../../../../../tests/fixtures/discovery/menu-window-and-long-names-120x40.json"
        ),
        (120, 40),
    );
}

#[test]
fn menu_window_and_long_names_80x24() {
    walk(
        include_str!(
            "../../../../../../../tests/fixtures/discovery/menu-window-and-long-names-80x24.json"
        ),
        (80, 24),
    );
}

// The short recording supplies complete windows. Read their highlighted labels
// in order, reflowing descriptions at Ryuzi's narrower column.
fn narrow_commands(step: &Value) -> Vec<Vec<String>> {
    let catalog = Catalog::new(vec![], vec![], false);
    let mut blocks = Vec::new();
    for rows in step["windowAfterEachPress"].as_array().unwrap() {
        let line = rows
            .as_object()
            .unwrap()
            .values()
            .find_map(|v| v.as_str()?.strip_prefix("  ❯ "))
            .unwrap();
        let label = line.split_whitespace().next().unwrap();
        if line.contains("{bundledSkillDescription")
            && !matches!(label, "/batch" | "/debug" | "/loop")
        {
            continue;
        }
        if label == "/context" {
            blocks.push(reflow(
                "/connect",
                "Connect a Provider and manage its accounts",
                23,
                60,
            ));
        }
        blocks.push(reflow(
            label,
            &catalog.find(&label[1..]).unwrap().description,
            23,
            60,
        ));
    }
    blocks.rotate_right(1);
    blocks
}

#[test]
fn menu_and_mention_list_60x20() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/menu-and-mention-list-60x20.json"
    ))
    .unwrap();
    // Preserve the recording's enumeration order while exercising the live index.
    #[derive(Debug)]
    struct Recorded(WorkspaceFiles);
    impl Paths for Recorded {
        fn top_level(&self) -> Vec<String> {
            let mut names = self.0.top_level();
            names.sort_by_key(|name| name.to_ascii_lowercase());
            names
        }
        fn index(&self) -> mention::Index {
            self.0.index()
        }
    }
    let workspace = Scratch::new("menu-mentions");
    for name in [
        "README.md",
        "notes.txt",
        "alpha.txt",
        "alpine/one.txt",
        "docs/guide.md",
    ] {
        let file = workspace.0.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "").unwrap();
    }
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
    shell.composer = Composer::new(
        Catalog::new(vec![], vec![], false),
        Some(Box::new(Recorded(WorkspaceFiles(workspace.0.clone())))),
    );
    let size = (60, 20);
    let steps = data["launches"][0]["steps"].as_array().unwrap();
    let all = narrow_commands(&steps[3]);
    let he = narrow_commands(&steps[6]);
    for (i, step) in steps.iter().enumerate() {
        let repeat = match i {
            3 => all.len(),
            6 => he.len(),
            9 => 6, // Five files and wrap, without the six bundled agents.
            12 => 5,
            _ => 1,
        };
        for press in 0..repeat {
            let effects = keys(&mut shell, &step["input"], size);
            if i == 14 {
                assert_eq!(effects, [Effect::Exit]);
                continue;
            }
            assert!(effects.is_empty());
            if i == 11 {
                shell.wait_for_paths();
            }
            let frame = if repeat > 1 { &steps[i - 1] } else { step };
            let rows = &frame["rows"];
            let list = match i {
                0 | 2 => window(&all, 0),
                1 => window(&all, all.len() - 1),
                3 => window(&all, (press + 1) % repeat),
                5 => window(&he, 0),
                6 => window(&he, (press + 1) % repeat),
                9 => {
                    let mut files = recorded_list(rows, 20);
                    files[press % 5].replace_range(..4, "  ❯ ");
                    files
                }
                12 => recorded_list(&step["windowAfterEachPress"][press], 20),
                _ => recorded_list(rows, 20),
            };
            check(&shell, size, rows, &frame["drawnCursor"], &list, i);
        }
    }
    assert!(shell.transcript.is_empty());
    assert!(provider.requests().is_empty());
}

/// batch-command-120x40.json, menu and help: /batch and its argument hint in the menu, and its
/// row in /help, between /background and /branch.
#[test]
fn batch_is_in_the_menu_and_in_help() {
    let mut boot = Boot::default();
    let provider = anthropic().shared();
    let mut shell = slash_recordings::launch(&mut boot, &provider);
    let case = slash_recordings::batch_recording("menu");
    for step in &case["launches"][0]["steps"].as_array().unwrap()[1..] {
        for input in step["input"].as_array().unwrap() {
            match input["keys"][0].as_str() {
                Some("Ctrl+U") => _ = shell.key(Key::CtrlU),
                _ => _ = mention_recordings::input(&mut shell, input, WIDTH, HEIGHT),
            }
        }
        // The hint of Ctrl+U was over when the recorded steps ended.
        shell
            .composer
            .idle_until(Instant::now() + Duration::from_secs(6));
        let mut expected = vec![String::new(); HEIGHT];
        slash_recordings::update(&mut expected, &step["rows"]);
        assert_eq!(shell.screen()[31..], expected[31..], "{}", step["label"]);
    }

    let mut boot = Boot::default();
    let mut shell = slash_recordings::launch(&mut boot, &provider);
    shell.enter("/help");
    shell.key(Key::Right);
    let case = slash_recordings::batch_recording("help");
    let rows = &case["launches"][0]["steps"][2]["rows"];
    assert!(rows["11"].as_str().unwrap().starts_with("    /batch "));
    for (row, shown) in shell.screen().iter().enumerate().take(13).skip(7) {
        assert_eq!(shown, rows[row.to_string()].as_str().unwrap());
    }
}
