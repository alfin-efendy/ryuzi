//! Drive the shell, picker and on-disk journals together at 120x40.
use super::*;
use crate::adapters::output::journal::Projects;
use crate::application::session::Store;
use serde_json::Value;
use std::fs;

fn project(scratch: &Scratch) -> Projects {
    let workspace = scratch.0.join("ws");
    fs::create_dir_all(&workspace).unwrap();
    Projects {
        data: scratch.0.join("profile"),
        workspace,
        entrypoint: Entrypoint::Shell,
        recipient: None,
    }
}

fn launch<'a>(
    boot: &'a mut Boot,
    store: &Projects,
    id: &str,
    provider: &Arc<Recording>,
) -> Shell<'a> {
    let mut chat = chat(std::slice::from_ref(provider));
    chat.login("anthropic").unwrap();
    let mut shell = shell(boot, talk(chat).0);
    shell.workspace = store.workspace.clone();
    shell.session_data = Some(store.data.clone());
    shell.session = id.into();
    shell.transcript = shell
        .conversation
        .open_launch(Recorder::new(store.create(id)), &Reopened::default());
    shell
}

fn picker(store: &Projects, keys: &str) -> (Vec<Vec<String>>, Option<Opened>) {
    let mut frames = Vec::new();
    let picked = resume::choose(
        &mut terminal::scripted(keys),
        &Boot::default(),
        &store.workspace,
        Some(store),
        Some("current"),
        |_| None,
        |rows, cursor| {
            let frame = view::Frame {
                panel: Some(rows),
                panel_cursor: cursor,
                ..Default::default()
            };
            frames.push(view::tests::drawn(&frame, 120, 40).0);
            Ok(())
        },
    )
    .unwrap();
    (
        frames,
        picked.map(|s| sessions::open_selected(store, s).unwrap()),
    )
}

#[test]
fn argument_commands_bare_rename() {
    let scratch = Scratch::new("bare-rename");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = anthropic().shared();
    let mut shell = launch(&mut boot, &store, "empty", &provider);
    shell.enter("/rename");
    assert_eq!(shell.screen()[6], "❯ /rename");
    assert_eq!(
        shell.screen()[7],
        "  ⎿  Couldn't generate a name: no conversation yet. Usage: /rename <name>"
    );
    assert!(provider.requests().is_empty());
    assert!(store.picker_pages().flatten().next().is_none());
}

#[test]
fn picker_search_and_rename() {
    let scratch = Scratch::new("picker-rename");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = anthropic()
        .turns(vec![
            text("PICK_REPLY_A"),
            text("PICK_REPLY_B"),
            text("PICK_REPLY_C"),
        ])
        .shared();
    launch(&mut boot, &store, "alpha", &provider).prompt("PICK_ALPHA");
    fs::File::options()
        .write(true)
        .open(store.find("alpha").unwrap().location)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(10))
        .unwrap();
    let rule = format!("{} PICK_MANUAL ─", "─".repeat(106));
    {
        let mut shell = launch(&mut boot, &store, "bravo", &provider);
        shell.prompt("PICK_BRAVO");
        shell.enter("/rename PICK_MANUAL");
        let rows = shell.screen();
        assert_eq!(rows[12], "❯ /rename PICK_MANUAL");
        assert_eq!(rows[13], "  ⎿  Session renamed to: PICK_MANUAL");
        assert_eq!(
            shell.conversation.session_title.as_deref(),
            Some("PICK_MANUAL")
        );
        assert_eq!(rows[36], rule);
        assert_eq!(provider.requests().len(), 2);
    }
    let keys = format!(
        "\x1b[APICK_ALPHA{}\x1b[B\x12{}PICK_RENAMED\r\x1b",
        "\x7f".repeat(12),
        "\x7f".repeat(20)
    );
    let (frames, picked) = picker(&store, &keys);
    assert!(picked.is_none());
    assert_eq!(frames[0][32], "  ❯ PICK_MANUAL");
    assert_eq!(frames[11][36], "  ❯ PICK_ALPHA");
    let edit = &frames[25];
    assert_eq!(edit[36], "  New session name");
    assert_eq!(edit[37], "  > PICK_MANUAL");
    assert_eq!(edit[39], "  Enter to save · Esc to cancel");
    assert_eq!(frames.last().unwrap()[32], "  ❯ PICK_RENAMED");
    let (frames, picked) = picker(&store, "\r");
    assert_eq!(frames[0][32], "  ❯ PICK_RENAMED");
    assert_eq!(frames[0][35], "    PICK_ALPHA");
    // Reading the same journal in print mode must still omit local commands.
    let print = Projects {
        data: store.data.clone(),
        workspace: store.workspace.clone(),
        entrypoint: Entrypoint::Print,
        recipient: None,
    };
    let history = print.read(&store.find("bravo").unwrap()).history;
    assert_eq!(history.len(), 2);
    let mut shell = launch(&mut boot, &store, "current", &provider);
    let Some(Effect::Resume(source)) = shell.enter("/resume").pop() else {
        panic!()
    };
    assert!(shell
        .resume_selected(source, picked, |_, _| Ok(super::super::Answer::Proceed))
        .unwrap());
    assert_eq!(shell.screen()[36], rule);
    assert_eq!(
        shell.conversation.session_title.as_deref(),
        Some("PICK_RENAMED")
    );
    shell.prompt("PICK_FOLLOWUP");
    let rows = shell.screen();
    assert_eq!(rows[15], "❯ PICK_FOLLOWUP");
    assert_eq!(rows[17], "● PICK_REPLY_C");
    assert_eq!(rows[36], rule);
    let messages = format!("{:?}", provider.requests()[2].messages);
    assert!(messages.contains("<command-args>PICK_MANUAL</command-args>"));
    assert!(messages.contains("<local-command-stdout>Session renamed to: PICK_MANUAL"));
    assert!(messages.contains(NO_RESPONSE));
    let requests = provider.requests();
    let reminder = requests[2]
        .messages
        .iter()
        .find_map(|message| match message {
            Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
                Content::Text(text)
                    if text.starts_with("<system-reminder>") && text.contains("PICK_MANUAL") =>
                {
                    Some(text)
                }
                _ => None,
            }),
            _ => None,
        });
    assert_eq!(reminder.unwrap().chars().count(), 128);
    assert!(messages.contains("PICK_BRAVO") && messages.contains("PICK_MANUAL"));
    assert!(!messages.contains("PICK_RENAMED") && !messages.contains("PICK_ALPHA"));
    let path = store.find("bravo").unwrap().location;
    let records: Vec<Value> = fs::read_to_string(&path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let names: Vec<_> = records
        .iter()
        .filter_map(|row| match row["type"].as_str()? {
            "agent-name" => Some(("agent", row["agentName"].as_str()?)),
            "custom-title" => Some(("title", row["customTitle"].as_str()?)),
            _ => None,
        })
        .collect();
    assert_eq!(
        names,
        [
            ("title", "PICK_MANUAL"),
            ("agent", "PICK_MANUAL"),
            ("title", "PICK_RENAMED")
        ]
    );
    let file = path.with_extension("").join("custom-title.json");
    let title: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(title["customTitle"], "PICK_RENAMED");
    assert_eq!(title["by"], "user");
}

