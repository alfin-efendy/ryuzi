//! File suggestions and insertions on the fullscreen composer.
use super::*;
use serde_json::Value;

#[derive(Debug)]
pub(super) struct Workspace;

impl Paths for Workspace {
    fn top_level(&self) -> Vec<String> {
        ["alpha.txt", "alpine\\", "docs\\", "notes.txt", "README.md"]
            .map(String::from)
            .into()
    }

    fn index(&self) -> mention::Index {
        mention::Index::new(
            [
                "alpine\\",
                "docs\\",
                "README.md",
                "notes.txt",
                "alpha.txt",
                "alpine\\one.txt",
                "docs\\guide.md",
            ]
            .map(String::from)
            .into(),
        )
    }
}

pub(super) fn input(shell: &mut Shell, input: &Value, width: usize, height: usize) -> Vec<Effect> {
    let mut effects = Vec::new();
    if input["afterDraft"] == "" {
        let count = shell.composer.draft().text().chars().count();
        effects.extend(shell.key_at(Key::End, width, height));
        for _ in 0..count + 2 {
            effects.extend(shell.key_at(Key::Backspace, width, height));
        }
        assert!(shell.composer.draft().text().is_empty());
    }
    if let Some(paste) = input["paste"].as_str() {
        effects.extend(shell.input(Input::Paste(paste.into()), Instant::now(), width, height));
    }
    let writes = input["writes"]
        .as_array()
        .map_or(std::slice::from_ref(input), Vec::as_slice);
    for write in writes {
        if let Some(line) = write["text"].as_str() {
            let mut chars = line.chars().peekable();
            while let Some(c) = chars.next() {
                shell
                    .composer
                    .set_typing(write["charGapMs"].is_null() && chars.peek().is_some());
                effects.extend(shell.key_at(Key::Char(c), width, height));
            }
        }
    }
    let keys = input["keys"]
        .as_array()
        .or_else(|| input["then"].as_array());
    for name in keys.into_iter().flatten() {
        let key = match name.as_str().unwrap() {
            "Esc" | "Escape" => Key::Esc,
            "Enter" => Key::Enter,
            "Left" => Key::Left,
            "Down" => Key::Down,
            "Up" => Key::Up,
            "PageUp" => Key::PageUp,
            "PageDown" => Key::PageDown,
            "Tab" => Key::Tab,
            "Backspace" => Key::Backspace,
            "Ctrl+C" => Key::CtrlC,
            other => panic!("unexpected key {other}"),
        };
        effects.extend(shell.key_at(key, width, height));
    }
    effects
}

fn cursor_at(shell: &Shell, width: usize, height: usize, cursor: &Value) {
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
        )]
    );
}

#[test]
fn mention_keys_80x24() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/mention-keys-80x24.json"
    ))
    .unwrap();
    let run = &data["launches"][0];
    let mut boot = Boot::default();
    let provider = anthropic().replying(&["ok"]).shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    let mut shell = shell(&mut boot, talk(chat).0);
    shell.composer = Composer::new(
        Catalog::new(Vec::new(), Vec::new(), false),
        Some(Box::new(Workspace)),
    );
    let scratch = Scratch::new("mention-keys");
    let path = scratch.0.join("session.jsonl");
    let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    let sent = run["mockRequests"][0]["messages"][0]["content"][1]
        .as_str()
        .unwrap();
    for (i, step) in run["steps"].as_array().unwrap().iter().enumerate() {
        for n in 0..step["input"]["repeat"].as_u64().unwrap_or(1) as usize {
            let effects = input(&mut shell, &step["input"], 80, 24);
            if i == 0 {
                shell.wait_for_paths();
            }
            match i {
                32 => {
                    assert_eq!(effects, [Effect::History(sent.into())]);
                    shell.conversation.freeze_turn_clock();
                    shell.wait(|s| !s.conversation.busy());
                }
                33 => {
                    assert_eq!(effects, [Effect::Exit]);
                    let ending = shell.exit(80);
                    assert_eq!(ending.code, 0);
                    assert_eq!(
                        ending.message,
                        ["Resume this session with:", "ryuzi --resume session"]
                    );
                    continue;
                }
                _ => assert!(effects.is_empty(), "step {i}"),
            }
            let (rows, cursor) = if step["rows"].is_object() {
                (&step["rows"], &step["drawnCursor"])
            } else {
                (
                    &step["rowsAfterEachPress"][n],
                    &step["drawnCursorAfterEachPress"][n],
                )
            };
            let mut expected = vec![String::new(); 24];
            slash_recordings::update(&mut expected, rows);
            if rows["21"] != "❯" {
                expected[23] = "  ⏸ manual mode on".into();
            }
            let actual = shell.screen_at(80, 24);
            let first = rows["rowRange"][0].as_u64().unwrap() as usize;
            // The four built-in agents under @n are absent in Ryuzi.
            let first = if rows["16"]
                .as_str()
                .is_some_and(|r| r.starts_with("{agentRow"))
            {
                assert_eq!(
                    actual[15..20].iter().find(|r| !r.is_empty()),
                    Some(&expected[15])
                );
                20
            } else {
                first
            };
            for row in first..24 {
                assert_eq!(actual[row], expected[row], "step {i}.{n} row {row}");
            }
            cursor_at(&shell, 80, 24, cursor);
        }
    }
    let requests = provider.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].messages, [user(sent)]);
    drop(shell);
    let journal = journal::reopen(kept(&path));
    assert_eq!(
        journal.history,
        [user(sent), Message::AssistantBlocks(text("ok"))]
    );
}