// The shell uses the same ID and whole-title lookup as print-resume-by-title,
// steps 4–9. A failed selection must leave the current conversation intact.
#[test]
fn print_resume_by_title_in_shell() {
    let scratch = Scratch::new("argument-resume");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = anthropic()
        .turns(vec![text("Reply one."), text("Reply two.")])
        .shared();
    let id = "11111111-1111-4111-8111-111111111111";
    {
        let mut first = launch(&mut boot, &store, id, &provider);
        first.prompt("First prompt.");
        first.enter("/name Alpha title");
    }
    for value in ["Alpha", "  ALPHA title  ", id] {
        let mut shell = launch(&mut boot, &store, "current", &provider);
        let Some(Effect::Resume(source)) = shell.enter(&format!("/resume {value}")).pop() else {
            panic!("missing resume effect for {value}");
        };
        let switched = shell
            .resume_selected(source, None, |_, _| Ok(super::super::Answer::Proceed))
            .unwrap();
        if value == "Alpha" {
            assert!(!switched);
            assert_eq!(shell.session, "current");
            assert!(shell
                .screen()
                .join("\n")
                .contains("No conversation found with session title: Alpha"));
        } else {
            assert!(switched);
            assert_eq!(shell.session, id);
            assert_eq!(shell.screen()[6], "❯ First prompt.");
            assert!(shell.screen()[36].ends_with(" Alpha title ─"));
            if value == id {
                shell.prompt("Second prompt.");
                let messages = &provider.requests()[1].messages;
                assert!(messages.contains(&user("First prompt.")));
                assert!(messages.contains(&user("Second prompt.")));
            }
        }
    }
    for id in ["second", "third"] {
        let mut writer = store.create(id);
        writer
            .append(&Record::Title("Shared title".into()))
            .unwrap();
        writer.append(&routed("Shared prompt.")).unwrap();
    }
    let mut current = launch(&mut boot, &store, "current", &provider);
    let Some(Effect::Resume(source)) = current.enter("/resume Shared title").pop() else {
        panic!()
    };
    assert!(!current
        .resume_selected(source, None, |_, _| panic!("ambiguous selection"))
        .unwrap());
    let rows = current.screen().join("\n");
    assert!(rows.contains("matches 2 sessions"));
    assert!(rows.contains("second") && rows.contains("third"));
    assert_eq!(current.session, "current");
    assert_eq!(provider.requests().len(), 2);
}

/// Open changes close with the Session that is left for another by /resume, and stay with
/// /clear (fixtures/terminal/diff-sidebar-120x40.json, resume-bare and clear).
#[test]
fn a_resumed_session_closes_the_changes() {
    let scratch = Scratch::new("resume-changes");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = anthropic().turns(vec![text("Reply one.")]).shared();
    let id = "11111111-1111-4111-8111-111111111111";
    launch(&mut boot, &store, id, &provider).prompt("First prompt.");
    let mut shell = launch(&mut boot, &store, "current", &provider);
    let unread =
        |_: &(dyn Fn() -> bool + Sync)| crate::domain::working_diff::WorkingDiff::Unavailable(None);
    shell.side.open_with(unread);
    let cleared = shell.enter("/clear").into_iter();
    let cleared = cleared.filter_map(|effect| match effect {
        Effect::Clear(line) => Some(line),
        _ => None,
    });
    for line in cleared.collect::<Vec<_>>() {
        assert!(shell.clear(line));
    }
    assert_eq!(shell.side_cells(120), 50);
    let Some(Effect::Resume(source)) = shell.enter(&format!("/resume {id}")).pop() else {
        panic!("no resume");
    };
    assert!(shell
        .resume_selected(source, None, |_, _| Ok(super::super::Answer::Proceed))
        .unwrap());
    assert_eq!(shell.side_cells(120), 0);
}

/// Up recalls a draft that Ctrl+C cleared until another Session is resumed, as until /clear
/// (fixtures/background/draft-interrupt-120x40.json, idle-one-upclear; /resume from
/// chunk-n6c43ec6.js `keepClearedDraft`, not recorded).
#[test]
fn a_cleared_draft_does_not_go_to_a_resumed_session() {
    let scratch = Scratch::new("cleared-draft-resume");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = anthropic().turns(vec![text("Reply one.")]).shared();
    let id = "11111111-1111-4111-8111-111111111111";
    launch(&mut boot, &store, id, &provider).prompt("First prompt.");
    let resumed = format!("/resume {id}");
    for (value, oldest) in [("no such title", "cleared"), (id, resumed.as_str())] {
        let mut shell = launch(&mut boot, &store, "current", &provider);
        for c in "cleared".chars() {
            shell.key(Key::Char(c));
        }
        shell.key(Key::CtrlC);
        let Some(Effect::Resume(source)) = shell.enter(&format!("/resume {value}")).pop() else {
            panic!("missing resume effect for {value}");
        };
        let switched = shell
            .resume_selected(source, None, |_, _| Ok(super::super::Answer::Proceed))
            .unwrap();
        assert_eq!(switched, value == id);
        shell.key(Key::Up);
        shell.key(Key::Up);
        assert_eq!(shell.composer.draft().text(), oldest);
    }
}

#[test]
fn picker_title_sources() {
    use std::io::Write;
    let scratch = Scratch::new("title-sources");
    let store = project(&scratch);
    // These are pre-existing titles from the recording with the journal CRC.
    let mut originals = Vec::new();
    for (id, title) in [
        (
            "A",
            r#"{"type":"ai-title","sessionId":"A","aiTitle":"PICK_AI_TITLE","crc":"f569ab04"}"#,
        ),
        (
            "B",
            r#"{"type":"custom-title","sessionId":"B","customTitle":"PICK_EXPLICIT_TITLE","crc":"9a5e0b74"}"#,
        ),
    ] {
        let prompt = format!("TITLE_SOURCE_{id}");
        let mut writer = store.create(id);
        writer.append(&Record::Message(user(&prompt))).unwrap();
        writer
            .append(&Record::Message(Message::Assistant(format!(
                "{prompt}_REPLY"
            ))))
            .unwrap();
        drop(writer);
        let path = store.find(id).unwrap().location;
        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(file, "{title}").unwrap();
        file.set_modified(
            std::time::UNIX_EPOCH + Duration::from_secs(if id == "A" { 10 } else { 20 }),
        )
        .unwrap();
        originals.push((fs::read(&path).unwrap(), path));
    }
    let keys = format!(
        "\x1b[APICK_AI_TITLE{}PICK_EXPLICIT_TITLE\x1b\x03\x03",
        "\x7f".repeat(16)
    );
    let mut frames = Vec::new();
    let picked = resume::choose(
        &mut terminal::scripted(&keys),
        &Boot::default(),
        &store.workspace,
        Some(&store),
        None,
        |_| None,
        |rows, _| {
            frames.push(rows);
            Ok(())
        },
    )
    .unwrap();
    assert!(picked.is_none());
    assert_eq!(frames[0][7], "  ❯ PICK_EXPLICIT_TITLE");
    assert_eq!(frames[0][10], "    PICK_AI_TITLE");
    for (index, name) in [(14, "PICK_AI_TITLE"), (49, "PICK_EXPLICIT_TITLE")] {
        assert_eq!(frames[index][4], format!("  ⌕ {name}"));
        assert_eq!(frames[index][6], format!("  ❯ {name}"));
        assert_eq!(frames[index][9], "  ↓ to navigate · Esc to clear");
    }
    assert_eq!(frames[50][6], "  ❯ PICK_EXPLICIT_TITLE");
    assert_eq!(frames[50][9], "    PICK_AI_TITLE");
    for (bytes, path) in originals {
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

fn flags(argv: &Value) -> String {
    let args = argv
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap().into())
        .collect::<Vec<_>>();
    cli::resume_flags(&args)
}

#[test]
fn resume_hint_options() {
    let recording: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/sessions/resume-hint-options-120x40.json"
    ))
    .unwrap();
    let scratch = Scratch::new("hint-options");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = anthropic().turns(vec![text("HINT_OPTION_REPLY")]).shared();
    let mut shell = launch(&mut boot, &store, "saved", &provider);
    shell.prompt("HINT_OPTION_INPUT");
    assert_eq!(shell.screen()[6], "❯ HINT_OPTION_INPUT");
    assert_eq!(shell.screen()[8], "● HINT_OPTION_REPLY");
    assert!(store.holds("saved"));
    for (case, command) in [
        ("rho-perm", "ryuzi --permission-mode default --resume saved"),
        ("rho-add-dir", "ryuzi --resume saved"),
        ("rho-settings", "ryuzi --resume saved"),
        ("rho-name", "ryuzi --resume saved"),
        (
            "rho-skip-perm",
            "ryuzi --dangerously-skip-permissions --resume saved",
        ),
    ] {
        shell.resume_flags = flags(&recording["variants"][case]["argv"]);
        let exit = shell.exit(WIDTH);
        assert_eq!(exit.code, 0);
        assert_eq!(
            exit.message,
            ["Resume this session with:", command],
            "{case}"
        );
    }
    assert_eq!(provider.requests().len(), 1);
}