#[derive(Debug)]
struct SourceTree;

impl Paths for SourceTree {
    fn top_level(&self) -> Vec<String> {
        [
            ".gitignore",
            "docs\\",
            "notes.txt",
            "README.md",
            "secret.log",
            "src\\",
        ]
        .map(String::from)
        .into()
    }

    fn index(&self) -> mention::Index {
        // The fixture allows either order for the two tied files.
        mention::Index::new(
            [
                "docs\\",
                "src\\",
                "src\\app\\",
                ".gitignore",
                "README.md",
                "notes.txt",
                "docs\\guide.md",
                "src\\lib.rs",
                "src\\app\\util.rs",
                "src\\app\\main.rs",
            ]
            .map(String::from)
            .into(),
        )
    }
}

#[test]
fn mention_word_rule_120x40() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/mention-word-rule-120x40.json"
    ))
    .unwrap();
    for run in data["launches"].as_array().unwrap() {
        replay(run, Box::new(SourceTree), WIDTH, HEIGHT);
    }
}

#[test]
fn mention_folder_insert_80x24() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/mention-folder-insert-80x24.json"
    ))
    .unwrap();
    replay(&data["launches"][0], Box::new(Workspace), 80, 24);
    replay(&data["launches"][1], Box::new(SourceTree), 80, 24);
}

fn replay(run: &Value, workspace: Box<dyn Paths>, width: usize, height: usize) {
    let check = |shell: &Shell, expected: &[String], cursor: &Value, label: &str| {
        let actual = shell.screen_at(width, height);
        for (row, line) in expected.iter().enumerate() {
            assert_eq!(&actual[row], line, "{label} row {row}");
        }
        cursor_at(shell, width, height, cursor);
    };
    let mut boot = Boot::default();
    let provider = anthropic().shared();
    let mut shell = slash_recordings::launch(&mut boot, &provider);
    shell.composer = Composer::new(Catalog::new(Vec::new(), Vec::new(), false), Some(workspace));
    let mut expected = vec![String::new(); height];
    slash_recordings::update(&mut expected, &run["startRows"]);
    check(&shell, &expected, &run["startDrawnCursor"], "start");
    for (i, step) in run["steps"].as_array().unwrap().iter().enumerate() {
        let label = step["label"].as_str().unwrap();
        assert!(
            input(&mut shell, &step["input"], width, height).is_empty(),
            "{label}"
        );
        if i == 0 {
            shell.wait_for_paths();
        }
        slash_recordings::update(&mut expected, &step["rowsChanged"]);
        // @./ invokes a directory picker that Ryuzi does not have.
        // Still send its next input and check the closed screen (w21b).
        if label == "w21a" {
            continue;
        }
        expected[height - 1] = "  ⏸ manual mode on".into();
        for row in &mut expected[height - 9..height - 4] {
            *row = row
                .replace("{tiedFile 1}", r"src\app\util.rs")
                .replace("{tiedFile 2}", r"src\app\main.rs");
        }
        // TestBackend represents the second cell of the wide separator with a space.
        expected[height - 3] = expected[height - 3].replace("、READ", "、 READ");
        check(&shell, &expected, &step["drawnCursor"], label);
    }
    assert_eq!(shell.exit(width).code, 0);
    assert!(provider.requests().is_empty());
}