#[test]
fn resume_hint_reopen() {
    let recording: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/sessions/resume-hint-reopen-120x40.json"
    ))
    .unwrap();
    let scratch = Scratch::new("hint-reopen");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = anthropic()
        .turns(vec![text("HINT_PARENT_REPLY"), text("HINT_CHILD_REPLY")])
        .shared();
    let id = "11111111-1111-4111-8111-111111111111";
    let hint = format!("ryuzi --model claude-opus-5-5 --resume {id}");
    {
        let mut shell = launch(&mut boot, &store, id, &provider);
        shell.resume_flags = flags(&recording["launches"][0]["argv"]);
        shell.prompt("HINT_PARENT");
        assert_eq!(shell.exit(WIDTH).message[1], hint);
    }
    let path = store.find(id).unwrap().location;
    let prefix = fs::read(&path).unwrap();
    let opened = sessions::open_in(
        Some(store.data.clone()),
        &cli::Reopen::Resume(id.into()),
        Entrypoint::Shell,
        true,
        &store.workspace,
        None,
    )
    .unwrap();
    let mut shell = launch(&mut boot, &store, "unused", &provider);
    shell.session = opened.id;
    shell.resume_flags = flags(&recording["launches"][2]["argv"]);
    shell.transcript = shell
        .conversation
        .open_launch(opened.recorder, &opened.reopened);
    assert_eq!(shell.screen()[6], "❯ HINT_PARENT");
    assert_eq!(shell.screen()[8], "● HINT_PARENT_REPLY");
    shell.prompt("HINT_CHILD");
    let rows = shell.screen();
    assert_eq!(rows[12], "❯ HINT_CHILD");
    assert_eq!(rows[14], "● HINT_CHILD_REPLY");
    assert_eq!(shell.exit(WIDTH).message[1], hint);
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].messages.contains(&user("HINT_PARENT")));
    assert!(requests[1].messages.contains(&user("HINT_CHILD")));
    let after = fs::read(path).unwrap();
    assert!(after.starts_with(&prefix) && after.len() > prefix.len());
    assert_eq!(store.list().len(), 1);
}

#[test]
fn tty_resume_unknown_id() {
    let scratch = Scratch::new("unknown-id");
    let store = project(&scratch);
    let id = "11111111-1111-4111-8111-111111111111";
    let Err(reason) = sessions::open_in(
        Some(store.data.clone()),
        &cli::Reopen::Resume(id.into()),
        Entrypoint::Shell,
        true,
        &store.workspace,
        None,
    ) else {
        panic!("opened an unknown ID")
    };
    assert_eq!(
        reason,
        format!("No conversation found with session ID: {id}")
    );
    assert!(!store.data.join("projects").exists());
}

#[test]
fn session_start_resume_and_clear() {
    use crate::adapters::output::hooks::Commands;
    let scratch = Scratch::new("start-resume-clear");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let id = "11111111-1111-4111-8111-111111111111";
    let provider = anthropic()
        .turns(vec![
            text("LAUNCH1_DONE"),
            text("LAUNCH2_DONE"),
            text("LAUNCH3_DONE"),
        ])
        .shared();
    let hooks = || {
        let settings = serde_json::json!({"hooks":{"SessionStart":[{"hooks":[{
            "type":"command", "command":"cat >> events; echo START_FIVE"
        }]}]}});
        ToolHooks::new(
            Commands::shell_from_settings(&settings),
            store.data.clone(),
            store.workspace.clone(),
            id,
        )
    };
    let open = |boot, opened: Opened| {
        let (mut shell, _) = tool_shell_with(
            boot,
            provider.clone(),
            Policy::default(),
            None,
            read_places(),
            vec![],
            true,
        );
        shell.workspace = store.workspace.clone();
        shell.session_data = Some(store.data.clone());
        shell.session = opened.id;
        shell.conversation.hooks = Some(hooks());
        shell.transcript = shell
            .conversation
            .open_launch(opened.recorder, &opened.reopened);
        shell
    };
    let mut first = open(
        &mut boot,
        Opened {
            id: id.into(),
            recorder: Recorder::new(store.create(id)),
            reopened: Reopened::default(),
        },
    );
    first.prompt("First prompt.");
    assert_eq!(first.screen()[8], "● LAUNCH1_DONE");
    drop(first);
    let mut second_boot = Boot::default();
    let opened = sessions::open_selected(&store, store.find(id).unwrap()).unwrap();
    let mut resumed = open(&mut second_boot, opened);
    assert_eq!(resumed.screen()[6], "❯ First prompt.");
    assert_eq!(resumed.screen()[8], "● LAUNCH1_DONE");
    resumed.prompt("Second prompt.");
    assert_eq!(resumed.screen()[14], "● LAUNCH2_DONE");
    let Some(Effect::Clear(line)) = resumed.enter("/clear").pop() else {
        panic!()
    };
    assert!(resumed.clear(line));
    assert_ne!(resumed.session, id);
    assert_eq!(resumed.screen()[6], "❯ /clear");
    resumed.prompt("Third prompt.");
    assert_eq!(resumed.screen()[10], "● LAUNCH3_DONE");
    let events: Vec<Value> = fs::read_to_string(store.workspace.join("events"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    // Unlike the recording, only an in-shell /resume fires the resume hook.
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["source"], "startup");
    assert_eq!(events[0]["session_id"], id);
    assert_eq!(events[1]["source"], "clear");
    assert_eq!(events[1]["session_id"], resumed.session);
    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    assert!(requests[1].messages.contains(&user("First prompt.")));
    assert!(!requests[2].messages.contains(&user("First prompt.")));
    assert_eq!(store.list().len(), 2);
}

const SESSION_ID: &str = "11111111-1111-4111-8111-111111111111";

fn footer(mode: Mode) -> &'static str {
    match mode {
        Mode::Plan => PLAN_FOOTER,
        Mode::AcceptEdits => ACCEPT_EDITS_FOOTER,
        Mode::Default => DEFAULT_FOOTER,
        _ => panic!("unmeasured footer {mode:?}"),
    }
}

fn reopen_mode<'a>(
    boot: &'a mut Boot,
    store: &Projects,
    reopen: cli::Reopen,
    setting: Mode,
    replies: Vec<Vec<Content>>,
) -> (Shell<'a>, ToolRecord) {
    let opened = sessions::open_in(
        Some(store.data.clone()),
        &reopen,
        Entrypoint::Shell,
        true,
        &store.workspace,
        None,
    )
    .unwrap();
    let settings = permission::SourceSettings {
        default_mode: Some(Some(setting)),
        ..Default::default()
    };
    let launch = permission::Launch::default();
    let policy = shell_policy(
        &launch,
        &[(Source::User, &settings)],
        opened.reopened.saved_mode,
        ModeOpening::Launch(Entrypoint::Shell, &reopen),
    );
    let (mut shell, record) = tool_shell(boot, replies, policy, None);
    shell.session = opened.id;
    shell.transcript = shell
        .conversation
        .open_launch(opened.recorder, &opened.reopened);
    (shell, record)
}

#[test]
fn resume_permission_mode() {
    use Mode::{AcceptEdits, Default, DontAsk, Plan};
    let recording: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/sessions/resume-permission-mode-120x40.json"
    ))
    .unwrap();
    for (index, start, setting, expected) in [
        (0, Default, Default, Plan),
        (2, Default, Default, AcceptEdits),
        (4, AcceptEdits, Default, Default),
        (6, AcceptEdits, Plan, AcceptEdits),
        (8, Plan, AcceptEdits, Plan),
        (14, AcceptEdits, DontAsk, AcceptEdits),
    ] {
        let scratch = Scratch::new("mode-recording");
        let store = project(&scratch);
        let mut boot = Boot::default();
        let first = &recording["launches"][index];
        let second = &recording["launches"][index + 1];
        let steps = first["steps"].as_array().unwrap();
        let p1 = steps.iter().find(|step| step["label"] == "p1").unwrap();
        let p2 = &second["steps"][1];
        let mut policy = Policy::default();
        policy.mode = start;
        let (mut shell, _) = tool_shell(
            &mut boot,
            vec![text(p1["input"]["waitFor"].as_str().unwrap())],
            policy,
            None,
        );
        shell.transcript = shell.conversation.open_launch(
            Recorder::new(store.create(SESSION_ID)),
            &Reopened::default(),
        );
        for step in steps {
            if step["input"]["keys"][0] == "Shift+Tab" {
                shell.key(Key::BackTab);
            } else if step["label"] == "p1" {
                shell.prompt(step["input"]["text"].as_str().unwrap());
            }
        }
        assert_eq!(shell.screen()[39], footer(expected), "{index}");
        drop(shell);
        let saved = store.find(SESSION_ID).unwrap();
        assert_eq!(
            store.read(&saved).saved_mode,
            Some(SavedMode::PromptOrKey(expected))
        );
        let source = if second["argv"][2] == "--continue" {
            cli::Reopen::Continue
        } else {
            cli::Reopen::Resume(SESSION_ID.into())
        };
        let (mut resumed, record) = reopen_mode(
            &mut boot,
            &store,
            source,
            setting,
            vec![text(p2["input"]["waitFor"].as_str().unwrap())],
        );
        assert_eq!(resumed.screen()[39], footer(expected));
        assert_eq!(resumed.screen()[8], p1["rows"]["8"]);
        resumed.prompt(p2["input"]["text"].as_str().unwrap());
        assert_eq!(resumed.screen()[14], p2["rows"]["14"]);
        assert_eq!(record.provider.requests().len(), 1);
        let journal = fs::read_to_string(saved.location).unwrap();
        let last = journal
            .lines()
            .rev()
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .find(|row| row["type"] == "user")
            .unwrap();
        assert_eq!(last["permissionMode"], expected.name());
    }
}

#[test]
fn resume_permission_mode_picker() {
    let scratch = Scratch::new("mode-picker-dontask");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let mut plan = Policy::default();
    plan.mode = Mode::Plan;
    let (mut first, _) = tool_shell(&mut boot, vec![text("QUEBEC_WORD_ONE")], plan, None);
    first.transcript = first.conversation.open_launch(
        Recorder::new(store.create(SESSION_ID)),
        &Reopened::default(),
    );
    first.prompt("alpha one");
    drop(first);

    let mut policy = Policy::default();
    policy.mode = Mode::DontAsk;
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![text("ROMEO_WORD_TWO"), text("SIERRA_WORD_THREE")],
        policy,
        None,
    );
    shell.workspace = store.workspace.clone();
    shell.permissions.mode = Some(Mode::DontAsk);
    shell.session = "current".into();
    shell.transcript = shell
        .conversation
        .open_launch(Recorder::new(store.create("current")), &Reopened::default());
    shell.prompt("own one");
    assert_eq!(shell.conversation.mode(), Mode::DontAsk);
    let Some(Effect::Resume(source)) = shell.enter("/resume").pop() else {
        panic!()
    };
    let (frames, picked) = picker(&store, "\x1b[B\r");
    assert_eq!(frames[0][35], "  ❯ alpha one");
    assert_eq!(frames[1][35], frames[0][35]);
    assert!(shell
        .resume_selected(source, picked, |_, _| Ok(super::super::Answer::Proceed))
        .unwrap());
    assert_eq!(shell.screen()[8], "● QUEBEC_WORD_ONE");
    assert_eq!(shell.screen()[39], PLAN_FOOTER);
    shell.prompt("after one");
    assert_eq!(shell.screen()[14], "● SIERRA_WORD_THREE");
    assert_eq!(shell.screen()[39], PLAN_FOOTER);
    let messages = &record.provider.requests()[1].messages;
    assert!(messages.contains(&user("alpha one")));
    assert!(!messages.contains(&user("own one")));
}

/// The text of the title request for `prompt`. Its wording is Ryuzi's own (ADR 0025).
fn title_request(prompt: &str) -> String {
    format!(
        "Name this conversation in a few words in the user's language. \
         Return only a JSON object with a single string field called \"title\".\n\n\
         User prompt:\n{prompt}"
    )
}

/// A new Session on OpenAI, whose title requests need no helper Model, and the release of the
/// title request for `prompt`.
fn titled_launch<'a>(
    boot: &'a mut Boot,
    store: &Projects,
    prompt: &str,
) -> (Shell<'a>, std::sync::mpsc::Sender<Vec<Content>>) {
    let mut provider = openai();
    let release = provider.hold_prompt(&title_request(prompt));
    (new_session(boot, store, provider.shared()), release)
}

/// A shell in a new Session on `provider`, the only kind that asks for a title.
fn new_session<'a>(boot: &'a mut Boot, store: &Projects, provider: Arc<Recording>) -> Shell<'a> {
    let mut chat = chat(&[provider]);
    chat.login("openai").unwrap();
    let mut shell = shell(boot, talk(chat).0);
    shell.session_data = Some(store.data.clone());
    shell.session = "asked".into();
    shell.transcript = shell
        .conversation
        .open_launch(Recorder::new(store.create("asked")), &Reopened::default());
    shell
}

/// Each `ai-title` record of the project's journals, with the Session it names.
fn ai_titles(store: &Projects) -> Vec<(String, String)> {
    let mut titles = Vec::new();
    for id in ["asked", "next"] {
        let Some(found) = store.find(id) else {
            continue;
        };
        for line in fs::read_to_string(found.location).unwrap().lines() {
            let record: Value = serde_json::from_str(line).unwrap();
            if record["type"] == "ai-title" {
                titles.push((id.to_owned(), record["aiTitle"].as_str().unwrap().into()));
            }
        }
    }
    titles
}

fn title_reply(title: &str) -> Vec<Content> {
    vec![Content::Text(format!("{{\"title\": \"{title}\"}}"))]
}

/// Polls the shell for as long as a released reply needs to arrive.
fn poll_a_while(shell: &mut Shell<'_>) {
    for _ in 0..50 {
        shell.tick(Instant::now());
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn title_after_the_turn_is_recorded_once_in_the_session_that_asked() {
    let scratch = Scratch::new("late-title");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let (mut shell, release) = titled_launch(&mut boot, &store, "Alpha topic.");
    shell.prompt("Alpha topic.");
    assert_eq!(shell.conversation.session_title, None);
    release.send(title_reply("Late title")).unwrap();
    shell.wait(|shell| shell.conversation.session_title.as_deref() == Some("Late title"));
    poll_a_while(&mut shell);
    assert_eq!(
        ai_titles(&store),
        [("asked".to_owned(), "Late title".to_owned())]
    );
}

#[test]
fn title_and_the_turns_end_in_one_poll_record_once() {
    let scratch = Scratch::new("same-poll-title");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let (mut shell, release) = titled_launch(&mut boot, &store, "Alpha topic.");
    release.send(title_reply("Quick title")).unwrap();
    shell.enter("Alpha topic.");
    // Both replies arrive before the shell looks.
    thread::sleep(Duration::from_millis(300));
    shell.wait(|shell| !shell.conversation.busy());
    poll_a_while(&mut shell);
    assert_eq!(
        shell.conversation.session_title.as_deref(),
        Some("Quick title")
    );
    assert_eq!(
        ai_titles(&store),
        [("asked".to_owned(), "Quick title".to_owned())]
    );
}

#[test]
fn title_after_clear_changes_no_session() {
    let scratch = Scratch::new("title-after-clear");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let (mut shell, release) = titled_launch(&mut boot, &store, "Alpha topic.");
    shell.prompt("Alpha topic.");
    shell
        .conversation
        .clear(Recorder::new(store.create("next")));
    // The dropped request may be gone already.
    let _ = release.send(title_reply("Late title"));
    poll_a_while(&mut shell);
    assert_eq!(shell.conversation.session_title, None);
    assert_eq!(ai_titles(&store), []);
}

#[test]
fn title_after_a_name_is_neither_shown_nor_recorded() {
    let scratch = Scratch::new("title-after-name");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let (mut shell, release) = titled_launch(&mut boot, &store, "Alpha topic.");
    shell.prompt("Alpha topic.");
    shell.enter("/rename Beta name");
    // The dropped request may be gone already.
    let _ = release.send(title_reply("Late title"));
    poll_a_while(&mut shell);
    assert_eq!(
        shell.conversation.session_title.as_deref(),
        Some("Beta name")
    );
    assert_eq!(ai_titles(&store), []);
}

/// The label of a background Session's job is its title: one that was asked for before and arrives
/// after it is dropped, and no later prompt asks for another (chunk-7efwbsvy.js `_runImpl`).
#[test]
fn a_title_after_a_jobs_label_is_dropped_and_no_other_is_asked_for() {
    let scratch = Scratch::new("title-after-label");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let (mut shell, release) = titled_launch(&mut boot, &store, "Alpha topic.");
    shell.prompt("Alpha topic.");
    shell.conversation.session_title = Some("alpha probe".into());
    release.send(title_reply("Late title")).unwrap();
    poll_a_while(&mut shell);
    assert_eq!(
        shell.conversation.session_title.as_deref(),
        Some("alpha probe")
    );
    assert_eq!(ai_titles(&store), []);
    drop(shell);

    let provider = openai().shared();
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell_with(
        &mut boot,
        provider.clone(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.transcript = shell
        .conversation
        .open_launch(Recorder::new(store.create("next")), &Reopened::default());
    shell.conversation.session_title = Some("alpha probe".into());
    shell.prompt("Beta topic.");
    poll_a_while(&mut shell);
    assert_eq!(provider.requests().len(), 1);
}

/// A prompt that a UserPromptSubmit hook blocks is never sent, so its text asks for no title, and
/// the earlier text that waits for one stays (chunk-7efwbsvy.js `_runImpl`).
#[test]
fn a_blocked_prompt_asks_for_no_title() {
    use crate::adapters::output::hooks::Commands;
    let scratch = Scratch::new("blocked-title");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let mut provider = openai();
    // Were the blocked prompt's title asked for, it would arrive while the hook still runs.
    let release = provider.hold_prompt(&title_request("Blocked topic."));
    release.send(title_reply("Blocked title")).unwrap();
    let provider = provider.shared();
    let (mut shell, _) = tool_shell_with(
        &mut boot,
        provider.clone(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    let settings = serde_json::json!({"hooks":{"UserPromptSubmit":[{"hooks":[{
        "type":"command", "command":"if grep -q Blocked; then sleep 0.5; echo NO >&2; exit 2; fi"
    }]}]}});
    shell.conversation.hooks = Some(ToolHooks::new(
        Commands::shell_from_settings(&settings),
        store.data.clone(),
        store.workspace.clone(),
        "asked",
    ));
    shell.transcript = shell
        .conversation
        .open_launch(Recorder::new(store.create("asked")), &Reopened::default());

    // The Provider's plain reply is no title, so the prompt's text waits.
    shell.prompt("Alpha topic.");
    shell.wait(|_| provider.requests().len() >= 2);
    poll_a_while(&mut shell);
    shell.prompt("Blocked topic.");
    assert_eq!(shell.composer.draft().text(), "Blocked topic.");
    assert_eq!(shell.conversation.session_title, None);
    assert_eq!(provider.requests().len(), 2);
    for _ in 0.."Blocked topic.".len() {
        shell.key(Key::Backspace);
    }
    shell.prompt("go on");
    shell.wait(|_| provider.requests().len() >= 4);
    let asked: Vec<String> = provider
        .requests()
        .iter()
        .filter_map(|request| match &request.messages[..] {
            [Message::User(prompt)] => prompt.split_once("User prompt:\n"),
            _ => None,
        })
        .map(|(_, prompt)| prompt.to_owned())
        .collect();
    assert_eq!(asked, ["Alpha topic.", "Alpha topic."]);
}

/// An [`openai`] that refuses "Refused topic." before any request of it: the Turn saves nothing,
/// so its prompt leaves the Session.
fn refusing() -> Recording {
    let mut provider = openai();
    let missing = TurnError::Invalid("Missing configuration.".into());
    provider.fail_prompt("Refused topic.", missing);
    provider
}

/// Polls until no title request is open: its reply, if it was still wanted, has been taken.
fn settle_titles(shell: &mut Shell<'_>) {
    shell.wait(|shell| shell.conversation.deadline(Instant::now()).is_none());
}

/// Waits, without polling the shell, until `provider` has taken `count` requests. The Turn's end
/// is not taken up meanwhile, so it cannot stop a title request on its way out.
fn await_requests(provider: &Recording, count: usize) {
    let until = Instant::now() + Duration::from_secs(10);
    while provider.requests().len() < count {
        assert!(Instant::now() < until, "{:#?}", provider.requests());
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_dropped_prompts_text_asks_for_no_title() {
    let scratch = Scratch::new("dropped-title");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = refusing().shared();
    let mut shell = new_session(&mut boot, &store, provider.clone());
    shell.enter("Refused topic.");
    // The Turn's request and the title request beside it.
    await_requests(&provider, 2);
    shell.wait(|shell| !shell.conversation.busy());
    settle_titles(&mut shell);
    shell.prompt("hi");
    settle_titles(&mut shell);
    let later: Vec<_> = provider.requests()[2..]
        .iter()
        .map(|request| request.messages.clone())
        .collect();
    assert_eq!(later, [vec![user("hi")]]);
}

#[test]
fn a_prompt_after_a_dropped_one_asks_with_its_own_text() {
    let scratch = Scratch::new("dropped-title-long");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let mut provider = refusing();
    // Held open while the Turn fails and the next prompt is submitted.
    let _release = provider.hold_prompt(&title_request("Refused topic."));
    let provider = provider.shared();
    let mut shell = new_session(&mut boot, &store, provider.clone());
    shell.prompt("Refused topic.");
    shell.prompt("Second topic.");
    let asked = vec![user(&title_request("Second topic."))];
    shell.wait(|_| provider.requests().iter().any(|r| r.messages == asked));
}

#[test]
fn a_dropped_prompts_open_title_request_names_no_session() {
    let scratch = Scratch::new("dropped-title-open");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let mut provider = refusing();
    let release = provider.hold_prompt(&title_request("Refused topic."));
    let mut shell = new_session(&mut boot, &store, provider.shared());
    shell.prompt("Refused topic.");
    // The dropped request may be gone already.
    let _ = release.send(title_reply("Refused title"));
    settle_titles(&mut shell);
    assert_eq!(shell.conversation.session_title, None);
    assert_eq!(ai_titles(&store), []);
}

#[test]
fn a_dropped_prompt_leaves_the_sessions_title() {
    let scratch = Scratch::new("dropped-title-kept");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let mut provider = refusing();
    let release = provider.hold_prompt(&title_request("Alpha topic."));
    release.send(title_reply("Alpha title")).unwrap();
    let mut shell = new_session(&mut boot, &store, provider.shared());
    shell.prompt("Alpha topic.");
    settle_titles(&mut shell);
    shell.prompt("Refused topic.");
    assert_eq!(
        shell.conversation.session_title.as_deref(),
        Some("Alpha title")
    );
    assert_eq!(
        ai_titles(&store),
        [("asked".to_owned(), "Alpha title".to_owned())]
    );
}

/// A request the Provider answers with an error keeps its prompt in the Session.
#[test]
fn a_failed_prompt_that_stays_in_the_session_still_waits_for_a_title() {
    let scratch = Scratch::new("kept-title");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let mut provider = openai();
    let refused = TurnError::Answered(Box::new(crate::domain::turn::Answer {
        status: 400,
        message: "Bad request.".into(),
        ..Default::default()
    }));
    provider.fail_prompt("Failed topic.", refused);
    let provider = provider.shared();
    let mut shell = new_session(&mut boot, &store, provider.clone());
    shell.prompt("Failed topic.");
    settle_titles(&mut shell);
    let before = provider.requests().len();
    shell.prompt("hi");
    settle_titles(&mut shell);
    let asked = vec![user(&title_request("Failed topic."))];
    let later = provider.requests().split_off(before);
    assert!(later.iter().any(|r| r.messages == asked), "{later:#?}");
}

/// With a hook that judges prompts, the title request waits for the hook's answer.
#[test]
fn a_dropped_prompt_that_a_hook_judged_asks_for_no_title() {
    use crate::adapters::output::hooks::Commands;
    let scratch = Scratch::new("dropped-title-judged");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = refusing().shared();
    let (mut shell, _) = tool_shell_with(
        &mut boot,
        provider.clone(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    let settings = serde_json::json!({"hooks":{"UserPromptSubmit":[{"hooks":[
        {"type":"command","command":"cat >/dev/null"}
    ]}]}});
    shell.conversation.hooks = Some(ToolHooks::new(
        Commands::shell_from_settings(&settings),
        store.data.clone(),
        store.workspace.clone(),
        "asked",
    ));
    shell.transcript = shell
        .conversation
        .open_launch(Recorder::new(store.create("asked")), &Reopened::default());
    shell.prompt("Refused topic.");
    settle_titles(&mut shell);
    shell.prompt("hi");
    settle_titles(&mut shell);
    // The request beside the refused Turn may go out, unless the Turn's end stops it first.
    let requests = provider.requests();
    let refused = [user(&title_request("Refused topic."))];
    let asked = requests.iter().filter(|r| r.messages == refused).count();
    assert!(asked <= 1, "{requests:#?}");
}

/// A command asks for no title, so the Turn that drops it leaves the earlier prompt's text,
/// which the Session still holds.
#[test]
fn a_dropped_command_leaves_the_earlier_text_waiting() {
    use crate::adapters::input::tui::skills::Invocation;
    use crate::domain::command::{Command, Origin};
    let scratch = Scratch::new("dropped-command");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let ok = vec![Content::Text("ok".into())];
    let missing = TurnError::Invalid("Missing configuration.".into());
    // The first prompt and its title request take "ok"; the command then fails.
    let (provider, gate) = openai()
        .turns(vec![ok.clone(), ok])
        .scripted(vec![], Some(missing));
    drop(gate);
    let provider = provider.shared();
    let mut shell = new_session(&mut boot, &store, provider.clone());
    shell.prompt("Alpha topic.");
    settle_titles(&mut shell);
    let init = Invocation {
        command: Command {
            name: "init".into(),
            description: "Initialize".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::Prompt,
            fullscreen_only: false,
            file: None,
        },
        args: String::new(),
        line: "/init".into(),
    };
    let (metadata, body) = ("<command-name>/init</command-name>", "Document this.");
    shell.conversation.submit_command(
        init,
        metadata.into(),
        body.into(),
        Instant::now(),
        &mut shell.transcript,
    );
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(provider.requests().len(), 3, "{:#?}", shell.screen());
    let screen = shell.screen().join("\n");
    assert!(screen.contains("Missing configuration."), "{screen}");
    shell.prompt("hi");
    settle_titles(&mut shell);
    let asked = vec![user(&title_request("Alpha topic."))];
    let later = provider.requests().split_off(3);
    assert!(later.iter().any(|r| r.messages == asked), "{later:#?}");
}

/// An [`openai`] that fails the first title request for "Alpha topic.", so its text still waits,
/// and refuses "hi" before any request of it. "hi" asks with the text of "Alpha topic.", which
/// the Session still holds once "hi" has left it.
fn refusing_a_short_prompt() -> Recording {
    let mut provider = openai();
    for prompt in ["hi", &title_request("Alpha topic.")] {
        let missing = TurnError::Invalid("Missing configuration.".into());
        provider.fail_prompt(prompt, missing);
    }
    provider
}

#[test]
fn a_dropped_short_prompt_leaves_the_earlier_text_waiting() {
    let scratch = Scratch::new("dropped-short");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let provider = refusing_a_short_prompt().shared();
    let mut shell = new_session(&mut boot, &store, provider.clone());
    for prompt in ["Alpha topic.", "hi"] {
        shell.prompt(prompt);
        settle_titles(&mut shell);
    }
    let before = provider.requests().len();
    shell.prompt("ok");
    settle_titles(&mut shell);
    let asked = vec![user(&title_request("Alpha topic."))];
    let later = provider.requests().split_off(before);
    assert!(later.iter().any(|r| r.messages == asked), "{later:#?}");
}

#[test]
fn a_dropped_short_prompt_leaves_the_earlier_texts_request_open() {
    let scratch = Scratch::new("dropped-short-open");
    let store = project(&scratch);
    let mut boot = Boot::default();
    let mut provider = refusing_a_short_prompt();
    // Held open while the Turn of "hi" fails.
    let release = provider.hold_prompt(&title_request("Alpha topic."));
    let mut shell = new_session(&mut boot, &store, provider.shared());
    shell.prompt("Alpha topic.");
    settle_titles(&mut shell);
    shell.prompt("hi");
    let _ = release.send(title_reply("Alpha title"));
    settle_titles(&mut shell);
    assert_eq!(
        ai_titles(&store),
        [("asked".to_owned(), "Alpha title".to_owned())]
    );
}
